//! Tests for app state transitions (handoff §7; RFC 006/007; RFC 010).
//!
//! `App` no longer calls the seam directly, so these tests drive it the way the design's own test plan
//! asks: send an action, pull the `Request` it produced off the channel, and feed a constructed
//! `Response` into `apply` — never sleeping or spinning up a real worker thread (RFC 010 §8: "the
//! threading is `std` and does not need proving; what needs proving is the state machine").

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::sync::mpsc;

use stikk_core::{
    BlockDetailView, BlockPatches, ChangeEntry, ChangeKind, ChangesView, CommitPreviewOutcome,
    ConfirmationSummary, HistoryView, OperationContext, Outcome, SealPreviewOutcome,
    commit_preview, seal_preview,
};
use stikk_model::{Capability, Readiness, RoleReadiness, StikkError, Tier};
use stikk_prikk::{
    BlockRow, CommitResult, NullBackend, Orientation, SealResult, StateFiles, WorktreeStatus,
};

use super::*;
use crate::overlay::Overlay;
use crate::worker::{OrientRead, Request, RequestKind, Response, ResponseKind};

fn open(repo: &str) -> (App, mpsc::Receiver<Request>) {
    let (tx, rx) = mpsc::channel();
    (App::open(repo, None, tx), rx)
}

fn from_state(repo: &str, state: OrientationState) -> (App, mpsc::Receiver<Request>) {
    let (tx, rx) = mpsc::channel();
    (App::from_state(repo, state, tx), rx)
}

/// Pull the one request expected to have been sent so far. Panics (with a clear message) if none was
/// sent — exactly what a broken action-to-request mapping should do to a test.
fn next_request(rx: &mpsc::Receiver<Request>) -> Request {
    rx.try_recv().expect("expected a request to have been sent")
}

fn orientation_view(
    queued_patches: u64,
    queued_target: Option<&str>,
    main_ref_state: Option<&str>,
) -> stikk_core::OrientationView {
    let readiness = Readiness::none();
    stikk_core::OrientationView {
        interrupted_materialization: None,
        prikk_version: "prikk 0.30.0".to_string(),
        prikk_supported: true,
        prikk_validated: true,
        validated_through: "0.32".to_string(),
        prikk_persists_messages: true,
        prikk_minor: 41,
        queued_patches,
        queued_target: queued_target.map(str::to_string),
        trailing_partial_wal_bytes: 0,
        main_ref_state: main_ref_state.map(str::to_string),
        capability: Capability::derive(readiness),
        readiness,
        stale_seed_variables: stikk_prikk::env::StaleSeedVariables::default(),
        retired_author_key_id: None,
        current_branch: stikk_model::CurrentBranch::NotReported,
    }
}

fn loaded(view: stikk_core::OrientationView) -> OrientationState {
    OrientationState::Loaded(view)
}

/// An orientation view with AUTHOR signing readiness present (RFC 014's commit tests need this — the
/// default `orientation_view` is a Viewer, since most of this file's tests are read-only).
fn author_orientation_view() -> stikk_core::OrientationView {
    let readiness = Readiness {
        author: RoleReadiness::Unknown,
        maintainer: RoleReadiness::NotReady,
        read_only: false,
        author_retired: false,
    };
    stikk_core::OrientationView {
        interrupted_materialization: None,
        prikk_version: "prikk 0.30.0".to_string(),
        prikk_supported: true,
        prikk_validated: true,
        validated_through: "0.32".to_string(),
        prikk_persists_messages: true,
        prikk_minor: 41,
        queued_patches: 0,
        queued_target: None,
        trailing_partial_wal_bytes: 0,
        main_ref_state: None,
        capability: Capability::derive(readiness),
        readiness,
        stale_seed_variables: stikk_prikk::env::StaleSeedVariables::default(),
        retired_author_key_id: None,
        current_branch: stikk_model::CurrentBranch::NotReported,
    }
}

/// An orientation view with MAINTAINER readiness `Unknown` (RFC 016's seal ceremony tests need this —
/// `Unknown` is the only value `stikk-prikk::env` can ever produce for MAINTAINER presence, RFC 016
/// F3, and `Capability::derive` grants `Maintainer` on it, RFC 016 Q1).
fn maintainer_orientation_view(
    queued_patches: u64,
    queued_target: Option<&str>,
) -> stikk_core::OrientationView {
    let readiness = Readiness {
        author: RoleReadiness::Unknown,
        maintainer: RoleReadiness::Unknown,
        read_only: false,
        author_retired: false,
    };
    stikk_core::OrientationView {
        interrupted_materialization: None,
        prikk_version: "prikk 0.33.0".to_string(),
        prikk_supported: true,
        prikk_validated: true,
        validated_through: "0.33".to_string(),
        prikk_persists_messages: true,
        prikk_minor: 41,
        queued_patches,
        queued_target: queued_target.map(str::to_string),
        trailing_partial_wal_bytes: 0,
        main_ref_state: Some("237d0681".repeat(8)),
        capability: Capability::derive(readiness),
        readiness,
        stale_seed_variables: stikk_prikk::env::StaleSeedVariables::default(),
        retired_author_key_id: None,
        current_branch: stikk_model::CurrentBranch::NotReported,
    }
}

/// A block whose parent is **named** (RFC 091 decision 1), because that is what `d` now reads:
/// `&[]` is a root, one id is an ordinary block, two is a merge. `parents` is derived from the
/// ids, since the seam refuses a report where the two disagree.
fn block(id: &str, seq: u64, made_from: &[&str]) -> BlockRow {
    BlockRow {
        block_id: id.to_string(),
        ref_state_id: format!("rs-{id}"),
        update_seq: seq,
        kind: "Normal".to_string(),
        rollback_block: false,
        parents: made_from.len() as u64,
        parent_block_ids: stikk_prikk::ParentsNamed::Named(
            made_from.iter().map(|id| (*id).to_string()).collect(),
        ),
        patches: 1,
        rollback_patches: 0,
        required_attestations: 0,
        messages: Vec::new(),
        previous_ref_state: Some("prev".to_string()),
    }
}

/// **A block below the oldest row a fixture lists.** A `log` read under a limit ordinarily ends
/// above the root, and the block it ends on still has a parent prikk names.
const OLDER: &str = "older";

fn two_block_history() -> HistoryView {
    HistoryView {
        reff: "heads/main".into(),
        queued: 0,
        queued_target: None,
        blocks: vec![block("bbbb", 2, &["aaaa"]), block("aaaa", 1, &[])],
    }
}

fn dirty_changes() -> ChangesView {
    ChangesView {
        refused_declarations: None,
        reff: "heads/main".into(),
        clean: false,
        tracked: 1,
        unchanged: 0,
        missing: 0,
        modified: 1,
        untracked: 1,
        unsupported: 0,
        refused: None,
        entries: vec![
            ChangeEntry {
                kind: ChangeKind::Modified,
                path: "readme.txt".into(),
                note: "bytes differ".into(),
                authoring: stikk_core::Authoring::Unreported,
                rename: None,
            },
            ChangeEntry {
                kind: ChangeKind::Untracked,
                path: "notes.tmp".into(),
                note: "not in the baseline".into(),
                authoring: stikk_core::Authoring::Unreported,
                rename: None,
            },
        ],
        queued_elsewhere: None,
        declarations: Vec::new(),
        declared_renames: Vec::new(),
        renames: 0,
        skipped: Vec::new(),
    }
}

#[test]
fn open_sends_an_orientation_request_and_apply_loads_it() {
    let (mut app, rx) = open("/repo");
    let req = next_request(&rx);
    assert!(matches!(req.kind, RequestKind::Orient));
    let view = orientation_view(2, Some("heads/main"), Some("abc"));
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::Orient(OrientRead::stamped(Ok(view))),
    });
    match app.state() {
        OrientationState::Loaded(view) => {
            assert_eq!(view.queued_patches, 2);
            assert_eq!(view.queued_target.as_deref(), Some("heads/main"));
        }
        other => panic!("expected Loaded, got {other:?}"),
    }
}

#[test]
fn an_orientation_refusal_becomes_a_failed_state_with_verbatim_message() {
    let (mut app, rx) = open("/repo");
    let req = next_request(&rx);
    let err = StikkError::Refusal {
        message: "repository is retired format 3".into(),
    };
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::Orient(OrientRead::stamped(Err(err))),
    });
    match app.state() {
        OrientationState::Failed(msg) => assert!(msg.contains("retired format 3")),
        other => panic!("expected Failed, got {other:?}"),
    }
}

#[test]
fn a_stale_orientation_response_is_discarded_when_superseded_by_reload() {
    let (mut app, rx) = open("/repo");
    let first = next_request(&rx);
    // A refresh is requested before the first response arrives (e.g. `r` pressed immediately).
    app.reload();
    let second = next_request(&rx);
    assert_ne!(first.seq, second.seq);

    // The stale first response arrives first and must be discarded — still Loading, not Loaded.
    app.apply(Response {
        seq: first.seq,
        kind: ResponseKind::Orient(OrientRead::stamped(Ok(orientation_view(1, None, None)))),
    });
    assert!(matches!(app.state(), OrientationState::Loading));

    // The current (second) response resolves it.
    app.apply(Response {
        seq: second.seq,
        kind: ResponseKind::Orient(OrientRead::stamped(Ok(orientation_view(2, None, None)))),
    });
    match app.state() {
        OrientationState::Loaded(view) => assert_eq!(view.queued_patches, 2),
        other => panic!("expected Loaded, got {other:?}"),
    }
}

#[test]
fn glossary_overlay_toggles() {
    let (mut app, _rx) = from_state("/repo", OrientationState::Loading);
    assert!(!app.has_overlay());
    app.open_glossary();
    assert_eq!(app.top_overlay(), Some(&Overlay::Glossary));
    app.open_glossary();
    assert!(!app.has_overlay());
}

#[test]
fn back_closes_overlay_then_pops_screen_then_quits() {
    let (mut app, _rx) = from_state("/repo", OrientationState::Loading);
    app.push_screen(Screen::History {
        view: HistoryView {
            reff: "heads/main".into(),
            queued: 0,
            queued_target: None,
            blocks: vec![block("bbbb", 1, &[])],
        },
        cursor: 0,
        refreshing: None,
    });
    app.open_glossary();
    // 1) overlay closes first
    app.back();
    assert!(!app.has_overlay());
    assert!(!app.should_quit());
    // 2) then the screen pops
    app.back();
    assert!(matches!(app.focus(), Focus::Orientation(_)));
    assert!(!app.should_quit());
    // 3) then it quits at the root
    app.back();
    assert!(app.should_quit());
}

#[test]
fn back_pops_a_pending_loading_screen_the_stop_waiting_semantics() {
    // RFC 010 decision 4: leaving a view whose read is in flight is "stop waiting", not "cancel" — it
    // costs nothing but popping the placeholder; the eventual stale response is discarded (proven
    // separately below).
    let (mut app, _rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_history();
    assert!(matches!(app.focus(), Focus::Loading("history")));
    app.back();
    assert!(matches!(app.focus(), Focus::Orientation(_)));
}

#[test]
fn a_stale_history_response_is_discarded_after_navigating_away() {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_history();
    let req = next_request(&rx);
    assert!(matches!(app.focus(), Focus::Loading("history")));

    // The user leaves before the response arrives.
    app.back();
    assert!(matches!(app.focus(), Focus::Orientation(_)));

    // The now-stale response lands: nothing must be pushed, and no overlay opened for its error path
    // either — it is silently discarded, per RFC 010 §4.
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::History(Ok(two_block_history())),
    });
    assert!(matches!(app.focus(), Focus::Orientation(_)));
    assert!(!app.has_overlay());
}

#[test]
fn a_stale_history_refusal_response_is_also_discarded() {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_history();
    let req = next_request(&rx);
    app.back();

    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::History(Err(StikkError::Refusal {
            message: "ref does not exist".into(),
        })),
    });
    // No refusal overlay was opened over the (unrelated) current view, and nothing was recorded.
    assert!(!app.has_overlay());
    assert!(app.refusals().is_empty());
}

#[test]
fn a_pending_screen_shows_as_loading_until_it_resolves() {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_changes();
    assert!(matches!(app.focus(), Focus::Loading("changes")));
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::Changes(Ok(stikk_core::ChangesRead {
            view: dirty_changes(),
            history: stikk_core::RefHistory::Published,
        })),
    });
    match app.focus() {
        Focus::Changes(view, hide, _, _) => {
            assert!(!view.clean);
            assert!(!hide);
        }
        other => panic!("expected Changes, got {other:?}"),
    }
}

#[test]
fn select_from_orientation_opens_history_then_a_block() {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    // Orientation root → Select opens History for the focused ref.
    app.select_screen_or_row(); // the right arrow, which opens the selected row
    let req = next_request(&rx);
    match &req.kind {
        RequestKind::History { reff } => assert_eq!(reff, "heads/main"),
        other => panic!("expected a History request, got {other:?}"),
    }
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::History(Ok(two_block_history())),
    });
    match app.focus() {
        Focus::History(view, cursor) => {
            assert_eq!(view.blocks.len(), 2);
            assert_eq!(cursor, 0);
        }
        other => panic!("expected History, got {other:?}"),
    }

    // Select again → the tip block's detail (state present because cursor 0 is the tip).
    app.select_screen_or_row(); // the right arrow, which opens the selected row
    let req = next_request(&rx);
    match &req.kind {
        RequestKind::BlockState { is_tip, .. } => assert!(*is_tip),
        other => panic!("expected a BlockState request, got {other:?}"),
    }
    let detail = BlockDetailView {
        row: block("bbbb", 2, &["aaaa"]),
        is_tip: true,
        state: stikk_core::BlockState::Listed(StateFiles {
            target_block: "bbbb".into(),
            files: vec![stikk_prikk::StateFile::file("readme.txt", 0o100_644)],
            total_bytes: 12,
        }),
        patches: BlockPatches::Unreported(30),
    };
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::BlockState {
            reff: "heads/main".into(),
            result: Ok(detail),
        },
    });
    match app.focus() {
        Focus::BlockDetail(detail, _, _) => {
            assert!(detail.is_tip);
            assert_eq!(detail.state.listed().map(|s| s.files.len()), Some(1));
        }
        other => panic!("expected BlockDetail, got {other:?}"),
    }
}

#[test]
fn nav_down_then_select_opens_a_non_tip_block_without_state() {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_history();
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::History(Ok(two_block_history())),
    });
    app.nav_down(); // cursor 0 → 1 (the root block)
    app.select_screen_or_row(); // the right arrow, which opens the selected row
    let req = next_request(&rx);
    let RequestKind::BlockState { is_tip, row, .. } = &req.kind else {
        panic!("expected a BlockState request, got {:?}", req.kind);
    };
    assert!(!is_tip);
    let detail = BlockDetailView {
        row: row.clone(),
        is_tip: false,
        state: stikk_core::BlockState::Unreported(30),
        patches: BlockPatches::Unreported(30),
    };
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::BlockState {
            reff: "heads/main".into(),
            result: Ok(detail),
        },
    });
    match app.focus() {
        Focus::BlockDetail(detail, _, _) => {
            assert!(!detail.is_tip);
            // Below prikk 0.46 an older block's files are not reported (RFC 037 decision 2).
            assert!(detail.state.listed().is_none());
            assert_eq!(detail.row.update_seq, 1);
        }
        other => panic!("expected BlockDetail, got {other:?}"),
    }
}

#[test]
fn nav_down_is_clamped_to_the_last_block() {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_history();
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::History(Ok(two_block_history())),
    });
    app.nav_down();
    app.nav_down();
    app.nav_down(); // past the end
    match app.focus() {
        Focus::History(_, cursor) => assert_eq!(cursor, 1),
        other => panic!("expected History, got {other:?}"),
    }
}

#[test]
fn ref_picker_selects_a_ref_and_reopens_history() {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_ref_picker();
    assert!(matches!(app.top_overlay(), Some(Overlay::Loading { .. })));
    let refs_req = next_request(&rx);
    assert!(matches!(refs_req.kind, RequestKind::Refs));
    app.apply(Response {
        seq: refs_req.seq,
        kind: ResponseKind::Refs(Ok(ref_list(vec![
            stikk_prikk::RefEntry {
                name: "heads/main".into(),
                id: "x".into(),
                closed: false,
                received: false,
            },
            stikk_prikk::RefEntry {
                name: "tags/v1".into(),
                id: "y".into(),
                closed: false,
                received: false,
            },
        ]))),
    });
    assert!(matches!(app.top_overlay(), Some(Overlay::RefPicker { .. })));

    app.nav_down(); // highlight tags/v1
    enter_twice(&mut app); // pick it
    assert!(!app.has_overlay());
    assert_eq!(app.focused_ref(), Some("tags/v1"));

    let history_req = next_request(&rx);
    match &history_req.kind {
        RequestKind::History { reff } => assert_eq!(reff, "tags/v1"),
        other => panic!("expected a History request, got {other:?}"),
    }
    assert!(matches!(app.focus(), Focus::Loading("history")));
}

#[test]
fn a_history_refusal_surfaces_as_a_refusal_overlay_and_is_remembered() {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_history();
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::History(Err(StikkError::Refusal {
            message: "ref does not exist".into(),
        })),
    });
    match app.top_overlay() {
        Some(Overlay::Refusal { card, .. }) => {
            assert_eq!(card.verbatim, "ref does not exist"); // verbatim (ER-02)
            assert!(card.gloss.is_some()); // a gloss for LoadHistory
            assert!(!card.next_steps.is_empty());
        }
        other => panic!("expected a Refusal overlay, got {other:?}"),
    }
    // The root is undisturbed: no History screen was pushed (the Loading placeholder was removed).
    assert!(matches!(app.focus(), Focus::Orientation(_)));
    // And the refusal is remembered (FR-112).
    assert_eq!(app.refusals().len(), 1);
}

#[test]
fn activating_the_refresh_next_step_closes_the_overlay_and_requests_a_reload() {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_history();
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::History(Err(StikkError::Refusal {
            message: "ref does not exist".into(),
        })),
    });
    // Move to the "Refresh" next-step (LoadHistory offers: Choose another ref, Refresh) and activate.
    app.nav_down();
    app.select();
    assert!(!app.has_overlay()); // the refusal overlay closed
    // `reload()` re-requests Orientation (there is no History screen to also refresh).
    let reload_req = next_request(&rx);
    assert!(matches!(reload_req.kind, RequestKind::Orient));
    assert_eq!(app.refusals().len(), 1); // no new refusal recorded yet
}

#[test]
fn a_lock_conflict_surfaces_as_a_banner_not_an_overlay() {
    let (mut app, _rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    let err = StikkError::LockConflict {
        message: "lock held by another writer".into(),
    };
    app.surface_error(&err, OperationContext::Orient);
    assert!(!app.has_overlay());
    assert!(app.banner().unwrap().contains("another writer"));
    // Back dismisses the banner before touching screens.
    app.back();
    assert!(app.banner().is_none());
}

#[test]
fn palette_opens_and_filters() {
    let (mut app, _rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_palette();
    assert!(app.wants_text_input());
    app.input_char('h');
    app.input_char('i');
    app.input_char('s'); // "his" → History
    match app.top_overlay() {
        Some(Overlay::Palette { filter, .. }) => assert_eq!(filter, "his"),
        other => panic!("expected Palette, got {other:?}"),
    }
    app.backspace();
    match app.top_overlay() {
        Some(Overlay::Palette { filter, .. }) => assert_eq!(filter, "hi"),
        other => panic!("expected Palette, got {other:?}"),
    }
}

#[test]
fn recent_refusals_overlay_reopens_a_card() {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_history(); // will record a refusal
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::History(Err(StikkError::Refusal {
            message: "ref does not exist".into(),
        })),
    });
    app.back(); // close the card
    app.open_refusals();
    match app.top_overlay() {
        Some(Overlay::Refusals { records, .. }) => assert_eq!(records.len(), 1),
        other => panic!("expected Refusals, got {other:?}"),
    }
    app.select(); // re-open the remembered refusal
    assert!(matches!(app.top_overlay(), Some(Overlay::Refusal { .. })));
}

#[test]
fn open_changes_pushes_the_view_and_toggle_hides_untracked() {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_changes();
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::Changes(Ok(stikk_core::ChangesRead {
            view: dirty_changes(),
            history: stikk_core::RefHistory::Published,
        })),
    });
    match app.focus() {
        Focus::Changes(view, hide, _, _) => {
            assert!(!view.clean);
            assert_eq!(view.entries.len(), 2);
            assert!(!hide);
        }
        other => panic!("expected Changes, got {other:?}"),
    }
    app.toggle_untracked();
    match app.focus() {
        Focus::Changes(_, hide, _, _) => assert!(hide),
        other => panic!("expected Changes, got {other:?}"),
    }
}

#[test]
fn open_changes_error_response_surfaces_as_a_banner_not_a_screen() {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_changes();
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::Changes(Err(StikkError::NotReady {
            detail: "Worktree review needs prikk ≥ 0.28 — this prikk is 0.27.1.".into(),
        })),
    });
    // No Changes screen was pushed (the Loading placeholder was removed); the guidance is a banner
    // (inline class), not a broken screen.
    assert!(matches!(app.focus(), Focus::Orientation(_)));
    let banner = app.banner().unwrap();
    assert!(banner.contains("0.28"));
    // RFC 012 F-b: version skew must not point at signing keys — they were never the problem.
    assert!(!banner.contains("Trust & Keys"));
}

#[test]
fn a_signing_readiness_not_ready_does_not_point_at_a_nonexistent_glossary_section() {
    // RFC 018 F2: this used to append "— see Glossary → Trust & Keys", a section that does not exist
    // (`Keys` is the keybinding table). Until `FR-104`'s Trust & Keys view exists to point at, the
    // banner states `detail` plainly and directs nobody anywhere.
    let (mut app, _rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.surface_error(
        &StikkError::NotReady {
            detail: "no signing key configured".into(),
        },
        OperationContext::Other,
    );
    let banner = app.banner().unwrap();
    assert!(banner.contains("no signing key configured"));
    assert!(!banner.contains("Trust & Keys"));
    assert!(!banner.contains("Glossary"));
}

#[test]
fn reload_requests_a_fresh_orientation_and_apply_updates_it() {
    let (mut app, rx) = from_state("/repo", OrientationState::Loading);
    app.reload();
    let req = next_request(&rx);
    assert!(matches!(req.kind, RequestKind::Orient));
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::Orient(OrientRead::stamped(Ok(orientation_view(5, None, None)))),
    });
    match app.state() {
        OrientationState::Loaded(view) => assert_eq!(view.queued_patches, 5),
        other => panic!("expected Loaded, got {other:?}"),
    }
}

#[test]
fn reload_keeps_the_stale_history_view_visible_while_refreshing() {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_history();
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::History(Ok(two_block_history())),
    });
    assert!(matches!(app.focus(), Focus::History(_, _)));

    app.reload();
    // The view stays visible (never replaced by a Loading placeholder) while the refresh is pending —
    // only the `⟳ n` indicator (tested in status_bar) shows anything is happening (RFC 010 §5).
    match app.focus() {
        Focus::History(view, _) => assert_eq!(view.blocks.len(), 2),
        other => panic!("expected History (still), got {other:?}"),
    }
    let _orient_req = next_request(&rx); // reload also re-requests Orientation
    let history_req = next_request(&rx);
    match &history_req.kind {
        RequestKind::History { reff } => assert_eq!(reff, "heads/main"),
        other => panic!("expected a History request, got {other:?}"),
    }

    let refreshed = HistoryView {
        reff: "heads/main".into(),
        queued: 0,
        queued_target: None,
        blocks: vec![block("cccc", 3, &[OLDER])],
    };
    app.apply(Response {
        seq: history_req.seq,
        kind: ResponseKind::History(Ok(refreshed)),
    });
    match app.focus() {
        Focus::History(view, _) => assert_eq!(view.blocks.len(), 1),
        other => panic!("expected the refreshed History, got {other:?}"),
    }
}

#[test]
fn a_stale_history_refresh_response_leaves_the_view_untouched() {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_history();
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::History(Ok(two_block_history())),
    });

    app.reload();
    let _orient_req = next_request(&rx);
    let stale_refresh = next_request(&rx);
    // A second reload supersedes the first refresh before it resolves.
    app.reload();
    let _orient_req_2 = next_request(&rx);
    let current_refresh = next_request(&rx);
    assert_ne!(stale_refresh.seq, current_refresh.seq);

    // The stale refresh arrives first and must not touch the (still 2-block) view.
    app.apply(Response {
        seq: stale_refresh.seq,
        kind: ResponseKind::History(Ok(HistoryView {
            reff: "heads/main".into(),
            queued: 0,
            queued_target: None,
            blocks: vec![block("stale", 9, &[OLDER])],
        })),
    });
    match app.focus() {
        Focus::History(view, _) => assert_eq!(view.blocks.len(), 2),
        other => panic!("expected the original History (unaffected), got {other:?}"),
    }

    // The current refresh resolves normally.
    app.apply(Response {
        seq: current_refresh.seq,
        kind: ResponseKind::History(Ok(HistoryView {
            reff: "heads/main".into(),
            queued: 0,
            queued_target: None,
            blocks: vec![block("fresh", 4, &[OLDER])],
        })),
    });
    match app.focus() {
        Focus::History(view, _) => assert_eq!(view.blocks[0].block_id, "fresh"),
        other => panic!("expected the refreshed History, got {other:?}"),
    }
}

#[test]
fn in_flight_count_and_operations_track_running_and_finished_requests() {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    assert_eq!(app.in_flight_count(), 0);
    assert!(app.operations().is_empty());

    app.open_history();
    assert_eq!(app.in_flight_count(), 1);
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::History(Ok(two_block_history())),
    });
    assert_eq!(app.in_flight_count(), 0);
    assert_eq!(app.operations().len(), 1);
    assert_eq!(app.operations()[0].label, "history");
    assert!(matches!(
        app.operations()[0].status,
        OperationStatus::Finished { ok: true }
    ));
}

#[test]
fn a_failed_operation_is_recorded_as_finished_not_ok() {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_history();
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::History(Err(StikkError::Refusal {
            message: "ref does not exist".into(),
        })),
    });
    assert!(matches!(
        app.operations()[0].status,
        OperationStatus::Finished { ok: false }
    ));
}

#[test]
fn open_operations_snapshots_the_list_and_toggles() {
    let (mut app, _rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_history(); // one running operation
    app.open_operations();
    match app.top_overlay() {
        Some(Overlay::Operations { operations }) => assert_eq!(operations.len(), 1),
        other => panic!("expected Operations, got {other:?}"),
    }
    app.open_operations(); // toggles closed
    assert!(!app.has_overlay());
}

#[test]
fn worker_stopped_records_a_dismissible_fault() {
    let (mut app, _rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.worker_stopped();
    assert!(app.fault().is_some());
    app.back();
    assert!(app.fault().is_none());
}

fn confirmation_summary(target_name: Option<&str>) -> ConfirmationSummary {
    ConfirmationSummary {
        operation: "Test operation".to_string(),
        target_ids: vec![stikk_core::TargetId::bare("abc123")],
        counts: vec![(stikk_core::CountKind::Patches, 1)],
        capability: Some(Capability::Author),
        consequence: "Nothing real happens".to_string(),
        target_name: target_name.map(str::to_string),
        signing_key_id: None,
        signing_key_claim: stikk_core::KeyClaim::None,
        signing_key_is_published_example: false,
        branch_notice: None,
        unsound: None,
        freezes: None,
        history_notice: None,
        declaration_notices: Vec::new(),
        notices: Vec::new(),
        message_note: None,
        materializes: None,
        merge_plan: None,
        preamble: None,
        undo_plan: None,
        records: None,
        asides: Vec::new(),
    }
}

#[test]
fn a_tier_three_typed_confirmation_wants_text_input_but_tier_two_does_not() {
    let (mut app, _rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.push_overlay(Overlay::Confirmation {
        summary: Box::new(confirmation_summary(Some("heads/main"))),
        tier: Tier::ThreeTyped,
        typed: String::new(),
        error: None,
    });
    assert!(app.wants_text_input());

    app.close_overlay();
    app.push_overlay(Overlay::Confirmation {
        summary: Box::new(confirmation_summary(None)),
        tier: Tier::Two,
        typed: String::new(),
        error: None,
    });
    assert!(!app.wants_text_input());
}

#[test]
fn typing_into_a_tier_three_typed_confirmation_builds_and_erases_the_typed_name() {
    let (mut app, _rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.push_overlay(Overlay::Confirmation {
        summary: Box::new(confirmation_summary(Some("heads/main"))),
        tier: Tier::ThreeTyped,
        typed: String::new(),
        error: None,
    });
    app.input_char('h');
    app.input_char('i');
    match app.top_overlay() {
        Some(Overlay::Confirmation { typed, .. }) => assert_eq!(typed, "hi"),
        other => panic!("expected Confirmation, got {other:?}"),
    }
    app.backspace();
    match app.top_overlay() {
        Some(Overlay::Confirmation { typed, .. }) => assert_eq!(typed, "h"),
        other => panic!("expected Confirmation, got {other:?}"),
    }
}

#[test]
fn typing_into_a_tier_two_confirmation_does_nothing() {
    // Only tier-3-typed collects typed input (RFC 013 §6); tiers 2/3 take a plain yes/no.
    let (mut app, _rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.push_overlay(Overlay::Confirmation {
        summary: Box::new(confirmation_summary(None)),
        tier: Tier::Three,
        typed: String::new(),
        error: None,
    });
    app.input_char('x');
    match app.top_overlay() {
        Some(Overlay::Confirmation { typed, .. }) => assert!(typed.is_empty()),
        other => panic!("expected Confirmation, got {other:?}"),
    }
}

#[test]
fn nav_up_and_down_do_not_panic_or_move_anything_on_a_confirmation_overlay() {
    // A confirmation is a single prompt, not a list — nav keys must be safely absorbed as no-ops.
    let (mut app, _rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.push_overlay(Overlay::Confirmation {
        summary: Box::new(confirmation_summary(Some("heads/main"))),
        tier: Tier::ThreeTyped,
        typed: "partial".to_string(),
        error: None,
    });
    app.nav_up();
    app.nav_down();
    match app.top_overlay() {
        Some(Overlay::Confirmation { typed, .. }) => assert_eq!(typed, "partial"),
        other => panic!("expected Confirmation unchanged, got {other:?}"),
    }
}

#[test]
fn select_on_a_confirmation_overlay_with_no_pending_commit_is_a_defensive_no_op() {
    // RFC 014 §3 wires `select()` to `App`'s own `pending_commit` state; a `Confirmation` overlay
    // pushed directly (as every other test in this file does, bypassing the real preview flow) has no
    // such state, so `select()` must not panic or silently dismiss it — there is nothing to confirm.
    let (mut app, _rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.push_overlay(Overlay::Confirmation {
        summary: Box::new(confirmation_summary(None)),
        tier: Tier::Two,
        typed: String::new(),
        error: None,
    });
    app.select();
    assert!(app.has_overlay(), "select() must not silently dismiss it");
}

// RFC 014 §3: the commit flow, end to end through `App`.

fn dirty_worktree_status() -> WorktreeStatus {
    WorktreeStatus {
        refused_declarations: None,
        reff: "heads/main".to_string(),
        clean: false,
        tracked: 1,
        unchanged: 0,
        missing: 0,
        modified: 1,
        untracked: 0,
        unsupported: 0,
        refused: None,
        entries: Vec::new(),
        queued_elsewhere: None,
        declarations: Vec::new(),
        skipped: Vec::new(),
    }
}

fn commit_backend() -> NullBackend {
    NullBackend::supported()
        .with_orientation(Orientation {
            interrupted_materialization: None,
            queued_patches: 0,
            queued_target: None,
            main_ref_state: None,
            trailing_partial_wal_bytes: 0,
            active_patch_warning: None,
            current_branch: stikk_model::CurrentBranch::NotReported,
        })
        .with_worktree_status(dirty_worktree_status())
}

#[test]
fn begin_commit_opens_the_message_prompt_when_author_ready() {
    let (mut app, _rx) = from_state("/repo", loaded(author_orientation_view()));
    app.begin_commit();
    match app.top_overlay() {
        Some(Overlay::CommitMessage { reff, typed, .. }) => {
            assert_eq!(reff, "heads/main");
            assert!(typed.is_empty());
        }
        other => panic!("expected CommitMessage, got {other:?}"),
    }
}

#[test]
fn begin_commit_refuses_with_a_banner_when_not_author_ready() {
    let (mut app, _rx) = from_state(
        "/repo",
        loaded(orientation_view(0, None, None)), // Viewer: no signing readiness
    );
    app.begin_commit();
    assert!(!app.has_overlay(), "no message prompt should open");
    assert!(
        app.banner()
            .is_some_and(|b| b.contains("needs AUTHOR signing readiness"))
    );
}

#[test]
fn submitting_an_empty_commit_message_does_nothing() {
    let (mut app, rx) = from_state("/repo", loaded(author_orientation_view()));
    app.begin_commit();
    app.select(); // Enter with an empty typed field
    assert!(
        matches!(app.top_overlay(), Some(Overlay::CommitMessage { .. })),
        "the prompt must stay open — UD-01 requires a non-empty message"
    );
    assert!(
        rx.try_recv().is_err(),
        "no preview request without a message"
    );
}

#[test]
fn submitting_a_commit_message_dispatches_a_preview_request_and_shows_loading() {
    let (mut app, rx) = from_state("/repo", loaded(author_orientation_view()));
    app.begin_commit();
    app.input_char('h');
    app.input_char('i');
    app.select();
    let req = next_request(&rx);
    assert!(matches!(req.kind, RequestKind::CommitPreview { reff, .. } if reff == "heads/main"));
    assert!(matches!(
        app.top_overlay(),
        Some(Overlay::Loading {
            what: "commit preview",
            ..
        })
    ));
}

#[test]
fn a_blocked_commit_preview_shows_a_banner_and_closes_the_overlay() {
    let (mut app, rx) = from_state("/repo", loaded(author_orientation_view()));
    app.begin_commit();
    app.input_char('x');
    app.select();
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::CommitPreview(Ok(CommitPreviewOutcome::Blocked(
            "the worktree matches this ref's replay baseline — there is nothing to commit"
                .to_string(),
        ))),
    });
    assert!(!app.has_overlay());
    assert!(
        app.banner()
            .is_some_and(|b| b.contains("nothing to commit"))
    );
}

#[test]
fn a_ready_commit_preview_opens_the_confirmation_overlay_with_the_restated_summary() {
    let (mut app, rx) = from_state("/repo", loaded(author_orientation_view()));
    app.begin_commit();
    app.input_char('x');
    app.select();
    let req = next_request(&rx);
    let backend = commit_backend();
    let outcome = commit_preview(
        &backend,
        std::path::Path::new("/repo"),
        "heads/main",
        &a_message(),
    )
    .expect("a scripted backend's preview always succeeds");
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::CommitPreview(Ok(outcome)),
    });
    match app.top_overlay() {
        Some(Overlay::Confirmation { summary, tier, .. }) => {
            assert_eq!(*tier, Tier::Two);
            assert!(summary.target_ids.iter().any(|t| t.id == "heads/main"));
        }
        other => panic!("expected Confirmation, got {other:?}"),
    }
}

#[test]
fn confirming_a_commit_dispatches_confirm_execute_and_a_success_shows_the_result_verbatim() {
    let (mut app, rx) = from_state("/repo", loaded(author_orientation_view()));
    app.begin_commit();
    app.input_char('x');
    read_the_card(&mut app);
    app.select(); // message step -> preview request
    let preview_req = next_request(&rx);
    let backend = commit_backend();
    let outcome = commit_preview(
        &backend,
        std::path::Path::new("/repo"),
        "heads/main",
        &a_message(),
    )
    .expect("preview succeeds");
    app.apply(Response {
        seq: preview_req.seq,
        kind: ResponseKind::CommitPreview(Ok(outcome)),
    });

    read_the_card(&mut app);

    app.select(); // confirm step -> confirm+execute request
    let confirm_req = next_request(&rx);
    assert!(matches!(
        confirm_req.kind,
        RequestKind::CommitConfirmExecute { .. }
    ));
    assert!(matches!(
        app.top_overlay(),
        Some(Overlay::Loading { what: "commit", .. })
    ));

    let result = CommitResult {
        baseline_ref: "heads/main".to_string(),
        patch_id: "1".repeat(64),
        wal_sequence: 1,
        operations: 1,
        referenced_blobs: 1,
        text_edits: 0,
        changes: Vec::new(),
        notes: vec!["note: a note prikk printed".to_string()],
    };
    app.apply(Response {
        seq: confirm_req.seq,
        kind: ResponseKind::CommitConfirmExecute(Ok(Outcome {
            operation: "commit".to_string(),
            result: result.clone(),
        })),
    });
    match app.top_overlay() {
        Some(Overlay::CommitResult { result: shown }) => assert_eq!(shown, &result),
        other => panic!("expected CommitResult, got {other:?}"),
    }
    // A successful commit refreshes Orientation so the queue count updates.
    let orient_req = next_request(&rx);
    assert!(matches!(orient_req.kind, RequestKind::Orient));
}

#[test]
fn a_failed_commit_confirm_execute_surfaces_through_present_not_silently() {
    let (mut app, rx) = from_state("/repo", loaded(author_orientation_view()));
    app.begin_commit();
    app.input_char('x');
    read_the_card(&mut app);
    app.select();
    let preview_req = next_request(&rx);
    let backend = commit_backend();
    let outcome = commit_preview(
        &backend,
        std::path::Path::new("/repo"),
        "heads/main",
        &a_message(),
    )
    .expect("preview succeeds");
    app.apply(Response {
        seq: preview_req.seq,
        kind: ResponseKind::CommitPreview(Ok(outcome)),
    });
    read_the_card(&mut app);
    app.select();
    let confirm_req = next_request(&rx);
    app.apply(Response {
        seq: confirm_req.seq,
        kind: ResponseKind::CommitConfirmExecute(Err(StikkError::CrossRef {
            message: "lock conflict: active WAL is owned by heads/main; requested ref heads/other"
                .to_string(),
        })),
    });
    match app.top_overlay() {
        Some(Overlay::Refusal { card, .. }) => {
            assert!(card.verbatim.contains("active WAL is owned by"));
        }
        other => panic!("expected a Refusal-shaped overlay for CrossRef, got {other:?}"),
    }
}

#[test]
fn back_on_the_message_prompt_clears_the_pending_commit() {
    let (mut app, _rx) = from_state("/repo", loaded(author_orientation_view()));
    app.begin_commit();
    app.input_char('x');
    app.back();
    assert!(!app.has_overlay());
    // Re-opening and submitting a fresh message must still work — nothing from the abandoned attempt
    // lingers to interfere.
    app.begin_commit();
    assert!(matches!(
        app.top_overlay(),
        Some(Overlay::CommitMessage { .. })
    ));
}

fn seal_backend() -> NullBackend {
    NullBackend::supported()
        .with_orientation(Orientation {
            interrupted_materialization: None,
            queued_patches: 1,
            queued_target: Some("heads/main".to_string()),
            main_ref_state: None,
            trailing_partial_wal_bytes: 0,
            active_patch_warning: None,
            current_branch: stikk_model::CurrentBranch::NotReported,
        })
        // Seal reads the queue for its blocks and count (RFC 028 decision 4).
        .with_queue(stikk_prikk::QueueReport::Unreported {
            count: 1,
            target: Some("heads/main".to_string()),
        })
}

#[test]
fn begin_seal_dispatches_a_preview_request_when_maintainer_ready() {
    let (mut app, rx) = from_state(
        "/repo",
        loaded(maintainer_orientation_view(1, Some("heads/main"))),
    );
    app.begin_seal();
    let req = next_request(&rx);
    assert!(matches!(req.kind, RequestKind::SealPreview { reff } if reff == "heads/main"));
    assert!(matches!(
        app.top_overlay(),
        Some(Overlay::Loading {
            what: "seal preview",
            ..
        })
    ));
}

#[test]
fn begin_seal_refuses_with_a_banner_when_not_maintainer_ready() {
    let (mut app, _rx) = from_state(
        "/repo",
        loaded(author_orientation_view()), // AUTHOR only — not enough for seal's tier 3
    );
    app.begin_seal();
    assert!(!app.has_overlay(), "no preview should be requested");
    assert!(
        app.banner()
            .is_some_and(|b| b.contains("needs MAINTAINER signing readiness"))
    );
}

#[test]
fn a_blocked_seal_preview_shows_a_banner_and_closes_the_overlay() {
    let (mut app, rx) = from_state(
        "/repo",
        loaded(maintainer_orientation_view(0, None)), // empty queue
    );
    app.begin_seal();
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::SealPreview(Ok(SealPreviewOutcome::Blocked(
            "nothing is queued for this ref — there is nothing to seal".to_string(),
        ))),
    });
    assert!(!app.has_overlay());
    assert!(app.banner().is_some_and(|b| b.contains("nothing to seal")));
}

#[test]
fn a_ready_seal_preview_opens_the_confirmation_overlay_at_tier_three() {
    let (mut app, rx) = from_state(
        "/repo",
        loaded(maintainer_orientation_view(1, Some("heads/main"))),
    );
    app.begin_seal();
    let req = next_request(&rx);
    let backend = seal_backend();
    let outcome = seal_preview(&backend, std::path::Path::new("/repo"), "heads/main")
        .expect("a scripted backend's preview always succeeds");
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::SealPreview(Ok(outcome)),
    });
    match app.top_overlay() {
        Some(Overlay::Confirmation { summary, tier, .. }) => {
            assert_eq!(*tier, Tier::Three);
            assert!(summary.target_ids.iter().any(|t| t.id == "heads/main"));
        }
        other => panic!("expected Confirmation, got {other:?}"),
    }
}

/// The acceptance-critical sequencing test (RFC 016 §8): confirming does **not** dispatch
/// confirm+execute directly — it opens the consent step, and only the consent step's own `Enter`,
/// with `acknowledged` true, dispatches anything.
#[test]
fn confirming_a_seal_opens_consent_not_confirm_execute() {
    let (mut app, rx) = from_state(
        "/repo",
        loaded(maintainer_orientation_view(1, Some("heads/main"))),
    );
    app.begin_seal();
    let preview_req = next_request(&rx);
    let backend = seal_backend();
    let outcome = seal_preview(&backend, std::path::Path::new("/repo"), "heads/main")
        .expect("preview succeeds");
    app.apply(Response {
        seq: preview_req.seq,
        kind: ResponseKind::SealPreview(Ok(outcome)),
    });

    read_the_card(&mut app);

    app.select(); // the confirmation's own Enter — the ceremony's first act
    match app.top_overlay() {
        Some(Overlay::SealConsent { reff, acknowledged }) => {
            assert_eq!(reff, "heads/main");
            assert!(
                !acknowledged,
                "must start unacknowledged — cannot be defaulted"
            );
        }
        other => panic!("expected SealConsent, got {other:?}"),
    }
    assert!(
        rx.try_recv().is_err(),
        "no confirm+execute request before the consent act"
    );
}

#[test]
fn an_unacknowledged_enter_on_consent_does_nothing() {
    let (mut app, rx) = from_state(
        "/repo",
        loaded(maintainer_orientation_view(1, Some("heads/main"))),
    );
    app.begin_seal();
    let preview_req = next_request(&rx);
    let backend = seal_backend();
    let outcome = seal_preview(&backend, std::path::Path::new("/repo"), "heads/main")
        .expect("preview succeeds");
    app.apply(Response {
        seq: preview_req.seq,
        kind: ResponseKind::SealPreview(Ok(outcome)),
    });
    read_the_card(&mut app);
    app.select(); // -> SealConsent, unacknowledged
    read_the_card(&mut app);
    app.select(); // Enter again, still unacknowledged
    assert!(
        matches!(app.top_overlay(), Some(Overlay::SealConsent { .. })),
        "the consent step must stay open"
    );
    assert!(
        rx.try_recv().is_err(),
        "an unacknowledged Enter must dispatch nothing — this is the whole point of the step"
    );
}

#[test]
fn toggling_then_confirming_consent_dispatches_confirm_execute() {
    let (mut app, rx) = from_state(
        "/repo",
        loaded(maintainer_orientation_view(1, Some("heads/main"))),
    );
    app.begin_seal();
    let preview_req = next_request(&rx);
    let backend = seal_backend();
    let outcome = seal_preview(&backend, std::path::Path::new("/repo"), "heads/main")
        .expect("preview succeeds");
    app.apply(Response {
        seq: preview_req.seq,
        kind: ResponseKind::SealPreview(Ok(outcome)),
    });
    read_the_card(&mut app);
    app.select(); // -> SealConsent
    app.toggle_seal_consent();
    match app.top_overlay() {
        Some(Overlay::SealConsent { acknowledged, .. }) => assert!(*acknowledged),
        other => panic!("expected SealConsent, got {other:?}"),
    }
    read_the_card(&mut app);
    app.select(); // consent's own Enter — the ceremony's second act
    let confirm_req = next_request(&rx);
    assert!(matches!(
        confirm_req.kind,
        RequestKind::SealConfirmExecute { .. }
    ));
    assert!(matches!(
        app.top_overlay(),
        Some(Overlay::Loading { what: "seal", .. })
    ));
}

#[test]
fn a_successful_seal_shows_the_result_verbatim_and_refreshes_orientation() {
    let (mut app, rx) = from_state(
        "/repo",
        loaded(maintainer_orientation_view(1, Some("heads/main"))),
    );
    app.begin_seal();
    let preview_req = next_request(&rx);
    let backend = seal_backend();
    let outcome = seal_preview(&backend, std::path::Path::new("/repo"), "heads/main")
        .expect("preview succeeds");
    app.apply(Response {
        seq: preview_req.seq,
        kind: ResponseKind::SealPreview(Ok(outcome)),
    });
    read_the_card(&mut app);
    app.select();
    app.toggle_seal_consent();
    read_the_card(&mut app);
    app.select();
    let confirm_req = next_request(&rx);

    let result = SealResult {
        patches: 1,
        block_id: "1".repeat(64),
        reff: "heads/main".to_string(),
        ref_state: "2".repeat(64),
        notes: vec!["note: audit plugins remain later PRs".to_string()],
    };
    app.apply(Response {
        seq: confirm_req.seq,
        kind: ResponseKind::SealConfirmExecute(Ok(Outcome {
            operation: "seal".to_string(),
            result: result.clone(),
        })),
    });
    match app.top_overlay() {
        Some(Overlay::SealResult { result: shown }) => assert_eq!(shown, &result),
        other => panic!("expected SealResult, got {other:?}"),
    }
    let orient_req = next_request(&rx);
    assert!(matches!(orient_req.kind, RequestKind::Orient));
}

#[test]
fn a_trust_refusal_mid_ceremony_surfaces_with_adoption_guidance() {
    // RFC 016 §9 (corrected in review v2, C1): the trust refusal must reach the ceremony as `NotReady`
    // with adoption guidance in a `RefusalOverlay` it can actually be read in — not a `NotReady` bare
    // detail, and not the cramped one-line banner v1 shipped, which cut the guidance off entirely.
    let (mut app, rx) = from_state(
        "/repo",
        loaded(maintainer_orientation_view(1, Some("heads/main"))),
    );
    app.begin_seal();
    let preview_req = next_request(&rx);
    let backend = seal_backend();
    let outcome = seal_preview(&backend, std::path::Path::new("/repo"), "heads/main")
        .expect("preview succeeds");
    app.apply(Response {
        seq: preview_req.seq,
        kind: ResponseKind::SealPreview(Ok(outcome)),
    });
    read_the_card(&mut app);
    app.select();
    app.toggle_seal_consent();
    read_the_card(&mut app);
    app.select();
    let confirm_req = next_request(&rx);
    app.apply(Response {
        seq: confirm_req.seq,
        kind: ResponseKind::SealConfirmExecute(Err(StikkError::NotReady {
            detail: "invalid signature: maintainer signer key id x is not trusted by policy"
                .to_string(),
        })),
    });
    assert!(app.banner().is_none());
    match app.top_overlay() {
        Some(Overlay::Refusal { card, .. }) => {
            assert!(card.verbatim.contains("is not trusted by policy"));
            assert!(card.gloss.as_deref().is_some_and(|g| g.contains("adopted")));
        }
        other => panic!("expected a Refusal-shaped overlay for the trust refusal, got {other:?}"),
    }
}

#[test]
fn back_on_the_consent_step_clears_the_pending_seal() {
    let (mut app, rx) = from_state(
        "/repo",
        loaded(maintainer_orientation_view(1, Some("heads/main"))),
    );
    app.begin_seal();
    let preview_req = next_request(&rx);
    let backend = seal_backend();
    let outcome = seal_preview(&backend, std::path::Path::new("/repo"), "heads/main")
        .expect("preview succeeds");
    app.apply(Response {
        seq: preview_req.seq,
        kind: ResponseKind::SealPreview(Ok(outcome)),
    });
    app.select(); // -> SealConsent
    app.back();
    assert!(!app.has_overlay());
    // Re-opening must still work — nothing from the abandoned attempt lingers to interfere.
    app.begin_seal();
    let second_req = next_request(&rx);
    assert!(matches!(second_req.kind, RequestKind::SealPreview { .. }));
}

#[test]
fn a_would_refuse_commit_preview_opens_an_overlay_not_a_banner() {
    // RFC 027 decision 5: the refused entries need a path and a reason each — not the one-line banner,
    // and not `present()`, since nothing was attempted.
    let (mut app, rx) = from_state("/repo", loaded(author_orientation_view()));
    app.begin_commit();
    app.input_char('x');
    app.select();
    let req = next_request(&rx);
    let paths = vec![stikk_core::RefusedPath {
        kind: ChangeKind::Untracked,
        path: "link.txt".into(),
        reason: "precondition not met: link.txt: worktree symlink authoring is out of scope".into(),
    }];
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::CommitPreview(Ok(CommitPreviewOutcome::WouldRefuse(paths.clone()))),
    });
    assert!(
        matches!(app.top_overlay(), Some(Overlay::CommitWouldRefuse { paths: shown }) if *shown == paths),
        "expected the would-refuse overlay, got {:?}",
        app.top_overlay()
    );
    assert!(app.banner().is_none(), "not the banner");
    // Nothing to confirm: dismissing it leaves no pending commit and no overlay.
    app.back();
    assert!(!app.has_overlay());
}

// ---------------------------------------------------------------------------------------------
// RFC 029 Handoff B §2 and §4: where focus starts, and what happens without one.
// ---------------------------------------------------------------------------------------------

use stikk_model::{CurrentBranch, RefName};

/// One of `App`'s user-facing actions, as a key or the palette reaches it.
type AppAction = fn(&mut App);

fn branch(name: &str) -> CurrentBranch {
    CurrentBranch::Branch(RefName::parse(name).expect("a valid ref name"))
}

/// An author- and maintainer-ready view (so the capability check passes and only focus is under test),
/// with prikk's current branch and whether `heads/main` is published.
fn view_on(current: CurrentBranch, main_published: bool) -> stikk_core::OrientationView {
    let mut view = maintainer_orientation_view(0, None);
    view.current_branch = current;
    if !main_published {
        view.main_ref_state = None;
    }
    view
}

/// Open an app and answer its first Orientation read with `result`.
fn open_with_first_read(
    result: stikk_model::Result<stikk_core::OrientationView>,
) -> (App, mpsc::Receiver<Request>) {
    let (mut app, rx) = open("/repo");
    assert_eq!(app.ref_focus(), &RefFocus::Pending);
    let req = next_request(&rx);
    assert!(matches!(req.kind, RequestKind::Orient));
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::Orient(OrientRead::stamped(result)),
    });
    (app, rx)
}

fn answer_reload(app: &mut App, rx: &mpsc::Receiver<Request>, view: stikk_core::OrientationView) {
    app.reload();
    let req = next_request(rx);
    assert!(matches!(req.kind, RequestKind::Orient));
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::Orient(OrientRead::stamped(Ok(view))),
    });
}

/// **Read the card on top the way a reader does: by looking at it** (RFC 060 decision 3).
///
/// A confirmation is offered only once its whole text has been on screen, and the renderer is what
/// latches that — so a test that presses `Enter` without ever drawing the card is a reader who
/// confirmed with their eyes shut, and `select` rightly does nothing. At 80 × 24 every card in these
/// tests fits, so one draw is all it takes.
/// **Enter, then Enter** — what `Enter` alone did before RFC 061 decision 3: the first opens the
/// action list for the selected row, and the second runs its first entry, which is the row's own
/// open action.
fn enter_twice(app: &mut App) {
    app.select();
    app.select();
}

/// **The one helper the move reimplements** (RFC 067 Handoff B §2; flagged in the request).
///
/// It used to draw the card at 80 x 24, because drawing was what latched *"read to the end"*. There
/// is nothing to draw with in this crate, and that is the point of RFC 067: the program learns what
/// the reader saw only by being told. So it tells the program directly, which is exactly what the
/// run loop does after a draw that put the whole card on screen.
///
/// Every test that calls it is unchanged. The tests that prove the drawing and the program agree
/// about this live in `stikk-tui`, where both halves exist (`wiring::the_two_latches_agree_*`).
fn read_the_card(app: &mut App) {
    // Nothing on top is nothing to read: the key under test is then a screen's, not a card's.
    if let Some(surface) = app.reading_surface() {
        app.report_reading(Reading {
            surface,
            more_above: false,
            at_end: true,
        });
    }
}

/// A `RefList` with no unpublished current branch reported — the shape every test here used
/// before RFC 037, so each one keeps asserting exactly what it asserted.
fn ref_list(refs: Vec<stikk_prikk::RefEntry>) -> stikk_core::RefList {
    stikk_core::RefList {
        refs,
        unpublished_current: stikk_prikk::UnpublishedBranch::NotReported,
    }
}

fn ref_entry(name: &str) -> stikk_prikk::RefEntry {
    stikk_prikk::RefEntry {
        name: name.into(),
        id: "x".into(),
        closed: false,
        received: false,
    }
}

#[test]
fn the_first_read_focuses_the_branch_prikk_names() {
    let (app, rx) = open_with_first_read(Ok(view_on(branch("heads/dev"), true)));
    assert_eq!(app.focused_ref(), Some("heads/dev"));
    assert!(
        rx.try_recv().is_err(),
        "a branch prikk names opens no picker"
    );
    assert!(!app.has_overlay());
}

#[test]
fn a_branch_prikk_names_is_followed_even_when_unpublished() {
    // A fresh 0.42 repository: `current branch: heads/main` beside `heads/main RefState: <not published>`.
    let (app, rx) = open_with_first_read(Ok(view_on(branch("heads/main"), false)));
    assert_eq!(app.focused_ref(), Some("heads/main"));
    assert!(
        rx.try_recv().is_err(),
        "no fallback when prikk names a branch"
    );
}

#[test]
fn not_reported_focuses_heads_main_only_when_published_and_otherwise_opens_the_picker() {
    let (app, rx) = open_with_first_read(Ok(view_on(CurrentBranch::NotReported, true)));
    assert_eq!(app.focused_ref(), Some("heads/main"));
    assert!(rx.try_recv().is_err());

    let (app, rx) = open_with_first_read(Ok(view_on(CurrentBranch::NotReported, false)));
    assert_eq!(app.ref_focus(), &RefFocus::Unfocused);
    assert!(matches!(next_request(&rx).kind, RequestKind::Refs));
    assert!(matches!(
        app.top_overlay(),
        Some(Overlay::Loading { what: "refs", .. })
    ));
}

#[test]
fn a_pick_made_while_pending_survives_the_first_read() {
    let (mut app, rx) = open("/repo");
    let orient_req = next_request(&rx);
    app.open_ref_picker();
    let refs_req = next_request(&rx);
    app.apply(Response {
        seq: refs_req.seq,
        kind: ResponseKind::Refs(Ok(ref_list(vec![ref_entry("tags/v1")]))),
    });
    enter_twice(&mut app);
    assert_eq!(app.focused_ref(), Some("tags/v1"));
    assert!(matches!(
        next_request(&rx).kind,
        RequestKind::History { .. }
    ));

    app.apply(Response {
        seq: orient_req.seq,
        kind: ResponseKind::Orient(OrientRead::stamped(Ok(view_on(branch("heads/dev"), true)))),
    });
    assert_eq!(
        app.focused_ref(),
        Some("tags/v1"),
        "the first read resolves nothing"
    );
}

#[test]
fn a_failed_first_read_leaves_focus_pending_and_a_later_success_resolves_it() {
    let (mut app, rx) = open_with_first_read(Err(StikkError::Refusal {
        message: "repository is locked".into(),
    }));
    assert_eq!(app.ref_focus(), &RefFocus::Pending);
    assert!(rx.try_recv().is_err());
    answer_reload(&mut app, &rx, view_on(branch("heads/dev"), true));
    assert_eq!(app.focused_ref(), Some("heads/dev"));
}

#[test]
fn without_a_focused_ref_every_focus_needing_action_dispatches_nothing_and_says_why() {
    let (mut app, rx) = open_with_first_read(Ok(view_on(CurrentBranch::NotReported, false)));
    assert!(matches!(next_request(&rx).kind, RequestKind::Refs));
    app.back(); // the picker's loading placeholder: escaping it leaves focus unfocused
    assert_eq!(app.ref_focus(), &RefFocus::Unfocused);

    // **Not `Enter` any more** (RFC 061 decision 3): `Enter` at the root opens the list of what can
    // be done, where the right arrow is the one that opens History.
    let actions: [(&str, AppAction); 5] = [
        (
            "History (the right arrow at the root)",
            App::select_screen_or_row,
        ),
        ("History (the palette's target)", App::open_history),
        ("Changes (w)", App::open_changes),
        ("commit (C)", App::begin_commit),
        ("seal (S)", App::begin_seal),
    ];
    for (label, act) in actions {
        act(&mut app);
        assert_eq!(
            app.banner(),
            Some(stikk_core::no_focused_ref_reason().as_str()),
            "{label}"
        );
        assert!(rx.try_recv().is_err(), "{label} dispatched a request");
        assert!(!app.has_overlay(), "{label} opened an overlay");
        assert!(matches!(app.focus(), Focus::Orientation(_)), "{label}");
        app.back(); // dismiss the banner
    }

    app.open_palette();
    let Some(Overlay::Palette {
        readiness,
        ref_focused,
        ..
    }) = app.top_overlay()
    else {
        panic!("expected the palette");
    };
    let (readiness, ref_focused) = (*readiness, *ref_focused);
    assert!(!ref_focused);
    for command in stikk_core::actions::all() {
        let expected = matches!(
            command.id,
            "view.history" | "view.changes" | "op.commit" | "op.seal" | "block.undo"
        )
        .then(stikk_core::no_focused_ref_reason);
        assert_eq!(
            command.unavailable_reason(readiness, ref_focused),
            expected,
            "{}",
            command.id
        );
    }
    // And the palette's Enter runs nothing it lists as disabled. **`worktree` is the filter**
    // (RFC 061 decision 1): it leaves only the two entries that need a focused ref, where `his` used
    // to leave one and now also matches *"Open its history"*, *"Undo this block"* and the rest of a
    // catalog that lists every action.
    for ch in "worktree".chars() {
        app.input_char(ch);
    }
    app.select();
    assert!(rx.try_recv().is_err(), "the palette ran a disabled command");
    assert!(matches!(app.top_overlay(), Some(Overlay::Palette { .. })));
}

// ---------------------------------------------------------------------------------------------
// RFC 028 Handoff A §6: the Queue screen.
// ---------------------------------------------------------------------------------------------

fn queue_view_with(heading: &str) -> stikk_core::QueueView {
    stikk_core::QueueView {
        heading: heading.to_string(),
        thresholds: Vec::new(),
        // Four patches, so the selection RFC 035 §4.2 added has somewhere to move.
        patches: (1..=4)
            .map(|i| stikk_core::QueuedPatchView {
                id: format!("{i:064x}"),
                message: Some(format!("patch {i}")),
                detail_message: stikk_core::PatchMessageState::Text(format!("patch {i}")),
                operations: vec![format!("create-file p{i}.txt")],
            })
            .collect(),
        foot: None,
        head: None,
    }
}

#[test]
fn the_queue_opens_without_a_focused_ref() {
    // Unfocused: the first read named no branch and nothing is published.
    let (mut app, rx) = open_with_first_read(Ok(view_on(CurrentBranch::NotReported, false)));
    assert!(matches!(next_request(&rx).kind, RequestKind::Refs));
    app.back();
    assert_eq!(app.focused_ref(), None);

    app.open_queue();
    assert_eq!(app.banner(), None, "the queue needs no focused ref");
    let req = next_request(&rx);
    assert!(matches!(req.kind, RequestKind::Queue));
    assert!(matches!(app.focus(), Focus::Loading("queue")));
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::Queue(Ok(queue_view_with("Nothing is queued."))),
    });
    match app.focus() {
        Focus::Queue(view, _, _) => assert_eq!(view.heading, "Nothing is queued."),
        other => panic!("expected the Queue view, got {other:?}"),
    }

    // The palette lists it available with no focused ref.
    let queue = stikk_core::actions::all()
        .iter()
        .find(|c| c.id == "view.queue")
        .expect("view.queue is registered");
    // **`p`, as of RFC 061 decision 2** — it was `Q`, whose lower case meant *back*.
    assert_eq!(queue.key, Some(stikk_core::Key::Letter('p')));
    assert_eq!(queue.unavailable_reason(Readiness::none(), false), None);
}

#[test]
fn refreshing_the_queue_keeps_its_view_visible_until_the_new_one_arrives() {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_queue();
    let first = next_request(&rx);
    app.apply(Response {
        seq: first.seq,
        kind: ResponseKind::Queue(Ok(queue_view_with("1 patch(es) queued for heads/main"))),
    });

    app.reload();
    let mut requests = vec![next_request(&rx), next_request(&rx)];
    requests.sort_by_key(|r| matches!(r.kind, RequestKind::Queue));
    let refresh = requests.pop().unwrap();
    assert!(matches!(refresh.kind, RequestKind::Queue));
    match app.focus() {
        Focus::Queue(view, _, _) => assert_eq!(view.heading, "1 patch(es) queued for heads/main"),
        other => panic!("the old view stays while refreshing, got {other:?}"),
    }
    app.apply(Response {
        seq: refresh.seq,
        kind: ResponseKind::Queue(Ok(queue_view_with("2 patch(es) queued for heads/main"))),
    });
    match app.focus() {
        Focus::Queue(view, _, _) => assert_eq!(view.heading, "2 patch(es) queued for heads/main"),
        other => panic!("expected the refreshed Queue view, got {other:?}"),
    }
}

#[test]
fn up_and_down_move_the_queues_selection_and_a_refresh_keeps_it() {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_queue();
    let first = next_request(&rx);
    app.apply(Response {
        seq: first.seq,
        kind: ResponseKind::Queue(Ok(queue_view_with("12 patch(es) queued for heads/main"))),
    });
    // RFC 035 §4.2: `↑`/`↓` move the **selection** now, and the renderer scrolls to follow it. The
    // offset is no longer something a key sets directly, so it stays where the last render left it.
    let cursor = |app: &App| match app.focus() {
        Focus::Queue(_, _, cursor) => cursor,
        other => panic!("expected the Queue view, got {other:?}"),
    };
    assert_eq!(cursor(&app), 0);
    app.nav_down();
    app.nav_down();
    app.nav_down();
    app.nav_up();
    assert_eq!(
        cursor(&app),
        2,
        "three down, one up, over the listed patches"
    );

    app.reload();
    let mut requests = vec![next_request(&rx), next_request(&rx)];
    requests.sort_by_key(|r| matches!(r.kind, RequestKind::Queue));
    let refresh = requests.pop().unwrap();
    app.apply(Response {
        seq: refresh.seq,
        kind: ResponseKind::Queue(Ok(queue_view_with("13 patch(es) queued for heads/main"))),
    });
    assert_eq!(
        cursor(&app),
        2,
        "a refresh keeps the selection; the next render scrolls to it"
    );
}

// ---------------------------------------------------------------------------------------------
// RFC 035 — Patch detail: where it opens from, what it spawns, and what `v` and `r` do.
// ---------------------------------------------------------------------------------------------

const RFC035_PATCH_ONE: &str = "4db1669a176b64136838975ef7e2724e2161ad78b89c6dabc4efa24cd6818f66";
const RFC035_PATCH_TWO: &str = "c23a5d7d4d5d639b3e41e76806158e4bc475f113f3ed85858501010c2d830999";

fn rfc035_shown(id: &str, path: &str) -> stikk_prikk::ShownPatch {
    stikk_prikk::ShownPatch {
        patch_id: id.to_string(),
        queued: false,
        operations: vec![stikk_prikk::PatchOperation {
            kind: "edit-text".to_string(),
            paths: vec![stikk_prikk::QueuedPath::Path(path.to_string())],
            content: stikk_prikk::OperationContent::TextEdit {
                old_span: String::new(),
                replacement: "more\n".to_string(),
            },
            raw: "{\n  \"kind\": \"edit-text\"\n}".to_string(),
        }],
    }
}

/// A Block detail whose report holds two patches, as prikk answers `show <block-id>` (A1 F7).
fn rfc035_block_detail() -> BlockDetailView {
    let mut row = block("bbbb", 2, &["aaaa"]);
    row.patches = 2;
    row.messages = vec![stikk_prikk::PatchMessage {
        patch_id: RFC035_PATCH_TWO.to_string(),
        message: "patch two".to_string(),
    }];
    BlockDetailView {
        row,
        is_tip: true,
        state: stikk_core::BlockState::Unreported(30),
        patches: BlockPatches::Listed(vec![
            stikk_core::BlockPatchRow {
                patch: rfc035_shown(RFC035_PATCH_ONE, "z.txt"),
                message: stikk_core::PatchMessageState::NotReported,
            },
            stikk_core::BlockPatchRow {
                patch: rfc035_shown(RFC035_PATCH_TWO, "z.txt"),
                message: stikk_core::PatchMessageState::Text("patch two".to_string()),
            },
        ]),
    }
}

fn rfc035_on_block_detail() -> (App, mpsc::Receiver<Request>) {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_history();
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::History(Ok(two_block_history())),
    });
    app.select_screen_or_row(); // the right arrow, which opens the selected row
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::BlockState {
            reff: "heads/main".into(),
            result: Ok(rfc035_block_detail()),
        },
    });
    (app, rx)
}

/// **Opening a patch from Block detail spawns nothing** (RFC 035 decision 6, §5 trap 7): the block's
/// report is already in hand, and Patch detail renders one patch from it.
///
/// It also proves decision 3a's label is on screen, because the block holds two patches — and that the
/// patch stikk opens is the one the cursor marks.
#[test]
fn opening_a_patch_from_block_detail_spawns_nothing() {
    let (mut app, rx) = rfc035_on_block_detail();
    app.nav_down(); // the second patch
    app.select_screen_or_row(); // the right arrow, which opens the selected row
    assert!(
        rx.try_recv().is_err(),
        "no seam request may be sent: the block's report is already read"
    );
    match app.focus() {
        Focus::PatchDetail(view, raw, _) => {
            assert_eq!(view.patch_id, RFC035_PATCH_TWO);
            assert!(!raw, "the rendered view first");
            assert_eq!(view.heading[1], "patch two", "joined by id");
            assert_eq!(
                stikk_core::flatten(&view.operations[0].title),
                format!("edit-text z.txt — {}", stikk_core::AS_AT_BLOCK_END),
                "two patches in the block, so the path is labelled"
            );
        }
        other => panic!("expected Patch detail, got {other:?}"),
    }
}

/// `v` toggles the raw view in place — **no request, either way** (decision 5).
#[test]
fn v_toggles_the_raw_view_without_a_second_read() {
    let (mut app, rx) = rfc035_on_block_detail();
    app.select_screen_or_row(); // the right arrow, which opens the selected row
    let raw_now = |app: &App| match app.focus() {
        Focus::PatchDetail(_, raw, _) => raw,
        other => panic!("expected Patch detail, got {other:?}"),
    };
    assert!(!raw_now(&app));
    app.toggle_raw();
    assert!(raw_now(&app));
    app.toggle_raw();
    assert!(!raw_now(&app));
    assert!(rx.try_recv().is_err(), "a toggle is never a read");
}

/// `v` is a no-op anywhere else, as `u` is outside Changes.
#[test]
fn v_does_nothing_outside_patch_detail() {
    let (mut app, rx) = rfc035_on_block_detail();
    app.toggle_raw();
    assert!(matches!(app.focus(), Focus::BlockDetail(_, _, _)));
    assert!(rx.try_recv().is_err());
}

/// **`r` on a patch opened from a block re-reads Orientation and nothing else**: a sealed block's
/// patches are fixed, the same reason an older block's detail is never refreshed (RFC 031 §7).
#[test]
fn r_on_a_block_opened_patch_re_reads_only_orientation() {
    let (mut app, rx) = rfc035_on_block_detail();
    app.select_screen_or_row(); // the right arrow, which opens the selected row
    app.reload();
    let first = next_request(&rx);
    assert!(
        matches!(first.kind, RequestKind::Orient),
        "{:?}",
        first.kind
    );
    assert!(
        rx.try_recv().is_err(),
        "nothing else: the block's patches cannot change"
    );
}

/// **Opening a patch from the Queue is one `show <patch-id>` read** (§4.2), and `r` re-reads that same
/// id — which is how a patch sealed while the screen was open comes back as prikk now reports it
/// (§4.3, A1 F7 row 2).
#[test]
fn opening_a_patch_from_the_queue_reads_once_and_r_re_reads_the_same_id() {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_queue();
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::Queue(Ok(queue_view_with("4 patch(es) queued for heads/main"))),
    });
    app.nav_down(); // the second queued patch
    app.select_screen_or_row(); // the right arrow, which opens the selected row
    let req = next_request(&rx);
    let RequestKind::PatchDetail { patch_id, message } = &req.kind else {
        panic!("expected one PatchDetail request, got {:?}", req.kind);
    };
    assert_eq!(patch_id, &format!("{:064x}", 2));
    assert_eq!(
        message,
        &stikk_core::PatchMessageState::Text("patch 2".to_string()),
        "the message the Queue already read, carried across rather than re-read"
    );
    assert!(rx.try_recv().is_err(), "exactly one read");

    let queued = stikk_prikk::ShownPatch {
        patch_id: patch_id.clone(),
        queued: true,
        operations: vec![stikk_prikk::PatchOperation {
            kind: "edit-text".to_string(),
            paths: vec![stikk_prikk::QueuedPath::Path("a.txt".to_string())],
            content: stikk_prikk::OperationContent::TextEdit {
                old_span: String::new(),
                replacement: "more\n".to_string(),
            },
            raw: "{}".to_string(),
        }],
    };
    let view = stikk_core::patch_detail_in_block(
        &queued,
        "unused",
        &stikk_core::PatchMessageState::Text("patch 2".to_string()),
        1,
        Some(51),
    );
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::PatchDetail(Ok(view)),
    });
    match app.focus() {
        Focus::PatchDetail(view, _, _) => assert_eq!(view.heading[0], "queued"),
        other => panic!("expected Patch detail, got {other:?}"),
    }

    // `r`: Orientation, and the same patch id again.
    app.reload();
    let mut kinds: Vec<RequestKind> = vec![next_request(&rx).kind, next_request(&rx).kind];
    assert!(rx.try_recv().is_err(), "two requests, no more");
    kinds.sort_by_key(|kind| matches!(kind, RequestKind::PatchDetail { .. }));
    let RequestKind::PatchDetail {
        patch_id: again, ..
    } = &kinds[1]
    else {
        panic!("expected the same patch id to be re-read, got {kinds:?}");
    };
    assert_eq!(again, patch_id);
}

mod change_awareness;

/// **The ref picker offers the branch you are on before its first seal** (RFC 037 decision 4), as
/// its own row, first, and selecting it focuses that ref like any other — which is the whole point:
/// a brand-new repository can be opened, committed in and sealed without the picker pretending the
/// branch does not exist.
#[test]
fn the_picker_offers_the_unpublished_current_branch_and_selecting_it_focuses_that_ref() {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_ref_picker();
    let refs_req = next_request(&rx);
    app.apply(Response {
        seq: refs_req.seq,
        kind: ResponseKind::Refs(Ok(stikk_core::RefList {
            refs: Vec::new(),
            unpublished_current: stikk_prikk::UnpublishedBranch::Branch("heads/main".into()),
        })),
    });
    match app.top_overlay() {
        Some(Overlay::RefPicker {
            refs,
            unpublished_current,
            unpublished_main,
            ..
        }) => {
            assert_eq!(refs, &["heads/main".to_string()]);
            assert!(unpublished_current, "the row is marked as the branch");
            assert!(
                !unpublished_main,
                "and RFC 029's guess is off, because prikk answered"
            );
        }
        other => panic!("expected a RefPicker, got {other:?}"),
    }
    enter_twice(&mut app);
    assert!(!app.has_overlay());
    assert_eq!(app.focused_ref(), Some("heads/main"));
}

/// **The branch goes first, above the published refs**, so in a repository that has both, the row
/// for the branch you are standing on is the one at the top.
#[test]
fn the_unpublished_branch_is_the_first_row() {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_ref_picker();
    let refs_req = next_request(&rx);
    app.apply(Response {
        seq: refs_req.seq,
        kind: ResponseKind::Refs(Ok(stikk_core::RefList {
            refs: vec![ref_entry("heads/dev"), ref_entry("tags/v1")],
            unpublished_current: stikk_prikk::UnpublishedBranch::Branch("heads/new".into()),
        })),
    });
    match app.top_overlay() {
        Some(Overlay::RefPicker { refs, .. }) => {
            assert_eq!(refs, &["heads/new", "heads/dev", "tags/v1"]);
        }
        other => panic!("expected a RefPicker, got {other:?}"),
    }
}

/// **Where prikk reports none, nothing says "none"** — the picker is exactly as it is today, and
/// RFC 029's `heads/main (not published)` guess does **not** appear, because prikk has just denied
/// it (Handoff B §3).
#[test]
fn a_reported_none_offers_no_row_and_silences_the_older_guess() {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_ref_picker();
    let refs_req = next_request(&rx);
    app.apply(Response {
        seq: refs_req.seq,
        kind: ResponseKind::Refs(Ok(stikk_core::RefList {
            refs: Vec::new(),
            unpublished_current: stikk_prikk::UnpublishedBranch::None,
        })),
    });
    match app.top_overlay() {
        Some(Overlay::RefPicker {
            refs,
            unpublished_current,
            unpublished_main,
            ..
        }) => {
            assert!(refs.is_empty());
            assert!(!unpublished_current);
            assert!(
                !unpublished_main,
                "stikk does not guess at a branch prikk just said is not there"
            );
        }
        other => panic!("expected a RefPicker, got {other:?}"),
    }
}

/// **Below the band the picker is exactly as it was**, RFC 029's one-row fallback included: that
/// row exists because prikk would not answer, and below 0.47 it still will not.
#[test]
fn below_the_band_the_picker_is_unchanged() {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_ref_picker();
    let refs_req = next_request(&rx);
    app.apply(Response {
        seq: refs_req.seq,
        kind: ResponseKind::Refs(Ok(ref_list(Vec::new()))),
    });
    match app.top_overlay() {
        Some(Overlay::RefPicker {
            unpublished_main,
            unpublished_current,
            ..
        }) => {
            assert!(unpublished_main, "RFC 029 Handoff B §4's one row");
            assert!(!unpublished_current);
        }
        other => panic!("expected a RefPicker, got {other:?}"),
    }
}

/// Open History with the two-block lineage loaded, for the Compare entry-point tests.
fn history_loaded() -> (App, std::sync::mpsc::Receiver<Request>) {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_history();
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::History(Ok(two_block_history())),
    });
    (app, rx)
}

/// **With nothing marked, `d` compares a block with the block prikk says it was made from**
/// (RFC 038 decision 3, as RFC 091 decision 3 amends it). Older is the left side.
#[test]
fn d_with_nothing_marked_compares_with_the_block_it_was_made_from() {
    let (mut app, rx) = history_loaded();
    app.compare(); // cursor 0 = the tip, `bbbb`, which prikk says was made from `aaaa`
    let req = next_request(&rx);
    let RequestKind::Compare { comparison, opened } = &req.kind else {
        panic!("expected a Compare request, got {:?}", req.kind)
    };
    assert_eq!(
        comparison,
        &stikk_prikk::Comparison::Points {
            from: "aaaa".into(),
            to: "bbbb".into()
        }
    );
    assert_eq!(opened, &CompareSource::MadeFrom);
}

/// **On the root `d` says there is nothing before it, and nothing is fetched** (RFC 091
/// decision 3). Core's own sentence, so the window says the same words.
#[test]
fn d_on_the_root_says_there_is_nothing_before_it_and_reads_nothing() {
    let (mut app, rx) = history_loaded();
    app.nav_down(); // the root block, the oldest row loaded
    app.compare();
    assert!(
        rx.try_recv().is_err(),
        "no request is sent for a comparison stikk cannot make"
    );
    assert_eq!(
        app.banner(),
        Some(stikk_core::NOTHING_BEFORE_IT_TO_COMPARE),
        "{:?}",
        app.banner()
    );
}

/// **On a merge `d` says which fact is missing, and names the way through** (RFC 091 decision 3):
/// prikk names both parents and not which side this branch was on, so `m` is the offer.
#[test]
fn d_on_a_merge_says_prikk_does_not_say_which_side_and_offers_the_mark() {
    let (mut app, rx) = history_loaded();
    app.push_screen(Screen::History {
        view: HistoryView {
            reff: "heads/main".into(),
            queued: 0,
            queued_target: None,
            blocks: vec![block_row("mmmm", 3, "Merge", &["aaaa", "bbbb"])],
        },
        cursor: 0,
        refreshing: None,
    });
    app.compare();
    assert!(rx.try_recv().is_err(), "nothing is compared");
    assert_eq!(app.banner(), Some(stikk_core::A_MERGE_HAS_NO_ONE_BLOCK));
}

/// **Below the band `d` says it is about the prikk, not about the repository** (RFC 091
/// decision 3), with the version built from the band's own constant.
#[test]
fn d_below_the_band_says_this_prikk_does_not_say() {
    let (mut app, rx) = history_loaded();
    app.push_screen(Screen::History {
        view: HistoryView {
            reff: "heads/main".into(),
            queued: 0,
            queued_target: None,
            blocks: vec![BlockRow {
                parent_block_ids: stikk_prikk::ParentsNamed::NotReported,
                ..block("bbbb", 2, &["aaaa"])
            }],
        },
        cursor: 0,
        refreshing: None,
    });
    app.compare();
    assert!(rx.try_recv().is_err(), "nothing is compared");
    let banner = app.banner().map(str::to_string);
    assert_eq!(
        banner.as_deref(),
        Some(stikk_core::nothing_made_from_to_compare().as_str())
    );
    assert_ne!(
        banner.as_deref(),
        Some(stikk_core::NOTHING_BEFORE_IT_TO_COMPARE),
        "a prikk that does not say is not a root"
    );
}

/// **The parent need not be in the loaded list** (RFC 091 decision 3) -- letter 056's case 3,
/// where the row below Z3 is a merge three blocks older. `d` compares the block with the block
/// prikk says it was made from, and **no history is fetched** to find it.
#[test]
fn d_compares_with_a_parent_the_loaded_list_does_not_hold() {
    let (mut app, rx) = history_loaded();
    app.push_screen(Screen::History {
        view: HistoryView {
            reff: "heads/main".into(),
            queued: 0,
            queued_target: None,
            // The list holds Z3 and the merge below it; Z3 was made from Z2, which is not here.
            blocks: vec![
                block("zzz3", 4, &["zzz2"]),
                block_row("mmmm", 3, "Merge", &["aaaa", "bbbb"]),
            ],
        },
        cursor: 0,
        refreshing: None,
    });
    app.compare();
    let req = next_request(&rx);
    let RequestKind::Compare { comparison, opened } = &req.kind else {
        panic!("expected a Compare request, got {:?}", req.kind)
    };
    assert_eq!(
        comparison,
        &stikk_prikk::Comparison::Points {
            from: "zzz2".into(),
            to: "zzz3".into()
        },
        "the id prikk named, not the row below"
    );
    assert_eq!(opened, &CompareSource::MadeFrom);
    assert!(
        rx.try_recv().is_err(),
        "no second request: nothing is fetched"
    );
    assert_eq!(app.banner(), None);
}

/// **`m` marks, `d` compares the pair, and the order is older → newer whichever was marked first**
/// (§7 trap 5) — by prikk's own `update_seq`, not by the row index.
#[test]
fn a_marked_pair_is_ordered_older_to_newer_whichever_was_marked_first() {
    // Mark the tip (newer), then select the root (older).
    let (mut app, rx) = history_loaded();
    app.mark_block();
    app.nav_down();
    app.compare();
    let req = next_request(&rx);
    let RequestKind::Compare { comparison, opened } = &req.kind else {
        panic!("expected a Compare request")
    };
    assert_eq!(
        comparison,
        &stikk_prikk::Comparison::Points {
            from: "aaaa".into(),
            to: "bbbb".into()
        },
        "the older block is the left side even though the newer was marked first"
    );
    assert_eq!(opened, &CompareSource::MarkedPair);

    // And the other way round: mark the root (older), select the tip (newer).
    let (mut app, rx) = history_loaded();
    app.nav_down();
    app.mark_block();
    app.nav_up();
    app.compare();
    let req = next_request(&rx);
    let RequestKind::Compare { comparison, .. } = &req.kind else {
        panic!("expected a Compare request")
    };
    assert_eq!(
        comparison,
        &stikk_prikk::Comparison::Points {
            from: "aaaa".into(),
            to: "bbbb".into()
        }
    );
}

/// `m` on the marked block clears the mark, and `d` then falls back to the block it was made
/// from.
#[test]
fn marking_the_same_block_twice_clears_the_mark() {
    let (mut app, rx) = history_loaded();
    app.mark_block();
    assert!(app.marked_block().is_some());
    app.mark_block();
    assert!(app.marked_block().is_none());
    app.compare();
    let req = next_request(&rx);
    let RequestKind::Compare { opened, .. } = &req.kind else {
        panic!("expected a Compare request")
    };
    assert_eq!(opened, &CompareSource::MadeFrom);
}

/// **Marking and selecting the same row is a comparison of a block with itself**, which prikk
/// answers as "no differences" like any other — it is not special-cased (Handoff A §3).
#[test]
fn comparing_a_block_with_itself_is_sent_to_prikk_like_any_other() {
    let (mut app, rx) = history_loaded();
    app.mark_block();
    app.compare();
    let req = next_request(&rx);
    let RequestKind::Compare { comparison, .. } = &req.kind else {
        panic!("expected a Compare request")
    };
    assert_eq!(
        comparison,
        &stikk_prikk::Comparison::Points {
            from: "bbbb".into(),
            to: "bbbb".into()
        }
    );
}

/// **A mark made in another lineage is not a pair.** The ref picker can move between the two
/// presses, and `m` never offered a comparison across refs.
#[test]
fn a_mark_from_another_ref_is_not_used_as_a_pair() {
    let (mut app, rx) = history_loaded();
    app.mark_block();
    // Another ref's lineage on top — what the ref picker does between the two presses.
    app.push_screen(Screen::History {
        view: HistoryView {
            reff: "heads/other".into(),
            queued: 0,
            queued_target: None,
            blocks: vec![block("dddd", 2, &["cccc"]), block("cccc", 1, &[])],
        },
        cursor: 0,
        refreshing: None,
    });
    app.compare();
    let req = next_request(&rx);
    let RequestKind::Compare { comparison, opened } = &req.kind else {
        panic!("expected a Compare request")
    };
    assert_eq!(opened, &CompareSource::MadeFrom, "not the pair");
    assert_eq!(
        comparison,
        &stikk_prikk::Comparison::Points {
            from: "cccc".into(),
            to: "dddd".into()
        }
    );
}

/// **From Changes, `d` is the bare `diff`**: the worktree against what `commit` would author
/// against.
#[test]
fn d_from_changes_compares_the_worktree_with_its_baseline() {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_changes();
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::Changes(Ok(stikk_core::ChangesRead {
            view: dirty_changes(),
            history: stikk_core::RefHistory::Published,
        })),
    });
    app.compare();
    let req = next_request(&rx);
    let RequestKind::Compare { comparison, opened } = &req.kind else {
        panic!("expected a Compare request, got {:?}", req.kind)
    };
    assert_eq!(
        comparison,
        &stikk_prikk::Comparison::WorktreeAgainstBaseline
    );
    assert_eq!(opened, &CompareSource::WorktreeAgainstBaseline);
}

// ---------------------------------------------------------------------------------------------
// RFC 041: compare two refs, from the ref picker.
// ---------------------------------------------------------------------------------------------

/// A picker holding three refs, with the cursor on the first.
fn picker_with_refs(names: &[&str]) -> (App, mpsc::Receiver<Request>) {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_ref_picker();
    let refs_req = next_request(&rx);
    app.apply(Response {
        seq: refs_req.seq,
        kind: ResponseKind::Refs(Ok(ref_list(names.iter().copied().map(ref_entry).collect()))),
    });
    (app, rx)
}

#[test]
fn d_with_a_mark_compares_the_marked_ref_with_the_selected_one() {
    let (mut app, rx) = picker_with_refs(&["heads/main", "heads/feature"]);
    app.mark_block(); // mark heads/main
    app.nav_down(); // select heads/feature
    app.compare();

    // The picker is closed and the comparison is on its way.
    assert!(!app.has_overlay());
    match next_request(&rx).kind {
        RequestKind::Compare { comparison, opened } => {
            // **Marked is `from`, selected is `to`** (RFC 041 decision 2) — the reader's order,
            // not a lineage's.
            assert_eq!(
                comparison,
                stikk_prikk::Comparison::Points {
                    from: "heads/main".into(),
                    to: "heads/feature".into(),
                }
            );
            assert_eq!(
                opened,
                CompareSource::RefPair {
                    from: "heads/main".into(),
                    to: "heads/feature".into(),
                }
            );
        }
        other => panic!("expected a Compare request, got {other:?}"),
    }
    assert!(matches!(app.focus(), Focus::Loading("compare")));
}

#[test]
fn d_with_no_mark_says_to_mark_one_and_sends_nothing() {
    let (mut app, rx) = picker_with_refs(&["heads/main", "heads/feature"]);
    app.compare();
    // The picker stays open, so the reader can act on what the banner says.
    assert!(matches!(app.top_overlay(), Some(Overlay::RefPicker { .. })));
    assert_eq!(app.banner(), Some("mark a ref with m first"));
    assert!(rx.try_recv().is_err(), "nothing should have been sent");
}

#[test]
fn the_unpublished_current_branch_refuses_both_keys_and_points_at_changes() {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_ref_picker();
    let refs_req = next_request(&rx);
    // The branch prikk named is **prepended** by `apply_refs`, so it is not in `refs` here.
    app.apply(Response {
        seq: refs_req.seq,
        kind: ResponseKind::Refs(Ok(stikk_core::RefList {
            refs: vec![ref_entry("heads/main")],
            unpublished_current: stikk_prikk::UnpublishedBranch::Branch("heads/new".into()),
        })),
    });
    // Land on the unpublished row, wherever the focused ref put the cursor.
    app.nav_up();
    app.nav_up();

    app.mark_block();
    assert_eq!(app.marked_ref(), None, "it must not become a side");
    let banner = app.banner().expect("a reason in stikk's own words");
    println!("--- RFC 041: the unpublished row's sentence\n{banner}");
    assert!(
        banner.contains("no published history to compare yet"),
        "{banner}"
    );
    // **It points at the comparison that branch does have** (RFC 041 decision 4).
    assert!(banner.contains("worktree"), "{banner}");
    // Never prikk's words: measured at 0.51, prikk says the ref "does not exist", which is false
    // and alarming for a branch the reader is standing on.
    assert!(!banner.contains("does not exist"), "{banner}");

    app.compare();
    assert!(matches!(app.top_overlay(), Some(Overlay::RefPicker { .. })));
    assert!(rx.try_recv().is_err(), "nothing should have been sent");

    // And it cannot be the **selected** side of a pair whose other half is fine either.
    app.nav_down(); // heads/main
    app.mark_block();
    assert_eq!(app.marked_ref(), Some("heads/main"));
    app.nav_up(); // back onto the unpublished row, as the selected side
    app.compare();
    assert!(matches!(app.top_overlay(), Some(Overlay::RefPicker { .. })));
    assert!(rx.try_recv().is_err(), "nothing should have been sent");
}

#[test]
fn re_picking_the_ref_already_focused_is_not_a_ref_change() {
    // The mark dies on a ref **change**, not on every `Enter`. Confirming the ref you are already
    // on has moved nothing, so there is nothing to forget — and the pair you were building is
    // still the pair you meant.
    let (mut app, _rx) = picker_with_refs(&["heads/main", "heads/feature"]);
    assert_eq!(app.focused_ref(), Some("heads/main"));

    app.nav_down();
    app.mark_block(); // mark heads/feature
    assert_eq!(app.marked_ref(), Some("heads/feature"));

    app.nav_up();
    app.select(); // pick heads/main, which is already the focused ref
    assert_eq!(app.focused_ref(), Some("heads/main"));
    assert_eq!(
        app.marked_ref(),
        Some("heads/feature"),
        "re-picking the focused ref is not a ref change"
    );
}

#[test]
fn a_ref_mark_and_a_block_mark_are_never_read_for_each_other() {
    // **Two marks, kept apart** (handoff §2). `d` in History must never use a ref mark, and the
    // picker's `d` must never use a block mark.
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_history();
    let hist = next_request(&rx);
    app.apply(Response {
        seq: hist.seq,
        kind: ResponseKind::History(Ok(two_block_history())),
    });

    // A block mark, made in History.
    app.mark_block();
    assert!(app.marked_block().is_some());
    assert_eq!(app.marked_ref(), None, "History's `m` marks no ref");

    // A ref mark, made in the picker, leaves the block mark alone.
    app.open_ref_picker();
    let refs_req = next_request(&rx);
    app.apply(Response {
        seq: refs_req.seq,
        kind: ResponseKind::Refs(Ok(ref_list(vec![
            ref_entry("heads/main"),
            ref_entry("heads/feature"),
        ]))),
    });
    app.mark_block(); // the picker is open: this marks a ref
    assert_eq!(app.marked_ref(), Some("heads/main"));
    assert!(
        app.marked_block().is_some(),
        "the block mark is untouched by the picker's `m`"
    );

    // The picker's `d` sends a **ref** pair, never the block mark.
    app.nav_down();
    app.compare();
    match next_request(&rx).kind {
        RequestKind::Compare { opened, .. } => assert!(
            matches!(opened, CompareSource::RefPair { .. }),
            "got {opened:?}"
        ),
        other => panic!("expected a Compare request, got {other:?}"),
    }
}

// =============================================================================================
// RFC 044 — create a branch, create a tag, close a branch.
//
// The three keys are checked where they are decided: **what reaches prikk** (the prefixed name as
// one argument, `--from` always present, `-m` only when a message was typed) and **what never
// reaches it at all** (an empty name, a tag asked to close, a branch already closed, a row with no
// published tip, a prikk below the band, a session without a maintainer key).
//
// The current-branch refusal is core's, not this layer's, and `stikk-core::refs::tests` owns it:
// only the preview's own read knows which branch that is when the key is pressed.
// =============================================================================================

/// A session that may write refs: MAINTAINER readiness and a prikk at the band.
fn ref_write_view(minor: u32) -> stikk_core::OrientationView {
    let mut view = maintainer_orientation_view(0, None);
    view.prikk_minor = minor;
    view
}

fn entry(name: &str, closed: bool) -> stikk_prikk::RefEntry {
    stikk_prikk::RefEntry {
        name: name.to_string(),
        id: "e".repeat(64),
        closed,
        received: false,
    }
}

/// The picker, open and populated, with `cursor` on the row the keys will act on.
fn picker(
    view: stikk_core::OrientationView,
    rows: Vec<stikk_prikk::RefEntry>,
    unpublished: stikk_prikk::UnpublishedBranch,
    cursor: usize,
) -> (App, mpsc::Receiver<Request>) {
    let (mut app, rx) = from_state("/repo", loaded(view));
    app.open_ref_picker();
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::Refs(Ok(stikk_core::RefList {
            refs: rows,
            unpublished_current: unpublished,
        })),
    });
    for _ in 0..cursor {
        app.nav_down();
    }
    (app, rx)
}

fn open_picker(cursor: usize) -> (App, mpsc::Receiver<Request>) {
    picker(
        ref_write_view(52),
        vec![
            entry("heads/main", false),
            entry("heads/old", true),
            entry("tags/v1", false),
        ],
        stikk_prikk::UnpublishedBranch::None,
        cursor,
    )
}

/// `n` opens the prompt and **dispatches nothing**: a name has to exist before there is a call to
/// preview.
#[test]
fn n_opens_the_branch_name_prompt_with_the_prefix_fixed() {
    let (mut app, rx) = open_picker(0);
    app.begin_create_branch();
    match app.top_overlay() {
        Some(Overlay::RefName {
            kind,
            source,
            typed,
        }) => {
            assert_eq!(*kind, crate::overlay::RefNameKind::Branch);
            assert_eq!(kind.prefix(), "heads/");
            assert_eq!(source, "heads/main", "the selected ref is the --from");
            assert!(typed.is_empty());
        }
        other => panic!("expected a RefName prompt, got {other:?}"),
    }
    assert!(rx.try_recv().is_err(), "nothing is dispatched by the key");
}

/// **An empty name is not sent** — the one rule stikk applies to a name (decision 5).
#[test]
fn an_empty_name_is_not_sent() {
    let (mut app, rx) = open_picker(0);
    app.begin_create_branch();
    app.select();
    assert!(
        matches!(app.top_overlay(), Some(Overlay::RefName { .. })),
        "the prompt stays open"
    );
    assert!(rx.try_recv().is_err(), "and nothing is dispatched");
}

/// The prefix is joined on here, and `--from` carries the ref the user actually selected (trap 1).
#[test]
fn a_branch_name_reaches_the_preview_prefixed_and_with_its_source() {
    let (mut app, rx) = open_picker(0);
    app.begin_create_branch();
    for ch in "bad name".chars() {
        app.input_char(ch);
    }
    app.select();
    match next_request(&rx).kind {
        RequestKind::RefWritePreview {
            op: RefWriteOp::CreateBranch { name, from_ref },
        } => {
            assert_eq!(
                name, "heads/bad name",
                "a space is prikk's to judge, not stikk's"
            );
            assert_eq!(from_ref, "heads/main");
        }
        other => panic!("expected a CreateBranch preview, got {other:?}"),
    }
}

/// A tag's message prompt follows its name, and **an empty message is a valid answer**: it sends
/// no `-m`, which is prikk's own shape for a tag that carries none.
#[test]
fn a_tag_is_named_then_messaged_and_an_empty_message_is_allowed() {
    let (mut app, rx) = open_picker(0);
    app.begin_create_tag();
    for ch in "v1".chars() {
        app.input_char(ch);
    }
    app.select();
    match app.top_overlay() {
        Some(Overlay::TagMessage {
            name,
            target,
            typed,
        }) => {
            assert_eq!(name, "tags/v1");
            assert_eq!(target, "heads/main");
            assert!(typed.is_empty());
        }
        other => panic!("expected a TagMessage prompt, got {other:?}"),
    }
    assert!(rx.try_recv().is_err(), "the name step dispatches nothing");
    app.select(); // Enter on an empty message
    match next_request(&rx).kind {
        RequestKind::RefWritePreview {
            op:
                RefWriteOp::CreateTag {
                    name,
                    target,
                    message,
                },
        } => {
            assert_eq!(name, "tags/v1");
            assert_eq!(target, "heads/main");
            assert!(message.is_empty(), "no -m is what an empty message means");
        }
        other => panic!("expected a CreateTag preview, got {other:?}"),
    }
}

/// In History, `t` tags **the selected block, by block id** (decision 4) — not the ref.
#[test]
fn t_in_history_tags_the_selected_block_by_id() {
    let (mut app, rx) = from_state("/repo", loaded(ref_write_view(52)));
    app.open_history();
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::History(Ok(HistoryView {
            reff: "heads/main".to_string(),
            queued: 0,
            queued_target: None,
            blocks: vec![
                block(&"a".repeat(64), 2, &["b".repeat(64).as_str()]),
                block(&"b".repeat(64), 1, &[]),
            ],
        })),
    });
    app.nav_down(); // the second block
    app.begin_create_tag();
    match app.top_overlay() {
        Some(Overlay::RefName { kind, source, .. }) => {
            assert_eq!(*kind, crate::overlay::RefNameKind::Tag);
            assert_eq!(source, &"b".repeat(64), "the block id is the --target");
        }
        other => panic!("expected a RefName prompt, got {other:?}"),
    }
}

/// `x` on a tag, and `x` on a branch the list already marks closed: **stikk's own words, and
/// prikk is never asked** (RFC 044 §3).
#[test]
fn x_declines_a_tag_and_an_already_closed_branch_without_running_prikk() {
    for (cursor, fragment) in [(1, "already closed"), (2, "only a branch can be closed")] {
        let (mut app, rx) = open_picker(cursor);
        app.begin_close_branch();
        assert!(
            app.banner().is_some_and(|b| b.contains(fragment)),
            "cursor {cursor}: got {:?}",
            app.banner()
        );
        assert!(
            rx.try_recv().is_err(),
            "cursor {cursor}: nothing was dispatched"
        );
        assert!(
            matches!(app.top_overlay(), Some(Overlay::RefPicker { .. })),
            "the picker stays open"
        );
    }
}

/// The unpublished current branch has no tip, so **none of the three is offered on it** — with
/// stikk's own reason, never prikk's *"does not exist"* (RFC 041 decision 4's precedent).
#[test]
fn none_of_the_three_is_offered_on_a_row_with_no_published_tip() {
    for key in ["n", "t", "x"] {
        let (mut app, rx) = picker(
            ref_write_view(52),
            Vec::new(),
            stikk_prikk::UnpublishedBranch::Branch("heads/main".into()),
            0,
        );
        match key {
            "n" => app.begin_create_branch(),
            "t" => app.begin_create_tag(),
            _ => app.begin_close_branch(),
        }
        assert!(
            app.banner()
                .is_some_and(|b| b.contains("no published history yet")),
            "{key}: got {:?}",
            app.banner()
        );
        assert!(rx.try_recv().is_err(), "{key}: nothing was dispatched");
    }
}

/// Below the band the keys answer in stikk's words and **spawn nothing** (`C-T4d`).
#[test]
fn below_the_band_the_keys_give_stikks_own_reason() {
    let (mut app, rx) = picker(
        ref_write_view(41),
        vec![entry("heads/main", false)],
        stikk_prikk::UnpublishedBranch::None,
        0,
    );
    app.begin_create_branch();
    let banner = app.banner().expect("a reason").to_string();
    assert!(banner.contains("0.42"), "{banner}");
    assert!(banner.contains("this prikk is 0.41"), "{banner}");
    assert!(
        !banner.contains("signature"),
        "prikk's words are not stikk's: {banner}"
    );
    assert!(rx.try_recv().is_err(), "nothing was dispatched");
}

/// **Readiness first** (trap 5): without a maintainer key the reason is stikk's, before prikk runs.
#[test]
fn without_a_maintainer_key_the_keys_say_so_before_prikk_runs() {
    let mut view = author_orientation_view();
    view.prikk_minor = 52;
    let (mut app, rx) = picker(
        view,
        vec![entry("heads/main", false)],
        stikk_prikk::UnpublishedBranch::None,
        0,
    );
    app.begin_create_branch();
    assert!(
        app.banner()
            .is_some_and(|b| b.contains("needs MAINTAINER signing readiness")),
        "got {:?}",
        app.banner()
    );
    assert!(rx.try_recv().is_err(), "nothing was dispatched");
}

/// A ready preview arms the confirmation at Tier Three, as seal's does.
#[test]
fn a_ready_ref_write_preview_opens_the_confirmation_at_tier_three() {
    let (mut app, rx) = open_picker(0);
    app.begin_create_branch();
    for ch in "feature".chars() {
        app.input_char(ch);
    }
    app.select();
    let req = next_request(&rx);
    let backend = NullBackend::supported();
    let preview = stikk_core::create_branch_preview(
        &backend,
        std::path::Path::new("/repo"),
        "heads/feature",
        "heads/main",
    )
    .expect("a scripted backend's preview always succeeds");
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::RefWritePreview(Ok(preview)),
    });
    match app.top_overlay() {
        Some(Overlay::Confirmation { tier, summary, .. }) => {
            assert_eq!(*tier, Tier::Three);
            assert!(summary.target_ids.iter().any(|t| t.id == "heads/feature"));
        }
        other => panic!("expected a Confirmation, got {other:?}"),
    }
}

/// Success: prikk's lines verbatim, and **the ref lists are re-read** (decision 8).
#[test]
fn a_successful_ref_write_shows_prikks_lines_and_re_reads_the_refs() {
    let (mut app, rx) = open_picker(0);
    app.begin_close_branch();
    // `heads/main` is open and not the current branch here, so the picker's guards pass.
    let preview_req = next_request(&rx);
    let backend = NullBackend::supported();
    let preview =
        stikk_core::close_branch_preview(&backend, std::path::Path::new("/repo"), "heads/main")
            .expect("preview succeeds");
    app.apply(Response {
        seq: preview_req.seq,
        kind: ResponseKind::RefWritePreview(Ok(preview)),
    });
    read_the_card(&mut app);
    app.select(); // confirm
    let exec_req = next_request(&rx);
    let lines = vec![
        "closed branch heads/main".to_string(),
        "nothing was reclaimed; the pointer, its history, and every object remain".to_string(),
    ];
    app.apply(Response {
        seq: exec_req.seq,
        kind: ResponseKind::RefWriteConfirmExecute {
            kind: crate::overlay::RefWriteKind::CloseBranch,
            result: Ok(Outcome {
                operation: stikk_core::CLOSE_BRANCH_OPERATION.to_string(),
                result: stikk_prikk::RefWrite::Done(lines.clone()),
            }),
        },
    });
    match app.top_overlay() {
        Some(Overlay::RefWriteResult { kind, lines: shown }) => {
            assert_eq!(*kind, crate::overlay::RefWriteKind::CloseBranch);
            assert_eq!(shown, &lines, "prikk's lines, in order, unaltered");
        }
        other => panic!("expected a RefWriteResult, got {other:?}"),
    }
    assert!(
        matches!(next_request(&rx).kind, RequestKind::Refs),
        "the ref lists are re-read"
    );
}

/// **A failure keeps the user's typed name** (§3), so the correction is one edit and not a retype.
#[test]
fn a_refused_create_hands_the_typed_name_back() {
    let (mut app, rx) = open_picker(0);
    app.begin_create_branch();
    for ch in "feature".chars() {
        app.input_char(ch);
    }
    app.select();
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::RefWritePreview(Err(StikkError::Refusal {
            message: "branch heads/feature already exists".to_string(),
        })),
    });
    // prikk's refusal is on top; the prompt is underneath it, still holding what was typed.
    app.back();
    match app.top_overlay() {
        Some(Overlay::RefName { typed, source, .. }) => {
            assert_eq!(
                typed, "feature",
                "without the prefix the prompt shows itself"
            );
            assert_eq!(source, "heads/main");
        }
        other => panic!("expected the prompt back, got {other:?}"),
    }
}

/// Cancelling any step abandons the write, so no armed token outlives it.
#[test]
fn back_on_a_ref_write_prompt_clears_the_pending_write() {
    let (mut app, rx) = open_picker(0);
    app.begin_create_branch();
    app.back();
    assert!(!app.has_overlay());
    // A stray Enter at the root opens History (that is what `Enter` means there) — what it must
    // never do is resurrect the write the user just cancelled.
    app.select();
    while let Ok(req) = rx.try_recv() {
        assert!(
            !matches!(req.kind, RequestKind::RefWritePreview { .. }),
            "the cancelled write came back: {:?}",
            req.kind
        );
    }
}

// =============================================================================================
// RFC 045 — `s`, the switch key.
//
// What is checked here is what the key decides **before** anything is dispatched: the rows it
// declines, each with its own reason, and the fact that none of them spawns. The plan itself,
// and every blocked case that needs a read, are `stikk-core::switch::tests`'.
// =============================================================================================

/// A session that may switch: prikk 0.52 and a current branch.
fn switch_view(minor: u32, current: &str) -> stikk_core::OrientationView {
    let mut view = maintainer_orientation_view(0, None);
    view.prikk_minor = minor;
    view.current_branch = stikk_model::CurrentBranch::Branch(
        stikk_model::RefName::parse(current).expect("a ref name"),
    );
    view
}

fn switch_picker(
    view: stikk_core::OrientationView,
    cursor: usize,
) -> (App, mpsc::Receiver<Request>) {
    picker(
        view,
        vec![
            entry("heads/main", false),
            entry("heads/feature", false),
            entry("heads/old", true),
            entry("tags/v1", false),
        ],
        stikk_prikk::UnpublishedBranch::None,
        cursor,
    )
}

/// `s` on an open branch that is not the current one dispatches the preview and nothing else.
#[test]
fn s_previews_the_selected_branch() {
    let (mut app, rx) = switch_picker(switch_view(52, "heads/main"), 1);
    app.begin_switch_branch();
    match next_request(&rx).kind {
        RequestKind::SwitchPreview { target } => assert_eq!(target, "heads/feature"),
        other => panic!("expected a SwitchPreview, got {other:?}"),
    }
    assert!(matches!(
        app.top_overlay(),
        Some(Overlay::Loading {
            what: "switch preview",
            ..
        })
    ));
}

/// **Each row `s` declines has its own reason, and none of them spawns** (decision 7).
#[test]
fn s_declines_each_row_kind_without_dispatching() {
    for (cursor, fragment) in [
        (0, "already the current branch"),
        (2, "this branch is closed"),
        (3, "only a branch can be switched to"),
    ] {
        let (mut app, rx) = switch_picker(switch_view(52, "heads/main"), cursor);
        app.begin_switch_branch();
        assert!(
            app.banner().is_some_and(|b| b.contains(fragment)),
            "cursor {cursor}: got {:?}",
            app.banner()
        );
        assert!(
            rx.try_recv().is_err(),
            "cursor {cursor}: nothing dispatched"
        );
        assert!(
            matches!(app.top_overlay(), Some(Overlay::RefPicker { .. })),
            "cursor {cursor}: the picker stays open"
        );
    }
}

/// The unpublished current branch has no tip, so `s` declines it too — with the same words `n`,
/// `t` and `x` use (RFC 037 B; RFC 041 decision 4's precedent).
#[test]
fn s_declines_the_unpublished_row() {
    let (mut app, rx) = picker(
        switch_view(52, "heads/main"),
        Vec::new(),
        stikk_prikk::UnpublishedBranch::Branch("heads/main".into()),
        0,
    );
    app.begin_switch_branch();
    assert!(
        app.banner()
            .is_some_and(|b| b.contains("no published history yet")),
        "got {:?}",
        app.banner()
    );
    assert!(rx.try_recv().is_err());
}

/// Below the band `s` gives stikk's reason and spawns nothing (`C-T4d`).
#[test]
fn below_the_band_s_gives_stikks_own_reason() {
    let (mut app, rx) = switch_picker(switch_view(45, "heads/main"), 1);
    app.begin_switch_branch();
    let banner = app.banner().expect("a reason").to_string();
    assert!(banner.contains("0.46"), "{banner}");
    assert!(banner.contains("0.45"), "{banner}");
    assert!(rx.try_recv().is_err());
}

/// A ready preview arms the confirmation at Tier Three, with **no capability row to consume**.
#[test]
fn a_ready_switch_preview_opens_the_confirmation_at_tier_three() {
    let (mut app, rx) = switch_picker(switch_view(52, "heads/main"), 1);
    app.begin_switch_branch();
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::SwitchPreview(Ok(switch_core_preview())),
    });
    match app.top_overlay() {
        Some(Overlay::Confirmation { tier, summary, .. }) => {
            assert_eq!(*tier, Tier::Three);
            assert_eq!(summary.capability, None, "a switch signs nothing");
            assert!(summary.materializes.is_some(), "the plan is on the card");
        }
        other => panic!("expected a Confirmation, got {other:?}"),
    }
}

/// A real preview from `stikk-core`, so this file never hand-builds one.
fn switch_core_preview() -> stikk_core::SwitchPreview {
    let current = stikk_model::CurrentBranch::Branch(
        stikk_model::RefName::parse("heads/main").expect("a ref name"),
    );
    let backend = NullBackend::supported()
        .with_version(0, 52, 0)
        .with_orientation(Orientation {
            interrupted_materialization: None,
            queued_patches: 0,
            queued_target: None,
            main_ref_state: None,
            trailing_partial_wal_bytes: 0,
            active_patch_warning: None,
            current_branch: current.clone(),
        })
        .with_change_token(stikk_model::ChangeToken::compose(
            [("heads/main", "0".repeat(64).as_str())],
            0,
            None,
            &current,
        ))
        .with_diff(stikk_prikk::Diff {
            from: switch_side("heads/main"),
            to: switch_side("heads/feature"),
            entries: vec![
                switch_entry("a.txt", "modified"),
                switch_entry("b.txt", "deleted"),
            ],
            unsupported_paths: Vec::new(),
        });
    stikk_core::switch_preview(&backend, std::path::Path::new("/repo"), "heads/feature")
        .expect("a scripted backend's preview always succeeds")
}

fn switch_side(point: &str) -> stikk_prikk::DiffSide {
    stikk_prikk::DiffSide {
        point: point.to_string(),
        target: stikk_prikk::DiffTarget::Block("b".repeat(64)),
        queued: stikk_prikk::QueuedOnSide::NotApplicable,
    }
}

fn switch_entry(path: &str, status: &str) -> stikk_prikk::DiffEntry {
    stikk_prikk::DiffEntry {
        path: path.to_string(),
        status: status.to_string(),
        from_path: None,
        from: None,
        to: None,
        minimal: true,
        hunks: Vec::new(),
        raw: "{}".to_string(),
    }
}

/// **Success moves focus and re-reads** (decision 8): `FR-055` keeps a later *read* from moving
/// focus; this is the user's own action, and History on the branch left behind would describe a
/// worktree that is no longer its files.
#[test]
fn a_successful_switch_moves_focus_and_re_reads() {
    let (mut app, rx) = switch_picker(switch_view(52, "heads/main"), 1);
    app.begin_switch_branch();
    let preview_req = next_request(&rx);
    app.apply(Response {
        seq: preview_req.seq,
        kind: ResponseKind::SwitchPreview(Ok(switch_core_preview())),
    });
    read_the_card(&mut app);
    app.select(); // confirm
    let exec_req = next_request(&rx);
    app.apply(Response {
        seq: exec_req.seq,
        kind: ResponseKind::SwitchConfirmExecute(Ok(Outcome {
            operation: stikk_core::SWITCH_OPERATION.to_string(),
            result: stikk_prikk::SwitchResult::Done {
                printed: vec![
                    "switched from heads/main to heads/feature".to_string(),
                    "files written: 1".to_string(),
                ],
                noted: Vec::new(),
            },
        })),
    });
    match app.top_overlay() {
        Some(Overlay::SwitchResult { printed, noted }) => {
            assert_eq!(printed[0], "switched from heads/main to heads/feature");
            assert!(noted.is_empty());
        }
        other => panic!("expected a SwitchResult, got {other:?}"),
    }
    assert_eq!(
        app.focused_ref(),
        Some("heads/feature"),
        "focus follows the switch"
    );
    let kinds: Vec<&'static str> = std::iter::from_fn(|| rx.try_recv().ok())
        .map(|r| r.kind.label())
        .collect();
    assert!(kinds.contains(&"orientation"), "{kinds:?}");
    assert!(kinds.contains(&"refs"), "{kinds:?}");
}

/// **A refusal hands the reader back to the picker** (§3e), with the list re-read: a dirty
/// worktree is something they fix and try again from where they chose.
#[test]
fn a_refused_switch_hands_back_to_the_picker() {
    let (mut app, rx) = switch_picker(switch_view(52, "heads/main"), 1);
    app.begin_switch_branch();
    let preview_req = next_request(&rx);
    app.apply(Response {
        seq: preview_req.seq,
        kind: ResponseKind::SwitchPreview(Ok(switch_core_preview())),
    });
    read_the_card(&mut app);
    app.select();
    let exec_req = next_request(&rx);
    app.apply(Response {
        seq: exec_req.seq,
        kind: ResponseKind::SwitchConfirmExecute(Err(StikkError::Refusal {
            message: "error: precondition not met: the worktree is not clean against heads/main"
                .to_string(),
        })),
    });
    // prikk's refusal is on top; the picker's own read is underneath it.
    let refs_req = next_request(&rx);
    assert!(matches!(refs_req.kind, RequestKind::Refs));
    app.back();
    assert!(
        matches!(
            app.top_overlay(),
            Some(Overlay::Loading { what: "refs", .. })
        ),
        "got {:?}",
        app.top_overlay()
    );
}

// =============================================================================================
// RFC 046 — session restore and flush.
//
// The *decision* about what may be restored is `stikk-core::session`'s and is tested there. What
// is checked here is the sequencing this layer owns: nothing stored reaches the screen before
// prikk has confirmed it, each transition writes, a refused write says so once, and a private
// session never touches the store.
// =============================================================================================

fn session_scratch(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "stikk-tui-session-{tag}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the scratch dir");
    dir
}

fn with_session(
    state_dir: &std::path::Path,
    root: &std::path::Path,
) -> (App, mpsc::Receiver<Request>) {
    let (tx, rx) = mpsc::channel();
    let session = crate::Session {
        state_dir: state_dir.to_path_buf(),
        canonical_root: root.to_path_buf(),
    };
    (App::open(root, Some(session), tx), rx)
}

fn session_orientation(current: &str) -> stikk_core::OrientationView {
    let mut view = orientation_view(0, None, Some(&"a".repeat(64)));
    view.current_branch = stikk_model::CurrentBranch::Branch(
        stikk_model::RefName::parse(current).expect("a ref name"),
    );
    view
}

/// **With a record, focus waits for the ref list** (§5 trap 2): until both reads land, nothing
/// stored is on screen and focus is still pending.
#[test]
fn nothing_stored_is_drawn_before_both_reads_land() {
    let dir = session_scratch("sequencing");
    let root = dir.join("repo");
    stikk_state::session::save(
        &dir,
        &root,
        &stikk_state::SessionRecord {
            root: root.clone(),
            focus: Some("heads/feature".to_string()),
            view: stikk_state::LastView::Changes,
            hide_untracked: true,
        },
    )
    .expect("save");

    let (mut app, rx) = with_session(&dir, &root);
    // Two reads at open: Orientation, and the refs the record must be validated against.
    let orient = next_request(&rx);
    let refs = next_request(&rx);
    assert!(matches!(orient.kind, RequestKind::Orient));
    assert!(matches!(refs.kind, RequestKind::Refs));

    // Orientation alone resolves nothing: the remembered ref is still unconfirmed.
    app.apply(Response {
        seq: orient.seq,
        kind: ResponseKind::Orient(OrientRead::stamped(Ok(session_orientation("heads/main")))),
    });
    assert_eq!(app.focused_ref(), None, "focus is still pending");
    assert!(!app.has_overlay(), "and nothing was opened");

    // The ref list lands, and now — and only now — the record is applied.
    app.apply(Response {
        seq: refs.seq,
        kind: ResponseKind::Refs(Ok(stikk_core::RefList {
            refs: vec![entry("heads/main", false), entry("heads/feature", false)],
            unpublished_current: stikk_prikk::UnpublishedBranch::None,
        })),
    });
    assert_eq!(app.focused_ref(), Some("heads/feature"));
    assert!(
        matches!(next_request(&rx).kind, RequestKind::Changes { .. }),
        "the remembered view opens"
    );
}

/// **Without a record there is no extra read** and focus resolves from Orientation alone, as it
/// did before sessions existed.
#[test]
fn no_record_means_no_extra_read() {
    let dir = session_scratch("no-record");
    let root = dir.join("repo");
    let (mut app, rx) = with_session(&dir, &root);
    let orient = next_request(&rx);
    assert!(rx.try_recv().is_err(), "only the orientation read");
    app.apply(Response {
        seq: orient.seq,
        kind: ResponseKind::Orient(OrientRead::stamped(Ok(session_orientation("heads/main")))),
    });
    assert_eq!(app.focused_ref(), Some("heads/main"));
}

/// **A remembered ref prikk no longer lists falls back, with the note** — and the view is still
/// restored, because a view is a preference and re-reads from prikk when it opens.
#[test]
fn a_remembered_ref_that_is_gone_banners_and_falls_back() {
    let dir = session_scratch("gone");
    let root = dir.join("repo");
    stikk_state::session::save(
        &dir,
        &root,
        &stikk_state::SessionRecord {
            root: root.clone(),
            focus: Some("heads/deleted".to_string()),
            view: stikk_state::LastView::Queue,
            hide_untracked: false,
        },
    )
    .expect("save");
    let (mut app, rx) = with_session(&dir, &root);
    let orient = next_request(&rx);
    let refs = next_request(&rx);
    app.apply(Response {
        seq: refs.seq,
        kind: ResponseKind::Refs(Ok(stikk_core::RefList {
            refs: vec![entry("heads/main", false)],
            unpublished_current: stikk_prikk::UnpublishedBranch::None,
        })),
    });
    app.apply(Response {
        seq: orient.seq,
        kind: ResponseKind::Orient(OrientRead::stamped(Ok(session_orientation("heads/main")))),
    });
    assert_eq!(app.focused_ref(), Some("heads/main"));
    assert_eq!(
        app.banner(),
        Some(stikk_core::REMEMBERED_REF_IS_GONE),
        "the reader is told why they are somewhere else"
    );
    assert!(matches!(next_request(&rx).kind, RequestKind::Queue));
}

/// **A corrupt record is a launch that starts fresh** — no read of it, no note, no extra request.
#[test]
fn a_corrupt_record_is_ignored_whole() {
    let dir = session_scratch("corrupt");
    let root = dir.join("repo");
    let sessions = dir.join("sessions");
    std::fs::create_dir_all(&sessions).expect("create");
    std::fs::write(
        sessions.join(stikk_state::session::file_name(&root)),
        b"not a record",
    )
    .expect("plant");
    let (mut app, rx) = with_session(&dir, &root);
    let orient = next_request(&rx);
    assert!(
        rx.try_recv().is_err(),
        "nothing to validate, so no refs read"
    );
    app.apply(Response {
        seq: orient.seq,
        kind: ResponseKind::Orient(OrientRead::stamped(Ok(session_orientation("heads/main")))),
    });
    assert_eq!(app.focused_ref(), Some("heads/main"));
    assert_eq!(app.banner(), None);
}

/// **Each transition writes**: the view that landed, and the untracked toggle.
#[test]
fn each_transition_saves() {
    let dir = session_scratch("flush");
    let root = dir.join("repo");
    let (mut app, rx) = with_session(&dir, &root);
    let orient = next_request(&rx);
    app.apply(Response {
        seq: orient.seq,
        kind: ResponseKind::Orient(OrientRead::stamped(Ok(session_orientation("heads/main")))),
    });
    let stored = || stikk_state::session::load(&dir, &root);
    assert_eq!(
        stored()
            .expect("the first read is itself a transition")
            .view,
        stikk_state::LastView::Orientation
    );

    app.open_queue();
    let queue = next_request(&rx);
    app.apply(Response {
        seq: queue.seq,
        kind: ResponseKind::Queue(Ok(queue_view())),
    });
    assert_eq!(
        stored().expect("a record").view,
        stikk_state::LastView::Queue
    );

    app.open_changes();
    let changes = next_request(&rx);
    app.apply(Response {
        seq: changes.seq,
        kind: ResponseKind::Changes(Ok(changes_read())),
    });
    let record = stored().expect("a record");
    assert_eq!(record.view, stikk_state::LastView::Changes);
    assert_eq!(record.focus.as_deref(), Some("heads/main"));
    assert!(!record.hide_untracked);

    app.toggle_untracked();
    assert!(
        stored().expect("a record").hide_untracked,
        "the toggle is a transition of its own"
    );
}

/// **A failed save says so once** and is not retried at every transition (decision 3).
#[test]
fn a_refused_save_banners_once_and_stops_trying() {
    // A state directory inside the repository: `C-E2` refuses every write.
    let root = session_scratch("refused");
    let (mut app, rx) = with_session(&root.join(".stikk"), &root);
    let orient = next_request(&rx);
    app.apply(Response {
        seq: orient.seq,
        kind: ResponseKind::Orient(OrientRead::stamped(Ok(session_orientation("heads/main")))),
    });
    let banner = app.banner().expect("a banner").to_string();
    assert!(banner.contains("will not be remembered"), "{banner}");
    assert!(banner.contains("refusing to write"), "{banner}");
    assert!(
        !root.join(".stikk").exists(),
        "and `C-E2` refused before anything was created"
    );

    // A second transition says nothing more: the reader heard it.
    app.open_queue();
    let queue = next_request(&rx);
    app.apply(Response {
        seq: queue.seq,
        kind: ResponseKind::Queue(Ok(queue_view())),
    });
    assert_eq!(app.banner(), None, "not repeated at every transition");
}

/// **A private session never touches the store**: nothing read, nothing written, no directory.
#[test]
fn a_private_session_never_touches_the_store() {
    let dir = session_scratch("private");
    let root = dir.join("repo");
    stikk_state::session::save(
        &dir,
        &root,
        &stikk_state::SessionRecord {
            root: root.clone(),
            focus: Some("heads/feature".to_string()),
            view: stikk_state::LastView::Queue,
            hide_untracked: true,
        },
    )
    .expect("save");
    let before = std::fs::read(
        dir.join("sessions")
            .join(stikk_state::session::file_name(&root)),
    )
    .expect("read it");

    // `None` is what the launcher passes for `STIKK_PRIVATE=1`.
    let (mut app, rx) = from_state(
        root.to_str().expect("utf-8"),
        loaded(session_orientation("heads/main")),
    );
    app.open_queue();
    let queue = next_request(&rx);
    app.apply(Response {
        seq: queue.seq,
        kind: ResponseKind::Queue(Ok(queue_view())),
    });
    assert_eq!(
        std::fs::read(
            dir.join("sessions")
                .join(stikk_state::session::file_name(&root))
        )
        .expect("still there"),
        before,
        "a private session writes nothing"
    );
}

fn queue_view() -> stikk_core::QueueView {
    queue_view_with("nothing is queued")
}

fn changes_read() -> ChangesRead {
    ChangesRead {
        view: dirty_changes(),
        history: stikk_core::RefHistory::Published,
    }
}

// =============================================================================================
// RFC 047 — `M`: the Merge plan for the marked branch into the selected one (decisions 4, 5, 7)
//
// What is checked here is what the key decides **before** anything is dispatched: the rows it
// declines, each with its own reason, and the fact that none of them spawns. The baseline, the
// plan and the one line read from it are `stikk-core::merge::tests`'.
// =============================================================================================

/// A session that may merge: prikk 0.53, a current branch, and whatever the queue holds.
fn merge_view(
    minor: u32,
    current: &str,
    queued: u64,
    target: Option<&str>,
) -> stikk_core::OrientationView {
    let mut view = maintainer_orientation_view(queued, target);
    view.prikk_minor = minor;
    view.current_branch = stikk_model::CurrentBranch::Branch(
        stikk_model::RefName::parse(current).expect("a ref name"),
    );
    view
}

/// The picker `M` is pressed in, with `mark` already marked and the cursor on `cursor`.
fn merge_picker(
    view: stikk_core::OrientationView,
    mark: Option<&str>,
    cursor: usize,
) -> (App, mpsc::Receiver<Request>) {
    let rows = vec![
        entry("heads/main", false),
        entry("heads/feature", false),
        entry("heads/old", true),
        entry("tags/v1", false),
    ];
    let (mut app, rx) = picker(view, rows.clone(), stikk_prikk::UnpublishedBranch::None, 0);
    if let Some(mark) = mark {
        let at = rows
            .iter()
            .position(|row| row.name == mark)
            .expect("a row to mark");
        for _ in 0..at {
            app.nav_down();
        }
        app.mark_block(); // `m` — the picker is open, so it marks a ref
        assert_eq!(app.marked_ref(), Some(mark));
        // Back to the top, then down to the row `M` is pressed on.
        for _ in 0..at {
            app.nav_up();
        }
    }
    for _ in 0..cursor {
        app.nav_down();
    }
    (app, rx)
}

/// `M` with a branch marked and another selected dispatches the plan — **marked is `from`**
/// (RFC 041's convention, decision 4).
#[test]
fn m_asks_for_the_plan_of_the_marked_branch_into_the_selected_one() {
    let (mut app, rx) = merge_picker(
        merge_view(53, "heads/other", 0, None),
        Some("heads/feature"),
        0,
    );
    app.begin_merge_plan();
    match next_request(&rx).kind {
        RequestKind::MergePlan { into, from } => {
            assert_eq!(into, "heads/main");
            assert_eq!(from, "heads/feature");
        }
        other => panic!("expected a MergePlan, got {other:?}"),
    }
    assert!(matches!(app.focus(), Focus::Loading("merge plan")));
    assert!(
        app.top_overlay().is_none(),
        "the picker closes on its way, as d and s do"
    );
}

/// **Each row `M` declines has its own reason, and none of them spawns** (decision 5).
#[test]
fn m_declines_each_guard_without_dispatching() {
    /// One row `M` must decline, and the words it must decline it with.
    struct Case {
        marked: Option<&'static str>,
        cursor: usize,
        current: &'static str,
        queued: u64,
        queue_target: Option<&'static str>,
        says: &'static str,
    }
    let case = |marked, cursor, current, queued, queue_target, says| Case {
        marked,
        cursor,
        current,
        queued,
        queue_target,
        says,
    };
    let cases = [
        // Nothing marked at all — `d`'s own sentence.
        case(
            None,
            0,
            "heads/other",
            0,
            None,
            "mark a branch with m first",
        ),
        // The marked branch is the selected one.
        case(
            Some("heads/main"),
            0,
            "heads/other",
            0,
            None,
            "this is the branch you marked",
        ),
        // Into the branch the repository is on (F3) — the guard a measurement wrote.
        case(
            Some("heads/feature"),
            0,
            "heads/main",
            0,
            None,
            "would leave the worktree without the merged files",
        ),
        // Work queued for the branch merged into (F4).
        case(
            Some("heads/feature"),
            0,
            "heads/other",
            3,
            Some("heads/main"),
            "work is queued for this branch",
        ),
        // A closed branch, selected …
        case(
            Some("heads/feature"),
            2,
            "heads/other",
            0,
            None,
            "this branch is closed",
        ),
        // … and marked: the same answer, because a closed branch is no more mergeable for
        // having been the one you marked.
        case(
            Some("heads/old"),
            0,
            "heads/other",
            0,
            None,
            "this branch is closed",
        ),
        // A tag, selected …
        case(
            Some("heads/feature"),
            3,
            "heads/other",
            0,
            None,
            "only branches are merged",
        ),
        // … and marked.
        case(
            Some("tags/v1"),
            0,
            "heads/other",
            0,
            None,
            "only branches are merged",
        ),
    ];
    for Case {
        marked,
        cursor,
        current,
        queued,
        queue_target,
        says,
    } in cases
    {
        let (mut app, rx) = merge_picker(
            merge_view(53, current, queued, queue_target),
            marked,
            cursor,
        );
        app.begin_merge_plan();
        assert!(
            app.banner().is_some_and(|b| b.contains(says)),
            "{marked:?} into row {cursor}: got {:?}",
            app.banner()
        );
        assert!(
            rx.try_recv().is_err(),
            "{marked:?} into row {cursor}: nothing dispatched"
        );
        assert!(
            matches!(app.top_overlay(), Some(Overlay::RefPicker { .. })),
            "{marked:?} into row {cursor}: the picker stays open"
        );
    }
}

/// **The picker's own copy of the guard follows core's version gate** (RFC 063 decision 2): at
/// 0.55 `M` into the branch the repository is on declines and dispatches nothing; from 0.56 it
/// opens the plan like any other pair, because prikk writes the merged files into the worktree.
///
/// The answer is `stikk_core::into_current_branch`'s, not a second rule written here — this copy
/// of the check is the one that would drift.
#[test]
fn m_into_the_current_branch_declines_below_0_56_and_opens_the_plan_from_it() {
    let (mut app, rx) = merge_picker(
        merge_view(55, "heads/main", 0, None),
        Some("heads/feature"),
        0,
    );
    app.begin_merge_plan();
    assert!(
        app.banner()
            .is_some_and(|b| b.contains("would leave the worktree without the merged files")),
        "0.55: got {:?}",
        app.banner()
    );
    assert!(rx.try_recv().is_err(), "0.55: nothing dispatched");

    let (mut app, rx) = merge_picker(
        merge_view(56, "heads/main", 0, None),
        Some("heads/feature"),
        0,
    );
    app.begin_merge_plan();
    assert_eq!(app.banner(), None, "0.56: nothing to say");
    let request = next_request(&rx);
    match &request.kind {
        RequestKind::MergePlan { into, from, .. } => {
            assert_eq!(
                (into.as_str(), from.as_str()),
                ("heads/main", "heads/feature")
            );
        }
        other => panic!("0.56: expected the merge plan, got {other:?}"),
    }
}

/// The unpublished current branch has no tip, so `M` declines it with the words `n`, `t`, `x`
/// and `s` all use (RFC 037 B).
#[test]
fn m_declines_the_unpublished_row() {
    let (mut app, rx) = picker(
        merge_view(53, "heads/main", 0, None),
        Vec::new(),
        stikk_prikk::UnpublishedBranch::Branch("heads/main".into()),
        0,
    );
    app.begin_merge_plan();
    assert!(
        app.banner()
            .is_some_and(|b| b.contains("no published history yet")),
        "got {:?}",
        app.banner()
    );
    assert!(rx.try_recv().is_err());
}

/// Below the band `M` gives stikk's reason and spawns nothing (`C-T4d`) — **before** it asks
/// about a mark, so a reader on an old prikk is sent to the right thing.
#[test]
fn below_the_band_m_gives_stikks_own_reason() {
    let (mut app, rx) = merge_picker(merge_view(41, "heads/other", 0, None), None, 0);
    app.begin_merge_plan();
    let banner = app.banner().expect("a reason").to_string();
    assert!(banner.contains("0.42"), "{banner}");
    assert!(banner.contains("0.41"), "{banner}");
    assert!(rx.try_recv().is_err());
}

/// A plan that arrives replaces the loading screen and draws prikk's lines verbatim.
#[test]
fn a_plan_opens_the_view_and_a_decline_is_a_banner() {
    let (mut app, rx) = merge_picker(
        merge_view(53, "heads/other", 0, None),
        Some("heads/feature"),
        0,
    );
    app.begin_merge_plan();
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::MergePlan(Ok(stikk_core::MergePlanRead::Read(Box::new(
            stikk_core::MergePlanView {
                from: "heads/feature".into(),
                into: "heads/main".into(),
                baseline: "88f34150".into(),
                lines: vec!["merge plan".into(), "evidence outcome: Confluent".into()],
                outcome: stikk_prikk::MergeOutcome::Confluent,
                next_step: None,
                right_operations: Some(1),
            },
        )))),
    });
    assert!(matches!(app.focus(), Focus::MergePlan(..)));

    // A decline carries no screen: stikk's one sentence, in the banner, and back where we were.
    let (mut app, rx) = merge_picker(
        merge_view(53, "heads/other", 0, None),
        Some("heads/feature"),
        0,
    );
    app.begin_merge_plan();
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::MergePlan(Ok(stikk_core::MergePlanRead::Declined(
            stikk_core::MERGED_ALREADY.to_string(),
        ))),
    });
    assert!(
        matches!(app.focus(), Focus::Orientation(_)),
        "no screen for a decline"
    );
    assert!(
        app.banner().is_some_and(|b| b.contains("already merged")),
        "got {:?}",
        app.banner()
    );
}

/// **`Enter` merges, and only from a plan prikk judged `Confluent`** (RFC 047 decision 6).
#[test]
fn enter_on_the_plan_merges_only_when_prikk_proved_it_confluent() {
    let plan = |outcome| {
        ResponseKind::MergePlan(Ok(stikk_core::MergePlanRead::Read(Box::new(
            stikk_core::MergePlanView {
                from: "heads/feature".into(),
                into: "heads/main".into(),
                baseline: "88f34150e099".into(),
                lines: vec![format!(
                    "evidence outcome: {}",
                    stikk_prikk::MergeOutcome::name(outcome)
                )],
                outcome,
                next_step: None,
                right_operations: Some(1),
            },
        ))))
    };
    let open = |outcome| {
        let (mut app, rx) = merge_picker(
            merge_view(53, "heads/other", 0, None),
            Some("heads/feature"),
            0,
        );
        app.begin_merge_plan();
        let seq = next_request(&rx).seq;
        app.apply(Response {
            seq,
            kind: plan(outcome),
        });
        (app, rx)
    };

    // Confluent: the preview is asked for, with the **full** baseline to merge from and the
    // short one the card showed, so a baseline that moved can be noticed.
    let (mut app, rx) = open(stikk_prikk::MergeOutcome::Confluent);
    app.select_screen_or_row(); // the right arrow, which opens the selected row
    match next_request(&rx).kind {
        RequestKind::MergePreview {
            target,
            shown_baseline,
        } => {
            assert_eq!(target.baseline, "88f34150e099");
            assert_eq!(target.into, "heads/main");
            assert_eq!(target.from, "heads/feature");
            assert_eq!(shown_baseline, "88f34150e099");
        }
        other => panic!("expected a MergePreview, got {other:?}"),
    }
    assert!(matches!(
        app.top_overlay(),
        Some(Overlay::Loading {
            what: "merge preview",
            ..
        })
    ));

    // Every other outcome: stikk says prikk's word and spawns nothing.
    for outcome in [
        stikk_prikk::MergeOutcome::Conflict,
        stikk_prikk::MergeOutcome::Deferred,
        stikk_prikk::MergeOutcome::InvalidCandidate,
    ] {
        let (mut app, rx) = open(outcome);
        app.select_screen_or_row(); // the right arrow, which opens the selected row
        let banner = app.banner().expect("a reason").to_string();
        assert!(banner.contains(outcome.name()), "{banner}");
        assert!(rx.try_recv().is_err(), "{outcome:?}: nothing dispatched");
        assert!(matches!(app.focus(), Focus::MergePlan(..)), "{outcome:?}");
    }
}

/// A ready preview arms Tier Three with prikk's plan on the card; a block is a banner and the
/// plan view stays open underneath it.
#[test]
fn a_merge_preview_arms_tier_three_or_blocks_to_a_banner() {
    let armed = merge_core_preview();
    let (mut app, rx) = merge_picker(
        merge_view(53, "heads/other", 0, None),
        Some("heads/feature"),
        0,
    );
    app.begin_merge_plan();
    let seq = next_request(&rx).seq;
    app.apply(Response {
        seq,
        kind: ResponseKind::MergePlan(Ok(stikk_core::MergePlanRead::Read(Box::new(
            stikk_core::MergePlanView {
                from: "heads/feature".into(),
                into: "heads/main".into(),
                baseline: "88f34150e099".into(),
                lines: vec!["evidence outcome: Confluent".into()],
                outcome: stikk_prikk::MergeOutcome::Confluent,
                next_step: None,
                right_operations: Some(1),
            },
        )))),
    });
    app.select_screen_or_row(); // the right arrow, which opens the selected row
    let seq = next_request(&rx).seq;
    app.apply(Response {
        seq,
        kind: ResponseKind::MergePreview(Ok(armed)),
    });
    match app.top_overlay() {
        Some(Overlay::Confirmation { tier, summary, .. }) => {
            // **Tier Three, as seal's is** — `Publication`'s tier, chosen by the category and
            // not by this flow, so a merge cannot be confirmed more cheaply than a seal.
            assert_eq!(*tier, Tier::Three);
            assert_eq!(summary.capability, Some(Capability::Maintainer));
            assert!(summary.merge_plan.is_some(), "prikk's plan is on the card");
            // The names are restated as ids, never inside the consequence (RFC 044 C1).
            assert!(summary.target_ids.iter().any(|t| t.id == "heads/feature"));
            assert!(summary.target_ids.iter().any(|t| t.id == "heads/main"));
            assert!(
                !summary.consequence.contains("heads/"),
                "{}",
                summary.consequence
            );
        }
        other => panic!("expected a Confirmation, got {other:?}"),
    }
}

/// A real preview from `stikk-core`, so this file never hand-builds one.
fn merge_core_preview() -> stikk_core::MergePreview {
    let shared = stikk_prikk::History {
        reff: "heads/main".into(),
        blocks: vec![block_row("88f34150e099", 1, "Root", &[])],
    };
    let backend = NullBackend::supported()
        .with_refs(vec![
            entry("heads/main", false),
            entry("heads/feature", false),
        ])
        .with_history_of(
            "heads/main",
            stikk_prikk::History {
                blocks: vec![
                    block_row("mm1", 3, "Normal", &["88f34150e099"]),
                    block_row("88f34150e099", 1, "Root", &[]),
                ],
                ..shared.clone()
            },
        )
        .with_history_of(
            "heads/feature",
            stikk_prikk::History {
                reff: "heads/feature".into(),
                blocks: vec![
                    block_row("ff1", 2, "Normal", &["88f34150e099"]),
                    block_row("88f34150e099", 1, "Root", &[]),
                ],
            },
        )
        .with_merge_plan(
            vec!["evidence outcome: Confluent".into()],
            stikk_prikk::MergeOutcome::Confluent,
        );
    stikk_core::merge_preview(
        &backend,
        std::path::Path::new("/repo"),
        "heads/main",
        "heads/feature",
        "88f34150e099",
        50,
    )
    .expect("a preview")
}

/// As [`block`], with the kind spelled out: a merge's two parents and a root's none are what
/// `made_from` answers from (RFC 091 decision 1).
fn block_row(id: &str, seq: u64, kind: &str, made_from: &[&str]) -> BlockRow {
    BlockRow {
        block_id: id.to_string(),
        ref_state_id: format!("rs-{id}"),
        update_seq: seq,
        kind: kind.to_string(),
        rollback_block: false,
        parents: made_from.len() as u64,
        parent_block_ids: stikk_prikk::ParentsNamed::Named(
            made_from.iter().map(|id| (*id).to_string()).collect(),
        ),
        patches: 1,
        rollback_patches: 0,
        required_attestations: 0,
        messages: Vec::new(),
        previous_ref_state: None,
    }
}

/// A merge that landed shows prikk's lines and re-reads what it changed.
#[test]
fn a_landed_merge_shows_prikks_lines_and_re_reads() {
    let (mut app, rx) = merge_picker(
        merge_view(53, "heads/other", 0, None),
        Some("heads/feature"),
        0,
    );
    app.begin_merge_plan();
    let seq = next_request(&rx).seq;
    app.apply(Response {
        seq,
        kind: ResponseKind::MergePlan(Ok(stikk_core::MergePlanRead::Read(Box::new(
            stikk_core::MergePlanView {
                from: "heads/feature".into(),
                into: "heads/main".into(),
                baseline: "88f34150e099".into(),
                lines: vec!["evidence outcome: Confluent".into()],
                outcome: stikk_prikk::MergeOutcome::Confluent,
                next_step: None,
                right_operations: Some(1),
            },
        )))),
    });
    read_the_card(&mut app);
    app.select_screen_or_row(); // the right arrow, which opens the selected row
    let seq = next_request(&rx).seq;
    app.apply(Response {
        seq,
        kind: ResponseKind::MergePreview(Ok(merge_core_preview())),
    });
    read_the_card(&mut app);
    app.select(); // the explicit yes Tier Three takes
    let seq = next_request(&rx).seq;
    app.apply(Response {
        seq,
        kind: ResponseKind::MergeConfirmExecute(Ok(stikk_core::Outcome {
            operation: "Merge".to_string(),
            result: stikk_prikk::MergeResult::Done(vec![
                "merged heads/feature into heads/main".to_string(),
            ]),
        })),
    });
    match app.top_overlay() {
        Some(Overlay::MergeResult { printed }) => {
            assert_eq!(
                printed,
                &vec!["merged heads/feature into heads/main".to_string()]
            );
        }
        other => panic!("expected a MergeResult, got {other:?}"),
    }
    // Orientation and the ref list are re-read; nothing else is.
    let mut kinds: Vec<String> = Vec::new();
    while let Ok(req) = rx.try_recv() {
        kinds.push(format!("{:?}", req.kind));
    }
    assert!(kinds.iter().any(|k| k.starts_with("Orient")), "{kinds:?}");
    assert!(kinds.iter().any(|k| k.starts_with("Refs")), "{kinds:?}");
}

// =============================================================================================
// RFC 050 Handoff A — `i`, the path prompt, and the Bundle view.
//
// What is checked here is what the key decides **before** anything is dispatched, and what the
// prompt does with what is typed. The sentences, the strict parse and the no-preview-after-a-
// refusal rule are `stikk-core::bundle::tests`'.
// =============================================================================================

/// A session that may open a bundle: prikk 0.53 and nothing else required -- no key, no branch.
fn bundle_app(minor: u32) -> (App, mpsc::Receiver<Request>) {
    let mut view = orientation_view(0, None, Some("abc123"));
    view.prikk_minor = minor;
    from_state("/repo", loaded(view))
}

fn type_in(app: &mut App, text: &str) {
    for ch in text.chars() {
        app.input_char(ch);
    }
}

/// **`i` opens the prompt and spawns nothing**, and `Enter` on a path dispatches the open with
/// the path **resolved** against the directory stikk was started in.
#[test]
fn rfc050_i_prompts_then_enter_dispatches_the_resolved_path() {
    let (mut app, rx) = bundle_app(53);
    app.begin_open_bundle();
    assert!(
        matches!(app.top_overlay(), Some(Overlay::BundlePath { typed }) if typed.is_empty()),
        "the prompt opens empty: {:?}",
        app.top_overlay()
    );
    assert!(rx.try_recv().is_err(), "nothing is asked of prikk yet");

    type_in(&mut app, "/tmp/v1.bundle");
    app.select();
    match next_request(&rx).kind {
        RequestKind::OpenBundle { path } => {
            assert_eq!(path, std::path::Path::new("/tmp/v1.bundle"));
        }
        other => panic!("expected an OpenBundle, got {other:?}"),
    }
    assert!(app.top_overlay().is_none(), "the prompt closes on its way");
    assert!(matches!(app.focus(), Focus::Loading("bundle")));
}

/// **A relative path is resolved**, not passed through: the worker runs and the view shows one
/// string, and it is the one prikk read.
#[test]
fn rfc050_a_relative_path_is_resolved_before_it_is_dispatched() {
    let (mut app, rx) = bundle_app(53);
    app.begin_open_bundle();
    type_in(&mut app, "v1.bundle");
    app.select();
    match next_request(&rx).kind {
        RequestKind::OpenBundle { path } => {
            assert!(path.is_absolute(), "{}", path.display());
            assert!(path.ends_with("v1.bundle"), "{}", path.display());
        }
        other => panic!("expected an OpenBundle, got {other:?}"),
    }
}

/// **An empty path is not sent**, and the prompt stays open -- the name prompt's own rule, for
/// the same reason: there is nothing to ask prikk.
#[test]
fn rfc050_an_empty_path_declines_without_dispatching() {
    let (mut app, rx) = bundle_app(53);
    app.begin_open_bundle();
    app.select();
    assert!(
        matches!(app.top_overlay(), Some(Overlay::BundlePath { .. })),
        "the prompt stays open: {:?}",
        app.top_overlay()
    );
    assert!(rx.try_recv().is_err(), "nothing was dispatched");

    // Whitespace is no more a path than nothing is.
    type_in(&mut app, "   ");
    app.select();
    assert!(matches!(
        app.top_overlay(),
        Some(Overlay::BundlePath { .. })
    ));
    assert!(rx.try_recv().is_err(), "nothing was dispatched");
}

/// **`Esc` cancels**, leaving nothing behind.
#[test]
fn rfc050_esc_cancels_the_prompt() {
    let (mut app, rx) = bundle_app(53);
    app.begin_open_bundle();
    type_in(&mut app, "/tmp/v1.bundle");
    app.back();
    assert!(app.top_overlay().is_none(), "{:?}", app.top_overlay());
    assert!(rx.try_recv().is_err(), "nothing was dispatched");
}

/// **Below the band `i` spawns nothing and does not even prompt** -- asking a reader to type a
/// path and then telling them this prikk cannot read it would waste the typing.
#[test]
fn rfc050_below_the_band_i_says_so_and_does_not_prompt() {
    let (mut app, rx) = bundle_app(52);
    app.begin_open_bundle();
    assert!(app.top_overlay().is_none(), "{:?}", app.top_overlay());
    assert!(rx.try_recv().is_err(), "nothing was dispatched");
    let banner = app.banner().expect("stikk's own reason");
    assert!(banner.contains("0.53"), "{banner}");
    assert!(banner.contains("0.52"), "{banner}");
}

/// A response becomes the Bundle screen, **refusals included**: the reader asked about one named
/// file, and prikk's reason for not reading it is the whole answer to that question.
#[test]
fn rfc050_the_answer_is_a_screen_whether_prikk_read_it_or_not() {
    for opened in [
        stikk_core::BundleOpened::Refused {
            path: "/tmp/v1.bundle".to_string(),
            message: "error: malformed persisted data: invalid bundle magic".to_string(),
        },
        stikk_core::BundleOpened::Unavailable(stikk_core::bundle_unavailable(52)),
    ] {
        let (mut app, rx) = bundle_app(53);
        app.begin_open_bundle();
        type_in(&mut app, "/tmp/v1.bundle");
        app.select();
        let req = next_request(&rx);
        app.apply(Response {
            seq: req.seq,
            kind: ResponseKind::OpenBundle(Ok(opened)),
        });
        assert!(
            matches!(app.focus(), Focus::Bundle(..)),
            "a refusal is a screen, not a banner"
        );
        assert!(app.banner().is_none(), "{:?}", app.banner());
    }
}

// =============================================================================================
// RFC 050 Handoff B — `I` on the Bundle view, the card, and where the reader lands.
// =============================================================================================

/// The Bundle view, read, with `tip` as prikk's pinned `tip block:` value.
fn bundle_screen(app: &mut App, rx: &mpsc::Receiver<Request>, tip: Option<&str>) {
    let verified: Vec<String> = [
        "bundle verifies: heads/main".to_string(),
        "objects: 6".to_string(),
    ]
    .into_iter()
    .chain(tip.map(|tip| format!("tip block: {tip}")))
    .collect();
    let preview = stikk_prikk::BundlePreviewRead {
        bundle_ref: "heads/main".to_string(),
        local_ref: "heads/main".to_string(),
        connectivity: stikk_prikk::Connectivity::FastForward,
        conflict: Some(stikk_prikk::BundleConflict::AppliesCleanly),
        conflict_detail: None,
        sealed_by: vec!["z-maint".to_string()],
        sealed_by_note: "recorded signer identity, continuity only -- not a trust decision"
            .to_string(),
        effects: Vec::new(),
        rename_note: "a moved path is not yet distinguishable".to_string(),
        // pre-0.56: prikk checked no seal and listed no refusal (RFC 063 F6).
        seal_outcomes: None,
        import_refusals: None,
    };
    app.begin_open_bundle();
    type_in(app, "/tmp/v1.bundle");
    app.select();
    let req = next_request(rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::OpenBundle(Ok(stikk_core::BundleOpened::Read(Box::new(
            stikk_core::BundleView {
                path: "/tmp/v1.bundle".to_string(),
                verified,
                note: None,
                preview,
                sentence: stikk_core::WOULD_BRING_FORWARD,
                sealers: stikk_core::SealerTrustRead::Judged(Vec::new()),
                warning: None,
            },
        )))),
    });
}

const TIP: &str = "ff00000000000000000000000000000000000000000000000000000000000000";

/// **`I` dispatches the preview**, naming the file and the received branch the card will show.
#[test]
fn rfc050_i_previews_the_import_of_the_open_bundle() {
    let (mut app, rx) = bundle_app(53);
    bundle_screen(&mut app, &rx, Some(TIP));
    app.begin_import();
    match next_request(&rx).kind {
        RequestKind::ImportPreview { target } => {
            assert_eq!(target.path, std::path::Path::new("/tmp/v1.bundle"));
            assert_eq!(target.received, "remotes/heads/main");
        }
        other => panic!("expected an ImportPreview, got {other:?}"),
    }
}

/// **Without the tip line, `I` does nothing and spawns nothing** — the same answer the view
/// gives by not advertising the key.
#[test]
fn rfc050_i_does_nothing_on_a_bundle_whose_tip_was_not_read() {
    let (mut app, rx) = bundle_app(53);
    bundle_screen(&mut app, &rx, None);
    app.begin_import();
    assert!(rx.try_recv().is_err(), "nothing was dispatched");
    assert!(app.top_overlay().is_none(), "{:?}", app.top_overlay());
}

/// **A blocked preview is a banner**, with the Bundle view still underneath it — where prikk's
/// own words are.
#[test]
fn rfc050_a_blocked_import_is_a_banner_over_the_bundle_view() {
    let (mut app, rx) = bundle_app(53);
    bundle_screen(&mut app, &rx, Some(TIP));
    app.begin_import();
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::ImportPreview(Ok(stikk_core::ImportPreview::Blocked(
            stikk_core::WOULD_MOVE_THE_RECEIVED_BRANCH_BACK.to_string(),
        ))),
    });
    assert_eq!(
        app.banner(),
        Some(stikk_core::WOULD_MOVE_THE_RECEIVED_BRANCH_BACK)
    );
    assert!(app.top_overlay().is_none(), "{:?}", app.top_overlay());
    assert!(matches!(app.focus(), Focus::Bundle(..)));
}

/// **After an import the reader lands on the received branch** (`FR-091`): focus moves and its
/// History is asked for, because what arrived is a branch they have never seen.
#[test]
fn rfc050_a_landed_import_moves_focus_to_the_received_branch() {
    let (mut app, rx) = bundle_app(53);
    bundle_screen(&mut app, &rx, Some(TIP));
    app.begin_import();
    let req = next_request(&rx);
    // The preview arms, the reader says yes, and the import lands.
    let token = stikk_core::import_preview(
        &stikk_prikk::NullBackend::supported()
            .with_version(0, 53, 0)
            .with_bundle_verify(vec![format!("tip block: {TIP}")])
            .with_bundle_preview(stikk_prikk::BundlePreviewRead {
                bundle_ref: "heads/main".to_string(),
                local_ref: "heads/main".to_string(),
                connectivity: stikk_prikk::Connectivity::FastForward,
                conflict: Some(stikk_prikk::BundleConflict::AppliesCleanly),
                conflict_detail: None,
                sealed_by: Vec::new(),
                sealed_by_note: "n".to_string(),
                effects: Vec::new(),
                rename_note: "r".to_string(),
                // pre-0.56: prikk checked no seal and listed no refusal (RFC 063 F6).
                seal_outcomes: None,
                import_refusals: None,
            })
            .with_refs(Vec::new()),
        std::path::Path::new("/repo"),
        std::path::Path::new("/tmp/v1.bundle"),
        200,
    )
    .expect("a preview");
    let stikk_core::ImportPreview::Ready { token } = token else {
        panic!("a first import arms");
    };
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::ImportPreview(Ok(stikk_core::ImportPreview::Ready { token })),
    });
    assert!(matches!(
        app.top_overlay(),
        Some(Overlay::Confirmation {
            tier: Tier::Two,
            ..
        })
    ));
    read_the_card(&mut app);
    app.select(); // the confirmation's yes
    let req = next_request(&rx);
    assert!(matches!(req.kind, RequestKind::ImportConfirmExecute { .. }));
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::ImportConfirmExecute(Ok(stikk_core::Outcome {
            operation: stikk_core::IMPORT_OPERATION.to_string(),
            result: stikk_prikk::BundleImport::Done(vec![
                "received remotes/heads/main".to_string(),
                "note: no local ref was created or advanced".to_string(),
            ]),
        })),
    });
    assert!(
        matches!(app.top_overlay(), Some(Overlay::ImportResult { printed }) if printed.len() == 2),
        "{:?}",
        app.top_overlay()
    );
    assert_eq!(
        app.focused_ref(),
        Some("remotes/heads/main"),
        "the reader lands on what arrived"
    );
    assert!(
        matches!(app.focus(), Focus::Loading("history")),
        "its History is on its way"
    );
    let kinds: Vec<String> = std::iter::from_fn(|| rx.try_recv().ok())
        .map(|req| format!("{:?}", req.kind))
        .collect();
    assert!(kinds.iter().any(|k| k.starts_with("History")), "{kinds:?}");
}

/// **`E` declines each row kind from what stikk already holds**, without dispatching, and
/// prefills the prompt for the one it does export.
#[test]
fn rfc050_e_declines_each_row_it_will_not_export_and_prefills_the_rest() {
    let rows = vec![
        entry("heads/main", false),
        entry("heads/old", true),
        entry("tags/v1", false),
    ];
    for (cursor, want) in [
        (1usize, stikk_core::CLOSED_IS_NOT_EXPORTED),
        (2, stikk_core::TAGS_ARE_NOT_EXPORTED),
    ] {
        let mut view = orientation_view(0, None, Some("abc123"));
        view.prikk_minor = 53;
        let (mut app, rx) = picker(
            view,
            rows.clone(),
            stikk_prikk::UnpublishedBranch::None,
            cursor,
        );
        app.begin_export();
        assert_eq!(app.banner(), Some(want), "row {cursor}");
        assert!(rx.try_recv().is_err(), "row {cursor}: nothing dispatched");
    }

    let mut view = orientation_view(0, None, Some("abc123"));
    view.prikk_minor = 53;
    let (mut app, rx) = picker(view, rows, stikk_prikk::UnpublishedBranch::None, 0);
    app.begin_export();
    assert!(rx.try_recv().is_err(), "the prompt comes first");
    let Some(Overlay::ExportPath { reff, typed }) = app.top_overlay() else {
        panic!("the prompt opens: {:?}", app.top_overlay());
    };
    assert_eq!(reff, "heads/main");
    assert!(typed.ends_with(".bundle"), "{typed}");
    assert!(
        typed.contains("main-"),
        "the branch's last segment is in the name: {typed}"
    );
    assert!(
        !std::path::Path::new(typed).starts_with(app.repo()),
        "the suggestion is outside the repository: {typed}"
    );
}

/// **Below the band `E` says so and prompts for nothing.**
#[test]
fn rfc050_below_the_band_e_says_so_and_does_not_prompt() {
    let mut view = orientation_view(0, None, Some("abc123"));
    view.prikk_minor = 52;
    let (mut app, rx) = picker(
        view,
        vec![entry("heads/main", false)],
        stikk_prikk::UnpublishedBranch::None,
        0,
    );
    app.begin_export();
    let banner = app.banner().expect("stikk's own reason");
    assert!(banner.contains("0.53"), "{banner}");
    assert!(banner.contains("0.52"), "{banner}");
    assert!(rx.try_recv().is_err());
    assert!(matches!(app.top_overlay(), Some(Overlay::RefPicker { .. })));
}

/// The prompt's `Enter` dispatches the preview with the **resolved** destination; an empty
/// path sends nothing.
#[test]
fn rfc050_the_export_prompt_resolves_its_path_and_refuses_an_empty_one() {
    let mut view = orientation_view(0, None, Some("abc123"));
    view.prikk_minor = 53;
    let (mut app, rx) = picker(
        view,
        vec![entry("heads/main", false)],
        stikk_prikk::UnpublishedBranch::None,
        0,
    );
    app.begin_export();
    // Clear the suggestion, then type nothing: the prompt stays.
    for _ in 0..200 {
        app.backspace();
    }
    app.select();
    assert!(matches!(
        app.top_overlay(),
        Some(Overlay::ExportPath { .. })
    ));
    assert!(rx.try_recv().is_err());

    type_in(&mut app, "out.bundle");
    app.select();
    match next_request(&rx).kind {
        RequestKind::ExportPreview { target } => {
            assert_eq!(target.reff, "heads/main");
            assert!(target.output.is_absolute(), "{}", target.output.display());
            assert!(target.output.ends_with("out.bundle"));
        }
        other => panic!("expected an ExportPreview, got {other:?}"),
    }
}

// =============================================================================================
// RFC 053 — getting files back: the cursor over Block detail's files, and `F` / `A`.
// =============================================================================================

/// An Orientation at a prikk that offers the saves.
fn files_orientation_view() -> stikk_core::OrientationView {
    stikk_core::OrientationView {
        prikk_minor: 55,
        ..orientation_view(0, None, None)
    }
}

/// A Block detail with two patches and two files, pushed straight onto the screen stack.
fn block_with_files(app: &mut App, rx: &mpsc::Receiver<Request>, minor: u32) {
    let _ = minor;
    // The right arrow, twice: open the focused ref's history, then its tip block (RFC 061
    // decision 2). `Enter` now asks what can be done first.
    app.select_screen_or_row();
    let req = next_request(rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::History(Ok(two_block_history())),
    });
    app.select_screen_or_row();
    let req = next_request(rx);
    let detail = BlockDetailView {
        row: block("bbbb", 2, &["aaaa"]),
        is_tip: true,
        state: stikk_core::BlockState::Listed(StateFiles {
            target_block: "bbbb".into(),
            files: vec![
                stikk_prikk::StateFile::file("a.txt", 0o100_644),
                stikk_prikk::StateFile::file("run.sh", 0o100_755),
            ],
            total_bytes: 22,
        }),
        patches: BlockPatches::Unreported(30),
    };
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::BlockState {
            reff: "heads/main".into(),
            result: Ok(detail),
        },
    });
}

/// **The cursor crosses from the patches into the files, and back** (RFC 053 decision 3). Here
/// the patches are unreported, so every row is a file — the crossing is the same arithmetic.
#[test]
fn the_block_cursor_reaches_the_files_and_comes_back() {
    let (mut app, rx) = from_state("/repo", loaded(files_orientation_view()));
    block_with_files(&mut app, &rx, 55);

    let Focus::BlockDetail(view, cursor, _) = app.focus() else {
        panic!("expected Block detail");
    };
    assert_eq!(cursor, 0);
    assert_eq!(
        stikk_core::block_cursor_len(view),
        2,
        "two files, no patches"
    );
    assert_eq!(stikk_core::block_cursor_file(view, 0), Some("a.txt"));

    app.nav_down();
    let Focus::BlockDetail(view, cursor, _) = app.focus() else {
        panic!("expected Block detail");
    };
    assert_eq!(cursor, 1);
    assert_eq!(stikk_core::block_cursor_file(view, cursor), Some("run.sh"));

    // **It stops at the end**, as every other list's cursor does.
    app.nav_down();
    let Focus::BlockDetail(_, cursor, _) = app.focus() else {
        panic!("expected Block detail");
    };
    assert_eq!(cursor, 1);

    app.nav_up();
    let Focus::BlockDetail(_, cursor, _) = app.focus() else {
        panic!("expected Block detail");
    };
    assert_eq!(cursor, 0);
}

/// **`F` on a file opens the prompt, prefilled and outside the repository** — and sends nothing
/// until the reader answers.
#[test]
fn f_on_a_file_prompts_with_a_destination_beside_the_repository() {
    let (mut app, rx) = from_state("/repo", loaded(files_orientation_view()));
    block_with_files(&mut app, &rx, 55);
    app.begin_save_file();

    match app.top_overlay() {
        Some(Overlay::SavePath {
            what: crate::overlay::SavePathKind::File { path, .. },
            typed,
            ..
        }) => {
            assert_eq!(path, "a.txt");
            assert!(
                typed.starts_with("/a-"),
                "beside the repository, not inside it: {typed}"
            );
            assert!(typed.ends_with(".txt"), "{typed}");
        }
        other => panic!("expected the save prompt, got {other:?}"),
    }
    assert!(
        rx.try_recv().is_err(),
        "the prompt spawns nothing — prikk is asked only after the reader answers"
    );
}

/// **`A` prompts from any row**, including one that is a patch, because it does not act on the
/// selection at all.
#[test]
fn a_prompts_for_a_folder_from_any_row() {
    let (mut app, rx) = from_state("/repo", loaded(files_orientation_view()));
    block_with_files(&mut app, &rx, 55);
    app.nav_down();
    app.begin_save_all();

    match app.top_overlay() {
        Some(Overlay::SavePath {
            what: crate::overlay::SavePathKind::All { block },
            typed,
            ..
        }) => {
            assert_eq!(block, "bbbb");
            assert!(typed.contains("bbbb"), "the block's short id: {typed}");
        }
        other => panic!("expected the save prompt, got {other:?}"),
    }
    assert!(rx.try_recv().is_err(), "nothing spawned");
}

/// **`F` on a patch row answers without a prompt** (RFC 053 §5): it saves a *file*, and says so.
#[test]
fn f_on_a_patch_row_says_which_key_saves_what() {
    let (mut app, rx) = from_state("/repo", loaded(files_orientation_view()));
    app.select_screen_or_row(); // the right arrow, which opens the selected row
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::History(Ok(two_block_history())),
    });
    app.select_screen_or_row(); // the right arrow, which opens the selected row
    let req = next_request(&rx);
    // A block whose patches are listed and whose files are not — so row 0 is a patch.
    let detail = BlockDetailView {
        row: block("bbbb", 2, &["aaaa"]),
        is_tip: true,
        state: stikk_core::BlockState::Listed(StateFiles {
            target_block: "bbbb".into(),
            files: vec![stikk_prikk::StateFile::file("a.txt", 0o100_644)],
            total_bytes: 4,
        }),
        patches: BlockPatches::Listed(vec![stikk_core::BlockPatchRow {
            patch: stikk_prikk::ShownPatch {
                patch_id: "p".repeat(64),
                queued: false,
                operations: Vec::new(),
            },
            message: stikk_core::PatchMessageState::Absent,
        }]),
    };
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::BlockState {
            reff: "heads/main".into(),
            result: Ok(detail),
        },
    });
    app.begin_save_file();

    assert!(app.top_overlay().is_none(), "no prompt for a patch row");
    assert_eq!(app.banner(), Some(stikk_core::F_SAVES_A_FILE));
    assert!(rx.try_recv().is_err(), "nothing spawned");
}

/// **Below the band both keys answer in stikk's own voice, and spawn nothing** (decision 7).
#[test]
fn below_the_band_both_keys_answer_without_spawning() {
    let view = stikk_core::OrientationView {
        prikk_minor: 53,
        ..orientation_view(0, None, None)
    };
    for key in ["F", "A"] {
        let (mut app, rx) = from_state("/repo", loaded(view.clone()));
        block_with_files(&mut app, &rx, 53);
        if key == "F" {
            app.begin_save_file();
        } else {
            app.begin_save_all();
        }
        assert!(
            app.top_overlay().is_none(),
            "{key}: no prompt below the band"
        );
        let banner = app.banner().unwrap_or_default().to_string();
        assert!(
            banner.contains("0.54"),
            "{key}: the band is named: {banner}"
        );
        assert!(rx.try_recv().is_err(), "{key}: nothing spawned");
    }
}

/// **Where the files are unreported or the read failed, both keys say why and spawn nothing.**
#[test]
fn unreported_or_failed_files_answer_without_spawning() {
    for state in [
        stikk_core::BlockState::Unreported(45),
        stikk_core::BlockState::Failed("prikk could not list them".to_string()),
    ] {
        let (mut app, rx) = from_state("/repo", loaded(files_orientation_view()));
        app.select_screen_or_row(); // the right arrow, which opens the selected row
        let req = next_request(&rx);
        app.apply(Response {
            seq: req.seq,
            kind: ResponseKind::History(Ok(two_block_history())),
        });
        app.select_screen_or_row(); // the right arrow, which opens the selected row
        let req = next_request(&rx);
        app.apply(Response {
            seq: req.seq,
            kind: ResponseKind::BlockState {
                reff: "heads/main".into(),
                result: Ok(BlockDetailView {
                    row: block("bbbb", 2, &["aaaa"]),
                    is_tip: true,
                    state: state.clone(),
                    patches: BlockPatches::Unreported(30),
                }),
            },
        });
        app.begin_save_file();
        assert!(app.top_overlay().is_none(), "no prompt: {state:?}");
        let banner = app.banner().unwrap_or_default().to_string();
        assert!(
            banner.starts_with("There are no files to save at this block:"),
            "{banner}"
        );
        app.begin_save_all();
        assert!(
            app.top_overlay().is_none(),
            "no prompt for A either: {state:?}"
        );
        assert!(rx.try_recv().is_err(), "nothing spawned");
    }
}

// ============================================================ RFC 056: adopt and remove

/// An Orientation in the trust band, with an operator who may write.
fn trust_band_orientation() -> stikk_core::OrientationView {
    let readiness = Readiness {
        author: RoleReadiness::Unknown,
        maintainer: RoleReadiness::Unknown,
        read_only: false,
        author_retired: false,
    };
    stikk_core::OrientationView {
        prikk_version: "prikk 0.55.0".to_string(),
        prikk_minor: 55,
        capability: Capability::derive(readiness),
        readiness,
        ..orientation_view(0, None, None)
    }
}

const RFC056_MINE: &str = "ed25519-31f369d3abb7f64c";
const RFC056_MINE_KEY: &str = "31f369d3abb7f64cd2cf70be31158181e361f25444d8de122cdff59389e7e946";
const RFC056_THEIRS: &str = "ed25519-9c0a44b1d2e3f501";
const RFC056_THEIRS_KEY: &str = "9c0a44b1d2e3f5012b7c0a4e55d2117ab3340ef6627c118e2b4a9d0cf3e21847";
const RFC056_NEW_KEY: &str = "6762b6359a650c0a5acaa723a5fc2ad78b354fcac296495b9cbf46c0d32a3f7f";
const RFC056_NEW_ID: &str = "ed25519-6762b6359a650c0a";

fn trust_row(id: &str, public: &str, yours: bool) -> stikk_core::TrustRow {
    stikk_core::TrustRow {
        key_id: id.to_string(),
        public_key: public.to_string(),
        yours,
        soundness: stikk_core::KeySoundness::Sound,
    }
}

/// An app on the Trust view, with two adopted keys.
fn on_trust() -> (App, mpsc::Receiver<Request>) {
    let (mut app, rx) = from_state("/repo", loaded(trust_band_orientation()));
    app.open_trust();
    let Request { seq, kind, .. } = next_request(&rx);
    assert!(matches!(kind, RequestKind::TrustRead), "{kind:?}");
    app.apply(Response {
        seq,
        kind: ResponseKind::TrustRead(Ok(stikk_core::TrustView::Listed {
            rows: vec![
                trust_row(RFC056_MINE, RFC056_MINE_KEY, true),
                trust_row(RFC056_THEIRS, RFC056_THEIRS_KEY, false),
            ],
            own_key_unknown: None,
        })),
    });
    (app, rx)
}

/// **`a` asks for the public key first** (RFC 056 decision 2), and **nothing is spawned** by
/// opening a prompt.
#[test]
fn a_opens_the_public_key_prompt_and_spawns_nothing() {
    let (mut app, rx) = on_trust();
    app.begin_adopt_key();
    assert!(matches!(
        app.top_overlay(),
        Some(Overlay::TrustPublicKey { .. })
    ));
    assert!(rx.try_recv().is_err(), "a prompt asks prikk nothing");
    // And Esc closes it, still having asked nothing.
    app.back();
    assert!(app.top_overlay().is_none());
    assert!(rx.try_recv().is_err());
}

/// **A key of the wrong shape keeps the prompt open and says why** (decision 2) — prikk is never
/// asked, so the reader does not lose what they typed to a refusal stikk could see coming.
#[test]
fn a_malformed_public_key_keeps_the_prompt_open_with_stikks_sentence() {
    let (mut app, rx) = on_trust();
    app.begin_adopt_key();
    for ch in "not-a-key".chars() {
        app.input_char(ch);
    }
    app.select();
    match app.top_overlay() {
        Some(Overlay::TrustPublicKey { typed, error }) => {
            assert_eq!(typed, "not-a-key", "what was typed is still there");
            assert_eq!(error.as_deref(), Some(stikk_core::PUBLIC_KEY_SHAPE));
        }
        other => panic!("expected the prompt to stay open, got {other:?}"),
    }
    assert!(rx.try_recv().is_err(), "nothing was spawned");
}

/// **A pasted 64-character key works**, both as one event per character and as a single pasted
/// string — and the id prompt is then **prefilled with the key's own default id** (F3).
#[test]
fn a_pasted_key_opens_the_id_prompt_prefilled_with_the_default_id() {
    for (what, paste) in [("one event per character", false), ("one paste", true)] {
        let (mut app, rx) = on_trust();
        app.begin_adopt_key();
        // **A paste reaches the overlay as one event per character**, through the same
        // `input_char` the key layer calls -- stikk reads no bracketed-paste event, so there is
        // one path and this drives it. The case is here because a 64-character value is the
        // first thing in stikk a reader will certainly paste rather than type, and `chunk`
        // sends it in one go rather than key by key.
        let chunk: Vec<String> = if paste {
            vec![RFC056_NEW_KEY.to_string()]
        } else {
            RFC056_NEW_KEY.chars().map(String::from).collect()
        };
        for part in chunk {
            for ch in part.chars() {
                app.input_char(ch);
            }
        }
        app.select();
        match app.top_overlay() {
            Some(Overlay::TrustKeyId {
                public_key,
                typed,
                error,
            }) => {
                assert_eq!(public_key, RFC056_NEW_KEY, "{what}");
                assert_eq!(
                    typed, RFC056_NEW_ID,
                    "{what}: prefilled with the default id"
                );
                assert!(error.is_none(), "{what}");
            }
            other => panic!("{what}: expected the id prompt, got {other:?}"),
        }
        assert!(rx.try_recv().is_err(), "{what}: still nothing spawned");
    }
}

/// **The id prompt is editable**, and its `Enter` sends the preview with both halves.
#[test]
fn the_id_prompt_sends_the_preview_with_what_was_typed() {
    let (mut app, rx) = on_trust();
    app.begin_adopt_key();
    for ch in RFC056_NEW_KEY.chars() {
        app.input_char(ch);
    }
    app.select();
    // Clear the prefill and type an id of the owner's own choosing.
    for _ in 0..RFC056_NEW_ID.chars().count() {
        app.backspace();
    }
    for ch in "ed25519-2222222222222222".chars() {
        app.input_char(ch);
    }
    app.select();
    match next_request(&rx).kind {
        RequestKind::TrustAdoptPreview {
            key_id,
            public_key,
            readiness,
        } => {
            assert_eq!(key_id, "ed25519-2222222222222222");
            assert_eq!(public_key, RFC056_NEW_KEY);
            assert!(readiness.may_operate());
        }
        other => panic!("expected an adopt preview, got {other:?}"),
    }
}

/// **`x` acts on the selected row** (decision 3), which `↓` moved.
#[test]
fn removing_a_key_sends_a_remove_preview_for_the_selected_one() {
    let (mut app, rx) = on_trust();
    app.nav_down();
    // **By name, not by `x`** (RFC 061 decision 2): `x` meant *close a branch* in the picker and
    // *remove a key* here, and that letter is gone from both.
    assert!(app.run_action("trust.remove"));
    match next_request(&rx).kind {
        RequestKind::TrustRemovePreview { key_id, .. } => assert_eq!(key_id, RFC056_THEIRS),
        other => panic!("expected a remove preview, got {other:?}"),
    }
}

/// **Below the band neither key offers anything**, and nothing is spawned (decision 1).
#[test]
fn below_the_band_neither_key_spawns_anything() {
    let (mut app, rx) = from_state(
        "/repo",
        loaded(stikk_core::OrientationView {
            prikk_minor: 53,
            ..trust_band_orientation()
        }),
    );
    app.open_trust();
    let seq = next_request(&rx).seq;
    app.apply(Response {
        seq,
        kind: ResponseKind::TrustRead(Ok(stikk_core::TrustView::Unavailable(
            stikk_core::trust_unavailable(53),
        ))),
    });
    app.begin_adopt_key();
    assert!(app.top_overlay().is_none(), "no prompt below the band");
    assert!(
        app.banner().is_some_and(|b| b.contains("0.54")),
        "{:?}",
        app.banner()
    );
    assert!(app.run_action("trust.remove"));
    assert!(rx.try_recv().is_err(), "nothing was spawned");
}

// ---------------------------------------------------------------- RFC 058: undo one block

/// The block an undo's tests act on, and its parent, as prikk's `log` reports them.
const UNDO_BLOCK: &str = "2222222222222222222222222222222222222222222222222222222222222222";
const UNDO_PARENT: &str = "3333333333333333333333333333333333333333333333333333333333333333";

/// A 0.55 session on `heads/main` with AUTHOR readiness — the only session an undo is offered in.
fn undo_orientation() -> stikk_core::OrientationView {
    stikk_core::OrientationView {
        prikk_minor: 55,
        prikk_version: "prikk 0.55.0".to_string(),
        validated_through: "0.55".to_string(),
        current_branch: stikk_model::CurrentBranch::Branch(
            stikk_model::RefName::parse("heads/main").expect("a ref name"),
        ),
        ..author_orientation_view()
    }
}

/// History on `heads/main`, with `UNDO_BLOCK` as the tip and `UNDO_PARENT` below it. The tip
/// carries a message, which is what the prompt is prefilled from.
fn undo_history() -> HistoryView {
    let mut tip = block_row(UNDO_BLOCK, 2, "Normal", &[UNDO_PARENT]);
    tip.messages = vec![stikk_prikk::PatchMessage {
        patch_id: "p".repeat(64),
        message: "the mistake".to_string(),
    }];
    HistoryView {
        reff: "heads/main".into(),
        queued: 0,
        queued_target: None,
        blocks: vec![tip, block_row(UNDO_PARENT, 1, "Normal", &[OLDER])],
    }
}

/// An app on History, on prikk's current branch, able to undo.
fn undoing() -> (App, mpsc::Receiver<Request>) {
    let (mut app, rx) = from_state("/repo", loaded(undo_orientation()));
    app.push_screen(Screen::History {
        view: undo_history(),
        cursor: 0,
        refreshing: None,
    });
    (app, rx)
}

/// A real preview, from `stikk-core` against the scripted backend — the only way to get a
/// `UndoToken`, which has no public constructor.
fn undo_preview_outcome() -> stikk_core::UndoPreviewOutcome {
    let on_main = stikk_model::CurrentBranch::Branch(
        stikk_model::RefName::parse("heads/main").expect("a ref name"),
    );
    let side = |point: &str| stikk_prikk::DiffSide {
        point: point.to_string(),
        target: stikk_prikk::DiffTarget::Block(UNDO_BLOCK.to_string()),
        queued: stikk_prikk::QueuedOnSide::NotApplicable,
    };
    let file = stikk_prikk::DiffFile {
        kind: "file".to_string(),
        encoding: "text".to_string(),
        mode: 0o100_644,
        size: 4,
        content_id: None,
    };
    let entry = |path: &str, status: &str, from_path: Option<&str>| stikk_prikk::DiffEntry {
        path: path.to_string(),
        status: status.to_string(),
        from_path: from_path.map(ToString::to_string),
        from: (status != "added").then(|| file.clone()),
        to: Some(file.clone()),
        minimal: true,
        hunks: Vec::new(),
        raw: "{}".to_string(),
    };
    let backend = NullBackend::supported()
        .with_version(0, 55, 0)
        .with_orientation(Orientation {
            interrupted_materialization: None,
            queued_patches: 0,
            queued_target: None,
            main_ref_state: None,
            trailing_partial_wal_bytes: 0,
            active_patch_warning: None,
            current_branch: on_main.clone(),
        })
        .with_history(stikk_prikk::History {
            reff: "heads/main".to_string(),
            blocks: undo_history().blocks,
        })
        .with_worktree_status(WorktreeStatus {
            reff: "heads/main".to_string(),
            clean: true,
            tracked: 3,
            unchanged: 3,
            missing: 0,
            modified: 0,
            untracked: 0,
            unsupported: 0,
            refused: Some(0),
            refused_declarations: Some(0),
            entries: Vec::new(),
            queued_elsewhere: None,
            declarations: Vec::new(),
            skipped: Vec::new(),
        })
        .with_diff_from_to(
            UNDO_PARENT,
            UNDO_BLOCK,
            stikk_prikk::Diff {
                from: side(UNDO_PARENT),
                to: side(UNDO_BLOCK),
                entries: vec![
                    entry("a.txt", "modified", None),
                    entry("c.txt", "added", None),
                    entry("new.txt", "renamed", Some("old.txt")),
                ],
                unsupported_paths: Vec::new(),
            },
        )
        .with_change_token(stikk_model::ChangeToken::compose(
            [("heads/main", "0".repeat(64).as_str())],
            0,
            None,
            &on_main,
        ));
    stikk_core::undo_preview(
        &backend,
        std::path::Path::new("/repo"),
        UNDO_BLOCK,
        "Undo: the mistake",
    )
    .expect("the reads succeed")
}

/// **`U` opens the message prompt, prefilled from the block's own first message** (RFC 058
/// decision 5) — and nothing is dispatched until it is submitted.
#[test]
fn u_opens_the_message_prompt_prefilled_with_the_blocks_message() {
    let (mut app, rx) = undoing();
    app.begin_undo_block();
    assert!(rx.try_recv().is_err(), "the prompt comes before any read");
    let Some(Overlay::UndoMessage { block, typed }) = app.top_overlay() else {
        panic!(
            "expected the undo message prompt, got {:?}",
            app.top_overlay()
        );
    };
    assert_eq!(block, UNDO_BLOCK);
    assert_eq!(typed, "Undo: the mistake");
    assert!(app.wants_text_input(), "the prompt takes typing");
}

/// **An empty message keeps the prompt open**, as commit's does — prikk refuses one, and the
/// prefill is right there to edit.
#[test]
fn an_empty_undo_message_keeps_the_prompt_open() {
    let (mut app, rx) = undoing();
    app.begin_undo_block();
    for _ in 0.."Undo: the mistake".len() {
        app.backspace();
    }
    app.select();
    assert!(
        matches!(app.top_overlay(), Some(Overlay::UndoMessage { .. })),
        "the prompt stays"
    );
    assert!(rx.try_recv().is_err(), "nothing was dispatched");
}

/// The message step dispatches the preview with the block and the message, and the card arms from
/// it — Tier Three, with the plan and the two sentences on it.
#[test]
fn the_message_step_dispatches_the_preview_and_the_card_arms() {
    let (mut app, rx) = undoing();
    app.begin_undo_block();
    app.input_char('!');
    app.select();
    let request = next_request(&rx);
    let RequestKind::UndoPreview { block, message } = &request.kind else {
        panic!("expected an undo preview, got {:?}", request.kind);
    };
    assert_eq!(block, UNDO_BLOCK);
    assert_eq!(message, "Undo: the mistake!");

    app.apply(Response {
        seq: request.seq,
        kind: ResponseKind::UndoPreview(Ok(undo_preview_outcome())),
    });
    let Some(Overlay::Confirmation { summary, tier, .. }) = app.top_overlay() else {
        panic!("expected the card, got {:?}", app.top_overlay());
    };
    assert_eq!(*tier, Tier::Three);
    assert_eq!(summary.operation, "Undo this block");
    assert_eq!(summary.preamble.as_deref(), Some(stikk_core::UNDO_LEAD));
    assert_eq!(
        summary
            .undo_plan
            .as_ref()
            .expect("the plan is on the card")
            .steps
            .len(),
        3
    );
}

/// **A blocked preview is a banner, not an error** (`C-T4d`): the reader is back where they were,
/// with stikk's own reason and nothing armed.
#[test]
fn a_blocked_undo_preview_is_a_banner_with_nothing_armed() {
    let (mut app, rx) = undoing();
    app.begin_undo_block();
    app.select();
    let seq = next_request(&rx).seq;
    app.apply(Response {
        seq,
        kind: ResponseKind::UndoPreview(Ok(stikk_core::UndoPreviewOutcome::Blocked(
            stikk_core::WORKTREE_HAS_CHANGES.to_string(),
        ))),
    });
    assert_eq!(app.banner(), Some(stikk_core::WORKTREE_HAS_CHANGES));
    assert!(!app.has_overlay(), "nothing is armed");
}

/// Confirming dispatches confirm+execute, and a recorded undo shows prikk's own commit result.
#[test]
fn a_recorded_undo_shows_prikks_commit_result() {
    let (mut app, rx) = undoing();
    app.begin_undo_block();
    read_the_card(&mut app);
    app.select();
    let seq = next_request(&rx).seq;
    app.apply(Response {
        seq,
        kind: ResponseKind::UndoPreview(Ok(undo_preview_outcome())),
    });
    read_the_card(&mut app);
    app.select();
    let request = next_request(&rx);
    assert!(
        matches!(request.kind, RequestKind::UndoConfirmExecute { .. }),
        "expected confirm+execute, got {:?}",
        request.kind
    );
    app.apply(Response {
        seq: request.seq,
        kind: ResponseKind::UndoConfirmExecute(Ok(Outcome {
            operation: stikk_core::UNDO_OPERATION.to_string(),
            result: stikk_core::UndoResult::Done(Box::new(CommitResult {
                baseline_ref: "heads/main".to_string(),
                patch_id: "c".repeat(64),
                wal_sequence: 1,
                operations: 3,
                referenced_blobs: 1,
                text_edits: 0,
                changes: Vec::new(),
                notes: Vec::new(),
            })),
        })),
    });
    let Some(Overlay::UndoRecorded { result }) = app.top_overlay() else {
        panic!("expected the result card, got {:?}", app.top_overlay());
    };
    assert_eq!(result.patch_id, "c".repeat(64));
    // The undo queued a patch, so the session's own facts are re-read.
    assert!(matches!(next_request(&rx).kind, RequestKind::Orient));
}

/// **An undo that stopped names the paths it changed** and carries prikk's text verbatim, with
/// nothing committed (decision 6).
#[test]
fn a_stopped_undo_names_what_it_changed_and_carries_prikks_words() {
    let (mut app, rx) = undoing();
    app.begin_undo_block();
    read_the_card(&mut app);
    app.select();
    let seq = next_request(&rx).seq;
    app.apply(Response {
        seq,
        kind: ResponseKind::UndoPreview(Ok(undo_preview_outcome())),
    });
    read_the_card(&mut app);
    app.select();
    let seq = next_request(&rx).seq;
    app.apply(Response {
        seq,
        kind: ResponseKind::UndoConfirmExecute(Ok(Outcome {
            operation: stikk_core::UNDO_OPERATION.to_string(),
            result: stikk_core::UndoResult::Stopped(stikk_core::UndoStopped {
                changed: vec!["new.txt".to_string(), "old.txt".to_string()],
                cause: StikkError::Refusal {
                    message: "refusing: nothing to commit".to_string(),
                },
            }),
        })),
    });
    let Some(Overlay::UndoStopped { changed, text }) = app.top_overlay() else {
        panic!("expected the stopped card, got {:?}", app.top_overlay());
    };
    assert_eq!(changed, &["new.txt".to_string(), "old.txt".to_string()]);
    assert_eq!(text, "refusing: nothing to commit");
    // The worktree changed, so the session re-reads what it knows.
    assert!(matches!(next_request(&rx).kind, RequestKind::Orient));
}

/// **And when prikk names no current branch, the program says the other sentence** (RFC 082
/// Handoff A §0.1).
///
/// **Why this is here and not only in core.** This check runs before `undo_preview` is ever
/// spawned, so core's sentence for an unnamed current branch is unreachable from History unless
/// the program makes the same distinction. RFC 083's review found the circle on the real binary;
/// fixing core alone would have left the reader seeing *"Switch to it first"* exactly as before.
#[test]
fn an_unnamed_current_branch_is_not_told_to_switch_to_itself() {
    for current in [
        stikk_model::CurrentBranch::NotReported,
        stikk_model::CurrentBranch::Unresolved("unresolved".to_string()),
    ] {
        let (mut app, rx) = from_state(
            "/repo",
            loaded(stikk_core::OrientationView {
                current_branch: current.clone(),
                ..undo_orientation()
            }),
        );
        app.push_screen(Screen::History {
            view: undo_history(),
            cursor: 0,
            refreshing: None,
        });
        app.begin_undo_block();
        assert_eq!(
            app.banner(),
            Some(stikk_core::CURRENT_BRANCH_NOT_NAMED),
            "{current:?}"
        );
        assert!(!app.has_overlay(), "{current:?}: nothing was armed");
        assert!(rx.try_recv().is_err(), "{current:?}: nothing was spawned");
    }
}

/// **Decision 3**: the undo is offered on the branch the repository is on. A History showing any
/// other ref says so, and spawns nothing.
#[test]
fn a_block_on_another_branch_says_to_switch_first() {
    let (mut app, rx) = from_state("/repo", loaded(undo_orientation()));
    app.push_screen(Screen::History {
        view: HistoryView {
            reff: "heads/feature".into(),
            ..undo_history()
        },
        cursor: 0,
        refreshing: None,
    });
    app.begin_undo_block();
    assert_eq!(app.banner(), Some(stikk_core::NOT_THE_CURRENT_BRANCH));
    assert!(!app.has_overlay());
    assert!(rx.try_recv().is_err());
}

/// **Below the band**, with the band's own number, from the Orientation this session already
/// holds — no handshake of its own (`C-T4d`).
#[test]
fn below_the_band_u_says_which_prikk_is_needed() {
    let (mut app, rx) = from_state(
        "/repo",
        loaded(stikk_core::OrientationView {
            prikk_minor: 28,
            ..undo_orientation()
        }),
    );
    app.push_screen(Screen::History {
        view: undo_history(),
        cursor: 0,
        refreshing: None,
    });
    app.begin_undo_block();
    assert_eq!(
        app.banner(),
        Some(stikk_core::undo_unavailable(28).as_str())
    );
    assert!(!app.has_overlay());
    assert!(rx.try_recv().is_err());
}

/// **The gate is commit's own** (§3.2): a session without AUTHOR readiness is told so before the
/// prompt opens, as `C` tells it.
#[test]
fn without_author_readiness_u_says_so_before_the_prompt() {
    let (mut app, rx) = from_state(
        "/repo",
        loaded(stikk_core::OrientationView {
            prikk_minor: 55,
            current_branch: stikk_model::CurrentBranch::Branch(
                stikk_model::RefName::parse("heads/main").expect("a ref name"),
            ),
            ..orientation_view(0, None, None)
        }),
    );
    app.push_screen(Screen::History {
        view: undo_history(),
        cursor: 0,
        refreshing: None,
    });
    app.begin_undo_block();
    assert_eq!(
        app.banner(),
        Some("undo-block needs AUTHOR signing readiness")
    );
    assert!(!app.has_overlay());
    assert!(rx.try_recv().is_err());
}

/// `U` from Block detail undoes the block that screen is showing.
#[test]
fn u_works_in_block_detail_too() {
    let (mut app, _rx) = from_state("/repo", loaded(undo_orientation()));
    let mut row = block_row(UNDO_BLOCK, 2, "Normal", &[UNDO_PARENT]);
    row.messages = vec![stikk_prikk::PatchMessage {
        patch_id: "p".repeat(64),
        message: "the mistake".to_string(),
    }];
    app.push_screen(Screen::BlockDetail {
        reff: "heads/main".into(),
        surface: crate::app::Surface::for_test(1),
        view: BlockDetailView {
            row,
            is_tip: true,
            state: stikk_core::BlockState::Unreported(30),
            patches: BlockPatches::Listed(Vec::new()),
        },
        cursor: 0,
        refreshing: None,
    });
    app.begin_undo_block();
    assert!(matches!(
        app.top_overlay(),
        Some(Overlay::UndoMessage { .. })
    ));
}

/// Cancelling either step abandons the flow, so no token is left armed for the next one.
#[test]
fn escaping_the_prompt_or_the_card_abandons_the_undo() {
    let (mut app, rx) = undoing();
    app.begin_undo_block();
    app.back();
    assert!(!app.has_overlay());

    app.begin_undo_block();
    app.select();
    let seq = next_request(&rx).seq;
    app.apply(Response {
        seq,
        kind: ResponseKind::UndoPreview(Ok(undo_preview_outcome())),
    });
    app.back();
    assert!(!app.has_overlay());
    // Nothing stays armed: a stray `Enter` on a card this flow did not open runs nothing.
    app.push_overlay(Overlay::Confirmation {
        summary: Box::new(confirmation_summary(None)),
        tier: Tier::Three,
        typed: String::new(),
        error: None,
    });
    app.select();
    assert!(rx.try_recv().is_err(), "nothing was dispatched");
}

/// **From the palette, where there is no block**, `U` says what it needs rather than doing
/// nothing.
#[test]
fn u_with_no_block_under_the_cursor_says_what_it_needs() {
    let (mut app, rx) = from_state("/repo", loaded(undo_orientation()));
    app.begin_undo_block();
    assert_eq!(app.banner(), Some(App::UNDO_NEEDS_A_BLOCK));
    assert!(rx.try_recv().is_err());
}

// =============================================================================================
// RFC 063 Handoff B — what prikk checked, and the import it would refuse (decisions 6 and 8).
// =============================================================================================

/// The Bundle view as prikk 0.58 reads it, with an `invalid` seal and prikk's own refusal.
fn bundle_screen_at_0_58(app: &mut App, rx: &mpsc::Receiver<Request>, refused: bool) {
    let verified: Vec<String> = vec![
        "bundle verifies: heads/main".to_string(),
        format!("tip block: {TIP}"),
    ];
    let mut preview = stikk_prikk::BundlePreviewRead {
        bundle_ref: "heads/main".to_string(),
        local_ref: "heads/main".to_string(),
        connectivity: stikk_prikk::Connectivity::FastForward,
        conflict: Some(stikk_prikk::BundleConflict::AppliesCleanly),
        conflict_detail: None,
        sealed_by: vec!["shared".to_string()],
        sealed_by_note: "recorded signer identity, continuity only -- not a trust decision"
            .to_string(),
        effects: Vec::new(),
        rename_note: "a moved path is not yet distinguishable".to_string(),
        seal_outcomes: Some(vec![stikk_prikk::SealOutcome {
            key_id: "shared".to_string(),
            outcome: if refused {
                stikk_prikk::SealVerdict::Invalid
            } else {
                stikk_prikk::SealVerdict::Sound
            },
        }]),
        import_refusals: Some(Vec::new()),
    };
    if refused {
        preview.import_refusals = Some(vec![stikk_prikk::ImportRefusal {
            id: "forged-publication-signature".to_string(),
            message: "precondition not met: ref-state carries a MAINTAINER signature by adopted \
                      key shared that does not verify"
                .to_string(),
        }]);
    }
    let warning =
        refused.then(|| stikk_core::invalid_seal_warning("shared", Some(&"e".repeat(64))));
    app.begin_open_bundle();
    type_in(app, "/tmp/v1.bundle");
    app.select();
    let req = next_request(rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::OpenBundle(Ok(stikk_core::BundleOpened::Read(Box::new(
            stikk_core::BundleView {
                path: "/tmp/v1.bundle".to_string(),
                verified,
                note: None,
                preview,
                sentence: stikk_core::WOULD_BRING_FORWARD,
                sealers: stikk_core::SealerTrustRead::Judged(vec![stikk_core::Sealer {
                    key_id: "shared".to_string(),
                    trust: stikk_core::SealerTrust::Checked(if refused {
                        stikk_prikk::SealVerdict::Invalid
                    } else {
                        stikk_prikk::SealVerdict::Sound
                    }),
                    trusted_here: Some("e".repeat(64)),
                }]),
                warning,
            },
        )))),
    });
}

/// **`I` does nothing where prikk says the import would be refused**: no request is dispatched,
/// so nothing is spawned, and the card is what answers.
#[test]
fn rfc063_the_import_key_does_nothing_when_prikk_would_refuse() {
    let (mut app, rx) = bundle_app(58);
    bundle_screen_at_0_58(&mut app, &rx, true);
    app.close_overlay();
    app.begin_import();
    assert!(
        rx.try_recv().is_err(),
        "no preview was dispatched, so nothing was spawned"
    );
    assert!(!app.has_overlay(), "and no loading overlay was opened");
}

/// **A sound seal with an empty refusal list imports as before**: `I` dispatches the preview.
#[test]
fn rfc063_a_sound_seal_still_imports() {
    let (mut app, rx) = bundle_app(58);
    bundle_screen_at_0_58(&mut app, &rx, false);
    assert!(!app.has_overlay(), "nothing is wrong, so no warning");
    app.begin_import();
    let req = next_request(&rx);
    assert!(matches!(req.kind, RequestKind::ImportPreview { .. }));
}

// ---------------------------------------------------------------------------------------------
// The reading path, and the confirm key that waits for it (RFC 060 decision 3; Handoff A §3)
// ---------------------------------------------------------------------------------------------

/// An app with a commit's confirmation card open and its token armed — the shape
/// `confirming_a_commit_dispatches_confirm_execute_and_a_success_shows_the_result_verbatim` drives,
/// stopped one key earlier.
fn commit_awaiting_confirmation() -> (App, std::sync::mpsc::Receiver<Request>) {
    let (mut app, rx) = from_state("/repo", loaded(author_orientation_view()));
    app.begin_commit();
    app.input_char('x');
    read_the_card(&mut app);
    app.select(); // the message step -> a preview request
    let preview = next_request(&rx);
    let backend = commit_backend();
    let outcome = commit_preview(
        &backend,
        std::path::Path::new("/repo"),
        "heads/main",
        &a_message(),
    )
    .expect("preview succeeds");
    app.apply(Response {
        seq: preview.seq,
        kind: ResponseKind::CommitPreview(Ok(outcome)),
    });
    (app, rx)
}

/// **Every action the catalog lists is one this build runs** (RFC 061 decision 1): the catalog is
/// what a reader is offered — in the palette, in an action list, on the key line — so an entry
/// nothing answers would be an offer stikk cannot keep.
#[test]
fn every_catalog_action_runs() {
    for action in stikk_core::actions::all() {
        let (mut app, _rx) = open_with_first_read(Ok(view_on(CurrentBranch::NotReported, false)));
        assert!(
            app.run_action(action.id),
            "{} is listed and nothing runs it",
            action.id
        );
    }
    // And an id nobody listed is refused rather than silently ignored.
    let (mut app, _rx) = open_with_first_read(Ok(view_on(CurrentBranch::NotReported, false)));
    assert!(!app.run_action("no.such.action"));
}

// =============================================================================================
// RFC 061 decision 3 — what Enter opens.
// =============================================================================================

/// Which focus a run ended on, without its payload.
fn focus_label(app: &App) -> String {
    format!("{:?}", app.focus())
        .chars()
        .take_while(|c| *c != '(' && *c != ' ')
        .collect()
}

/// **Enter, Enter and the right arrow each do what `Enter` alone did** (RFC 061 decision 3),
/// asserted against the request the next screen is read with.
#[test]
fn enter_twice_and_the_right_arrow_agree_with_yesterdays_enter() {
    // On History, the tip selected: both paths ask prikk for the same block's state.
    let on_history = |act: fn(&mut App)| -> String {
        let (mut app, rx) = from_state("/repo", loaded(files_orientation_view()));
        app.select_screen_or_row();
        let req = next_request(&rx);
        app.apply(Response {
            seq: req.seq,
            kind: ResponseKind::History(Ok(two_block_history())),
        });
        act(&mut app);
        format!("{:?}", next_request(&rx).kind)
    };
    let arrow = on_history(|app| app.select_screen_or_row());
    let twice = on_history(|app| {
        app.select();
        app.select();
    });
    assert_eq!(arrow, twice, "the two paths read different things");
    assert!(arrow.contains("BlockState"), "{arrow}");

    // And on the Queue: the selected patch, read once either way.
    let on_queue = |act: fn(&mut App)| -> String {
        let (mut app, rx) = from_state("/repo", loaded(files_orientation_view()));
        app.open_queue();
        let req = next_request(&rx);
        app.apply(Response {
            seq: req.seq,
            kind: ResponseKind::Queue(Ok(queue_view_with("4 patch(es) queued for heads/main"))),
        });
        act(&mut app);
        format!("{:?}", next_request(&rx).kind)
    };
    let arrow = on_queue(|app| app.select_screen_or_row());
    let twice = on_queue(|app| {
        app.select();
        app.select();
    });
    assert_eq!(arrow, twice);
    assert!(arrow.contains("PatchDetail"), "{arrow}");
}

/// **A ref row, both ways** (decision 3): the picker's rows are rows, so Enter asks first and the
/// right arrow focuses at once.
#[test]
fn a_ref_row_focuses_either_way() {
    let picked = |act: fn(&mut App)| -> (Option<String>, String) {
        let (mut app, rx) = open_with_first_read(Ok(view_on(CurrentBranch::NotReported, false)));
        let refs_req = next_request(&rx);
        app.apply(Response {
            seq: refs_req.seq,
            kind: ResponseKind::Refs(Ok(ref_list(vec![
                ref_entry("heads/main"),
                ref_entry("heads/dev"),
            ]))),
        });
        app.nav_down();
        act(&mut app);
        (
            app.focused_ref().map(ToString::to_string),
            focus_label(&app),
        )
    };
    let arrow = picked(|app| app.select_screen_or_row());
    let twice = picked(|app| {
        app.select();
        app.select();
    });
    assert_eq!(arrow, twice);
    assert_eq!(arrow.0.as_deref(), Some("heads/dev"));
}

/// **The list closes on each of `Esc`, the left arrow and `q`** (decision 3) — all three are the
/// catalog's `app.back`, which `keys::tests::back_is_left_esc_and_q` asserts, and this is what it
/// does to the list.
#[test]
fn the_action_list_closes_on_back() {
    let (mut app, _rx) = from_state("/repo", loaded(files_orientation_view()));
    app.select();
    assert!(
        matches!(app.top_overlay(), Some(Overlay::ActionList { .. })),
        "{:?}",
        app.top_overlay()
    );
    app.back();
    assert!(!app.has_overlay(), "{:?}", app.top_overlay());
    // And the screen under it is untouched.
    assert!(matches!(app.focus(), Focus::Orientation(_)));
}

/// **Enter inside a card is unchanged** (RFC 061 trap 4): only a row list answers it with actions.
#[test]
fn enter_inside_a_card_opens_no_action_list() {
    let (mut app, _rx) = from_state("/repo", loaded(files_orientation_view()));
    app.open_glossary();
    app.select();
    assert!(
        matches!(app.top_overlay(), Some(Overlay::Glossary)),
        "{:?}",
        app.top_overlay()
    );
    // A card that takes no Enter at all keeps it: the key does not fall through to the screen
    // under it, and no list opens.
    app.back();
    app.push_overlay(Overlay::Operations {
        operations: Vec::new(),
    });
    app.select();
    assert!(
        matches!(app.top_overlay(), Some(Overlay::Operations { .. })),
        "{:?}",
        app.top_overlay()
    );
}

// =============================================================================================
// RFC 061 review v1 C2 — the left arrow goes back, and never quits.
// =============================================================================================

/// **At the root, `←` does nothing at all** — it does not quit, and it does not change the screen.
/// `Esc` and `q` quit there, as they always have.
#[test]
fn the_left_arrow_never_quits_and_esc_and_q_still_do() {
    let (mut app, _rx) = from_state("/repo", loaded(files_orientation_view()));
    let before = format!("{:?}", app.focus());
    // Three presses at the root, which is three more than it takes to end a session by accident.
    for _ in 0..3 {
        app.back_without_quit();
        assert!(!app.should_quit(), "the left arrow quit stikk");
    }
    assert_eq!(format!("{:?}", app.focus()), before, "the screen changed");
    assert!(matches!(app.focus(), Focus::Orientation(_)));

    // `Esc` and `q` are unchanged: both arrive at `back`, which quits at the root.
    let quits = |label: &str| {
        let (mut app, _rx) = from_state("/repo", loaded(files_orientation_view()));
        app.back();
        assert!(app.should_quit(), "{label} did not quit at the root");
    };
    quits("Esc");
    quits("q");
}

/// **And it still goes back everywhere else**: a card, a banner, a screen — the same steps `Esc`
/// takes, in the same order.
#[test]
fn the_left_arrow_goes_back_through_every_step_but_the_last() {
    let (mut app, rx) = from_state("/repo", loaded(files_orientation_view()));
    // A card on top of a screen: the card goes first, then the screen, then nothing.
    app.select_screen_or_row();
    let req = next_request(&rx);
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::History(Ok(two_block_history())),
    });
    assert!(matches!(app.focus(), Focus::History(..)));
    app.select();
    assert!(matches!(
        app.top_overlay(),
        Some(Overlay::ActionList { .. })
    ));
    app.back_without_quit();
    assert!(!app.has_overlay(), "the card is closed");
    assert!(matches!(app.focus(), Focus::History(..)));
    app.back_without_quit();
    assert!(
        matches!(app.focus(), Focus::Orientation(_)),
        "the screen is popped"
    );
    assert!(!app.should_quit());
}

// ---------------------------------------------------------------------------------------------
// The reading, reported rather than drawn (RFC 067 decision 4; Handoff A §4.4/§4.6)
// ---------------------------------------------------------------------------------------------

/// **No report means "at the end" for the scroll decision, and "not seen" for the evidence**
/// (§4.4).
///
/// Those two answers are not symmetrical, and both halves matter. An undrawn surface used to say
/// *"at the end"* because its `max` was zero, and every handler test that never draws depends on
/// that — while `seen` was false, which is what keeps a confirmation closed. A front end that never
/// reports therefore gets a working keyboard and no confirmations, which is the safe failure.
#[test]
fn a_surface_nobody_has_reported_on_is_at_the_end_and_unread() {
    let (mut app, _rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_glossary();
    assert!(
        app.reading_surface().is_some(),
        "an overlay on top is a surface"
    );
    assert!(app.at_end(), "no report: the end is treated as on screen");
    assert!(
        !app.more_above(),
        "no report: nothing is scrolled off the top"
    );
    assert!(!app.seen_whole_card(), "no report: nothing has been read");
    // So `↓` is not answered with a scroll: it falls through to whatever the card selects, which
    // for the Glossary is nothing at all.
    assert_eq!(
        app.handle(Intent::Down),
        Effect::None,
        "with the end on screen, the press is not a scroll"
    );
}

/// **A confirmation with no report cannot be confirmed** (§4.6.1) — and nothing is dispatched.
///
/// No drawing anywhere in this test: the card is never laid out, so nothing can have reported that
/// it was read, so the gate stays closed. This is the same guarantee
/// `enter_on_an_unread_confirmation_dispatches_nothing` proves through a window too small for the
/// card, reached here with no window at all.
#[test]
fn a_card_that_was_never_reported_on_cannot_be_confirmed() {
    let (mut app, rx) = commit_awaiting_confirmation();
    assert!(
        matches!(app.top_overlay(), Some(Overlay::Confirmation { .. })),
        "a confirmation is on top"
    );
    app.handle(Intent::Run(
        stikk_core::actions::by_key(stikk_core::Key::Enter).expect("Enter is bound"),
    ));
    assert!(
        rx.try_recv().is_err(),
        "an unread card must dispatch nothing at all"
    );
    assert!(
        matches!(app.top_overlay(), Some(Overlay::Confirmation { .. })),
        "and the card stays open"
    );

    // **The control**: the same press, after a report that the end was on screen, does dispatch.
    // Without this the test above would pass even if `Enter` reached nothing at all.
    let surface = app.reading_surface().expect("the card is a surface");
    app.report_reading(Reading {
        surface,
        more_above: true,
        at_end: true,
    });
    app.handle(Intent::Run(
        stikk_core::actions::by_key(stikk_core::Key::Enter).expect("Enter is bound"),
    ));
    assert!(
        rx.try_recv().is_ok(),
        "a card reported read is a card that can be confirmed"
    );
}

/// **A report for a previous surface does not open the current card** (§4.6.2).
///
/// This is why the surface is in the report at all: a draw that finished after the reader moved on
/// would otherwise mark a card read that nobody has seen. Here the first card is read to its end,
/// and its report arrives after a second card is on top.
#[test]
fn a_report_for_a_previous_surface_does_not_open_the_current_card() {
    let (mut app, _rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_glossary();
    let first = app.reading_surface().expect("the Glossary is a surface");
    app.open_refusals();
    let second = app.reading_surface().expect("the next card is a surface");
    assert_ne!(first, second, "a new card is a new surface");

    app.report_reading(Reading {
        surface: first,
        more_above: true,
        at_end: true,
    });
    assert!(
        !app.seen_whole_card(),
        "a late report cannot mark the newer card read"
    );
    assert!(
        app.at_end(),
        "and the current surface still has no report of its own"
    );
}

/// **An `at_end` report opens the card, and a later report does not close it again** (§4.6.3).
///
/// The latch is a fact about the reader, not about the offset: scrolling back up after reaching the
/// end does not unread what was read.
#[test]
fn an_at_end_report_opens_the_card_and_scrolling_back_does_not_close_it() {
    let (mut app, _rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_glossary();
    let surface = app.reading_surface().expect("the Glossary is a surface");

    app.report_reading(Reading {
        surface,
        more_above: true,
        at_end: true,
    });
    assert!(app.seen_whole_card(), "the end was on screen: it is read");

    // Scrolled back to the top: more above is gone, the end is no longer on screen.
    app.report_reading(Reading {
        surface,
        more_above: false,
        at_end: false,
    });
    assert!(
        app.seen_whole_card(),
        "what has been read stays read for this surface"
    );
    assert!(!app.at_end(), "but the position is this report's");
    assert!(!app.more_above(), "and so is what is above");
}

// ---------------------------------------------------------------------------------------------
// The offsets are forgotten when, and only when, nobody can return to them (review v1 F1)
// ---------------------------------------------------------------------------------------------

// ---------------------------------------------------------------------------------------------
// The two latches agree (review v1 F2)
// ---------------------------------------------------------------------------------------------

// ---------------------------------------------------------------------------------------------
// A card that takes another card's place is a new card (Handoff C §4; the 0.22.0 regression)
// ---------------------------------------------------------------------------------------------

/// **The gate holds across the swap.** Drives one flow's `Overlay::Loading` to the point where its
/// answer replaces it, and holds the card that appears to the rule.
///
/// The Loading card is one line, so its first draw really does put its end on screen and the latch
/// really does set — that is not a contrivance, it is what happens. In 0.22.0 the confirmation that
/// replaced it kept that surface and was therefore born *read*, and one `Enter` committed it. So:
///
/// 1. the Loading card is on top, and is reported read to its end;
/// 2. the answer arrives;
/// 3. the card that appears has **a different surface** and is **not read**;
/// 4. a report for **its own** surface is what opens it.
fn the_gate_holds_across_the_swap(app: &mut App, answer: impl FnOnce(&mut App)) {
    assert!(
        matches!(app.top_overlay(), Some(Overlay::Loading { .. })),
        "this flow should be waiting on a Loading card, found {:?}",
        app.top_overlay()
    );
    let loading = app.reading_surface().expect("a card on top is a surface");
    app.report_reading(Reading {
        surface: loading,
        more_above: false,
        at_end: true,
    });
    assert!(
        app.seen_whole_card(),
        "the Loading card's own end was on screen, so it is read"
    );

    answer(app);

    let (card, surface) = app.top_card().expect("a card is on top after the answer");
    assert!(
        matches!(card, Overlay::Confirmation { .. }),
        "the answer should open a confirmation, found {card:?}"
    );
    assert_ne!(
        surface, loading,
        "a card that takes another's place is a new card"
    );
    assert!(
        !app.seen_whole_card(),
        "and it is unread until it has been read"
    );

    app.report_reading(Reading {
        surface,
        more_above: false,
        at_end: true,
    });
    assert!(
        app.seen_whole_card(),
        "a report for its own surface is what opens it"
    );
}

/// Commit — `apply_commit_preview` (`app.rs:5301`).
#[test]
fn a_commit_confirmation_does_not_inherit_the_loading_cards_reading() {
    let (mut app, rx) = from_state("/repo", loaded(author_orientation_view()));
    app.begin_commit();
    app.input_char('x');
    app.select();
    let req = next_request(&rx);
    let backend = commit_backend();
    let outcome = commit_preview(
        &backend,
        std::path::Path::new("/repo"),
        "heads/main",
        &a_message(),
    )
    .expect("a scripted backend's preview always succeeds");
    the_gate_holds_across_the_swap(&mut app, |app| {
        app.apply(Response {
            seq: req.seq,
            kind: ResponseKind::CommitPreview(Ok(outcome)),
        });
    });
}

/// Seal — `apply_seal_preview` (`app.rs:5370`), the site the handoff names.
#[test]
fn a_seal_confirmation_does_not_inherit_the_loading_cards_reading() {
    let (mut app, rx) = from_state(
        "/repo",
        loaded(maintainer_orientation_view(1, Some("heads/main"))),
    );
    app.begin_seal();
    let req = next_request(&rx);
    let backend = seal_backend();
    let outcome = seal_preview(&backend, std::path::Path::new("/repo"), "heads/main")
        .expect("a scripted backend's preview always succeeds");
    the_gate_holds_across_the_swap(&mut app, |app| {
        app.apply(Response {
            seq: req.seq,
            kind: ResponseKind::SealPreview(Ok(outcome)),
        });
    });
}

/// Switch — `apply_switch_preview` (`app.rs:5558`).
#[test]
fn a_switch_confirmation_does_not_inherit_the_loading_cards_reading() {
    let (mut app, rx) = switch_picker(switch_view(52, "heads/main"), 1);
    app.begin_switch_branch();
    let req = next_request(&rx);
    the_gate_holds_across_the_swap(&mut app, |app| {
        app.apply(Response {
            seq: req.seq,
            kind: ResponseKind::SwitchPreview(Ok(switch_core_preview())),
        });
    });
}

/// Undo — `apply_undo_preview` (`app.rs:2886`).
#[test]
fn an_undo_confirmation_does_not_inherit_the_loading_cards_reading() {
    let (mut app, rx) = undoing();
    app.begin_undo_block();
    app.input_char('!');
    app.select();
    let req = next_request(&rx);
    the_gate_holds_across_the_swap(&mut app, |app| {
        app.apply(Response {
            seq: req.seq,
            kind: ResponseKind::UndoPreview(Ok(undo_preview_outcome())),
        });
    });
}

/// Ref write — `apply_ref_write_preview` (`app.rs:5455`).
#[test]
fn a_ref_write_confirmation_does_not_inherit_the_loading_cards_reading() {
    let (mut app, rx) = open_picker(0);
    app.begin_create_branch();
    for ch in "feature".chars() {
        app.input_char(ch);
    }
    app.select();
    let req = next_request(&rx);
    let backend = NullBackend::supported();
    let preview = stikk_core::create_branch_preview(
        &backend,
        std::path::Path::new("/repo"),
        "heads/feature",
        "heads/main",
    )
    .expect("a scripted backend's preview always succeeds");
    the_gate_holds_across_the_swap(&mut app, |app| {
        app.apply(Response {
            seq: req.seq,
            kind: ResponseKind::RefWritePreview(Ok(preview)),
        });
    });
}

/// Merge — `apply_merge_preview` (`app.rs:3177`).
#[test]
fn a_merge_confirmation_does_not_inherit_the_loading_cards_reading() {
    let armed = merge_core_preview();
    let (mut app, rx) = merge_picker(
        merge_view(53, "heads/other", 0, None),
        Some("heads/feature"),
        0,
    );
    app.begin_merge_plan();
    let seq = next_request(&rx).seq;
    app.apply(Response {
        seq,
        kind: ResponseKind::MergePlan(Ok(stikk_core::MergePlanRead::Read(Box::new(
            stikk_core::MergePlanView {
                from: "heads/feature".into(),
                into: "heads/main".into(),
                baseline: "88f34150e099".into(),
                lines: vec!["evidence outcome: Confluent".into()],
                outcome: stikk_prikk::MergeOutcome::Confluent,
                next_step: None,
                right_operations: Some(1),
            },
        )))),
    });
    app.select_screen_or_row();
    let seq = next_request(&rx).seq;
    the_gate_holds_across_the_swap(&mut app, |app| {
        app.apply(Response {
            seq,
            kind: ResponseKind::MergePreview(Ok(armed)),
        });
    });
}

/// Import — `apply_import_preview` (`app.rs:2446`).
#[test]
fn an_import_confirmation_does_not_inherit_the_loading_cards_reading() {
    let (mut app, rx) = bundle_app(53);
    bundle_screen(&mut app, &rx, Some(TIP));
    app.begin_import();
    let req = next_request(&rx);
    let token = stikk_core::import_preview(
        &stikk_prikk::NullBackend::supported()
            .with_version(0, 53, 0)
            .with_bundle_verify(vec![format!("tip block: {TIP}")])
            .with_bundle_preview(stikk_prikk::BundlePreviewRead {
                bundle_ref: "heads/main".to_string(),
                local_ref: "heads/main".to_string(),
                connectivity: stikk_prikk::Connectivity::FastForward,
                conflict: Some(stikk_prikk::BundleConflict::AppliesCleanly),
                conflict_detail: None,
                sealed_by: Vec::new(),
                sealed_by_note: "n".to_string(),
                effects: Vec::new(),
                rename_note: "r".to_string(),
                seal_outcomes: None,
                import_refusals: None,
            })
            .with_refs(Vec::new()),
        std::path::Path::new("/repo"),
        std::path::Path::new("/tmp/v1.bundle"),
        200,
    )
    .expect("a preview");
    let stikk_core::ImportPreview::Ready { token } = token else {
        panic!("a first import arms");
    };
    the_gate_holds_across_the_swap(&mut app, |app| {
        app.apply(Response {
            seq: req.seq,
            kind: ResponseKind::ImportPreview(Ok(stikk_core::ImportPreview::Ready { token })),
        });
    });
}

/// Trust write — `arm_trust_confirmation` (`app.rs:1609`), reached by the adopt flow.
#[test]
fn a_trust_confirmation_does_not_inherit_the_loading_cards_reading() {
    let (mut app, rx) = on_trust();
    let backend = NullBackend::supported()
        .with_version(0, 56, 0)
        .with_trusted_keys(vec![stikk_prikk::TrustedKey {
            key_id: RFC056_MINE.to_string(),
            public_key: RFC056_MINE_KEY.to_string(),
            defect: None,
            defect_message: None,
        }]);
    let stikk_core::AdoptPreview::Ready { token } = stikk_core::adopt_preview(
        &backend,
        std::path::Path::new("/repo"),
        Readiness {
            read_only: false,
            author_retired: false,
            ..Readiness::none()
        },
        RFC056_NEW_ID,
        RFC056_NEW_KEY,
    )
    .expect("the preview answers") else {
        panic!("expected an armed adopt: the id is not in the list");
    };
    app.begin_adopt_key();
    for ch in RFC056_NEW_KEY.chars() {
        app.input_char(ch);
    }
    app.select();
    for ch in RFC056_NEW_ID.chars() {
        app.input_char(ch);
    }
    app.select();
    let req = next_request(&rx);
    the_gate_holds_across_the_swap(&mut app, |app| {
        app.apply(Response {
            seq: req.seq,
            kind: ResponseKind::TrustAdoptPreview(Ok(stikk_core::AdoptPreview::Ready { token })),
        });
    });
}

/// Export — `apply_export_preview` (`app.rs:3081`).
#[test]
fn an_export_confirmation_does_not_inherit_the_loading_cards_reading() {
    let mut view = orientation_view(0, None, Some("abc123"));
    view.prikk_minor = 53;
    let (mut app, rx) = picker(
        view,
        vec![entry("heads/main", false)],
        stikk_prikk::UnpublishedBranch::None,
        0,
    );
    app.begin_export();
    type_in(&mut app, "out.bundle");
    app.select();
    let req = next_request(&rx);
    let RequestKind::ExportPreview { target } = &req.kind else {
        panic!("expected an ExportPreview, got {:?}", req.kind);
    };
    let preview = stikk_core::export_preview(
        &NullBackend::supported().with_version(0, 53, 0),
        std::path::Path::new("/repo"),
        &target.reff,
        &target.output,
    )
    .expect("a scripted backend's preview always succeeds");
    the_gate_holds_across_the_swap(&mut app, |app| {
        app.apply(Response {
            seq: req.seq,
            kind: ResponseKind::ExportPreview(Ok(preview)),
        });
    });
}

/// Save — `apply_save_preview` (`app.rs:2968`), reached by `f` on a file.
#[test]
fn a_save_confirmation_does_not_inherit_the_loading_cards_reading() {
    let (mut app, rx) = from_state("/repo", loaded(files_orientation_view()));
    block_with_files(&mut app, &rx, 55);
    app.begin_save_file();
    app.select();
    let req = next_request(&rx);
    let RequestKind::SaveFilePreview { target } = &req.kind else {
        panic!("expected a SaveFilePreview, got {:?}", req.kind);
    };
    let preview = stikk_core::save_file_preview(
        &NullBackend::supported()
            .with_version(0, 55, 0)
            .with_file_meta(stikk_prikk::FileMeta {
                kind: "file".to_string(),
                encoding: "text".to_string(),
                mode: 0o100_644,
                size: 12,
            }),
        std::path::Path::new("/repo"),
        &target.block,
        &target.path,
        &target.output,
    )
    .expect("a scripted backend's preview always succeeds");
    if let stikk_core::SaveFilePreview::Blocked(why) = &preview {
        panic!("the scripted save preview was blocked: {why}");
    }
    the_gate_holds_across_the_swap(&mut app, |app| {
        app.apply(Response {
            seq: req.seq,
            kind: ResponseKind::SaveFilePreview(Ok(preview)),
        });
    });
}

/// **A card replaced below the top leaves the reader where they are** (trap 1).
///
/// The other half of the rule: minting on every replace would throw away the latch of the card the
/// reader *is* reading, which would erase the fact that they scrolled to its end. So a preview's
/// answer landing under an open card changes neither the top's surface nor its reading.
#[test]
fn an_answer_that_lands_below_the_top_leaves_the_tops_reading_alone() {
    let (mut app, rx) = from_state("/repo", loaded(author_orientation_view()));
    app.begin_commit();
    app.input_char('x');
    app.select();
    let req = next_request(&rx);

    // A card the reader opens over the one waiting for its answer, and reads to the end.
    app.open_glossary();
    let top = app.reading_surface().expect("the Glossary is a surface");
    app.report_reading(Reading {
        surface: top,
        more_above: false,
        at_end: true,
    });
    assert!(app.seen_whole_card());

    let backend = commit_backend();
    let outcome = commit_preview(
        &backend,
        std::path::Path::new("/repo"),
        "heads/main",
        &a_message(),
    )
    .expect("a scripted backend's preview always succeeds");
    app.apply(Response {
        seq: req.seq,
        kind: ResponseKind::CommitPreview(Ok(outcome)),
    });

    assert_eq!(
        app.reading_surface(),
        Some(top),
        "the reader is still reading the Glossary"
    );
    assert!(
        app.seen_whole_card(),
        "and what they read stays read: the answer landed underneath"
    );
    assert!(
        matches!(app.top_overlay(), Some(Overlay::Glossary)),
        "the Glossary is still on top, found {:?}",
        app.top_overlay()
    );
}

// =============================================================================================
// RFC 070 Handoff D's review, C3 — the palette lists the front end's own entries too.
// =============================================================================================

/// **The entries a window would hand in** — the theme's chooser, which the catalog lists under
/// the desktop's own and no renderer can run (RFC 070 Handoff D §2).
fn front_end() -> &'static [&'static stikk_core::Action] {
    static ENTRIES: std::sync::OnceLock<Vec<&'static stikk_core::Action>> =
        std::sync::OnceLock::new();
    ENTRIES
        .get_or_init(|| {
            stikk_core::actions::desktops_own()
                .iter()
                .filter(|action| action.id.starts_with("window.theme-"))
                .collect()
        })
        .as_slice()
}

/// **A terminal's palette is what it always was** (review C3): given no entries, every filter
/// answers exactly the catalog's own rows, in the catalog's own order.
#[test]
fn a_front_end_that_offers_nothing_has_the_palette_it_had() {
    let (app, _rx) = open_with_first_read(Ok(view_on(CurrentBranch::NotReported, false)));
    for filter in ["", "the", "commit", "z", "Use high contrast"] {
        let mine: Vec<&str> = app
            .palette_matching(filter)
            .iter()
            .map(|action| action.id)
            .collect();
        let catalog: Vec<&str> = stikk_core::actions::matching(filter)
            .iter()
            .map(|action| action.id)
            .collect();
        assert_eq!(mine, catalog, "the palette changed for {filter:?}");
    }
}

/// **Given entries, the palette lists them, filters them and reaches them** — and `Enter` hands
/// the id straight back.
#[test]
fn the_palette_lists_filters_and_returns_a_front_ends_own_entry() {
    let (mut app, _rx) = open_with_first_read(Ok(view_on(CurrentBranch::NotReported, false)));
    app.front_end_offers(front_end());

    // Listed, after the catalog's own.
    let all = app.palette_matching("");
    assert_eq!(
        all.len(),
        stikk_core::actions::matching("").len() + front_end().len()
    );
    assert_eq!(
        all[all.len() - front_end().len()].id,
        front_end()[0].id,
        "the front end's own come after the catalog's, in the order it gave them"
    );

    // Filtered by name, like every other row.
    let narrowed = app.palette_matching("high contrast");
    assert_eq!(
        narrowed.iter().map(|a| a.id).collect::<Vec<_>>(),
        vec!["window.theme-high-contrast"],
        "a filter that only the front end's entry matches leaves only it"
    );

    // The cursor reaches it, and `Enter` hands back its id and nothing else.
    app.open_palette();
    for ch in "high contrast".chars() {
        app.input_char(ch);
    }
    assert_eq!(app.palette_matching("high contrast").len(), 1);
    assert_eq!(
        app.handle(Intent::Run(
            stikk_core::actions::by_id("row.actions").expect("Enter is a catalog action")
        )),
        Effect::FrontEnd("window.theme-high-contrast"),
        "the program hands the id back rather than running it"
    );
    assert!(
        !matches!(app.top_overlay(), Some(Overlay::Palette { .. })),
        "and the palette closed, as it does for any row it ran: {:?}",
        app.top_overlay()
    );
}

/// **An id the program was not given never comes back out** (review C3's tightening): the only
/// ids `select` can answer are the ones the front end handed in, so a name that matches nothing —
/// or an entry a front end forgot to offer — cannot become an action.
#[test]
fn an_id_outside_both_lists_is_never_handed_back() {
    let (mut app, _rx) = open_with_first_read(Ok(view_on(CurrentBranch::NotReported, false)));
    // Nothing offered: the same entry's *name* typed in full matches no row at all.
    app.open_palette();
    for ch in "Use high contrast".chars() {
        app.input_char(ch);
    }
    assert!(
        app.palette_matching("Use high contrast").is_empty(),
        "no row matches, because nothing was offered"
    );
    assert_eq!(
        app.handle(Intent::Run(
            stikk_core::actions::by_id("row.actions").expect("Enter is a catalog action")
        )),
        Effect::None,
        "Enter on a palette with no matching row does nothing at all"
    );
    // And an id the program has never heard of is still not run.
    assert!(!app.run_action("window.theme-high-contrast"));
}

/// **A list is walked from the first press; a text is read first** (RFC 070 Handoff D's review,
/// C2) — the program's own half of the decision, with no front end in it.
///
/// **The run that fails it:** the same two cards with the `is_a_list` condition taken out. The
/// palette then scrolls instead of walking, which is what the window did until this review and
/// what the terminal never did — because the terminal reports nothing for a list and this branch
/// never saw a `false` there.
#[test]
fn a_list_is_walked_and_a_text_is_read_before_it_is_chosen_from() {
    let (mut app, _rx) = open_with_first_read(Ok(view_on(CurrentBranch::NotReported, false)));
    app.open_palette();
    let surface = app.reading_surface().expect("the palette is a surface");
    // The front end reports a card far longer than the window: its end is nowhere in view.
    app.report_reading(Reading {
        surface,
        more_above: false,
        at_end: false,
    });
    assert!(!app.at_end());
    for step in 1..=3 {
        assert_eq!(
            app.nav_down(),
            Effect::None,
            "press {step} moves the cursor rather than asking for a scroll"
        );
        assert_eq!(app.overlay_cursor(), Some(step));
    }

    // The Glossary is a text: the same report holds `↓` to scrolling.
    app.back();
    app.open_glossary();
    let surface = app.reading_surface().expect("the Glossary is a surface");
    app.report_reading(Reading {
        surface,
        more_above: false,
        at_end: false,
    });
    assert!(
        matches!(app.nav_down(), Effect::Scroll { .. }),
        "a text is read to its end before anything is chosen from it"
    );
}

// -------------------------------------------------------------------------------------------
// RFC 079 Handoff C §0.4 — a mistyped name keeps the card open, and says why
// -------------------------------------------------------------------------------------------

/// **A remove-key confirmation, armed and read**, for §0.4's cases.
///
/// Trust is the one category whose tier is `ThreeTyped` and has operations
/// (`RequestCategory::tier`; `Recovery` is `ThreeTyped` too and no operation uses it yet), so this
/// is the shape every typed confirmation has.
fn on_a_typed_confirmation() -> (App, mpsc::Receiver<Request>, String) {
    let (mut app, rx) = on_trust();
    app.nav_down();
    assert!(app.run_action("trust.remove"));
    let Request { seq, kind, .. } = next_request(&rx);
    assert!(
        matches!(kind, RequestKind::TrustRemovePreview { .. }),
        "{kind:?}"
    );
    let backend = stikk_prikk::NullBackend::supported().with_trusted_keys(vec![
        stikk_prikk::TrustedKey {
            key_id: RFC056_THEIRS.to_string(),
            public_key: RFC056_THEIRS_KEY.to_string(),
            defect: None,
            defect_message: None,
        },
        stikk_prikk::TrustedKey {
            key_id: RFC056_MINE.to_string(),
            public_key: RFC056_MINE_KEY.to_string(),
            defect: None,
            defect_message: None,
        },
    ]);
    let preview = stikk_core::remove_preview(
        &backend,
        std::path::Path::new("/repo"),
        trust_band_orientation().readiness,
        RFC056_THEIRS,
    )
    .expect("the fixture's read succeeds");
    assert!(
        matches!(preview, stikk_core::RemovePreview::Ready { .. }),
        "the fixture arms the card: {preview:?}"
    );
    app.apply(Response {
        seq,
        kind: ResponseKind::TrustRemovePreview(Ok(preview)),
    });
    // **Read to its end**, so the reading gate is not what this measures.
    read_to_the_end(&mut app);
    (app, rx, RFC056_THEIRS.to_string())
}

/// The card on top, reported as read to its end.
fn read_to_the_end(app: &mut App) {
    let surface = app.reading_surface().expect("the card is a surface");
    app.report_reading(Reading {
        surface,
        more_above: false,
        at_end: true,
    });
}

/// **Typed character by character**, as a reader types — never one message carrying a whole name,
/// which is what hid the window's field losing characters (Handoff B, R, 2026-12-05).
fn type_into_the_card(app: &mut App, name: &str) {
    while let Some((Overlay::Confirmation { typed, .. }, _)) = app.top_card() {
        if typed.is_empty() {
            break;
        }
        app.handle(Intent::Backspace);
    }
    for ch in name.chars() {
        app.handle(Intent::Input(ch));
    }
    match app.top_card() {
        Some((Overlay::Confirmation { typed, .. }, _)) => {
            assert_eq!(typed, name, "every character reached the card");
        }
        other => panic!("the card takes text; got {other:?}"),
    }
}

/// **RFC 086 §1: what the stale trust card offers, and where it lands.**
///
/// §1 asks for exactly this check before anything is changed: *does the way out reopen the trust
/// card for the same row, or fall back to something generic?*
///
/// **It reopens the list, not the card** -- and that is recorded here rather than changed. The
/// stale card's one step is *Preview again*, which is `NextTarget::Refresh` for every cause
/// (RFC 013 §5: the only correct next step re-runs the **preview**, a read, never the execution),
/// and over the Trust screen `reload` re-reads the key list in place. The reader is put back on a
/// **refreshed list** with the card gone.
///
/// **Reopening the card for the row would be wrong here**, which is why this is not a finding: the
/// row is what moved. A removal is stale because the id is no longer in the list, so there may be
/// no row to draw a card over; an adopt is stale because the key is now in it. A card drawn from
/// the list stikk has just re-read is the only one that can be true, and the reader asks for it by
/// choosing the row -- one keystroke from where this lands.
#[test]
fn rfc086_a_stale_trust_card_offers_one_preview_again_that_re_reads_the_list() {
    let (mut app, rx, name) = on_a_typed_confirmation();
    // **Confirmed, with the name typed**, so the request that goes out is the write itself.
    type_into_the_card(&mut app, &name);
    read_to_the_end(&mut app);
    let _ = app.select();
    let Request { seq, kind, .. } = next_request(&rx);
    assert!(
        matches!(kind, RequestKind::TrustRemoveConfirmExecute { .. }),
        "{kind:?}"
    );
    // **And the list it was drawn from has moved under it**, which is the only answer core gives
    // back for that.
    app.apply(Response {
        seq,
        kind: ResponseKind::TrustWrite(Err(StikkError::Stale {
            operation: stikk_core::REMOVE_OPERATION.to_string(),
            cause: stikk_model::StaleCause::Trust,
        })),
    });

    // **Stale, with the trusted keys as the cause** -- never a refusal card, which would put
    // stikk's own sentence under prikk's label (design review C1).
    let Some(Overlay::Stale {
        cause,
        operation,
        next_steps,
        ..
    }) = app.top_overlay()
    else {
        panic!("expected a stale card, got {:?}", app.top_overlay());
    };
    assert_eq!(*cause, stikk_model::StaleCause::Trust);
    assert_eq!(operation, stikk_core::REMOVE_OPERATION);
    // **One way out, and it is a read.**
    assert_eq!(
        next_steps
            .iter()
            .map(|step| (step.label.clone(), step.target))
            .collect::<Vec<_>>(),
        vec![("Preview again".to_string(), stikk_core::NextTarget::Refresh)],
    );

    // **And it lands on the trust list, re-read.** Orientation is re-read too, as every refresh
    // does; what matters is that the screen's own request is the key list and not a generic one.
    let _ = rx.try_iter().count();
    app.select();
    let asked = rx.try_iter().map(|r| r.kind).collect::<Vec<_>>();
    assert!(
        asked
            .iter()
            .any(|kind| matches!(kind, RequestKind::TrustRead)),
        "the trust list is re-read: {asked:?}"
    );
    assert!(
        app.top_overlay().is_none(),
        "and the stale card is gone: {:?}",
        app.top_overlay()
    );
}

/// **A wrong name keeps the card, says why, and sends nothing** (§0.4) — then the right name sends
/// the request.
///
/// **The defect this holds.** `submit_trust_confirmation` popped the card and dispatched, and core
/// declined the name in the worker — with no card left to say so. RFC 013 §4 and the `error`
/// field's own documentation say a declined attempt is shown **in place**; nothing ever set that
/// field, and `Presentation::InConfirmation` went to the banner.
#[test]
fn a_wrong_typed_name_keeps_the_card_and_says_why() {
    let (mut app, rx, right) = on_a_typed_confirmation();
    let wrong = format!("{right}-not");

    for attempt in [String::new(), wrong.clone()] {
        type_into_the_card(&mut app, &attempt);
        read_to_the_end(&mut app);
        let _ = app.select();
        // **Nothing was sent.**
        assert!(
            rx.try_recv().is_err(),
            "{attempt:?}: nothing reaches the worker"
        );
        // **The card is still the card**, and it still holds what was typed.
        match app.top_card() {
            Some((Overlay::Confirmation { typed, error, .. }, _)) => {
                assert_eq!(typed, &attempt, "{attempt:?}: what was typed is kept");
                let said = error
                    .as_deref()
                    .unwrap_or_else(|| panic!("{attempt:?}: the card says why"));
                assert!(
                    said.contains("was not confirmed as this tier requires"),
                    "{attempt:?}: core's own sentence, on the card; it says {said:?}"
                );
            }
            other => panic!("{attempt:?}: the card stays open; got {other:?}"),
        }
        // **And the banner is not where it went** (§0.4): the reader is mid-confirmation.
        assert!(
            app.banner().is_none(),
            "{attempt:?}: not the banner; it says {:?}",
            app.banner()
        );
    }

    // **Corrected, it goes.**
    type_into_the_card(&mut app, &right);
    read_to_the_end(&mut app);
    let _ = app.select();
    match next_request(&rx).kind {
        RequestKind::TrustRemoveConfirmExecute { evidence, .. } => assert!(
            matches!(&evidence, stikk_core::Evidence::TypedName(name, _) if name == &right),
            "the right name is the evidence sent: {evidence:?}"
        ),
        other => panic!("expected the remove to be dispatched, got {other:?}"),
    }
}

/// **A commit message for these tests** (RFC 082 decision 7): core's own type, so a test cannot
/// preview a commit with a message core would refuse.
fn a_message() -> stikk_core::CommitMessage {
    stikk_core::CommitMessage::new("a patch").expect("not blank")
}

// -------------------------------------------------------------------------------------------
// RFC 082 Handoff B §3 — a page of a long text, and its two ends
// -------------------------------------------------------------------------------------------

/// **What the four keys ask of the front end** (RFC 082 Handoff B §3): a page, or the whole text,
/// of the surface the reader is reading — and **nothing at all where the rows are a list**.
///
/// Three places, which are the three the program distinguishes:
/// - **a card that is a text** (the Glossary): all four scroll it;
/// - **a screen that is a text** (Patch detail): the same, with no card open;
/// - **a card that is a list** (the palette): none of them does anything, because walking the rows
///   *is* the reading and what a page should do to a selection is a later decision.
///
/// **The run that fails it:** `Intent::Edge` answered with `Step::Row`. The effect still arrives,
/// the key still scrolls, and a reader still needs ten thousand presses — which is the whole
/// defect this handoff exists to remove. Only the `by` in the assertion catches it.
#[test]
fn a_page_and_an_end_scroll_the_text_and_leave_a_list_alone() {
    let (mut app, _rx) = open_with_first_read(Ok(view_on(CurrentBranch::NotReported, false)));

    // A card that is a text.
    app.open_glossary();
    let card = app.reading_surface().expect("the Glossary is a surface");
    for (intent, by, direction) in [
        (Intent::Page(Direction::Down), Step::Page, Direction::Down),
        (Intent::Page(Direction::Up), Step::Page, Direction::Up),
        (Intent::Edge(Direction::Down), Step::Edge, Direction::Down),
        (Intent::Edge(Direction::Up), Step::Edge, Direction::Up),
    ] {
        assert_eq!(
            app.handle(intent),
            Effect::Scroll {
                surface: card,
                direction,
                by
            },
            "{intent:?} moves the card it is read on"
        );
    }
    // **And it moved nothing else**: no cursor, and the card is still the one on top.
    assert_eq!(app.overlay_cursor(), None);
    assert_eq!(app.reading_surface(), Some(card));

    // A card that is a list: the palette.
    app.back();
    app.open_palette();
    let list = app.reading_surface().expect("the palette is a surface");
    app.report_reading(Reading {
        surface: list,
        more_above: false,
        at_end: false,
    });
    for intent in [
        Intent::Page(Direction::Down),
        Intent::Page(Direction::Up),
        Intent::Edge(Direction::Down),
        Intent::Edge(Direction::Up),
    ] {
        assert_eq!(
            app.handle(intent),
            Effect::None,
            "{intent:?} does nothing on a list, which is walked and not read"
        );
        assert_eq!(
            app.overlay_cursor(),
            Some(0),
            "and it certainly does not move the selection"
        );
    }
}

/// **A screen's own text answers them too** (§3), with no card open: Patch detail is prikk's prose,
/// which `↑` and `↓` have scrolled since RFC 060 Handoff B.
///
/// **The run that fails it:** `text_scrolls_here` asking only about cards. Every screen then
/// answers `Effect::None`, and the keys work on a card and silently do nothing on the five screens
/// where a text is longest.
#[test]
fn a_screens_text_answers_the_four_keys_as_a_card_does() {
    let (mut app, rx) = from_state("/repo", loaded(orientation_view(0, None, None)));
    app.open_queue();
    let request = next_request(&rx);
    app.apply(Response {
        seq: request.seq,
        kind: ResponseKind::Queue(Ok(queue_view_with("4 patch(es) queued for heads/main"))),
    });
    app.nav_down();
    app.select_screen_or_row();
    let request = next_request(&rx);
    let queued = stikk_prikk::ShownPatch {
        patch_id: format!("{:064x}", 2),
        queued: true,
        operations: vec![stikk_prikk::PatchOperation {
            kind: "edit-text".to_string(),
            paths: vec![stikk_prikk::QueuedPath::Path("a.txt".to_string())],
            content: stikk_prikk::OperationContent::TextEdit {
                old_span: String::new(),
                replacement: "more\n".to_string(),
            },
            raw: "{}".to_string(),
        }],
    };
    app.apply(Response {
        seq: request.seq,
        kind: ResponseKind::PatchDetail(Ok(stikk_core::patch_detail_in_block(
            &queued,
            "unused",
            &stikk_core::PatchMessageState::Text("patch 2".to_string()),
            1,
            Some(51),
        ))),
    });
    let surface = app
        .reading_surface()
        .expect("patch detail is a scrolling surface");
    assert_eq!(
        app.handle(Intent::Page(Direction::Down)),
        Effect::Scroll {
            surface,
            direction: Direction::Down,
            by: Step::Page
        }
    );
    assert_eq!(
        app.handle(Intent::Edge(Direction::Up)),
        Effect::Scroll {
            surface,
            direction: Direction::Up,
            by: Step::Edge
        }
    );
}

/// **`↑` and `↓` still mean one row** (§3): the step they ask for is `Row`, and nothing about the
/// path they take changed when the other two steps were added.
///
/// **The run that fails it:** `scroll` defaulting to `Step::Page`. Every arrow press would then
/// jump a screenful, which is a reader losing their place on every key.
#[test]
fn an_arrow_still_asks_for_one_row() {
    let (mut app, _rx) = open_with_first_read(Ok(view_on(CurrentBranch::NotReported, false)));
    app.open_glossary();
    let surface = app.reading_surface().expect("the Glossary is a surface");
    app.report_reading(Reading {
        surface,
        more_above: true,
        at_end: false,
    });
    assert_eq!(
        app.handle(Intent::Down),
        Effect::Scroll {
            surface,
            direction: Direction::Down,
            by: Step::Row
        }
    );
    assert_eq!(
        app.handle(Intent::Up),
        Effect::Scroll {
            surface,
            direction: Direction::Up,
            by: Step::Row
        }
    );
}

/// **Reaching the end with one key means what reaching it with nine thousand meant** (§3, and the
/// handoff's *not sanctioned*: the reading latch is untouched).
///
/// The program learns that a card has been read from the front end's report, and from nothing
/// else. So `End` arms a confirmation exactly when the draw that follows it says the end is on
/// screen — and **not** because `End` was pressed.
///
/// **The run that fails it:** `through_the_text` latching the reading itself, by reporting
/// `at_end` for an `Edge` press. The second half of this test then passes before its draw, which
/// is a card confirmable without ever having been laid out — RFC 067's 0.22.0 regression, by
/// another route.
#[test]
fn end_does_not_mark_a_card_read_until_a_draw_says_so() {
    // **A commit's confirmation, and deliberately not read**: `commit_awaiting_confirmation`
    // reports its end for the tests whose subject is something else, and this one's subject is
    // the gate itself.
    let (mut app, _rx) = commit_awaiting_confirmation();
    let surface = app.reading_surface().expect("the card is a surface");
    app.report_reading(Reading {
        surface,
        more_above: false,
        at_end: false,
    });
    assert!(!app.seen_whole_card(), "nobody has reached its end yet");

    assert!(matches!(
        app.handle(Intent::Edge(Direction::Down)),
        Effect::Scroll { by: Step::Edge, .. }
    ));
    assert!(
        !app.seen_whole_card(),
        "the key asked for a scroll; only a draw can say the end is on screen"
    );

    // The front end moves the text, draws it, and reports what it saw — the same path a row takes.
    app.report_reading(Reading {
        surface,
        more_above: true,
        at_end: true,
    });
    assert!(
        app.seen_whole_card(),
        "and now the card has been read: {}",
        app.seen_whole_card()
    );
}

// ------------------------------------- RFC 084 decision 2: the current branch, closed

/// **`s` on the closed branch you are already on says *already the current branch*** (RFC 084
/// decision 2).
///
/// The program compared a whole `CurrentBranch::Branch` built from the row's name, which a
/// `Closed` of that same name is not equal to. A reader asking to switch to the branch they are
/// already on would have fallen through to the closed-row reason -- true, and not an answer to
/// what they asked. The comparison is by name now, through the one `match` over the variants.
///
/// **The run that fails it:** the equality against a built `Branch`, which this replaces.
#[test]
fn rfc084_s_on_the_closed_branch_you_are_on_still_says_already() {
    let mut view = switch_view(66, "heads/main");
    view.current_branch = stikk_model::CurrentBranch::Closed(
        stikk_model::RefName::parse("heads/main").expect("a ref name"),
    );
    // Row 0 is `heads/main`, and the list now says it is closed -- the two reads agree.
    let (mut app, rx) = picker(
        view,
        vec![
            entry("heads/main", true),
            entry("heads/feature", false),
            entry("heads/old", true),
            entry("tags/v1", false),
        ],
        stikk_prikk::UnpublishedBranch::None,
        0,
    );
    app.begin_switch_branch();
    assert!(
        app.banner()
            .is_some_and(|b| b.contains("already the current branch")),
        "got {:?}",
        app.banner()
    );
    assert!(rx.try_recv().is_err(), "nothing dispatched");
}

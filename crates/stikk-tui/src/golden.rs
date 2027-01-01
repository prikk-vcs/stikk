//! **Every frame stikk draws, pinned** (RFC 067 decision 8; Handoff A §1).
//!
//! RFC 067 moves stikk's program out of the terminal front end. The claim that comes with it is that
//! **a user sees no change**, and a claim about what a user sees can only be proved by what is drawn.
//! So before anything moves, this module records every view and every overlay, at four sizes, in
//! every palette, and again after the text has been read to its end — and the recording is committed
//! (`golden/frames.txt`). Every later commit must leave it **byte for byte** as it is.
//!
//! # What a frame is
//!
//! A scene drives the **real `App`** and the **real [`crate::shell::render`]** into a `TestBackend`
//! buffer, as [`crate::readme_visuals`] does, from invented data and nothing else. The frame is then
//! every cell's **symbol and style** — foreground, background and modifiers — row by row.
//! [`crate::test_util::buffer_text`] would not do: it drops the style, and four of the five palettes
//! differ from each other in style alone.
//!
//! # Coverage is the compiler's to check
//!
//! [`scene_for_overlay`] and [`scene_for_focus`] map **every** variant of [`Overlay`] and [`Focus`]
//! to the scene that shows it, with no `_` arm, and they return the scene's own builder. A variant
//! added later therefore does not compile until someone writes a scene for it, and an arm cannot name
//! a scene that does not exist. Each scene then asserts that it reaches the variant it claims
//! ([`every_scene_reaches_what_it_claims`]).
//!
//! # When a frame differs
//!
//! [`every_frame_is_what_it_was`] names every frame that differs and writes each one's full text to
//! `target/golden-frames/<scene>-<size>-<palette>-<state>.txt`, so the difference can be read rather
//! than guessed at.
//!
//! **The manifest is written once.** `STIKK_GOLDEN_WRITE=1 cargo test -p stikk-tui golden` rewrites
//! it; that was done in RFC 067 Handoff A's first commit and must not be done to make a later commit
//! pass. If a frame changes, the change is the defect (Handoff A trap 1).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc;

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent};

use stikk_core::{ConfirmationSummary, NextStep, NextTarget, OperationContext, RefusalCard};
use stikk_model::{Capability, Readiness, Tier};

use crate::theme::{Depth, Palette, Resolved, Scheme};
use crate::viewports::Viewports;
use stikk_app::{App, Focus, Operation, OperationStatus, OrientationState};
use stikk_app::{Overlay, RefNameKind, RefWriteKind, SavePathKind};
use stikk_app::{Request, Response, ResponseKind};

/// Where the committed manifest lives, relative to this crate.
const MANIFEST: &str = "src/golden/frames.txt";

/// Where a differing frame's full text is written, relative to the workspace target directory.
const DIFF_DIR: &str = "../../target/golden-frames";

// The invented world. **Nothing here is copied from any real repository** (the same rule
// `readme_visuals` keeps, for the same reason).
const REPO: &str = "example-project";
const MAIN: &str = "heads/main";
const OTHER: &str = "heads/feature";

/// An invented object id: visibly a placeholder, so no reader mistakes it for a real one.
fn id(tag: char) -> String {
    format!("{}0badc0de", tag.to_string().repeat(56))
}

// -------------------------------------------------------------------------------------------
// The digest.

/// **64-bit FNV-1a, written out** (Handoff A §1.5). `DefaultHasher` is not promised to be stable
/// across Rust releases, and a hash crate is more than a regression check needs — so the ten lines
/// are here, where they cannot change under the manifest.
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

// -------------------------------------------------------------------------------------------
// The frame.

/// Every cell's symbol **and** style, row by row — what a user sees, and nothing about the machine.
fn serialize(buffer: &Buffer) -> String {
    let area = buffer.area;
    let mut out = String::new();
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            let cell = buffer.cell((x, y)).expect("a cell inside the area");
            out.push_str(cell.symbol());
            out.push('\u{1f}');
            out.push_str(&format!(
                "{:?}|{:?}|{:?}|{:?}",
                cell.fg, cell.bg, cell.modifier, cell.underline_color
            ));
            out.push('\u{1e}');
        }
        out.push('\n');
    }
    out
}

/// Draw one `App` through the same `shell::render` the run loop calls, at `width` x `height`.
///
/// **Then report what was drawn**, as the run loop does (RFC 067 decision 4): the offsets live in
/// `viewports` now, and the program learns where the text got to only by being told.
fn draw_into(
    app: &mut App,
    look: &Resolved,
    viewports: &mut Viewports,
    width: u16,
    height: u16,
) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("a test terminal");
    terminal
        .draw(|frame| {
            crate::shell::render(app, look, viewports, frame);
        })
        .expect("a draw");
    if let Some(reading) = app.reading_surface().and_then(|s| viewports.reading(s)) {
        app.report_reading(reading);
    }
    terminal.backend().buffer().clone()
}

/// One frame of a scene that is not scrolled: its own offsets, every surface at the top.
fn draw(app: &mut App, look: &Resolved, width: u16, height: u16) -> Buffer {
    draw_into(app, look, &mut Viewports::default(), width, height)
}

/// **One `↓`, through the key path** — never a handler call (RFC 060 Handoff B's lesson: only a
/// test that presses a key proves the wiring). The effect is carried out, as the run loop does.
fn press_down(app: &mut App, viewports: &mut Viewports) {
    viewports.apply(crate::keys::handle_key(
        app,
        KeyEvent::from(KeyCode::Down),
        crate::shell::Drawn::Shell,
    ));
}

/// Draw, then press `↓`, until the frame stops changing — the path `Seen` depends on (§1.2).
///
/// **The stop condition is the frame itself**, not any internal field: a card scrolls to its end and
/// then `↓` moves into its actions, a view scrolls to its end and then `↓` clamps, and either way the
/// frame settles. The bound is a safety net, not the expected exit.
///
/// One `Viewports` for the whole walk, because it is one reader scrolling one surface: the order is
/// the run loop's — draw, report, press, perform.
fn scrolled_to_rest(app: &mut App, look: &Resolved, width: u16, height: u16) -> Buffer {
    let mut viewports = Viewports::default();
    let mut frame = draw_into(app, look, &mut viewports, width, height);
    for _ in 0..64 {
        press_down(app, &mut viewports);
        let next = draw_into(app, look, &mut viewports, width, height);
        if next == frame {
            return frame;
        }
        frame = next;
    }
    frame
}

// -------------------------------------------------------------------------------------------
// The palettes.

/// The palette every frame is drawn in unless the matrix asks for another.
fn dark() -> Palette {
    Scheme::dark().for_depth(Depth::TrueColour)
}

/// The five palettes a frame can be drawn in, named as the manifest names them.
fn palettes() -> Vec<(&'static str, Palette)> {
    vec![
        ("dark", Scheme::dark().for_depth(Depth::TrueColour)),
        ("light", Scheme::light().for_depth(Depth::TrueColour)),
        (
            "high-contrast-dark",
            Scheme::high_contrast(false).for_depth(Depth::TrueColour),
        ),
        (
            "high-contrast-light",
            Scheme::high_contrast(true).for_depth(Depth::TrueColour),
        ),
        ("plain", Scheme::plain().for_depth(Depth::TrueColour)),
    ]
}

/// The four sizes, smallest first: the floor RFC 060 set, the project's own capture size, and two
/// larger terminals.
const SIZES: [(u16, u16); 4] = [(60, 15), (80, 24), (120, 40), (200, 60)];

/// **The sizes below the minimum** (RFC 073 decision 4). Every size in [`SIZES`] is at or above
/// 60 × 15, where the notice never draws, so the one screen the matrix cannot reach has four sizes
/// of its own: one column short, one row short, half the window, and the smallest the notice is
/// promised to fit (RFC 060 decision 6).
const NOTICE_SIZES: [(u16, u16); 4] = [(59, 15), (60, 14), (40, 10), (20, 5)];

// -------------------------------------------------------------------------------------------
// The invented repository.

fn orientation() -> stikk_core::OrientationView {
    let readiness = Readiness::none();
    stikk_core::OrientationView {
        interrupted_materialization: None,
        prikk_version: "prikk 0.58.0".to_string(),
        prikk_supported: true,
        prikk_validated: true,
        validated_through: "0.58.0".to_string(),
        prikk_persists_messages: true,
        prikk_minor: 58,
        queued_patches: 2,
        queued_target: Some(MAIN.to_string()),
        trailing_partial_wal_bytes: 0,
        main_ref_state: Some(id('4')),
        capability: Capability::derive(readiness),
        readiness,
        stale_seed_variables: stikk_prikk::env::StaleSeedVariables::default(),
        retired_author_key_id: None,
        current_branch: stikk_model::CurrentBranch::NotReported,
    }
}

fn block_row(
    tag: char,
    state: char,
    seq: u64,
    kind: &str,
    patches: u64,
    made_from: &[String],
) -> stikk_prikk::BlockRow {
    stikk_prikk::BlockRow {
        block_id: id(tag),
        ref_state_id: id(state),
        update_seq: seq,
        kind: kind.to_string(),
        rollback_block: false,
        // **Two statements of one fact, and they agree** (RFC 091 decision 1): the count is the
        // length of the list, because the seam refuses a report where it is not.
        parents: made_from.len() as u64,
        // **The compare scene presses `d`**, which asks which block this one was made from -- so
        // this fixture answers. The lineage it declares is a straight chain, each row made from the
        // row below it, except a merge, which names a second side **not in this list**.
        parent_block_ids: stikk_prikk::ParentsNamed::Named(made_from.to_vec()),
        patches,
        rollback_patches: 0,
        required_attestations: 0,
        messages: vec![stikk_prikk::PatchMessage {
            patch_id: id(tag),
            message: format!("a change, number {seq}"),
        }],
        previous_ref_state: (seq > 1).then(|| id('9')),
    }
}

/// A lineage long enough to overflow 15 rows, so the scrolled frames have somewhere to go.
fn history() -> stikk_core::HistoryView {
    let rows = [
        ('1', 'd', 14, "Merge", 4),
        ('2', 'e', 13, "Normal", 2),
        ('3', 'f', 12, "Normal", 7),
        ('4', '1', 11, "Normal", 1),
        ('5', '2', 10, "Normal", 3),
        ('6', '3', 9, "Normal", 1),
        ('7', '4', 8, "Merge", 6),
        ('8', '5', 7, "Normal", 2),
        ('9', '6', 6, "Normal", 5),
        ('a', '7', 5, "Normal", 1),
        ('b', '8', 4, "Normal", 3),
        ('c', '9', 3, "Normal", 2),
        ('d', 'a', 2, "Normal", 1),
        ('e', 'b', 1, "Root", 1),
    ];
    stikk_core::HistoryView {
        reff: MAIN.to_string(),
        queued: 2,
        queued_target: Some(MAIN.to_string()),
        blocks: rows
            .iter()
            .enumerate()
            .map(|(at, (tag, state, seq, kind, patches))| {
                let made_from: Vec<String> = if at + 1 == rows.len() {
                    Vec::new()
                } else if *kind == "Merge" {
                    vec![id(rows[at + 1].0), id('f')]
                } else {
                    vec![id(rows[at + 1].0)]
                };
                block_row(*tag, *state, *seq, kind, *patches, &made_from)
            })
            .collect(),
    }
}

fn block_detail() -> stikk_core::BlockDetailView {
    stikk_core::BlockDetailView {
        row: block_row('1', 'd', 14, "Merge", 4, &[id('2'), id('f')]),
        is_tip: true,
        state: stikk_core::BlockState::Unreported(46),
        patches: stikk_core::BlockPatches::Unreported(39),
    }
}

fn change_entry(path: &str, kind: stikk_core::ChangeKind) -> stikk_core::ChangeEntry {
    stikk_core::ChangeEntry {
        kind,
        path: path.to_string(),
        note: String::new(),
        authoring: stikk_prikk::Authoring::Authored,
        rename: None,
    }
}

fn changes() -> stikk_core::ChangesView {
    use stikk_core::ChangeKind;
    stikk_core::ChangesView {
        reff: MAIN.to_string(),
        clean: false,
        tracked: 9,
        unchanged: 5,
        missing: 1,
        modified: 2,
        untracked: 1,
        unsupported: 0,
        refused: None,
        refused_declarations: None,
        entries: vec![
            change_entry("src/main.rs", ChangeKind::Modified),
            change_entry("src/lib.rs", ChangeKind::Modified),
            change_entry("docs/old.md", ChangeKind::Missing),
            change_entry("notes.txt", ChangeKind::Untracked),
        ],
        queued_elsewhere: None,
        declarations: Vec::new(),
        declared_renames: Vec::new(),
        renames: 0,
        // **What prikk left out, in the scene the frames are hashed from** (RFC 086 decision 8):
        // one entry, with the longest sentence prikk gives for it, so a frame changes if the
        // section stops being drawn or stops wrapping.
        skipped: vec![stikk_prikk::SkippedPath {
            path: "sub/.prikk".to_string(),
            kind: "nested-repository".to_string(),
            detail: "a nested repository's own `.prikk`: it is not part of this repository, and \
                     commit never reads it"
                .to_string(),
        }],
    }
}

fn queue() -> stikk_core::QueueView {
    stikk_core::QueueView {
        heading: format!("2 patches queued for {MAIN}"),
        thresholds: vec!["seal at 64 patches".to_string()],
        patches: (1..=2)
            .map(|n| stikk_core::QueuedPatchView {
                id: id(char::from_digit(n, 16).unwrap()),
                message: Some(format!("a queued change, number {n}")),
                detail_message: stikk_core::PatchMessageState::Text(format!("message {n}")),
                operations: vec![format!("modified src/file{n}.rs")],
            })
            .collect(),
        foot: Some("Enter opens a queued patch.".to_string()),
        head: None,
    }
}

fn patch_detail() -> stikk_core::PatchDetailView {
    stikk_core::PatchDetailView {
        patch_id: id('2'),
        heading: vec!["modified one file".to_string()],
        operations: (1..=6)
            .map(|n| stikk_core::OperationView {
                title: vec![
                    stikk_core::Piece::Said("text edit in ".to_string()),
                    stikk_core::Piece::Name(format!("src/file{n}.rs")),
                ],
                rows: vec![
                    stikk_core::OperationRow::Said(format!("span {n}, 12 bytes replaced")),
                    stikk_core::OperationRow::Content(format!("\"    let n = {n};\\n\"")),
                ],
                raw: vec![format!("{{\"op\":\"edit\",\"n\":{n}}}")],
            })
            .collect(),
        unreported: false,
        foot: Some("f shows prikk's own fields.".to_string()),
    }
}

fn trust() -> stikk_core::TrustView {
    stikk_core::TrustView::Listed {
        rows: (1..=3)
            .map(|n| stikk_core::TrustRow {
                key_id: format!("maintainer-{n}"),
                public_key: id(char::from_digit(n, 16).unwrap()),
                yours: n == 1,
                soundness: stikk_core::KeySoundness::Sound,
            })
            .collect(),
        own_key_unknown: None,
    }
}

/// The same list with **prikk's defect on the last key** (RFC 077 decision 2), and prikk's own
/// sentence for it — the one measured on prikk 0.62.0 in
/// `.git-exclude/reports/077-prikk-0-62-rebaseline/evidence/defect.txt`, with its ids kept.
fn trust_with_a_defect() -> stikk_core::TrustView {
    let stikk_core::TrustView::Listed {
        mut rows,
        own_key_unknown,
    } = trust()
    else {
        unreachable!("the fixture above is a listed view")
    };
    if let Some(last) = rows.last_mut() {
        last.key_id = "ed25519-d7835618377a6b6b".to_string();
        last.soundness = stikk_core::KeySoundness::Defective(
            concat!(
                "ed25519-d7835618377a6b6b has the shape of a fingerprint but is not this key's ",
                "own id, which is ed25519-ba87c2bb58dcf5fd; what it signed verifies as ",
                "before, and a reader may take the id for a fingerprint"
            )
            .to_string(),
        );
    }
    stikk_core::TrustView::Listed {
        rows,
        own_key_unknown,
    }
}

fn merge_plan() -> stikk_core::MergePlanView {
    stikk_core::MergePlanView {
        from: OTHER.to_string(),
        into: MAIN.to_string(),
        baseline: id('b'),
        lines: (1..=12)
            .map(|n| format!("prikk says: pair {n} is confluent"))
            .collect(),
        next_step: None,
        outcome: stikk_prikk::MergeOutcome::Confluent,
        // One operation to adopt: a plan with none is blocked before the card (RFC 086 §4).
        right_operations: Some(1),
    }
}

fn verify() -> stikk_core::VerifyView {
    stikk_core::VerifyView::Checked(Box::new(stikk_core::Checked {
        ok: true,
        conditions: Vec::new(),
        stages: [
            "objects",
            "refs",
            "wal-replay",
            "wal-persistence",
            "commit-witness",
            "commit-index",
            "wal-ordering",
            "received-refs",
            "object-connectivity",
        ]
        .into_iter()
        .map(|stage| stikk_core::StageRow {
            stage: stage.to_string(),
            status: "ok".to_string(),
            detail: None,
        })
        .collect(),
        sessions: Some(stikk_prikk::ActiveSessions {
            count: 1,
            verified_count: 1,
        }),
        received: Vec::new(),
        set_aside: Vec::new(),
        not_replayed: Vec::new(),
        publications: Vec::new(),
        temps: stikk_prikk::TempFiles::default(),
        warnings: stikk_prikk::WarningCounts::not_reported(),
        trust_issues: Vec::new(),
        raw: vec!["{\"verdict\":{\"ok\":true}}".to_string()],
    }))
}

/// **A sound verdict with received history beside it** (RFC 076 decision 3): prikk 0.60 reports
/// history signed by a key this repository has not adopted as information, not a failure.
fn verify_with_received() -> stikk_core::VerifyView {
    let stikk_core::VerifyView::Checked(mut checked) = verify() else {
        unreachable!("the fixture above is a checked verdict")
    };
    checked.received = vec![
        stikk_core::ReceivedRow {
            message: "received history signed by ed25519-0f1e2d3c4b5a6978, which this \
                      repository has not adopted, is not verified; adopt it with \
                      `prikk trust maintainer add`"
                .to_string(),
            key_id: "ed25519-0f1e2d3c4b5a6978".to_string(),
        },
        stikk_core::ReceivedRow {
            message: "received history signed by ed25519-9a8b7c6d5e4f3021, which this \
                      repository has not adopted, is not verified; adopt it with \
                      `prikk trust maintainer add`"
                .to_string(),
            key_id: "ed25519-9a8b7c6d5e4f3021".to_string(),
        },
    ];
    checked.publications = vec![stikk_core::PublicationRow {
        message: "publication of heads/main is still in flight".to_string(),
        reff: Some("heads/main".to_string()),
    }];
    stikk_core::VerifyView::Checked(checked)
}

/// **A sound verdict with what prikk set aside beside it** (RFC 084 decision 7), as prikk 0.66
/// reports one: a block only a closed branch reaches, signed by a key that does not count here.
fn verify_with_a_set_aside_record() -> stikk_core::VerifyView {
    let stikk_core::VerifyView::Checked(mut checked) = verify() else {
        unreachable!("the fixture above is a checked verdict")
    };
    // **prikk's own sentence, which is the whole row** (RFC 084 decision 7, amended 2026-12-14):
    // it names the record, the key and the closed branch, so the frame shows a reader exactly one
    // copy of the 64-character id.
    checked.set_aside = vec![stikk_core::SetAsideRow {
        message: format!(
            "block {}, signed by ed25519-0f1e2d3c4b5a6978, which does not count here, is reached \
             only by closed branches (heads/old): set aside, still readable (`prikk extract --ref \
             heads/old <dir>`); writers refuse to build on it",
            id('c')
        ),
    }];
    stikk_core::VerifyView::Checked(checked)
}

/// **A sound verdict with what prikk noted beside it** (RFC 089 decision 3), as prikk 0.71 reports
/// them: one block reached only by received history, and one nothing reaches at all. Both carry
/// prikk's own reason, whole, from the architect's M4 measurement.
fn verify_with_notes() -> stikk_core::VerifyView {
    let stikk_core::VerifyView::Checked(mut checked) = verify() else {
        unreachable!("the fixture above is a checked verdict")
    };
    checked.not_replayed = vec![
        not_replayed_row(stikk_prikk::ReachedBy::Received),
        not_replayed_row(stikk_prikk::ReachedBy::Nothing),
    ];
    stikk_core::VerifyView::Checked(checked)
}

/// **A failed verdict that carries a note too** (RFC 089 decision 3): prikk can note a block while
/// failing the verdict for another reason, and hiding the note under the failure would be the same
/// defect in the other direction.
fn verify_failed_with_a_note() -> stikk_core::VerifyView {
    let stikk_core::VerifyView::Checked(mut checked) = verify() else {
        unreachable!("the fixture above is a checked verdict")
    };
    checked.ok = false;
    checked.conditions = vec![stikk_core::ConditionRow {
        id: "object-connectivity".to_string(),
        message: "an object is referenced and absent".to_string(),
    }];
    checked.not_replayed = vec![not_replayed_row(stikk_prikk::ReachedBy::Nothing)];
    stikk_core::VerifyView::Checked(checked)
}

/// One note, with **prikk's own reason** as prikk 0.71 wrote it (RFC 089 F1, `m71.txt` M4) -- the
/// invented block id of this module, so no reader takes it for a real one.
fn not_replayed_row(reach: stikk_prikk::ReachedBy) -> stikk_core::NotReplayedRow {
    stikk_core::NotReplayedRow {
        reach,
        short_id: id('d').chars().take(12).collect(),
        reason: format!(
            "integrity error: format-2 Block {} state root does not match authoritative replay",
            id('d')
        ),
    }
}

/// **A failed verdict whose reason is only in prikk's publication-trust rows** (RFC 077 §4,
/// F-A), with prikk 0.62.0's own code and sentence.
fn verify_with_a_trust_issue() -> stikk_core::VerifyView {
    let stikk_core::VerifyView::Checked(mut checked) = verify() else {
        unreachable!("the fixture above is a checked verdict")
    };
    checked.ok = false;
    checked.conditions = vec![stikk_core::ConditionRow {
        id: "publication-trust".to_string(),
        message: "repository has publication-trust issues".to_string(),
    }];
    checked.trust_issues = vec![stikk_core::TrustIssueRow {
        code: "PRIKK-TRUST-CHAIN-BROKEN".to_string(),
        message: "the trust chain is damaged (the chain holds 0 record(s) and its witness \
                  (outside the chain file) records 1: the chain file was lost or cut); no writer \
                  trusts a damaged chain"
            .to_string(),
        object_id: None,
        key_id: None,
    }];
    stikk_core::VerifyView::Checked(checked)
}

/// A sound verdict with one temporary of each kind (RFC 077 decision 3).
fn verify_with_temps() -> stikk_core::VerifyView {
    let stikk_core::VerifyView::Checked(mut checked) = verify() else {
        unreachable!("the fixture above is a checked verdict")
    };
    checked.temps = stikk_prikk::TempFiles {
        stale: vec![stikk_prikk::StaleTemp {
            path: ".prikk/cache/commit-index.v1.tmp.999999.b4d031bf6b03caa6.0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d"
                .to_string(),
            pid: 999_999,
        }],
        unjudgeable: vec![stikk_prikk::UnjudgeableTemp {
            path: ".prikk/containers/index.container.tmp.424242.beefbeefbeefbeefbeefbeefbeefbeef"
                .to_string(),
            pid: 424_242,
            reason: stikk_prikk::UnjudgeableReason::OldStyleName,
        }],
    };
    stikk_core::VerifyView::Checked(checked)
}

fn compare() -> stikk_core::CompareView {
    let side = |tag: char| stikk_core::ComparedSide {
        point: id(tag),
        target: stikk_prikk::DiffTarget::Block(id(tag)),
        queued: stikk_prikk::QueuedOnSide::NotApplicable,
    };
    stikk_core::CompareView::Listed(stikk_core::Compared {
        from: side('2'),
        to: side('1'),
        entries: (1..=3)
            .map(|n| stikk_core::ComparedEntry {
                status: "modified".to_string(),
                title: vec![stikk_core::Piece::Name(format!("src/file{n}.rs"))],
                facts: vec![vec![stikk_core::Piece::Said(
                    "text, 96 -> 98 bytes".to_string(),
                )]],
                minimal_note: None,
                rows: vec![
                    stikk_core::HunkRow::Header(format!("@@ -{n} +{n} @@")),
                    stikk_core::HunkRow::Line {
                        marker: '-',
                        content: "    println!(\"hello\");".to_string(),
                    },
                    stikk_core::HunkRow::Line {
                        marker: '+',
                        content: "    println!(\"hello\");  ".to_string(),
                    },
                ],
                raw: vec![format!("{{\"path\":\"src/file{n}.rs\"}}")],
            })
            .collect(),
        unsupported: Vec::new(),
    })
}

fn bundle() -> stikk_core::BundleOpened {
    stikk_core::BundleOpened::Refused {
        path: "shared/feature.bundle".to_string(),
        message: "malformed persisted data: unexpected end of bundle".to_string(),
    }
}

// -------------------------------------------------------------------------------------------
// The scenes.

/// A staged `App`, with the request channel kept alive so nothing it sends is lost.
///
/// **The scene holds the colours**, not the app (RFC 067 decision 3): a frame is a drawing, and a
/// drawing is made of a state *and* a look, so a scene has to carry both to be redrawable.
struct Staged {
    app: App,
    look: Resolved,
    _rx: mpsc::Receiver<Request>,
}

/// How a scene is built. **The scene maps return one of these**, so an arm cannot name a scene that
/// does not exist (§1.3).
type Build = fn(Palette) -> Staged;

/// An `App` focused on the invented repository, with nothing loaded yet. **It holds no colours**
/// (RFC 067 decision 3); the look belongs to the scene, which carries it for the drawing.
fn staged() -> (App, mpsc::Receiver<Request>) {
    let (tx, rx) = mpsc::channel();
    let app = App::from_state(
        PathBuf::from(REPO),
        OrientationState::Loaded(orientation()),
        tx,
    );
    (app, rx)
}

/// Apply one response to the request the app has just sent.
///
/// **[`mpsc::Receiver::try_recv`], never `recv`**: the app queues its request before returning, so
/// the request is already there. A blocking read would buy nothing and would turn a scene that asks
/// for one response too many into a test that hangs for ever instead of one that fails and says so.
fn answer(app: &mut App, rx: &mpsc::Receiver<Request>, kind: impl FnOnce(u64) -> ResponseKind) {
    let seq = rx
        .try_recv()
        .expect("the app to have sent a request to answer")
        .seq;
    let kind = kind(seq);
    app.apply(Response { seq, kind });
}

/// The same, with **an orientation of this scene's own** — for a state that is a fact about the
/// repository rather than something the reader opened (RFC 078 decision 2's stopped run).
fn staged_with(view: stikk_core::OrientationView) -> (App, mpsc::Receiver<Request>) {
    let (tx, rx) = mpsc::channel();
    let app = App::from_state(PathBuf::from(REPO), OrientationState::Loaded(view), tx);
    (app, rx)
}

fn with_orientation(palette: Palette, view: stikk_core::OrientationView) -> Staged {
    let (app, rx) = staged_with(view);
    Staged {
        app,
        look: Resolved::drawing_with(palette),
        _rx: rx,
    }
}

fn with(palette: Palette, build: impl FnOnce(&mut App, &mpsc::Receiver<Request>)) -> Staged {
    let (mut app, rx) = staged();
    build(&mut app, &rx);
    Staged {
        app,
        // `drawing_with` is what `App::from_state` used to call on the way in, so the frames are
        // the same frames.
        look: Resolved::drawing_with(palette),
        _rx: rx,
    }
}

// The twelve `Focus` variants.

fn scene_orientation(palette: Palette) -> Staged {
    with(palette, |_app, _rx| {})
}

/// **A checkout or branch switch stopped part-way, with prikk 0.63's one route** (RFC 078
/// decision 2).
///
/// 0.63 made `interrupted_materialization.routes` hold the one command the marker names, where it
/// held two, so this frame is the one the lead-in had to be chosen for: *"… then run:"* above a
/// single command, where the frame before said *"run one of:"*. The command is prikk's own, from
/// the stopped switch measured at 0.63
/// (`.git-exclude/reports/078-prikk-0-63-rebaseline/evidence/stopped-switch.txt`).
fn scene_orientation_interrupted(palette: Palette) -> Staged {
    let mut view = orientation();
    view.prikk_version = "prikk 0.63.0".to_string();
    view.prikk_minor = 63;
    view.validated_through = "0.63.0".to_string();
    view.interrupted_materialization = Some(vec![format!("prikk branch switch {MAIN}")]);
    with_orientation(palette, view)
}

/// **The branch the reader is on, closed** (RFC 084 decision 2).
///
/// From prikk 0.66 `status` names a closed current branch, where it reported `null`. This is the
/// one frame where **both** places that say where the reader is say it is closed: Orientation's
/// branch row, with core's sentence under it, and the status bar's focus, which is that same
/// branch. The sentence's reopen clause is here because 0.67 has `prikk branch reopen`.
fn scene_orientation_closed_branch(palette: Palette) -> Staged {
    let mut view = orientation();
    view.prikk_version = "prikk 0.67.0".to_string();
    view.prikk_minor = 67;
    view.validated_through = "0.67.0".to_string();
    view.current_branch =
        stikk_model::CurrentBranch::Closed(stikk_model::RefName::parse(MAIN).expect("a ref name"));
    with_orientation(palette, view)
}

fn scene_loading(palette: Palette) -> Staged {
    // A pending screen, with no answer applied: `Focus::Loading`.
    with(palette, |app, _rx| app.open_history())
}

fn scene_history(palette: Palette) -> Staged {
    with(palette, |app, rx| {
        app.open_history();
        answer(app, rx, |_| ResponseKind::History(Ok(history())));
    })
}

fn scene_block_detail(palette: Palette) -> Staged {
    with(palette, |app, rx| {
        app.open_history();
        answer(app, rx, |_| ResponseKind::History(Ok(history())));
        // `→`, not Enter: Enter opens the row's action list (RFC 061 decision 3), and it is
        // the drill-in that reads the block.
        app.select_screen_or_row();
        answer(app, rx, |_| ResponseKind::BlockState {
            reff: MAIN.to_string(),
            result: Ok(block_detail()),
        });
    })
}

fn scene_changes(palette: Palette) -> Staged {
    with(palette, |app, rx| {
        app.open_changes();
        answer(app, rx, |_| {
            ResponseKind::Changes(Ok(stikk_core::ChangesRead {
                view: changes(),
                history: stikk_core::RefHistory::Published,
            }))
        });
    })
}

fn scene_queue(palette: Palette) -> Staged {
    with(palette, |app, rx| {
        app.open_queue();
        answer(app, rx, |_| ResponseKind::Queue(Ok(queue())));
    })
}

fn scene_patch_detail(palette: Palette) -> Staged {
    with(palette, |app, rx| {
        app.open_queue();
        answer(app, rx, |_| ResponseKind::Queue(Ok(queue())));
        app.select_screen_or_row();
        answer(app, rx, |_| ResponseKind::PatchDetail(Ok(patch_detail())));
    })
}

fn scene_compare(palette: Palette) -> Staged {
    with(palette, |app, rx| {
        app.open_history();
        answer(app, rx, |_| ResponseKind::History(Ok(history())));
        // **Down one row first** (RFC 091 decision 3): the tip of this lineage is a merge, and `d`
        // on a merge now says prikk does not name the side this branch was on rather than comparing
        // the row below it. The scene is of a comparison, so it stands on a block that has one.
        app.nav_down();
        app.compare();
        answer(app, rx, |_| ResponseKind::Compare {
            opened: stikk_app::CompareSource::MadeFrom,
            result: Ok(compare()),
        });
    })
}

fn scene_merge_plan(palette: Palette) -> Staged {
    with(palette, |app, rx| {
        app.open_ref_picker();
        answer(app, rx, |_| {
            ResponseKind::Refs(Ok(stikk_core::RefList {
                refs: [(MAIN, '4'), (OTHER, '7')]
                    .into_iter()
                    .map(|(name, tag)| stikk_prikk::RefEntry {
                        name: name.to_string(),
                        id: id(tag),
                        closed: false,
                        received: false,
                    })
                    .collect(),
                unpublished_current: stikk_prikk::UnpublishedBranch::None,
            }))
        });
        app.mark_block();
        app.nav_down();
        app.begin_merge_plan();
        answer(app, rx, |_| {
            ResponseKind::MergePlan(Ok(stikk_core::MergePlanRead::Read(Box::new(merge_plan()))))
        });
    })
}

fn scene_bundle(palette: Palette) -> Staged {
    with(palette, |app, rx| {
        app.begin_open_bundle();
        for ch in "shared/feature.bundle".chars() {
            app.input_char(ch);
        }
        app.select();
        answer(app, rx, |_| ResponseKind::OpenBundle(Ok(bundle())));
    })
}

/// **A sound verdict with warnings prikk printed that stikk does not draw** (RFC 078 decision 4).
///
/// prikk 0.63 counts 21 kinds in `warning_counts` and prints a `warning:` line for each; stikk
/// draws two of them (the temporaries above) and said nothing at all about the rest, under a
/// verdict reading *sound*. The counts here are the shape measured at 0.63 over a format-9
/// repository holding the new anchor (`evidence/warnings-ceiling-0.63.txt`): one
/// `anchor_not_read`, one stale temporary stikk draws itself, and one kind of its own.
fn verify_with_other_warnings() -> stikk_core::VerifyView {
    let stikk_core::VerifyView::Checked(mut checked) = verify_with_temps() else {
        unreachable!("the fixture above is a checked verdict")
    };
    checked.warnings = stikk_prikk::WarningCounts::reported([
        ("anchor_not_read".to_string(), 1),
        ("signature_envelope".to_string(), 2),
        ("stale_temp_files".to_string(), 1),
        ("unjudgeable_temp_files".to_string(), 1),
    ]);
    stikk_core::VerifyView::Checked(checked)
}

fn scene_verify_other_warnings(palette: Palette) -> Staged {
    with(palette, |app, rx| {
        app.open_verify();
        answer(app, rx, |_| {
            ResponseKind::Verify(Ok(verify_with_other_warnings()))
        });
    })
}

fn scene_verify(palette: Palette) -> Staged {
    with(palette, |app, rx| {
        app.open_verify();
        answer(app, rx, |_| ResponseKind::Verify(Ok(verify())));
    })
}

/// **RFC 076 decision 3**: the same screen with what prikk attached to a sound verdict.
/// **Verify with the temporary files prikk warned about** (RFC 077 decision 3), beside the sound
/// verdict it leaves standing. The paths and the reasons are the ones measured on prikk 0.62.0
/// (`evidence/temp-files-ceiling-0.62.txt`).
/// **Verify with the publication-trust finding prikk named** (RFC 077 §4, F-A), beside the
/// condition that says only that one failed.
fn scene_verify_trust_issue(palette: Palette) -> Staged {
    with(palette, |app, rx| {
        app.open_verify();
        answer(app, rx, |_| {
            ResponseKind::Verify(Ok(verify_with_a_trust_issue()))
        });
    })
}

fn scene_verify_temps(palette: Palette) -> Staged {
    with(palette, |app, rx| {
        app.open_verify();
        answer(app, rx, |_| ResponseKind::Verify(Ok(verify_with_temps())));
    })
}

fn scene_verify_received(palette: Palette) -> Staged {
    with(palette, |app, rx| {
        app.open_verify();
        answer(app, rx, |_| {
            ResponseKind::Verify(Ok(verify_with_received()))
        });
    })
}

/// **Verify with a record prikk set aside** (RFC 084 decision 7). Its own scene beside
/// `verify-received`, for the same reason that one has one: a sound verdict with something drawn
/// under it is a screen the sound frames do not hold.
fn scene_verify_set_aside(palette: Palette) -> Staged {
    with(palette, |app, rx| {
        app.open_verify();
        answer(app, rx, |_| {
            ResponseKind::Verify(Ok(verify_with_a_set_aside_record()))
        });
    })
}

/// **Verify with what prikk noted** (RFC 089 decision 3). Its own scene, as `verify-set-aside` is:
/// a sound verdict with two voices drawn under it is a screen the sound frames do not hold.
fn scene_verify_not_replayed(palette: Palette) -> Staged {
    with(palette, |app, rx| {
        app.open_verify();
        answer(app, rx, |_| ResponseKind::Verify(Ok(verify_with_notes())));
    })
}

/// **And the same note under a verdict that failed** (RFC 089 decision 3).
fn scene_verify_not_replayed_failed(palette: Palette) -> Staged {
    with(palette, |app, rx| {
        app.open_verify();
        answer(app, rx, |_| {
            ResponseKind::Verify(Ok(verify_failed_with_a_note()))
        });
    })
}

fn scene_trust(palette: Palette) -> Staged {
    with(palette, |app, rx| {
        app.open_trust();
        answer(app, rx, |_| ResponseKind::TrustRead(Ok(trust())));
    })
}

/// **The Trust screen with a key prikk marks as defective** (RFC 077 decision 2). Its own scene,
/// beside `trust`, as `verify-received` is beside `verify`: the sound list's frames keep saying
/// what a sound list draws.
fn scene_trust_defect(palette: Palette) -> Staged {
    with(palette, |app, rx| {
        app.open_trust();
        answer(app, rx, |_| {
            ResponseKind::TrustRead(Ok(trust_with_a_defect()))
        });
    })
}

// The thirty-four `Overlay` variants. Each is pushed onto a loaded History, so the frame behind the
// card is the same one in every scene and only the card differs.

fn over(palette: Palette, overlay: Overlay) -> Staged {
    with(palette, |app, rx| {
        app.open_history();
        answer(app, rx, |_| ResponseKind::History(Ok(history())));
        app.push_overlay_for_test(overlay);
    })
}

/// A card long enough to need scrolling at 60 x 15: the state `Seen` is made from.
fn long_consequence() -> String {
    (1..=14)
        .map(|n| format!("Consequence line {n}: what this will do, said once and in full."))
        .collect::<Vec<_>>()
        .join(" ")
}

fn summary() -> ConfirmationSummary {
    ConfirmationSummary {
        operation: "Commit worktree changes".to_string(),
        preamble: Some("What a commit will author:".to_string()),
        target_ids: vec![stikk_core::TargetId::bare(id('4'))],
        // **RFC 082 decision 4**: a commit's card counts nothing; its list carries the total.
        counts: Vec::new(),
        capability: Some(Capability::Author),
        consequence: long_consequence(),
        target_name: Some(MAIN.to_string()),
        signing_key_id: Some("author-1".to_string()),
        signing_key_claim: stikk_core::KeyClaim::None,
        signing_key_is_published_example: false,
        branch_notice: None,
        unsound: None,
        freezes: None,
        history_notice: None,
        declaration_notices: Vec::new(),
        notices: Vec::new(),
        // **RFC 082 decision 6, hashed**: the message the commit will carry, long enough to
        // wrap at 60 columns -- so a frame changes if the row stops being drawn, and changes
        // again if its wrapping does.
        message_note: Some(
            "the build folder by accident, and then a tail long enough to wrap at sixty columns"
                .to_string(),
        ),
        materializes: None,
        undo_plan: None,
        merge_plan: None,
        // **RFC 082 decisions 1 to 3, in the scene the frames are hashed from**: one of each
        // word, a rename among them, and both labelled lists -- so a frame changes if any of
        // them stops being drawn.
        records: Some(stikk_core::RecordedChanges {
            changes: vec![
                stikk_core::RecordedChange::New("added.txt".to_string()),
                stikk_core::RecordedChange::Changed("keep.txt".to_string()),
                stikk_core::RecordedChange::Deleted("gone.txt".to_string()),
                stikk_core::RecordedChange::Renamed {
                    from: "old/name.txt".to_string(),
                    to: "new/name.txt".to_string(),
                    // **The longest of the three sentences** (review §2.2), so every frame size
                    // hashes a rename row that has to wrap.
                    also: stikk_core::RenameAlso::ContentAndMode,
                },
            ],
            not_recorded: vec![stikk_core::UnrecordedPath {
                kind: "unsupported".to_string(),
                path: "back\\slash.txt".to_string(),
                detail: "worktree path is not representable as a safe Prikk path".to_string(),
            }],
            unmeasured: vec![stikk_core::UnrecordedPath {
                kind: "typechange".to_string(),
                path: "odd.txt".to_string(),
                detail: String::new(),
            }],
            // **And what prikk left out** (RFC 086 decision 8), with prikk's own sentence, so a
            // frame changes if the fourth list stops being drawn.
            left_out: vec![stikk_core::UnrecordedPath {
                kind: "nested-repository".to_string(),
                path: "sub/.prikk".to_string(),
                detail: "a nested repository's own `.prikk`: it is not part of this repository, \
                         and commit never reads it"
                    .to_string(),
            }],
        }),
        asides: Vec::new(),
    }
}

fn refusal_card() -> RefusalCard {
    RefusalCard {
        verbatim: "lock conflict: another prikk is writing this repository".to_string(),
        gloss: Some(
            "prikk takes a lock while it writes. Another prikk holds it now, so this read was \
             refused rather than taken half-written."
                .to_string(),
        ),
        next_steps: vec![NextStep {
            label: "Refresh, once the other prikk has finished".to_string(),
            target: NextTarget::Refresh,
        }],
        glossary_codes: vec!["lock".to_string()],
    }
}

fn warning() -> stikk_core::SecurityWarning {
    stikk_core::two_keys_warning(&stikk_core::TwoKeysOneId {
        key_id: "maintainer-1".to_string(),
        adopted: id('1'),
        given: id('2'),
    })
}

fn commit_result() -> stikk_prikk::CommitResult {
    stikk_prikk::CommitResult {
        baseline_ref: MAIN.to_string(),
        patch_id: id('2'),
        wal_sequence: 3,
        operations: 2,
        referenced_blobs: 1,
        text_edits: 1,
        changes: Vec::new(),
        notes: vec!["sealing is the next step".to_string()],
    }
}

fn scene_glossary(palette: Palette) -> Staged {
    over(palette, Overlay::Glossary)
}
fn scene_loading_overlay(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::Loading {
            what: "the Queue",
            seq: 7,
        },
    )
}
fn scene_operations(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::Operations {
            operations: vec![
                Operation {
                    seq: 1,
                    label: "Orientation",
                    status: OperationStatus::Finished { ok: true },
                },
                Operation {
                    seq: 2,
                    label: "History",
                    status: OperationStatus::Running,
                },
            ],
        },
    )
}
fn scene_ref_picker(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::RefPicker {
            refs: vec![
                MAIN.to_string(),
                OTHER.to_string(),
                "tags/0.1.0".to_string(),
            ],
            cursor: 0,
            unpublished_main: false,
            unpublished_current: false,
        },
    )
}
fn scene_refusal(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::Refusal {
            card: refusal_card(),
            cursor: 0,
        },
    )
}
fn scene_stale(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::Stale {
            operation: "Commit worktree changes".to_string(),
            cause: stikk_model::StaleCause::Repository,
            headline: "The repository changed while this was open".to_string(),
            gloss: "What you confirmed was built for a repository that has since moved on."
                .to_string(),
            next_steps: vec![NextStep {
                label: "Start again from a fresh preview".to_string(),
                target: NextTarget::Refresh,
            }],
            cursor: 0,
        },
    )
}
/// **A trust write confirmed against a list that had moved** (RFC 086 decision 6, point 1): the
/// stale card with the new cause, in core's own words for it.
///
/// The words come from `present.rs` rather than from here, so this frame changes the day they do.
fn scene_stale_trust(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::Stale {
            operation: stikk_core::REMOVE_OPERATION.to_string(),
            cause: stikk_model::StaleCause::Trust,
            headline: stikk_core::stale_headline(stikk_model::StaleCause::Trust).to_string(),
            gloss: stikk_core::stale_gloss(stikk_model::StaleCause::Trust).to_string(),
            next_steps: vec![NextStep {
                label: "Start again from a fresh preview".to_string(),
                target: NextTarget::Refresh,
            }],
            cursor: 0,
        },
    )
}
fn scene_commit_would_refuse(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::CommitWouldRefuse {
            paths: vec![stikk_core::RefusedPath {
                kind: stikk_core::ChangeKind::Unsupported,
                path: "build/socket".to_string(),
                reason: "unsupported entry kind: socket".to_string(),
            }],
        },
    )
}
fn scene_commit_would_refuse_declarations(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::CommitWouldRefuseDeclarations {
            declarations: vec![stikk_core::RefusedDeclaration {
                old_path: "docs/old.md".to_string(),
                new_path: "docs/new.md".to_string(),
                reason: "the destination is already tracked".to_string(),
            }],
        },
    )
}
fn scene_action_list(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::ActionList {
            subject: "this block".to_string(),
            entries: stikk_core::actions::here(
                Some(stikk_core::RowKind::Block),
                Some(stikk_core::ScreenKind::History),
            ),
            cursor: 0,
            readiness: Readiness::none(),
            ref_focused: true,
        },
    )
}
fn scene_palette(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::Palette {
            filter: String::new(),
            cursor: 0,
            readiness: Readiness::none(),
            ref_focused: true,
        },
    )
}
fn scene_refusals(palette: Palette) -> Staged {
    let mut history = stikk_core::RefusalHistory::new();
    history.record(
        "lock conflict: another prikk is writing this repository",
        "lock",
        OperationContext::LoadHistory,
    );
    over(
        palette,
        Overlay::Refusals {
            records: history.recent().into_iter().cloned().collect(),
            cursor: 0,
        },
    )
}
fn scene_confirmation(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::Confirmation {
            summary: Box::new(summary()),
            tier: Tier::Two,
            typed: String::new(),
            error: None,
        },
    )
}
/// **The seal's card, with what prikk does not call sound above what it freezes** (RFC 090
/// decision 3).
///
/// Its own scene, because this card draws two things no other frame holds: **the unsound block** --
/// stikk's heading, then each doubted patch with prikk's own word and stikk's sentence -- and the
/// **frozen list** under it, which no scene drew until now. One patch of each doubted kind, in
/// decision 3's table order, plus the one that names no author key, so a frame changes if any row,
/// any word or any sentence stops being drawn.
fn scene_confirmation_unsound(palette: Palette) -> Staged {
    let row = |tag: char, message: &str| format!("{}  {message}", &id(tag)[..12]);
    let doubt =
        |tag: char, message: &str, word: Option<&str>, says: &str| stikk_core::UnsoundPatch {
            row: row(tag, message),
            word: word.map(str::to_string),
            says: says.to_string(),
        };
    over(
        palette,
        Overlay::Confirmation {
            summary: Box::new(ConfirmationSummary {
                operation: "Seal the queue".to_string(),
                preamble: None,
                target_ids: vec![stikk_core::TargetId::bare(id('5'))],
                counts: vec![(stikk_core::CountKind::Patches, 5)],
                capability: Some(Capability::Maintainer),
                consequence: long_consequence(),
                target_name: None,
                signing_key_id: Some("sealer".to_string()),
                signing_key_claim: stikk_core::KeyClaim::None,
                signing_key_is_published_example: false,
                branch_notice: None,
                unsound: Some(stikk_core::UnsoundPatches {
                    heading: "prikk doesn't call the author's signature sound on 5 change(s) \
                              here. It seals them anyway; you decide."
                        .to_string(),
                    rows: vec![
                        doubt(
                            'a',
                            "the retired key's change",
                            Some("retired"),
                            "It verifies, but the key that signed it was retired in this \
                             repository.",
                        ),
                        doubt(
                            'b',
                            "the invalid signature",
                            Some("invalid"),
                            "It doesn't verify against the key recorded here for its id, or two \
                             keys are recorded for that id.",
                        ),
                        doubt(
                            'c',
                            "no key recorded",
                            Some("unverifiable"),
                            "No key is recorded here for its id, so prikk can't check it.",
                        ),
                        doubt(
                            'd',
                            "the keys would not read",
                            Some("unreadable"),
                            "prikk couldn't read the keys recorded here, so it didn't check it.",
                        ),
                        doubt('e', "no author key at all", None, "It names no author key."),
                    ],
                }),
                freezes: Some(stikk_core::FrozenPatches::Listed {
                    rows: vec![
                        row('a', "the retired key's change"),
                        row('b', "the invalid signature"),
                        row('c', "no key recorded"),
                        row('d', "the keys would not read"),
                        row('e', "no author key at all"),
                    ],
                    foot: None,
                }),
                history_notice: None,
                declaration_notices: Vec::new(),
                notices: Vec::new(),
                message_note: None,
                materializes: None,
                undo_plan: None,
                merge_plan: None,
                records: None,
                asides: Vec::new(),
            }),
            tier: Tier::Two,
            typed: String::new(),
            error: None,
        },
    )
}

/// **The remove card carrying prikk's own removal plan** (RFC 084 decision 4).
///
/// Its own scene beside `confirmation`, because the card draws something none of the others do:
/// **an aside whose body is prikk's prose, many lines of it**, under stikk's label and with no
/// notice beside it. The frames are what hold the claim that those lines reach the screen whole and
/// in prikk's order -- every one of them, including the line that says nothing was written.
fn scene_remove_with_a_plan(palette: Palette) -> Staged {
    remove_card(palette, stikk_core::REMOVE_REFUSES_HISTORY, Vec::new())
}

/// **The remove card where this repository holds the key under two ids** (RFC 084 decision 5,
/// amended 2026-12-14).
///
/// Its own scene beside the one above, because what it draws is the whole of what F4 was about: the
/// consequence narrowed to **the id**, and core's notice naming the id that stays trusted. Nothing
/// else on the card moves, which is what makes a second frame worth keeping -- a reader can see
/// exactly which two lines a two-id list changes.
fn scene_remove_two_ids(palette: Palette) -> Staged {
    remove_card(
        palette,
        stikk_core::REMOVE_REFUSES_HISTORY_THIS_ID,
        vec![stikk_core::stays_trusted_as("sealer-again")],
    )
}

/// The remove card both scenes above draw, with the two lines that differ as arguments.
fn remove_card(palette: Palette, consequence: &str, notices: Vec<String>) -> Staged {
    over(
        palette,
        Overlay::Confirmation {
            summary: Box::new(ConfirmationSummary {
                operation: stikk_core::REMOVE_OPERATION.to_string(),
                preamble: None,
                target_ids: vec![stikk_core::TargetId::named("key id", "sealer".to_string())],
                counts: Vec::new(),
                // **Neither trust write consumes a key** -- the card's ceremony is the typed id.
                capability: None,
                consequence: consequence.to_string(),
                target_name: Some("sealer".to_string()),
                signing_key_id: None,
                signing_key_claim: stikk_core::KeyClaim::None,
                signing_key_is_published_example: false,
                branch_notice: None,
                unsound: None,
                freezes: None,
                history_notice: None,
                declaration_notices: Vec::new(),
                // **Empty where the key is held once, and that is the claim**: prikk's count
                // replaces stikk's *if*. Where it is held twice, the one notice decision 5 adds.
                notices,
                message_note: None,
                materializes: None,
                merge_plan: None,
                undo_plan: None,
                records: None,
                asides: vec![
                    stikk_core::Aside {
                        before: "the public key",
                        name: String::new(),
                        after: "",
                        body: vec![id('a')],
                    },
                    stikk_core::Aside {
                        before: stikk_core::REMOVE_PLAN_LABEL,
                        name: String::new(),
                        after: "",
                        // prikk's own lines, as the suite measured them at both ceilings
                        // (`rfc084_the_remove_card_carries_prikks_own_removal_plan`).
                        body: vec![
                            "plan: removing sealer (its signatures never count) stops 3 object(s) \
                             verifying, by kind:"
                                .to_string(),
                            "  block: 1".to_string(),
                            "  ref-state: 1".to_string(),
                            "  ref-update: 1".to_string(),
                            "refs that hold them: heads/main".to_string(),
                            "writers will then refuse to build on: heads/main".to_string(),
                            "`prikk trust maintainer retire --key-id sealer` instead keeps what \
                             sealer signed and refuses what it signs next"
                                .to_string(),
                            "nothing was written".to_string(),
                        ],
                    },
                ],
            }),
            tier: Tier::Three,
            typed: String::new(),
            error: None,
        },
    )
}

fn scene_commit_message(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::CommitMessage {
            reff: MAIN.to_string(),
            typed: "a change worth recording".to_string(),
            messages_persist: true,
        },
    )
}
fn scene_undo_message(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::UndoMessage {
            block: id('1'),
            typed: "put back what that block changed".to_string(),
        },
    )
}
fn scene_undo_recorded(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::UndoRecorded {
            result: Box::new(commit_result()),
        },
    )
}
fn scene_undo_stopped(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::UndoStopped {
            changed: vec!["src/main.rs".to_string()],
            text: "Nothing was committed. One file had already been put back.".to_string(),
        },
    )
}
fn scene_commit_result(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::CommitResult {
            result: commit_result(),
        },
    )
}
fn scene_seal_consent(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::SealConsent {
            reff: MAIN.to_string(),
            acknowledged: false,
        },
    )
}
fn scene_seal_result(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::SealResult {
            result: stikk_prikk::SealResult {
                patches: 2,
                block_id: id('1'),
                reff: MAIN.to_string(),
                ref_state: id('d'),
                notes: Vec::new(),
            },
        },
    )
}
fn scene_ref_name(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::RefName {
            kind: RefNameKind::Branch,
            source: MAIN.to_string(),
            typed: "feature".to_string(),
        },
    )
}
fn scene_export_path(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::ExportPath {
            reff: MAIN.to_string(),
            typed: "shared/main.bundle".to_string(),
        },
    )
}
fn scene_save_path(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::SavePath {
            what: SavePathKind::File {
                block: id('1'),
                path: "src/main.rs".to_string(),
            },
            heading: "Save this file, as it was here".to_string(),
            typed: "saved/main.rs".to_string(),
        },
    )
}
fn scene_save_result(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::SaveResult {
            // **The scene's own words** (`Saved::for_test`), so this frame stays byte for byte
            // what it was while the card's content became core's type (RFC 079 Handoff B §1.2):
            // what changed is where the kind of each line is decided, not what is drawn.
            saved: stikk_core::Saved::for_test(&[(
                stikk_core::SavedLine::Result,
                "saved src/main.rs to saved/main.rs",
            )]),
        },
    )
}
fn scene_trust_public_key(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::TrustPublicKey {
            typed: id('3'),
            error: None,
        },
    )
}
fn scene_trust_key_id(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::TrustKeyId {
            public_key: id('3'),
            typed: "maintainer-3".to_string(),
            error: None,
        },
    )
}
/// **The key-id prompt after a declined attempt** (RFC 079 Handoff C review, finding 3).
///
/// The scene above carries `error: None`, so no frame in the matrix held how this card draws the
/// program's judgement of the reader's last attempt — and the sentence moved out from among the
/// card's own notes to directly under the field, under its own word, with nothing to catch it if
/// it moved back. This is that frame.
///
/// **core's sentence, not one written here** (rule 11): a front end must never invent the words
/// it reports a decline in. `KEY_ID_SHAPE` is what `App::submit_key_id` puts in this field's
/// error, and the typed value is one that earns it — an id with a space in it — so the card is a
/// state a reader can actually reach rather than a sentence pinned to an unrelated value.
fn scene_trust_key_id_declined(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::TrustKeyId {
            public_key: id('3'),
            typed: "maintainer 3".to_string(),
            error: Some(stikk_core::KEY_ID_SHAPE.to_string()),
        },
    )
}
fn scene_trust_conflict(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::TrustConflict {
            warning: Box::new(warning()),
        },
    )
}
/// **An adopt below prikk 0.56, where prikk printed its own line** (review v1 C1): `printed` holds
/// prikk's prose, and stikk's field is `None`, as it was before an adopt answered in JSON.
fn scene_trust_result(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::TrustResult {
            printed: vec!["maintainer key trusted: maintainer-3".to_string()],
            changed_the_list: true,
            see_verify: None,
            stikk_said: None,
            also_trusted_as: None,
        },
    )
}
/// **An adopt from prikk 0.56, where prikk answers in JSON** (RFC 086 Handoff B's review v1, C1).
///
/// prikk printed nothing, so `printed` is empty and **no `prikk reported --` band is drawn at all**.
/// The one sentence on the card is stikk's own, counted from prikk's `key_id` and `adopted_count`,
/// and it is drawn in stikk's voice. Until this change it stood inside that band, so a reader was
/// told prikk had said it.
fn scene_trust_result_adopted(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::TrustResult {
            printed: Vec::new(),
            changed_the_list: true,
            see_verify: None,
            stikk_said: Some(stikk_core::adopted_line(&stikk_prikk::TrustAdded {
                key_id: "maintainer-3".to_string(),
                public_key: id('3'),
                newly_added: true,
                adopted_count: 2,
            })),
            also_trusted_as: None,
        },
    )
}
/// **The same adopt, where prikk had already adopted the key** (`newly_added` false): stikk's other
/// sentence, in the same place and the same voice. prikk wrote nothing here either.
///
/// Named `trust-result-unchanged-adopted` because the list did not move, and that is the state
/// `scene_for_overlay` reaches: a variant is recognized by its name (RFC 076 decision 3).
fn scene_trust_result_adopted_already(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::TrustResult {
            printed: Vec::new(),
            // **The list did not move**, which is what `newly_added` false means, so the heading is
            // *" Trust unchanged "* and stikk adds no pointer (RFC 086 decision 6, point 2).
            changed_the_list: false,
            see_verify: None,
            stikk_said: Some(stikk_core::adopted_line(&stikk_prikk::TrustAdded {
                key_id: "maintainer-3".to_string(),
                public_key: id('3'),
                newly_added: false,
                adopted_count: 2,
            })),
            also_trusted_as: None,
        },
    )
}
/// **What a write that changed nothing leaves on screen** (RFC 086 decision 6, point 2): prikk's
/// own line, whole, under a heading that agrees with it.
///
/// **This is F10's card.** The race it comes from is a second removal of an id another process had
/// already removed: prikk exits 0, writes nothing, and says so. Until the third amendment this very
/// line was drawn under *" Trust changed "*, with *"Open Verify to see what it says now."* beneath
/// it pointing at a change nobody made -- so this frame is the correction, and `see_verify` and
/// `also_trusted_as` are `None` because stikk adds nothing of its own where nothing changed.
///
/// prikk's line is the one `m70-trust.txt` recorded at 0.70 (T3).
fn scene_trust_result_unchanged(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::TrustResult {
            printed: vec![
                "nothing to do: doomed is not adopted any more (it was removed)".to_string(),
            ],
            changed_the_list: false,
            see_verify: None,
            // A removal: stikk counts nothing of its own here (review v1 C1).
            stikk_said: None,
            also_trusted_as: None,
        },
    )
}
/// **What a removal of one of two ids leaves on screen** (RFC 084 decision 5, amended
/// 2026-12-14): core's sentence **above** prikk's own lines, which stay whole (`ER-02`).
///
/// prikk's lines here are the ones the suite recorded at both ceilings after removing `sealer`.
/// They are true of the removed id and say nothing about the key that is still trusted, which is
/// what the sentence above them is for.
fn scene_trust_result_two_ids(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::TrustResult {
            printed: vec![
                "revoked maintainer key: sealer".to_string(),
                "everything it signed stops verifying (`prikk verify` lists it); `prikk trust \
                 maintainer add --key-id sealer --public-key <hex>` with its original public key \
                 restores it"
                    .to_string(),
                "writers will now refuse to build on: heads/main".to_string(),
            ],
            changed_the_list: true,
            see_verify: Some(stikk_core::REMOVED_SEE_VERIFY),
            stikk_said: None,
            also_trusted_as: Some(stikk_core::stays_trusted_as("sealer-again")),
        },
    )
}
fn scene_bundle_path(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::BundlePath {
            typed: "shared/feature.bundle".to_string(),
        },
    )
}
fn scene_tag_message(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::TagMessage {
            name: "0.1.0".to_string(),
            target: MAIN.to_string(),
            typed: "the first release".to_string(),
        },
    )
}
fn scene_export_result(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::ExportResult {
            printed: vec!["wrote shared/main.bundle".to_string()],
        },
    )
}
fn scene_import_result(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::ImportResult {
            printed: vec!["imported as remotes/feature".to_string()],
        },
    )
}
fn scene_ref_write_result(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::RefWriteResult {
            kind: RefWriteKind::CreateBranch,
            lines: vec![format!("created heads/feature at {}", id('4'))],
        },
    )
}
fn scene_switch_result(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::SwitchResult {
            printed: vec!["switched to heads/feature".to_string()],
            noted: vec!["9 files written, 1 deleted".to_string()],
        },
    )
}
fn scene_merge_result(palette: Palette) -> Staged {
    over(
        palette,
        Overlay::MergeResult {
            printed: vec![format!("merged {OTHER} into {MAIN}")],
        },
    )
}

// -------------------------------------------------------------------------------------------
// The scene list, and the coverage the compiler checks.

/// Every scene, by the name the manifest uses.
const SCENES: &[(&str, Build)] = &[
    // The twelve `Focus` variants.
    ("orientation", scene_orientation),
    ("orientation-interrupted", scene_orientation_interrupted),
    ("orientation-closed-branch", scene_orientation_closed_branch),
    ("loading", scene_loading),
    ("history", scene_history),
    ("block-detail", scene_block_detail),
    ("changes", scene_changes),
    ("queue", scene_queue),
    ("patch-detail", scene_patch_detail),
    ("compare", scene_compare),
    ("merge-plan", scene_merge_plan),
    ("bundle", scene_bundle),
    ("verify", scene_verify),
    ("verify-received", scene_verify_received),
    ("verify-set-aside", scene_verify_set_aside),
    ("verify-not-replayed", scene_verify_not_replayed),
    (
        "verify-not-replayed-failed",
        scene_verify_not_replayed_failed,
    ),
    ("verify-temps", scene_verify_temps),
    ("verify-other-warnings", scene_verify_other_warnings),
    ("verify-trust-issue", scene_verify_trust_issue),
    ("trust", scene_trust),
    ("trust-defect", scene_trust_defect),
    // The thirty-four `Overlay` variants.
    ("glossary", scene_glossary),
    ("loading-overlay", scene_loading_overlay),
    ("operations", scene_operations),
    ("ref-picker", scene_ref_picker),
    ("refusal", scene_refusal),
    ("stale", scene_stale),
    ("stale-trust", scene_stale_trust),
    ("commit-would-refuse", scene_commit_would_refuse),
    (
        "commit-would-refuse-declarations",
        scene_commit_would_refuse_declarations,
    ),
    ("action-list", scene_action_list),
    ("palette", scene_palette),
    ("refusals", scene_refusals),
    ("confirmation", scene_confirmation),
    ("confirmation-unsound", scene_confirmation_unsound),
    ("confirmation-remove-with-a-plan", scene_remove_with_a_plan),
    ("confirmation-remove-two-ids", scene_remove_two_ids),
    ("commit-message", scene_commit_message),
    ("undo-message", scene_undo_message),
    ("undo-recorded", scene_undo_recorded),
    ("undo-stopped", scene_undo_stopped),
    ("commit-result", scene_commit_result),
    ("seal-consent", scene_seal_consent),
    ("seal-result", scene_seal_result),
    ("ref-name", scene_ref_name),
    ("export-path", scene_export_path),
    ("save-path", scene_save_path),
    ("save-result", scene_save_result),
    ("trust-public-key", scene_trust_public_key),
    ("trust-key-id", scene_trust_key_id),
    ("trust-key-id-declined", scene_trust_key_id_declined),
    ("trust-conflict", scene_trust_conflict),
    ("trust-result", scene_trust_result),
    ("trust-result-adopted", scene_trust_result_adopted),
    (
        "trust-result-unchanged-adopted",
        scene_trust_result_adopted_already,
    ),
    ("trust-result-unchanged", scene_trust_result_unchanged),
    ("trust-result-two-ids", scene_trust_result_two_ids),
    ("bundle-path", scene_bundle_path),
    ("tag-message", scene_tag_message),
    ("export-result", scene_export_result),
    ("import-result", scene_import_result),
    ("ref-write-result", scene_ref_write_result),
    ("switch-result", scene_switch_result),
    ("merge-result", scene_merge_result),
];

/// **The scene that shows each overlay** — exhaustive, with no `_` arm, and returning the builder
/// itself so an arm cannot name a scene that does not exist (§1.3).
fn scene_for_overlay(overlay: &Overlay) -> Build {
    match overlay {
        Overlay::Glossary => scene_glossary,
        Overlay::Loading { .. } => scene_loading_overlay,
        Overlay::Operations { .. } => scene_operations,
        Overlay::RefPicker { .. } => scene_ref_picker,
        Overlay::Refusal { .. } => scene_refusal,
        Overlay::Stale {
            cause: stikk_model::StaleCause::Trust,
            ..
        } => scene_stale_trust,
        Overlay::Stale { .. } => scene_stale,
        Overlay::CommitWouldRefuse { .. } => scene_commit_would_refuse,
        Overlay::CommitWouldRefuseDeclarations { .. } => scene_commit_would_refuse_declarations,
        Overlay::ActionList { .. } => scene_action_list,
        Overlay::Palette { .. } => scene_palette,
        Overlay::Refusals { .. } => scene_refusals,
        Overlay::Confirmation { .. } => scene_confirmation,
        Overlay::CommitMessage { .. } => scene_commit_message,
        Overlay::UndoMessage { .. } => scene_undo_message,
        Overlay::UndoRecorded { .. } => scene_undo_recorded,
        Overlay::UndoStopped { .. } => scene_undo_stopped,
        Overlay::CommitResult { .. } => scene_commit_result,
        Overlay::SealConsent { .. } => scene_seal_consent,
        Overlay::SealResult { .. } => scene_seal_result,
        Overlay::RefName { .. } => scene_ref_name,
        Overlay::ExportPath { .. } => scene_export_path,
        Overlay::SavePath { .. } => scene_save_path,
        Overlay::SaveResult { .. } => scene_save_result,
        Overlay::TrustPublicKey { .. } => scene_trust_public_key,
        Overlay::TrustKeyId { .. } => scene_trust_key_id,
        Overlay::TrustConflict { .. } => scene_trust_conflict,
        // **Both headings have a frame** (RFC 086 decision 6, point 2), matched on the field
        // rather than through `..`: a card drawn under the new heading with no frame of its own
        // would have been the one this amendment exists to show.
        Overlay::TrustResult {
            changed_the_list: true,
            ..
        } => scene_trust_result,
        Overlay::TrustResult {
            changed_the_list: false,
            ..
        } => scene_trust_result_unchanged,
        Overlay::BundlePath { .. } => scene_bundle_path,
        Overlay::TagMessage { .. } => scene_tag_message,
        Overlay::ExportResult { .. } => scene_export_result,
        Overlay::ImportResult { .. } => scene_import_result,
        Overlay::RefWriteResult { .. } => scene_ref_write_result,
        Overlay::SwitchResult { .. } => scene_switch_result,
        Overlay::MergeResult { .. } => scene_merge_result,
    }
}

/// **The scene that shows each focus** — exhaustive, for the same reason.
fn scene_for_focus(focus: &Focus<'_>) -> Build {
    match focus {
        Focus::Orientation(_) => scene_orientation,
        Focus::Loading(_) => scene_loading,
        Focus::History(..) => scene_history,
        Focus::BlockDetail(..) => scene_block_detail,
        Focus::Trust(..) => scene_trust,
        Focus::Changes(..) => scene_changes,
        Focus::Queue(..) => scene_queue,
        Focus::PatchDetail(..) => scene_patch_detail,
        Focus::Compare(_) => scene_compare,
        Focus::MergePlan(..) => scene_merge_plan,
        Focus::Bundle(..) => scene_bundle,
        Focus::Verify(..) => scene_verify,
    }
}

// -------------------------------------------------------------------------------------------
// The tests.

/// One frame's key in the manifest.
fn key(scene: &str, width: u16, height: u16, palette: &str, state: &str) -> String {
    format!("{scene} {width}x{height} {palette} {state}")
}

/// Every frame the matrix asks for, keyed as the manifest keys it (§1.2).
///
/// - **every scene at four sizes**, in `dark`;
/// - **every scene at 80 x 24** in each of the other four palettes;
/// - **every scene scrolled to rest** at the two sizes where a card most often overflows.
fn every_frame() -> BTreeMap<String, (u64, String)> {
    let mut frames = BTreeMap::new();
    for (scene, build) in SCENES {
        for (width, height) in SIZES {
            let mut staged = build(dark());
            let text = serialize(&draw(&mut staged.app, &staged.look, width, height));
            frames.insert(
                key(scene, width, height, "dark", "base"),
                (fnv1a(text.as_bytes()), text),
            );
        }
        for (name, palette) in palettes().into_iter().skip(1) {
            let mut staged = build(palette);
            let text = serialize(&draw(&mut staged.app, &staged.look, 80, 24));
            frames.insert(
                key(scene, 80, 24, name, "base"),
                (fnv1a(text.as_bytes()), text),
            );
        }
        for (width, height) in [(60, 15), (80, 24)] {
            let mut staged = build(dark());
            let text = serialize(&scrolled_to_rest(
                &mut staged.app,
                &staged.look,
                width,
                height,
            ));
            frames.insert(
                key(scene, width, height, "dark", "scrolled"),
                (fnv1a(text.as_bytes()), text),
            );
        }
    }
    // **The notice, pinned at the four sizes below the minimum** (RFC 073 decision 4), in both
    // states: with a text field open the sentence names Ctrl-C alone, because `q` is a letter
    // there (Q1, B). Two scenes are enough -- the notice is all that is drawn, so what the app
    // holds behind it cannot show -- and these are the only frames in the manifest whose scene is
    // the notice rather than a screen.
    for (width, height) in NOTICE_SIZES {
        for (state, build) in [
            ("base", scene_orientation as Build),
            ("text-field", scene_commit_message as Build),
        ] {
            let mut staged = build(dark());
            let text = serialize(&draw(&mut staged.app, &staged.look, width, height));
            frames.insert(
                key("too-small-notice", width, height, "dark", state),
                (fnv1a(text.as_bytes()), text),
            );
        }
    }
    frames
}

#[test]
fn every_scene_reaches_what_it_claims() {
    for (scene, build) in SCENES {
        let staged = build(dark());
        let reached = match staged.app.top_overlay() {
            Some(overlay) => scene_for_overlay(overlay),
            None => scene_for_focus(&staged.app.focus()),
        };
        // **A screen may have more than one scene** (RFC 076 decision 3 gave Verify a second:
        // the same screen with what prikk attached to a sound verdict). The mapping above names
        // one scene per state, so a variant is recognized by its name: `verify-received` reaches
        // what `verify` reaches, and must still reach exactly that.
        let reached_name = SCENES
            .iter()
            .find(|(_, candidate)| std::ptr::fn_addr_eq(*candidate, reached))
            .map(|(name, _)| *name)
            .unwrap_or("<not a scene>");
        assert!(
            std::ptr::fn_addr_eq(reached, *build) || scene.starts_with(&format!("{reached_name}-")),
            "scene {scene} does not reach the state it claims: it reaches {reached_name}"
        );
    }
}

#[test]
fn no_scene_name_is_used_twice() {
    let mut names: Vec<&str> = SCENES.iter().map(|(name, _)| *name).collect();
    names.sort_unstable();
    let count = names.len();
    names.dedup();
    assert_eq!(names.len(), count, "two scenes share a name");
}

#[test]
fn every_frame_is_what_it_was() {
    let frames = every_frame();
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(MANIFEST);

    if std::env::var_os("STIKK_GOLDEN_WRITE").is_some() {
        let mut out = String::new();
        for (key, (digest, _)) in &frames {
            out.push_str(&format!("{key} {digest:016x}\n"));
        }
        std::fs::write(&manifest, out).expect("the manifest is writable");
        return;
    }

    let recorded = std::fs::read_to_string(&manifest).expect("the committed manifest");
    let recorded: BTreeMap<&str, &str> = recorded
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let (key, digest) = line.rsplit_once(' ').expect("'<key> <digest>'");
            (key, digest)
        })
        .collect();

    let mut differ = Vec::new();
    for (key, (digest, text)) in &frames {
        let want = recorded.get(key.as_str());
        if want != Some(&format!("{digest:016x}").as_str()) {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(DIFF_DIR);
            std::fs::create_dir_all(&dir).expect("the diff directory");
            std::fs::write(dir.join(format!("{}.txt", key.replace(' ', "-"))), text)
                .expect("the frame is writable");
            differ.push(key.clone());
        }
    }
    let missing: Vec<&&str> = recorded
        .keys()
        .filter(|key| !frames.contains_key(**key))
        .collect();

    assert!(
        differ.is_empty() && missing.is_empty(),
        "{} frame(s) differ from the manifest and {} are gone from the matrix.\n\
         Differing: {differ:#?}\nGone: {missing:#?}\n\
         Each differing frame's full text is in target/golden-frames/. \
         **The manifest is not to be rewritten to make this pass** (RFC 067 Handoff A trap 1).",
        differ.len(),
        missing.len(),
    );
}

// ============================================================ RFC 083 decision 2

/// The adopt card's own summary: **the consequence RFC 083 corrected**, with the key id and the
/// public key as rows, as `stikk_core::adopt_preview` composes them (RFC 044 C1).
fn adopt_summary() -> ConfirmationSummary {
    ConfirmationSummary {
        operation: "Adopt a maintainer key".to_string(),
        preamble: None,
        target_ids: vec![
            stikk_core::TargetId::bare("maintainer-1"),
            stikk_core::TargetId::bare(id('7')),
        ],
        counts: Vec::new(),
        capability: Some(Capability::Maintainer),
        consequence: stikk_core::ADOPT_CONSEQUENCE.to_string(),
        // The key id is what the reader types, as the adopt flow asks.
        target_name: Some("maintainer-1".to_string()),
        signing_key_id: Some("maintainer-1".to_string()),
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
        undo_plan: None,
        merge_plan: None,
        records: None,
        asides: Vec::new(),
    }
}

/// **The adopt card's consequence is drawn whole, at every palette and every size**
/// (RFC 083 decision 2's test row: *the adopt card at the theme × size matrix, with the new
/// sentence whole*).
///
/// **Why this is not left to the golden frames.** The confirmation scene draws a *commit* card,
/// so no frame in the matrix carries [`stikk_core::ADOPT_CONSEQUENCE`] at all -- the sentence
/// could have been truncated at 60 x 15 in every palette and every frame would still have
/// matched. This renders the adopt card itself and reads the words back.
///
/// **A card that must be scrolled is not a card with a missing sentence**, so the text is read
/// after the overlay has been taken to its end, the way [`every_frame_is_what_it_was`]'s
/// *scrolled* state does: what must never happen is a sentence a reader cannot reach.
#[test]
fn the_adopt_cards_consequence_is_drawn_whole_in_every_palette_and_size() {
    let sentence = stikk_core::ADOPT_CONSEQUENCE;
    // The sentence's own words, as a reader meets them: wrapping may put a newline at any space,
    // so the frame is compared on words rather than on one run of characters.
    let words: Vec<&str> = sentence.split_whitespace().collect();
    assert!(words.len() > 10, "the sentence is a sentence");

    for (name, palette) in palettes() {
        for (width, height) in SIZES {
            let mut staged = over(
                palette,
                Overlay::Confirmation {
                    summary: Box::new(adopt_summary()),
                    // **Tier Three Typed**, which is what the adopt card is: the reader types the
                    // key id, so the card must be readable to its end before they can answer.
                    tier: Tier::ThreeTyped,
                    typed: String::new(),
                    error: None,
                },
            );
            let mut viewports = Viewports::default();
            // **Every scroll position, not only the last.** At 60 x 15 the card shows nine of
            // its fifteen lines, so no single frame holds the whole sentence -- and a sentence
            // split across frames a reader can scroll between is drawn whole. What this must
            // catch is a word no frame ever shows. The card is re-drawn between presses because
            // that is what gives the viewport its size: pressing without drawing scrolls nothing,
            // which is how this test first ran over a card it had not moved.
            let mut seen = String::new();
            let mut frame = draw_into(&mut staged.app, &staged.look, &mut viewports, width, height);
            for _ in 0..64 {
                seen.push(' ');
                seen.push_str(&crate::test_util::buffer_text(&frame).replace('\n', " "));
                press_down(&mut staged.app, &mut viewports);
                let next = draw_into(&mut staged.app, &staged.look, &mut viewports, width, height);
                if next == frame {
                    break;
                }
                frame = next;
            }
            let flat: String = seen.split_whitespace().collect::<Vec<_>>().join(" ");
            for word in &words {
                let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
                if bare.len() < 4 {
                    continue;
                }
                assert!(
                    flat.contains(bare),
                    "{name} {width}x{height}: the adopt card must draw {bare:?} of its \
                     consequence; drawn: {flat}"
                );
            }
        }
    }
}

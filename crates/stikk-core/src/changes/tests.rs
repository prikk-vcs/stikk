//! Tests for the Changes operation (design TS-01/TS-02; RFC 008).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::path::Path;

use stikk_prikk::{NullBackend, WorktreeEntry, WorktreeStatus};

use super::*;

fn dirty_status() -> WorktreeStatus {
    WorktreeStatus {
        refused_declarations: None,
        reff: "heads/main".into(),
        clean: false,
        tracked: 2,
        unchanged: 0,
        missing: 1,
        modified: 1,
        untracked: 1,
        unsupported: 0,
        refused: None,
        entries: vec![
            WorktreeEntry {
                kind: "modified".into(),
                path: "readme.txt".into(),
                note: "tracked file bytes differ from the baseline".into(),
                authoring: Authoring::Unreported,
            },
            WorktreeEntry {
                kind: "missing".into(),
                path: "src/main.rs".into(),
                note: "tracked file is absent from the worktree".into(),
                authoring: Authoring::Unreported,
            },
            WorktreeEntry {
                kind: "untracked".into(),
                path: "notes.tmp".into(),
                note: "worktree file is not in the baseline".into(),
                authoring: Authoring::Unreported,
            },
        ],
        queued_elsewhere: None,
        declarations: Vec::new(),
        skipped: Vec::new(),
    }
}

#[test]
fn changes_view_maps_a_dirty_status() {
    let backend = NullBackend::supported()
        .with_version(0, 28, 1)
        .with_worktree_status(dirty_status());
    let view = changes_view(&backend, Path::new("/repo"), "heads/main")
        .expect("changes")
        .view;
    assert!(!view.clean);
    assert_eq!(view.modified, 1);
    assert_eq!(view.entries.len(), 3);
    assert_eq!(view.entries[0].kind, ChangeKind::Modified);
    assert!(view.entries.iter().any(|e| e.kind.is_untracked()));
}

#[test]
fn a_dirty_worktree_is_success_not_a_refusal() {
    // RFC 008 finding 2 / UD-05: the seam has already turned prikk's non-zero dirty exit into an
    // Ok(WorktreeStatus{clean:false
    // Ok(WorktreeStatus{clean:false    skipped: Vec::new(),
    // Ok(WorktreeStatus{clean:false}); the operation must carry that through as success.
    let backend = NullBackend::supported()
        .with_version(0, 28, 1)
        .with_worktree_status(dirty_status());
    assert!(changes_view(&backend, Path::new("/r"), "heads/main").is_ok());
}

#[test]
fn below_0_28_returns_version_guidance_not_the_command() {
    // RFC 009 raised the default NullBackend to a supported+validated 0.30.0, so the below-the-gate
    // version must now be scripted explicitly rather than relied on as the default.
    let backend = NullBackend::supported()
        .with_version(0, 27, 1)
        .with_worktree_status(dirty_status());
    let err = changes_view(&backend, Path::new("/r"), "heads/main").unwrap_err();
    assert_eq!(err.class(), "not-ready");
    assert!(err.to_string().contains("0.28"));
    assert!(err.to_string().contains("0.27.1")); // states the actual version
}

#[test]
fn a_seam_refusal_propagates() {
    let backend = NullBackend::supported()
        .with_version(0, 28, 1)
        .with_worktree_status_refusal("ref does not exist");
    let err = changes_view(&backend, Path::new("/r"), "heads/nope").unwrap_err();
    assert_eq!(err.class(), "refusal");
}

#[test]
fn an_unknown_kind_is_preserved_as_other() {
    assert_eq!(
        ChangeKind::from_label("typechange"),
        ChangeKind::Other("typechange".into())
    );
}

#[test]
fn prikks_unsupported_path_word_maps_to_unsupported() {
    // RFC 027 F0: `unsupported-path` is what prikk prints, at every tag from 0.28.0 to 0.41.0. The
    // never-printed `unsupported` has no arm of its own any more; if it ever appeared it would render.
    assert_eq!(
        ChangeKind::from_label("unsupported-path"),
        ChangeKind::Unsupported
    );
    assert_eq!(
        ChangeKind::from_label("unsupported"),
        ChangeKind::Other("unsupported".into())
    );
}

/// **An invented kind, through the real reader**: prikk's text → `CliBackend`'s parser →
/// [`from_status`] → `ChangeKind::Other(word)`. The direct `from_label` test above could never catch the
/// defect RFC 027 F0 found, because the parser discarded an unknown word before `from_label` saw it.
/// Unix-only: the stand-in `prikk` is a shell script. **It reports 0.38.0 on purpose**: this is the
/// prose reader's test, and from 0.39 the seam asks for `--format json` (RFC 027 decision 2), which a
/// prose-printing stand-in would not answer.
#[cfg(unix)]
#[test]
fn an_invented_kind_survives_the_parser_and_arrives_as_other() {
    use std::os::unix::fs::PermissionsExt;

    let dir = std::env::temp_dir().join(format!("stikk-core-invented-kind-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let script = dir.join("fake-prikk.sh");
    std::fs::write(
        &script,
        "#!/bin/sh\n\
         case \"$1\" in\n\
         --version)\n\
         printf 'prikk 0.38.0\\n'\n\
         ;;\n\
         worktree-status)\n\
         printf 'ref: heads/main\\n\
         tracked files: 1\\n\
         unchanged files: 0\\n\
         missing files: 0\\n\
         modified files: 1\\n\
         untracked files: 0\\n\
         unsupported paths: 0\\n\
         worktree: changed against baseline\\n\
         \x20 modified readme.txt \\342\\200\\224 tracked file bytes differ from the baseline\\n\
         \x20 typechange link.txt \\342\\200\\224 a kind prikk does not print today\\n\
         live rename declarations: 0\\n'\n\
         exit 1\n\
         ;;\n\
         esac\n",
    )
    .expect("write fake prikk");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("chmod");

    let backend = stikk_prikk::CliBackend::with_program(&script);
    // The seam's prose reader into core's view-model, the path this test guards. `changes_view` also reads
    // `refs()` and Orientation since RFC 032, which this stand-in does not script and this test is not about.
    //
    // **Started through the retry** (RFC 070 Handoff B §1.2): a script written in the statement
    // above and run in this one can be refused once with `ETXTBSY`.
    let view = from_status(
        crate::test_support::started(|| backend.worktree_status(&dir, "heads/main"))
            .expect("the view builds"),
    );
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(view.entries.len(), 2, "entries were {:?}", view.entries);
    let invented = view
        .entries
        .iter()
        .find(|e| e.path == "link.txt")
        .expect("the invented-kind line is listed, not dropped");
    assert_eq!(invented.kind, ChangeKind::Other("typechange".into()));
    assert_eq!(invented.note, "a kind prikk does not print today");
}

#[test]
fn carries_the_queued_elsewhere_warning_through_unmodified() {
    // RFC 009 F4: the operation layer transports prikk's warning verbatim; it never computes or
    // paraphrases it (ER-02).
    let mut status = dirty_status();
    status.queued_elsewhere = Some(QueuedElsewhere::Note(
        "note: the active WAL has queued patches for heads/main".into(),
    ));
    let backend = NullBackend::supported()
        .with_version(0, 28, 1)
        .with_worktree_status(status);
    let view = changes_view(&backend, Path::new("/repo"), "heads/main")
        .expect("changes")
        .view;
    assert_eq!(
        view.queued_elsewhere,
        Some(QueuedElsewhere::Note(
            "note: the active WAL has queued patches for heads/main".into()
        ))
    );
}

#[test]
fn queued_elsewhere_is_none_when_prikk_did_not_emit_it() {
    let backend = NullBackend::supported()
        .with_version(0, 28, 1)
        .with_worktree_status(dirty_status());
    let view = changes_view(&backend, Path::new("/repo"), "heads/main")
        .expect("changes")
        .view;
    assert_eq!(view.queued_elsewhere, None);
}

/// prikk's queued-elsewhere sentence exactly as the **0.41.0** binary printed it on 2026-09-13 (RFC 027
/// Handoff B probe: `Fixture` commit on `heads/main`, repository moved to `/tmp/repo`, then
/// `prikk worktree-status --ref heads/other`). Byte-identical to the same probe at 0.28.0.
const PRIKK_QUEUED_ELSEWHERE_SENTENCE: &str = "note: the active WAL has queued (unsealed) patches for \
     heads/main, not heads/other -- that is real, committed work, not shown above; any \"untracked\" \
     file here may be exactly that work seen from this ref's own baseline, so do not delete based on \
     this report alone (see `prikk status`)";

/// **RFC 027 F6, clause by clause.** At prikk ≥ 0.39 stikk words the warning itself; this holds each of
/// its sentences to the claim in prikk's sentence it stands for — one assertion per clause, so an edit
/// that drops or weakens a claim fails by name. Each assertion checks prikk's sentence too, so the test
/// cannot keep passing against a sentence prikk no longer prints.
#[test]
fn stikks_queued_elsewhere_wording_keeps_every_claim_prikks_sentence_makes() {
    let prikk = PRIKK_QUEUED_ELSEWHERE_SENTENCE;
    // **The clauses are piece lists now** (RFC 037 Handoff C §2), so this reads the words through
    // `flatten` — which is what the claim is about. That the two refs are *names* within them is
    // `each_ref_in_the_sentence_is_a_name`'s job, below.
    let [queued, real_work, untracked, do_not_delete] =
        queued_elsewhere_clauses("heads/main", "heads/other").map(|c| crate::flatten(&c));

    // Clause 1 — queued, unsealed patches exist for *that* ref, not for this one.
    assert!(prikk.contains("queued (unsealed) patches for heads/main, not heads/other"));
    assert!(
        queued.contains("unsealed patches for heads/main")
            && queued.contains("queue")
            && queued.contains("not for heads/other"),
        "clause 1 (queued, unsealed, that ref not this one) lost: {queued:?}"
    );

    // Clause 2 — that is real committed work, not shown here.
    assert!(prikk.contains("that is real, committed work, not shown above"));
    assert!(
        real_work.contains("real, committed work") && real_work.contains("not shown here"),
        "clause 2 (real committed work, not shown) lost: {real_work:?}"
    );

    // Clause 3 — an untracked entry may be exactly that work, seen from this ref's baseline.
    assert!(prikk.contains(
        "any \"untracked\" file here may be exactly that work seen from this ref's own baseline"
    ));
    assert!(
        untracked.contains("untracked")
            && untracked.contains("may be exactly that work")
            && untracked.contains("this ref's own baseline"),
        "clause 3 (untracked may be that work, this ref's baseline) lost: {untracked:?}"
    );

    // Clause 4 — do not delete on the strength of this view alone.
    assert!(prikk.contains("do not delete based on this report alone"));
    assert!(
        do_not_delete.contains("Do not delete") && do_not_delete.contains("alone"),
        "clause 4 (do not delete on this alone) lost: {do_not_delete:?}"
    );
}

#[test]
fn stikks_queued_elsewhere_wording_adds_no_claim() {
    // "Adds none": four clauses, each a single sentence. A fifth claim would be a fifth sentence.
    for clause in queued_elsewhere_clauses("heads/main", "heads/other") {
        let clause = crate::flatten(&clause);
        assert_eq!(
            clause.matches(". ").count(),
            0,
            "one sentence per clause: {clause:?}"
        );
        assert!(clause.ends_with('.'), "{clause:?}");
    }
}

/// **Each ref in the sentence is a [`Piece::Name`]** (RFC 037 Handoff C §2): the last site where
/// core took text a frontend had already rendered. Core now says *which* pieces are names and the
/// frontend decides their spelling, so the same clauses can be drawn by a terminal and by a GUI.
#[test]
fn each_ref_in_the_sentence_is_a_name() {
    let [queued, ..] = queued_elsewhere_clauses("heads/main", "heads/other");
    let names: Vec<&str> = queued
        .iter()
        .filter_map(|p| match p {
            Piece::Name(name) => Some(name.as_str()),
            Piece::Said(_) => None,
        })
        .collect();
    assert_eq!(names, ["heads/main", "heads/other"]);
    // And no ref hides inside stikk's own words, where a frontend could not escape it.
    for piece in &queued {
        if let Piece::Said(said) = piece {
            assert!(
                !said.contains("heads/"),
                "a ref must be its own piece: {said:?}"
            );
        }
    }
}

/// **A ref carrying a double space and one carrying a bidi override** reach the frontend as names,
/// unchanged and unescaped, with the whole sentence still around them. Core must neither mangle
/// them nor pass them off as its own words — deciding their spelling is the renderer's job.
#[test]
fn a_hostile_ref_travels_as_a_name_inside_the_sentence() {
    let queued_ref = "heads/two  spaces";
    let focused_ref = "heads/\u{202e}hidden";
    let [queued, ..] = queued_elsewhere_clauses(queued_ref, focused_ref);

    assert!(
        queued.contains(&Piece::name(queued_ref)),
        "the double-space ref must arrive verbatim as a name: {queued:?}"
    );
    assert!(
        queued.contains(&Piece::name(focused_ref)),
        "the override ref must arrive verbatim as a name: {queued:?}"
    );
    // The sentence is unchanged around them — no claim gained or lost.
    assert_eq!(
        crate::flatten(&queued),
        format!("The active queue holds unsealed patches for {queued_ref}, not for {focused_ref}.")
    );
}

#[test]
fn a_typed_queued_ref_and_the_refused_count_travel_into_the_view() {
    let mut status = dirty_status();
    status.refused = Some(1);
    status.entries[2].authoring = Authoring::Refused("precondition not met: r".into());
    status.queued_elsewhere = Some(QueuedElsewhere::Ref("heads/main".into()));
    let backend = NullBackend::supported()
        .with_version(0, 41, 0)
        .with_worktree_status(status);
    let view = changes_view(&backend, Path::new("/repo"), "heads/other")
        .expect("changes")
        .view;
    assert_eq!(view.refused, Some(1));
    assert_eq!(
        view.entries[2].authoring,
        Authoring::Refused("precondition not met: r".into())
    );
    assert_eq!(
        view.queued_elsewhere,
        Some(QueuedElsewhere::Ref("heads/main".into()))
    );
}

#[test]
fn the_kind_label_is_prikks_word() {
    assert_eq!(ChangeKind::Unsupported.label(), "unsupported-path");
    assert_eq!(ChangeKind::Other("typechange".into()).label(), "typechange");
}

// ---------------------------------------------------------------------------------------------
// RFC 032: declared renames, classified from the report alone, and a ref with no published history.
// Every report below is shaped exactly like a row measured at prikk 0.42.0 (handoff §2; review v1).
// ---------------------------------------------------------------------------------------------

fn listed(kind: &str, path: &str) -> WorktreeEntry {
    WorktreeEntry {
        kind: kind.into(),
        path: path.into(),
        note: format!("prikk's note for {kind}"),
        authoring: Authoring::Authored,
    }
}

fn declared(old: &str, new: &str) -> RenameDeclaration {
    RenameDeclaration {
        resolution: None,
        refusal: None,
        content_changed: None,
        mode_changed: None,
        old_path: old.into(),
        new_path: new.into(),
    }
}

/// A report with `entries` and `declarations`, its counts derived from the entries as prikk derives them.
fn report(entries: Vec<WorktreeEntry>, declarations: Vec<RenameDeclaration>) -> WorktreeStatus {
    let count = |kind: &str| entries.iter().filter(|e| e.kind == kind).count() as u64;
    WorktreeStatus {
        refused_declarations: None,
        reff: "heads/main".into(),
        clean: entries.is_empty(),
        tracked: 2,
        unchanged: 1,
        missing: count("missing"),
        modified: count("modified"),
        untracked: count("untracked"),
        unsupported: 0,
        refused: Some(0),
        entries,
        queued_elsewhere: None,
        declarations,
        skipped: Vec::new(),
    }
}

fn state_of(view: &ChangesView) -> Vec<DeclarationState> {
    view.declared_renames
        .iter()
        .map(|d| d.state.clone())
        .collect()
}

fn marks(view: &ChangesView) -> Vec<(String, Option<RenameHalf>)> {
    view.entries
        .iter()
        .map(|e| (e.path.clone(), e.rename.clone()))
        .collect()
}

#[test]
fn rows_a_b_and_c_are_paired_and_mark_both_halves_only() {
    let a = || vec![listed("missing", "a.txt"), listed("untracked", "b.txt")];
    let mut b = a();
    b.push(listed("modified", "keep.txt"));
    // Row C's report is identical to row A's (F3): prikk does not report the edit after the move.
    for (row, entries) in [("A", a()), ("B", b), ("C", a())] {
        let view = from_status(report(entries, vec![declared("a.txt", "b.txt")]));
        assert_eq!(state_of(&view), [DeclarationState::Paired], "row {row}");
        assert_eq!(view.renames, 1, "row {row}");
        let marks = marks(&view);
        assert_eq!(
            marks[0],
            (
                "a.txt".to_string(),
                Some(RenameHalf::Source {
                    new_path: "b.txt".into()
                })
            ),
            "row {row}"
        );
        assert_eq!(
            marks[1],
            (
                "b.txt".to_string(),
                Some(RenameHalf::Destination {
                    old_path: "a.txt".into()
                })
            ),
            "row {row}"
        );
        assert!(marks[2..].iter().all(|(_, m)| m.is_none()), "row {row}");
    }
}

#[test]
fn rows_1_and_3_are_destination_absent_and_mark_nothing() {
    let row_1 = report(
        vec![listed("missing", "a.txt")],
        vec![declared("a.txt", "b.txt")],
    );
    let row_3 = report(
        vec![listed("missing", "a.txt"), listed("untracked", "c.txt")],
        vec![declared("a.txt", "b.txt")],
    );
    // Also measured: the destination replaced by a directory, so prikk lists only a file inside it.
    let directory = report(
        vec![
            listed("missing", "a.txt"),
            listed("untracked", "b.txt/q.txt"),
        ],
        vec![declared("a.txt", "b.txt")],
    );
    for (row, status) in [("1", row_1), ("3", row_3), ("directory", directory)] {
        let view = from_status(status);
        assert_eq!(
            state_of(&view),
            [DeclarationState::DestinationAbsent],
            "row {row}"
        );
        assert_eq!(view.renames, 0, "row {row}");
        assert!(marks(&view).iter().all(|(_, m)| m.is_none()), "row {row}");
    }
}

#[test]
fn rows_2_and_5_are_source_present_again_and_row_5_proves_the_order() {
    let row_2 = from_status(report(
        vec![listed("untracked", "b.txt")],
        vec![declared("a.txt", "b.txt")],
    ));
    assert_eq!(
        state_of(&row_2),
        [DeclarationState::SourcePresent {
            destination_listed: true
        }]
    );
    assert!(marks(&row_2).iter().all(|(_, m)| m.is_none()));

    // Row 5 lists no entries at all, and prikk reports it clean. Checking the destination first would call
    // it "destination absent".
    let row_5 = from_status(report(Vec::new(), vec![declared("a.txt", "b.txt")]));
    assert!(row_5.clean);
    assert_eq!(
        state_of(&row_5),
        [DeclarationState::SourcePresent {
            destination_listed: false
        }]
    );
    assert_eq!(row_5.renames, 0);

    // Measured too: the source recreated with different content lists as `modified`, not `missing`.
    let modified_source = from_status(report(
        vec![listed("modified", "a.txt"), listed("untracked", "b.txt")],
        vec![declared("a.txt", "b.txt")],
    ));
    assert_eq!(
        state_of(&modified_source),
        [DeclarationState::SourcePresent {
            destination_listed: true
        }]
    );
}

#[test]
fn an_unrelated_change_and_two_renames_are_classified_independently() {
    let view = from_status(report(
        vec![
            listed("missing", "a.txt"),
            listed("untracked", "b.txt"),
            listed("untracked", "k2.txt"),
            listed("missing", "keep.txt"),
        ],
        vec![declared("a.txt", "b.txt"), declared("keep.txt", "k2.txt")],
    ));
    assert_eq!(
        state_of(&view),
        [DeclarationState::Paired, DeclarationState::Paired]
    );
    assert_eq!(view.renames, 2);

    let unrelated = from_status(report(
        vec![
            listed("missing", "a.txt"),
            listed("untracked", "b.txt"),
            listed("missing", "keep.txt"),
        ],
        vec![declared("a.txt", "b.txt")],
    ));
    assert_eq!(unrelated.renames, 1);
    assert_eq!(marks(&unrelated)[2], ("keep.txt".to_string(), None));
}

#[test]
fn the_analysis_is_equal_for_equal_reports() {
    // RFC 030's re-read at Enter compares views: the analysis must not make equal reports unequal.
    let status = || {
        report(
            vec![listed("missing", "a.txt"), listed("untracked", "b.txt")],
            vec![declared("a.txt", "b.txt")],
        )
    };
    assert_eq!(from_status(status()), from_status(status()));
}

#[test]
fn every_rename_sentence_is_byte_exact() {
    assert_eq!(
        crate::flatten(
            &RenameHalf::Source {
                new_path: "b.txt".into()
            }
            .annotation()
        ),
        "· declared rename → b.txt"
    );
    assert_eq!(
        crate::flatten(
            &RenameHalf::Destination {
                old_path: "a.txt".into()
            }
            .annotation()
        ),
        "· declared rename ← a.txt"
    );
    assert_eq!(
        RENAME_CONTENT_NOTE,
        "a declared rename is authored as a rename; prikk does not report whether its content also changed"
    );
    let notice = |state| {
        DeclaredRename {
            resolution: None,
            refusal: None,
            content_changed: None,
            mode_changed: None,
            old_path: "a.txt".into(),
            new_path: "b.txt".into(),
            state,
        }
        .notice()
    };
    assert_eq!(notice(DeclarationState::Paired), None);
    assert_eq!(
        notice(DeclarationState::DestinationAbsent).as_deref(),
        Some(
            "declared rename a.txt → b.txt: prikk's report does not list b.txt, so prikk will not author it as a rename"
        )
    );
    // Row 2: both copies present — no way out offered.
    assert_eq!(
        notice(DeclarationState::SourcePresent {
            destination_listed: true
        })
        .as_deref(),
        Some(
            "declared rename a.txt → b.txt: a.txt is present again, and prikk refuses to commit until the declaration is resolved"
        )
    );
    // Row 5: the destination gone — prikk mv drops it, as measured at 0.42.0 (A3).
    assert_eq!(
        notice(DeclarationState::SourcePresent {
            destination_listed: false
        })
        .as_deref(),
        Some(
            "declared rename a.txt → b.txt: a.txt is present again, and prikk refuses to commit until the declaration is resolved; in a terminal, prikk mv b.txt a.txt drops it"
        )
    );
}

fn ref_named(name: &str, closed: bool, received: bool) -> stikk_prikk::RefEntry {
    stikk_prikk::RefEntry {
        name: name.into(),
        id: "x".into(),
        closed,
        received,
    }
}

#[test]
fn publication_is_refs_membership_then_the_queue_for_this_ref() {
    let published = [ref_named("heads/main", false, false)];
    assert_eq!(
        RefHistory::from_facts("heads/main", &published, 3, Some("heads/main")),
        RefHistory::Published
    );
    // Closed and received refs are published history too.
    for entry in [
        ref_named("heads/old", true, false),
        ref_named("heads/in", false, true),
    ] {
        let name = entry.name.clone();
        assert_eq!(
            RefHistory::from_facts(&name, &[entry], 0, None),
            RefHistory::Published
        );
    }
    let unpublished = |n, target| RefHistory::from_facts("heads/main", &[], n, target);
    assert_eq!(
        unpublished(0, None),
        RefHistory::Unpublished(UnpublishedQueue::Empty)
    );
    assert_eq!(
        unpublished(2, Some("heads/main")),
        RefHistory::Unpublished(UnpublishedQueue::ForThisRef(2))
    );
    assert_eq!(
        unpublished(1, Some("heads/other")),
        RefHistory::Unpublished(UnpublishedQueue::NotThisRef)
    );
    assert_eq!(
        unpublished(4, None),
        RefHistory::Unpublished(UnpublishedQueue::NotThisRef)
    );
}

#[test]
fn every_no_published_history_sentence_is_byte_exact() {
    let h = |q| RefHistory::Unpublished(q);
    let r = "heads/main";
    assert_eq!(RefHistory::Published.changes_headline(r, false), None);
    assert_eq!(RefHistory::Published.card_line(r), None);
    assert_eq!(
        h(UnpublishedQueue::Empty)
            .changes_headline(r, false)
            .as_deref(),
        Some(
            "heads/main has no published history — every file is listed as untracked, and a commit would be its first"
        )
    );
    assert_eq!(
        h(UnpublishedQueue::Empty)
            .changes_headline(r, true)
            .as_deref(),
        Some("heads/main has no published history, and nothing in the worktree to commit")
    );
    assert_eq!(
        h(UnpublishedQueue::ForThisRef(2))
            .changes_headline(r, false)
            .as_deref(),
        Some(
            "heads/main has no published history yet — its 2 queued patch(es) are the baseline here, and nothing is sealed"
        )
    );
    assert_eq!(
        h(UnpublishedQueue::ForThisRef(2))
            .changes_headline(r, true)
            .as_deref(),
        Some(
            "heads/main has no published history yet — nothing in the worktree beyond its 2 queued patch(es), and nothing is sealed"
        )
    );
    for clean in [false, true] {
        assert_eq!(
            h(UnpublishedQueue::NotThisRef)
                .changes_headline(r, clean)
                .as_deref(),
            Some("heads/main has no published history")
        );
    }
    assert_eq!(
        h(UnpublishedQueue::Empty).card_line(r).as_deref(),
        Some("heads/main has no published history: this would be its first commit")
    );
    assert_eq!(
        h(UnpublishedQueue::ForThisRef(2)).card_line(r).as_deref(),
        Some(
            "heads/main has no published history: this adds to its 2 queued patch(es), and nothing is sealed until the queue is sealed"
        )
    );
    assert_eq!(
        h(UnpublishedQueue::NotThisRef).card_line(r).as_deref(),
        Some("heads/main has no published history")
    );
}

#[test]
fn the_changes_operation_reads_publication_beside_the_view_and_never_guesses() {
    let repo = Path::new("/repo");
    // NullBackend's default refs publish heads/main.
    let read = changes_view(&NullBackend::supported(), repo, "heads/main").expect("reads");
    assert_eq!(read.history, RefHistory::Published);

    let unpublished = NullBackend::supported().with_refs(Vec::new());
    let read = changes_view(&unpublished, repo, "heads/main").expect("reads");
    assert_eq!(
        read.history,
        RefHistory::Unpublished(UnpublishedQueue::Empty)
    );

    let refs_fail = NullBackend::supported().with_refs_refusal("branch list failed");
    assert!(changes_view(&refs_fail, repo, "heads/main").is_err());
    let orientation_fail = NullBackend::supported()
        .with_refs(Vec::new())
        .with_orientation_refusal("status failed");
    assert!(changes_view(&orientation_fail, repo, "heads/main").is_err());
}

/// **prikk 0.38.0's prose drives the same analysis** (handoff §8 test 2). The report is
/// `stikk-prikk`'s `WORKTREE_RENAME_0_38_FIXTURE`, captured from the real 0.38.0 binary, copied here
/// verbatim and printed by a stand-in prikk so the seam's own prose reader parses it.
#[cfg(unix)]
#[test]
fn prikk_0_38_prose_declarations_analyse_as_paired() {
    use std::os::unix::fs::PermissionsExt;

    const WORKTREE_RENAME_0_38_FIXTURE: &str = "\
worktree-status repository: /tmp/repo/.prikk
ref: heads/main
tracked files: 1
unchanged files: 0
missing files: 1
modified files: 0
untracked files: 1
unsupported paths: 0
worktree: changed against baseline
  missing modified draft.txt — tracked file is absent from the worktree
  untracked renamed.txt — worktree file is not in the baseline
live rename declarations: 1
  modified draft.txt -> renamed.txt
note: each declaration above is authored into the next `prikk commit` as a RenamePath -- run `prikk mv` again to change it, or move the destination back to the source to clear it
note: use `prikk commit -m <message>` to author node-addressed worktree changes; text nodes use deterministic arbitrary-span EditText
";
    let dir = std::env::temp_dir().join(format!("stikk-core-rename-0-38-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    std::fs::write(dir.join("report.txt"), WORKTREE_RENAME_0_38_FIXTURE).expect("write report");
    let script = dir.join("fake-prikk.sh");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\ncase \"$1\" in\n--version) printf 'prikk 0.38.0\\n' ;;\nworktree-status) cat '{}'; exit 1 ;;\nesac\n",
            dir.join("report.txt").display()
        ),
    )
    .expect("write fake prikk");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("chmod");

    let backend = stikk_prikk::CliBackend::with_program(&script);
    // **Started through the retry** (RFC 070 Handoff B §1.2). This is the test that failed once in
    // CI with `ETXTBSY`, which is why the helper exists.
    let status = crate::test_support::started(|| backend.worktree_status(&dir, "heads/main"))
        .expect("0.38 prose parses");
    let _ = std::fs::remove_dir_all(&dir);
    let view = from_status(status);

    assert_eq!(state_of(&view), [DeclarationState::Paired], "{view:?}");
    assert_eq!(view.renames, 1);
    assert_eq!(
        view.entries[0].rename,
        Some(RenameHalf::Source {
            new_path: "renamed.txt".into()
        })
    );
    assert_eq!(
        view.entries[1].rename,
        Some(RenameHalf::Destination {
            old_path: "modified draft.txt".into()
        })
    );
}

/// RFC 032 amendment A7: the content sentence promises an outcome, so it is withheld while prikk reports that
/// `commit` would refuse something — a paired rename whose destination is the refused entry is the measured case.
#[test]
fn the_content_sentence_is_withheld_while_prikk_reports_a_refusal() {
    let paired = |refused| {
        let mut status = report(
            vec![listed("missing", "a.txt"), listed("untracked", "b.txt")],
            vec![declared("a.txt", "b.txt")],
        );
        status.refused = refused;
        from_status(status)
    };
    let refused = paired(Some(1));
    assert_eq!(refused.content_note(), None);
    // The declaration and both halves are prikk's own report, and stay.
    assert_eq!(refused.renames, 1);
    assert_eq!(state_of(&refused), [DeclarationState::Paired]);
    assert!(refused.entries.iter().all(|e| e.rename.is_some()));

    // Nothing refused, and — below prikk 0.39 — a verdict that is unreported, never a zero (`C-T2c′`).
    assert_eq!(paired(Some(0)).content_note(), Some(RENAME_CONTENT_NOTE));
    assert_eq!(paired(None).content_note(), Some(RENAME_CONTENT_NOTE));

    // Nothing paired, nothing to say.
    let unpaired = from_status(report(
        vec![listed("missing", "a.txt")],
        vec![declared("a.txt", "b.txt")],
    ));
    assert_eq!(unpaired.content_note(), None);
}

// ---------------------------------------------------------------------------------------------
// RFC 034 decision 4: at prikk ≥ 0.44 the declaration analysis is prikk's own resolution, not stikk's
// inference. Every state below is shaped exactly like a row measured at 0.44.0 and 0.46.0.
// ---------------------------------------------------------------------------------------------

/// A declaration carrying prikk's verdict, as the reader fills it inside the band.
fn resolved(
    old: &str,
    new: &str,
    resolution: DeclarationResolution,
    content: Option<bool>,
    mode: Option<bool>,
) -> RenameDeclaration {
    RenameDeclaration {
        old_path: old.into(),
        new_path: new.into(),
        resolution: Some(resolution),
        refusal: None,
        content_changed: content,
        mode_changed: mode,
    }
}

#[test]
fn prikks_resolution_replaces_the_inference_and_says_why() {
    // The report is identical in every case below — one `missing a.txt`, no destination listed — and
    // stikk's own inference could only ever say "the report does not list b.txt". prikk's verdict knows
    // which of three things is true, and the sentences say so.
    let entries = || vec![listed("missing", "a.txt")];
    let cases = [
        (
            DeclarationResolution::Deletion,
            Some(
                "declared rename a.txt → b.txt: b.txt is not a file in the worktree, so prikk will record a deletion, not a rename",
            ),
        ),
        (
            DeclarationResolution::DeletionIgnored,
            Some(
                "declared rename a.txt → b.txt: b.txt is ignored, so prikk will record a deletion, not a rename",
            ),
        ),
        (
            DeclarationResolution::NeverTracked,
            Some(
                "declared rename a.txt → b.txt: a.txt was never tracked, so prikk will create b.txt and drop the declaration",
            ),
        ),
        // A refused declaration gets no sentence of stikk's own: prikk's refusal is shown, and commit
        // is prevented (RFC 034 §5).
        (DeclarationResolution::Refused, None),
        // A rename needs no explaining; §4's content words say what else it carries.
        (DeclarationResolution::Rename, None),
    ];
    for (resolution, expected) in cases {
        let view = from_status(report(
            entries(),
            vec![resolved("a.txt", "b.txt", resolution.clone(), None, None)],
        ));
        assert_eq!(
            view.declared_renames[0].notice().as_deref(),
            expected,
            "{resolution:?}"
        );
        assert_eq!(
            view.renames,
            u64::from(resolution == DeclarationResolution::Rename),
            "only prikk's `rename` counts: {resolution:?}"
        );
    }
}

#[test]
fn an_unmodelled_resolution_says_prikks_word_and_claims_no_outcome() {
    let view = from_status(report(
        vec![listed("missing", "a.txt")],
        vec![resolved(
            "a.txt",
            "b.txt",
            DeclarationResolution::Other("teleport".into()),
            None,
            None,
        )],
    ));
    let notice = view.declared_renames[0].notice().expect("a sentence");
    assert!(notice.contains("teleport"), "prikk's word: {notice}");
    assert!(
        !notice.contains("rename, not") && !notice.contains("will record"),
        "no outcome is claimed: {notice}"
    );
    assert_eq!(view.renames, 0);
}

#[test]
fn a_resolved_rename_marks_the_rows_the_report_lists_and_invents_no_other() {
    // RFC 034 §3: prikk resolves a rename, and the report lists only the source. The row that exists is
    // annotated; the other is **not** invented.
    let view = from_status(report(
        vec![listed("missing", "a.txt")],
        vec![resolved(
            "a.txt",
            "b.txt",
            DeclarationResolution::Rename,
            Some(false),
            Some(false),
        )],
    ));
    assert_eq!(view.renames, 1, "prikk's word decides, not the pairing");
    assert_eq!(
        view.entries[0].rename,
        Some(RenameHalf::Source {
            new_path: "b.txt".into()
        })
    );
    assert_eq!(view.entries.len(), 1, "no row was invented");
}

#[test]
fn content_and_mode_are_said_only_where_prikk_reports_them() {
    let sentence = |content, mode| {
        from_status(report(
            vec![listed("missing", "a.txt"), listed("untracked", "b.txt")],
            vec![resolved(
                "a.txt",
                "b.txt",
                DeclarationResolution::Rename,
                content,
                mode,
            )],
        ))
        .declared_renames[0]
            .content_sentence()
    };
    assert_eq!(sentence(Some(false), Some(false)), None, "silence is true");
    assert_eq!(
        sentence(Some(true), Some(false)).as_deref(),
        Some("declared rename a.txt → b.txt: its content changed too")
    );
    assert_eq!(
        sentence(Some(false), Some(true)).as_deref(),
        Some("declared rename a.txt → b.txt: its mode changed too")
    );
    assert_eq!(
        sentence(Some(true), Some(true)).as_deref(),
        Some("declared rename a.txt → b.txt: its content and mode changed too")
    );
    // A destination that is not a regular file: prikk reports `null`, and **unknown is not
    // "unchanged"** (`C-T2c′`) — so stikk says nothing about either.
    assert_eq!(sentence(None, None), None);
}

#[test]
fn the_content_note_retires_inside_the_band_and_stays_below_it() {
    let pair = |declaration| {
        from_status(report(
            vec![listed("missing", "a.txt"), listed("untracked", "b.txt")],
            vec![declaration],
        ))
    };
    // Below 0.44 prikk says nothing about content, and stikk says so — RFC 032 F3's sentence.
    let below = pair(declared("a.txt", "b.txt"));
    assert_eq!(below.renames, 1);
    assert_eq!(below.content_note(), Some(RENAME_CONTENT_NOTE));
    // Inside the band that sentence is false: prikk reports exactly what it claims prikk does not.
    let inside = pair(resolved(
        "a.txt",
        "b.txt",
        DeclarationResolution::Rename,
        Some(false),
        Some(false),
    ));
    assert_eq!(inside.renames, 1);
    assert_eq!(inside.content_note(), None);
}

/// **RFC 032's *published* test is unchanged by RFC 037, with the field present** (Handoff B §4).
///
/// This is the regression the whole shape of decision 3 exists to prevent: prikk now names the
/// current branch before its first seal, and if that name had become a `RefEntry`, Changes would
/// call a branch with no published history *published* and drop the sentence a fresh repository
/// most needs (F4). The field is reported here, and the answer is the one it was before.
#[test]
fn rfc032s_published_test_is_unchanged_when_prikk_names_the_unpublished_branch() {
    let backend = NullBackend::supported()
        .with_version(0, 51, 0)
        .with_refs(Vec::new())
        .with_tags(Vec::new())
        .with_unpublished_current(stikk_prikk::UnpublishedBranch::Branch("heads/main".into()));

    let history = super::ref_history(&backend, std::path::Path::new("/r"), "heads/main")
        .expect("the published test still reads");
    assert!(
        matches!(history, RefHistory::Unpublished(_)),
        "a branch prikk names as unpublished is not published: {history:?}"
    );
    assert!(
        history
            .changes_headline("heads/main", false)
            .is_some_and(|line| line.contains("no published history")),
        "and Changes still says so"
    );
}

// ---------------------------------------------------------------------------------------------
// Whether renames are reported (Handoff C §3, A6)
// ---------------------------------------------------------------------------------------------

/// **The band decides, not the data.** At or above prikk 0.38 the count is a fact, whatever it is;
/// below it there is no count to report.
#[test]
fn the_renames_claim_bands_on_prikks_version() {
    let view = from_status(report(Vec::new(), Vec::new()));
    assert_eq!(view.renames, 0);
    assert_eq!(
        view.renames_claim(RENAMES_FROM_MINOR),
        RenamesClaim::Reported(0),
        "at the floor the count is a fact: prikk reports renames and found none"
    );
    assert_eq!(
        view.renames_claim(RENAMES_FROM_MINOR - 1),
        RenamesClaim::NotReported,
        "one minor below it, no count is a fact"
    );
    assert_eq!(view.renames_claim(99), RenamesClaim::Reported(0));
}

/// A paired rename is counted, and the claim carries the number rather than a yes.
#[test]
fn the_renames_claim_carries_the_paired_count() {
    let view = from_status(report(Vec::new(), vec![declared("a.txt", "b.txt")]));
    assert_eq!(
        view.renames_claim(RENAMES_FROM_MINOR),
        RenamesClaim::Reported(view.renames)
    );
}

/// **`renames 0` and silence are different facts**, which is the drift A6 removes: no report can
/// tell the two apart, so a front end reading the data alone cannot choose between them.
#[test]
fn a_zero_count_and_no_count_are_different_claims() {
    let view = from_status(report(Vec::new(), Vec::new()));
    assert_ne!(
        view.renames_claim(RENAMES_FROM_MINOR),
        view.renames_claim(RENAMES_FROM_MINOR - 1),
        "the same report makes two different claims on two prikk versions"
    );
}

// ---------------------------------------------------------------------------------------------
// Whose warning is above, and what the filter may claim (Handoff C §3, A2 and B7)
// ---------------------------------------------------------------------------------------------

/// **prikk's sentence and stikk's clauses are two voices**, and which one is above is the same
/// question on both lines that read it.
#[test]
fn a_queued_elsewhere_report_has_a_voice() {
    assert_eq!(
        warning_voice(&QueuedElsewhere::Note("warning: …".to_string())),
        WarningVoice::Prikks
    );
    assert_eq!(
        warning_voice(&QueuedElsewhere::Ref("heads/other".to_string())),
        WarningVoice::Stikks
    );
}

/// **With no warning above, the plain claim holds.**
#[test]
fn the_filter_claims_a_commit_captures_them_where_nothing_warns() {
    let view = from_status(report(Vec::new(), Vec::new()));
    assert!(view.queued_elsewhere.is_none());
    assert_eq!(
        view.hidden_untracked_claim(),
        HiddenUntracked::ACommitCapturesThem
    );
}

/// **With a warning above, the claim is replaced — and it names which warning.**
///
/// A reader told to read *the* warning, on a screen that can carry either voice, has to work out
/// which; that is the part the window used to leave out.
#[test]
fn the_filter_points_at_the_warning_it_means() {
    for (elsewhere, voice) in [
        (
            QueuedElsewhere::Note("warning: …".to_string()),
            WarningVoice::Prikks,
        ),
        (
            QueuedElsewhere::Ref("heads/other".to_string()),
            WarningVoice::Stikks,
        ),
    ] {
        let mut view = from_status(report(Vec::new(), Vec::new()));
        view.queued_elsewhere = Some(elsewhere.clone());
        assert_eq!(
            view.hidden_untracked_claim(),
            HiddenUntracked::ReadTheWarning(voice),
            "{elsewhere:?} points at its own warning"
        );
    }
}

/// **The three claims are three**, which is what a front end with two wordings could not say.
#[test]
fn the_filter_makes_three_claims_not_two() {
    let mut view = from_status(report(Vec::new(), Vec::new()));
    let plain = view.hidden_untracked_claim();
    view.queued_elsewhere = Some(QueuedElsewhere::Note("warning: …".to_string()));
    let prikks = view.hidden_untracked_claim();
    view.queued_elsewhere = Some(QueuedElsewhere::Ref("heads/other".to_string()));
    let stikks = view.hidden_untracked_claim();
    assert_ne!(plain, prikks);
    assert_ne!(prikks, stikks);
    assert_ne!(plain, stikks);
}

// ---------------------------------------------------------------------------------------------
// What an empty Changes screen means (Handoff C §3, B6)
// ---------------------------------------------------------------------------------------------

/// One untracked entry, which the display filter is the only thing that hides.
fn untracked_entry() -> WorktreeEntry {
    WorktreeEntry {
        kind: "untracked".into(),
        path: "notes.txt".into(),
        note: "worktree file is not in the baseline".into(),
        authoring: Authoring::Unreported,
    }
}

/// **With rows on screen there is nothing to say instead of them.**
#[test]
fn a_screen_with_rows_claims_nothing_about_being_empty() {
    let view = from_status(report(vec![untracked_entry()], Vec::new()));
    assert_eq!(view.nothing_listed(1), None);
}

/// **prikk listed nothing and called the worktree clean**: it matches the baseline.
#[test]
fn an_empty_clean_report_claims_the_worktree_matches() {
    let mut view = from_status(report(Vec::new(), Vec::new()));
    view.clean = true;
    assert_eq!(
        view.nothing_listed(0),
        Some(NothingListed::TheWorktreeMatchesTheBaseline)
    );
}

/// **A filter hiding every row is not a clean worktree** — the claim this told apart.
#[test]
fn a_filtered_list_claims_the_filter_and_not_the_worktree() {
    let mut view = from_status(report(vec![untracked_entry()], Vec::new()));
    view.clean = false;
    assert_eq!(
        view.nothing_listed(0),
        Some(NothingListed::EveryRowIsHidden),
        "the rows exist and none is shown, so it is the filter and not the worktree"
    );
    assert_ne!(
        view.nothing_listed(0),
        Some(NothingListed::TheWorktreeMatchesTheBaseline)
    );
}

/// **prikk listed nothing and did not call the worktree clean**: stikk says only what it can.
#[test]
fn an_empty_report_that_is_not_clean_claims_only_that_nothing_was_listed() {
    let mut view = from_status(report(Vec::new(), Vec::new()));
    view.clean = false;
    assert_eq!(
        view.nothing_listed(0),
        Some(NothingListed::NothingWasListed)
    );
}

// ---------------------------------------------------------------------------------------------
// The headline, and whether a verdict was reported (Handoff C §3, A4 and A5)
// ---------------------------------------------------------------------------------------------

/// **Core's own sentence comes first**: a ref with no published history has no baseline to be
/// clean against, so neither of the other two claims is true of it.
#[test]
fn an_unpublished_ref_takes_cores_own_headline() {
    let mut view = from_status(report(Vec::new(), Vec::new()));
    view.clean = true;
    let unpublished = RefHistory::Unpublished(UnpublishedQueue::Empty);
    let Headline::NoPublishedHistory(sentence) = view.headline(&unpublished, "heads/new") else {
        panic!("an unpublished ref takes core's sentence");
    };
    assert!(
        sentence.contains("heads/new"),
        "with the ref's rendered name inside it: {sentence}"
    );
}

/// **Clean and the count are the other two**, and the count is the listed rows' own length.
#[test]
fn a_published_ref_is_clean_or_counted() {
    let mut view = from_status(report(Vec::new(), Vec::new()));
    view.clean = true;
    assert_eq!(
        view.headline(&RefHistory::Published, "heads/main"),
        Headline::Clean
    );

    let view = from_status(report(vec![untracked_entry()], Vec::new()));
    assert_eq!(
        view.headline(&RefHistory::Published, "heads/main"),
        Headline::Changes(1),
        "the count is the list's own length, so it matches the rows below it"
    );
}

/// **`None` is not `Some(0)`** (`C-T2c′`): a prikk that reports no verdict is not a prikk that
/// found nothing to refuse — and on a clean worktree there is nothing to say either way.
#[test]
fn whether_a_refusal_verdict_was_reported_is_three_facts() {
    let mut view = from_status(report(vec![untracked_entry()], Vec::new()));
    view.refused = Some(2);
    assert_eq!(view.refused_claim(), RefusedCount::Reported(2));
    view.refused = Some(0);
    assert_eq!(
        view.refused_claim(),
        RefusedCount::Reported(0),
        "a verdict of none is a verdict"
    );
    view.refused = None;
    view.clean = false;
    assert_eq!(view.refused_claim(), RefusedCount::NotReported);
    view.clean = true;
    assert_eq!(
        view.refused_claim(),
        RefusedCount::NothingToRefuse,
        "on a clean worktree the absence is not worth saying"
    );
}

// ======================================================= RFC 082: what a commit records

/// A worktree report with exactly these entries, as prikk lists them: `(kind, path)`.
fn status_of(entries: &[(&str, &str)]) -> WorktreeStatus {
    WorktreeStatus {
        entries: entries
            .iter()
            .map(|(kind, path)| WorktreeEntry {
                kind: (*kind).into(),
                path: (*path).into(),
                note: "prikk's own detail".into(),
                authoring: Authoring::Authored,
            })
            .collect(),
        ..dirty_status()
    }
}

/// What a commit records for one report, read through the view core actually builds.
fn records_of(status: WorktreeStatus) -> crate::confirm::RecordedChanges {
    let view = changes_view(
        &NullBackend::supported().with_worktree_status(status),
        Path::new("/repo"),
        "heads/main",
    )
    .expect("the fixture reads")
    .view;
    what_a_commit_records(&view)
}

/// **Every kind prikk reports, mapped to the word stikk says** (RFC 082 decision 1).
///
/// One table, so a kind prikk adds is a row with no answer rather than a silent omission -- and
/// `what_a_commit_records` has no `_` arm, so the compiler asks the same question.
#[test]
fn every_kind_prikk_reports_has_its_recorded_word() {
    let cases: [(&str, &str, &str); 5] = [
        ("untracked", "added.txt", "new added.txt"),
        ("modified", "keep.txt", "changed keep.txt"),
        ("missing", "gone.txt", "deleted gone.txt"),
        // Held back under a label of its own rather than said as a change.
        ("unsupported-path", "odd\\name.txt", ""),
        // A kind stikk has never seen from a real prikk.
        ("typechange", "link", ""),
    ];
    for (kind, path, expected) in cases {
        let records = records_of(status_of(&[(kind, path)]));
        if expected.is_empty() {
            assert!(
                records.changes.is_empty(),
                "{kind}: not said as a change: {records:?}"
            );
            let held: Vec<&str> = records
                .not_recorded
                .iter()
                .chain(records.unmeasured.iter())
                .map(|held| held.path.as_str())
                .collect();
            assert_eq!(
                held,
                vec![path],
                "{kind}: held back under a label: {records:?}"
            );
        } else {
            assert_eq!(
                records.changes.iter().map(row_of).collect::<Vec<_>>(),
                vec![expected.to_string()],
                "{kind}"
            );
            assert!(
                records.not_recorded.is_empty() && records.unmeasured.is_empty(),
                "{kind}: nothing held back: {records:?}"
            );
        }
    }
}

/// One row as the front ends word it, for the assertions above.
fn row_of(change: &crate::confirm::RecordedChange) -> String {
    use crate::confirm::RecordedChange as R;
    match change {
        R::New(path) => format!("new {path}"),
        R::Changed(path) => format!("changed {path}"),
        R::Deleted(path) => format!("deleted {path}"),
        // The row's own words, as both front ends draw them (review §2.2).
        R::Renamed { from, to, also } => {
            use crate::confirm::RenameAlso;
            let moved = format!("renamed {from} → {to}");
            match also {
                RenameAlso::Nothing => moved,
                RenameAlso::Content => format!("{moved} — its content changed too"),
                RenameAlso::Mode => format!("{moved} — its mode changed too"),
                RenameAlso::ContentAndMode => {
                    format!("{moved} — its content and mode changed too")
                }
            }
        }
    }
}

/// **A declared rename is one row** (RFC 082 decision 2), though prikk lists two entries for it.
///
/// **This is the case the counts got wrong**, and the reason the card changed: the old card said
/// *"1 rename, 1 missing, 1 untracked"* for a single `prikk mv`, which is one operation counted
/// three times. Measured against prikk 0.64 and 0.65 in
/// `rfc082_what_a_commit_records_for_every_state`: one `rename-path` is recorded.
#[test]
fn a_declared_rename_is_one_recorded_row() {
    let mut status = status_of(&[("missing", "old.txt"), ("untracked", "new.txt")]);
    status.declarations = vec![stikk_prikk::RenameDeclaration {
        resolution: None,
        refusal: None,
        content_changed: None,
        mode_changed: None,
        old_path: "old.txt".into(),
        new_path: "new.txt".into(),
    }];
    let records = records_of(status);
    assert_eq!(
        records.changes.iter().map(row_of).collect::<Vec<_>>(),
        vec!["renamed old.txt → new.txt".to_string()],
        "one declaration, one row: {records:?}"
    );
}

/// **The run that fails it**: the same two entries with no declaration between them.
///
/// Without this, a mapping that simply dropped every `missing` whose path had a partner -- or one
/// that drew a rename for any pair -- would pass the test above. Here prikk declared nothing, so
/// the two entries are two changes, and that is what the card must say.
#[test]
fn two_entries_prikk_did_not_declare_are_two_rows() {
    let records = records_of(status_of(&[
        ("missing", "old.txt"),
        ("untracked", "new.txt"),
    ]));
    assert_eq!(
        records.changes.iter().map(row_of).collect::<Vec<_>>(),
        vec!["deleted old.txt".to_string(), "new new.txt".to_string()],
        "no declaration, no rename: {records:?}"
    );
}

/// **A rename whose destination prikk lists first is still one row** (decision 2).
///
/// **The run that failed.** The suite's two-rename case drew three rows at 0.64 and at 0.65:
/// prikk reported `a.txt` (missing), `b.txt` (untracked), `k2.txt` (untracked), `keep.txt`
/// (missing) -- so the second rename's **destination came before its source**, and a mapping that
/// asked "have I drawn this rename already?" had not drawn it yet when it reached `k2.txt` and
/// drew it again at `keep.txt`. The order above is prikk's own, copied from that failure.
/// `a_declared_rename_is_one_recorded_row` cannot catch it: there the source is listed first.
#[test]
fn a_renames_destination_listed_first_is_still_one_row() {
    let mut status = status_of(&[
        ("missing", "a.txt"),
        ("untracked", "b.txt"),
        ("untracked", "k2.txt"),
        ("missing", "keep.txt"),
    ]);
    status.declarations = ["a.txt:b.txt", "keep.txt:k2.txt"]
        .iter()
        .map(|pair| {
            let (old, new) = pair.split_once(':').expect("the fixture names both halves");
            stikk_prikk::RenameDeclaration {
                resolution: Some(stikk_prikk::DeclarationResolution::Rename),
                refusal: None,
                content_changed: Some(false),
                mode_changed: Some(false),
                old_path: old.into(),
                new_path: new.into(),
            }
        })
        .collect();
    let records = records_of(status);
    assert_eq!(
        records.changes.iter().map(row_of).collect::<Vec<_>>(),
        vec![
            "renamed a.txt → b.txt".to_string(),
            "renamed keep.txt → k2.txt".to_string(),
        ],
        "two declarations, two rows, each where its source was listed: {records:?}"
    );
}

/// **What prikk says a rename also does, on the rename's row** (RFC 082 decision 2, as the
/// review §2.2 reads it: *"stays beside it"* means beside the row).
///
/// One case per [`crate::confirm::RenameAlso`], from the two fields prikk reports, **including
/// the two that must say nothing**: `content_changed: Some(false)` is prikk saying unchanged and
/// `None` is prikk saying nothing, and a row may claim neither (`C-T2c′`).
///
/// **The run that fails it** is `fails-without.sh`'s §2.2 case: the sentence put back in the
/// card's notices, where it was a *Warning* two removes from its row.
#[test]
fn what_a_rename_also_does_is_said_on_its_row() {
    let cases: [(Option<bool>, Option<bool>, &str); 5] = [
        (
            Some(true),
            Some(false),
            "renamed a.txt → b.txt — its content changed too",
        ),
        (
            Some(false),
            Some(true),
            "renamed a.txt → b.txt — its mode changed too",
        ),
        (
            Some(true),
            Some(true),
            "renamed a.txt → b.txt — its content and mode changed too",
        ),
        // prikk says unchanged ...
        (Some(false), Some(false), "renamed a.txt → b.txt"),
        // ... and prikk says nothing: both are silence, and neither is "unchanged" in words.
        (None, None, "renamed a.txt → b.txt"),
    ];
    for (content_changed, mode_changed, expected) in cases {
        let mut status = status_of(&[("missing", "a.txt"), ("untracked", "b.txt")]);
        status.declarations = vec![stikk_prikk::RenameDeclaration {
            resolution: Some(stikk_prikk::DeclarationResolution::Rename),
            refusal: None,
            content_changed,
            mode_changed,
            old_path: "a.txt".into(),
            new_path: "b.txt".into(),
        }];
        let records = records_of(status);
        assert_eq!(
            records.changes.iter().map(row_of).collect::<Vec<_>>(),
            vec![expected.to_string()],
            "content_changed={content_changed:?} mode_changed={mode_changed:?}"
        );
    }
}

/// **A declaration prikk will not author as a rename carries none of these words.**
///
/// The run that fails `rename_also`'s guard: with the resolution ignored, a `Deletion` whose two
/// halves happen to be listed would draw a rename row saying its content changed -- about a file
/// prikk is going to delete.
#[test]
fn only_a_rename_prikk_will_author_says_what_it_also_does() {
    let mut status = status_of(&[("missing", "a.txt"), ("untracked", "b.txt")]);
    status.declarations = vec![stikk_prikk::RenameDeclaration {
        resolution: Some(stikk_prikk::DeclarationResolution::Deletion),
        refusal: None,
        content_changed: Some(true),
        mode_changed: Some(true),
        old_path: "a.txt".into(),
        new_path: "b.txt".into(),
    }];
    let records = records_of(status);
    assert_eq!(
        records.changes.iter().map(row_of).collect::<Vec<_>>(),
        vec!["deleted a.txt".to_string(), "new b.txt".to_string()],
        "not a rename, so no rename row and none of its words: {records:?}"
    );
}

/// **The shape prikk reports below 0.44: a declaration with no resolution** (RFC 034 decision 4).
///
/// There stikk's own pairing decides it is a rename -- so the row is drawn -- and prikk has said
/// nothing about content or mode, so the row says nothing more. **This is where that band is
/// measured**: the suite leg that pairs rows against prikk's operations is skipped at the floor
/// (`prikk mv` does not exist below 0.38) and both installed ceilings are >= 0.44, so no real
/// binary reaches the branch.
///
/// **The content fields are filled anyway**, which is the run that fails a mapping reading them
/// without checking the resolution: `Some(true)` here must still draw a bare row, because what
/// prikk has not resolved as a rename it has not described either.
#[test]
fn a_rename_prikk_states_no_resolution_for_says_nothing_more() {
    let mut status = status_of(&[("missing", "a.txt"), ("untracked", "b.txt")]);
    status.declarations = vec![stikk_prikk::RenameDeclaration {
        resolution: None,
        refusal: None,
        content_changed: Some(true),
        mode_changed: Some(true),
        old_path: "a.txt".into(),
        new_path: "b.txt".into(),
    }];
    let records = records_of(status);
    assert_eq!(
        records.changes.iter().map(row_of).collect::<Vec<_>>(),
        vec!["renamed a.txt → b.txt".to_string()],
        "one row, and no claim prikk did not make: {records:?}"
    );
}

/// **Each labelled list holds what belongs in it, and prikk's own kind word** (decision 3).
#[test]
fn what_is_held_back_keeps_prikks_word_for_it() {
    let records = records_of(status_of(&[
        ("modified", "keep.txt"),
        ("unsupported-path", "odd\\name.txt"),
        ("typechange", "link"),
    ]));
    assert_eq!(records.changes.len(), 1, "{records:?}");
    assert_eq!(
        records
            .not_recorded
            .iter()
            .map(|held| (held.kind.as_str(), held.path.as_str()))
            .collect::<Vec<_>>(),
        vec![("unsupported-path", "odd\\name.txt")],
        "prikk's own word, not a word stikk invented: {records:?}"
    );
    assert_eq!(
        records
            .unmeasured
            .iter()
            .map(|held| (held.kind.as_str(), held.path.as_str()))
            .collect::<Vec<_>>(),
        vec![("typechange", "link")],
        "{records:?}"
    );
}

/// **prikk's order is kept** (decision 1): the card lists what the commit records in the order
/// prikk reported it, so a reader comparing the card with `prikk worktree-status` reads down.
#[test]
fn the_rows_are_in_prikks_own_order() {
    let records = records_of(status_of(&[
        ("untracked", "a.txt"),
        ("modified", "b.txt"),
        ("missing", "c.txt"),
        ("modified", "d.txt"),
    ]));
    assert_eq!(
        records.changes.iter().map(row_of).collect::<Vec<_>>(),
        vec![
            "new a.txt".to_string(),
            "changed b.txt".to_string(),
            "deleted c.txt".to_string(),
            "changed d.txt".to_string()
        ],
        "{records:?}"
    );
}

// ------------------------------------- RFC 086 decision 8: what prikk left out

/// **One builder, two places** (RFC 086 decision 8): the rows the Changes view shows and the rows
/// the commit card shows are the same list, in the same order, because both come out of
/// [`left_out_by_prikk`].
///
/// **The run that fails it:** the lines removed from the builder. Both places then say nothing,
/// which this test reads as nothing said — and the empty case below is the run that fails *that*,
/// because a builder that always answered one row would pass the first half alone.
#[test]
fn rfc086_what_prikk_left_out_reaches_both_places_from_one_builder() {
    let skipped = vec![
        stikk_prikk::SkippedPath {
            path: "sub/.prikk".into(),
            kind: "nested-repository".into(),
            detail: "a nested repository's own `.prikk`: it is not part of this repository, and \
                     commit never reads it"
                .into(),
        },
        stikk_prikk::SkippedPath {
            path: "other/.prikk".into(),
            kind: "something-prikk-added-later".into(),
            detail: "prikk's own sentence about it".into(),
        },
    ];
    let status = WorktreeStatus {
        skipped: skipped.clone(),
        ..status_of(&[("untracked", "b.txt")])
    };
    let view = changes_view(
        &NullBackend::supported().with_worktree_status(status.clone()),
        Path::new("/repo"),
        "heads/main",
    )
    .expect("the fixture reads")
    .view;

    // The Changes view carries prikk's own list, and builds its rows from it.
    assert_eq!(view.skipped, skipped, "carried as prikk reported it");
    let on_the_screen = left_out_by_prikk(&view.skipped);
    assert_eq!(
        on_the_screen
            .iter()
            .map(|path| (path.kind.clone(), path.path.clone(), path.detail.clone()))
            .collect::<Vec<_>>(),
        vec![
            (
                "nested-repository".to_string(),
                "sub/.prikk".to_string(),
                "a nested repository's own `.prikk`: it is not part of this repository, and commit \
                 never reads it"
                    .to_string()
            ),
            (
                "something-prikk-added-later".to_string(),
                "other/.prikk".to_string(),
                "prikk's own sentence about it".to_string()
            ),
        ],
        "prikk's word, path and sentence, in prikk's order -- a kind stikk has not seen included"
    );

    // And the commit card's list is the same one, from the same builder.
    let records = what_a_commit_records(&view);
    assert_eq!(
        records.left_out, on_the_screen,
        "the card and the screen say it alike"
    );
    // **Not among the changes, and not among the other two lists** (decision 8, RFC 050 review C1).
    assert_eq!(
        records.changes,
        vec![crate::confirm::RecordedChange::New("b.txt".to_string())],
        "the real change beside it is the only recorded change"
    );
    assert!(records.not_recorded.is_empty() && records.unmeasured.is_empty());

    // The heading is stikk's own words, not prikk's.
    assert_eq!(LEFT_OUT_BY_PRIKK, "Left out by prikk");

    // **Nothing left out, nothing said** (`C-T2c'`): the empty case, which is also every prikk
    // below 0.70 — the seam reads the field only at the band, so the list arrives empty there.
    let nothing = records_of(status_of(&[("untracked", "b.txt")]));
    assert!(
        nothing.left_out.is_empty(),
        "an empty list says nothing: {:?}",
        nothing.left_out
    );
    assert!(left_out_by_prikk(&[]).is_empty());
}

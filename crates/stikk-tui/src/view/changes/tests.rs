//! Tests for the Changes view (design TS-01; RFC 008).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use ratatui::Terminal;
use ratatui::backend::TestBackend;

use stikk_core::{Authoring, ChangeEntry, ChangeKind, ChangesView, QueuedElsewhere};

use super::*;
use crate::test_util::buffer_text;

fn dirty_view() -> ChangesView {
    ChangesView {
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
            ChangeEntry {
                kind: ChangeKind::Modified,
                path: "readme.txt".into(),
                note: "tracked file bytes differ from the baseline".into(),
                authoring: Authoring::Unreported,
                rename: None,
            },
            ChangeEntry {
                kind: ChangeKind::Missing,
                path: "src/main.rs".into(),
                note: "tracked file is absent from the worktree".into(),
                authoring: Authoring::Unreported,
                rename: None,
            },
            ChangeEntry {
                kind: ChangeKind::Untracked,
                path: "notes.tmp".into(),
                note: "worktree file is not in the baseline".into(),
                authoring: Authoring::Unreported,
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

fn draw(view: &ChangesView, hide_untracked: bool) -> String {
    let backend = TestBackend::new(100, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|f| {
            render(
                view,
                &stikk_core::RefHistory::Published,
                hide_untracked,
                Bands { prikk_minor: 37 },
                &crate::overlay::Scroll::default(),
                &Palette::default(),
                f,
                f.area(),
            )
        })
        .unwrap();
    buffer_text(terminal.backend().buffer())
}

#[test]
fn renders_the_changed_headline_counts_and_paths() {
    let text = draw(&dirty_view(), false);
    assert!(text.contains("Changes"));
    assert!(text.contains("heads/main"));
    assert!(text.contains("change(s) against the baseline"));
    assert!(text.contains("readme.txt"));
    assert!(text.contains("src/main.rs"));
    assert!(text.contains("notes.tmp"));
    // The whole-worktree note (UD-06) is always present.
    assert!(text.contains("whole-worktree"));
    // **And the UD-09 note is gone.** `prikk diff` made it false at prikk 0.46 (RFC 038 F4); this
    // harness draws below that band, so what stands in its place is stikk's own sentence about
    // stikk's own limit, never prikk's.
    assert!(!text.contains("UD-09"), "{text}");
    assert!(text.contains("stikk compares from prikk 0.46 on"), "{text}");
}

/// **At the ceiling the foot points at the view that answers it** (RFC 038 F4, `C-T2b`).
#[test]
fn at_the_band_the_foot_offers_the_comparison_instead() {
    let view = dirty_view();
    let backend = TestBackend::new(100, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|f| {
            render(
                &view,
                &stikk_core::RefHistory::Published,
                false,
                Bands {
                    prikk_minor: stikk_core::COMPARE_FROM_MINOR,
                },
                &crate::overlay::Scroll::default(),
                &Palette::default(),
                f,
                f.area(),
            )
        })
        .unwrap();
    let text = buffer_text(terminal.backend().buffer());
    // **The key is on the key line** (RFC 061 decision 5), so the row is a sentence about what
    // Compare shows rather than a second place naming `d`.
    assert!(text.contains("Compare shows the worktree"), "{text}");
    assert!(!text.contains("awaits prikk support"), "{text}");
    assert!(!text.contains("stikk compares from prikk"), "{text}");
}

#[test]
fn a_clean_worktree_says_so() {
    let view = ChangesView {
        refused_declarations: None,
        reff: "heads/main".into(),
        clean: true,
        tracked: 3,
        unchanged: 3,
        missing: 0,
        modified: 0,
        untracked: 0,
        unsupported: 0,
        refused: None,
        entries: Vec::new(),
        queued_elsewhere: None,
        declarations: Vec::new(),
        declared_renames: Vec::new(),
        renames: 0,
        skipped: Vec::new(),
    };
    let text = draw(&view, false);
    assert!(text.contains("clean against the baseline"));
}

#[test]
fn hiding_untracked_removes_the_row_but_keeps_the_caveat() {
    let text = draw(&dirty_view(), true);
    assert!(!text.contains("notes.tmp")); // the untracked row is hidden
    assert!(text.contains("untracked hidden")); // UD-08 caveat present
    assert!(text.contains("still captures them"));
    // Non-untracked rows remain.
    assert!(text.contains("readme.txt"));
}

#[test]
fn a_hostile_path_is_rendered_inert() {
    let view = ChangesView {
        refused_declarations: None,
        reff: "heads/main".into(),
        clean: false,
        tracked: 1,
        unchanged: 0,
        missing: 0,
        modified: 1,
        untracked: 0,
        unsupported: 0,
        refused: None,
        entries: vec![ChangeEntry {
            kind: ChangeKind::Modified,
            path: "evil\u{1b}[2Jfile.txt".into(),
            note: "bytes differ".into(),
            authoring: Authoring::Unreported,
            rename: None,
        }],
        queued_elsewhere: None,
        declarations: Vec::new(),
        declared_renames: Vec::new(),
        renames: 0,
        skipped: Vec::new(),
    };
    let text = draw(&view, false);
    assert!(!text.contains('\u{1b}'));
    assert!(
        text.contains("\\u001b"),
        "RFC 036: the ESC is written as its escape, not as U+FFFD — {text:?}"
    );
}

#[test]
fn queued_elsewhere_renders_as_a_distinct_verbatim_band() {
    // RFC 009 F4 — the acceptance-critical test.
    let mut view = dirty_view();
    view.queued_elsewhere = Some(QueuedElsewhere::Note(
        "note: the active WAL has queued (unsealed) patches for heads/main, not heads/other"
            .to_string(),
    ));
    let text = draw(&view, false);
    assert!(text.contains("prikk reported"));
    assert!(text.contains("the active WAL has queued (unsealed) patches for heads/main"));
}

#[test]
fn queued_elsewhere_suppresses_the_contradicting_ud08_claim() {
    // The acceptance-critical assertion: with `hide_untracked` set and `queued_elsewhere` present, the
    // string "a commit still captures them" must not appear anywhere in the rendered buffer — it would
    // contradict prikk's own warning that these files may already be committed, queued elsewhere.
    let mut view = dirty_view();
    view.queued_elsewhere = Some(QueuedElsewhere::Note(
        "note: the active WAL has queued (unsealed) patches for heads/main, not heads/other"
            .to_string(),
    ));
    let text = draw(&view, true);
    assert!(!text.contains("still captures them"));
    assert!(text.contains("untracked hidden")); // the UD-08 caveat still appears, reworded
    assert!(text.contains("see prikk's warning above"));
}

#[test]
fn without_queued_elsewhere_the_ud08_claim_is_unchanged() {
    let text = draw(&dirty_view(), true);
    assert!(text.contains("still captures them"));
    assert!(!text.contains("prikk reported"));
}

#[test]
fn a_hostile_queued_elsewhere_note_is_rendered_inert() {
    let mut view = dirty_view();
    view.queued_elsewhere = Some(QueuedElsewhere::Note("\u{1b}[2Jhostile note".to_string()));
    let text = draw(&view, false);
    assert!(!text.contains('\u{1b}'));
}

// RFC 027 Handoff B §5 — every capture at 80 columns, the width Handoff A measured the defects at.

fn draw_80(view: &ChangesView, hide_untracked: bool) -> String {
    let backend = TestBackend::new(80, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|f| {
            render(
                view,
                &stikk_core::RefHistory::Published,
                hide_untracked,
                Bands { prikk_minor: 37 },
                &crate::overlay::Scroll::default(),
                &Palette::default(),
                f,
                f.area(),
            )
        })
        .unwrap();
    buffer_text(terminal.backend().buffer())
}

const SYMLINK_REASON: &str =
    "precondition not met: link.txt: worktree symlink authoring is out of scope";

/// prikk 0.41's refused-symlink report as the JSON reader maps it (`WORKTREE_SYMLINK_JSON_0_41`).
fn refused_view() -> ChangesView {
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
        refused: Some(1),
        entries: vec![
            ChangeEntry {
                kind: ChangeKind::Untracked,
                path: "link.txt".into(),
                note: "worktree file is not in the baseline".into(),
                authoring: Authoring::Refused(SYMLINK_REASON.into()),
                rename: None,
            },
            ChangeEntry {
                kind: ChangeKind::Modified,
                path: "readme.txt".into(),
                note: "tracked file bytes differ from the baseline".into(),
                authoring: Authoring::Authored,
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

/// The screen as one string with each row's border, padding and the queued-work band's `! ` bar
/// stripped, and rows joined by a space — so a wrapped reason or clause can be found whole.
fn joined(screen: &str) -> String {
    screen
        .lines()
        .map(|row| {
            let row = row.trim_matches(|c: char| c == '│' || c.is_whitespace());
            row.strip_prefix("! ").unwrap_or(row)
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn a_refused_entry_reads_as_refused_with_prikks_reason_and_keeps_its_kind() {
    let text = draw_80(&refused_view(), false);
    println!("{text}");
    let link_row = text
        .lines()
        .find(|row| row.contains("link.txt  —"))
        .expect("link.txt's entry row");
    assert!(
        link_row.contains("untracked"),
        "refused is orthogonal to kind: {link_row:?}"
    );
    // A text marker, not colour alone (NFR-A03) — exactly once, on the refused entry only.
    assert_eq!(text.matches("refused — ").count(), 1, "{text}");
    let marker_row_index = text
        .lines()
        .position(|row| row.contains("refused — "))
        .expect("marker row");
    let link_row_index = text.lines().position(|row| row == link_row).expect("row");
    assert_eq!(
        marker_row_index,
        link_row_index + 1,
        "the marker sits under its own entry"
    );
    // prikk's reason, whole — wrapped, never clipped.
    assert!(joined(&text).contains(SYMLINK_REASON), "{text}");
}

#[test]
fn every_count_is_on_screen_at_80_columns() {
    let mut view = refused_view();
    view.unsupported = 2;
    let text = draw_80(&view, false);
    println!("{text}");
    for count in [
        "tracked 1",
        "unchanged 0",
        "modified 1",
        "missing 0",
        "untracked 1",
        "unsupported 2",
        "refused 1",
    ] {
        assert!(text.contains(count), "{count:?} is not on screen:\n{text}");
    }
}

#[test]
fn below_0_39_the_verdict_reads_unreported_never_zero() {
    let text = draw_80(&dirty_view(), false);
    println!("{text}");
    assert!(
        text.contains("refused: not reported by this prikk"),
        "{text}"
    );
    assert!(!text.contains("refused 0"), "{text}");
    assert!(!text.contains("refused — "), "{text}");
}

#[test]
fn the_headline_counts_what_is_listed_and_an_unmodelled_kind_shows_its_word() {
    let mut view = dirty_view();
    view.entries.push(ChangeEntry {
        kind: ChangeKind::Other("typechange".into()),
        path: "link.txt".into(),
        note: "a kind prikk does not print today".into(),
        authoring: Authoring::Unreported,
        rename: None,
    });
    let text = draw_80(&view, false);
    println!("{text}");
    assert!(text.contains("4 change(s) against the baseline"), "{text}");
    let row = text
        .lines()
        .find(|row| row.contains("link.txt"))
        .expect("the unmodelled entry is listed");
    assert!(
        row.contains("typechange"),
        "prikk's word in the tag position: {row:?}"
    );
    // On the entry's own row — the counts line's `unchanged 0` contains "changed " too.
    assert!(
        !row.contains("changed"),
        "no stikk paraphrase of the kind: {row:?}"
    );
}

/// The longest repo-relative path an entry row shows whole at 80 columns: 78 inner columns less the
/// 14 the tag spends. **This budget is Handoff A's, and B does not change it** — see the test below.
const PATH_BUDGET_AT_80: usize = 78 - 14;

#[test]
fn a_refused_marker_costs_the_path_row_nothing_at_80_columns() {
    // Handoff A's ask 1: the marker must not cost a refused path its distinguishing tail. **Proved by
    // comparison, not by a single capture**: the same two entries rendered refused and authored must
    // give byte-identical path rows, because the marker lives on its own row beneath. The paths are the
    // longest that fit and differ only in their last characters, so any column the marker took from the
    // path row would cut exactly what tells them apart.
    let long_a = "src/generated/protocol/buffers/nested/module/links/link-alph.txt";
    let long_b = "src/generated/protocol/buffers/nested/module/links/link-omeg.txt";
    assert_eq!(long_a.chars().count(), PATH_BUDGET_AT_80);
    assert_eq!(long_b.chars().count(), PATH_BUDGET_AT_80);

    let with_verdict = |authoring: fn(&str) -> Authoring| {
        let mut view = refused_view();
        view.untracked = 2;
        view.modified = 0;
        view.entries = [long_a, long_b]
            .into_iter()
            .map(|path| ChangeEntry {
                kind: ChangeKind::Untracked,
                path: path.into(),
                note: "worktree file is not in the baseline".into(),
                authoring: authoring(path),
                rename: None,
            })
            .collect();
        view
    };
    let mut refused = with_verdict(|path| {
        Authoring::Refused(format!(
            "precondition not met: {path}: worktree symlink authoring is out of scope"
        ))
    });
    refused.refused = Some(2);
    let mut authored = with_verdict(|_| Authoring::Authored);
    authored.refused = Some(0);

    let refused_text = draw_80(&refused, false);
    let authored_text = draw_80(&authored, false);
    println!("{refused_text}");
    let path_rows = |text: &str| -> Vec<String> {
        text.lines()
            .filter(|row| row.contains("untracked   src/"))
            .map(str::to_string)
            .collect()
    };
    assert_eq!(path_rows(&refused_text).len(), 2, "{refused_text}");
    assert_eq!(
        path_rows(&refused_text),
        path_rows(&authored_text),
        "the refused marker changed a path row"
    );
    for path in [long_a, long_b] {
        assert!(
            refused_text.lines().any(|row| row.contains(path)),
            "{path} is not whole on its row:\n{refused_text}"
        );
    }
}

#[test]
fn a_typed_queued_ref_renders_as_stikks_warning_outside_the_quote_band() {
    // RFC 027 F6: at ≥ 0.39 the words are stikk's, labelled so, and never under "prikk reported —".
    let mut view = dirty_view();
    view.reff = "heads/other".into();
    view.refused = Some(0);
    view.queued_elsewhere = Some(QueuedElsewhere::Ref("heads/main".into()));
    let text = draw_80(&view, false);
    println!("{text}");
    assert!(text.contains("stikk's warning"), "{text}");
    assert!(!text.contains("prikk reported"), "{text}");
    let flat = joined(&text);
    // Core returns piece lists now (RFC 037 Handoff C §2); `compose` is what the view renders them
    // with, so the test composes them the same way rather than reading core's words raw.
    for clause in stikk_core::queued_elsewhere_clauses("heads/main", "heads/other") {
        let clause = compose(&clause);
        assert!(
            flat.contains(&clause),
            "clause {clause:?} is not on screen whole:\n{text}"
        );
    }

    // RFC 009 decision 3 still holds at this band.
    let hidden = draw_80(&view, true);
    assert!(!hidden.contains("still captures them"), "{hidden}");
    assert!(
        joined(&hidden).contains("see the queued-work warning above"),
        "{hidden}"
    );
}

#[test]
fn a_hostile_queued_ref_is_rendered_inert() {
    let mut view = dirty_view();
    view.queued_elsewhere = Some(QueuedElsewhere::Ref("\u{1b}[2Jheads/main".into()));
    let text = draw_80(&view, false);
    assert!(!text.contains('\u{1b}'));
}

/// prikk's queued-elsewhere sentence exactly as the **0.28.0** binary printed it on 2026-09-13 (RFC 027
/// Handoff B probe: `Fixture` commit on `heads/main`, repository moved to `/tmp/repo`, then
/// `prikk worktree-status --ref heads/other`). Byte-identical to 0.41.0's prose for the same tree.
const PRIKK_QUEUED_ELSEWHERE_0_28: &str = "note: the active WAL has queued (unsealed) patches for \
     heads/main, not heads/other -- that is real, committed work, not shown above; any \"untracked\" \
     file here may be exactly that work seen from this ref's own baseline, so do not delete based on \
     this report alone (see `prikk status`)";

#[test]
fn prikks_whole_queued_elsewhere_sentence_is_on_screen_at_80_columns() {
    // Before RFC 027 B this band did not wrap, and at 80 columns it clipped after "not hea" — every
    // safety claim after the first was off screen below prikk 0.39.
    let mut view = dirty_view();
    view.reff = "heads/other".into();
    view.queued_elsewhere = Some(QueuedElsewhere::Note(PRIKK_QUEUED_ELSEWHERE_0_28.into()));
    let text = draw_80(&view, false);
    println!("{text}");
    assert!(
        joined(&text).contains(PRIKK_QUEUED_ELSEWHERE_0_28),
        "prikk's sentence is not whole on screen:\n{text}"
    );
    // Every row of it is inside the quote band — prikk's words, and marked as prikk's, row by row.
    let band: Vec<&str> = text
        .lines()
        .skip_while(|row| !row.contains("prikk reported —"))
        .skip(1)
        .take_while(|row| {
            !row.trim_matches(|c: char| c == '│' || c.is_whitespace())
                .is_empty()
        })
        .collect();
    assert!(
        band.len() > 1,
        "the sentence should wrap at 80 columns:\n{text}"
    );
    for row in band {
        assert!(
            row.starts_with("│  │ "),
            "a row of prikk's sentence lost its bar: {row:?}"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// RFC 032 — captures at 80 columns: declared renames, declarations prikk will not author, and a ref with no
// published history.
// ---------------------------------------------------------------------------------------------

fn draw_032(view: &ChangesView, history: &stikk_core::RefHistory, hide_untracked: bool) -> String {
    let backend = TestBackend::new(80, 30);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|f| {
            render(
                view,
                history,
                hide_untracked,
                Bands { prikk_minor: 38 },
                &crate::overlay::Scroll::default(),
                &Palette::default(),
                f,
                f.area(),
            )
        })
        .unwrap();
    buffer_text(terminal.backend().buffer())
}

fn change(
    kind: ChangeKind,
    path: &str,
    note: &str,
    rename: Option<stikk_core::RenameHalf>,
) -> ChangeEntry {
    ChangeEntry {
        kind,
        path: path.into(),
        note: note.into(),
        authoring: Authoring::Authored,
        rename,
    }
}

fn declared(
    old: &str,
    new: &str,
    state: stikk_core::DeclarationState,
) -> stikk_core::DeclaredRename {
    stikk_core::DeclaredRename {
        resolution: None,
        refusal: None,
        content_changed: None,
        mode_changed: None,
        old_path: old.into(),
        new_path: new.into(),
        state,
    }
}

/// Row A beside an ordinary untracked file, with one declaration whose destination is gone and one whose
/// source is back (the destination gone too, so the measured way out is offered).
fn renamed_view() -> ChangesView {
    use stikk_core::{DeclarationState, RenameHalf};
    ChangesView {
        refused_declarations: None,
        reff: "heads/main".into(),
        clean: false,
        tracked: 4,
        unchanged: 1,
        missing: 2,
        modified: 0,
        untracked: 2,
        unsupported: 0,
        refused: Some(0),
        entries: vec![
            change(
                ChangeKind::Missing,
                "a.txt",
                "tracked file is absent from the worktree",
                Some(RenameHalf::Source {
                    new_path: "b.txt".into(),
                }),
            ),
            change(
                ChangeKind::Untracked,
                "b.txt",
                "worktree file is not in the baseline",
                Some(RenameHalf::Destination {
                    old_path: "a.txt".into(),
                }),
            ),
            change(
                ChangeKind::Missing,
                "c.txt",
                "tracked file is absent from the worktree",
                None,
            ),
            change(
                ChangeKind::Untracked,
                "notes.tmp",
                "worktree file is not in the baseline",
                None,
            ),
        ],
        queued_elsewhere: None,
        declarations: Vec::new(),
        declared_renames: vec![
            declared("a.txt", "b.txt", DeclarationState::Paired),
            declared("c.txt", "d.txt", DeclarationState::DestinationAbsent),
            declared(
                "e.txt",
                "f.txt",
                DeclarationState::SourcePresent {
                    destination_listed: false,
                },
            ),
        ],
        renames: 1,
        skipped: Vec::new(),
    }
}

fn row_of(text: &str, needle: &str) -> usize {
    text.lines()
        .position(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("{needle:?} not on screen:\n{text}"))
}

#[test]
fn rfc032_paired_rows_are_annotated_counted_and_followed_by_the_content_sentence_at_80_columns() {
    let text = draw_032(&renamed_view(), &stikk_core::RefHistory::Published, false);
    println!("--- RFC 032: paired rename and both unmatched declarations, 80 columns\n{text}");
    let flat = joined(&text);
    // prikk's two rows stay, each under prikk's kind, each annotated as half of one declared rename.
    assert!(
        row_of(&text, "a.txt") < row_of(&text, "declared rename → b.txt"),
        "{text}"
    );
    assert!(flat.contains("· declared rename → b.txt"), "{text}");
    assert!(flat.contains("· declared rename ← a.txt"), "{text}");
    assert!(
        text.lines()
            .any(|l| l.contains("missing") && l.contains("a.txt")),
        "{text}"
    );
    assert!(
        text.lines()
            .any(|l| l.contains("untracked") && l.contains("b.txt")),
        "{text}"
    );
    // An ordinary entry carries no annotation.
    let notes = text.lines().find(|l| l.contains("notes.tmp")).unwrap();
    assert!(!notes.contains("declared"), "{text}");
    assert!(
        flat.contains("untracked 2 · unsupported 0 · refused 0 · renames 1"),
        "{text}"
    );
    assert!(flat.contains(stikk_core::RENAME_CONTENT_NOTE), "{text}");
    // Under the entries, above the whole-worktree line.
    assert!(
        row_of(&text, "notes.tmp") < row_of(&text, "a declared rename is authored"),
        "{text}"
    );
    assert!(
        row_of(&text, "a declared rename is authored")
            < row_of(&text, "commits are whole-worktree"),
        "{text}"
    );
}

#[test]
fn rfc032_both_unmatched_declaration_sentences_are_on_screen_whole_at_80_columns() {
    let text = draw_032(&renamed_view(), &stikk_core::RefHistory::Published, false);
    let flat = joined(&text);
    assert!(
        flat.contains("declared rename c.txt → d.txt: prikk's report does not list d.txt, so prikk will not author it as a rename"),
        "{text}"
    );
    assert!(
        flat.contains("declared rename e.txt → f.txt: e.txt is present again, and prikk refuses to commit until the declaration is resolved; in a terminal, prikk mv f.txt e.txt drops it"),
        "{text}"
    );
    assert!(
        row_of(&text, "does not list d.txt") < row_of(&text, "commits are whole-worktree"),
        "{text}"
    );
}

#[test]
fn rfc032_the_untracked_filter_never_hides_a_paired_destination() {
    let text = draw_032(&renamed_view(), &stikk_core::RefHistory::Published, true);
    println!(
        "--- RFC 032: untracked hidden, the paired destination still shown, 80 columns\n{text}"
    );
    assert!(text.contains("b.txt"), "the destination stays:\n{text}");
    assert!(
        joined(&text).contains("· declared rename ← a.txt"),
        "{text}"
    );
    assert!(
        !text.contains("notes.tmp"),
        "the ordinary untracked file is hidden:\n{text}"
    );
    // Its count says only what it hid.
    assert!(
        joined(&text).contains("1 untracked hidden (display only)"),
        "{text}"
    );
}

#[test]
fn rfc032_a_ref_with_no_published_history_says_so_in_place_of_against_baseline() {
    use stikk_core::{RefHistory, UnpublishedQueue};
    let mut view = dirty_view();
    view.entries = vec![
        change(
            ChangeKind::Untracked,
            "x.txt",
            "worktree file is not in the baseline",
            None,
        ),
        change(
            ChangeKind::Untracked,
            "y.txt",
            "worktree file is not in the baseline",
            None,
        ),
    ];
    let text = draw_032(
        &view,
        &RefHistory::Unpublished(UnpublishedQueue::Empty),
        false,
    );
    println!("--- RFC 032: no published history, no queued patch, 80 columns\n{text}");
    assert!(
        joined(&text).contains("heads/main has no published history — every file is listed as untracked, and a commit would be its first"),
        "{text}"
    );
    assert!(!text.contains("against the baseline"), "{text}");

    let text = draw_032(
        &view,
        &RefHistory::Unpublished(UnpublishedQueue::ForThisRef(1)),
        false,
    );
    println!("--- RFC 032: no published history, one queued patch, 80 columns\n{text}");
    assert!(
        joined(&text).contains("heads/main has no published history yet — its 1 queued patch(es) are the baseline here, and nothing is sealed"),
        "{text}"
    );
}

#[test]
fn rfc032_a_refused_destination_keeps_the_annotations_and_drops_the_content_sentence() {
    const REASON: &str = "precondition not met: b.txt: worktree symlink authoring is out of scope";
    let mut view = renamed_view();
    view.refused = Some(1);
    for entry in &mut view.entries {
        if entry.path == "b.txt" {
            entry.authoring = Authoring::Refused(REASON.to_string());
        }
    }
    let text = draw_032(&view, &stikk_core::RefHistory::Published, false);
    println!("--- RFC 032 A7: a paired rename whose destination prikk refuses, 80 columns\n{text}");
    let flat = joined(&text);
    // prikk's report stays whole: both halves annotated, the pair counted, the refusal verbatim.
    assert!(flat.contains("· declared rename → b.txt"), "{text}");
    assert!(flat.contains("· declared rename ← a.txt"), "{text}");
    assert!(flat.contains("renames 1"), "{text}");
    assert!(flat.contains(REASON), "{text}");
    // And nothing promises an outcome prikk would refuse.
    assert!(
        !flat.contains("a declared rename is authored as a rename"),
        "the content sentence must be withheld:\n{text}"
    );

    // Below prikk 0.39 the verdict is unreported, never a zero, and the sentence stays.
    let mut unreported = renamed_view();
    unreported.refused = None;
    assert!(
        joined(&draw_032(
            &unreported,
            &stikk_core::RefHistory::Published,
            false
        ))
        .contains("a declared rename is authored as a rename"),
        "an unreported verdict is not a refusal"
    );
}

// ---------------------------------------------------------------------------------------------
// RFC 034 §3–§4 at 80 columns: prikk's own resolution, and what a rename carries besides.
// ---------------------------------------------------------------------------------------------

fn resolved(
    old: &str,
    new: &str,
    resolution: stikk_core::DeclarationResolution,
    content: Option<bool>,
    mode: Option<bool>,
) -> stikk_core::DeclaredRename {
    stikk_core::DeclaredRename {
        old_path: old.into(),
        new_path: new.into(),
        state: stikk_core::DeclarationState::DestinationAbsent,
        resolution: Some(resolution),
        refusal: None,
        content_changed: content,
        mode_changed: mode,
    }
}

#[test]
fn rfc034_prikks_resolutions_read_whole_at_80_columns() {
    use stikk_core::DeclarationResolution as R;
    let mut view = renamed_view();
    // One rename prikk resolves, whose content changed, and the three it will not author as renames.
    view.declared_renames = vec![
        {
            let mut rename = resolved("a.txt", "b.txt", R::Rename, Some(true), Some(false));
            rename.state = stikk_core::DeclarationState::Paired;
            rename
        },
        resolved("c.txt", "d.txt", R::Deletion, None, None),
        resolved("e.txt", "f.txt", R::DeletionIgnored, None, None),
        resolved("g.txt", "h.txt", R::NeverTracked, None, None),
    ];
    view.renames = 1;
    let text = draw_032(&view, &stikk_core::RefHistory::Published, false);
    println!("--- RFC 034: prikk's own resolutions, 80 columns\n{text}");
    let flat = joined(&text);
    for sentence in [
        "declared rename a.txt → b.txt: its content changed too",
        "declared rename c.txt → d.txt: d.txt is not a file in the worktree, so prikk will record a deletion, not a rename",
        "declared rename e.txt → f.txt: f.txt is ignored, so prikk will record a deletion, not a rename",
        "declared rename g.txt → h.txt: g.txt was never tracked, so prikk will create h.txt and drop the declaration",
    ] {
        assert!(flat.contains(sentence), "{sentence:?} whole:\n{text}");
    }
    // RFC 034 §4: prikk reports content and mode now, so RFC 032's "prikk does not report whether its
    // content also changed" must be gone.
    assert!(
        !flat.contains("prikk does not report whether its content also changed"),
        "the retired sentence must not appear inside the band:\n{text}"
    );
    assert!(flat.contains("renames 1"), "{text}");
}

#[test]
fn rfc034_a_rename_whose_mode_changed_says_so_and_silence_means_unchanged() {
    use stikk_core::DeclarationResolution as R;
    let with = |content, mode| {
        let mut view = renamed_view();
        let mut rename = resolved("a.txt", "b.txt", R::Rename, content, mode);
        rename.state = stikk_core::DeclarationState::Paired;
        view.declared_renames = vec![rename];
        view.renames = 1;
        joined(&draw_032(&view, &stikk_core::RefHistory::Published, false))
    };
    assert!(
        with(Some(false), Some(true))
            .contains("declared rename a.txt → b.txt: its mode changed too")
    );
    assert!(
        with(Some(true), Some(true))
            .contains("declared rename a.txt → b.txt: its content and mode changed too")
    );
    // Nothing changed, and nothing is said — and `null` (a destination that is not a regular file) is
    // silent too, because unknown is not "unchanged".
    for silent in [with(Some(false), Some(false)), with(None, None)] {
        assert!(!silent.contains("changed too"), "{silent}");
    }
}

// =============================================================================================
// RFC 036 — a path is an identifier, and an entry row never clips it.

/// Whether any single row holds `needle` **exactly**, whitespace and all. Content and identifiers
/// must be judged with this, never with [`joined`], which collapses runs of whitespace (RFC 035 v2).
fn on_a_row(screen: &str, needle: &str) -> bool {
    screen.lines().any(|row| row.contains(needle))
}

fn one_entry_view(path: &str, note: &str) -> ChangesView {
    ChangesView {
        refused_declarations: None,
        reff: "heads/main".into(),
        clean: false,
        tracked: 1,
        unchanged: 0,
        missing: 0,
        modified: 0,
        untracked: 1,
        unsupported: 0,
        refused: None,
        entries: vec![ChangeEntry {
            kind: ChangeKind::Untracked,
            path: path.into(),
            note: note.into(),
            authoring: Authoring::Authored,
            rename: None,
        }],
        declarations: Vec::new(),
        declared_renames: Vec::new(),
        renames: 0,
        queued_elsewhere: None,
        skipped: Vec::new(),
    }
}

/// **RFC 036 decision 6: a 150-character path appears whole, in order, at 80 columns.** It used to
/// be cut at the border — the ceiling half of RFC 027's carried row budget.
#[test]
fn a_long_path_is_continued_rather_than_clipped_at_80_columns() {
    let long: String = (0..15).map(|i| format!("segment{i:02}/")).collect();
    let path = format!("{long}file.rs");
    assert!(
        path.chars().count() >= 150,
        "{} chars",
        path.chars().count()
    );
    let screen = draw_80(
        &one_entry_view(&path, "worktree file is not in the baseline"),
        false,
    );
    println!(
        "--- RFC 036 §4: a {}-character path at 80 columns\n{screen}",
        path.chars().count()
    );

    // Every character, exactly once, in order — read off the screen with the borders stripped.
    let body: String = screen
        .lines()
        .map(|row| row.trim_matches(|c: char| c == '│' || c.is_whitespace()))
        .collect::<Vec<_>>()
        .join("");
    let at = body.find("segment00/").expect("the path starts on screen");
    assert!(
        body[at..].starts_with(path.as_str()),
        "the path is continued across rows, unbroken and in order:\n{screen}"
    );
    assert_eq!(
        body.matches("segment07/").count(),
        1,
        "and appears exactly once:\n{screen}"
    );
}

/// A path prikk itself accepts, with two spaces in it, keeps both — quoted, because
/// `wrap_indented` would otherwise collapse them (RFC 036 F3).
#[test]
fn a_path_with_two_spaces_is_quoted_and_keeps_them() {
    let screen = draw_80(
        &one_entry_view("a  b.txt", "worktree file is not in the baseline"),
        false,
    );
    println!("--- RFC 036: a path prikk accepts, with a double space\n{screen}");
    assert!(
        on_a_row(&screen, "\"a\\u0020\\u0020b.txt\""),
        "the double space survives as escapes:\n{screen}"
    );
    assert!(
        !on_a_row(&screen, " a  b.txt "),
        "and the bare form, which wrapping would have collapsed, is not what is shown:\n{screen}"
    );
}

/// The four filenames prikk 0.51 really reports for files it will not track (§1's measurement):
/// each is distinct on screen, and none reaches a cell as itself.
#[test]
fn the_measured_hostile_filenames_each_render_distinctly() {
    let names = [
        "evil\u{202e}gnp.txt",
        "a\u{200b}b.txt",
        "a\u{a0}b.txt",
        "tab\tname.txt",
        " lead.txt",
        "say\"hi.txt",
    ];
    let mut rendered = Vec::new();
    for name in names {
        let screen = draw_80(
            &one_entry_view(name, "worktree path is not representable"),
            false,
        );
        for ch in ['\u{202e}', '\u{200b}', '\u{a0}', '\t'] {
            assert!(
                !screen.contains(ch),
                "U+{:04X} reached a cell from {name:?}",
                u32::from(ch)
            );
        }
        let row = screen
            .lines()
            .find(|row| row.contains("not representable"))
            .expect("the entry row is on screen")
            .to_string();
        rendered.push(row);
    }
    for (at, left) in rendered.iter().enumerate() {
        for right in rendered.iter().skip(at + 1) {
            assert_ne!(left, right, "two different filenames render alike");
        }
    }
}

/// **RFC 036 review v1 §2.3: a declared rename's annotation names the other half as an identifier.**
/// Core returns it as pieces, so a double space in the other path survives inside the sentence.
#[test]
fn a_rename_annotations_other_path_is_an_identifier() {
    for (what, other, expected) in [
        ("a double space", "b  new.txt", "\"b\\u0020\\u0020new.txt\""),
        ("a bidi override", "ev\u{202e}il.txt", "\"ev\\u202eil.txt\""),
    ] {
        let mut view = one_entry_view("a.txt", "tracked file is absent from the worktree");
        view.entries[0].kind = ChangeKind::Missing;
        view.entries[0].rename = Some(stikk_core::RenameHalf::Source {
            new_path: other.to_string(),
        });
        let screen = draw_80(&view, false);
        println!("--- RFC 036 §2.3: a rename annotation with {what}\n{screen}");
        assert!(
            on_a_row(&screen, expected),
            "{what}: the other half's path is an identifier:\n{screen}"
        );
        assert!(!screen.contains('\u{202e}'), "{what}:\n{screen}");
    }
}

/// **The two refs in stikk's warning are identifiers** (RFC 037 Handoff C §2). Core hands the view
/// names; the view spells them. A ref holding a double space and one holding a bidi override are the
/// two cases the identifier rule exists for: one would lose a space to the word wrap if it were
/// prose, and the other would reorder the sentence around it on screen.
#[test]
fn both_refs_in_stikks_warning_render_as_identifiers() {
    let mut view = dirty_view();
    view.reff = "heads/\u{202e}hidden".into();
    view.refused = Some(0);
    view.queued_elsewhere = Some(QueuedElsewhere::Ref("heads/two  spaces".into()));
    let text = draw_80(&view, false);
    println!("--- RFC 037 Handoff C §2: hostile refs in stikk's warning\n{text}");

    // Neither ref reaches the screen raw: the override is gone and the double space is spelled.
    assert!(!text.contains('\u{202e}'), "{text}");
    assert!(!on_a_row(&text, "two  spaces"), "{text}");

    // Each is on a row as the identifier rule spells it — quoted, with every space as `\u0020`,
    // so the quoted form holds no whitespace for the wrap to collapse (RFC 036 decision 3).
    let queued = identifier("heads/two  spaces");
    let focused = identifier("heads/\u{202e}hidden");
    assert!(on_a_row(&text, &queued), "{queued:?} not on a row:\n{text}");
    assert!(
        on_a_row(&text, &focused),
        "{focused:?} not on a row:\n{text}"
    );

    // And the sentence is still whole around them, as stikk's warning rather than prikk's words.
    assert!(text.contains("stikk's warning"), "{text}");
    assert!(!text.contains("prikk reported"), "{text}");
    let flat = joined(&text);
    assert!(
        flat.contains("The active queue holds unsealed patches for"),
        "{text}"
    );
    assert!(flat.contains("not for"), "{text}");
}

/// **B6: an empty Changes screen says which of three things it means** (Handoff C §3).
///
/// This view said the first of them and nothing at all for the other two, so a filter hiding
/// every row left the entries section silent.
#[test]
fn an_empty_screen_says_which_of_the_three_it_is() {
    // Every listed change untracked, the filter on: the screen is empty, the worktree is not.
    let view = ChangesView {
        clean: false,
        tracked: 0,
        unchanged: 0,
        missing: 0,
        modified: 0,
        untracked: 1,
        unsupported: 0,
        refused: Some(0),
        refused_declarations: Some(0),
        entries: vec![ChangeEntry {
            kind: ChangeKind::Untracked,
            path: "notes.txt".to_string(),
            note: "worktree file is not in the baseline".to_string(),
            rename: None,
            authoring: Authoring::Unreported,
        }],
        queued_elsewhere: None,
        declarations: Vec::new(),
        declared_renames: Vec::new(),
        renames: 0,
        reff: "heads/main".to_string(),
        skipped: Vec::new(),
    };
    let text = draw(&view, true);
    assert!(
        text.contains("every change prikk listed is hidden by the filter"),
        "the filter says so rather than leaving the section silent: {text}"
    );
    assert!(
        !text.contains("the worktree matches the baseline"),
        "and never claims the worktree matches: {text}"
    );

    // The same report with the filter off has a row to draw, so it says nothing instead of one.
    let text = draw(&view, false);
    assert!(
        !text.contains("every change prikk listed is hidden"),
        "with the filter off there is a row on screen: {text}"
    );

    // prikk listed nothing and did not call the worktree clean.
    let empty = ChangesView {
        entries: Vec::new(),
        untracked: 0,
        ..view
    };
    let text = draw(&empty, false);
    assert!(
        text.contains("nothing is listed"),
        "stikk says only what it can: {text}"
    );
}

/// **Past 65,535 rows, Changes still reaches its last one** (review v1 §2.1) — the one of the nine
/// views this handoff's review asked to see proved, since all nine clamp their own offset the same
/// way and were converted together.
///
/// **The defect:** `max_offset` was `u16::try_from(lines.len()).unwrap_or(u16::MAX)`, and
/// `Paragraph::scroll` takes a `u16`, so a worktree with more rows than that could not be scrolled
/// past row 65,535 — the view's end was unreachable and its title said *"of 65535"* rows it had.
///
/// **The run that fails it:** either half of that back — the saturating `u16::try_from`, or
/// `Paragraph::scroll` in place of `crate::text::rows_from`.
#[test]
fn changes_past_sixty_five_thousand_rows_reaches_its_last_one() {
    let mut view = dirty_view();
    view.tracked = 70_000;
    view.modified = 70_000;
    view.untracked = 0;
    view.missing = 0;
    view.entries = (0..70_000)
        .map(|n| ChangeEntry {
            kind: ChangeKind::Modified,
            path: format!("build/out/{n:05}.o"),
            note: "tracked file bytes differ from the baseline".into(),
            authoring: Authoring::Unreported,
            rename: None,
        })
        .collect();

    let scrolled = crate::test_util::scrolled_to(usize::MAX);
    let backend = TestBackend::new(100, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|f| {
            render(
                &view,
                &stikk_core::RefHistory::Published,
                false,
                Bands { prikk_minor: 37 },
                &scrolled,
                &Palette::default(),
                f,
                f.area(),
            )
        })
        .unwrap();
    let text = buffer_text(terminal.backend().buffer());
    assert!(
        text.contains("build/out/69999.o"),
        "the last of seventy thousand rows is on screen: {text}"
    );
    assert!(
        scrolled.at_end(),
        "and the draw says the end is on screen: {text}"
    );
}

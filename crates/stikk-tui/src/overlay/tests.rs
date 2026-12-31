//! Tests for the overlay layer (design TS-01; RFC 007).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use ratatui::Terminal;

/// **The rows the program would hand the renderer**, which for a terminal is the catalog's own:
/// the terminal gives the palette no entries of its own (review C3).
fn rows_for(overlay: &Overlay) -> Vec<&'static stikk_core::Action> {
    match overlay {
        Overlay::Palette { filter, .. } => stikk_core::actions::matching(filter),
        _ => Vec::new(),
    }
}
use ratatui::backend::TestBackend;

use stikk_core::{
    ConfirmationSummary, NextStep, NextTarget, OperationContext, Presentation, RefusalCard,
    RefusalRecord, Target, present,
};
use stikk_model::{Capability, RoleReadiness, StikkError, Tier};

use super::*;
use crate::test_util::buffer_text;

fn draw(overlay: &Overlay) -> String {
    draw_at(overlay, 90, 45)
}

/// Render one overlay at an explicit terminal size, **with a scroll state the caller keeps** — so a
/// test can scroll a card the way a reader does and see what changes (RFC 060 decision 3).
/// **Scroll one row, the way `Viewports` does** (RFC 067 decision 4): unclamped, because the
/// renderer clamps on the next draw. These tests drive a renderer directly, so they stand in for
/// the front end that would carry the program's effect out.
fn scroll_one(scroll: &Scroll, rows: i32) {
    let offset = scroll.offset();
    scroll.set_offset(if rows < 0 {
        offset.saturating_sub(1)
    } else {
        offset.saturating_add(1)
    });
}

fn draw_scrolled(overlay: &Overlay, scroll: &Scroll, w: u16, h: u16) -> String {
    let backend = TestBackend::new(w, h);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|f| {
            render(
                overlay,
                None,
                &rows_for(overlay),
                &Palette::default(),
                scroll,
                f,
                f.area(),
            )
        })
        .unwrap();
    buffer_text(terminal.backend().buffer())
}

/// Draw `overlay` at `w` x `h`, then scroll to the end of its text and draw again — the reading path
/// `↓` walks (RFC 060 decision 3). Answers the last screen, and how many presses it took.
fn read_to_the_end(overlay: &Overlay, w: u16, h: u16) -> (String, usize) {
    let scroll = Scroll::default();
    let mut text = draw_scrolled(overlay, &scroll, w, h);
    let mut presses = 0;
    while !scroll.at_end() && presses < 500 {
        scroll_one(&scroll, 1);
        text = draw_scrolled(overlay, &scroll, w, h);
        presses += 1;
    }
    (text, presses)
}

/// Render one overlay at an explicit terminal size.
///
/// The default 90×45 is roomy on purpose — most of these tests are about *content*, and a size that
/// happens to fit everything keeps them from failing for a reason they are not testing. **The Glossary's
/// own reachability tests deliberately use 80×24 instead** (`MIN_WIDTH`×`MIN_HEIGHT`): that is the size
/// at which RFC 018's wrap-without-scroll left one term of eleven readable, so it is the size the fix
/// has to be proven at.
fn draw_at(overlay: &Overlay, w: u16, h: u16) -> String {
    let backend = TestBackend::new(w, h);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|f| {
            render(
                overlay,
                None,
                &rows_for(overlay),
                &Palette::default(),
                &Scroll::default(),
                f,
                f.area(),
            )
        })
        .unwrap();
    buffer_text(terminal.backend().buffer())
}

/// Scroll a fresh Glossary down `presses` times the way `nav_down` does, rendering after each so the
/// renderer's clamp applies exactly as it would in a real session, and return the final screen.
///
/// Rendering *between* presses is the point: the clamp lives in the renderer and writes back through
/// the shared [`Scroll`], so a test that set the offset directly and drew once would be testing a
/// state a user cannot actually get into.
///
/// **The Glossary scrolls through the shared `Scroll` now** (RFC 060 Handoff B): it kept an offset of
/// its own, which `nav_down` never reached, so `↓` moved nothing at all.
fn glossary_scrolled(presses: usize, w: u16, h: u16) -> (Scroll, String) {
    let overlay = Overlay::Glossary;
    let scroll = Scroll::default();
    let mut text = draw_scrolled(&overlay, &scroll, w, h);
    for _ in 0..presses {
        scroll_one(&scroll, 1);
        text = draw_scrolled(&overlay, &scroll, w, h);
    }
    (scroll, text)
}

/// Scroll one Glossary from top to bottom, one press at a time, and return the first screen matching
/// `found` — or `None`, with the final screen, if it never appears.
///
/// **Linear, deliberately.** Re-scrolling from the top for each candidate offset is the obvious way to
/// write this and it is quadratic: the earlier draft took over a minute on the failing path, which is
/// long enough that someone would eventually delete the test rather than wait for it. One overlay,
/// stepped down once per render, is the same coverage in one pass. It stops at the clamp — the
/// scroll's own `at_end`, which the renderer wrote.
fn scan_glossary_down(w: u16, h: u16, found: impl Fn(&str) -> bool) -> (Option<String>, String) {
    let overlay = Overlay::Glossary;
    let scroll = Scroll::default();
    let mut last = draw_scrolled(&overlay, &scroll, w, h);
    loop {
        if found(&last) {
            return (Some(last.clone()), last);
        }
        if scroll.at_end() {
            // The clamp pinned it: this is the bottom.
            return (found(&last).then(|| last.clone()), last);
        }
        scroll_one(&scroll, 1);
        last = draw_scrolled(&overlay, &scroll, w, h);
    }
}

/// A screen with its **box border dropped** and its runs of whitespace collapsed, so a phrase that
/// wrapped across a line break still matches.
///
/// Both halves are needed and the border is the one that is easy to miss: collapsing whitespace alone
/// turns two stacked rows into `... reporting a │ │ failure.`, and the assertion fails on content that
/// is plainly on screen. Wrapping is the feature under test; neither it nor the frame around it should
/// be what defeats the check.
/// The quoted rows of a card (`  │ …`), rejoined **with no separator** — what a hard-split
/// value reads as when the rows are put back together.
fn quoted_rejoined(screen: &str) -> String {
    screen
        .lines()
        // A quoted row carries three bars: the panel's two borders and the quote bar itself.
        .filter(|line| line.matches('\u{2502}').count() >= 3)
        .map(|line| line.trim_matches(|c: char| c == '\u{2502}' || c.is_whitespace()))
        .collect::<Vec<_>>()
        .join("")
}

fn flattened(screen: &str) -> String {
    screen
        .chars()
        .filter(|c| !matches!(c, '│' | '┌' | '┐' | '└' | '┘' | '─'))
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn glossary_shows_keys_and_the_terminology_mapping() {
    // **Taller than `draw`'s default**, which the Keys section outgrew when RFC 044 added `n`,
    // `t` and `x`: this test is about what the panel *contains*, and the default size exists so
    // that content tests do not fail for a reason they are not testing. Whether the panel scrolls
    // honestly when it does not fit is the gate's assertion and
    // `the_last_terminology_entry_is_reachable_by_scrolling_at_80x24`'s, both at the real floor.
    //
    // **Taller again since RFC 060** (decision 2): the Keys section's longest descriptions now wrap
    // instead of running into the border, which costs the panel a few rows and pushed the
    // terminology table past 60. The size is still here for the same reason — so a content test
    // fails only about content.
    let text = draw_at(&Overlay::Glossary, 90, 130);
    assert!(text.contains("Glossary"));
    assert!(text.contains("Git")); // the Git → prikk section
    assert!(text.contains("HEAD")); // a load-bearing redirect
    assert!(text.contains("rollback")); // revert → rollback
    // **Every key the catalog binds**, read off the catalog itself (RFC 061 decision 6). The list
    // used to be the panel's own, and it was the one that drifted furthest: it still taught `Q`,
    // `C`, `S`, `i` and `I` after those keys changed, and `v` for two different things.
    let bound: Vec<String> = stikk_core::actions::all()
        .iter()
        .filter_map(|action| action.key.map(stikk_core::Key::every))
        .collect();
    assert!(bound.len() > 15, "only {} keys are bound", bound.len());
    for key in bound.iter().map(String::as_str) {
        // The row exactly as `key_line` lays it out, with the panel's border dropped — so a key
        // word appearing in a *description*, or in the terminology table below, cannot stand in
        // for the row that is missing.
        let row = format!("{key:<13}");
        assert!(
            text.lines().any(|line| line
                .chars()
                .filter(|c| !"│┌┐└┘─".contains(*c))
                .collect::<String>()
                .trim_start()
                .starts_with(&row)),
            "the Keys section does not list {key:?}:\n{text}"
        );
    }
}

/// Review v1, C1: a literal `{:<22}` pad broke the moment a term ran 24 chars ("checkout / switch
/// branch", "merge conflict / resolve") — the prikk half ran straight into it, unseparated. This is the
/// regression guard for that fix, and the reason it was caught in the first place: a first attempt at
/// the computed width (no `+ 2`) padded a 24-char term to exactly 24, reproducing the identical
/// collision in miniature, and this test failed on `branchfocused` the same hour it was written.
///
/// Review v2, C2: this test used to also assert a wrapped note's tail (`"plan-first checkout."`), pinning
/// a `.wrap(...)` that made the panel *less* reachable overall — at 80×24 it left exactly one term
/// (`HEAD`) visible, because wrapping without scroll turns truncated-but-present into absent. The wrap
/// was reverted and the gap recorded.
///
/// **That gap is closed** (RFC 023 F2): wrap and scroll landed together, and reachability is pinned by
/// the `80×24` tests further down this file rather than by a tail assertion here. This test keeps doing
/// its one job — the column padding — and deliberately does not also assert wrapped content, which is
/// what made it fragile the first time.
#[test]
fn glossary_pads_the_longest_term_without_colliding_into_its_prikk_column() {
    // **Taller than `draw`'s own roomy default**, for the reason that default exists: the Keys
    // section above the terminology grew again (RFC 058's `U`, then RFC 060's wrapping of the
    // longest key descriptions), and at 90x50 the first term now sits past the bottom -- which
    // would fail this test for the one thing it is not testing. Reachability at the real floor is
    // pinned by the tests further down, as review v2's C2 says.
    let text = draw_at(&Overlay::Glossary, 90, 70);
    assert!(text.contains("checkout / switch branch"));
    assert!(!text.contains("branchfocused"));
}

/// RFC 018 F1: the panel claimed stikk "never writes your repository" four lines above the `C`/`S`
/// keybindings that commit and seal — the false claim and its own refutation, in one screen. This pins
/// the *shape* of that defect rather than one string: if the key list ever again shows a mutating
/// keybinding, the header must not carry an absolute never-writes claim beside it. A future line could
/// say something else false; this cannot catch that. It can catch this exact defect recurring, and it
/// is the closest thing to pinning a claim this project has (RFC 018's "nothing pins a claim").
#[test]
fn glossary_never_writes_claim_cannot_stand_beside_mutating_keys() {
    let text = draw(&Overlay::Glossary);
    let shows_mutating_keys =
        text.contains("Commit worktree changes") && text.contains("Seal the active WAL");
    assert!(
        shows_mutating_keys,
        "the glossary should list commit and seal — if it does not, this test is vacuous"
    );
    assert!(!text.to_lowercase().contains("never writes"));
}

#[test]
fn ref_picker_marks_the_highlighted_ref_and_neutralizes_hostile_names() {
    let overlay = Overlay::RefPicker {
        refs: vec!["heads/main".into(), "heads/\u{1b}[2Jevil".into()],
        cursor: 0,
        unpublished_main: false,
        unpublished_current: false,
    };
    let text = draw(&overlay);
    assert!(text.contains("heads/main"));
    assert!(text.contains('▶'));
    assert!(!text.contains('\u{1b}'));
    assert!(
        text.contains("\\u001b"),
        "RFC 036: the ESC is written as its escape, not as U+FFFD — {text:?}"
    );
}

fn card(verbatim: &str, gloss: Option<&str>) -> RefusalCard {
    RefusalCard {
        verbatim: verbatim.into(),
        gloss: gloss.map(str::to_string),
        next_steps: vec![
            NextStep {
                label: "Choose another ref".into(),
                target: NextTarget::OpenView(Target::RefPicker),
            },
            NextStep {
                label: "Refresh".into(),
                target: NextTarget::Refresh,
            },
        ],
        glossary_codes: vec![],
    }
}

#[test]
fn refusal_shows_verbatim_gloss_and_next_steps() {
    let overlay = Overlay::Refusal {
        card: card(
            "ref \"heads/nope\" does not exist",
            Some("The ref may be mistyped."),
        ),
        cursor: 0,
    };
    let text = draw(&overlay);
    assert!(text.contains("prikk refused"));
    assert!(text.contains("does not exist")); // verbatim
    assert!(text.contains("mistyped")); // gloss, separate
    assert!(text.contains("What you can do"));
    assert!(text.contains("Choose another ref")); // a stikk-authored next-step
    assert!(text.contains("Refresh"));
}

/// Render `overlay` at a plain 80×24 `TestBackend` — the width review v2 measured the C1 failure at,
/// and the fixed height every "is the next-step still on screen" assertion in this file now uses
/// (review v2, C2: a render test needs at least one assertion about the **end** of the content, not
/// only its middle, since fragment matching alone cannot tell you what fell off the bottom).
fn draw_80x24(overlay: &Overlay) -> String {
    let backend = TestBackend::new(80, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|f| {
            render(
                overlay,
                None,
                &rows_for(overlay),
                &Palette::default(),
                &Scroll::default(),
                f,
                f.area(),
            )
        })
        .unwrap();
    buffer_text(terminal.backend().buffer())
}

/// The acceptance-critical render test review v2 (C1) asked for: v1's fix was correct in the data
/// model — `present()` already produced prikk's verbatim `detail` and stikk's own separate `gloss` —
/// but nothing checked what actually reached a cell, and `InlineGuidance`'s one-row, non-wrapping
/// banner cut the gloss off entirely at every realistic terminal width. This drives the *real*
/// `present()` (not a hand-built `RefusalCard`) and checks the gloss's key sentence in short fragments
/// rather than as one long contiguous string, since the fix makes it wrap across several rows (and
/// `buffer_text` joins rows with `\n`, so a long contiguous match would fail for the same reason
/// `seal_consent_shows_the_copy_and_the_unacknowledged_mark` checks fragments, not the whole string).
#[test]
fn trust_refusal_gloss_is_reachable_at_80_columns() {
    let err = StikkError::NotReady {
        detail:
            "invalid signature: maintainer signer key id different-maintainer is not trusted by \
                 policy"
                .to_string(),
    };
    let card = match present(&err, OperationContext::Other, None) {
        Presentation::RefusalOverlay(card) => card,
        other => panic!("expected RefusalOverlay, got {other:?}"),
    };
    let text = draw_80x24(&Overlay::Refusal { card, cursor: 0 });

    // prikk's own words, verbatim.
    assert!(text.contains("maintainer signer key id"));
    assert!(text.contains("is not trusted by policy"));
    // The key sentence RFC 016 §9 exists to deliver — reachable, in fragments a wrap point cannot
    // plausibly split (each is a single word or a short, tightly-bound phrase).
    assert!(text.contains("adopted"));
    // **RFC 083 decision 2.** This read `contains("object trust")` until prikk 0.65 withdrew the
    // wording the phrase belonged to: adopting a maintainer key is not confined to objects, and
    // the gloss now says so in the same place. The withdrawn phrase is refused as well, so a
    // revert cannot pass here.
    assert!(text.contains("changes to branches"));
    assert!(!text.contains("object trust"));
    assert!(text.contains("cannot verify"));
    assert!(text.contains("adoption"));
    assert!(text.contains("unknown"));
    // Attribution stays distinguishable: prikk's line is quoted, stikk's is separate prose below it —
    // not flattened into one run the way the v1 banner joined them with em-dashes.
    assert!(text.contains("prikk reported"));
    // C2, the acceptance-critical assertion this test was missing: the gloss being reachable is not
    // the same claim as the next-step being reachable — the one thing this card exists to make
    // actionable must also survive being on screen at all, at the very bottom of the content.
    assert!(text.contains("What you can do"));
    assert!(text.contains("Refresh"));
}

/// Review v2 C2's named regression: this exact shape has been shipping since 0.3.0. `SCHEMA_SKEW`'s
/// own real message plus its one next-step (`Upgrade prikk`) — the schema-skew and full-queue fixtures
/// below match `present/tests.rs`'s own captured messages, so this is the same content that crate's
/// tests already exercise for the *model*, now exercised for the *render*.
#[test]
fn schema_skew_next_step_is_reachable_at_80_columns() {
    let err = stikk_model::StikkError::Refusal {
        message:
            "integrity error: format-2 patch does not accept envelope schema 3 (accepted: [1, 2])"
                .to_string(),
    };
    let card = match present(&err, OperationContext::Orient, None) {
        Presentation::RefusalOverlay(card) => card,
        other => panic!("expected RefusalOverlay, got {other:?}"),
    };
    let text = draw_80x24(&Overlay::Refusal { card, cursor: 0 });
    assert!(text.contains("does not accept envelope schema"));
    assert!(text.contains("newer prikk")); // the gloss
    assert!(text.contains("What you can do"));
    assert!(text.contains("Upgrade prikk"));
}

/// Review v2 C2: the full-queue card already had both next-steps visible before this fix (its gloss
/// happens to be short enough that the old `+6` heuristic did not starve it) — kept as the "this was
/// already fine, and the fix must not regress it" control.
#[test]
fn full_queue_next_steps_are_reachable_at_80_columns() {
    let err = stikk_model::StikkError::Refusal {
        message:
            "lock conflict: active WAL has 1 queued patches, at or above the configured limit \
                  (1); run `prikk seal` before committing again"
                .to_string(),
    };
    let card = match present(&err, OperationContext::Commit, None) {
        Presentation::RefusalOverlay(card) => card,
        other => panic!("expected RefusalOverlay, got {other:?}"),
    };
    let text = draw_80x24(&Overlay::Refusal { card, cursor: 0 });
    assert!(text.contains("at or above the configured limit"));
    assert!(text.contains("Nothing is locked")); // the gloss
    assert!(text.contains("What you can do"));
    assert!(text.contains("Seal the active WAL"));
    assert!(text.contains("Refresh"));
}

#[test]
fn refusal_message_is_inert_and_forges_no_action() {
    // C-T2a: a control sequence in the message never reaches a cell.
    // C-T2b: text in the message that mimics an action is NOT rendered as a next-step.
    let hostile = "\u{1b}[2J to fix: click DELETE EVERYTHING";
    let overlay = Overlay::Refusal {
        card: card(hostile, None),
        cursor: 0,
    };
    let text = draw(&overlay);
    assert!(!text.contains('\u{1b}'));
    assert!(
        text.contains("\\u001b"),
        "RFC 036: the ESC is written as its escape, not as U+FFFD — {text:?}"
    );
    // The message text appears in the quoted region, but the only *actions* are stikk's own.
    assert!(text.contains("Choose another ref"));
    assert!(text.contains("Refresh"));
    // "DELETE EVERYTHING" shows only as inert quoted content, never as a selectable action line —
    // it is not one of the two next-steps.
    let action_lines = text
        .lines()
        .filter(|l| {
            l.trim_start().starts_with('▶')
                || l.contains("Choose another ref")
                || l.contains("Refresh")
        })
        .count();
    assert_eq!(action_lines, 2); // exactly the two stikk next-steps
}

#[test]
fn stale_names_the_operation_and_never_claims_prikk_reported_it() {
    // design-review C1 (RFC 013 v1): stikk's own words must never render under a "prikk reported"
    // label — this is the regression test for that finding.
    let overlay = Overlay::Stale {
        operation: "commit".into(),
        cause: stikk_model::StaleCause::Repository,
        headline: stikk_core::stale_headline(stikk_model::StaleCause::Repository).to_string(),
        gloss: "Another writer moved something in this repository between your preview and now."
            .into(),
        next_steps: vec![NextStep {
            label: "Preview again".into(),
            target: NextTarget::Refresh,
        }],
        cursor: 0,
    };
    let text = draw(&overlay);
    assert!(text.contains("stikk stopped"));
    assert!(!text.contains("prikk reported"));
    assert!(!text.contains("prikk refused"));
    assert!(text.contains("commit"));
    assert!(text.contains("Preview again"));
}

/// Review v3's "before you push" item: `render_stale` had the same pre-C2 sizing pattern as
/// `render_refusal` (a single `Paragraph` sized by `lines.len() + 6`, a logical-line count, not a
/// wrapped-row count) — it happened to survive at ordinary sizes only because this card's gloss is
/// always a fixed, stikk-authored constant, never lengthened by anything prikk sends. Confirmed
/// clipped at 80×12 before this fix (the review's own measurement); this is the regression test for it,
/// using the same two-region layout and the same fixed-size-backend pattern
/// `trust_refusal_gloss_is_reachable_at_80_columns` established.
#[test]
fn stale_next_step_is_reachable_at_80x12() {
    let overlay = Overlay::Stale {
        operation: "commit".into(),
        cause: stikk_model::StaleCause::Repository,
        headline: stikk_core::stale_headline(stikk_model::StaleCause::Repository).to_string(),
        gloss: "Another writer moved something in this repository between your preview and now."
            .into(),
        next_steps: vec![NextStep {
            label: "Preview again".into(),
            target: NextTarget::Refresh,
        }],
        cursor: 0,
    };
    let backend = TestBackend::new(80, 12);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|f| {
            render(
                &overlay,
                None,
                &rows_for(&overlay),
                &Palette::default(),
                &Scroll::default(),
                f,
                f.area(),
            )
        })
        .unwrap();
    let text = buffer_text(terminal.backend().buffer());
    assert!(text.contains("stikk stopped"));
    assert!(text.contains("What you can do"));
    assert!(text.contains("Preview again"));
}

#[test]
fn an_ordinary_refusal_still_says_prikk_reported() {
    // The other half of the C1 regression: splitting `Stale` out must not have broken the label an
    // actual prikk refusal still deserves.
    let overlay = Overlay::Refusal {
        card: card("ref \"heads/nope\" does not exist", None),
        cursor: 0,
    };
    let text = draw(&overlay);
    assert!(text.contains("prikk reported"));
}

fn viewer_readiness() -> stikk_model::Readiness {
    stikk_model::Readiness {
        author: RoleReadiness::NotReady,
        maintainer: stikk_model::RoleReadiness::NotReady,
        read_only: false,
        author_retired: false,
    }
}

/// A session whose **maintainer** key signs: the capability `Capability::derive` gives when both
/// keys are usable, which is RFC 090 F3's measured case.
fn maintainer_readiness() -> stikk_model::Readiness {
    stikk_model::Readiness {
        author: stikk_model::RoleReadiness::Known(stikk_model::Binding::Matches),
        maintainer: stikk_model::RoleReadiness::Known(stikk_model::Binding::Matches),
        read_only: false,
        author_retired: false,
    }
}

#[test]
fn palette_lists_every_tier_one_command_enabled_for_a_viewer() {
    let overlay = Overlay::Palette {
        filter: String::new(),
        cursor: 0,
        ref_focused: true,
        readiness: viewer_readiness(),
    };
    // **Taller than the default, because the palette now lists every action** (RFC 061 decision 1,
    // `FR-125`): 39 entries where it listed 13, so a content test needs room for them.
    let text = draw_at(&overlay, 90, 50);
    assert!(text.contains("Command palette"));
    assert!(text.contains("Open History"));
    // **Its key, from the catalog** — `Enter` opens the action list now (decision 3), so History is
    // found by name here and by `→` on a ref row.
    assert!(text.contains("Glossary & Help"));
    assert!(text.contains("[?]"));
    // Every tier-one action is unconditionally free — none of their lines carries a reason.
    for name in [
        "Open History",
        "Changes in the worktree",
        "Glossary & Help",
        "Quit",
    ] {
        let line = text
            .lines()
            .find(|l| l.contains(name))
            .unwrap_or_else(|| panic!("expected a line for {name}"));
        assert!(
            !line.contains("needs"),
            "{name} should not be disabled: {line:?}"
        );
    }
}

#[test]
fn palette_disables_commit_for_a_viewer_with_the_capability_gate_reason() {
    // RFC 014 §6: the palette and `confirm` must agree — this is the regression test for that.
    let overlay = Overlay::Palette {
        filter: "commit".into(),
        cursor: 0,
        ref_focused: true,
        readiness: viewer_readiness(),
    };
    let text = draw(&overlay);
    assert!(text.contains("Commit worktree changes"));
    assert!(text.contains("needs AUTHOR signing readiness"));
}

#[test]
fn palette_disables_commit_for_a_maintainer_whose_author_key_was_retired() {
    // RFC 090 decision 2, §2.5: the measured case — both keys usable, so the session is a
    // Maintainer and the capability offers authoring. The palette and `confirm` must still agree,
    // and they do because both ask `capability_gate`.
    let overlay = Overlay::Palette {
        filter: "commit".into(),
        cursor: 0,
        ref_focused: true,
        readiness: stikk_model::Readiness {
            author_retired: true,
            ..maintainer_readiness()
        },
    };
    // **Read across the wrap.** The palette's box has its own width, so a reason this long always
    // takes two rows; the words are what this test is about, so the rows are joined and the box's
    // own border glyph dropped. The wrapping itself is `text::wrap_indented`'s test.
    let flatten = |drawn: &str| {
        drawn
            .split_whitespace()
            .filter(|word| *word != "\u{2502}")
            .collect::<Vec<_>>()
            .join(" ")
    };
    let text = flatten(&draw(&overlay));
    assert!(text.contains("Commit worktree changes"));
    assert!(
        text.contains("commit is not available: this repository retired the author key"),
        "{text}"
    );

    // The run that fails the check: the same session with nothing retired offers it.
    let offered = Overlay::Palette {
        filter: "commit".into(),
        cursor: 0,
        ref_focused: true,
        readiness: maintainer_readiness(),
    };
    let offered = flatten(&draw(&offered));
    assert!(!offered.contains("retired the author key"), "{offered}");
}

#[test]
fn palette_disables_commit_under_read_only_even_with_author_keys_present() {
    let overlay = Overlay::Palette {
        filter: "commit".into(),
        cursor: 0,
        ref_focused: true,
        readiness: stikk_model::Readiness {
            author: RoleReadiness::Unknown,
            maintainer: stikk_model::RoleReadiness::NotReady,
            read_only: true,
            author_retired: false,
        },
    };
    let text = draw(&overlay);
    assert!(text.contains("read-only"));
}

#[test]
fn palette_filter_narrows_the_list() {
    let overlay = Overlay::Palette {
        filter: "history".into(),
        cursor: 0,
        ref_focused: true,
        readiness: viewer_readiness(),
    };
    let text = draw(&overlay);
    assert!(text.contains("Open History"));
    assert!(!text.contains("Quit")); // filtered out
}

#[test]
fn refusals_list_shows_remembered_messages() {
    let overlay = Overlay::Refusals {
        records: vec![RefusalRecord {
            verbatim: "ref does not exist".into(),
            class: "refusal",
            operation: OperationContext::LoadHistory,
            seq: 0,
        }],
        cursor: 0,
    };
    let text = draw(&overlay);
    assert!(text.contains("Recent refusals"));
    assert!(text.contains("ref does not exist"));
}

fn summary(target_ids: Vec<&str>, target_name: Option<&str>) -> ConfirmationSummary {
    ConfirmationSummary {
        operation: "Commit worktree changes".to_string(),
        target_ids: target_ids
            .into_iter()
            .map(stikk_core::TargetId::bare)
            .collect(),
        counts: vec![(stikk_core::CountKind::Patches, 3)],
        capability: Some(Capability::Author),
        consequence: "Queues patches for the next seal; nothing is sealed yet.".to_string(),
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

/// **The seal's card names what prikk does not call sound, above what it freezes** (RFC 090
/// decision 3, §3.3/§3.4).
///
/// One patch of each doubted kind: each keeps its row, prikk's own word under this front end's
/// label for whose word it is, and stikk's sentence under that. The patch that names no author key
/// has the sentence alone.
#[test]
fn the_cards_unsound_block_draws_every_row_in_prikks_word_and_stikks_sentence() {
    let mut summary = summary(vec!["heads/main"], None);
    let unsound = stikk_core::UnsoundPatches {
        heading: "prikk doesn't call the author's signature sound on 2 change(s) here. It seals \
                  them anyway; you decide."
            .to_string(),
        rows: vec![
            stikk_core::UnsoundPatch {
                row: "4a31438918ea  two".to_string(),
                word: Some("retired".to_string()),
                says: "It verifies, but the key that signed it was retired in this repository."
                    .to_string(),
            },
            stikk_core::UnsoundPatch {
                row: "71c62d0a05e5  three".to_string(),
                word: None,
                says: "It names no author key.".to_string(),
            },
        ],
    };
    summary.unsound = Some(unsound);
    summary.freezes = Some(stikk_core::FrozenPatches::Listed {
        rows: vec![
            "4a31438918ea  two".to_string(),
            "71c62d0a05e5  three".to_string(),
        ],
        foot: None,
    });
    let overlay = Overlay::Confirmation {
        summary: Box::new(summary),
        tier: Tier::Two,
        typed: String::new(),
        error: None,
    };
    // Tall and wide, so the list gives up nothing and every row is on the screen.
    let drawn = draw_at(&overlay, 120, 60);
    let flat = drawn
        .split_whitespace()
        .filter(|word| *word != "\u{2502}")
        .collect::<Vec<_>>()
        .join(" ");
    for said in [
        "prikk doesn't call the author's signature sound on 2 change(s) here.",
        "4a31438918ea two",
        "prikk reported: retired",
        "It verifies, but the key that signed it was retired in this repository.",
        "It names no author key.",
    ] {
        assert!(flat.contains(said), "{said:?} is not drawn:\n{drawn}");
    }
    // **No label over nothing**: the patch with no word of prikk's has one label above it, not two.
    assert_eq!(
        flat.matches("prikk reported:").count(),
        1,
        "only the row with prikk's word carries the label:\n{drawn}"
    );
    // **Above the inventory**: the heading comes before the frozen list's own rows.
    let heading = flat
        .find("prikk doesn't call")
        .expect("the heading is drawn");
    let listed = flat.rfind("71c62d0a05e5 three").expect("the list is drawn");
    assert!(heading < listed, "the doubt is met before the inventory");
}

#[test]
fn confirmation_restates_operation_targets_counts_and_consequence() {
    let overlay = Overlay::Confirmation {
        summary: Box::new(summary(vec!["heads/main"], None)),
        tier: Tier::Two,
        typed: String::new(),
        error: None,
    };
    let text = draw(&overlay);
    assert!(text.contains("Confirm"));
    assert!(text.contains("Commit worktree changes"));
    assert!(text.contains("heads/main"));
    assert!(text.contains("3 patches"));
    assert!(text.contains("Queues patches for the next seal"));
    assert!(text.contains("Enter to confirm"));
    // Tier 2/3 take a plain yes/no — no typed-input prompt.
    assert!(!text.contains("Type "));
}

#[test]
fn confirmation_tier_three_typed_shows_the_prompt_and_typed_input_so_far() {
    let overlay = Overlay::Confirmation {
        summary: Box::new(summary(vec!["heads/main"], Some("heads/main"))),
        tier: Tier::ThreeTyped,
        typed: "heads/ma".to_string(),
        error: None,
    };
    let text = draw(&overlay);
    assert!(text.contains("Type \"heads/main\""));
    assert!(text.contains("heads/ma")); // what has been typed so far
    assert!(!text.contains("Enter to confirm")); // that prompt is tier 2/3's, not this tier's
}

/// **The declined sentence is drawn on the card, beside what was typed** (RFC 013 §4, and RFC 079
/// Handoff C §0.4).
///
/// **The sentence is core's own**, taken from `judge_evidence` rather than written out here: this
/// test used to hand-type it, and a change to core's words would have left it passing while the
/// card drew something else. **No golden frame changes for §0.4** — what changed is which field
/// the program sets, and this card's drawing of that field is what it always was.
#[test]
fn confirmation_shows_an_inline_declined_error_not_a_separate_popup() {
    // Core's refusal of a wrong name, asked for as the program now asks for it.
    let declined = stikk_core::judge_evidence(
        &a_typed_preview(),
        &stikk_core::Evidence::TypedName("wrong".to_string(), stikk_core::Seen::WholeCard),
    )
    .expect_err("a wrong name is declined");
    let stikk_model::StikkError::Declined { detail } = &declined else {
        panic!("expected Declined, got {declined:?}");
    };

    let overlay = Overlay::Confirmation {
        summary: Box::new(summary(vec!["heads/main"], Some("heads/main"))),
        tier: Tier::ThreeTyped,
        typed: "wrong".to_string(),
        error: Some(detail.clone()),
    };
    let text = draw(&overlay);
    let flat = joined(&text);
    assert!(
        flat.contains("was not confirmed as this tier requires"),
        "core's own sentence is on the card; it says:\n{text}"
    );
    // **And what was typed is still there**, which is the other half of §0.4: the reader does not
    // retype the name to find out what was wrong with it.
    assert!(
        flat.contains("wrong"),
        "what was typed is kept; it says:\n{text}"
    );
    // Still the one overlay — the error is a line inside it, not a second title/overlay.
    assert_eq!(text.matches("Confirm").count(), 1);
}

/// A tier-three-typed preview whose target name is `heads/main`, for core's own judgment.
fn a_typed_preview() -> stikk_core::PreviewToken {
    let backend = stikk_prikk::NullBackend::supported();
    let (_, token) = stikk_core::preview(
        &backend,
        std::path::Path::new("/r"),
        stikk_core::Intent {
            category: stikk_model::RequestCategory::Trust,
            operation: "test-op",
        },
        || {
            let mut summary = summary(vec!["heads/main"], Some("heads/main"));
            summary.target_name = Some("heads/main".to_string());
            Ok(((), summary))
        },
    )
    .expect("the fixture previews");
    token
}

#[test]
fn confirmation_hostile_target_id_and_target_name_render_inert() {
    // C-T4e: a ConfirmationSummary is built from prikk-authoritative values that a hostile
    // repository could still shape (a ref name, say) — neither may forge chrome nor escape the pane.
    let hostile_id = "heads/\u{1b}[2Jevil";
    let overlay = Overlay::Confirmation {
        summary: Box::new(summary(vec![hostile_id], Some(hostile_id))),
        tier: Tier::ThreeTyped,
        typed: String::new(),
        error: None,
    };
    let text = draw(&overlay);
    assert!(!text.contains('\u{1b}'));
    assert!(
        text.contains("\\u001b"),
        "RFC 036: the ESC is written as its escape, not as U+FFFD — {text:?}"
    );
}

#[test]
fn confirmation_hostile_typed_input_also_renders_inert() {
    let overlay = Overlay::Confirmation {
        summary: Box::new(summary(vec!["heads/main"], Some("heads/main"))),
        tier: Tier::ThreeTyped,
        typed: "\u{1b}[2Jpasted".to_string(),
        error: None,
    };
    let text = draw(&overlay);
    assert!(!text.contains('\u{1b}'));
}

#[test]
fn commit_message_below_0_32_says_the_message_is_not_persisted() {
    let overlay = Overlay::CommitMessage {
        reff: "heads/main".to_string(),
        typed: "fix the thing".to_string(),
        messages_persist: false,
    };
    let text = draw(&overlay);
    assert!(text.contains("Commit message"));
    assert!(text.contains("heads/main"));
    assert!(text.contains("required"));
    assert!(text.contains("does not yet persist"));
    assert!(text.contains("fix the thing"));
}

#[test]
fn commit_message_at_0_32_says_the_message_is_stored() {
    // RFC 015 F2: `UD-01` retires at 0.32 — the copy must not keep asserting the old claim.
    let overlay = Overlay::CommitMessage {
        reff: "heads/main".to_string(),
        typed: "fix the thing".to_string(),
        messages_persist: true,
    };
    let text = draw(&overlay);
    assert!(text.contains("is stored"));
    assert!(!text.contains("does not yet persist"));
}

#[test]
fn commit_message_hostile_ref_and_typed_text_render_inert() {
    let overlay = Overlay::CommitMessage {
        reff: "heads/\u{1b}[2Jevil".to_string(),
        typed: "\u{1b}[2Jpasted".to_string(),
        messages_persist: false,
    };
    let text = draw(&overlay);
    assert!(!text.contains('\u{1b}'));
    assert!(
        text.contains("\\u001b"),
        "RFC 036: the ESC is written as its escape, not as U+FFFD — {text:?}"
    );
}

fn commit_result(notes: Vec<&str>) -> stikk_prikk::CommitResult {
    stikk_prikk::CommitResult {
        baseline_ref: "heads/main".to_string(),
        patch_id: "a".repeat(64),
        wal_sequence: 1,
        operations: 1,
        referenced_blobs: 1,
        text_edits: 0,
        changes: vec![stikk_prikk::CommitChange {
            operation: "create-file".to_string(),
            path: "a.txt".to_string(),
        }],
        notes: notes.into_iter().map(str::to_string).collect(),
    }
}

#[test]
fn commit_result_shows_the_patch_id_counts_changes_and_every_note_verbatim() {
    let overlay = Overlay::CommitResult {
        result: commit_result(vec![
            "note: multi-operation text diff minimization … remain later increments",
            "note: the message is validated but not stored -- it will not appear in `prikk log`",
        ]),
    };
    let text = draw(&overlay);
    assert!(text.contains("Commit recorded"));
    assert!(text.contains(&"a".repeat(64)));
    assert!(text.contains("create-file"));
    assert!(text.contains("a.txt"));
    assert!(text.contains("multi-operation text diff minimization"));
    assert!(text.contains("message is validated but not stored"));
}

#[test]
fn commit_result_with_no_message_fate_note_shows_only_the_note_present() {
    // RFC 014's own found-a-contradiction case: a real prikk 0.32.0 prints only one note.
    let overlay = Overlay::CommitResult {
        result: commit_result(vec!["note: multi-operation text diff minimization"]),
    };
    let text = draw(&overlay);
    assert!(text.contains("multi-operation text diff minimization"));
    assert!(!text.contains("message is validated but not stored"));
}

#[test]
fn commit_result_hostile_patch_id_and_path_render_inert() {
    let mut result = commit_result(vec![]);
    result.patch_id = "\u{1b}[2Jevil".to_string();
    result.changes[0].path = "\u{1b}[2Jpwned.txt".to_string();
    let overlay = Overlay::CommitResult { result };
    let text = draw(&overlay);
    assert!(!text.contains('\u{1b}'));
    assert!(
        text.contains("\\u001b"),
        "RFC 036: the ESC is written as its escape, not as U+FFFD — {text:?}"
    );
}

#[test]
fn seal_consent_shows_the_copy_and_the_unacknowledged_mark() {
    let overlay = Overlay::SealConsent {
        reff: "heads/main".to_string(),
        acknowledged: false,
    };
    let text = draw(&overlay);
    assert!(text.contains("Before you seal"));
    // The full copy wraps across several rows in the fixed-width render, so `buffer_text`'s row-joined
    // output does not contain it as one contiguous substring — checked in fragments instead, the same
    // way other long-text render tests here check distinguishing substrings, not exact whole strings.
    assert!(text.contains("independent audit"));
    assert!(text.contains("cannot be undone"));
    assert!(text.contains("[ ]"));
    assert!(!text.contains("[x]"));
    // RFC 016 §8: Enter must not read as ready to go while unacknowledged.
    assert!(text.contains("Space to acknowledge"));
    assert!(!text.contains("Enter to seal"));
}

#[test]
fn seal_consent_shows_the_acknowledged_mark_and_enter_hint() {
    let overlay = Overlay::SealConsent {
        reff: "heads/main".to_string(),
        acknowledged: true,
    };
    let text = draw(&overlay);
    assert!(text.contains("[x]"));
    assert!(!text.contains("[ ]"));
    assert!(text.contains("Enter to seal"));
}

#[test]
fn seal_consent_hostile_ref_renders_inert() {
    let overlay = Overlay::SealConsent {
        reff: "heads/\u{1b}[2Jevil".to_string(),
        acknowledged: false,
    };
    let text = draw(&overlay);
    assert!(!text.contains('\u{1b}'));
    assert!(
        text.contains("\\u001b"),
        "RFC 036: the ESC is written as its escape, not as U+FFFD — {text:?}"
    );
}

fn seal_result(notes: Vec<&str>) -> stikk_prikk::SealResult {
    stikk_prikk::SealResult {
        patches: 2,
        block_id: "b".repeat(64),
        reff: "heads/main".to_string(),
        ref_state: "c".repeat(64),
        notes: notes.into_iter().map(str::to_string).collect(),
    }
}

#[test]
fn seal_result_shows_the_block_id_ref_state_and_every_note_verbatim() {
    let overlay = Overlay::SealResult {
        result: seal_result(vec!["note: audit plugins remain later PRs"]),
    };
    let text = draw(&overlay);
    assert!(text.contains("Sealed"));
    assert!(text.contains(&"b".repeat(64)));
    assert!(text.contains(&"c".repeat(64)));
    assert!(text.contains("patches 2"));
    assert!(text.contains("audit plugins remain later PRs"));
}

#[test]
fn seal_result_hostile_block_id_and_ref_render_inert() {
    let mut result = seal_result(vec![]);
    result.block_id = "\u{1b}[2Jevil".to_string();
    result.reff = "heads/\u{1b}[2Jpwned".to_string();
    let overlay = Overlay::SealResult { result };
    let text = draw(&overlay);
    assert!(!text.contains('\u{1b}'));
    assert!(
        text.contains("\\u001b"),
        "RFC 036: the ESC is written as its escape, not as U+FFFD — {text:?}"
    );
}

// ---------------------------------------------------------------------------------------------
// RFC 023 F2 — wrap, scroll and the code explanations, proven **reachable** at 80×24.
//
// `MIN_WIDTH`×`MIN_HEIGHT` is not an arbitrary small size here. RFC 018 shipped wrapping without
// scroll and reverted it because at exactly this size it left **one of eleven** terminology entries
// readable. Every assertion below is at 80×24 for that reason: the fix has to hold where the
// regression happened, not where there is room to spare.
//
// **Acceptance is reachability, not existence.** Asserting that a wrapped explanation's *opening*
// words appear passes on truncated content — that is how RFC 016's C2 survived its own first fix — so
// these assert **closing** words, and the **last** entry rather than a middle one.
// ---------------------------------------------------------------------------------------------

/// The whole panel does not fit at 80×24 — which is the premise of everything below it. If this ever
/// fails because the content shrank, the scroll tests are passing for the wrong reason.
#[test]
fn the_glossary_does_not_fit_at_80x24_which_is_why_it_scrolls() {
    let (scroll, text) = glossary_scrolled(0, 80, 24);
    // **The title says where, and the foot line says which key** (RFC 060 decision 3, held by review
    // v1 C1). It used to say both in the title, which is the second idiom trap 4 removed — and the
    // key is still named *from this panel*, which is what `NFR-A03` asks.
    assert!(
        text.contains("lines 1–"),
        "the title must say where the reader is when something is hidden:\n{text}"
    );
    assert!(
        text.contains("↓ more below"),
        "and the foot line must name the key (NFR-A03):\n{text}"
    );
    assert!(
        !text.contains("↑/↓ to scroll"),
        "but not twice, in two idioms:\n{text}"
    );
    // Unscrolled, the top is showing and the end is not.
    assert!(text.contains("Keys"), "{text}");
    assert!(!scroll.more_above(), "nothing is scrolled off the top yet");
    assert!(!scroll.at_end(), "and the end is not on screen");
}

/// `NFR-A03`: the key that scrolls this panel is discoverable **from this panel**, which is where a
/// user looks. The Keys section lists itself.
#[test]
fn the_glossary_lists_its_own_scroll_key() {
    let (_, text) = glossary_scrolled(0, 80, 24);
    // **The catalog's own words** (RFC 061 decision 6): `app.move` is *move the selection*, and in a
    // card that is reading on (RFC 060 decision 3) — one entry, named once.
    assert!(text.contains("Move the selection"), "{text}");
    assert!(text.contains("↑ ↓ or k j"), "{text}");
}

/// **The last terminology entry is reachable by scrolling** — the exact thing RFC 018's revert says
/// was lost, asserted at the exact size it was lost at.
#[test]
fn the_last_terminology_entry_is_reachable_by_scrolling_at_80x24() {
    let last = stikk_core::glossary::terminology()
        .last()
        .expect("terminology is not empty");
    let (hit, bottom) = scan_glossary_down(80, 24, |screen| flattened(screen).contains(last.git));
    assert!(
        hit.is_some(),
        "the last terminology entry ({:?}) must be reachable at 80x24; RFC 018's revert exists \
         because it was not. Bottom of the panel:\n{bottom}",
        last.git
    );
}

/// **An explanation's closing words appear on screen** — not its opening, which a truncated render
/// would also show.
#[test]
fn a_code_explanations_closing_words_are_reachable_at_80x24() {
    let entry = stikk_core::glossary::code_entries()
        .last()
        .expect("code entries are not empty");
    // The last handful of words of the last entry: the furthest text in the panel.
    let closing: Vec<&str> = entry.explanation.split_whitespace().rev().take(4).collect();
    let closing: String = closing.into_iter().rev().collect::<Vec<_>>().join(" ");

    // The text is wrapped, so the closing words may straddle a line break.
    let (hit, bottom) = scan_glossary_down(80, 24, |screen| flattened(screen).contains(&closing));
    assert!(
        hit.is_some(),
        "the closing words of the last code explanation ({closing:?}) must be reachable at 80x24 — \
         these entries shipped authored, tested and rendered nowhere until RFC 023 F2. \
         Bottom of the panel:\n{bottom}"
    );
}

/// The clamp holds: scrolling past the end parks at the end and stays there, and ↑ moves immediately
/// rather than spending presses undoing invisible ones.
#[test]
fn scrolling_past_the_end_parks_rather_than_banking_presses() {
    let (scroll, at_bottom) = glossary_scrolled(400, 80, 24);
    let overlay = Overlay::Glossary;
    assert!(scroll.more_above(), "the panel must have scrolled at all");
    assert!(scroll.at_end(), "and it must be parked at its end");

    // One more press, then a render: the clamp puts it straight back.
    scroll_one(&scroll, 1);
    let again = draw_scrolled(&overlay, &scroll, 80, 24);
    assert!(
        scroll.at_end(),
        "the clamp must write the parked value back"
    );
    assert_eq!(again, at_bottom, "and the screen must not have moved");

    // So a single ↑ visibly moves, instead of being swallowed.
    scroll_one(&scroll, -1);
    let up_one = draw_scrolled(&overlay, &scroll, 80, 24);
    assert_ne!(up_one, at_bottom, "one press up must move the screen");
}

/// A terminal tall enough for everything cannot scroll at all, and says so by not offering to.
///
/// **The height is "taller than the panel", not a number with meaning.** The Glossary grows with
/// every entry — RFC 063's three publication entries took it past 200 rows, which is what this
/// test was drawn at — so it is set well clear of the content rather than just above it.
#[test]
fn a_tall_terminal_does_not_scroll_and_does_not_advertise_scrolling() {
    let overlay = Overlay::Glossary;
    let scroll = Scroll::default();
    let text = draw_scrolled(&overlay, &scroll, 90, 400);
    assert!(!text.contains("to scroll"), "nothing to scroll to:\n{text}");
    assert!(!text.contains("more below"), "nor a foot line:\n{text}");
    // Five presses against a panel that fits: the clamp pins it at the top.
    for _ in 0..5 {
        scroll_one(&scroll, 1);
    }
    let after = draw_scrolled(&overlay, &scroll, 90, 400);
    assert!(
        !scroll.more_above(),
        "the clamp must pin a fitting panel at the top"
    );
    assert_eq!(text, after);
}

/// **Every** code entry is reachable, not just the last one.
///
/// The point of F2 is that `code_entries()` had zero call sites and nobody noticed for two releases.
/// Asserting one entry would restore exactly that exposure for the next entry added — so this walks the
/// whole panel once and requires every shipped entry's code, title and explanation-ending to appear
/// somewhere in it.
#[test]
fn every_code_entry_is_reachable_at_80x24() {
    // One pass down the panel, keeping every screen.
    let overlay = Overlay::Glossary;
    let scroll = Scroll::default();
    let mut seen = flattened(&draw_scrolled(&overlay, &scroll, 80, 24));
    while !scroll.at_end() {
        scroll_one(&scroll, 1);
        let screen = draw_scrolled(&overlay, &scroll, 80, 24);
        seen.push(' ');
        seen.push_str(&flattened(&screen));
    }

    let entries = stikk_core::glossary::code_entries();
    assert!(
        entries.len() >= 6,
        "sanity: {} entries found",
        entries.len()
    );
    for entry in entries {
        assert!(
            seen.contains(entry.code),
            "code not reachable: {:?}",
            entry.code
        );
        assert!(
            seen.contains(entry.title),
            "title not reachable: {:?}",
            entry.title
        );
        // The tail of the explanation, so a truncated render cannot pass.
        let closing: String = entry
            .explanation
            .split_whitespace()
            .rev()
            .take(4)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            seen.contains(&closing),
            "the end of {:?}'s explanation is not reachable: {closing:?}",
            entry.code
        );
    }
}

// ---------------------------------------------------------------------------------------------
// RFC 023 Handoff B (F3) — the signing key id on a confirmation.
//
// `FL-05` step 5 has required this since before 0.4.0: the confirmation shows `Consumes: AUTHOR`, a
// **capability**, where the requirement asks for the **key id** that will sign. `FL-06` asks the same
// of seal, as amended by this handoff.
//
// Everything below is at **80×24** and asserts the id's **actual text** — not that some field is
// non-empty, which passes on a rendering that puts the id nowhere a user can see.
// ---------------------------------------------------------------------------------------------

/// A summary with a signing id, for the role named.
fn summary_with_key_id(
    operation: &str,
    capability: Capability,
    key_id: Option<&str>,
) -> ConfirmationSummary {
    ConfirmationSummary {
        operation: operation.to_string(),
        target_ids: vec![stikk_core::TargetId::bare("heads/main")],
        counts: vec![(stikk_core::CountKind::Patches, 3)],
        capability: Some(capability),
        consequence: "Queues patches for the next seal; nothing is sealed yet.".to_string(),
        target_name: None,
        signing_key_id: key_id.map(str::to_string),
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

fn confirmation_at_80x24(summary: ConfirmationSummary, tier: Tier) -> String {
    draw_at(
        &Overlay::Confirmation {
            summary: Box::new(summary),
            tier,
            typed: String::new(),
            error: None,
        },
        80,
        24,
    )
}

#[test]
fn commits_confirmation_names_the_author_key_id_at_80x24() {
    let text = confirmation_at_80x24(
        summary_with_key_id(
            "Commit worktree changes",
            Capability::Author,
            Some("alice-2026"),
        ),
        Tier::Two,
    );
    assert!(text.contains("Signing key id"), "{text}");
    // The id's own text, on screen, at the smallest terminal stikk supports.
    assert!(text.contains("alice-2026"), "{text}");
    // The capability line stays: which role is consumed and which key signs are different facts, and
    // `FL-05` step 5 asks for the second **in addition to** the first.
    assert!(text.contains("Consumes: AUTHOR"), "{text}");
}

/// **`Tier::Three`, because that is seal's tier.**
///
/// v1 of this test built `Tier::ThreeTyped` and passed — the id row renders identically at both, so the
/// assertion was true about a screen the product never shows. Seal's `Intent` carries
/// `RequestCategory::Publication`, and `RequestCategory::tier` maps `Publication | Materialization`
/// to `Tier::Three`; `ThreeTyped` is `Trust | Recovery`, neither of which any built operation
/// constructs.
/// RFC 016 decision 3 ruled seal untyped in as many words — *"two deliberate acts, not three"* — so a
/// typed seal confirmation is precisely the thing that decision forbade.
///
/// A render fixture that is plausible, asserts truly, and depicts something the product does not do is
/// RFC 017 F2's defect wearing a test's clothes. Named for seal, so it renders seal's.
#[test]
fn seals_confirmation_names_the_maintainer_key_id_at_80x24() {
    let text = confirmation_at_80x24(
        summary_with_key_id(
            "Seal the active WAL",
            Capability::Maintainer,
            Some("release-key"),
        ),
        Tier::Three,
    );
    assert!(text.contains("Signing key id"), "{text}");
    assert!(text.contains("release-key"), "{text}");
    assert!(text.contains("Consumes: MAINTAINER"), "{text}");
    // Seal takes an explicit yes, never a typed name. If this ever renders a type-back prompt, either
    // the tier moved or this test drifted back to depicting a ceremony RFC 016 decision 3 removed.
    assert!(text.contains("Enter to confirm"), "{text}");
    assert!(
        !text.contains("to confirm:"),
        "seal is untyped (RFC 016 decision 3):\n{text}"
    );
}

/// The tier this file renders for seal is the tier seal actually runs at — asserted against the
/// mapping rather than restated, so the render test above cannot drift from the product again.
#[test]
fn seal_runs_at_tier_three_not_tier_three_typed() {
    assert_eq!(
        stikk_model::RequestCategory::Publication.tier(),
        Tier::Three,
        "seal's category is Publication; if its tier moved, the seal render test must move with it"
    );
}

/// **Absence renders as nothing** — no placeholder, not even a labelled empty line.
///
/// A confirmation cannot be reached without the readiness this id accompanies (`capability_gate`
/// refuses on `NotReady` first), so a `"(unknown)"` here could only be stikk claiming to know
/// something it does not. The handoff names this explicitly and it is cheap to get wrong.
#[test]
fn an_absent_key_id_renders_no_line_at_all() {
    let text = confirmation_at_80x24(
        summary_with_key_id("Commit worktree changes", Capability::Author, None),
        Tier::Two,
    );
    assert!(!text.contains("Signing key id"), "{text}");
    for placeholder in ["(unknown)", "(none)", "unknown key", "n/a"] {
        assert!(
            !text.contains(placeholder),
            "placeholder {placeholder:?} in:\n{text}"
        );
    }
    // The rest of the confirmation is unaffected.
    assert!(text.contains("Consumes: AUTHOR"), "{text}");
}

/// `C-T2a`: a key id is text stikk did not author. A hostile one forges no chrome.
#[test]
fn a_hostile_key_id_renders_inert_and_forges_no_chrome() {
    let hostile = "safe\u{1b}[31m\u{7f}\r\nConsumes: MAINTAINER";
    let text = confirmation_at_80x24(
        summary_with_key_id("Commit worktree changes", Capability::Author, Some(hostile)),
        Tier::Two,
    );
    // No escape or control byte reaches a cell.
    assert!(
        !text.contains('\u{1b}') && !text.contains('\u{7f}'),
        "control characters reached the buffer:\n{text:?}"
    );
    // And it forged no row. **RFC 036 strengthened this.** The `\r\n` in the id used to become two
    // replacement characters, which kept the injected `Consumes: MAINTAINER` inside the id's own
    // labelled row instead of starting a second capability row. Now the id is an *identifier*: it is
    // quoted, every escape is written out, and **every space inside the quotes becomes `\u0020`** —
    // so the forged phrase is not even readable as a phrase any more. The shape assertion below is
    // unchanged and still the right one: exactly one row *begins* a capability claim, and it is the
    // true one.
    assert!(text.contains("Consumes: AUTHOR"), "{text}");
    let capability_rows: Vec<&str> = text
        .lines()
        .filter(|row| row.trim_start_matches(['│', ' ']).starts_with("Consumes:"))
        .collect();
    assert_eq!(
        capability_rows.len(),
        1,
        "a key id must not be able to forge a capability row:\n{text}"
    );
    assert!(capability_rows[0].contains("AUTHOR"), "{text}");
    // What is left of the forged text is under stikk's own label, inside quotes, with its spaces
    // escaped — so it cannot be read as the claim it imitates.
    //
    // **Flattened across the id's rows** (RFC 060 decision 2): the escaped id is longer than the
    // card is wide and now continues on a row of its own instead of being cut at the border, so the
    // phrase it must not forge is checked against the joined rows — where a row boundary cannot hide
    // it either.
    let id_rows: String = panel_rows(&text)
        .into_iter()
        .skip_while(|row| !row.contains("Signing key id:"))
        .take_while(|row| !row.trim().is_empty())
        .enumerate()
        // The first row keeps its label; a continuation's hanging indent comes off, so the joined
        // text is the value as a reader reads it down the card.
        .map(|(at, row)| {
            if at == 0 {
                row.trim_end().to_string()
            } else {
                row.trim().to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("");
    assert!(
        !id_rows.contains("Consumes: MAINTAINER"),
        "the forged phrase must not survive as a phrase: {id_rows:?}"
    );
    assert!(
        id_rows.contains("Consumes:\\u0020MA"),
        "it survives only as escaped identifier text: {id_rows:?}"
    );
    assert!(
        id_rows.contains("\\r\\n"),
        "the CR LF takes JSON's short escapes, the same spelling Patch detail uses: {id_rows:?}"
    );
}

// =============================================================================================
// RFC 024 §4 — the overlay sizing gate.
//
// **This is the half of the increment that matters.** RFC 016 C2 found the clipping defect in
// `render_refusal`, fixed it correctly, and the fix reached three of fourteen renderers. Eleven kept
// guessing, and two of them shipped live defects: seal's confirmation never showed `Enter to confirm`
// on the path every user takes, and the ref picker clipped its own cursor. A gate is what turns "we
// fixed the instance" into "the class cannot come back".
//
// **Two assertions**, ruled in RFC 024's Q1:
//
//   1. **No silent clipping.** Either the last content row is on screen, or the render says there is
//      more — the Glossary's `— rows 1–20 of 128` idiom, now shared by `Panel` and `ListPanel`.
//      Clipped-and-honest is fine; clipped-and-quiet is the defect.
//   2. **A cursor is always visible.** Where an overlay has a selection, the selected row is on screen
//      at *every* cursor position. No "or an indicator" clause: a hidden selection has no honest form.
//
// **The tripwire is `coverage()` below**, an exhaustive `match` over `Overlay` with no `_` arm.
// `Overlay` is not `#[non_exhaustive]`, so a fourteenth variant **fails to compile** until someone
// comes here and says what it is. That is RFC 022 §7b's shape — the only mechanism this project has
// that catches the architect as readily as the implementer.
//
// **Every case is built oversized.** A gate fed short fixtures passes while asserting nothing, which
// is the failure mode every render test here has had to be proven against. `cases()` builds content
// that exceeds an 80×24 viewport, and `the_gate_is_fed_content_that_actually_overflows` refuses to let
// that quietly stop being true.
// =============================================================================================

/// What the gate needs to know about one variant, decided by an **exhaustive match** so a new variant
/// cannot slip past uncovered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Coverage {
    /// A selectable list: assertion 2 applies, over this many entries.
    Selectable(usize),
    /// Content with no selection: assertion 1 only.
    NoSelection,
    /// Fixed-size and structurally unable to overflow — assertion 1 holds trivially, and the reason is
    /// stated here rather than left as an absence.
    CannotOverflow,
}

/// The exhaustive match. **Adding an `Overlay` variant breaks the build here until it is covered.**
fn coverage(overlay: &Overlay) -> Coverage {
    match overlay {
        // Scrolls with an offset and advertises its position in the title (RFC 023 F2). Not a
        // selection — the keys move a viewport, not a cursor — so assertion 2 does not apply.
        Overlay::Glossary => Coverage::NoSelection,
        // One short line in a fixed 3-row box. It has no content that can grow.
        Overlay::Loading { .. } => Coverage::CannotOverflow,
        Overlay::Operations { operations } => {
            let _ = operations;
            Coverage::NoSelection
        }
        Overlay::RefPicker { refs, .. } => Coverage::Selectable(refs.len()),
        Overlay::Refusal { card, .. } => Coverage::Selectable(card.next_steps.len()),
        Overlay::Stale { next_steps, .. } => Coverage::Selectable(next_steps.len()),
        // A content card: the refused paths are prose, the next steps are text, nothing is selected
        // (RFC 027 decision 5). One entry per refused path, so it grows with the worktree.
        Overlay::CommitWouldRefuse { .. } => Coverage::NoSelection,
        // RFC 034 §5: the same shape for a refused declaration — prose and a close affordance, with no
        // cursor to move.
        Overlay::CommitWouldRefuseDeclarations { .. } => Coverage::NoSelection,
        Overlay::Palette { filter, .. } => {
            Coverage::Selectable(stikk_core::actions::matching(filter).len())
        }
        // RFC 061 decision 3: one entry per action, the cursor on one of them.
        Overlay::ActionList { entries, .. } => Coverage::Selectable(entries.len()),
        Overlay::Refusals { records, .. } => Coverage::Selectable(records.len()),
        Overlay::Confirmation { .. } => Coverage::NoSelection,
        Overlay::CommitMessage { .. } => Coverage::NoSelection,
        Overlay::CommitResult { .. } => Coverage::NoSelection,
        // RFC 058 decision 5: a prompt, like the commit message's -- prose and one typed value,
        // which wraps rather than being cut.
        Overlay::UndoMessage { .. } => Coverage::NoSelection,
        // RFC 058 decision 5: prikk's own commit lines and stikk's next step. The count is
        // prikk's, so it grows with the undo.
        Overlay::UndoRecorded { .. } => Coverage::NoSelection,
        // RFC 058 decision 6: one row per path the undo changed, which grows with the block it
        // was undoing.
        Overlay::UndoStopped { .. } => Coverage::NoSelection,
        Overlay::SealConsent { .. } => Coverage::NoSelection,
        Overlay::SealResult { .. } => Coverage::NoSelection,
        // RFC 044 decision 5: a prompt. Its prose is fixed and its input is one row; the affordance
        // region holds both, so there is nothing selectable and nothing that grows without bound.
        Overlay::RefName { .. } | Overlay::TagMessage { .. } => Coverage::NoSelection,
        // RFC 050 decisions 3 and 5: the same shape, for a path. Prose is fixed and the input
        // is one row, which the affordance region holds with the footer.
        Overlay::BundlePath { .. } | Overlay::ExportPath { .. } => Coverage::NoSelection,
        // RFC 053 decision 4: the same shape again, for a destination path.
        Overlay::SavePath { .. } => Coverage::NoSelection,
        // RFC 056 decision 2: two prompts, each one typed value and prose. No cursor.
        Overlay::TrustPublicKey { .. } | Overlay::TrustKeyId { .. } => Coverage::NoSelection,
        // RFC 056 decision 4: a content card with no confirmation at all, and nothing to select.
        Overlay::TrustConflict { .. } => Coverage::NoSelection,
        // RFC 056 decision 1: prikk's lines and stikk's pointer -- content that can grow.
        Overlay::TrustResult { .. } => Coverage::NoSelection,
        // RFC 053 decision 6: a content card of stikk's own two sentences at most. Treated as
        // content that can grow, like every other result card here.
        Overlay::SaveResult { .. } => Coverage::NoSelection,
        // RFC 044 decision 8: a content card. prikk prints four lines at most today, but the count
        // is prikk's, not stikk's, so it is treated as content that can grow.
        Overlay::RefWriteResult { .. } => Coverage::NoSelection,
        // RFC 045 decision 8: a content card carrying prikk's two streams. Four lines today, but
        // the count is prikk's, so it is treated as content that can grow.
        Overlay::SwitchResult { .. } => Coverage::NoSelection,
        // RFC 047 decision 6: a content card carrying prikk's merge lines and stikk's one
        // sentence. The count is prikk's, so it can grow.
        Overlay::MergeResult { .. } => Coverage::NoSelection,
        // RFC 050 decision 4: a content card carrying prikk's import lines and stikk's one
        // sentence. Six lines today, but the count is prikk's, so it can grow.
        // RFC 050 decisions 4 and 5: content cards carrying prikk's lines. The counts are
        // prikk's, so both are treated as content that can grow.
        Overlay::ImportResult { .. } | Overlay::ExportResult { .. } => Coverage::NoSelection,
    }
}

/// One gate case: a name, a builder taking a cursor position, and the text of the row that must be
/// reachable for assertion 1.
struct Case {
    name: &'static str,
    build: Box<dyn Fn(usize) -> Overlay>,
    /// A distinctive fragment of the **last** content row. Assertion 1 requires this on screen unless
    /// the render advertises that it is showing only part of its content.
    last_row: String,
    /// For a selectable case, the text of entry `i`, so assertion 2 can find the selected row.
    entry: Option<Box<dyn Fn(usize) -> String>>,
}

fn long_refs(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("heads/branch-{i:03}")).collect()
}

/// The real seal consequence — `RoleReadiness::Unknown`, the only value any supported prikk can
/// produce (RFC 016 F3), and therefore the text every user actually sees. This is the string that made
/// RFC 024 F1 a shipped defect.
const SEAL_CONSEQUENCE: &str = "Freezes the active WAL's queued patches into a new, MAINTAINER-signed \
     block. This does not promise success. A trust refusal is possible here — stikk cannot verify key \
     adoption on any supported prikk, before or after this attempt.";

fn gate_summary(consequence: &str) -> ConfirmationSummary {
    ConfirmationSummary {
        operation: "Seal the active WAL".to_string(),
        target_ids: vec![stikk_core::TargetId::bare("heads/main")],
        counts: vec![(stikk_core::CountKind::Patches, 3)],
        capability: Some(Capability::Maintainer),
        consequence: consequence.to_string(),
        target_name: None,
        signing_key_id: Some("dev-maintainer".to_string()),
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

fn cases() -> Vec<Case> {
    let long_note = "note: a long trailing note from prikk, repeated so that this card cannot fit \
                     inside an eighty by twenty-four terminal without either scrolling or saying so";
    vec![
        Case {
            name: "CommitWouldRefuse",
            // Twelve refused symlinks, each reason in prikk 0.41's own shape — far more than 80×24 holds.
            build: Box::new(|_| Overlay::CommitWouldRefuse {
                paths: (0..12)
                    .map(|i| stikk_core::RefusedPath {
                        kind: stikk_core::ChangeKind::Untracked,
                        path: format!("links/link-{i:02}.txt"),
                        reason: format!(
                            "precondition not met: links/link-{i:02}.txt: worktree symlink \
                             authoring is out of scope"
                        ),
                    })
                    .collect(),
            }),
            last_row: "links/link-11.txt: worktree symlink".to_string(),
            entry: None,
        },
        Case {
            name: "CommitWouldRefuseDeclarations",
            // Six declarations, one of them a path long enough to wrap twice — far more than
            // 80×24 holds. prikk's refusal is its real 0.44 shape (RFC 034 §5), repeated per
            // declaration as the card repeats it.
            build: Box::new(|_| Overlay::CommitWouldRefuseDeclarations {
                declarations: (0..6)
                    .map(|i| stikk_core::RefusedDeclaration {
                        old_path: if i == 0 {
                            format!(
                                "crates/stikk-core/src/{}/old-name-{i:02}.rs",
                                "nested".repeat(6)
                            )
                        } else {
                            format!("src/old-{i:02}.rs")
                        },
                        new_path: format!("src/new-{i:02}.rs"),
                        reason: format!(
                            "precondition not met: declared rename src/old-{i:02}.rs -> \
                             src/new-{i:02}.rs: the destination already exists in the baseline; \
                             drop the declaration or remove the destination"
                        ),
                    })
                    .collect(),
            }),
            // **The last content row is the remainder line**, not the last declaration: since
            // RFC 034 Handoff C the card drops whole declarations and says how many, because
            // this overlay does not scroll and a row past the fold could never be reached.
            last_row: "more declarations prikk would refuse".to_string(),
            entry: None,
        },
        Case {
            name: "CommitWouldRefuseDeclarations (one, whole)",
            // One declaration, which fits outright at 80×24 — the case that proves the fitting
            // does not kick in when there is nothing to drop.
            build: Box::new(|_| Overlay::CommitWouldRefuseDeclarations {
                declarations: vec![stikk_core::RefusedDeclaration {
                    old_path: "src/old.rs".to_string(),
                    new_path: "src/new.rs".to_string(),
                    reason: "precondition not met: declared rename src/old.rs -> src/new.rs: the \
                             destination already exists in the baseline; drop the declaration or \
                             remove the destination"
                        .to_string(),
                }],
            }),
            last_row: "remove the destination".to_string(),
            entry: None,
        },
        Case {
            name: "Glossary",
            build: Box::new(|_| Overlay::Glossary),
            // The last code entry's title; the Glossary scrolls, so assertion 1 is met by its indicator.
            last_row: stikk_core::glossary::code_entries()
                .last()
                .expect("entries")
                .title
                .to_string(),
            entry: None,
        },
        Case {
            name: "Loading",
            build: Box::new(|_| Overlay::Loading {
                what: "refs",
                seq: 1,
            }),
            last_row: "loading refs".to_string(),
            entry: None,
        },
        Case {
            name: "Operations",
            build: Box::new(|_| Overlay::Operations {
                operations: (0..40)
                    .map(|i| Operation {
                        seq: i,
                        label: "history",
                        status: OperationStatus::Running,
                    })
                    .collect(),
            }),
            last_row: "history".to_string(),
            entry: None,
        },
        Case {
            name: "RefPicker",
            build: Box::new(|cursor| Overlay::RefPicker {
                refs: long_refs(40),
                cursor,
                unpublished_current: false,
                unpublished_main: false,
            }),
            last_row: "heads/branch-039".to_string(),
            entry: Some(Box::new(|i| format!("heads/branch-{i:03}"))),
        },
        Case {
            name: "Refusal",
            build: Box::new(|cursor| Overlay::Refusal {
                card: RefusalCard {
                    verbatim: format!("error: {}", "a very long refusal message ".repeat(30)),
                    gloss: Some("a very long gloss ".repeat(60)),
                    next_steps: (0..4)
                        .map(|i| NextStep {
                            label: format!("next step {i}"),
                            target: NextTarget::Refresh,
                        })
                        .collect(),
                    glossary_codes: Vec::new(),
                },
                cursor,
            }),
            last_row: "next step 3".to_string(),
            entry: Some(Box::new(|i| format!("next step {i}"))),
        },
        Case {
            name: "Stale",
            build: Box::new(|cursor| Overlay::Stale {
                operation: "commit".to_string(),
                cause: stikk_model::StaleCause::Repository,
                headline: stikk_core::stale_headline(stikk_model::StaleCause::Repository)
                    .to_string(),
                gloss: "a very long stale gloss ".repeat(60),
                next_steps: (0..3)
                    .map(|i| NextStep {
                        label: format!("stale step {i}"),
                        target: NextTarget::Refresh,
                    })
                    .collect(),
                cursor,
            }),
            last_row: "stale step 2".to_string(),
            entry: Some(Box::new(|i| format!("stale step {i}"))),
        },
        Case {
            name: "ActionList",
            // **A ref row's eight actions** (RFC 061 decision 3), with every one available, so the
            // last row is an entry and not a reason. The disabled rendering has its own tests.
            build: Box::new(|cursor| Overlay::ActionList {
                subject: "Branch heads/dev".to_string(),
                entries: stikk_core::actions::here(Some(stikk_core::RowKind::Ref), None),
                cursor,
                readiness: stikk_model::Readiness {
                    author: RoleReadiness::Unknown,
                    maintainer: stikk_model::RoleReadiness::Unknown,
                    read_only: false,
                    author_retired: false,
                },
                ref_focused: true,
            }),
            last_row: stikk_core::actions::here(Some(stikk_core::RowKind::Ref), None)
                .last()
                .expect("a ref row has actions")
                .name
                .to_string(),
            entry: Some(Box::new(|i| {
                stikk_core::actions::here(Some(stikk_core::RowKind::Ref), None)
                    .get(i)
                    .map(|action| action.name.to_string())
                    .unwrap_or_default()
            })),
        },
        Case {
            name: "Palette",
            build: Box::new(|cursor| Overlay::Palette {
                filter: String::new(),
                cursor,
                ref_focused: true,
                readiness: stikk_model::Readiness {
                    author: RoleReadiness::Unknown,
                    maintainer: stikk_model::RoleReadiness::Unknown,
                    read_only: false,
                    author_retired: false,
                },
            }),
            last_row: stikk_core::actions::matching("")
                .last()
                .expect("commands")
                .name
                .to_string(),
            entry: Some(Box::new(|i| {
                stikk_core::actions::matching("")
                    .get(i)
                    .map(|c| c.name.to_string())
                    .unwrap_or_default()
            })),
        },
        Case {
            name: "Refusals",
            build: Box::new(|cursor| Overlay::Refusals {
                records: (0..40)
                    .map(|i| RefusalRecord {
                        verbatim: format!("refusal number {i:03}"),
                        class: "refusal",
                        operation: OperationContext::Commit,
                        seq: i,
                    })
                    .collect(),
                cursor,
            }),
            last_row: "refusal number 039".to_string(),
            entry: Some(Box::new(|i| format!("refusal number {i:03}"))),
        },
        Case {
            name: "Confirmation",
            build: Box::new(|_| Overlay::Confirmation {
                summary: Box::new(gate_summary(SEAL_CONSEQUENCE)),
                tier: Tier::Three,
                typed: String::new(),
                error: None,
            }),
            last_row: "Enter to confirm".to_string(),
            entry: None,
        },
        Case {
            name: "CommitMessage",
            build: Box::new(|_| Overlay::CommitMessage {
                reff: "heads/main".to_string(),
                typed: "a commit message".to_string(),
                messages_persist: false,
            }),
            last_row: "Enter to continue".to_string(),
            entry: None,
        },
        Case {
            name: "CommitResult",
            build: Box::new(move |_| Overlay::CommitResult {
                result: stikk_prikk::CommitResult {
                    baseline_ref: "heads/main".to_string(),
                    patch_id: "a".repeat(64),
                    wal_sequence: 1,
                    operations: 40,
                    referenced_blobs: 40,
                    text_edits: 0,
                    changes: (0..40)
                        .map(|i| stikk_prikk::CommitChange {
                            operation: "modified".to_string(),
                            path: format!("src/file-{i:03}.rs"),
                        })
                        .collect(),
                    notes: vec![long_note.to_string()],
                },
            }),
            last_row: "Enter · Esc to dismiss".to_string(),
            entry: None,
        },
        Case {
            name: "UndoMessage",
            // The prefill is `Undo: ` and the block's own first message, which is repository text
            // of any length -- here one long enough to wrap the input across several rows.
            build: Box::new(|_| Overlay::UndoMessage {
                block: "b".repeat(64),
                typed: format!(
                    "Undo: {}",
                    "a sealed message long enough that the prompt must wrap it ".repeat(4)
                ),
            }),
            last_row: "Enter to continue".to_string(),
            entry: None,
        },
        Case {
            name: "UndoRecorded",
            build: Box::new(move |_| Overlay::UndoRecorded {
                result: Box::new(stikk_prikk::CommitResult {
                    baseline_ref: "heads/main".to_string(),
                    patch_id: "a".repeat(64),
                    wal_sequence: 1,
                    operations: 40,
                    referenced_blobs: 40,
                    text_edits: 0,
                    changes: (0..40)
                        .map(|i| stikk_prikk::CommitChange {
                            operation: "modified".to_string(),
                            path: format!("src/file-{i:03}.rs"),
                        })
                        .collect(),
                    notes: vec![long_note.to_string()],
                }),
            }),
            last_row: "Enter \u{b7} Esc to dismiss".to_string(),
            entry: None,
        },
        Case {
            name: "UndoStopped",
            // Thirty paths changed before the stop, with prikk's own refusal under them.
            build: Box::new(|_| Overlay::UndoStopped {
                changed: (0..30).map(|i| format!("src/file-{i:03}.rs")).collect(),
                text: "refusing: precondition not met: the active WAL is owned by heads/other"
                    .to_string(),
            }),
            last_row: "Enter \u{b7} Esc to dismiss".to_string(),
            entry: None,
        },
        Case {
            name: "SealConsent",
            build: Box::new(|_| Overlay::SealConsent {
                reff: "heads/main".to_string(),
                acknowledged: false,
            }),
            last_row: "Esc to cancel".to_string(),
            entry: None,
        },
        Case {
            name: "RefName",
            build: Box::new(|_| Overlay::RefName {
                kind: stikk_app::RefNameKind::Branch,
                source: "heads/".to_string() + &"long-source-ref-".repeat(4),
                typed: "feature".to_string(),
            }),
            last_row: "Enter to continue".to_string(),
            entry: None,
        },
        Case {
            name: "BundlePath",
            build: Box::new(|_| Overlay::BundlePath {
                typed: "/home/someone/downloads/".to_string()
                    + &"a-long-folder-".repeat(4)
                    + "v1.bundle",
            }),
            last_row: "Esc to cancel".to_string(),
            entry: None,
        },
        Case {
            name: "TagMessage",
            build: Box::new(|_| Overlay::TagMessage {
                name: "tags/v1".to_string(),
                target: "d".repeat(64),
                typed: "a tag message".to_string(),
            }),
            last_row: "Enter to continue".to_string(),
            entry: None,
        },
        Case {
            name: "RefWriteResult",
            build: Box::new(|_| Overlay::RefWriteResult {
                kind: stikk_app::RefWriteKind::CreateTag,
                lines: (0..30)
                    .map(|i| format!("target block: {}", format!("{i:02}").repeat(32)))
                    .collect(),
            }),
            last_row: "Enter · Esc to dismiss".to_string(),
            entry: None,
        },
        Case {
            name: "SwitchResult",
            build: Box::new(|_| Overlay::SwitchResult {
                printed: (0..30)
                    .map(|i| format!("files written: {i:02} in some long accounting line"))
                    .collect(),
                noted: vec!["note: replayed from the snapshot fallback".to_string()],
            }),
            last_row: "Enter · Esc to dismiss".to_string(),
            entry: None,
        },
        Case {
            name: "MergeResult",
            build: Box::new(|_| Overlay::MergeResult {
                printed: (0..30)
                    .map(|i| format!("adopted patch {i:02}: {}", "d".repeat(64)))
                    .collect(),
            }),
            last_row: "Enter · Esc to dismiss".to_string(),
            entry: None,
        },
        Case {
            name: "ExportPath",
            build: Box::new(|_| Overlay::ExportPath {
                reff: "heads/".to_string() + &"a-long-branch-".repeat(4),
                typed: "/home/someone/".to_string() + &"a-long-folder-".repeat(4) + "v2.bundle",
            }),
            last_row: "Esc to cancel".to_string(),
            entry: None,
        },
        Case {
            name: "SavePath (one file)",
            build: Box::new(|_| Overlay::SavePath {
                what: SavePathKind::File {
                    block: "f".repeat(64),
                    path: "crates/".to_string() + &"a-long-directory-".repeat(4) + "a.txt",
                },
                heading: "crates/".to_string() + &"a-long-directory-".repeat(4) + "a.txt",
                typed: "/home/someone/".to_string() + &"a-long-folder-".repeat(4) + "a-f687.txt",
            }),
            last_row: "Esc to cancel".to_string(),
            entry: None,
        },
        Case {
            name: "SavePath (every file)",
            build: Box::new(|_| Overlay::SavePath {
                what: SavePathKind::All {
                    block: "f".repeat(64),
                },
                heading: "f687c8ff7394".to_string(),
                typed: "/home/someone/".to_string() + &"a-long-folder-".repeat(4) + "repo-f687",
            }),
            last_row: "Esc to cancel".to_string(),
            entry: None,
        },
        Case {
            name: "TrustPublicKey",
            build: Box::new(|_| Overlay::TrustPublicKey {
                typed: "6762b6359a650c0a5acaa723a5fc2ad78b354fcac296495b9cbf46c0d32a3f7f"
                    .to_string(),
                error: Some(stikk_core::PUBLIC_KEY_SHAPE.to_string()),
            }),
            last_row: "Esc to cancel".to_string(),
            entry: None,
        },
        Case {
            name: "TrustKeyId",
            build: Box::new(|_| Overlay::TrustKeyId {
                public_key: "6762b6359a650c0a5acaa723a5fc2ad78b354fcac296495b9cbf46c0d32a3f7f"
                    .to_string(),
                typed: "ed25519-2222222222222222".to_string(),
                error: Some(stikk_core::KEY_ID_SHAPE.to_string()),
            }),
            last_row: "Esc to cancel".to_string(),
            entry: None,
        },
        Case {
            name: "TrustConflict",
            build: Box::new(|_| Overlay::TrustConflict {
                warning: Box::new(stikk_core::two_keys_warning(&stikk_core::TwoKeysOneId {
                    key_id: "ed25519-6762b6359a650c0a".to_string(),
                    adopted: "6762b6359a650c0a5acaa723a5fc2ad78b354fcac296495b9cbf46c0d32a3f7f"
                        .to_string(),
                    given: "4c46ed9cd17cb36cef3eb8e26cc23695ddab013a0ddc15d908ae68915521905d"
                        .to_string(),
                })),
            }),
            last_row: "Esc to dismiss".to_string(),
            entry: None,
        },
        Case {
            name: "TrustResult",
            // prikk prints two lines today; the card is fed many, because a result card's
            // height is prikk's to decide and this gate exists to catch the day it grows.
            build: Box::new(|_| Overlay::TrustResult {
                printed: (0..12)
                    .map(|i| format!("revoked maintainer key: ed25519-6762b6359a650c{i:02}"))
                    .chain(std::iter::once("adopted maintainer keys: 1".to_string()))
                    .collect(),
                changed_the_list: true,
                see_verify: Some(stikk_core::REMOVED_SEE_VERIFY),
                // A removal, so nothing of stikk's own is counted (review v1 C1).
                stikk_said: None,
                also_trusted_as: None,
            }),
            last_row: "Esc to dismiss".to_string(),
            entry: None,
        },
        Case {
            name: "SaveResult",
            build: Box::new(|_| Overlay::SaveResult {
                saved: stikk_core::Saved::for_test(&[
                    (
                        stikk_core::SavedLine::Result,
                        &format!(
                            "Saved {}a.txt as it was at f687c8ff7394 to /home/someone/{}a-f687.txt.",
                            "a-long-directory-".repeat(4),
                            "a-long-folder-".repeat(4)
                        ),
                    ),
                    (
                        stikk_core::SavedLine::Caution,
                        stikk_core::PROVISIONAL_REPLAY,
                    ),
                ]),
            }),
            last_row: "Esc to dismiss".to_string(),
            entry: None,
        },
        Case {
            name: "ExportResult",
            build: Box::new(|_| Overlay::ExportResult {
                printed: vec![
                    "wrote the bundle".to_string(),
                    format!("tip block: {}", "7".repeat(64)),
                    "author key material: 1 present (continuity only, not a trust decision)"
                        .to_string(),
                ],
            }),
            last_row: "Esc to dismiss".to_string(),
            entry: None,
        },
        Case {
            name: "ImportResult",
            build: Box::new(|_| Overlay::ImportResult {
                printed: vec![
                    "received remotes/heads/main".to_string(),
                    format!("RefState: {}", "9".repeat(64)),
                    "note: no local ref was created or advanced, and no MAINTAINER key was \
                     trusted; this repository now holds the received history at \
                     remotes/heads/main"
                        .to_string(),
                ],
            }),
            last_row: "Esc to dismiss".to_string(),
            entry: None,
        },
        Case {
            name: "SealResult",
            build: Box::new(move |_| Overlay::SealResult {
                result: stikk_prikk::SealResult {
                    block_id: "b".repeat(64),
                    patches: 40,
                    reff: "heads/main".to_string(),
                    ref_state: "c".repeat(64),
                    notes: (0..30).map(|i| format!("note: line {i:03}")).collect(),
                },
            }),
            last_row: "Enter · Esc to dismiss".to_string(),
            entry: None,
        },
    ]
}

/// The viewport indicator both panels use — the Glossary's idiom, shared (RFC 023 F2, RFC 024 §4).
fn advertises_more(screen: &str) -> bool {
    screen.contains("lines ") && screen.contains(" of ")
}

/// The two heights every case is checked at.
///
/// **80×24** is `MIN_WIDTH`×`MIN_HEIGHT`, the real floor — the size all three shipped defects were
/// found at. **80×8 is a squeeze**, below what the shell will render an overlay in at all, and it is
/// here because some variants' content is fixed by the product rather than by a fixture: the command
/// palette ships ten commands and no test can give it forty, so at 80×24 it simply fits and its sizing
/// path is never exercised. Squeezing is the only way to put *every* variant under pressure, and a
/// property that holds only when there is room is not the property RFC 024 asserts.
const GATE_SIZES: [(u16, u16); 2] = [(80, 24), (80, 8)];

/// **Assertion 1 — nothing is clipped silently.**
#[test]
fn every_overlay_either_fits_or_says_it_does_not() {
    for case in cases() {
        for (w, h) in GATE_SIZES {
            let overlay = (case.build)(0);
            let screen = draw_at(&overlay, w, h);
            let flat = flattened(&screen);
            let fits = flat.contains(&flattened(&case.last_row));
            assert!(
                fits || advertises_more(&screen),
                "{} at {w}×{h}: the last content row ({:?}) is off screen and the overlay does not \
                 say so. Clipping is allowed; clipping in silence is RFC 024's defect — either size \
                 it so the last row fits, or carry the `lines X–Y of Z` indicator the shared panels \
                 provide.\n{screen}",
                case.name,
                case.last_row
            );
        }
    }
}

/// **Assertion 2 — a cursor is never the thing that gets clipped.**
///
/// Every position, not a sample: RFC 024 F5 was found at the *last* index of forty, which is exactly
/// the position a spot-check skips.
#[test]
fn every_selectable_overlay_keeps_its_cursor_on_screen() {
    for case in cases() {
        let probe = (case.build)(0);
        let Coverage::Selectable(count) = coverage(&probe) else {
            continue;
        };
        let entry = case
            .entry
            .as_ref()
            .unwrap_or_else(|| panic!("{}: selectable but supplies no entry text", case.name));
        assert!(
            count >= 3,
            "{}: only {count} entries — too few to clip",
            case.name
        );
        for cursor in 0..count {
            let screen = draw_at(&(case.build)(cursor), 80, 24);
            let wanted = entry(cursor);
            let selected_row = screen
                .lines()
                .find(|row| row.contains('▶'))
                .unwrap_or_else(|| {
                    panic!(
                        "{}: no selected row on screen at cursor {cursor} of {count}\n{screen}",
                        case.name
                    )
                });
            assert!(
                selected_row.contains(&wanted),
                "{}: at cursor {cursor} of {count} the selection is {wanted:?} but the row marked \
                 selected is {selected_row:?}. A list that cannot show what is selected is worse than \
                 one that cannot show everything — this is the defect the ref picker shipped with \
                 since 0.1.0.\n{screen}",
                case.name
            );
        }
    }
}

/// **The gate's own premise.** A case whose content fits is a case asserting nothing.
///
/// Every case except the two that structurally cannot overflow must be big enough that an 80×24
/// viewport is not sufficient — otherwise assertion 1 above passes on a panel that was never under
/// pressure, which is how a gate quietly stops being one.
#[test]
fn the_gate_is_fed_content_that_actually_overflows() {
    let mut checked = 0;
    for case in cases() {
        let overlay = (case.build)(0);
        if coverage(&overlay) == Coverage::CannotOverflow {
            continue;
        }
        // Under pressure at the squeeze height, unpressured at 200 rows. Identical renders mean this
        // case never overflows and so asserts nothing about sizing.
        let (w, h) = GATE_SIZES[1];
        let small = draw_at(&overlay, w, h);
        let large = draw_at(&overlay, w, 200);
        assert_ne!(
            flattened(&small),
            flattened(&large),
            "{}: renders identically at {w}×{h} and {w}×200, so it never overflows and asserts \
             nothing. Give it more content.",
            case.name
        );
        checked += 1;
    }
    assert!(checked >= 11, "only {checked} cases actually overflow");
}

/// Coverage is complete, and stays complete.
///
/// `coverage()`'s match is exhaustive with no `_` arm, so a new `Overlay` variant **will not
/// compile** until it is classified there. This asserts the second half: that it also gets a
/// case — counted against the enum itself, not against a number written here.
#[test]
fn the_gate_covers_every_overlay_variant() {
    let variants = overlay_variants();
    // **Which variants the cases actually build**, by discriminant — not how many cases there
    // are. A variant may have more than one case (`CommitWouldRefuseDeclarations` has two: one
    // that overflows and one that fits outright), and what the gate must guarantee is that none
    // is missing.
    let mut built: Vec<std::mem::Discriminant<Overlay>> = cases()
        .iter()
        .map(|case| std::mem::discriminant(&(case.build)(0)))
        .collect();
    built.dedup_by_key(|d| *d);
    let distinct: std::collections::HashSet<_> = built.into_iter().collect();
    assert_eq!(
        distinct.len(),
        variants,
        "`Overlay` has {variants} variants and the gate builds {}. If a variant was added, \
         `coverage()` will already have refused to compile; add its case to `cases()` too — built \
         oversized, or the new case asserts nothing.",
        distinct.len()
    );
    let before = cases().len();
    let mut names: Vec<&str> = cases().iter().map(|c| c.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), before, "duplicate case names: {names:?}");
}

/// How many variants `Overlay` has, **counted from the enum itself**.
///
/// The assertion above carried the number as a literal, and a literal is a second place to
/// forget: it read 17 against 18 variants for an entire increment, which is exactly how
/// `CommitWouldRefuseDeclarations` went uncovered while the test it should have failed stayed
/// green. Rust cannot enumerate a plain enum's variants, so this reads the source — the idiom
/// `rfc_index` and the key/setup command-surface guard already use in this project.
///
/// A variant line is the only thing at the enum's own indent that begins with a capital: a
/// field sits two levels in, a doc comment begins with `/`, and a variant's closing `},` begins
/// with `}`.
fn overlay_variants() -> usize {
    // **The enum is the program's** (RFC 067 decision 2), so this reads it where it lives. The
    // gate it feeds is the drawing's, which is why the test stays here.
    const SOURCE: &str = include_str!("../../../stikk-app/src/overlay.rs");
    let body = SOURCE
        .split_once("pub enum Overlay {")
        .expect("the enum is in the program's overlay module")
        .1
        .split_once("\n}\n")
        .expect("and it closes at column zero")
        .0;
    body.lines()
        .filter(|line| {
            let Some(rest) = line.strip_prefix("    ") else {
                return false;
            };
            rest.starts_with(|c: char| c.is_ascii_uppercase())
                && rest.trim_end().ends_with(['{', ','])
        })
        .count()
}

// --- RFC 024 F1/F2/F5: the three shipped defects, each pinned by its own named test -------------
//
// The gate above asserts the *property*; these assert the *instances*, because a reader asking "is
// the seal affordance back?" should find a test that says so by name rather than infer it from a
// property test passing.

/// **F1** — seal's confirmation shows `Enter to confirm · Esc to cancel`, at both heights the RFC
/// measured it absent at.
///
/// It shipped missing in 0.4.0, 0.4.1 and 0.5.0 on the path *every* user takes:
/// `RoleReadiness::Unknown` is the only value any supported prikk can produce (RFC 016 F3), and
/// its consequence is one logical line that draws as four rows. `80×40` is here because the terminal's
/// size was never the constraint — the estimate was.
#[test]
fn f1_seals_confirmation_shows_its_confirm_affordance() {
    let summary = gate_summary(SEAL_CONSEQUENCE);
    for height in [24, 26, 40] {
        let text = draw_at(
            &Overlay::Confirmation {
                summary: Box::new(summary.clone()),
                tier: Tier::Three,
                typed: String::new(),
                error: None,
            },
            80,
            height,
        );
        assert!(
            text.contains("Enter to confirm"),
            "80×{height}: seal's confirm affordance is off screen again\n{text}"
        );
        // And the consequence it is anchored below is still readable, not sacrificed to make room.
        assert!(
            flattened(&text).contains("A trust refusal is possible here"),
            "80×{height}: the consequence should still be there\n{text}"
        );
    }
}

/// **F2** — the commit message prompt shows its footer, and the input row the user is typing into.
#[test]
fn f2_commit_message_prompt_shows_its_footer_at_80x24() {
    let text = draw_at(
        &Overlay::CommitMessage {
            reff: "heads/main".to_string(),
            typed: "fix the thing".to_string(),
            messages_persist: false,
        },
        80,
        24,
    );
    assert!(text.contains("Enter to continue"), "{text}");
    assert!(
        text.contains("fix the thing"),
        "the typed input must be visible\n{text}"
    );
}

/// **F5** — the ref picker keeps its selection on screen at the fortieth of forty.
///
/// Rendered from the top and clipped since 0.1.0: a user holding ↓ watched nothing move while the
/// selection travelled somewhere invisible.
#[test]
fn f5_ref_picker_shows_the_last_of_forty_refs_when_selected() {
    let refs = long_refs(40);
    let text = draw_at(
        &Overlay::RefPicker {
            refs: refs.clone(),
            cursor: 39,
            unpublished_current: false,
            unpublished_main: false,
        },
        80,
        24,
    );
    let selected = text
        .lines()
        .find(|row| row.contains('▶'))
        .expect("a selected row must be on screen");
    assert!(
        selected.contains("heads/branch-039"),
        "the fortieth ref is selected but the marked row is {selected:?}\n{text}"
    );
    // And the panel says where in the list it is, rather than looking like the whole of it.
    assert!(advertises_more(&text), "{text}");
}

// --- RFC 026 §5: what the card may claim about the key id ------------------------------------
//
// Naming an id is a claim. On a fresh repository nothing has signed under it yet, so a plain
// statement claims a binding that does not exist — and that is the state of every new repository,
// which makes it the **first commit every new user makes**.

fn summary_with_claim(claim: stikk_core::KeyClaim, id: Option<&str>) -> ConfirmationSummary {
    ConfirmationSummary {
        operation: "Commit worktree changes".to_string(),
        target_ids: vec![stikk_core::TargetId::bare("heads/main")],
        counts: Vec::new(),
        capability: Some(Capability::Author),
        consequence: "Queues this worktree capture as a new patch in the active WAL; nothing is \
                      sealed until you run Seal."
            .to_string(),
        target_name: None,
        signing_key_id: id.map(str::to_string),
        signing_key_claim: claim,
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

/// **The first-commit card.** `binding: unrecorded`, at 80 columns.
#[test]
fn the_first_commit_card_says_the_id_is_about_to_be_bound() {
    let text = confirmation_at_80x24(
        summary_with_claim(stikk_core::KeyClaim::Unbound, Some("author")),
        Tier::Two,
    );
    assert!(text.contains("Signing key id"), "{text}");
    assert!(text.contains("author"), "{text}");
    let flat = flattened(&text);
    assert!(
        flat.contains("Nothing has signed under this id in this repository yet"),
        "{text}"
    );
    // Affirmative, not a warning: this is the ordinary first commit, and it succeeds.
    assert!(flat.contains("this signature binds it"), "{text}");
    assert!(
        !flat.contains("cannot") && !flat.contains("may not"),
        "the first thing a new user reads must not be a hedge:\n{text}"
    );
    // And the affordance is still there — `Panel` anchors it (RFC 024).
    assert!(text.contains("Enter to confirm"), "{text}");
}

/// `matches`: prikk confirmed it. **A plain id, and nothing added** — the only state that earns one.
#[test]
fn a_bound_key_is_stated_plainly_with_no_extra_sentence() {
    let text = confirmation_at_80x24(
        summary_with_claim(stikk_core::KeyClaim::Bound, Some("alice-2026")),
        Tier::Two,
    );
    assert!(text.contains("Signing key id: alice-2026"), "{text}");
    let flat = flattened(&text);
    assert!(!flat.contains("Nothing has signed"), "{text}");
    assert!(!flat.contains("cannot report"), "{text}");
}

/// Below 0.41 stikk cannot ask. It names the id it will pass and **says that is what it is doing** —
/// the claim RFC 026 F4 found stikk making without warrant.
#[test]
fn an_unchecked_key_says_stikk_is_naming_not_confirming() {
    let text = confirmation_at_80x24(
        summary_with_claim(stikk_core::KeyClaim::Unchecked, Some("author")),
        Tier::Two,
    );
    let flat = flattened(&text);
    assert!(flat.contains("cannot report which key will sign"), "{text}");
    assert!(flat.contains("not one prikk has confirmed"), "{text}");
}

/// Absent stays absent — no id, no sentence, no placeholder (RFC 023 Handoff B's rule, unchanged).
#[test]
fn no_id_means_no_row_and_no_claim() {
    let text = confirmation_at_80x24(
        summary_with_claim(stikk_core::KeyClaim::None, None),
        Tier::Two,
    );
    assert!(!text.contains("Signing key id"), "{text}");
    assert!(!flattened(&text).contains("Nothing has signed"), "{text}");
}

/// **`C-S2`, on screen.** A signature made with a published example key is worthless, and the card
/// says so where the user is deciding — not in a log, and not once.
#[test]
fn a_published_example_key_is_flagged_on_the_confirmation() {
    let mut summary = summary_with_claim(stikk_core::KeyClaim::Bound, Some("maintainer"));
    summary.signing_key_is_published_example = true;
    let text = confirmation_at_80x24(summary, Tier::Two);
    let flat = flattened(&text);
    assert!(
        flat.contains("published in prikk's own documentation as an example"),
        "{text}"
    );
    assert!(flat.contains("anyone can forge this signature"), "{text}");
    // The affordance survives it (RFC 024's anchor), so the warning cannot push the card's own
    // action off screen.
    assert!(text.contains("Enter to confirm"), "{text}");
}

/// And an ordinary key gets none of it — a control that fires on everything is not a control.
#[test]
fn an_ordinary_key_carries_no_example_key_warning() {
    let text = confirmation_at_80x24(
        summary_with_claim(stikk_core::KeyClaim::Bound, Some("alice-2026")),
        Tier::Two,
    );
    assert!(
        !flattened(&text).contains("published in prikk's own documentation"),
        "{text}"
    );
}

// --- RFC 026 Handoff C §1: the quote bar on every wrapped row --------------------------------

/// A verbatim message long enough to wrap to **three** rows: two would only prove the second, and the
/// defect was about every row after the first.
fn three_row_refusal() -> RefusalCard {
    RefusalCard {
        verbatim:
            "error: precondition not met: the active WAL already holds as many patches as it \
                   is configured to allow, and this repository's threshold has been reached, so \
                   nothing further can be queued until the queue is sealed"
                .to_string(),
        gloss: None,
        next_steps: vec![NextStep {
            label: "Seal the active WAL".to_string(),
            target: NextTarget::Refresh,
        }],
        glossary_codes: Vec::new(),
    }
}

#[test]
fn every_wrapped_row_of_a_verbatim_message_carries_the_quote_bar() {
    let text = draw_at(
        &Overlay::Refusal {
            card: three_row_refusal(),
            cursor: 0,
        },
        80,
        24,
    );
    let quoted: Vec<&str> = text.lines().filter(|row| row.contains('│')).collect();
    assert!(
        quoted.len() >= 3,
        "the fixture must wrap to at least three rows; got {}:\n{text}",
        quoted.len()
    );
    // Contiguous: the bar does not stop partway down and resume.
    let first = text
        .lines()
        .position(|row| row.contains('│'))
        .expect("a quoted row");
    for (offset, row) in text.lines().skip(first).take(quoted.len()).enumerate() {
        assert!(
            row.contains('│'),
            "row {} of the quote lost its bar — that is the defect:\n{text}",
            first + offset
        );
    }
}

/// **The bar must not reflow the text.** A bar that moves the wrap points is a different change from
/// a bar that colours them, and the handoff asked for this asserted rather than assumed.
#[test]
fn the_quote_bar_does_not_reflow_the_text() {
    let card = three_row_refusal();
    let inert_text = crate::text::inert(&card.verbatim);
    // The same call the panel makes, against the placeholder indent… **at the width a 60-column
    // terminal gives it** (RFC 060 decision 2), which is the narrowest stikk draws at.
    let width = usize::from(REFUSAL_WIDTH.min(60) - 3);
    let with_indent = crate::text::wrap_indented(&inert_text, width, QUOTE_INDENT);
    // …and against the bar itself, which is the same display width.
    let with_bar = crate::text::wrap_indented(&inert_text, width, QUOTE_BAR);
    assert_eq!(
        QUOTE_BAR.chars().count(),
        QUOTE_INDENT.chars().count(),
        "the substitution is only safe while these are the same width"
    );
    assert_eq!(
        with_indent.len(),
        with_bar.len(),
        "the same text must occupy the same number of rows either way"
    );
    for (a, b) in with_indent.iter().zip(&with_bar) {
        assert_eq!(
            a.get(QUOTE_INDENT.len()..),
            b.get(QUOTE_BAR.len()..),
            "each row must break at the same word"
        );
    }
}

/// prikk's words stay prikk's: the bar is `warn`, the text is `fg`, on every row including the last.
#[test]
fn continuation_rows_are_styled_like_the_first() {
    let backend = TestBackend::new(80, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    let overlay = Overlay::Refusal {
        card: three_row_refusal(),
        cursor: 0,
    };
    let palette = Palette::default();
    terminal
        .draw(|f| {
            render(
                &overlay,
                None,
                &rows_for(&overlay),
                &palette,
                &Scroll::default(),
                f,
                f.area(),
            )
        })
        .unwrap();
    let buffer = terminal.backend().buffer();
    let mut checked = 0;
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width.saturating_sub(1) {
            let cell = &buffer[(x, y)];
            if cell.symbol() == "│" && x > 2 {
                // The bar itself.
                assert_eq!(cell.fg, palette.warn, "the bar at ({x},{y}) is not warn");
                // And the character two columns right — the quoted text — is `fg`.
                let text_cell = &buffer[(x + 2, y)];
                if text_cell.symbol() != " " {
                    assert_eq!(
                        text_cell.fg,
                        palette.fg,
                        "quoted text at ({}, {y}) is not fg",
                        x + 2
                    );
                }
                checked += 1;
            }
        }
    }
    assert!(
        checked >= 3,
        "expected at least three quoted rows, saw {checked}"
    );
}

// RFC 027 decision 5 — commit unavailable because prikk would refuse.

fn would_refuse(path: &str) -> Overlay {
    Overlay::CommitWouldRefuse {
        paths: vec![stikk_core::RefusedPath {
            kind: stikk_core::ChangeKind::Untracked,
            path: path.to_string(),
            reason: format!(
                "precondition not met: {path}: worktree symlink authoring is out of scope"
            ),
        }],
    }
}

#[test]
fn the_would_refuse_card_quotes_prikk_and_gives_stikks_steps_at_80_columns() {
    let screen = draw_at(&would_refuse("link.txt"), 80, 24);
    println!("{screen}");
    assert!(screen.contains("Commit unavailable"), "{screen}");
    // stikk's statement, then the entry with its kind, then prikk's words under the quote bar.
    assert!(screen.contains("untracked link.txt"), "{screen}");
    assert!(screen.contains("prikk reported —"), "{screen}");
    // On the raw screen: `flattened` strips `│`, so it cannot tell a quote bar from a border.
    assert!(
        screen.contains("│ precondition not met: link.txt"),
        "prikk's reason begins under the quote bar:\n{screen}"
    );
    let flat = flattened(&screen);
    assert!(
        flat.contains(&flattened(
            "precondition not met: link.txt: worktree symlink authoring is out of scope"
        )),
        "prikk's reason is whole across its wrapped rows:\n{screen}"
    );
    // The measured next steps, including the clause that makes the `.prikkignore` step true.
    assert!(
        flat.contains(&flattened("Remove or replace each path above")),
        "{screen}"
    );
    assert!(
        flat.contains(&flattened(
            ".prikkignore — that file is then part of this commit"
        )),
        "{screen}"
    );
    assert!(!screen.contains("not the file's real name"), "{screen}");
    // stikk's own words are never under the quote bar.
    assert!(!screen.contains("│ Remove"), "{screen}");
    assert!(!screen.contains("│ Or list"), "{screen}");
}

#[test]
fn at_0_42_the_substituted_name_caution_renders_for_a_refused_non_utf8_name() {
    // RFC 029 Handoff A §5: **unreachable until prikk 0.42**, which began reporting a non-UTF-8 name as a
    // refused `unsupported-path`. The entry is prikk 0.42.0's captured shape for `bad<0xFF>name.txt`:
    // relative path with prikk's U+FFFD, and `commit`'s own reason. 80×24, the width it has to fit.
    let name = "bad\u{FFFD}name.txt";
    let overlay = Overlay::CommitWouldRefuse {
        paths: vec![stikk_core::RefusedPath {
            kind: stikk_core::ChangeKind::Unsupported,
            path: name.to_string(),
            reason: format!("invalid name: worktree path is not valid UTF-8: {name}"),
        }],
    };
    let screen = draw_at(&overlay, 80, 24);
    println!("{screen}");
    let flat = flattened(&screen);
    assert!(
        flat.contains(&flattened(&format!("unsupported-path {name}"))),
        "{screen}"
    );
    assert!(
        flat.contains(&flattened(&format!(
            "invalid name: worktree path is not valid UTF-8: {name}"
        ))),
        "prikk's reason, whole:\n{screen}"
    );
    // The third next step, stikk's words, shown only for a substituted name.
    assert!(
        flat.contains(&flattened("is not the file's real name")),
        "{screen}"
    );
    assert!(flat.contains(&flattened("will not match")), "{screen}");
}

#[test]
fn the_would_refuse_card_cautions_about_a_substituted_name() {
    let screen = draw_at(&would_refuse("bad\u{FFFD}name.txt"), 80, 24);
    println!("{screen}");
    assert!(
        flattened(&screen).contains(&flattened("is not the file's real name")),
        "{screen}"
    );
}

// RFC 030 amendment A3 — the stale overlay, one capture per cause, at 80 columns (handoff v2 §5d.8).

/// Build the stale overlay exactly as `App` does: `present()` on the error, then its fields.
fn stale_overlay(cause: stikk_model::StaleCause) -> Overlay {
    let err = stikk_model::StikkError::Stale {
        operation: "commit".to_string(),
        cause,
    };
    match stikk_core::present(&err, stikk_core::OperationContext::Commit, Some(42)) {
        stikk_core::Presentation::Stale {
            operation,
            cause,
            headline,
            gloss,
            next_steps,
        } => Overlay::Stale {
            operation,
            cause,
            headline,
            gloss,
            next_steps,
            cursor: 0,
        },
        other => panic!("expected Presentation::Stale, got {other:?}"),
    }
}

#[test]
fn the_stale_overlay_for_a_repository_change_at_80_columns() {
    let screen = draw_at(&stale_overlay(stikk_model::StaleCause::Repository), 80, 24);
    println!("{screen}");
    let flat = flattened(&screen);
    assert!(
        flat.contains(&flattened(
            "commit: the repository changed since this was last previewed."
        )),
        "{screen}"
    );
    assert!(
        flat.contains(&flattened(stikk_core::stale_gloss(
            stikk_model::StaleCause::Repository
        ))),
        "the gloss, whole:\n{screen}"
    );
    assert!(screen.contains("Preview again"), "{screen}");
    assert!(!screen.contains("Another writer"), "{screen}");
}

#[test]
fn the_stale_overlay_for_a_worktree_change_at_80_columns() {
    let screen = draw_at(&stale_overlay(stikk_model::StaleCause::Worktree), 80, 24);
    println!("{screen}");
    let flat = flattened(&screen);
    assert!(
        flat.contains(&flattened(
            "commit: the worktree changed since this was last previewed."
        )),
        "{screen}"
    );
    assert!(
        flat.contains(&flattened(stikk_core::stale_gloss(
            stikk_model::StaleCause::Worktree
        ))),
        "the gloss, whole:\n{screen}"
    );
    assert!(
        !flat.contains(&flattened("the repository changed")),
        "{screen}"
    );
    assert!(screen.contains("Preview again"), "{screen}");
    assert!(!screen.contains("Another writer"), "{screen}");
}

// ---------------------------------------------------------------------------------------------
// RFC 029 Handoff B: the confirmation card's branch notice, the empty picker, and the palette with no
// focused ref — each captured at 80 columns.
// ---------------------------------------------------------------------------------------------

/// The screen's text with the panel borders and all runs of whitespace collapsed, so a sentence wrapped
/// across rows can be matched whole.
fn joined(text: &str) -> String {
    text.lines()
        .map(|line| line.trim_matches(|c: char| c == '│' || c.is_whitespace()))
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn the_confirmation_card_names_prikks_current_branch_directly_under_the_targets() {
    let notice = "This targets heads/main. prikk's current branch is heads/dev, the ref prikk uses when \
                  no --ref is given.";
    let mut with_notice = summary(vec!["heads/main"], None);
    with_notice.branch_notice = Some(notice.to_string());
    let overlay = Overlay::Confirmation {
        summary: Box::new(with_notice),
        tier: Tier::Two,
        typed: String::new(),
        error: None,
    };
    let text = draw_at(&overlay, 80, 24);
    println!("--- confirmation card with the branch notice, 80×24\n{text}");
    assert!(joined(&text).contains(notice), "{text}");
    assert!(!text.contains("HEAD"), "{text}");
    let row = |needle: &str| {
        text.lines()
            .position(|line| line.contains(needle))
            .unwrap_or_else(|| panic!("{needle:?} not on screen:\n{text}"))
    };
    // Under the target ids, above the counts.
    assert!(row("    heads/main") < row("This targets"), "{text}");
    assert!(row("This targets") < row("3 patches"), "{text}");

    // Without a notice, nothing is added.
    let plain = draw_at(
        &Overlay::Confirmation {
            summary: Box::new(summary(vec!["heads/main"], None)),
            tier: Tier::Two,
            typed: String::new(),
            error: None,
        },
        80,
        24,
    );
    assert!(!plain.contains("This targets"), "{plain}");
}

#[test]
fn an_empty_picker_offers_only_the_unpublished_heads_main() {
    let text = draw_at(
        &Overlay::RefPicker {
            refs: Vec::new(),
            cursor: 0,
            unpublished_current: false,
            unpublished_main: true,
        },
        80,
        24,
    );
    println!("--- empty ref picker, 80×24\n{text}");
    assert!(text.contains("no published refs"), "{text}");
    assert!(text.contains("▶ heads/main (not published)"), "{text}");
    assert!(!text.contains("no refs reported"), "{text}");
}

/// Review v1 §2.2: every disabled palette entry's reason renders whole at 80 columns — for a session that
/// can commit and seal and for a viewer, with a ref focused and without.
#[test]
fn every_disabled_palette_reason_renders_whole_at_80_columns() {
    let ready = stikk_model::Readiness {
        author: RoleReadiness::Unknown,
        maintainer: RoleReadiness::Unknown,
        read_only: false,
        author_retired: false,
    };
    for (who, readiness) in [("ready", ready), ("viewer", stikk_model::Readiness::none())] {
        for ref_focused in [false, true] {
            let text = draw_at(
                &Overlay::Palette {
                    filter: String::new(),
                    cursor: 0,
                    readiness,
                    ref_focused,
                },
                80,
                60,
            );
            // **Tall enough for all of it** (RFC 061 decision 1): the palette lists every action
            // now, and this test is about the reasons, not about what fits.
            println!("--- palette, {who}, ref focused: {ref_focused}, 80 columns\n{text}");
            // **The entry, and its continuation rows** (RFC 060 decision 2): a reason that does not
            // fit the panel now continues on the next row instead of being cut at the border, so the
            // entry is read as the reader reads it — down the panel, to the next entry's binding.
            let rows: Vec<&str> = text.lines().collect();
            let entry = |name: &str| -> String {
                let at = rows
                    .iter()
                    .position(|line| line.contains(name))
                    .unwrap_or_else(|| panic!("{name} not listed:\n{text}"));
                let mut joined = rows[at].trim_matches(['│', ' ']).to_string();
                for row in rows.iter().skip(at + 1) {
                    // **A continuation is the only row that opens at the hanging indent.** An entry
                    // row opens with its marker and then a word; `wrap_spans` indents what it had to
                    // split by four. (Before RFC 061 this stopped at the next `[`, which worked only
                    // while every entry had a key — most do not now.)
                    let row = row.trim_matches('│');
                    if !row.starts_with("    ") || row.trim().is_empty() {
                        break;
                    }
                    // **Joined with nothing**: a composed row is hard-split, so a continuation can
                    // begin mid-word, and a space between them would invent one.
                    joined.push_str(row.trim());
                }
                joined
            };
            // **Compared with the whitespace taken out of both**: a composed row is hard-split and
            // its continuation is joined with nothing, so a row that happened to break at a space
            // loses that space. What this test asks is whether anything was *cut*, and every
            // character in order answers that.
            let squeezed =
                |text: &str| -> String { text.chars().filter(|c| !c.is_whitespace()).collect() };
            for command in stikk_core::actions::matching("") {
                let line = entry(command.name);
                match command.unavailable_reason(readiness, ref_focused) {
                    Some(reason) => assert!(
                        squeezed(&line).contains(&squeezed(&format!("— {reason}"))),
                        "{who}, focused {ref_focused}: {}'s reason {reason:?} is not whole in {line:?}",
                        command.name
                    ),
                    None => assert!(
                        !line.contains('—'),
                        "{who}, focused {ref_focused}: {} is available but shows a reason: {line:?}",
                        command.name
                    ),
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// RFC 028 Handoff B §4: the seal confirmation names what it freezes, and only the list yields height.
// ---------------------------------------------------------------------------------------------

const FOOTER: &str = "Enter to confirm · Esc to cancel";
const NOTICE: &str = "This targets heads/main. prikk's current branch is heads/dev, the ref prikk uses when \
                      no --ref is given.";

/// Twelve rows as core builds them at prikk 0.42: a 12-character short id, two spaces, the message.
fn twelve_rows() -> Vec<String> {
    (1..=12)
        .map(|i| {
            // Distinct short ids: `1…`, `2…`, … `c…`, each twelve characters.
            let short = format!("{i:x}{}", "0".repeat(11));
            format!("{short}  patch {i}")
        })
        .collect()
}

fn seal_card(freezes: stikk_core::FrozenPatches, count: u64) -> Overlay {
    let mut summary = gate_summary(SEAL_CONSEQUENCE);
    summary.counts = vec![(stikk_core::CountKind::Patches, count)];
    summary.branch_notice = Some(NOTICE.to_string());
    summary.freezes = Some(freezes);
    Overlay::Confirmation {
        summary: Box::new(summary),
        tier: Tier::Three,
        typed: String::new(),
        error: None,
    }
}

/// How many patch rows are on screen, and the remainder line's `{m}` if one is.
fn shown_and_unshown(text: &str) -> (usize, Option<usize>) {
    let shown = text
        .lines()
        .filter(|line| line.contains("00000000000  "))
        .count();
    let unshown = text.lines().find_map(|line| {
        if line.contains("none shown here — the Queue view lists all 12") {
            return Some(12);
        }
        let rest = line.split("and ").nth(1)?;
        let (m, _) = rest.split_once(" more not shown — the Queue view lists all 12")?;
        m.parse().ok()
    });
    (shown, unshown)
}

/// Everything on the card that must never be clipped for the list: the consequence, the branch notice,
/// the target, the key id, and the footer — and no clip indicator in the title.
fn assert_nothing_but_the_list_yields(label: &str, text: &str) {
    let screen = joined(text);
    let consequence = SEAL_CONSEQUENCE
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let notice = NOTICE.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        screen.contains(&consequence),
        "{label}: consequence clipped:\n{text}"
    );
    assert!(
        screen.contains(&notice),
        "{label}: branch notice clipped:\n{text}"
    );
    assert!(text.contains("Seal the active WAL"), "{label}:\n{text}");
    assert!(text.contains("dev-maintainer"), "{label}: key id:\n{text}");
    assert!(text.contains(FOOTER), "{label}: footer:\n{text}");
    assert!(
        !text.contains(" — lines "),
        "{label}: the card clipped prose:\n{text}"
    );
}

#[test]
fn at_80x24_twelve_patches_yield_to_a_remainder_line_whose_count_is_exact() {
    let overlay = seal_card(
        stikk_core::FrozenPatches::Listed {
            rows: twelve_rows(),
            foot: None,
        },
        12,
    );
    let text = draw_at(&overlay, 80, 24);
    let (shown, unshown) = shown_and_unshown(&text);
    println!(
        "--- seal confirmation, twelve patches, 80×24: {shown} row(s) shown, remainder m = {unshown:?}\n{text}"
    );
    assert_nothing_but_the_list_yields("80×24", &text);
    assert!(shown < 12, "{text}");
    assert_eq!(unshown, Some(12 - shown), "{text}");
}

#[test]
fn at_80x50_every_patch_row_shows_and_there_is_no_remainder() {
    let overlay = seal_card(
        stikk_core::FrozenPatches::Listed {
            rows: twelve_rows(),
            foot: None,
        },
        12,
    );
    let text = draw_at(&overlay, 80, 50);
    println!("--- seal confirmation, twelve patches, 80×50\n{text}");
    assert_nothing_but_the_list_yields("80×50", &text);
    assert_eq!(shown_and_unshown(&text), (12, None), "{text}");
    assert!(!text.contains("the Queue view lists all"), "{text}");
}

#[test]
fn at_0_41_two_short_ids_and_the_foot_fit_at_80x24() {
    let overlay = seal_card(
        stikk_core::FrozenPatches::Listed {
            rows: vec!["493e58168d77".to_string(), "71c62d0a05e5".to_string()],
            foot: Some("prikk 0.41 does not report a queued patch's message.".to_string()),
        },
        2,
    );
    let text = draw_at(&overlay, 80, 24);
    println!("--- seal confirmation, two patches at 0.41, 80×24\n{text}");
    assert_nothing_but_the_list_yields("0.41", &text);
    assert!(text.contains("    493e58168d77"), "{text}");
    assert!(text.contains("    71c62d0a05e5"), "{text}");
    assert!(
        text.contains("prikk 0.41 does not report a queued patch's message."),
        "{text}"
    );
    let row = |needle: &str| text.lines().position(|l| l.contains(needle)).unwrap();
    assert!(
        row("2 patches") < row("493e58168d77"),
        "under the counts: {text}"
    );
    assert!(
        row("does not report") < row("Consumes:"),
        "above Consumes: {text}"
    );
}

#[test]
fn below_0_39_the_unlisted_line_shows_at_80x24() {
    let overlay = seal_card(
        stikk_core::FrozenPatches::Unlisted("prikk 0.28 does not list queued patches.".to_string()),
        2,
    );
    let text = draw_at(&overlay, 80, 24);
    println!("--- seal confirmation, below 0.39, 80×24\n{text}");
    assert_nothing_but_the_list_yields("unlisted", &text);
    assert!(
        text.contains("    prikk 0.28 does not list queued patches."),
        "{text}"
    );
}

#[test]
fn at_the_smallest_height_with_nothing_clipped_the_list_is_the_remainder_line_alone() {
    let overlay = seal_card(
        stikk_core::FrozenPatches::Listed {
            rows: twelve_rows(),
            foot: None,
        },
        12,
    );
    let fits = |h: u16| {
        let text = draw_at(&overlay, 80, h);
        (text.contains(FOOTER) && !text.contains(" — lines ")).then_some(text)
    };
    let smallest = (3..=60)
        .find(|&h| fits(h).is_some())
        .expect("some height fits");
    let text = fits(smallest).unwrap();
    println!(
        "--- seal confirmation, twelve patches, smallest height with nothing clipped: 80×{smallest}\n{text}"
    );
    assert_nothing_but_the_list_yields("smallest", &text);
    assert_eq!(shown_and_unshown(&text), (0, Some(12)), "{text}");
    assert!(
        text.contains("none shown here — the Queue view lists all 12"),
        "{text}"
    );
    // One row fewer, and the card has to clip prose — so this is the smallest.
    let below = draw_at(&overlay, 80, smallest - 1);
    assert!(below.contains(" — lines "), "80×{}:\n{below}", smallest - 1);
}

/// Review v1 §2.2: rows are measured in cells. Twelve patches whose messages are in a wide script — two cells
/// a character — some long enough to wrap: the rows drawn must be the rows counted, so `{m}` stays exact.
#[test]
fn wide_character_rows_are_measured_in_cells_and_the_remainder_count_stays_exact() {
    let rows: Vec<String> = (1..=12)
        .map(|i| {
            let short = format!("{i:x}{}", "0".repeat(11));
            // Odd patches: 36 wide characters, 72 cells — wider than the card, so the row wraps.
            let message = if i % 2 == 1 {
                "封印する変更".repeat(6)
            } else {
                "変更".to_string()
            };
            format!("{short}  {message}")
        })
        .collect();
    let overlay = seal_card(
        stikk_core::FrozenPatches::Listed {
            rows: rows.clone(),
            foot: None,
        },
        12,
    );
    let text = draw_at(&overlay, 80, 24);
    let (shown, unshown) = shown_and_unshown(&text);
    println!(
        "--- seal confirmation, twelve wide-character patches, 80×24: {shown} row(s) shown, remainder m = {unshown:?}\n{text}"
    );
    assert_nothing_but_the_list_yields("wide", &text);
    assert!(shown < 12, "{text}");
    assert_eq!(unshown, Some(12 - shown), "{text}");
    // Every shown row is whole on screen — nothing drawn past the card, where it would be clipped. The
    // buffer pads each wide character's second cell, so compare with all whitespace removed.
    let screen: String = text
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '│')
        .collect();
    for row in rows.iter().take(shown) {
        let row: String = row.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(screen.contains(&row), "row {row:?} is not whole:\n{text}");
    }
    // Every card row still ends at the card's right border: nothing ran past it.
    let right = text
        .lines()
        .find(|line| line.contains("┌ Confirm"))
        .and_then(|line| {
            line.chars()
                .collect::<Vec<_>>()
                .iter()
                .rposition(|c| *c == '┐')
        })
        .expect("the card's top border");
    for line in text.lines().filter(|line| line.contains('│')) {
        assert_eq!(
            line.chars()
                .collect::<Vec<_>>()
                .iter()
                .rposition(|c| *c == '│'),
            Some(right),
            "a row ran past the card:\n{text}"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// RFC 032 — commit's card counts renames, names a declaration prikk will not author, and names a ref with no
// published history, with the consequence and footer whole.
// ---------------------------------------------------------------------------------------------

/// **RFC 082 at 80×24: the commit card says what it records, and counts nothing.**
///
/// **This test used to assert the card RFC 082 removed.** It read
/// *"0 modified, 2 missing, 1 untracked, 0 unsupported, 1 rename"* -- prikk's words for the
/// folder, with a zero in them, counting one declared rename three times -- and a sentence whose
/// only job was to explain that arithmetic. What it kept checking correctly is the **order** of
/// the card's parts, so that is what it still checks, around the list that replaced the counts.
#[test]
fn rfc082_the_commit_card_says_what_it_records_at_80x24() {
    const CONSEQUENCE: &str = "Queues this worktree capture as a new patch in the active WAL; nothing is sealed until you run Seal.";
    const HISTORY: &str = "heads/main has no published history: this would be its first commit";
    const ABSENT: &str = "declared rename c.txt → d.txt: prikk's report does not list d.txt, so prikk will not author it as a rename";
    let mut card = summary(vec!["heads/main"], None);
    card.counts = Vec::new();
    card.records = Some(stikk_core::RecordedChanges {
        changes: vec![
            stikk_core::RecordedChange::Renamed {
                from: "a.txt".to_string(),
                to: "b.txt".to_string(),
                // **What it also does, on the row** (review §2.2): this card is read for its
                // words, so the sentence is asserted below rather than only hashed.
                also: stikk_core::RenameAlso::Content,
            },
            stikk_core::RecordedChange::Changed("keep.txt".to_string()),
            stikk_core::RecordedChange::New("added.txt".to_string()),
            stikk_core::RecordedChange::Deleted("gone.txt".to_string()),
        ],
        not_recorded: Vec::new(),
        unmeasured: Vec::new(),
        left_out: Vec::new(),
    });
    card.consequence = CONSEQUENCE.to_string();
    card.history_notice = Some(HISTORY.to_string());
    card.declaration_notices = vec![ABSENT.to_string()];
    let text = confirmation_at_80x24(card, Tier::Two);
    println!("--- RFC 082: commit card, 80×24\n{text}");
    let flat = joined(&text);
    for needle in [HISTORY, ABSENT, CONSEQUENCE] {
        assert!(flat.contains(needle), "{needle:?} whole:\n{text}");
    }
    // **The total is in the label, and every row is drawn** (decisions 1 and 5).
    assert!(flat.contains("Records 4 changes:"), "{text}");
    for row in [
        // **What the rename also does, on the rename's own row** (decision 2; review §2.2) --
        // not in the notices below, which are about a declaration prikk will not author.
        "renamed a.txt → b.txt — its content changed too",
        "changed keep.txt",
        "new added.txt",
        "deleted gone.txt",
    ] {
        assert!(flat.contains(row), "{row:?} is drawn:\n{text}");
    }
    // **Said once.** The row carries it, so nothing else may: a card that said it twice would be
    // the defect the review found in a new form.
    assert_eq!(
        flat.matches("its content changed too").count(),
        1,
        "once, on the row:\n{text}"
    );
    // **And prikk's words for the folder are not on this card** (decision 4).
    for gone in ["modified", "untracked", "unsupported", "0 "] {
        assert!(
            !flat.contains(gone),
            "{gone:?} is the Changes view's vocabulary, not this card's:\n{text}"
        );
    }
    assert!(text.contains("Enter to confirm · Esc to cancel"), "{text}");
    let row = |needle: &str| {
        text.lines()
            .position(|line| line.contains(needle))
            .unwrap_or_else(|| panic!("{needle:?} not on screen:\n{text}"))
    };
    assert!(
        row("    heads/main") < row("no published history"),
        "{text}"
    );
    assert!(
        row("no published history") < row("Records 4 changes"),
        "{text}"
    );
    assert!(row("Records 4 changes") < row("renamed a.txt"), "{text}");
    assert!(
        row("renamed a.txt") < row("declared rename c.txt"),
        "{text}"
    );
    assert!(
        row("declared rename c.txt") < row("Queues this worktree"),
        "{text}"
    );
}

/// **The two labelled lists, at 80×24** (RFC 082 decision 3): apart from the recorded rows, each
/// under its own label, with prikk's own detail.
#[test]
fn rfc082_what_is_not_recorded_is_drawn_apart_from_what_is_at_80x24() {
    let mut card = summary(vec!["heads/main"], None);
    card.counts = Vec::new();
    card.records = Some(stikk_core::RecordedChanges {
        changes: vec![stikk_core::RecordedChange::Changed("keep.txt".to_string())],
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
        left_out: Vec::new(),
    });
    let text = confirmation_at_80x24(card, Tier::Two);
    println!("--- RFC 082: the two labelled lists, 80×24\n{text}");
    let flat = joined(&text);
    assert!(flat.contains("Records 1 change:"), "the singular: {text}");
    assert!(flat.contains("Not recorded:"), "{text}");
    assert!(
        flat.contains("stikk hasn't measured what a commit records for these:"),
        "{text}"
    );
    assert!(flat.contains("back\\slash.txt"), "{text}");
    assert!(flat.contains("typechange odd.txt"), "{text}");
    assert!(
        flat.contains("worktree path is not representable"),
        "prikk's own detail: {text}"
    );
    let row = |needle: &str| {
        text.lines()
            .position(|line| line.contains(needle))
            .unwrap_or_else(|| panic!("{needle:?} not on screen:\n{text}"))
    };
    assert!(
        row("Records 1 change") < row("Not recorded"),
        "what is recorded comes first: {text}"
    );
    assert!(row("Not recorded") < row("hasn't measured"), "{text}");
    assert!(
        row("keep.txt") < row("Not recorded"),
        "no row of another list sits among the recorded ones: {text}"
    );
}

/// RFC 034 §5 at 80×24: a declaration prikk itself would refuse makes commit unavailable, and **prikk's
/// refusal is shown whole** — it is two sentences naming two commands, which a banner would clip and a
/// paraphrase would make stikk's claim.
#[test]
fn rfc034_a_refused_declaration_shows_prikks_whole_refusal_and_no_advice_of_stikks_own() {
    const REFUSAL: &str = "a.txt -> b.txt: the source is present in the worktree again, so the \
                           declared move is not what the worktree holds. Run `prikk mv b.txt a.txt` \
                           to drop the declaration, or `prikk mv a.txt b.txt` to make the move again";
    let overlay = Overlay::CommitWouldRefuseDeclarations {
        declarations: vec![stikk_core::RefusedDeclaration {
            old_path: "a.txt".to_string(),
            new_path: "b.txt".to_string(),
            reason: REFUSAL.to_string(),
        }],
    };
    let text = draw_at(&overlay, 80, 24);
    println!("--- RFC 034: commit unavailable, a refused declaration, 80×24\n{text}");
    let flat = joined(&text);
    assert!(flat.contains("Commit is unavailable"), "{text}");
    assert!(flat.contains("declared rename a.txt → b.txt"), "{text}");
    assert!(
        flat.contains("prikk reported —"),
        "prikk's voice is marked: {text}"
    );
    assert!(
        flat.contains(REFUSAL),
        "prikk's refusal, whole and unclipped:\n{text}"
    );
    // Both of prikk's own routes survive the wrap.
    assert!(flat.contains("prikk mv b.txt a.txt"), "{text}");
    assert!(flat.contains("prikk mv a.txt b.txt"), "{text}");
    // §5: prikk's refusal already names the ways out, so stikk adds none of its own.
    assert!(
        !flat.contains("What you can do:"),
        "stikk must not add advice beside prikk's: {text}"
    );
    assert!(flat.contains("Esc: close"), "{text}");
}

/// **Review v2 §2's Glossary line, on screen.** Patch detail escapes a bidi override as a `\u`
/// escape and a tab as `\t`; a reader who meets that with nowhere to look it up would be right to
/// suspect stikk
/// mangled the file. The notation is stikk's own, so the Glossary names it — and naming it in
/// `glossary.rs` while rendering it nowhere is the RFC 023 F2 shape this project has already paid
/// for once.
#[test]
fn the_glossary_names_the_quoting_patch_detail_shows_content_with() {
    let notation = stikk_core::glossary::notations()
        .first()
        .expect("the content-row notation ships");
    let (title, title_screen) =
        scan_glossary_down(80, 24, |screen| flattened(screen).contains(notation.title));
    assert!(
        title.is_some(),
        "the notation's title must be reachable at 80x24. Bottom of the panel:\n{title_screen}"
    );
    if let Some(screen) = &title {
        println!("--- RFC 035 review v2 §2: the Glossary names the notation, 80×24\n{screen}");
    }
    // And the escape a reader is least likely to guess is actually spelled out, not just alluded to.
    let (escapes, escapes_screen) =
        scan_glossary_down(80, 24, |screen| flattened(screen).contains("\\uXXXX"));
    assert!(
        escapes.is_some(),
        "the `\\uXXXX` spelling must be named. Bottom of the panel:\n{escapes_screen}"
    );
    if let Some(screen) = &escapes {
        println!("--- …and spells out each escape, `\\uXXXX` included\n{screen}");
    }
}

/// **RFC 036 §1's measured branch names, in the ref picker.** prikk 0.51 accepts both of these and
/// `branch list --format json` reports them verbatim, so they are names a real repository can hold.
/// Two names that differ by one invisible character must not offer the user one choice twice.
#[test]
fn the_ref_picker_tells_two_names_apart_that_differ_only_invisibly() {
    let overlay = Overlay::RefPicker {
        refs: vec![
            "heads/ab".into(),
            "heads/a\u{200b}b".into(),
            "heads/ev\u{202e}il".into(),
        ],
        cursor: 0,
        unpublished_main: false,
        unpublished_current: false,
    };
    let text = draw(&overlay);
    println!("--- RFC 036: the ref picker with §1's measured branch names\n{text}");
    for ch in ['\u{200b}', '\u{202e}'] {
        assert!(!text.contains(ch), "U+{:04X} reached a cell", u32::from(ch));
    }
    let rows: Vec<&str> = text
        .lines()
        .filter(|row| row.contains("heads/a") || row.contains("heads/ev"))
        .collect();
    assert_eq!(rows.len(), 3, "three rows, one per name:\n{text}");
    assert_ne!(
        rows[0].trim(),
        rows[1].trim(),
        "the plain name and the one with a zero-width space must not look alike:\n{text}"
    );
    assert!(
        rows[1].contains("u200b"),
        "the zero-width space is written out: {:?}",
        rows[1]
    );
}

/// **A refusal keeps prikk's own quotation marks** (RFC 036 decision 2, trap 2): prose is never
/// quoted, and `"` and `\` are left exactly as prikk wrote them (`ER-02`).
#[test]
fn a_refusal_with_quotes_reads_as_prikk_wrote_it() {
    let hostile = "invalid name: \"a\\b\" is not allowed\u{202e}";
    let overlay = Overlay::Refusal {
        card: card(hostile, None),
        cursor: 0,
    };
    let text = draw(&overlay);
    println!("--- RFC 036: a refusal containing a quote and a backslash\n{text}");
    assert!(
        text.contains("\"a\\b\""),
        "prikk's quotes and backslash survive untouched: {text}"
    );
    assert!(!text.contains('\u{202e}'), "{text:?}");
    assert!(
        text.contains("u202e"),
        "and the override is written out: {text}"
    );
}

/// **The row is marked in stikk's own words, and the name is the repository's** (RFC 037 decision
/// 4; RFC 036). prikk reports a branch name, not a sentence about it, so stikk says what it means
/// in its own voice rather than quoting something prikk never said — and the name goes through the
/// identifier rule like every other ref name in this picker.
#[test]
fn the_picker_marks_the_unpublished_current_branch_in_stikks_words() {
    let overlay = Overlay::RefPicker {
        refs: vec!["heads/main".into(), "heads/dev".into()],
        cursor: 0,
        unpublished_main: false,
        unpublished_current: true,
    };
    let text = draw_at(&overlay, 80, 24);
    // The sentence, once, in the header — stikk's own words, not a quotation of prikk.
    assert!(
        text.contains("the branch you are on, before its first seal"),
        "{text}"
    );
    // And the tag on the row it is about, and on no other.
    assert!(text.contains("heads/main  (not yet published)"), "{text}");
    assert_eq!(
        text.matches("(not yet published)").count(),
        1,
        "exactly one row carries the tag: {text}"
    );
    assert!(text.contains("heads/dev"), "{text}");
}

/// A branch name that needs quoting is **still quoted** when it carries the mark — the mark is
/// stikk's prose beside the identifier, never part of it, so the two rules do not bleed together.
#[test]
fn a_marked_branch_name_is_still_rendered_as_an_identifier() {
    let overlay = Overlay::RefPicker {
        refs: vec!["heads/ev\u{202e}il".into()],
        cursor: 0,
        unpublished_main: false,
        unpublished_current: true,
    };
    let text = draw_at(&overlay, 80, 24);
    assert!(
        !text.contains('\u{202e}'),
        "no override reaches the terminal"
    );
    assert!(
        text.contains("\\u202e"),
        "it is written as its escape: {text}"
    );
    assert!(text.contains("(not yet published)"), "{text}");
}

/// **RFC 037 Handoff B's capture, at exactly 80 columns**: the picker on a fresh repository, and
/// after the first seal. Reproduce with
/// `cargo test -p stikk-tui --lib capture_ -- --nocapture`.
#[test]
fn capture_rfc037_ref_picker_at_80_columns() {
    let fresh = Overlay::RefPicker {
        refs: vec!["heads/main".into()],
        cursor: 0,
        unpublished_main: false,
        unpublished_current: true,
    };
    let sealed = Overlay::RefPicker {
        refs: vec!["heads/main".into(), "heads/dev".into(), "tags/v1".into()],
        cursor: 0,
        unpublished_main: false,
        unpublished_current: false,
    };
    for (label, overlay) in [
        ("the picker on a fresh repository, at prikk 0.51", &fresh),
        ("the picker after the first seal", &sealed),
    ] {
        println!("--- {label} (80 columns) ---\n{}", draw_at(overlay, 80, 16));
    }
    assert!(draw_at(&fresh, 80, 16).contains("(not yet published)"));
    assert!(!draw_at(&sealed, 80, 16).contains("(not yet published)"));
}

// =============================================================================================
// RFC 044 — the name prompts and the result card.
// =============================================================================================

/// A maintainer-ready 0.52 session, so the previews below carry the summary a real reader sees
/// rather than the Viewer's missing-key warning.
fn ref_write_backend() -> stikk_prikk::NullBackend {
    let current = stikk_model::CurrentBranch::Branch(
        stikk_model::RefName::parse("heads/main").expect("a ref name"),
    );
    stikk_prikk::NullBackend::supported()
        .with_version(0, 52, 0)
        .with_orientation(stikk_prikk::Orientation {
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
        .with_readiness(stikk_prikk::ReadinessReport {
            readiness: stikk_model::Readiness {
                author: RoleReadiness::Unknown,
                maintainer: RoleReadiness::Unknown,
                read_only: false,
                author_retired: false,
            },
            author: stikk_prikk::RoleDetail::default(),
            maintainer: stikk_prikk::RoleDetail::default(),
        })
        // The preview resolves the source's tip itself (RFC 044 decision 6), so the captures
        // need a lineage to resolve against or they would show a card no real session shows.
        .with_history(stikk_prikk::History {
            reff: "heads/main".to_string(),
            blocks: vec![stikk_prikk::BlockRow {
                block_id: "7f3a9c21".repeat(8),
                ref_state_id: "6bfe4884".repeat(8),
                update_seq: 2,
                kind: "Normal".to_string(),
                rollback_block: false,
                parents: 1,
                // **This fixture makes no claim about parentage** (RFC 091 decision 1): the card
                // resolves a ref's tip by id, and asks nothing about which block a block was made
                // from. `NotReported` is the value that makes no claim.
                parent_block_ids: stikk_prikk::ParentsNamed::NotReported,
                patches: 1,
                rollback_patches: 0,
                required_attestations: 0,
                messages: Vec::new(),
                previous_ref_state: None,
            }],
        })
}

fn ref_write_confirmation(preview: stikk_core::RefWritePreview) -> Overlay {
    match preview {
        stikk_core::RefWritePreview::Ready { token } => Overlay::Confirmation {
            summary: Box::new(token.summary().clone()),
            tier: token.tier(),
            typed: String::new(),
            error: None,
        },
        stikk_core::RefWritePreview::Blocked(reason) => panic!("expected Ready, got {reason}"),
    }
}

/// **The prefix is shown, never typed** (decision 5), and the prompt names what it targets.
#[test]
fn the_branch_name_prompt_shows_the_prefix_and_the_source() {
    let text = draw(&Overlay::RefName {
        kind: RefNameKind::Branch,
        source: "heads/main".to_string(),
        typed: "feature".to_string(),
    });
    assert!(text.contains("heads/feature"), "{text}");
    assert!(text.contains("Branch from"), "{text}");
    assert!(text.contains("A name is required"), "{text}");
}

/// A tag's message prompt says plainly that **empty is an answer** — the commit message prompt's
/// `Enter` refuses an empty line, and a reader carrying that habit here would never find out.
#[test]
fn the_tag_message_prompt_says_an_empty_message_is_allowed() {
    let text = draw(&Overlay::TagMessage {
        name: "tags/v1".to_string(),
        target: "heads/main".to_string(),
        typed: String::new(),
    });
    assert!(text.contains("optional"), "{text}");
    assert!(text.contains("carries none"), "{text}");
}

/// The result card shows **prikk's lines, in order and unaltered**, in the quoted region the
/// refusal card uses for prikk's own prose -- and nothing stikk wrote is inside it.
#[test]
fn the_result_card_quotes_prikks_lines_verbatim() {
    let text = draw(&Overlay::RefWriteResult {
        kind: RefWriteKind::CreateBranch,
        lines: vec![
            "created branch heads/feature".to_string(),
            "update_seq: 1".to_string(),
        ],
    });
    assert!(text.contains("prikk reported"), "{text}");
    assert!(text.contains("created branch heads/feature"), "{text}");
    assert!(text.contains("update_seq: 1"), "{text}");
    let quoted = text.lines().filter(|l| l.contains('\u{2502}')).count();
    assert!(quoted >= 2, "both lines carry the quote bar:\n{text}");
}

/// **Repository text is inert** (`C-T2a`): a line prikk printed cannot carry a control character
/// into the terminal, even on the success path.
#[test]
fn a_result_line_is_inert() {
    let text = draw(&Overlay::RefWriteResult {
        kind: RefWriteKind::CreateTag,
        lines: vec!["created tag tags/\u{202e}evil".to_string()],
    });
    assert!(
        text.contains("\\u202e"),
        "it is written as its escape: {text}"
    );
}

/// **RFC 044's captures, at exactly 80 columns**: the three previews, both prompts, and a result
/// screen. Reproduce with `cargo test -p stikk-tui --lib capture_ -- --nocapture`.
#[test]
fn capture_rfc044_ref_writes_at_80_columns() {
    let backend = ref_write_backend();
    let repo = std::path::Path::new("/repo");
    let create_branch = ref_write_confirmation(
        stikk_core::create_branch_preview(&backend, repo, "heads/feature", "heads/main")
            .expect("reads"),
    );
    let create_tag = ref_write_confirmation(
        stikk_core::create_tag_preview(
            &backend,
            repo,
            stikk_core::NewTag {
                name: "tags/v1",
                target: "heads/main",
                message: "first release",
            },
        )
        .expect("reads"),
    );
    let close_branch = ref_write_confirmation(
        stikk_core::close_branch_preview(&backend, repo, "heads/old").expect("reads"),
    );
    let name_prompt = Overlay::RefName {
        kind: RefNameKind::Branch,
        source: "heads/main".to_string(),
        typed: "feature".to_string(),
    };
    let tag_message = Overlay::TagMessage {
        name: "tags/v1".to_string(),
        target: "heads/main".to_string(),
        typed: "first release".to_string(),
    };
    let result = Overlay::RefWriteResult {
        kind: RefWriteKind::CloseBranch,
        lines: vec![
            "closed branch heads/old".to_string(),
            format!("RefState: {}", "7f3a9c21".repeat(8)),
            "nothing was reclaimed; the pointer, its history, and every object remain, and the \
             branch is recoverable"
                .to_string(),
        ],
    };
    for (label, overlay, height) in [
        ("create a branch \u{2014} the preview", &create_branch, 22),
        ("create a tag \u{2014} the preview", &create_tag, 22),
        ("close a branch \u{2014} the preview", &close_branch, 22),
        ("the name prompt", &name_prompt, 14),
        ("the tag message prompt", &tag_message, 14),
        ("close a branch \u{2014} the result", &result, 16),
    ] {
        println!(
            "--- {label} (80 columns) ---\n{}",
            draw_at(overlay, 80, height)
        );
    }
    // The captures are evidence, not decoration: each one has to actually hold its content.
    assert!(draw_at(&create_branch, 80, 22).contains("heads/feature"));
    assert!(draw_at(&create_tag, 80, 22).contains("tags/v1"));
    assert!(draw_at(&close_branch, 80, 22).contains("Nothing is reclaimed"));
    // **The block the source is on is on the card** (decision 6; review v1 C2).
    for preview in [&create_branch, &create_tag, &close_branch] {
        assert!(
            draw_at(preview, 80, 22).contains("7f3a9c217f3a"),
            "every preview names the block its ref is on:\n{}",
            draw_at(preview, 80, 22)
        );
    }
    assert!(draw_at(&name_prompt, 80, 14).contains("heads/feature"));
    assert!(draw_at(&tag_message, 80, 14).contains("first release"));
    assert!(draw_at(&result, 80, 16).contains("closed branch heads/old"));
}

// =============================================================================================
// RFC 045 — the switch card and its result.
// =============================================================================================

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

/// A 0.52 session on `heads/main` whose comparison with `heads/feature` is `entries`.
fn switch_backend(entries: Vec<stikk_prikk::DiffEntry>) -> stikk_prikk::NullBackend {
    let current = stikk_model::CurrentBranch::Branch(
        stikk_model::RefName::parse("heads/main").expect("a ref name"),
    );
    stikk_prikk::NullBackend::supported()
        .with_version(0, 52, 0)
        .with_orientation(stikk_prikk::Orientation {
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
        .with_history(stikk_prikk::History {
            reff: "heads/feature".to_string(),
            blocks: vec![stikk_prikk::BlockRow {
                block_id: "7f3a9c21".repeat(8),
                ref_state_id: "6bfe4884".repeat(8),
                update_seq: 2,
                kind: "Normal".to_string(),
                rollback_block: false,
                parents: 1,
                // **This fixture makes no claim about parentage** (RFC 091 decision 1): the card
                // resolves a ref's tip by id, and asks nothing about which block a block was made
                // from. `NotReported` is the value that makes no claim.
                parent_block_ids: stikk_prikk::ParentsNamed::NotReported,
                patches: 1,
                rollback_patches: 0,
                required_attestations: 0,
                messages: Vec::new(),
                previous_ref_state: None,
            }],
        })
        .with_diff(stikk_prikk::Diff {
            from: switch_side("heads/main"),
            to: switch_side("heads/feature"),
            entries,
            unsupported_paths: Vec::new(),
        })
}

fn switch_card(entries: Vec<stikk_prikk::DiffEntry>) -> Overlay {
    let backend = switch_backend(entries);
    match stikk_core::switch_preview(&backend, std::path::Path::new("/repo"), "heads/feature")
        .expect("reads")
    {
        stikk_core::SwitchPreview::Ready { token } => Overlay::Confirmation {
            summary: Box::new(token.summary().clone()),
            tier: token.tier(),
            typed: String::new(),
            error: None,
        },
        stikk_core::SwitchPreview::Blocked(reason) => panic!("expected Ready, got {reason}"),
    }
}

/// **The card says no signing key is used**, rather than naming a capability the switch never
/// consumes (RFC 045 §3c).
#[test]
fn a_switch_card_consumes_no_signing_key() {
    let text = draw(&switch_card(vec![switch_entry("a.txt", "modified")]));
    assert!(text.contains("Consumes: no signing key"), "{text}");
    assert!(!text.contains("MAINTAINER"), "{text}");
}

/// Every path is marked written or deleted, and the counts agree with the rows.
#[test]
fn a_switch_card_marks_every_path_written_or_deleted() {
    let text = draw(&switch_card(vec![
        switch_entry("a.txt", "modified"),
        switch_entry("c.txt", "added"),
        switch_entry("b.txt", "deleted"),
    ]));
    assert!(text.contains("2 written, 1 deleted"), "{text}");
    for (mark, path) in [
        ("written", "a.txt"),
        ("written", "c.txt"),
        ("deleted", "b.txt"),
    ] {
        assert!(
            text.lines().any(|l| l.contains(mark) && l.contains(path)),
            "{mark} {path} is not on the card:\n{text}"
        );
    }
}

/// **A plan too tall for the card says what it is not showing** (§3c) — never a silent cut.
#[test]
fn a_switch_card_that_cannot_hold_every_path_says_how_many_it_hid() {
    let entries: Vec<_> = (0..40)
        .map(|i| switch_entry(&format!("src/file-{i:03}.rs"), "modified"))
        .collect();
    let card = switch_card(entries);
    let text = draw_at(&card, 80, 24);
    assert!(
        text.contains("more not shown") || text.contains("none shown here"),
        "a plan that does not fit must say so:\n{text}"
    );
    assert!(
        text.contains("Enter to confirm"),
        "and the affordance is never what gives way:\n{text}"
    );
}

/// **An empty plan says the switch writes nothing**, rather than showing a blank list.
#[test]
fn an_empty_plan_says_the_switch_writes_nothing() {
    let text = draw(&switch_card(Vec::new()));
    assert!(text.contains("writes nothing"), "{text}");
    assert!(text.contains("0 written, 0 deleted"), "{text}");
}

/// A path is repository text, so it is inert on the card too (`C-T2a`).
#[test]
fn a_planned_path_is_inert() {
    let text = draw(&switch_card(vec![switch_entry(
        "src/\u{202e}evil.rs",
        "modified",
    )]));
    assert!(text.contains("\\u202e"), "{text}");
}

/// The result card keeps prikk's two streams apart and labelled (decision 8).
#[test]
fn the_switch_result_keeps_the_two_streams_apart() {
    let text = draw(&Overlay::SwitchResult {
        printed: vec![
            "switched from heads/main to heads/feature".to_string(),
            "files written: 2".to_string(),
        ],
        noted: vec!["note: replayed from the snapshot fallback".to_string()],
    });
    assert!(text.contains("prikk reported"), "{text}");
    assert!(text.contains("and noted"), "{text}");
    assert!(text.contains("switched from heads/main"), "{text}");
    assert!(text.contains("snapshot fallback"), "{text}");
}

/// An ordinary switch notes nothing, and the card shows no empty section for it.
#[test]
fn a_switch_result_with_no_notes_shows_no_note_section() {
    let text = draw(&Overlay::SwitchResult {
        printed: vec!["switched from heads/main to heads/feature".to_string()],
        noted: Vec::new(),
    });
    assert!(text.contains("prikk reported"), "{text}");
    assert!(!text.contains("and noted"), "{text}");
}

/// **RFC 045's captures, at exactly 80 columns**: the preview with a few paths, the preview with
/// overflow, an empty plan, and the result card. Reproduce with
/// `cargo test -p stikk-tui --lib capture_ -- --nocapture`.
#[test]
fn capture_rfc045_switch_at_80_columns() {
    let few = switch_card(vec![
        switch_entry("src/app.rs", "modified"),
        switch_entry("src/switch.rs", "added"),
        switch_entry("src/old.rs", "deleted"),
    ]);
    let many = switch_card(
        (0..40)
            .map(|i| switch_entry(&format!("crates/stikk-core/src/file-{i:03}.rs"), "modified"))
            .collect(),
    );
    let empty = switch_card(Vec::new());
    let result = Overlay::SwitchResult {
        printed: vec![
            "switched from heads/main to heads/feature".to_string(),
            "files written: 2".to_string(),
            "files unchanged: 0".to_string(),
            "files deleted: 1".to_string(),
        ],
        noted: vec!["note: replayed from the snapshot fallback".to_string()],
    };
    for (label, overlay, height) in [
        ("switch \u{2014} the preview, a few paths", &few, 24),
        (
            "switch \u{2014} the preview, more paths than fit",
            &many,
            24,
        ),
        (
            "switch \u{2014} two branches with the same files",
            &empty,
            20,
        ),
        ("switch \u{2014} the result", &result, 18),
    ] {
        println!(
            "--- {label} (80 columns) ---\n{}",
            draw_at(overlay, 80, height)
        );
    }
    assert!(draw_at(&few, 80, 24).contains("src/switch.rs"));
    assert!(draw_at(&many, 80, 24).contains("not shown"));
    assert!(draw_at(&empty, 80, 20).contains("writes nothing"));
    assert!(draw_at(&result, 80, 18).contains("files deleted: 1"));
}

// =============================================================================================
// RFC 034 Handoff C — the declarations card drops whole declarations.
// =============================================================================================

fn refused_declarations(n: usize) -> Overlay {
    Overlay::CommitWouldRefuseDeclarations {
        declarations: (0..n)
            .map(|i| stikk_core::RefusedDeclaration {
                old_path: format!("src/old-{i:02}.rs"),
                new_path: format!("src/new-{i:02}.rs"),
                reason: format!(
                    "precondition not met: declared rename src/old-{i:02}.rs -> src/new-{i:02}.rs: \
                     the destination already exists in the baseline; drop the declaration or \
                     remove the destination"
                ),
            })
            .collect(),
    }
}

/// **The card fits by construction at 80×24**, and says how many declarations it dropped.
///
/// It is the clipping that made this worth fixing: the overlay does not scroll, so a row past
/// the fold could never be reached, and the cut could land inside a declaration — a heading and
/// `prikk reported —` with nothing under it.
#[test]
fn the_declarations_card_fits_and_says_what_it_dropped() {
    let text = draw_at(&refused_declarations(6), 80, 24);
    assert!(
        !advertises_more(&text),
        "the card must no longer clip at 80x24:\n{text}"
    );
    assert!(
        text.contains("more declarations prikk would refuse"),
        "and it must say how many it dropped:\n{text}"
    );
    assert!(
        text.contains("Esc: close"),
        "the affordances are never what gives way:\n{text}"
    );
}

/// **Only whole declarations are shown**: every heading on the card has prikk's reason under it,
/// and no heading is the last thing before the remainder line.
#[test]
fn no_declaration_is_cut_in_half() {
    let text = draw_at(&refused_declarations(6), 80, 24);
    let rows: Vec<&str> = text.lines().collect();
    // **A heading, not prikk's prose.** The intro wraps onto a line beginning *"declared rename
    // below…"*, and prikk's own reason quotes the words back — so a heading is a row that begins
    // with them **and** carries the arrow between the two paths.
    let headings: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| is_declaration_heading(row))
        .map(|(i, _)| i)
        .collect();
    assert!(!headings.is_empty(), "at least one is shown:\n{text}");
    for at in headings {
        let rest = rows.get(at + 1..).unwrap_or_default();
        assert!(
            rest.iter().any(|row| row.contains("prikk reported")),
            "a heading at row {at} has no reason under it:\n{text}"
        );
        // Its quoted reason has at least one row, so the attribution is never the last thing.
        let attribution = rest
            .iter()
            .position(|row| row.contains("prikk reported"))
            .unwrap_or_default();
        assert!(
            rest.get(attribution + 1)
                .is_some_and(|row| row.contains('\u{2502}')),
            "a `prikk reported` with nothing quoted under it:\n{text}"
        );
    }
}

/// **The first declaration is always whole**, even where it alone overflows — it is the one
/// prikk's commit would stop on first, and a card showing none of them would say nothing.
#[test]
fn the_first_declaration_is_kept_whatever_its_size() {
    let text = draw_at(&refused_declarations(6), 80, 10);
    assert!(
        text.contains("src/old-00.rs"),
        "the first declaration survives a squeeze:\n{text}"
    );
    // This is the one case the card may still clip, and `Panel` still says so.
    assert!(
        advertises_more(&text) || text.contains("more declarations"),
        "and it is still honest about it:\n{text}"
    );
}

/// One declaration that fits is shown with no remainder line at all.
#[test]
fn a_single_declaration_that_fits_says_nothing_about_more() {
    let text = draw_at(&refused_declarations(1), 80, 24);
    assert!(text.contains("src/old-00.rs"), "{text}");
    assert!(!text.contains("more declaration"), "{text}");
    assert!(!advertises_more(&text), "{text}");
}

/// **The remainder line counts exactly what it hid**, and names no key and no view.
#[test]
fn the_remainder_line_counts_what_it_hid() {
    // At 80x24 the card holds two of six, so four are unshown. Read the count off the card
    // rather than asserting a number this test computed a second time.
    let text = draw_at(&refused_declarations(6), 80, 24);
    let shown = text
        .lines()
        .filter(|row| is_declaration_heading(row))
        .count();
    assert!(
        text.contains(&format!("and {} more declarations", 6 - shown)),
        "{shown} shown, so the line must say {} more:\n{text}",
        6 - shown
    );
    assert!(
        !text.contains("Esc dismisses"),
        "no key is invited:\n{text}"
    );
    for line in [
        stikk_core::unshown_declarations_line(1),
        stikk_core::unshown_declarations_line(4),
    ] {
        assert!(!line.contains("Esc"), "{line}");
        assert!(
            !line.contains("Compare"),
            "no view that does not list them: {line}"
        );
    }
    assert_eq!(
        stikk_core::unshown_declarations_line(1),
        "and 1 more declaration prikk would refuse, with its own reason",
        "the singular reads as one"
    );
}

/// A row that heads one declaration: it begins with stikk's own words and carries the arrow
/// between the two paths. The intro's wrap and prikk's quoted reason both contain the phrase and
/// neither is a heading.
fn is_declaration_heading(row: &str) -> bool {
    let content: String = row.chars().filter(|c| !"│┌┐└┘─".contains(*c)).collect();
    let content = content.trim_start();
    content.starts_with("declared rename ") && content.contains(" \u{2192} ")
}

/// **RFC 034 Handoff C's capture, at exactly 80 columns.** Reproduce with
/// `cargo test -p stikk-tui --lib capture_ -- --nocapture`.
#[test]
fn capture_rfc034c_declarations_card_at_80_columns() {
    for (label, overlay) in [
        ("six refused declarations", refused_declarations(6)),
        ("one, which fits outright", refused_declarations(1)),
    ] {
        println!(
            "--- {label} (80 columns) ---\n{}",
            draw_at(&overlay, 80, 24)
        );
    }
    assert!(!advertises_more(&draw_at(&refused_declarations(6), 80, 24)));
}

// =============================================================================================
// RFC 047 decision 6 — the merge's confirmation card and its result
// =============================================================================================

/// A merge summary with `lines` of prikk's plan under it.
///
/// **Built by `stikk_core::merge_preview`, not written here.** The card's consequence says the
/// one fact the reader is confirming (review v1 C2), and a copy of that sentence in this file
/// would drift from the one that ships -- which is how a capture stops being evidence.
fn merge_summary(lines: Vec<String>) -> stikk_core::ConfirmationSummary {
    const BASELINE: &str = "88f34150e09929a618d75865609d7ba5d88a6f24937dbbb6f53d2214a1312d52";
    let block = |id: &str, seq: u64, kind: &str, parents: u64| stikk_prikk::BlockRow {
        block_id: id.to_string(),
        ref_state_id: format!("rs-{id}"),
        update_seq: seq,
        kind: kind.to_string(),
        rollback_block: false,
        parents,
        // **This fixture makes no claim about parentage** (RFC 091 decision 1): the merge card
        // reads the baseline by id, and asks nothing about which block a block was made from.
        parent_block_ids: stikk_prikk::ParentsNamed::NotReported,
        patches: 1,
        rollback_patches: 0,
        required_attestations: 0,
        messages: Vec::new(),
        previous_ref_state: None,
    };
    // `heads/feature` is merged **into** `heads/main`, and neither is the current branch.
    let backend = stikk_prikk::NullBackend::supported()
        .with_refs(vec![
            stikk_prikk::RefEntry {
                name: "heads/main".to_string(),
                id: "e".repeat(64),
                closed: false,
                received: false,
            },
            stikk_prikk::RefEntry {
                name: "heads/feature".to_string(),
                id: "e".repeat(64),
                closed: false,
                received: false,
            },
        ])
        .with_orientation(stikk_prikk::Orientation {
            queued_patches: 0,
            queued_target: None,
            main_ref_state: None,
            trailing_partial_wal_bytes: 0,
            interrupted_materialization: None,
            active_patch_warning: None,
            current_branch: stikk_model::CurrentBranch::Branch(
                stikk_model::RefName::parse("heads/other").expect("a ref name"),
            ),
        })
        .with_history_of(
            "heads/main",
            stikk_prikk::History {
                reff: "heads/main".to_string(),
                blocks: vec![
                    block("6d17f5f225b7", 3, "Normal", 1),
                    block(BASELINE, 1, "Root", 0),
                ],
            },
        )
        .with_history_of(
            "heads/feature",
            stikk_prikk::History {
                reff: "heads/feature".to_string(),
                blocks: vec![
                    block("d967f47871e7", 2, "Normal", 1),
                    block(BASELINE, 1, "Root", 0),
                ],
            },
        )
        .with_merge_plan(lines, stikk_prikk::MergeOutcome::Confluent);
    let preview = stikk_core::merge_preview(
        &backend,
        std::path::Path::new("/repo"),
        "heads/main",
        "heads/feature",
        "88f34150e099",
        50,
    )
    .expect("a preview");
    let stikk_core::MergePreview::Ready { token } = preview else {
        panic!("expected a ready preview, got {preview:?}")
    };
    token.summary().clone()
}

/// prikk 0.53.0's own confluent plan, from `measure047-0.53.txt`.
fn measured_plan() -> Vec<String> {
    [
        "merge plan",
        "baseline block: 88f34150e099",
        "left selector: ref heads/main",
        "left target block: 6d17f5f225b7",
        "right selector: ref heads/feature",
        "right target block: d967f47871e7",
        "status: ConfluentSubset",
        "evidence outcome: Confluent",
        "reason: proven_confluent",
    ]
    .iter()
    .map(ToString::to_string)
    .collect()
}

/// **Capture: the merge confirmation at 80×24.**
#[test]
fn capture_the_merge_confirmation_at_80x24() {
    let overlay = Overlay::Confirmation {
        summary: Box::new(merge_summary(measured_plan())),
        tier: Tier::Three,
        typed: String::new(),
        error: None,
    };
    let text = draw_at(&overlay, 80, 24);
    println!("{text}");
    assert!(text.contains("Merge"), "{text}");
    // **Every row with stikk's own word for it** (review v1 C1): a reader at Tier Three can see
    // which branch gains the merge block without reading prikk's plan for it.
    let flat = flattened(&text);
    for row in [
        "from heads/feature",
        "into heads/main",
        "baseline 88f34150e099",
        // feature's tip: what this merge adopts.
        "from's tip d967f47871e7",
    ] {
        assert!(flat.contains(row), "missing {row:?}: {text}");
    }
    assert!(text.contains("MAINTAINER"), "{text}");
    // **At 24 rows prikk's nine-line plan does not fit**, so the card keeps whole lines, in
    // prikk's order, and says where the rest is. It never reorders them to surface the verdict:
    // the lines are prikk's, in prikk's order (`ER-02`), and the card is armed only for a plan
    // stikk already read as `Confluent`.
    assert!(text.contains("merge plan"), "{text}");
    assert!(text.contains("not shown"), "{text}");
    // Given room, the whole plan is there, verdict included.
    let tall = draw_at(
        &Overlay::Confirmation {
            summary: Box::new(merge_summary(measured_plan())),
            tier: Tier::Three,
            typed: String::new(),
            error: None,
        },
        80,
        40,
    );
    assert!(tall.contains("evidence outcome: Confluent"), "{tall}");
    assert!(!tall.contains("not shown"), "{tall}");
}

/// Every bordered row of a panel, as the text between its two `│` columns.
///
/// Rows that are not part of a panel — the blank screen around it, and the `┌`/`└` edges — are
/// skipped, so what comes back is exactly the columns a renderer may write into.
fn panel_rows(screen: &str) -> Vec<String> {
    screen
        .lines()
        .filter_map(|line| {
            let first = line.find('│')?;
            let last = line.rfind('│')?;
            (last > first).then(|| line[first + '│'.len_utf8()..last].to_string())
        })
        .collect()
}

/// **The prose gutter** (RFC 013 Handoff B): stikk's own prose keeps one column clear of the right
/// border, so no word of stikk's reads as cut off.
///
/// The merge card at 80×24 is the measured case. Before the rule its consequence drew
/// *"…from this baseline. A│"* — a bare `A` against the border, which reads as a word truncated
/// rather than a word that happened to fit.
///
/// **Every row on this card is one the rule covers**: its targets, prikk's plan lines and the
/// consequence all fall short of the border here, so the assertion is over all of them. What
/// stops this from narrowing identifiers too is
/// [`an_identifier_row_still_uses_the_last_inner_column`], which fails if the full width shrinks.
#[test]
fn the_prose_gutter_keeps_stikks_words_off_the_right_border() {
    let text = draw_at(
        &Overlay::Confirmation {
            summary: Box::new(merge_summary(measured_plan())),
            tier: Tier::Three,
            typed: String::new(),
            error: None,
        },
        80,
        24,
    );
    for row in panel_rows(&text) {
        assert!(
            row.ends_with(' '),
            "a row reaches the right border: {row:?}\n{text}"
        );
    }
    // The card still says everything it said: the targets on one row each, the baseline id whole.
    let flat = flattened(&text);
    for row in [
        "from heads/feature",
        "into heads/main",
        "baseline 88f34150e099",
        "from's tip d967f47871e7",
    ] {
        assert!(flat.contains(row), "missing {row:?}: {text}");
    }
    // And the consequence is whole, which is what the gutter must not cost.
    assert!(
        flat.contains("prikk's plan reports the two sides confluent from this baseline."),
        "{text}"
    );
    assert!(flat.contains("a refusal writes nothing."), "{text}");
}

/// **An identifier keeps the full inner width**, which is why the gutter is prose-only.
///
/// `block id: ` plus 64 hex is **exactly** the inner width of a 78-wide card once its two-column
/// indent is counted (2 + 10 + 64 = 76), so one column of gutter would fold a block id onto a
/// second row. This fails the day someone gives `SEAL_TEXT_WIDTH` a gutter: the id stops being
/// contiguous, and its row stops ending in the last inner column.
#[test]
fn an_identifier_row_still_uses_the_last_inner_column() {
    let id = "b".repeat(64);
    let text = draw(&Overlay::SealResult {
        result: seal_result(vec![]),
    });
    // Contiguous: a fold would put a newline and a border through it.
    assert!(text.contains(&id), "the block id folded:\n{text}");
    let row = panel_rows(&text)
        .into_iter()
        .find(|row| row.contains(&id))
        .unwrap_or_else(|| panic!("no row holds the block id:\n{text}"));
    assert!(
        row.ends_with('b'),
        "the block id no longer reaches the last inner column, so the full width has shrunk: \
         {row:?}\n{text}"
    );
}

/// **Capture: a plan too tall for the card** — whole lines are dropped and the card says how
/// many, rather than stopping mid-plan (RFC 047 decision 6; RFC 034 Handoff C's rule).
#[test]
fn capture_an_overflowing_plan_on_the_card_at_80x24() {
    let long: Vec<String> = (0..40)
        .map(|n| format!("item {n:02}: {} something prikk reported", "x".repeat(60)))
        .collect();
    let overlay = Overlay::Confirmation {
        summary: Box::new(merge_summary(long)),
        tier: Tier::Three,
        typed: String::new(),
        error: None,
    };
    let text = draw_at(&overlay, 80, 24);
    println!("{text}");
    // **It says what it gave up**, and names where the whole plan is.
    assert!(text.contains("not shown"), "{text}");
    assert!(text.contains("Merge plan view"), "{text}");
    // **The consequence and the affordances are never given up for it** (wrapped across rows,
    // so checked with whitespace normalised).
    assert!(
        flattened(&text).contains("prikk merges only what it has proven confluent"),
        "{text}"
    );
    assert!(text.contains("Enter to confirm"), "{text}");
    // **No half-drawn line**: every `item NN:` on screen is a line that was kept whole, so the
    // last one visible is followed by its own text, never cut mid-wrap without its remainder.
    let shown = text.matches("item ").count();
    assert!(shown >= 1, "at least one line is kept: {text}");
}

/// **Capture: the result at 80×24** — prikk's lines, and stikk's one line about the worktree.
#[test]
fn capture_the_merge_result_at_80x24() {
    // **The same direction the confirmation's fixture uses** (review v1 C1): `heads/feature`
    // merged into `heads/main`. Two captures of one flow disagreeing about which way it went is
    // the confusion the labels were added to prevent.
    let overlay = Overlay::MergeResult {
        printed: vec![
            "merged heads/feature into heads/main".to_string(),
            "baseline block: 88f34150e09929a618d75865609d7ba5d88a6f24937dbbb6f53d2214a1312d52"
                .to_string(),
            "adopted patches: 1".to_string(),
            "block id: 01163541294c3c5258cb92ea2e21f106c628fd9acf250a97c04831bb85678ad4"
                .to_string(),
        ],
    };
    let text = draw_at(&overlay, 80, 24);
    println!("{text}");
    assert!(text.contains("Merged"), "{text}");
    assert!(
        text.contains("merged heads/feature into heads/main"),
        "{text}"
    );
    // **stikk's own line, because prikk does not say it**: the worktree is unchanged.
    // Wrapped across rows, so the sentence is checked through `flattened`.
    let flowed = flattened(&text);
    assert!(flowed.contains("The worktree is unchanged."), "{text}");
    assert!(
        flowed.contains("(s in the ref picker) to have its files."),
        "{text}"
    );
}

// =============================================================================================
// RFC 050 Handoff B — the import card and its result.
//
// **Built by `stikk_core::import_preview`, not written here**, for the reason the merge card's
// fixture gives: a copy of the consequence in this file would drift from the one that ships,
// which is how a capture stops being evidence.
// =============================================================================================

/// The card `I` raises for a bundle newer than anything received.
fn import_summary() -> stikk_core::ConfirmationSummary {
    const TIP: &str = "ff2b1bb2183deade7783dd25bdd37b101206e12280b16096731849be62901a99";
    let backend = stikk_prikk::NullBackend::supported()
        .with_version(0, 53, 0)
        .with_bundle_verify(vec![
            "bundle verifies: heads/main".to_string(),
            format!("tip block: {TIP}"),
            "author key material: 1 present (continuity only, not a trust decision)".to_string(),
        ])
        .with_bundle_preview(stikk_prikk::BundlePreviewRead {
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
        })
        .with_refs(Vec::new());
    let preview = stikk_core::import_preview(
        &backend,
        std::path::Path::new("/repo"),
        std::path::Path::new("/home/someone/downloads/v2.bundle"),
        stikk_core::BUNDLE_LINEAGE_LIMIT,
    )
    .expect("a preview");
    let stikk_core::ImportPreview::Ready { token } = preview else {
        panic!("a first import arms");
    };
    token.summary().clone()
}

/// **Capture: the import confirmation at 80×24.**
#[test]
fn capture_the_import_confirmation_at_80x24() {
    let overlay = Overlay::Confirmation {
        summary: Box::new(import_summary()),
        tier: Tier::Two,
        typed: String::new(),
        error: None,
    };
    let text = draw_at(&overlay, 80, 24);
    println!("{text}");
    assert!(text.contains("Import"), "{text}");
    // **Every row with stikk's own word for it**: which value is the branch being written and
    // which the block being brought in is not guessable from two bare strings.
    assert!(text.contains("received as"), "{text}");
    assert!(text.contains("remotes/heads/main"), "{text}");
    assert!(text.contains("tip"), "{text}");
    assert!(text.contains("/home/someone/downloads/v2.bundle"), "{text}");
    // **No key is claimed, and the card says so rather than leaving the row out.** `capability:
    // None` renders *"Consumes: no signing key"*, which is the answer a reader of a write card
    // wants stated; an absent row would read as an omission.
    assert!(text.contains("Consumes: no signing key"), "{text}");
    assert!(!text.contains("MAINTAINER"), "{text}");
    assert!(!text.contains("AUTHOR"), "{text}");
    // **The card does not fit at 80 × 24, so no confirmation is offered yet** (RFC 060 decision 3):
    // what the reader is shown is the way to the rest of it.
    assert!(
        text.contains("read to the end to confirm"),
        "the gate, while the card is only part shown:\n{text}"
    );
    assert!(!text.contains("Enter to confirm"), "{text}");
    // And once it has been read to the end, an explicit yes — never a typed name, at Tier Two.
    let (whole, presses) = read_to_the_end(&overlay, 80, 24);
    println!("--- after {presses} presses of ↓\n{whole}");
    assert!(whole.contains("Enter to confirm"), "{whole}");
    assert!(!whole.contains("to confirm:"), "{whole}");
    // prikk's caveat is on the card, in prikk's words.
    assert!(flattened(&text).contains("not a trust decision"), "{text}");
}

/// **Capture: the import result at 80×24** — prikk's lines, and stikk's one line about what a
/// received branch is.
#[test]
fn capture_the_import_result_at_80x24() {
    let overlay = Overlay::ImportResult {
        printed: vec![
            "received remotes/heads/main".to_string(),
            "objects: 9".to_string(),
            "new objects: 3".to_string(),
            "note: no local ref was created or advanced, and no MAINTAINER key was trusted"
                .to_string(),
        ],
    };
    let text = draw_at(&overlay, 80, 24);
    println!("{text}");
    assert!(text.contains("Imported"), "{text}");
    assert!(text.contains("received remotes/heads/main"), "{text}");
    // prikk's note is kept whole -- it is the sentence that says nothing of the reader's moved.
    //
    // **Rejoined without a separator**, because this is `wrap_verbatim`: it hard-splits one
    // value at the row's width, mid-word where the width falls mid-word, and since RFC 056
    // Handoff B it splits evenly, so where that is has moved. What must hold is that every
    // character is still on the screen, in order.
    assert!(
        quoted_rejoined(&text).contains("no local ref was created or advanced"),
        "{text}"
    );
    // **stikk's own line, because prikk does not say it**: how to take this work further.
    assert!(
        flattened(&text).contains("Taking its work into a branch of yours is a merge"),
        "{text}"
    );
}

/// The card `E` raises for an open, published branch and a destination outside the repository.
///
/// **Built by `stikk_core::export_preview`**, for the reason the merge and import fixtures give.
fn export_summary(out: &std::path::Path) -> stikk_core::ConfirmationSummary {
    let backend = stikk_prikk::NullBackend::supported()
        .with_version(0, 53, 0)
        .with_refs(vec![stikk_prikk::RefEntry {
            name: "heads/main".to_string(),
            id: "e".repeat(64),
            closed: false,
            received: false,
        }])
        .with_history_of(
            "heads/main",
            stikk_prikk::History {
                reff: "heads/main".to_string(),
                blocks: vec![stikk_prikk::BlockRow {
                    block_id: "6d17f5f225b7".to_string() + &"0".repeat(52),
                    ref_state_id: "r".repeat(64),
                    update_seq: 3,
                    kind: "Normal".to_string(),
                    rollback_block: false,
                    parents: 1,
                    // **This fixture makes no claim about parentage** (RFC 091 decision 1): the card
                    // resolves a ref's tip by id, and asks nothing about which block a block was made
                    // from. `NotReported` is the value that makes no claim.
                    parent_block_ids: stikk_prikk::ParentsNamed::NotReported,
                    patches: 1,
                    rollback_patches: 0,
                    required_attestations: 0,
                    messages: Vec::new(),
                    previous_ref_state: None,
                }],
            },
        );
    let preview = stikk_core::export_preview(
        &backend,
        std::path::Path::new("/home/someone/work/my-repo"),
        "heads/main",
        out,
    )
    .expect("a preview");
    let stikk_core::ExportPreview::Ready { token } = preview else {
        panic!("an open published branch exports");
    };
    token.summary().clone()
}

/// **Capture: the export confirmation at 80×24.**
#[test]
fn capture_the_export_confirmation_at_80x24() {
    let dir = std::env::temp_dir().join(format!("stikk-export-cap-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    let out = dir.join("main-6d17f5f225b7.bundle");

    let overlay = Overlay::Confirmation {
        summary: Box::new(export_summary(&out)),
        tier: Tier::Two,
        typed: String::new(),
        error: None,
    };
    let text = draw_at(&overlay, 80, 24);
    println!("{text}");
    assert!(text.contains("Export"), "{text}");
    assert!(text.contains("branch"), "{text}");
    assert!(text.contains("heads/main"), "{text}");
    assert!(text.contains("tip"), "{text}");
    assert!(text.contains("6d17f5f225b7"), "{text}");
    assert!(text.contains("Consumes: no signing key"), "{text}");
    assert!(text.contains("Enter to confirm"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// **Capture: the inside-the-repository refusal at 80×24.** It is a banner, so what is captured
/// is the sentence; the shell draws it above the view the reader is on.
#[test]
fn capture_the_inside_the_repository_refusal() {
    let repo = std::env::temp_dir().join(format!("stikk-export-in-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&repo);
    std::fs::create_dir_all(&repo).expect("a scratch repository");
    let backend = stikk_prikk::NullBackend::supported()
        .with_version(0, 53, 0)
        .with_refs(vec![stikk_prikk::RefEntry {
            name: "heads/main".to_string(),
            id: "e".repeat(64),
            closed: false,
            received: false,
        }]);
    let preview =
        stikk_core::export_preview(&backend, &repo, "heads/main", &repo.join("out.bundle"))
            .expect("a preview");
    let stikk_core::ExportPreview::Blocked(reason) = preview else {
        panic!("a destination inside the repository is declined");
    };
    println!("{reason}");
    assert_eq!(reason, stikk_core::INSIDE_THE_REPOSITORY);
    // It says what would happen, and what to do instead.
    assert!(reason.contains("untracked file"), "{reason}");
    assert!(reason.contains("outside the repository"), "{reason}");
    let _ = std::fs::remove_dir_all(&repo);
}

/// **Capture: the export result at 80×24** — prikk's lines, and nothing of stikk's.
#[test]
fn capture_the_export_result_at_80x24() {
    let overlay = Overlay::ExportResult {
        printed: vec![
            "wrote the bundle".to_string(),
            "tip block: 6d17f5f225b7d0f1a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d5e6f70819"
                .to_string(),
            "objects: 6".to_string(),
            "author key material: 1 present (continuity only, not a trust decision)".to_string(),
        ],
    };
    let text = draw_at(&overlay, 80, 24);
    println!("{text}");
    assert!(text.contains("Exported"), "{text}");
    assert!(text.contains("wrote the bundle"), "{text}");
    assert!(
        flattened(&text).contains("not a trust decision"),
        "prikk's continuity note is kept: {text}"
    );
}

// =============================================================================================
// RFC 053 — the captures §5 asks for: both cards, the inside refusal, and both results.
// =============================================================================================

/// The block the measurement used, so the captures read as a real session's.
const SAVE_BLOCK: &str = "f687c8ff7394b57414d88b191700eb67b4a15b5598cb11fb1bd848f0c1746243";

fn save_summary(repo: &std::path::Path, executable: bool) -> stikk_core::ConfirmationSummary {
    let backend = stikk_prikk::NullBackend::supported()
        .with_version(0, 55, 0)
        .with_file_meta(stikk_prikk::FileMeta {
            kind: "file".to_string(),
            encoding: "text".to_string(),
            mode: if executable { 0o100_755 } else { 0o100_644 },
            size: 18,
        });
    let out = stikk_core::suggested_file_destination(repo, "run.sh", SAVE_BLOCK);
    match stikk_core::save_file_preview(&backend, repo, SAVE_BLOCK, "run.sh", &out) {
        Ok(stikk_core::SaveFilePreview::Ready { token }) => token.summary().clone(),
        other => panic!("expected a card, got {other:?}"),
    }
}

fn save_all_summary(repo: &std::path::Path, provisional: bool) -> stikk_core::ConfirmationSummary {
    let backend = stikk_prikk::NullBackend::supported()
        .with_version(0, 55, 0)
        .with_extract_plan(stikk_prikk::ExtractReport {
            target_block_id: SAVE_BLOCK.to_string(),
            provisional,
            written: false,
            file_count: 4,
            total_bytes: 30,
            largest_file_bytes: 18,
        });
    let dir = stikk_core::suggested_all_destination(repo, SAVE_BLOCK);
    match stikk_core::save_all_preview(&backend, repo, SAVE_BLOCK, &dir) {
        Ok(stikk_core::SaveAllPreview::Ready { token }) => token.summary().clone(),
        other => panic!("expected a card, got {other:?}"),
    }
}

/// A scratch repository, so the suggested destinations are real paths.
fn save_repo(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("stikk-save-cap-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch repository");
    dir
}

/// **Capture: the one-file card at 80×24, with the execute notice.**
#[test]
fn capture_the_save_file_confirmation_at_80x24() {
    let repo = save_repo("file");
    let text = draw_at(
        &Overlay::Confirmation {
            summary: Box::new(save_summary(&repo, true)),
            tier: Tier::Two,
            typed: String::new(),
            error: None,
        },
        80,
        24,
    );
    println!("{text}");
    let flat = flattened(&text);
    assert!(flat.contains("Save file"), "{text}");
    assert!(flat.contains("block f687c8ff7394"), "{text}");
    assert!(flat.contains("file run.sh"), "{text}");
    assert!(flat.contains("size 18 bytes"), "{text}");
    // **The notice is there, and it is stikk's own sentence** (F3).
    assert!(flat.contains("not its execute permission"), "{text}");
    assert!(
        flat.contains("nothing in the repository or your worktree changes"),
        "the consequence: {text}"
    );
    let _ = std::fs::remove_dir_all(&repo);
}

/// **Capture: the every-file card at 80×24, with the provisional notice.**
#[test]
fn capture_the_save_all_confirmation_at_80x24() {
    let repo = save_repo("all");
    let text = draw_at(
        &Overlay::Confirmation {
            summary: Box::new(save_all_summary(&repo, true)),
            tier: Tier::Two,
            typed: String::new(),
            error: None,
        },
        80,
        24,
    );
    println!("{text}");
    let flat = flattened(&text);
    assert!(flat.contains("Save files"), "{text}");
    assert!(flat.contains("files 4"), "{text}");
    assert!(flat.contains("bytes 30"), "{text}");
    assert!(
        flat.contains("No trusted checkpoint is in reach"),
        "the provisional notice: {text}"
    );
    // An ordinary plan carries neither notice.
    let plain = draw_at(
        &Overlay::Confirmation {
            summary: Box::new(save_all_summary(&repo, false)),
            tier: Tier::Two,
            typed: String::new(),
            error: None,
        },
        80,
        24,
    );
    assert!(
        !flattened(&plain).contains("No trusted checkpoint"),
        "{plain}"
    );
    let _ = std::fs::remove_dir_all(&repo);
}

/// **Capture: the inside-the-repository refusal.** stikk's own words, and nothing of prikk's —
/// prikk 0.54 would have written there.
#[test]
fn capture_the_inside_the_repository_save_refusal() {
    println!("{}", stikk_core::FILES_INSIDE_THE_REPOSITORY);
    assert!(
        stikk_core::FILES_INSIDE_THE_REPOSITORY.contains("untracked files"),
        "it says what would happen, not only that it is refused"
    );
    assert!(
        stikk_core::FILES_INSIDE_THE_REPOSITORY.contains("outside the repository"),
        "and what to do instead"
    );
}

/// **Capture: both results at 80×24.** stikk's own sentence, with no `prikk reported —` heading:
/// prikk prints nothing on a successful `cat --output`.
#[test]
fn capture_the_save_results_at_80x24() {
    let one = draw_at(
        &Overlay::SaveResult {
            saved: stikk_core::Saved::file(&stikk_core::SaveFileTarget {
                block: SAVE_BLOCK.to_string(),
                path: "run.sh".to_string(),
                output: std::path::Path::new("/home/someone/work/run-f687c8ff7394.sh")
                    .to_path_buf(),
            }),
        },
        80,
        24,
    );
    println!("{one}");
    assert!(
        flattened(&one).contains("Saved run.sh as it was at f687c8ff7394"),
        "{one}"
    );
    assert!(
        !one.contains("prikk reported"),
        "there is nothing of prikk's: {one}"
    );

    let all = draw_at(
        &Overlay::SaveResult {
            saved: stikk_core::Saved::all(
                &stikk_core::SaveAllTarget {
                    block: SAVE_BLOCK.to_string(),
                    dir: std::path::Path::new("/home/someone/work/repo-f687c8ff7394").to_path_buf(),
                },
                &stikk_prikk::ExtractReport {
                    target_block_id: SAVE_BLOCK.to_string(),
                    provisional: true,
                    written: true,
                    file_count: 4,
                    total_bytes: 30,
                    largest_file_bytes: 18,
                },
            ),
        },
        80,
        24,
    );
    println!("{all}");
    let flat = flattened(&all);
    assert!(flat.contains("Wrote 4 files (30 bytes)"), "{all}");
    assert!(
        flat.contains("No trusted checkpoint is in reach"),
        "the provisional notice is repeated from the report: {all}"
    );
}

/// **The commit and undo result cards take their title from the program** (RFC 079 Handoff B §1.3).
///
/// `Overlay::title` already decides *" Commit recorded "* and *" Undo recorded "*, and the
/// terminal's dispatch was passing those same two strings into the renderer a second time — two
/// places for one title (RFC 079 Handoff A §2.4). The next step stays in the dispatch, because it
/// is chosen by matching on the program's own variant.
///
/// **The run that fails it:** the dispatch with its own strings back, and `Overlay::title`'s word
/// for either card changed. The two then disagree, and only this test says so.
#[test]
fn rfc079b_the_commit_and_undo_titles_are_the_programs() {
    for overlay in [
        Overlay::CommitResult {
            result: commit_result(vec![]),
        },
        Overlay::UndoRecorded {
            result: Box::new(commit_result(vec![])),
        },
    ] {
        let title = overlay.title();
        let drawn = draw(&overlay);
        assert!(
            drawn.contains(title.trim()),
            "the card draws the program's own title {title:?}:\n{drawn}"
        );
    }
    // And the undo's own next step is still there, which the dispatch chooses by its variant.
    let drawn = draw(&Overlay::UndoRecorded {
        result: Box::new(commit_result(vec![])),
    });
    assert!(drawn.contains("Seal"), "{drawn}");
}

/// **The Saved card's caution is drawn as one by its kind, not by where it sits** (RFC 079
/// Handoff B §1.2).
///
/// The fixture is the one core's own constructors never build: **the caution first**. Every
/// caution's cells must be `warn` and every result's `fg` wherever each one is, which is what
/// separates a renderer that reads `SavedLine` from one that counts rows.
///
/// **The run that fails it** is the renderer this replaced: `at == 0` drawn as the result and
/// every later line as a caution, which on this fixture draws the caution in `fg` and the result
/// in `warn` — the warning colour on the sentence that is merely true, and none on the sentence
/// that matters. The recorded run is in the report's `evidence/`.
#[test]
fn rfc079b_the_saved_cards_caution_is_drawn_by_its_kind_not_its_position() {
    let caution = "A caution, first.";
    let result = "Wrote 1 file.";
    let overlay = Overlay::SaveResult {
        saved: stikk_core::Saved::for_test(&[
            (stikk_core::SavedLine::Caution, caution),
            (stikk_core::SavedLine::Result, result),
        ]),
    };
    let palette = Palette::default();
    let backend = TestBackend::new(80, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|f| {
            render(
                &overlay,
                None,
                &rows_for(&overlay),
                &palette,
                &Scroll::default(),
                f,
                f.area(),
            )
        })
        .unwrap();
    let buffer = terminal.backend().buffer();
    let text = buffer_text(buffer);
    println!("--- RFC 079 B §1.2: a caution on the first line ---\n{text}");
    // **Both sentences are on screen**, so neither assertion below passes by drawing nothing.
    assert!(text.contains(caution), "{text}");
    assert!(text.contains(result), "{text}");
    // The first glyph of each sentence, and the colour its row is drawn in.
    let found = |needle: &str| -> Vec<(u16, u16)> {
        let mut at = Vec::new();
        for y in 0..buffer.area.height {
            let row: String = (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol().to_string())
                .collect();
            if let Some(column) = row.find(needle.split(',').next().unwrap_or(needle)) {
                at.push((u16::try_from(column).unwrap_or(0), y));
            }
        }
        at
    };
    let caution_cells = found(caution);
    let result_cells = found(result);
    assert!(
        !caution_cells.is_empty() && !result_cells.is_empty(),
        "{text}"
    );
    for (x, y) in caution_cells {
        assert_eq!(
            buffer[(x, y)].fg,
            palette.warn,
            "the caution at ({x},{y}) is not drawn as a caution:\n{text}"
        );
    }
    for (x, y) in result_cells {
        assert_eq!(
            buffer[(x, y)].fg,
            palette.fg,
            "the result at ({x},{y}) is not drawn as a result:\n{text}"
        );
    }
}

/// **The Tier Three Typed card holds the id whole, however long it is** — *pinned in RFC 056
/// Handoff A, fixed in B*.
///
/// A: the target row, the *"Type … to confirm:"* prompt and the echo were each one unwrapped
/// line, so at 80 columns a 120-character id lost its tail — and the id is exactly what the
/// reader must type back. A remove card's id comes from prikk's own list, and prikk bounds it
/// with nothing (`check` accepted `not-a-key-id`).
///
/// B: a value too wide for its row is split evenly instead. With prikk's own ids nothing moves
/// — the prompt is the sentence it always was.
#[test]
fn capture_rfc056_typed_confirmation_holds_a_long_id_whole_at_80_columns() {
    let id = "ed25519-6762b6359a650c0a";
    let mut card = summary(vec![id], Some(id));
    card.operation = "Adopt key".to_string();
    card.capability = None;
    card.counts = Vec::new();
    card.consequence = stikk_core::ADOPT_CONSEQUENCE.to_string();
    let overlay = Overlay::Confirmation {
        summary: Box::new(card),
        tier: Tier::ThreeTyped,
        typed: "ed25519-6762b".to_string(),
        error: None,
    };
    let text = draw_at(&overlay, 80, 30);
    println!("--- RFC 056 B: the typed confirmation at 80 columns ---\n{text}");
    assert!(
        text.contains("Type \"ed25519-6762b6359a650c0a\""),
        "an id that fits keeps the sentence it always had: {text}"
    );

    // And the same card for an id a repository could hold: the remove card's id is read from
    // prikk's list, and prikk's `check` accepted `not-a-key-id`, so nothing bounds its length.
    let long = "ed25519-".to_string() + &"a1b2c3d4".repeat(14);
    assert_eq!(long.chars().count(), 120);
    let mut card = summary(vec![&long], Some(&long));
    card.operation = "Remove key".to_string();
    card.capability = None;
    card.counts = Vec::new();
    card.consequence = stikk_core::REMOVE_CONSEQUENCE.to_string();
    let overlay = Overlay::Confirmation {
        summary: Box::new(card),
        tier: Tier::ThreeTyped,
        typed: long.clone(),
        error: None,
    };
    let text = draw_at(&overlay, 80, 30);
    println!("--- RFC 056 B: the same card with a 120-character id ---\n{text}");
    // **The fix**: the prompt separates from the id, and the id is on the card whole — in the
    // prompt, in the echo, and in the target row, each split across rows that rejoin exactly.
    assert!(text.contains("Type this to confirm:"), "{text}");
    let rejoined = flattened(&text).replace(' ', "");
    assert_eq!(
        rejoined.matches(&long).count(),
        3,
        "the id is whole three times -- target row, prompt and echo: {text}"
    );
    assert!(
        text.lines().all(|line| line.chars().count() <= 80),
        "and nothing overflows the terminal: {text}"
    );
}

/// **RFC 056's Delivery captures, at exactly 80 columns**: the adopt card with and without the
/// default-id notice, the remove card for a collaborator's key and for your own, and the
/// security event. Each card is built by the **core's own preview**, not by hand, so what is
/// captured is what a reader gets.
///
/// ```text
/// cargo test -p stikk-tui --lib capture_rfc056_cards — --nocapture
/// ```
#[test]
fn capture_rfc056_cards_at_80_columns() {
    use stikk_prikk::{NullBackend, TrustedKey};

    const MINE: &str = "ed25519-31f369d3abb7f64c";
    const MINE_KEY: &str = "31f369d3abb7f64cd2cf70be31158181e361f25444d8de122cdff59389e7e946";
    const THEIRS: &str = "ed25519-9c0a44b1d2e3f501";
    const THEIRS_KEY: &str = "9c0a44b1d2e3f5012b7c0a4e55d2117ab3340ef6627c118e2b4a9d0cf3e21847";
    const NEW_ID: &str = "ed25519-6762b6359a650c0a";
    const NEW_KEY: &str = "6762b6359a650c0a5acaa723a5fc2ad78b354fcac296495b9cbf46c0d32a3f7f";

    let backend = NullBackend::supported()
        .with_version(0, 55, 0)
        .with_trusted_keys(vec![
            TrustedKey {
                key_id: MINE.to_string(),
                public_key: MINE_KEY.to_string(),
                defect: None,
                defect_message: None,
            },
            TrustedKey {
                key_id: THEIRS.to_string(),
                public_key: THEIRS_KEY.to_string(),
                defect: None,
                defect_message: None,
            },
        ])
        .with_readiness(stikk_prikk::ReadinessReport {
            readiness: stikk_model::Readiness::none(),
            author: stikk_prikk::RoleDetail::default(),
            maintainer: stikk_prikk::RoleDetail {
                key_id: Some(MINE.to_string()),
                public_key: Some(MINE_KEY.to_string()),
                ..stikk_prikk::RoleDetail::default()
            },
        });
    let repo = std::path::Path::new("/repo");
    let operator = stikk_model::Readiness {
        read_only: false,
        author_retired: false,
        ..stikk_model::Readiness::none()
    };

    let adopt = |key_id: &str, public: &str| match stikk_core::adopt_preview(
        &backend, repo, operator, key_id, public,
    )
    .expect("the preview answers")
    {
        stikk_core::AdoptPreview::Ready { token } => token,
        other => panic!("expected an armed adopt, got {other:?}"),
    };
    let remove = |key_id: &str| match stikk_core::remove_preview(&backend, repo, operator, key_id)
        .expect("the preview answers")
    {
        stikk_core::RemovePreview::Ready { token } => token,
        other => panic!("expected an armed removal, got {other:?}"),
    };

    let cards = [
        ("adopt, the key's own default id", adopt(NEW_ID, NEW_KEY)),
        (
            "adopt, an id the key did not derive",
            adopt("ed25519-2222222222222222", NEW_KEY),
        ),
        ("remove, a collaborator's key", remove(THEIRS)),
        ("remove, your own key", remove(MINE)),
    ];
    for (label, token) in cards {
        let overlay = Overlay::Confirmation {
            summary: Box::new(token.summary().clone()),
            tier: token.tier(),
            typed: String::new(),
            error: None,
        };
        let text = draw_at(&overlay, 80, 30);
        println!("--- RFC 056: {label} (80 columns) ---\n{text}");
        assert!(text.contains("to confirm:"), "{label}: {text}");
    }

    let conflict = Overlay::TrustConflict {
        warning: Box::new(stikk_core::two_keys_warning(&stikk_core::TwoKeysOneId {
            key_id: THEIRS.to_string(),
            adopted: THEIRS_KEY.to_string(),
            given: NEW_KEY.to_string(),
        })),
    };
    let text = draw_at(&conflict, 80, 30);
    println!("--- RFC 056: the security event (80 columns) ---\n{text}");
    assert!(!text.contains("to confirm"), "nothing to approve: {text}");
}

/// **RFC 057's commit-card captures, at exactly 80 columns**: the consequence with the warn
/// threshold and with the hard limit, and the card that is not shown at all because an
/// interrupted materialization blocks the preview.
///
/// **Built by the core's own preview**, not by hand, so what is captured is what a reader gets.
#[test]
fn capture_rfc057_commit_card_at_80_columns() {
    use stikk_prikk::{ActivePatchWarning, NullBackend, Orientation, WorktreeStatus};

    let orientation =
        |warning: Option<ActivePatchWarning>, interrupted: Option<Vec<String>>| Orientation {
            interrupted_materialization: interrupted,
            queued_patches: 3,
            queued_target: Some("heads/main".to_string()),
            main_ref_state: None,
            trailing_partial_wal_bytes: 0,
            active_patch_warning: warning,
            current_branch: stikk_model::CurrentBranch::NotReported,
        };
    let backend = |o: Orientation| {
        NullBackend::supported()
            .with_orientation(o)
            .with_worktree_status(WorktreeStatus {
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
            })
            .with_change_token(stikk_model::ChangeToken::compose(
                [("heads/main", "0".repeat(64).as_str())],
                0,
                None,
                &stikk_model::CurrentBranch::NotReported,
            ))
    };

    for (label, warning) in [
        (
            "the warn threshold",
            ActivePatchWarning::Threshold {
                blocking: false,
                count: 3,
                threshold: 2,
            },
        ),
        (
            "the hard limit",
            ActivePatchWarning::Threshold {
                blocking: true,
                count: 3,
                threshold: 3,
            },
        ),
    ] {
        let backend = backend(orientation(Some(warning), None));
        let outcome = stikk_core::commit_preview(
            &backend,
            std::path::Path::new("/repo"),
            "heads/main",
            &a_message(),
        )
        .expect("reads");
        let stikk_core::CommitPreviewOutcome::Ready { token, .. } = outcome else {
            panic!("{label}: expected Ready, got {outcome:?}");
        };
        let overlay = Overlay::Confirmation {
            summary: Box::new(token.summary().clone()),
            tier: token.tier(),
            typed: String::new(),
            error: None,
        };
        let text = draw_at(&overlay, 80, 26);
        println!("--- RFC 057: the commit card at {label} (80 columns) ---\n{text}");
        assert!(
            text.contains("patches are queued"),
            "{label}: stikk's sentence, with prikk's numbers: {text}"
        );
    }

    // **The interrupted state has no card at all**: commit is blocked before one is armed
    // (RFC 034 §7.2), and the reason is stikk's lead-in over prikk's routes.
    let backend = backend(orientation(
        None,
        Some(vec![
            "prikk checkout --patch-materialize --ref heads/main".to_string(),
            "prikk branch switch heads/main".to_string(),
        ]),
    ));
    match stikk_core::commit_preview(
        &backend,
        std::path::Path::new("/repo"),
        "heads/main",
        &a_message(),
    )
    .expect("reads")
    {
        stikk_core::CommitPreviewOutcome::Blocked(reason) => {
            println!(
                "--- RFC 057: commit, blocked by an interrupted materialization ---\n{reason}"
            );
            assert!(
                reason.starts_with("A checkout or branch switch stopped part-way."),
                "{reason}"
            );
            assert!(
                reason.contains(
                    "`prikk checkout --patch-materialize --ref heads/main` or \
                     `prikk branch switch heads/main`."
                ),
                "each command delimited, so the two cannot read as one: {reason}"
            );
        }
        other => panic!("expected Blocked, got {other:?}"),
    }
}

// ---------------------------------------------------------------- RFC 058: undoing a block

/// The plan the measured block's own comparison inverts to (RFC 058 F2): a file put back, one
/// removed, a mode put back, and a rename named on both sides.
fn undo_plan() -> stikk_core::UndoPlan {
    stikk_core::UndoPlan {
        steps: vec![
            stikk_core::UndoStep {
                action: stikk_core::UndoAction::PutBack,
                path: "a.txt".to_string(),
                mode: Some(0o100_644),
            },
            stikk_core::UndoStep {
                action: stikk_core::UndoAction::Remove,
                path: "c.txt".to_string(),
                mode: None,
            },
            stikk_core::UndoStep {
                action: stikk_core::UndoAction::PutBackPermissions,
                path: "run.sh".to_string(),
                mode: Some(0o100_755),
            },
            stikk_core::UndoStep {
                action: stikk_core::UndoAction::RenameBack {
                    earlier: "old.txt".to_string(),
                },
                path: "new.txt".to_string(),
                mode: Some(0o100_644),
            },
        ],
    }
}

/// The card RFC 058 decision 5 describes, built the way `UndoPreview::summary` builds it.
fn undo_summary() -> ConfirmationSummary {
    stikk_core::UndoPreview {
        block_id: "2222222222222222222222222222222222222222222222222222222222222222".to_string(),
        parent_id: "3333333333333333333333333333333333333333333333333333333333333333".to_string(),
        reff: "heads/main".to_string(),
        messages: vec!["the mistake".to_string()],
        plan: undo_plan(),
        message: "Undo: the mistake".to_string(),
        signing_key_id: Some("dev-author".to_string()),
        signing_key_claim: stikk_core::KeyClaim::None,
        signing_key_is_published_example: false,
    }
    .summary()
}

fn undo_card() -> Overlay {
    Overlay::Confirmation {
        summary: Box::new(undo_summary()),
        tier: Tier::Three,
        typed: String::new(),
        error: None,
    }
}

/// **The card's order is decision 5's order**: the two sentences, the block and its messages, the
/// plan one line per path with its verb, then the consequence — and the confirm affordance under
/// all of it, at 80 columns.
#[test]
fn the_undo_card_reads_in_decision_5s_order() {
    let text = draw_at(&undo_card(), 80, 24);
    let row = |needle: &str| {
        text.lines()
            .position(|line| line.contains(needle))
            .unwrap_or_else(|| panic!("{needle:?} is not on the card:\n{text}"))
    };
    let lead = row("This adds a new change");
    let block = row("222222");
    let message = row("the mistake");
    let plan = row("put back");
    let consequence = row("seal as usual");
    assert!(
        lead < block && block <= message && message < plan && plan < consequence,
        "the card is out of order (lead {lead}, block {block}, messages {message}, plan {plan}, \
         consequence {consequence}):\n{text}"
    );
    assert!(
        text.contains("Enter to confirm"),
        "a Tier Three card confirms with a yes:\n{text}"
    );
    assert!(
        flattened(&text).contains("Consumes: AUTHOR"),
        "the undo ends in a commit:\n{text}"
    );
}

/// **Every verb, and both paths of a rename** — the plan is the card's content, so no row is
/// dropped: when the card cannot hold them all, the panel's own title says so rather than
/// silently losing a path.
#[test]
fn the_undo_plan_names_every_verb_and_both_sides_of_a_rename() {
    let text = draw_at(&undo_card(), 80, 40);
    let flat = flattened(&text);
    for verb in [
        "put back",
        "remove",
        "put back the permissions",
        "rename back",
    ] {
        assert!(
            flat.contains(&flattened(verb)),
            "the plan does not say {verb:?}:\n{text}"
        );
    }
    assert!(
        flat.contains(&flattened("new.txt \u{2192} old.txt")),
        "a rename names where it goes:\n{text}"
    );
    // Squeezed, the card says what it could not show (the `Panel`'s own rule) rather than
    // dropping a path in silence.
    let squeezed = draw_at(&undo_card(), 80, 12);
    assert!(
        advertises_more(&squeezed),
        "a card too short for the plan must say so:\n{squeezed}"
    );
}

/// The message prompt opens prefilled, names the block, and keeps its footer.
#[test]
fn the_undo_message_prompt_shows_its_prefill_and_its_footer() {
    let text = draw_at(
        &Overlay::UndoMessage {
            block: "2222222222222222222222222222222222222222222222222222222222222222".to_string(),
            typed: "Undo: the mistake".to_string(),
        },
        80,
        24,
    );
    assert!(text.contains("Undo block"), "{text}");
    assert!(text.contains("222222222222"), "{text}");
    assert!(
        flattened(&text).contains(&flattened("Undo: the mistake")),
        "{text}"
    );
    assert!(text.contains("Enter to continue"), "{text}");
}

/// **A stopped undo**: the paths it changed, then that nothing was committed and where to look,
/// then prikk's own words verbatim (decision 6, `ER-02`).
#[test]
fn the_stopped_card_names_the_paths_then_prikks_words() {
    let text = draw_at(
        &Overlay::UndoStopped {
            changed: vec!["new.txt".to_string(), "old.txt".to_string()],
            text: "refusing: precondition not met: a tracked file has changes".to_string(),
        },
        80,
        24,
    );
    let row = |needle: &str| {
        text.lines()
            .position(|line| line.contains(needle))
            .unwrap_or_else(|| panic!("{needle:?} is not on the card:\n{text}"))
    };
    assert!(row("new.txt") < row("Nothing was committed"));
    assert!(row("Nothing was committed") < row("refusing:"));
    assert!(
        flattened(&text).contains(&flattened("The Changes view shows them.")),
        "{text}"
    );
    assert!(text.contains("Esc to dismiss"), "{text}");
}

/// A recorded undo shows prikk's own commit result **and stikk's next step**, which an ordinary
/// commit's result card does not carry.
#[test]
fn the_recorded_card_shows_prikks_result_and_the_seal_step() {
    let result = stikk_prikk::CommitResult {
        baseline_ref: "heads/main".to_string(),
        patch_id: "c".repeat(64),
        wal_sequence: 1,
        operations: 4,
        referenced_blobs: 2,
        text_edits: 0,
        changes: vec![stikk_prikk::CommitChange {
            operation: "edit-text".to_string(),
            path: "a.txt".to_string(),
        }],
        notes: Vec::new(),
    };
    let text = draw_at(
        &Overlay::UndoRecorded {
            result: Box::new(result.clone()),
        },
        80,
        24,
    );
    assert!(text.contains("recorded worktree patch"), "{text}");
    assert!(
        flattened(&text).contains(&flattened(stikk_core::SEAL_THE_UNDO)),
        "the next step is sealing:\n{text}"
    );
    // And an ordinary commit's own card does not say it.
    let commit = draw_at(&Overlay::CommitResult { result }, 80, 24);
    assert!(
        !flattened(&commit).contains(&flattened(stikk_core::SEAL_THE_UNDO)),
        "a commit is not an undo:\n{commit}"
    );
}

/// The 80-column captures RFC 058's review request carries, printed on purpose:
/// `cargo test -p stikk-tui --locked rfc058_captures -- --ignored --nocapture`.
#[test]
#[ignore = "prints the captures the review request quotes; run it on purpose"]
fn rfc058_captures() {
    println!("--- the card ---\n{}", draw_at(&undo_card(), 80, 24));
    println!(
        "--- the message prompt ---\n{}",
        draw_at(
            &Overlay::UndoMessage {
                block: "2222222222222222222222222222222222222222222222222222222222222222"
                    .to_string(),
                typed: "Undo: the mistake".to_string(),
            },
            80,
            24,
        )
    );
    println!(
        "--- a failure in step 2 ---\n{}",
        draw_at(
            &Overlay::UndoStopped {
                changed: vec!["new.txt".to_string(), "old.txt".to_string()],
                text: "stikk could not remove `c.txt` while undoing this block: No such file or \
                       directory (os error 2)"
                    .to_string(),
            },
            80,
            24,
        )
    );
    println!(
        "--- the recorded undo ---\n{}",
        draw_at(
            &Overlay::UndoRecorded {
                result: Box::new(stikk_prikk::CommitResult {
                    baseline_ref: "heads/main".to_string(),
                    patch_id: "c".repeat(64),
                    wal_sequence: 1,
                    operations: 4,
                    referenced_blobs: 2,
                    text_edits: 0,
                    changes: vec![stikk_prikk::CommitChange {
                        operation: "edit-text".to_string(),
                        path: "a.txt".to_string(),
                    }],
                    notes: Vec::new(),
                }),
            },
            80,
            24,
        )
    );
}

// ---------------------------------------------------------------------------------------------
// RFC 063 Handoff B: one security-warning card, three callers (decision 8).
// ---------------------------------------------------------------------------------------------

/// **Capture: the warning from each caller**, at both sizes and both themes, with every sentence
/// and every key whole — one renderer, so a reader meets the same card wherever it comes from.
#[test]
fn capture_rfc063_the_security_warning_from_each_caller() {
    let their_key = "6762b6359a650c0a5acaa723a5fc2ad78b354fcac296495b9cbf46c0d32a3f7f";
    let new_key = "4c46ed9cd17cb36cef3eb8e26cc23695ddab013a0ddc15d908ae68915521905d";
    let prikk_said = "precondition not met: maintainer key id friend is not currently adopted (it \
                      was removed), but it stays bound to the public key it was first adopted \
                      with, and a different public key is refused";
    let cases: Vec<(&str, stikk_core::SecurityWarning, Vec<&str>)> = vec![
        (
            "stikk's own guard, from the trust list",
            stikk_core::two_keys_warning(&stikk_core::TwoKeysOneId {
                key_id: "friend".to_string(),
                adopted: their_key.to_string(),
                given: new_key.to_string(),
            }),
            vec![
                stikk_core::TWO_KEYS_ONE_ID_HEADING,
                "already trusted",
                "offered now",
            ],
        ),
        (
            "prikk's removed-id conflict",
            stikk_core::key_id_conflict_warning(
                stikk_prikk::KeyIdConflict::BoundToRemovedKey,
                "friend",
                new_key,
                prikk_said.to_string(),
            ),
            vec![
                stikk_core::TWO_KEYS_ONE_ID_HEADING,
                stikk_core::ID_REMOVED_BUT_BOUND,
                "prikk refused",
            ],
        ),
        (
            "a bundle's seal that does not verify",
            stikk_core::invalid_seal_warning("shared", Some(their_key)),
            vec![stikk_core::INVALID_SEAL_HEADING, "trusted here"],
        ),
        // **Review v1 D1**: prikk checked the seal, and stikk could not list the key it was
        // checked against. The row is left out, and the card says so.
        (
            "a bundle's seal, with the trust list unread",
            stikk_core::invalid_seal_warning("shared", None),
            vec![
                stikk_core::INVALID_SEAL_HEADING,
                stikk_core::KEY_TRUSTED_HERE_UNREAD,
            ],
        ),
    ];
    for (name, warning, wanted) in cases {
        let overlay = Overlay::TrustConflict {
            warning: Box::new(warning),
        };
        for (w, h) in [(80, 24), (120, 40)] {
            for (theme, palette) in [("dark", Palette::default()), ("light", Palette::light())] {
                let backend = TestBackend::new(w, h);
                let mut terminal = Terminal::new(backend).unwrap();
                terminal
                    .draw(|f| {
                        render(
                            &overlay,
                            None,
                            &rows_for(&overlay),
                            &palette,
                            &Scroll::default(),
                            f,
                            f.area(),
                        )
                    })
                    .unwrap();
                let text = buffer_text(terminal.backend().buffer());
                println!("--- RFC 063: {name}, {w}×{h}, {theme}\n{text}");
                let flat = text
                    .chars()
                    .filter(|c| !matches!(c, '│' | '┌' | '┐' | '└' | '┘' | '─'))
                    .collect::<String>()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                for fragment in &wanted {
                    let fragment: String =
                        fragment.split_whitespace().collect::<Vec<_>>().join(" ");
                    assert!(
                        flat.contains(&fragment),
                        "{name} at {w}×{h} {theme}: {fragment:?} is not whole:\n{text}"
                    );
                }
                // **The same title and the same way out, from every caller.**
                assert!(
                    text.contains("Two keys, one id"),
                    "{name} at {w}×{h} {theme}: one card:\n{text}"
                );
                assert!(
                    flat.contains("Esc to dismiss"),
                    "{name} at {w}×{h} {theme}: Esc only:\n{text}"
                );
                assert!(
                    !flat.contains("to confirm"),
                    "{name} at {w}×{h} {theme}: there is nothing to approve:\n{text}"
                );
                // The id is always the first row, drawn beside its label.
                assert!(
                    flat.contains("key id friend") || flat.contains("key id shared"),
                    "{name} at {w}×{h} {theme}: the id leads:\n{text}"
                );
                // **And a key stikk never read is never drawn** (review v1 D1).
                if wanted.contains(&stikk_core::KEY_TRUSTED_HERE_UNREAD) {
                    assert!(
                        !flat.contains("trusted here"),
                        "{name} at {w}×{h} {theme}: no row for a key stikk could not read:\n{text}"
                    );
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Scrolling, pinned actions, and the confirm-after-seen rule (RFC 060 decision 3; Handoff A §3)
// ---------------------------------------------------------------------------------------------

/// A confirmation card with more text than a short terminal can hold.
fn tall_confirmation() -> Overlay {
    let mut summary = summary(vec!["heads/main"], None);
    summary.notices = (1..=8)
        .map(|n| {
            format!("Notice {n}: something this operation will produce that a reader must see.")
        })
        .collect();
    Overlay::Confirmation {
        summary: Box::new(summary),
        tier: Tier::Two,
        typed: String::new(),
        error: None,
    }
}

/// **`↓` scrolls the text to its end, and the foot line says which key** (RFC 060 decision 3).
///
/// ```sh
/// cargo test -p stikk-tui --lib capture_rfc060_a_card_scrolling -- --nocapture
/// ```
#[test]
fn capture_rfc060_a_card_scrolling_at_60x15() {
    let overlay = tall_confirmation();
    let scroll = Scroll::default();
    let first = draw_scrolled(&overlay, &scroll, 60, 15);
    println!("--- RFC 060: a confirmation card, 60x15, as opened\n{first}");
    // Where you are, in the Glossary's idiom, and which key — said once each (decision 3, trap 4).
    assert!(first.contains("lines 1–"), "the title says where:\n{first}");
    assert!(
        first.contains("↓ more below"),
        "the foot says which key:\n{first}"
    );
    assert!(
        !first.contains("↑ more above"),
        "only one of the two:\n{first}"
    );
    // **Not offered yet**: the card's whole text has not been on screen.
    assert!(
        first.contains("read to the end to confirm"),
        "the gate:\n{first}"
    );
    assert!(!first.contains("Enter to confirm"), "{first}");

    let (last, presses) = read_to_the_end(&overlay, 60, 15);
    println!("--- after {presses} presses of ↓, at the end\n{last}");
    assert!(presses > 0, "a card that does not fit must scroll");
    assert!(
        last.contains("↑ more above"),
        "the foot turns around:\n{last}"
    );
    assert!(!last.contains("↓ more below"), "{last}");
    // **And now it is offered.**
    assert!(last.contains("Enter to confirm"), "{last}");
    assert!(!last.contains("read to the end"), "{last}");
}

/// **The pinned part never scrolls away** (RFC 060 decision 3): the confirm line is on screen at
/// every offset, from the first row to the last.
#[test]
fn the_actions_stay_on_screen_at_every_offset() {
    let overlay = tall_confirmation();
    let scroll = Scroll::default();
    let mut offsets = 0;
    loop {
        let text = draw_scrolled(&overlay, &scroll, 60, 15);
        assert!(
            text.contains("read to the end to confirm") || text.contains("Enter to confirm"),
            "the pinned confirm line is gone at offset {offsets}:\n{text}"
        );
        if scroll.at_end() {
            break;
        }
        scroll_one(&scroll, 1);
        offsets += 1;
        assert!(offsets < 200, "the scroll never reached the end");
    }
    assert!(offsets > 0);
}

/// **Where the text fits, nothing changes** (RFC 060 decision 3): no foot line, no gate, and the
/// confirmation is offered on the first draw — today's behaviour at 80 × 24.
#[test]
fn a_card_that_fits_is_unchanged_at_80x24() {
    let overlay = Overlay::Confirmation {
        summary: Box::new(summary(vec!["heads/main"], None)),
        tier: Tier::Two,
        typed: String::new(),
        error: None,
    };
    let scroll = Scroll::default();
    let text = draw_scrolled(&overlay, &scroll, 80, 24);
    assert!(text.contains("Enter to confirm"), "{text}");
    assert!(!text.contains("read to the end"), "{text}");
    assert!(
        !text.contains("more below"),
        "no foot line is needed:\n{text}"
    );
    assert!(!text.contains("lines 1–"), "nothing is hidden:\n{text}");
    assert!(scroll.seen_whole_card(), "the whole card was on screen");
}

/// **Fail closed** (RFC 060 decision 3): a window too short for the pinned part above one row of
/// text offers no confirmation at all, and only `Esc` works.
///
/// ```sh
/// cargo test -p stikk-tui --lib capture_rfc060_a_card_that_cannot_fit -- --nocapture
/// ```
#[test]
fn capture_rfc060_a_card_that_cannot_fit_its_actions() {
    let overlay = tall_confirmation();
    let scroll = Scroll::default();
    let text = draw_scrolled(&overlay, &scroll, 60, 4);
    println!("--- RFC 060: a card that cannot fit its actions, 60x4\n{text}");
    assert!(
        text.contains("Make the window bigger"),
        "it says what to do:\n{text}"
    );
    assert!(text.contains("Esc"), "and Esc still works:\n{text}");
    assert!(!text.contains("Enter to confirm"), "{text}");
    assert!(
        !scroll.seen_whole_card(),
        "nothing was read, so nothing may be confirmed"
    );
}

/// **The Glossary says it the same way** (RFC 060 decision 3): the title says where, one foot line
/// says which key.
#[test]
fn the_glossary_has_the_same_foot_line() {
    let overlay = Overlay::Glossary;
    let text = draw_at(&overlay, 60, 15);
    assert!(text.contains("lines 1–"), "{text}");
    assert!(text.contains("↓ more below"), "{text}");
    // Tall enough for all of it: no foot line, nothing hidden.
    let whole = draw_at(&overlay, 90, 240);
    assert!(!whole.contains("more below"), "{whole}");
    assert!(!whole.contains("more above"), "{whole}");
}

/// **A 64-character id splits evenly** (RFC 060 decision 4), through `text`'s own `even_rows`: 32
/// and 32 at 60 columns, never 57 and 7, and never cut.
#[test]
fn a_long_id_splits_evenly_at_60_columns() {
    let id = "b".repeat(64);
    let overlay = Overlay::SealResult {
        result: seal_result(vec![]),
    };
    let text = draw_at(&overlay, 60, 20);
    // The id's own rows: nothing but `b`, which no sentence on this card can be mistaken for.
    let rows: Vec<String> = panel_rows(&text)
        .into_iter()
        .map(|row| row.trim().to_string())
        .filter(|row| !row.is_empty() && row.chars().all(|c| c == 'b'))
        .collect();
    println!("--- RFC 060: a 64-hex id at 60 columns\n{text}");
    let halves: Vec<usize> = rows
        .iter()
        .map(|row| row.chars().filter(|c| *c == 'b').count())
        .collect();
    assert_eq!(halves, vec![32, 32], "the id splits evenly:\n{text}");
    // And nothing of it is lost.
    let joined: String = rows.join("");
    assert!(joined.contains(&id), "every character survives:\n{text}");
}

/// **The terminal measures only texts** (RFC 070 Handoff D's review, C2 and C5): a card the
/// program calls a list is measured by nobody here, which is what leaves the program's defaults
/// in place and lets `↓` walk the rows from the first press.
///
/// **A subset, not the complement.** The terminal measures neither *Loading* nor the background
/// operations either, and those two are texts: they have no cursor to walk, so `↓` has a text's
/// work to do on them. What this holds is the direction that matters — **no list is measured** —
/// and the window's own guard holds the other half.
///
/// **The decision is `Overlay::is_a_list`'s**, in the program, and this is the terminal holding
/// to it. The window holds to the same one in
/// `a_card_that_is_a_list_is_walked_from_the_first_press`; before the review it did not, and the
/// same palette behaved differently in the two front ends.
#[test]
fn the_terminal_measures_no_list() {
    let mut texts = 0;
    for case in cases() {
        let overlay = (case.build)(0);
        let scroll = Scroll::default();
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|f| {
                render(
                    &overlay,
                    None,
                    &rows_for(&overlay),
                    &Palette::default(),
                    &scroll,
                    f,
                    f.area(),
                )
            })
            .unwrap();
        if overlay.is_a_list() {
            assert!(
                !scroll.was_measured(),
                "{}: a list is measured by nobody, and this one was",
                case.name
            );
        } else if scroll.was_measured() {
            texts += 1;
        }
    }
    assert!(
        texts > 0,
        "no text was measured at all, so this guard proves nothing"
    );
}

// =============================================================================================
// RFC 079 decision 3 — the variants of a moved decision that no frame already draws
//
// The other two moves are drawn already: both message fates have their own tests above
// (`commit_message_below_0_32_says_the_message_is_not_persisted` and its pair), and both of a
// switch plan's marks are in `a_switch_card_marks_every_path_written_or_deleted`.
// =============================================================================================

/// **The stopped card with nothing changed yet** (`ChangedBeforeTheStop::Nothing`).
///
/// The scene that exists draws the other variant — paths, under a `Changed:` heading — so this is
/// the one the golden frames never showed: the claim that no file had been changed at all.
#[test]
fn rfc079_a_stopped_undo_that_changed_nothing_says_so() {
    let text = draw_at(
        &Overlay::UndoStopped {
            changed: Vec::new(),
            text: "refusing: precondition not met: the active WAL is owned by heads/other"
                .to_string(),
        },
        80,
        24,
    );
    assert!(
        flattened(&text).contains(&flattened("No file had been changed yet.")),
        "the claim for an empty list:\n{text}"
    );
    assert!(
        !text.contains("Changed:"),
        "**and never the heading of a list that is not there**:\n{text}"
    );
    assert!(
        flattened(&text).contains(&flattened(stikk_core::NOTHING_WAS_COMMITTED)),
        "{text}"
    );
}

/// **The key-id prompt when what is typed is the key's own default** (`KeyIdTyped::TheDefault`).
///
/// The golden scene types an id the key did not derive, which is the other variant, so this is
/// the claim no frame showed. Both sentences are core's, and this is the one the prompt opens
/// with, because the prompt is prefilled with the default.
#[test]
fn rfc079_the_key_id_prompt_says_when_the_id_is_the_keys_own() {
    let key = "6762b6359a650c0a5acaa723a5fc2ad78b354fcac296495b9cbf46c0d32a3f7f";
    let default = stikk_core::default_key_id(key);
    let text = draw_at(
        &Overlay::TrustKeyId {
            public_key: key.to_string(),
            typed: default.clone(),
            error: None,
        },
        80,
        24,
    );
    assert!(
        flattened(&text).contains(&flattened(stikk_core::THE_DEFAULT_ID)),
        "the default id's own notice:\n{text}"
    );
    assert!(
        !flattened(&text).contains(&flattened("This id is not this key's default")),
        "**never both claims at once**:\n{text}"
    );
    // The other variant, from the same prompt, for the contrast the one run records.
    let another = draw_at(
        &Overlay::TrustKeyId {
            public_key: key.to_string(),
            typed: "ed25519-2222222222222222".to_string(),
            error: None,
        },
        80,
        24,
    );
    assert!(
        flattened(&another).contains(&flattened("This id is not this key's default")),
        "{another}"
    );
    assert!(
        !flattened(&another).contains(&flattened(stikk_core::THE_DEFAULT_ID)),
        "{another}"
    );
}

// -------------------------------------------------------------------------------------------
// RFC 079 Handoff C §0.5 — a count says *1 patch*
// -------------------------------------------------------------------------------------------

/// **Every kind, at one and at two** (§0.5): the word the terminal writes for each.
///
/// **The one that pluralises is the one that was wrong.** `patches` is a noun, and the card drew
/// core's label whatever the number was, so a seal with one queued patch said *"1 patches"*. The
/// other two are participles — *written*, *deleted* — which read the same at any number, and the
/// table says so rather than leaving it to be assumed.
///
/// **Five kinds left the enum with RFC 082 decision 4**, with the counts they served: *renames*,
/// *modified*, *missing*, *untracked* and *unsupported* were a commit's, and a commit's card now
/// lists what it records instead. `rfc082_the_commit_card_says_what_it_records_at_80x24` holds
/// what replaced them, and its own words are checked at one and at many there.
#[test]
fn every_count_kind_has_its_word_at_one_and_at_two() {
    let table = [
        (stikk_core::CountKind::Patches, "patch", "patches"),
        (stikk_core::CountKind::Written, "written", "written"),
        (stikk_core::CountKind::Deleted, "deleted", "deleted"),
    ];
    for (kind, one, more) in table {
        assert_eq!(count_word(kind, 1), one, "{kind:?} at one");
        assert_eq!(count_word(kind, 2), more, "{kind:?} at two");
        // **And at none**, which is the number a commit's card draws most often: English takes the
        // plural there, so it is the same word as at two.
        assert_eq!(count_word(kind, 0), more, "{kind:?} at none");
    }
    // Every kind is in the table, so a kind core adds is a failure here as well as a compile
    // error in `count_word` itself.
    assert_eq!(table.len(), 3, "every kind core hands out");
}

/// **The card itself says *1 patch***, drawn (§0.5) — not the helper, the card.
///
/// **This is the sentence the review found.** A seal with one queued patch drew *"1 patches"*,
/// because the template was `{count} {label}` and the label was core's plural noun.
#[test]
fn a_seal_card_with_one_queued_patch_says_one_patch() {
    for (count, want, wrong) in [
        (1_u64, "1 patch", "1 patches"),
        (2, "2 patches", "2 patch "),
    ] {
        let overlay = seal_card(
            stikk_core::FrozenPatches::Listed {
                rows: Vec::new(),
                foot: None,
            },
            count,
        );
        let text = joined(&draw_at(&overlay, 100, 40));
        assert!(
            text.contains(want),
            "the card says {want:?}; it says:\n{text}"
        );
        assert!(
            !text.contains(wrong),
            "and never {wrong:?}; it says:\n{text}"
        );
    }
}

/// **A commit message for these tests** (RFC 082 decision 7): core's own type, so a test cannot
/// preview a commit with a message core would refuse.
fn a_message() -> stikk_core::CommitMessage {
    stikk_core::CommitMessage::new("a patch").expect("not blank")
}

/// **RFC 082 decision 5 at scale, in the terminal: ten thousand changes.**
///
/// A build folder a `.prikkignore` does not cover is the case the RFC names. **What is asserted**
/// is that nothing is clipped and nothing is invented: the total says ten thousand, the first row
/// is drawn, the card's own header counts every line it holds, and scrolling moves through them.
///
/// **The numbers are printed, not asserted** -- a test that failed on a slow machine would be
/// noise. `records-at-scale.sh` keeps them in the report, together with the whole walk to the end,
/// which is the `#[ignore]`d test below.
#[test]
fn ten_thousand_recorded_changes_draw_without_clipping() {
    let built = std::time::Instant::now();
    let overlay = ten_thousand_changes();
    let build = built.elapsed();

    let drawn = std::time::Instant::now();
    let first = draw_at(&overlay, 80, 24);
    let draw = drawn.elapsed();
    assert!(
        first.contains("Records 10000 changes:"),
        "the total is said first, before any row: {first}"
    );
    assert!(
        first.contains("changed build/out/00000.o"),
        "and the rows begin at the top: {first}"
    );
    // **No unshown-rows line** (decision 5): this card does not clip, it scrolls.
    for clipped in ["more path", "not shown", "more change"] {
        assert!(
            !first.contains(clipped),
            "{clipped:?} would mean the list was cut: {first}"
        );
    }
    // **The card itself counts every line it holds** — so a renderer that built only the first
    // screenful would say a smaller total here, whatever it drew.
    assert!(
        first.contains("of 10014"),
        "the header counts all ten thousand rows and the card's own lines: {first}"
    );

    // **Scrolling moves through them**, measured over a short walk rather than the whole one.
    let scroll = Scroll::default();
    let walked = std::time::Instant::now();
    let mut text = draw_scrolled(&overlay, &scroll, 80, 24);
    for _ in 0..200 {
        scroll_one(&scroll, 1);
        text = draw_scrolled(&overlay, &scroll, 80, 24);
    }
    let walk = walked.elapsed();
    assert!(
        text.contains("lines 201\u{2013}220 of 10014"),
        "two hundred presses moved two hundred lines down the list: {text}"
    );
    assert!(!scroll.at_end(), "and there is a great deal left: {text}");
    println!(
        "RFC 082 §3 RECORD  terminal, 10000 changes  build={build:?}  draw(80x24)={draw:?}  \
         200-presses={walk:?}  presses-to-the-end: a row per press by ↓ alone (the whole walk \
         below counts them), and 1 by End since RFC 082 Handoff B §4"
    );
}

/// **The whole walk to the end of ten thousand changes, in the terminal** (§3).
///
/// `#[ignore]`d because it is minutes of drawing, which is itself the measurement: **by `↓`
/// alone** the card scrolls one line per press, so the reading gate cannot be satisfied by any
/// reasonable number of keystrokes. Run by `records-at-scale.sh`, which records what it costs.
///
/// **This is the *before*, and it is kept as one.** RFC 082 Handoff B §4 gave the card `End`, and
/// `end_reaches_the_end_of_ten_thousand_changes_in_one_press` below is the same walk in one press.
/// Handoff A measured this path; the figure is what the new keys are worth, so it stays measured.
#[test]
#[ignore = "minutes of drawing; run by records-at-scale.sh"]
fn ten_thousand_recorded_changes_can_be_read_to_the_end() {
    let overlay = ten_thousand_changes();
    let scroll = Scroll::default();
    let walked = std::time::Instant::now();
    let mut text = draw_scrolled(&overlay, &scroll, 80, 24);
    let mut presses = 0_usize;
    while !scroll.at_end() && presses < 20_000 {
        scroll_one(&scroll, 1);
        text = draw_scrolled(&overlay, &scroll, 80, 24);
        presses += 1;
    }
    let walk = walked.elapsed();
    assert!(
        text.contains("changed build/out/09999.o"),
        "the last of ten thousand rows is what the end shows, after {presses} presses: {text}"
    );
    println!(
        "RFC 082 §3 RECORD  terminal, 10000 changes, the whole walk  presses={presses}  \
         elapsed={walk:?}"
    );
}

/// **`End` reaches the end of ten thousand changes in one press** (RFC 082 Handoff B §4), and
/// `Page Up` comes back a page at a time.
///
/// **The whole terminal path, not a piece of it**: the program's own effect, carried out by
/// [`crate::viewports::Viewports`], drawn by the renderer that clamps it, and read back from what
/// the renderer wrote. That is the only way to see what the reader sees — a test that set an
/// offset by hand would prove nothing about the key.
///
/// **The measurement it replaces** is the `#[ignore]`d walk above: a press of `↓` per row -- it
/// counts them and prints the count -- and minutes of drawing, for a card whose end a reader must
/// reach before rule 8 lets them confirm it.
///
/// **The run that fails it:** `Step::Edge` carried out as one row. The last row is then nowhere in
/// the drawing, `at_end` is false, and the gate stays shut — exactly as it was before this
/// handoff.
#[test]
fn end_reaches_the_end_of_ten_thousand_changes_in_one_press() {
    use stikk_app::{Direction, Effect, Step, Surface};
    let overlay = ten_thousand_changes();
    let mut viewports = crate::viewports::Viewports::default();
    let surface = Surface::for_test(82);
    // **One draw first**, because a page and an end are measured against what the last draw
    // found: the renderer is the only thing that knows how the text wrapped at this width.
    let first = draw_scrolled(&overlay, viewports.of(surface), 80, 24);
    assert!(
        first.contains("lines 1–20 of 10014"),
        "it opens at the top: {first}"
    );

    let pressed = std::time::Instant::now();
    viewports.apply(Effect::Scroll {
        surface,
        direction: Direction::Down,
        by: Step::Edge,
    });
    let text = draw_scrolled(&overlay, viewports.of(surface), 80, 24);
    let one_press = pressed.elapsed();
    assert!(
        text.contains("changed build/out/09999.o"),
        "one press of End shows the last of ten thousand rows: {text}"
    );
    assert!(
        viewports.of(surface).at_end(),
        "and the drawing says the end is on screen: {text}"
    );
    // **Which is what rule 8's gate reads** (RFC 060 decision 3, RFC 067 decision 4): the report
    // the program is given after this draw carries `at_end`, and that is what marks a card read.
    let reading = viewports
        .reading(surface)
        .expect("the card has been drawn twice");
    assert!(
        reading.at_end,
        "the report the program is handed: {reading:?}"
    );

    // And back a page at a time: 20 lines on screen, so a page is 19.
    viewports.apply(Effect::Scroll {
        surface,
        direction: Direction::Up,
        by: Step::Page,
    });
    let text = draw_scrolled(&overlay, viewports.of(surface), 80, 24);
    assert!(
        text.contains("lines 9976–9995 of 10014"),
        "a page up from the end of 10014 lines is nineteen rows back: {text}"
    );
    // **The measurement this handoff is for**, beside the walk's in the same record: what it costs
    // a reader to reach the end of ten thousand changes, in presses and in time.
    println!(
        "RFC 082 Handoff B §4 RECORD  terminal, 10000 changes  End: presses=1  \
         press-and-draw={one_press:?}  (the whole walk by ↓ alone is the ignored test above)"
    );
}

/// A commit card recording ten thousand changes — the RFC's own case, for both tests above.
fn ten_thousand_changes() -> Overlay {
    a_card_recording(10_000)
}

/// **A commit card recording `total` changed files** — the fixture above, for any count.
///
/// Review v1 §2.1 needed one past 65,535, which is where the terminal's `u16` offsets used to
/// saturate. The shape is the reviewer's own probe (`probe-65535.patch`), kept as a fixture.
fn a_card_recording(total: usize) -> Overlay {
    let mut card = summary(vec!["heads/main"], None);
    card.counts = Vec::new();
    card.records = Some(stikk_core::RecordedChanges {
        changes: (0..total)
            .map(|n| stikk_core::RecordedChange::Changed(format!("build/out/{n:05}.o")))
            .collect(),
        not_recorded: Vec::new(),
        unmeasured: Vec::new(),
        left_out: Vec::new(),
    });
    card.message_note = Some("the build folder, by accident".to_string());
    Overlay::Confirmation {
        summary: Box::new(card),
        tier: Tier::Two,
        typed: String::new(),
        error: None,
    }
}

/// **RFC 082 at the smallest terminal stikk draws in: 60×15.**
///
/// The golden frames hash this size, which proves it does not change by accident; this reads the
/// words, which proves it says the right thing in the first place.
/// **Nothing is clipped here either**: the card is taller than fifteen rows, so the total and the
/// first rows are at the top and the rest is reached by `↓` -- and the message, which is the last
/// thing before the affordances, is reachable too.
#[test]
fn rfc082_the_commit_card_at_60x15() {
    let mut card = summary(vec!["heads/main"], None);
    card.counts = Vec::new();
    card.records = Some(stikk_core::RecordedChanges {
        changes: vec![
            stikk_core::RecordedChange::Changed("keep.txt".to_string()),
            stikk_core::RecordedChange::Renamed {
                from: "old/name.txt".to_string(),
                to: "new/name.txt".to_string(),
                also: stikk_core::RenameAlso::Nothing,
            },
        ],
        not_recorded: Vec::new(),
        unmeasured: Vec::new(),
        left_out: Vec::new(),
    });
    card.message_note = Some(
        "a message long enough to wrap at sixty columns, which is the \
         smallest terminal stikk draws in"
            .to_string(),
    );
    let overlay = Overlay::Confirmation {
        summary: Box::new(card),
        tier: Tier::Two,
        typed: String::new(),
        error: None,
    };

    let top = draw_at(&overlay, 60, 15);
    eprintln!("--- RFC 082: the commit card at 60×15, at the top\n{top}");
    assert!(
        top.contains("Records 2 changes:"),
        "the total is at the top, where a reader starts: {top}"
    );

    let (end, presses) = read_to_the_end(&overlay, 60, 15);
    eprintln!("--- RFC 082: the same card read to the end ({presses} presses)\n{end}");
    for word in ["Message:", "sixty columns"] {
        assert!(
            end.contains(word),
            "{word:?} is reachable at 60×15 after {presses} presses: {end}"
        );
    }
    // The rows themselves, wherever they fall: one of the two is on each screen at this height.
    let both = format!("{top}{end}");
    for row in ["changed keep.txt", "renamed old/name.txt"] {
        assert!(both.contains(row), "{row:?} is drawn: {both}");
    }
}

/// **Past 65,535 rows, the card draws its last file and says so** (review v1 §2.1).
///
/// **The defect this is for.** `Scroll`'s offset and max were `u16`, so `fit` saturated the max at
/// 65,535 and *"at the end"* was `offset >= max` — true there, on a card of 70,015 rows whose last
/// 4,460 rows no key could reach. The terminal then told the program the card had been read, rule
/// 8's gate opened, and **a commit was confirmed over files the reader was never shown**. The
/// drawing's own latch computed the end correctly from the rows it had laid out, so the card said
/// *"read to the end to confirm"* while the program recorded it as read: one fact, two answers.
///
/// **What this asserts** is the whole chain in one press, at a count a `u16` cannot hold: the last
/// file is on screen, the title counts to the real total, the drawing is at its end, and the
/// report handed to the program says so too.
///
/// **The run that fails it:** the saturating `u16` back — either `max` in
/// [`crate::overlay::Scroll::fit`] or `usize::MAX` in `Viewports::apply`'s `Step::Edge`.
/// `fails-without.sh` reverts both.
#[test]
fn past_sixty_five_thousand_rows_end_still_reaches_the_last_file() {
    use stikk_app::{Direction, Effect, Step, Surface};
    // 70,000 files is not a fancy number: an unignored `node_modules` holds more.
    let overlay = a_card_recording(70_000);
    let mut viewports = crate::viewports::Viewports::default();
    let surface = Surface::for_test(83);
    let first = draw_scrolled(&overlay, viewports.of(surface), 80, 24);
    assert!(
        first.contains("lines 1–20 of 70014"),
        "it opens at the top of seventy thousand: {first}"
    );

    viewports.apply(Effect::Scroll {
        surface,
        direction: Direction::Down,
        by: Step::Edge,
    });
    let text = draw_scrolled(&overlay, viewports.of(surface), 80, 24);
    assert!(
        text.contains("changed build/out/69999.o"),
        "one press of End shows the last of seventy thousand rows: {text}"
    );
    assert!(
        text.contains("of 70014"),
        "and the title counts every row, not 65535 of them: {text}"
    );
    assert!(
        viewports.of(surface).at_end(),
        "the drawing says the end is on screen: {text}"
    );
    assert!(
        viewports.of(surface).seen_whole_card(),
        "so the card's foot may offer Confirm: {text}"
    );
    let reading = viewports
        .reading(surface)
        .expect("the card has been drawn twice");
    assert!(
        reading.at_end,
        "and the report the program is handed agrees: {reading:?}"
    );
}

/// **Before the end is drawn, nothing says it was read — at seventy thousand rows as at ten
/// thousand** (review v1 §2.1).
///
/// The other half of the defect above: it is not enough that `End` now reaches the end — the card
/// must also **not** claim to have been read before it does. This drives the first draw and one
/// page down, at both counts, and holds the drawing, the latch and the program's report to *not
/// yet*.
///
/// **The run that fails it:** `Scroll::settle_the_end(viewport > 0)` — the end latched by any
/// draw with rows on screen, which is the shape the old `offset >= max` comparison took once its
/// max saturated. **The saturating `u16` alone does not fail this one** (it fails the test above),
/// and that is worth saying: the two tests are one defect's two halves and neither stands in for
/// the other.
#[test]
fn a_long_card_is_not_read_until_its_end_is_drawn() {
    use stikk_app::{Direction, Effect, Step, Surface};
    for total in [10_000usize, 70_000] {
        let overlay = a_card_recording(total);
        let mut viewports = crate::viewports::Viewports::default();
        let surface = Surface::for_test(84);
        let text = draw_scrolled(&overlay, viewports.of(surface), 80, 24);
        let at = format!("{total} changes");
        assert!(
            !viewports.of(surface).at_end(),
            "{at}: the first draw is not the end: {text}"
        );
        assert!(
            !viewports.of(surface).seen_whole_card(),
            "{at}: and nothing has been read"
        );
        assert!(
            !viewports.reading(surface).expect("drawn once").at_end,
            "{at}: and the program is told so"
        );

        viewports.apply(Effect::Scroll {
            surface,
            direction: Direction::Down,
            by: Step::Page,
        });
        draw_scrolled(&overlay, viewports.of(surface), 80, 24);
        assert!(
            !viewports.of(surface).at_end(),
            "{at}: one page down is still not the end"
        );
        assert!(
            !viewports.reading(surface).expect("drawn twice").at_end,
            "{at}: and the program is still told so"
        );
    }
}

/// **An undo of seventy thousand files: `End` draws the last of them, and only then may it be
/// confirmed** (review v2 §2.2).
///
/// **This is the released case.** The commit card's list of changed files is new in this release,
/// so no released stikk could put 65,535 rows on one — but an **undo** plan has always listed
/// every file it will put back or remove, never clipped (`undo_plan_lines`), and it is confirmed
/// through the same `Scroll` and the same latch. So in 0.23.0 an undo of more than 65,535 files
/// could be confirmed with `Enter` while its last rows had never been drawn, and no key could
/// reach them.
///
/// The changelog says that, so it is measured here rather than argued from the source: the review
/// read it in `undo_plan_lines` at the tag and asked for one run.
///
/// **The run that fails it:** the saturating `u16` in `Scroll::fit`, which is the case
/// `fails-without.sh` reverts.
#[test]
fn an_undo_of_seventy_thousand_files_is_read_to_its_end_in_one_press() {
    use stikk_app::{Direction, Effect, Step, Surface};
    let overlay = an_undo_card_of(70_000);
    let mut viewports = crate::viewports::Viewports::default();
    let surface = Surface::for_test(86);
    let first = draw_scrolled(&overlay, viewports.of(surface), 80, 24);
    assert!(
        !viewports.of(surface).seen_whole_card(),
        "the plan opens unread: {first}"
    );

    viewports.apply(Effect::Scroll {
        surface,
        direction: Direction::Down,
        by: Step::Edge,
    });
    let text = draw_scrolled(&overlay, viewports.of(surface), 80, 24);
    assert!(
        text.contains("build/out/69999.o"),
        "one press of End shows the last file the undo touches: {text}"
    );
    assert!(
        viewports.of(surface).at_end() && viewports.of(surface).seen_whole_card(),
        "and the plan may be confirmed: {text}"
    );
    let reading = viewports.reading(surface).expect("drawn twice");
    assert!(
        reading.at_end,
        "the report the program is handed: {reading:?}"
    );
}

/// **An undo plan over `total` files**, for the test above — the shape `undo_plan` has, at a
/// size no released stikk could draw to its end.
fn an_undo_card_of(total: usize) -> Overlay {
    let plan = stikk_core::UndoPlan {
        steps: (0..total)
            .map(|n| stikk_core::UndoStep {
                action: stikk_core::UndoAction::PutBack,
                path: format!("build/out/{n:05}.o"),
                mode: Some(0o100_644),
            })
            .collect(),
    };
    let summary = stikk_core::UndoPreview {
        block_id: "2222222222222222222222222222222222222222222222222222222222222222".to_string(),
        parent_id: "3333333333333333333333333333333333333333333333333333333333333333".to_string(),
        reff: "heads/main".to_string(),
        messages: vec!["the mistake".to_string()],
        plan,
        message: "Undo: the mistake".to_string(),
        signing_key_id: Some("dev-author".to_string()),
        signing_key_claim: stikk_core::KeyClaim::None,
        signing_key_is_published_example: false,
    }
    .summary();
    Overlay::Confirmation {
        summary: Box::new(summary),
        tier: Tier::Three,
        typed: String::new(),
        error: None,
    }
}

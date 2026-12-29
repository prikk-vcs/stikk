//! Render tests for the Orientation view (design TS-01, using `TestBackend`).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use stikk_model::{Capability, Readiness, RoleReadiness};

use super::*;
use crate::test_util::buffer_text;

fn view(readiness: Readiness, supported: bool, queued: u64, partial: u64) -> OrientationView {
    OrientationView {
        interrupted_materialization: None,
        prikk_version: "prikk 0.27.1".to_string(),
        prikk_supported: supported,
        prikk_validated: supported,
        validated_through: "0.32".to_string(),
        prikk_persists_messages: false,
        prikk_minor: 41, // fixed "prikk 0.27.1" above is well below the 0.32 threshold
        queued_patches: queued,
        queued_target: None,
        trailing_partial_wal_bytes: partial,
        main_ref_state: Some("237d0681".to_string()),
        capability: Capability::derive(readiness),
        readiness,
        stale_seed_variables: stikk_prikk::env::StaleSeedVariables::default(),
        retired_author_key_id: None,
        current_branch: stikk_model::CurrentBranch::NotReported,
    }
}

/// The colour row these tests draw with unless they are about it: the dark palette, named by the
/// config, at 24-bit (RFC 059).
fn colours() -> String {
    crate::theme::Resolved::drawing_with(Palette::default()).colours_row()
}

fn render_to_text(v: &OrientationView) -> String {
    let backend = TestBackend::new(90, 20);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|f| render(v, &colours(), &Palette::default(), f, f.area()))
        .unwrap();
    buffer_text(terminal.backend().buffer())
}

#[test]
fn shows_version_capability_and_readiness() {
    let r = Readiness {
        author: RoleReadiness::Unknown,
        maintainer: RoleReadiness::Unknown,
        read_only: false,
        author_retired: false,
    };
    let text = render_to_text(&view(r, true, 0, 0));
    assert!(text.contains("prikk 0.27.1"));
    assert!(text.contains("supported"));
    assert!(text.contains("maintainer"));
    // RFC 026: on this band the author key is present and unverified, and says so — the
    // vocabulary is now the same shape for both roles.
    assert!(text.contains("author present, unverified"));
    assert!(text.contains("Orientation"));
}

#[test]
fn maintainer_unknown_is_spelled_out_never_collapsed_to_ready() {
    // RFC 016 §3/`C-T2c′`: the signing-readiness line must say "unknown", never bare "ready" — the
    // same prohibition the status-bar badge test enforces, applied to Orientation's own text line.
    let r = Readiness {
        author: RoleReadiness::NotReady,
        maintainer: RoleReadiness::Unknown,
        read_only: false,
        author_retired: false,
    };
    let text = render_to_text(&view(r, true, 0, 0));
    assert!(text.contains("maintainer present, adoption unknown"));
}

#[test]
fn viewer_when_no_readiness() {
    let text = render_to_text(&view(Readiness::none(), true, 0, 0));
    assert!(text.contains("viewer"));
    assert!(text.contains("not ready"));
}

#[test]
fn surfaces_queue_and_torn_tail() {
    let text = render_to_text(&view(Readiness::none(), true, 3, 7));
    assert!(text.contains("queued"));
    assert!(text.contains('3'));
    assert!(text.contains("torn tail"));
}

#[test]
fn unsupported_prikk_is_flagged() {
    let text = render_to_text(&view(Readiness::none(), false, 0, 0));
    assert!(text.contains("outside stikk's validated range"));
}

#[test]
fn a_supported_but_unvalidated_prikk_says_so_without_degrading() {
    // RFC 009 decision 7: above the validated ceiling, stikk still runs but says its shapes have not
    // been checked — never silently asserting a validation it has not done. The notice is long enough
    // to wrap across rows (it is now `Wrap`-enabled — TU-11), so join rows before matching a phrase
    // that could otherwise straddle a wrap point.
    //
    // `validated_through` is read here, never hardcoded (RFC 015: this exact literal drifted once
    // already — the render still said "0.30" after RFC 012 F-e had raised the real ceiling to 31, and
    // no test caught it because this test hardcoded the same stale number the renderer did).
    let mut v = view(Readiness::none(), true, 0, 0);
    v.prikk_validated = false;
    v.validated_through = "0.99".to_string();
    let text = render_to_text(&v).replace('\n', " ");
    assert!(text.contains("validated through 0.99"));
    assert!(text.contains("have not been checked"));
    assert!(!text.contains("outside stikk's validated range")); // still runs, not degraded
}

#[test]
fn queued_target_renders_next_to_the_count() {
    // RFC 009 F1: showing the queue's target ref is strictly more honest than a bare count.
    let mut v = view(Readiness::none(), true, 3, 0);
    v.queued_target = Some("heads/main".to_string());
    let text = render_to_text(&v);
    assert!(text.contains("targeting"));
    assert!(text.contains("heads/main"));
}

#[test]
fn a_hostile_queued_target_is_rendered_inert() {
    let mut v = view(Readiness::none(), true, 1, 0);
    v.queued_target = Some("\u{1b}[2Jheads/main".to_string());
    let text = render_to_text(&v);
    assert!(!text.contains('\u{1b}'), "the ESC must be neutralized");
}

#[test]
fn a_hostile_ref_state_is_rendered_inert() {
    // C-T2a: a control sequence in a repository-sourced string must not survive to the terminal.
    let mut v = view(Readiness::none(), true, 0, 0);
    v.main_ref_state = Some("\u{1b}[2Jhello".to_string());
    let text = render_to_text(&v);
    assert!(!text.contains('\u{1b}'), "the ESC must be neutralized");
}

/// RFC 029 Handoff B review v1 §2.1: prikk's current branch, whole, in a `branch` row directly above
/// `heads/main` — the home for what the status bar may shorten.
#[test]
fn prikks_current_branch_has_a_whole_row_above_heads_main() {
    let with = |current| OrientationView {
        interrupted_materialization: None,
        current_branch: current,
        ..view(Readiness::none(), true, 0, 0)
    };
    let row = |text: &str, needle: &str| {
        text.lines()
            .position(|line| line.contains(needle))
            .unwrap_or_else(|| panic!("{needle:?} not on screen:\n{text}"))
    };

    let branch = render_to_text(&with(stikk_model::CurrentBranch::Branch(
        stikk_model::RefName::parse("heads/dev").unwrap(),
    )));
    println!("--- Orientation, a branch\n{branch}");
    assert!(
        branch.contains("branch      heads/dev — prikk's current branch"),
        "{branch}"
    );
    assert_eq!(
        row(&branch, "branch      heads/dev") + 1,
        row(&branch, "heads/main")
    );

    // **Unresolved is a sentence, drawn as one** (RFC 057 decision 3): no trailing
    // *"— prikk's current branch"* clause, which would be a second em-dash aside on a row that
    // already has one. Below the JSON band the sentence is prikk's sentinel; at or above it,
    // stikk's own. Both are drawn the same way.
    for said in [
        "<unresolved; run `prikk doctor`>",
        "unresolved — `prikk doctor` can say why",
    ] {
        let unresolved = render_to_text(&with(stikk_model::CurrentBranch::Unresolved(
            said.to_string(),
        )));
        println!("--- Orientation, unresolved: {said}\n{unresolved}");
        assert!(
            unresolved.contains(&format!("branch      {said}")),
            "{unresolved}"
        );
        assert!(
            !unresolved.contains(&format!("{said} — prikk's current branch")),
            "a sentence takes no name's suffix: {unresolved}"
        );
    }

    let below_0_42 = render_to_text(&with(stikk_model::CurrentBranch::NotReported));
    assert!(
        !below_0_42.contains("prikk's current branch"),
        "{below_0_42}"
    );
    assert!(!below_0_42.contains("  branch "), "{below_0_42}");
}

/// RFC 034 §7: a checkout that stopped part-way is a **state of the repository**, not a fault —
/// reads keep working and only commit refuses. **stikk's lead-in, then prikk's routes, each
/// whole** (RFC 057 decision 2): the JSON names the ways out as commands and writes no sentence
/// around them, so the framing is stikk's and the commands are carried exactly.
#[test]
fn rfc034_an_interrupted_materialization_shows_stikks_lead_in_and_prikks_routes() {
    const ROUTES: [&str; 2] = [
        "prikk checkout --patch-materialize --ref heads/main",
        "prikk branch switch heads/main",
    ];
    let routes: Vec<String> = ROUTES.iter().map(ToString::to_string).collect();
    let mut v = view(Readiness::none(), true, 0, 0);
    v.interrupted_materialization = Some(routes.clone());
    let text = render_to_text(&v);
    println!("--- RFC 057: a checkout that stopped part-way, 90 columns\n{text}");
    let flat: String = text
        .lines()
        .map(|line| line.trim_matches(|c: char| c == '│' || c.is_whitespace()))
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(flat.contains("interrupted"), "{text}");
    assert!(
        flat.contains(stikk_core::interrupted_lead_in(&routes)),
        "stikk's lead-in, whole:\n{text}"
    );
    assert!(
        !flat.contains("prikk reports"),
        "the words are stikk's now:\n{text}"
    );
    for route in ROUTES {
        assert!(flat.contains(route), "prikk's route, whole:\n{text}");
    }

    // Nothing is said when prikk reports nothing.
    let quiet = render_to_text(&view(Readiness::none(), true, 0, 0));
    assert!(!quiet.contains("interrupted"), "{quiet}");
}

/// **RFC 057's captures, at exactly 80 columns**: the two lines stikk now words itself, as a
/// reader meets them on Orientation.
///
/// ```text
/// cargo test -p stikk-tui --lib capture_rfc057 — --nocapture
/// ```
#[test]
fn capture_rfc057_orientation_at_80_columns() {
    let at_80 = |v: &OrientationView| {
        let backend = TestBackend::new(80, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|f| render(v, &colours(), &Palette::default(), f, f.area()))
            .unwrap();
        crate::test_util::buffer_text(terminal.backend().buffer())
    };

    let interrupted = OrientationView {
        interrupted_materialization: Some(vec![
            "prikk checkout --patch-materialize --ref heads/main".to_string(),
            "prikk branch switch heads/main".to_string(),
        ]),
        ..view(Readiness::none(), true, 0, 0)
    };
    let text = at_80(&interrupted);
    println!("--- RFC 057: an interrupted materialization, 80 columns\n{text}");
    assert!(
        text.contains("stopped part-way"),
        "stikk's lead-in, wrapped not clipped:\n{text}"
    );

    let unresolved = OrientationView {
        current_branch: stikk_model::CurrentBranch::Unresolved(
            "unresolved — `prikk doctor` can say why".to_string(),
        ),
        ..view(Readiness::none(), true, 0, 0)
    };
    let text = at_80(&unresolved);
    println!("--- RFC 057: a current branch prikk cannot resolve, 80 columns\n{text}");
    assert!(text.contains("`prikk doctor` can say why"), "{text}");
}

/// **RFC 059 decision 10's row, at 80 columns.** Printed for the review request, and asserted whole
/// after flattening the border and the wrap — the longest form there is (a detected background, a
/// depth, and four roles sent back by the guard) is 115 characters, so at 80 columns it must wrap
/// rather than lose its tail (RFC 024).
///
/// ```sh
/// cargo test -p stikk-tui --lib capture_rfc059 -- --nocapture
/// ```
#[test]
fn capture_rfc059_the_colours_row_at_80_columns() {
    let v = view(Readiness::none(), true, 0, 0);
    let worst = crate::theme::resolve(&crate::theme::Environment {
        answer: Some(crate::theme::Answer {
            light: false,
            background: (0x80, 0x80, 0x80),
        }),
        ..crate::theme::Environment::default()
    });
    for (what, row) in [
        (
            "the terminal answered, and every colour fell back",
            worst.colours_row(),
        ),
        (
            "no answer at all",
            crate::theme::resolve(&crate::theme::Environment::default()).colours_row(),
        ),
        (
            "high contrast, from the config",
            crate::theme::resolve(&crate::theme::Environment::configured(
                stikk_state::config::Theme::HighContrast,
            ))
            .colours_row(),
        ),
    ] {
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|f| render(&v, &row, &Palette::default(), f, f.area()))
            .unwrap();
        let text = buffer_text(terminal.backend().buffer());
        println!("--- RFC 059: the colours row — {what}, 80 columns\n{text}");
        // Flattened the way the earlier captures do it: strip the border and join the rows, so a
        // sentence that wrapped is one line again and `contains` means "whole on screen".
        let flat = text
            .lines()
            .map(|line| line.trim_matches(|c: char| c == '│' || c.is_whitespace()))
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            flat.contains("colours"),
            "the row's label is on screen:\n{text}"
        );
        assert!(
            flat.contains(&row),
            "the row is whole on screen:\n  wanted: {row}\n{text}"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// The signing line's claims (Handoff C §3, A1)
// ---------------------------------------------------------------------------------------------

/// The signing line, rendered wide enough that no sentence of it wraps.
fn signing_row(readiness: Readiness, stale_seed: bool) -> String {
    let mut v = view(readiness, true, 0, 0);
    v.stale_seed_variables = stikk_prikk::env::StaleSeedVariables {
        author: stale_seed,
        maintainer: false,
    };
    let backend = TestBackend::new(240, 20);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|f| render(&v, &colours(), &Palette::default(), f, f.area()))
        .unwrap();
    buffer_text(terminal.backend().buffer())
        .lines()
        .find(|line| line.contains("author "))
        .map(str::to_string)
        .expect("the signing row is drawn")
}

/// **A1: the terminal words every signing claim.**
///
/// The claim is [`stikk_core::SigningWords`], computed in `stikk-core`; these are this front
/// end's words for each variant, written out so a change to them is deliberate. The window holds
/// the same eight sentences against its own table (rule 11).
#[test]
fn every_signing_claim_has_its_words() {
    use stikk_model::Binding;
    let every: &[(RoleReadiness, &str, &str)] = &[
        (RoleReadiness::NotReady, "not ready", "not ready"),
        (
            RoleReadiness::Unknown,
            "present, unverified",
            "present, adoption unknown",
        ),
        (RoleReadiness::Unverifiable, "unknown", "unknown"),
        (RoleReadiness::Known(Binding::Matches), "ready", "ready"),
        (
            RoleReadiness::Known(Binding::Unrecorded),
            "ready, not yet bound",
            "ready, not yet bound",
        ),
        (
            RoleReadiness::Known(Binding::NotAdopted),
            "present, not adopted by this repository",
            "present, not adopted by this repository",
        ),
        (
            RoleReadiness::Known(Binding::Mismatch),
            "present, does not match this repository's record",
            "present, does not match this repository's record",
        ),
        (
            RoleReadiness::Known(Binding::Absent),
            "not ready",
            "not ready",
        ),
    ];
    for (readiness, author, maintainer) in every {
        let row = signing_row(
            Readiness {
                author: *readiness,
                maintainer: *readiness,
                read_only: false,
                author_retired: false,
            },
            false,
        );
        assert!(
            row.contains(&format!("author {author} · maintainer {maintainer}")),
            "{readiness:?} is worded {row:?}"
        );
    }
}

/// **The retirement sentence, in the terminal's row** (RFC 090 decision 2, §2.4).
///
/// The words are core's and the id is drawn under the identifier rule, so this asserts the whole
/// row: a sentence that lost its id, or gained prikk's seed path, fails here.
#[test]
fn the_terminals_row_says_what_core_says_about_a_retired_author_key() {
    use stikk_model::Binding;
    let retired = Readiness {
        author: RoleReadiness::Known(Binding::Matches),
        maintainer: RoleReadiness::Known(Binding::Matches),
        read_only: false,
        author_retired: true,
    };
    let mut v = view(retired, true, 0, 0);
    v.retired_author_key_id = Some("ed25519-f9351bae8e9296a5".to_string());
    let backend = TestBackend::new(240, 20);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|f| render(&v, &colours(), &Palette::default(), f, f.area()))
        .unwrap();
    let row = buffer_text(terminal.backend().buffer())
        .lines()
        .find(|line| line.contains("author "))
        .map(str::to_string)
        .expect("the signing row is drawn");
    assert!(
        row.contains(&stikk_core::text::compose(
            &stikk_core::author_retired_sentence("ed25519-f9351bae8e9296a5")
        )),
        "{row:?}"
    );
    assert!(
        row.contains("author ready"),
        "the role's own claim stays: {row:?}"
    );
    assert!(!row.contains(".seed"), "{row:?}");

    // The run that fails the check: nothing retired, nothing said.
    let mut same = view(
        Readiness {
            author_retired: false,
            ..retired
        },
        true,
        0,
        0,
    );
    same.retired_author_key_id = None;
    let backend = TestBackend::new(240, 20);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|f| render(&same, &colours(), &Palette::default(), f, f.area()))
        .unwrap();
    assert!(
        !buffer_text(terminal.backend().buffer()).contains("was retired in this repository"),
        "a session with nothing retired says nothing of the kind"
    );
}

/// **A1: the three conditions, each in its place** — the same row the window draws.
#[test]
fn the_signing_lines_three_conditions_are_in_order() {
    use stikk_model::Binding;
    let ready = Readiness {
        author: RoleReadiness::Known(Binding::Matches),
        maintainer: RoleReadiness::Known(Binding::Matches),
        read_only: true,
        author_retired: false,
    };
    assert!(
        signing_row(ready, false).contains("author ready · maintainer ready · read-only"),
        "a read-only session joins the roles with the fact separator"
    );
    let unverifiable = Readiness {
        author: RoleReadiness::Unverifiable,
        maintainer: RoleReadiness::Unverifiable,
        read_only: true,
        author_retired: false,
    };
    assert!(
        signing_row(unverifiable, true).contains(
            "author unknown · maintainer unknown · read-only — prikk 0.40 moved signing keys to a \
             key directory and does not report them; prikk 0.41 answers this directly — a \
             PRIKK_*_SEED variable is set; this prikk ignores it"
        ),
        "the cause comes before the stale variable, and both follow the roles: {:?}",
        signing_row(unverifiable, true)
    );
}

// ------------------------------------- RFC 084 decision 2: the current branch, closed

/// **The branch row names a closed branch and says it is closed, with core's sentence under it**
/// (RFC 084 decision 2).
///
/// The row still names the branch: it is the branch the reader is on, and every read goes on
/// reading it. The word beside the name is core's; so is the sentence below, the same one Commit,
/// Seal and Undo answer with -- **one wording for one fact**, and no second sentence of this
/// view's own. The reopen clause is banded, so it appears at 0.66 and not at 0.64.
///
/// **The run that fails it:** the arm that drew `Closed` through `Branch`, which named the branch
/// and said nothing at all.
#[test]
fn rfc084_a_closed_current_branch_is_named_and_said_to_be_closed() {
    let with = |current, minor| OrientationView {
        interrupted_materialization: None,
        current_branch: current,
        prikk_minor: minor,
        ..view(Readiness::none(), true, 0, 0)
    };
    let text = render_to_text(&with(
        stikk_model::CurrentBranch::Closed(stikk_model::RefName::parse("heads/dev").unwrap()),
        66,
    ));
    println!("--- Orientation, a closed current branch\n{text}");
    assert!(
        text.contains("branch      heads/dev (closed) — prikk's current branch"),
        "{text}"
    );
    assert!(
        text.contains("heads/dev is closed, and stikk writes nothing onto a closed branch"),
        "{text}"
    );
    // The sentence wraps with the view, so the clause is read from the text with its line breaks
    // folded -- a wrapped command is still the command, and this row is deliberately wrapped
    // rather than clipped (RFC 024).
    let folded = text.replace('\n', "");
    assert!(folded.contains("branch reopen heads/dev"), "{text}");

    // **Below the reopen band the clause is gone**, and the sentence is still there.
    let old = render_to_text(&with(
        stikk_model::CurrentBranch::Closed(stikk_model::RefName::parse("heads/dev").unwrap()),
        64,
    ));
    assert!(old.contains("heads/dev is closed"), "{old}");
    assert!(!old.contains("branch reopen"), "{old}");

    // An open branch keeps today's row, with no sentence under it.
    let open = render_to_text(&with(
        stikk_model::CurrentBranch::Branch(stikk_model::RefName::parse("heads/dev").unwrap()),
        66,
    ));
    assert!(
        open.contains("branch      heads/dev — prikk's current branch"),
        "{open}"
    );
    assert!(!open.contains("is closed"), "{open}");
}

//! **The one text function a window has of its own** (rule 12).
//!
//! The two rules' own tests are `stikk-core/src/text/tests.rs`, where the rules are.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::name;

/// **A name is isolated, and it is the identifier rule that renders it** — both, in that order.
#[test]
fn a_name_is_the_identifier_rule_between_the_isolates() {
    let plain = name("heads/main");
    assert_eq!(plain, "\u{2066}heads/main\u{2069}");
    // An awkward name takes the identifier rule first, so the quoted form is what gets isolated.
    let awkward = name("a  b.txt");
    assert!(
        awkward.starts_with('\u{2066}') && awkward.ends_with('\u{2069}'),
        "{awkward:?}"
    );
    let inside = awkward
        .trim_start_matches('\u{2066}')
        .trim_end_matches('\u{2069}');
    assert_eq!(inside, stikk_core::text::identifier("a  b.txt"));
    assert!(
        inside.contains("\\u0020"),
        "the two spaces are escaped inside the quotes: {inside:?}"
    );
}

/// **Two different names never look alike through the isolates either**, which is the identifier
/// rule's promise and must survive being wrapped.
#[test]
fn isolating_a_name_keeps_two_different_names_different() {
    assert_ne!(name("a  b.txt"), name("a b.txt"));
    assert_ne!(name(""), name(" "));
}

/// **The two rules go on a value once, and the isolates go on last** — a trap worth pinning.
///
/// U+2066 and U+2069 are invisible formatting characters, which is exactly what the prose rule
/// exists to make visible. Putting an already-isolated value through `inert` therefore **escapes
/// the isolates themselves**, and what reaches the screen is `\u2066…\u2069` as text rather than a
/// direction-isolated name. Measured while drawing the Bundle screen's effect rows, 2026-11-29.
#[test]
fn the_prose_rule_would_escape_the_isolates_so_they_go_on_last() {
    let isolated = name("src/main.rs");
    assert_eq!(isolated, "\u{2066}src/main.rs\u{2069}");
    let escaped = stikk_core::text::inert(&isolated);
    assert_eq!(
        escaped, "\\u2066src/main.rs\\u2069",
        "the prose rule makes the isolates visible, which is its whole job"
    );
    assert!(
        !escaped.contains('\u{2066}'),
        "and so there are none left to isolate anything: {escaped:?}"
    );
}

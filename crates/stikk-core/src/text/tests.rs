//! Tests for the two text rules (threat model C-T2a, `T-T2`; RFC 036).
//!
//! **Moved here with the rules they are about** (RFC 070 Handoff B §1.1), from
//! `stikk-tui/src/text/tests.rs`. The tests that are about the terminal's *wrapping* stayed there,
//! because the wrapping did.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use super::*;

#[test]
fn plain_text_is_unchanged() {
    assert_eq!(inert("heads/main"), "heads/main");
    assert_eq!(inert("prikk 0.27.1"), "prikk 0.27.1");
}

#[test]
fn control_sequences_are_neutralized() {
    // An ANSI colour escape must not survive to the terminal.
    let hostile = "\u{1b}[31mred\u{1b}[0m";
    let safe = inert(hostile);
    assert!(!safe.contains('\u{1b}'), "the ESC byte must not survive");
    assert!(safe.contains("red"), "the visible text is preserved");
    // **RFC 036 changed what this asserts.** It used to require `U+FFFD`, which said *something was
    // here* without saying what. The escape says which character it was, and `U+FFFD` is now
    // prikk's alone.
    assert_eq!(safe, r"\u001b[31mred\u001b[0m");
    assert!(!safe.contains('\u{FFFD}'), "stikk produces no U+FFFD");
}

#[test]
fn newlines_and_tabs_and_del_are_neutralized() {
    for hostile in ["a\nb", "a\tb", "a\u{7f}b", "a\rb"] {
        let safe = inert(hostile);
        assert!(
            !safe.chars().any(char::is_control),
            "no control char survives: {hostile:?}"
        );
    }
}

#[test]
fn empty_string_is_empty() {
    assert_eq!(inert(""), "");
}

#[test]
fn each_trigger_quotes_and_nothing_else_does() {
    for (what, value, expected) in [
        ("a bidi override", "ev\u{202e}il", "\"ev\\u202eil\""),
        ("a zero-width space", "a\u{200b}b", "\"a\\u200bb\""),
        ("a non-breaking space", "a\u{a0}b", "\"a\\u00a0b\""),
        ("a tab", "a\tb", "\"a\\tb\""),
        ("a quotation mark", "say\"hi", "\"say\\\"hi\""),
        ("a backslash", "a\\b", "\"a\\\\b\""),
        ("a leading space", " lead", "\"\\u0020lead\""),
        ("a trailing space", "trail ", "\"trail\\u0020\""),
        ("two spaces", "a  b", "\"a\\u0020\\u0020b\""),
        ("the empty value", "", "\"\""),
    ] {
        assert_eq!(identifier(value), expected, "{what}");
    }
    for plain in [
        "heads/main",
        "src/main.rs",
        "a b.txt",
        "é",
        "日本語",
        "🦀",
        "4db1669a176b",
        "author",
    ] {
        assert_eq!(identifier(plain), plain, "{plain} must stay plain");
    }
}

/// **The identifier invariant**: RFC 035's sixteen look-alike spans, plus the three whitespace
/// shapes prikk's own path validator accepts, no two of which may render the same.
#[test]
fn no_two_distinct_identifiers_render_alike() {
    let values = [
        "x",
        "x ",
        " x",
        "x\u{a0}",
        "x\u{200b}",
        "x\u{2060}",
        "x\u{feff}",
        "x\n",
        "x\r\n",
        "x\t",
        "x  ",
        "  x",
        "\tx",
        "x\u{202e}",
        "x\u{e0001}",
        "x\u{ad}",
        "x\u{3000}",
        "a b",
        "a  b",
        " a b",
        "",
    ];
    for (at, left) in values.iter().enumerate() {
        for right in values.iter().skip(at + 1) {
            assert_ne!(
                identifier(left),
                identifier(right),
                "{left:?} and {right:?} render alike"
            );
        }
    }
}

/// **Prose escapes every row of RFC 035 A3's table, and leaves `"` and `\` alone.** The second half
/// is the difference between the two rules: a refusal prikk wrote with a quotation mark in it must
/// read as prikk wrote it (`ER-02`).
#[test]
fn prose_escapes_the_invisible_and_keeps_the_rest() {
    for (what, value, expected) in [
        ("a bidi override", "ev\u{202e}il", "ev\\u202eil"),
        ("a zero-width space", "a\u{200b}b", "a\\u200bb"),
        ("a non-breaking space", "a\u{a0}b", "a\\u00a0b"),
        ("an ideographic space", "a\u{3000}b", "a\\u3000b"),
        ("a tag character", "A\u{e0041}", "A\\udb40\\udc41"),
        ("an ESC", "\u{1b}[2J", r"\u001b[2J"),
        ("a newline", "a\nb", "a\\nb"),
    ] {
        assert_eq!(inert(value), expected, "{what}");
    }
    assert_eq!(
        inert(r#"prikk said "no" at a\b"#),
        r#"prikk said "no" at a\b"#,
        "prose is never quoted and never escapes a quote or a backslash"
    );
    for visible in ["é", "日本語", "🦀", "plain words"] {
        assert_eq!(inert(visible), visible, "{visible} must pass through");
    }
}

/// **`U+FFFD` is prikk's now.** stikk produces none, and one that arrives from prikk — the
/// character it substitutes for filename bytes it cannot show — reaches the screen as itself, which
/// is what makes [`crate::would_refuse_next_steps`]'s extra step exact.
#[test]
fn a_replacement_character_from_prikk_is_shown_as_itself() {
    let name = "bad\u{FFFD}name.txt";
    assert_eq!(identifier(name), name, "it needs no escape and no quoting");
    assert_eq!(inert(name), name);
    assert!(
        crate::would_refuse_next_steps(&[crate::RefusedPath {
            path: name.to_string(),
            kind: crate::ChangeKind::Unsupported,
            reason: "invalid name".to_string(),
        }])
        .iter()
        .any(|step| step.contains('\u{FFFD}')),
        "the next step still fires on prikk's own substitution"
    );
}

/// **The one place the two rules meet:** the operation layer decides the words and which pieces are
/// names, and each piece takes the rule its kind asks for.
#[test]
fn a_composed_sentence_takes_each_rule_where_it_belongs() {
    let pieces = vec![
        crate::Piece::Said("2 patches are queued for ".to_string()),
        crate::Piece::Name("a  branch.txt".to_string()),
    ];
    let sentence = compose(&pieces);
    assert!(sentence.starts_with("2 patches are queued for "));
    assert!(
        sentence.contains("\\u0020"),
        "the name took the identifier rule: {sentence:?}"
    );
    // **Prose is not quoted and a name is**, which is the whole of the difference.
    assert_eq!(
        compose(&[crate::Piece::said("said \"no\"")]),
        "said \"no\"",
        "a said piece keeps its quotation marks"
    );
    assert_eq!(
        compose(&[crate::Piece::name("")]),
        "\"\"",
        "an empty name is not nothing"
    );
}

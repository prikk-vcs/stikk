//! **Rules 11 and 13:** the words are the terminal's, there is one text source, and every template
//! is whole.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::{Label, Say, key_line_as_one_string, key_line_entries};

/// **Every template fills every placeholder it names**, and names no placeholder nobody fills.
///
/// A missing value would show as `{name}` on the screen; this catches it before a release rather
/// than in a capture.
#[test]
fn every_template_fills_every_placeholder_it_names() {
    for say in Say::every() {
        let names = say.placeholders();
        let values: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), "·")).collect();
        let filled = say.fill(&values);
        assert!(
            !filled.contains('{') && !filled.contains('}'),
            "{say:?} left something unfilled: {filled:?} (names {names:?})"
        );
    }
}

/// **Every sentence is one template**, so a second language is a second table: none is built by
/// joining two of these together.
#[test]
fn no_template_is_a_fragment_of_another() {
    for say in Say::every() {
        let text = say.template();
        assert!(
            !text.is_empty(),
            "{say:?} has no words, so something else must be writing them"
        );
        assert!(
            !text.starts_with(' ') && !text.ends_with(' '),
            "{say:?} begins or ends with a space, which is how a sentence gets joined to another: \
             {text:?}"
        );
    }
}

/// **Rule 11: every label the desktop app draws for an action is the catalog's label for it.**
#[test]
fn every_action_the_key_line_names_is_the_catalogs() {
    let actions: Vec<&'static stikk_core::Action> = stikk_core::actions::all().iter().collect();
    let line = key_line_as_one_string(&actions);
    for action in &actions {
        assert!(
            line.contains(action.name),
            "the key line names {:?} in the catalog's own words",
            action.name
        );
        if let Some(key) = action.key {
            assert!(
                line.contains(&key.label()),
                "and its key is the catalog's label for it: {:?}",
                key.label()
            );
        }
    }
    // **No vocabulary of stikk's own**: every entry of the line is one catalog action, written as
    // the template writes it, and there is no entry from anywhere else.
    //
    // Entry by entry, and not by deleting the known words from the whole line: a key label is one
    // letter, and deleting a letter everywhere takes it out of the other entries too (measured —
    // the first version of this test reported a line of mangled words as *"words from nowhere"*).
    for entry in key_line_entries(&actions) {
        let entry = entry
            .trim_end_matches(Say::KeyLineSeparator.template())
            .trim();
        let known = actions.iter().any(|action| {
            let whole = match action.key {
                Some(key) => {
                    Say::KeyLineEntry.fill(&[("key", &key.label()), ("action", action.name)])
                }
                None => action.name.to_string(),
            };
            entry == whole
        });
        assert!(known, "the key line holds an entry from nowhere: {entry:?}");
    }
    // **And every entry is one key with one action**, which is what makes the pair unbreakable
    // when the drawing lays each of them out as its own text (C2).
    let entries = key_line_entries(&actions);
    assert_eq!(entries.len(), actions.len());
    for (entry, action) in entries.iter().zip(&actions) {
        assert!(
            entry.contains(action.name),
            "{entry:?} carries its action's name"
        );
        if let Some(key) = action.key {
            assert!(
                entry.starts_with(&key.label()),
                "{entry:?} begins with its own key"
            );
        }
    }
}

/// Orientation's row labels are the terminal's own, in its order.
#[test]
fn the_row_labels_are_the_terminals() {
    let labels: Vec<&str> = [
        Label::Prikk,
        Label::Capability,
        Label::Signing,
        Label::Queued,
        Label::Interrupted,
        Label::Warning,
        Label::Branch,
        Label::HeadsMain,
        Label::Drawing,
    ]
    .iter()
    .map(|label| label.word())
    .collect();
    assert_eq!(
        labels,
        vec![
            "prikk",
            "capability",
            "signing",
            "queued",
            "interrupted",
            "warning",
            "branch",
            "heads/main",
            // The one row that is the desktop's own, and the only one the terminal has no
            // counterpart for: the terminal's is `colours` (RFC 059 decision 10).
            "drawing",
        ]
    );
}

/// **Changes' warning band is labelled by whose words it is** (Handoff C §3, B7), in the
/// terminal's own words for each.
#[test]
fn the_warning_bands_label_says_whose_words_it_is() {
    assert_eq!(Label::PrikkReported.word(), "prikk reported");
    assert_eq!(
        Label::StikksWarning.word(),
        "stikk's warning, from prikk's queued-work report"
    );
    assert_ne!(
        Label::PrikkReported.word(),
        Label::StikksWarning.word(),
        "the two voices are never the same label, which is what `ER-02` is about"
    );
}

/// **The window's label over what prikk left out is core's own words** (RFC 086 decision 8).
///
/// The catalogue cannot read the constant: it is the source a translation works from, so every
/// template here is a literal by design. This test is therefore what holds the two together --
/// without it the window would go on saying the old heading the day core's changed, which is the
/// defect `aee9943` fixed in the terminal's card.
///
/// The colon is the window's own, as its sibling labels each carry one
/// ([`Say::RecordsNotRecorded`], [`Say::RecordsUnmeasured`]); the words before it are core's.
#[test]
fn the_left_out_label_is_cores_own_words() {
    assert_eq!(
        Say::RecordsLeftOut.template(),
        format!("{}:", stikk_core::LEFT_OUT_BY_PRIKK),
        "the window's label and `stikk_core::LEFT_OUT_BY_PRIKK` are the same words"
    );
}

/// **The window's words for a retired author key are core's own words** (RFC 090 decision 2,
/// §2.4), the way the note above holds `not_replayed_claim`'s.
///
/// The catalog's entry is a bare `{sentence}`, so this is the whole claim: if the window ever
/// wrote the sentence itself, the two would differ here.
#[test]
fn the_windows_words_for_a_retired_author_key_are_cores_own_words() {
    let key_id = "ed25519-f9351bae8e9296a5";
    let composed = crate::text::composed(&stikk_core::author_retired_sentence(key_id));
    assert_eq!(
        Say::SigningAuthorRetired.fill(&[("sentence", &composed)]),
        composed,
        "the catalog adds nothing of its own to core's sentence"
    );
    assert!(
        composed.contains(&crate::text::name(key_id)),
        "the id is drawn under the identifier rule, with the window's isolates: {composed}"
    );
    // **prikk's own steps are not repeated** (`ASM-3`, `DM-N1`).
    assert!(!composed.contains(".seed"), "{composed}");
    assert!(!composed.contains("key generate"), "{composed}");
}

/// **The window's words for a note are core's own words** (RFC 089 §3.4).
///
/// The catalogue cannot read core's sentences: it is the source a translation works from, so every
/// template here is a literal by design. This test is therefore what holds the two together --
/// without it the window would go on saying the old sentence the day core's changed, which is the
/// defect `aee9943` fixed in the terminal's card and `the_left_out_label_is_cores_own_words`
/// guards for a label.
///
/// **It holds the set-aside pair too, which nothing held until now.**
/// `rfc084_sentences_are_drawn_whole_in_the_window` checks that each *word* of core's heading is
/// somewhere in the drawing, which is a weaker claim: a window saying the same words in another
/// order, or with another count in them, passes it. Equality is checked here.
#[test]
fn the_windows_words_for_a_note_are_cores_own_words() {
    let stikk_core::VerifyView::Checked(noted) = crate::harness::verify_view_with_notes() else {
        panic!("the fixture is a run prikk answered");
    };
    assert_eq!(noted.not_replayed.len(), 2, "one note of each kind");
    assert_eq!(
        Say::VerifyNotReplayed.fill(&[("count", &noted.not_replayed.len().to_string())]),
        noted
            .not_replayed_claim()
            .expect("the fixture carries two notes"),
        "the window's heading and `Checked::not_replayed_claim` are the same words"
    );
    for (row, says) in noted.not_replayed.iter().zip([
        Say::VerifyNotReplayedReceived,
        Say::VerifyNotReplayedNothing,
    ]) {
        assert_eq!(
            says.fill(&[("id", &row.short_id)]),
            row.claim(),
            "{says:?} and `NotReplayedRow::claim` are the same words"
        );
    }

    // **And the pair RFC 084 left unguarded.**
    let stikk_core::VerifyView::Checked(aside) =
        crate::harness::verify_view_with_a_set_aside_record()
    else {
        panic!("the fixture is a run prikk answered");
    };
    assert_eq!(
        Say::VerifySetAside.fill(&[("count", &aside.set_aside.len().to_string())]),
        aside
            .set_aside_claim()
            .expect("the fixture sets one record aside"),
        "the window's heading and `Checked::set_aside_claim` are the same words"
    );
}

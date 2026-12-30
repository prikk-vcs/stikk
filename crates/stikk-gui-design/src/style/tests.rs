//! Rule 3's floors as numbers, which preset they are read from, and the room a scrollable
//! reserves.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::{is_high_contrast, label_floor, mark_floor, scrollbar_spacing};
use crate::{Overrides, Preset, tokens};

/// Which pair of presets a token bundle belongs to is read from the tokens themselves.
#[test]
fn the_contrast_level_is_read_from_the_tokens() {
    for preset in Preset::every() {
        assert_eq!(
            is_high_contrast(&tokens(preset, Overrides::stikk())),
            preset.is_high_contrast(),
            "{}",
            preset.name()
        );
    }
}

/// **Rule 3's two floors, one step higher in the high-contrast presets.**
#[test]
fn the_floors_are_rule_3s_table() {
    assert_eq!(label_floor(false), 4.5);
    assert_eq!(label_floor(true), 7.0);
    assert_eq!(mark_floor(false), 3.0);
    assert_eq!(mark_floor(true), 4.5);
}

/// **Rule 4: a scrollable is given its bar's room**, and the override off gives it none — which is
/// the switch rule 4's failing run turns.
#[test]
fn a_scrollable_is_given_its_bars_room() {
    for preset in Preset::every() {
        let tokens = tokens(preset, Overrides::stikk());
        let spacing = scrollbar_spacing(&tokens, Overrides::stikk());
        assert!(
            spacing.is_some_and(|s| s > 0.0),
            "{}: the bar has room",
            preset.name()
        );
        assert_eq!(
            scrollbar_spacing(&tokens, Overrides::stikk().without_scrollbar_spacing()),
            None
        );
    }
}

//! The unavailable-control floors, and the room a scrollable reserves.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use snora::design::contrast::contrast_ratio;

use super::{is_high_contrast, label_floor, mark_floor, scrollbar_spacing};
use crate::{Overrides, Preset, tokens};

/// **The slash an unavailable control draws stands off what it is cut out of** (RFC 087 §3).
///
/// From Snora 0.77 a control draws a slash across itself while it cannot be pressed, in the colours
/// its **disabled** style gives: where the style keeps a fill, the slash is that fill cut away in
/// the page's own colour, and where it keeps none, the slash is the edge's colour on the page
/// (`slash_colors`, `snora-interaction-0.77.0/src/slash_face.rs:103`). stikk cannot call that
/// function -- it depends on `snora` alone (F1) -- so the pair is read from the style here, and
/// which branch was read is asserted rather than assumed.
///
/// **Measured, 2026-12-30:** before `disabled_filled` measured the page against its fill, the dark
/// preset drew the slash at **1.20 : 1** in the window's own pixels. A mark that says a control
/// cannot be pressed, and cannot be seen.
#[test]
fn an_unavailable_controls_slash_stands_off_what_it_is_cut_from() {
    let as_design = |c: iced::Color| snora::design::Color::rgba(c.r, c.g, c.b, c.a);
    for preset in Preset::every() {
        let tokens = tokens(preset, Overrides::stikk());
        let high = preset.is_high_contrast();
        let page = tokens.palette.background;
        for (which, style) in [
            ("filled", super::disabled_filled(&tokens, high)),
            ("outlined", super::disabled_outlined(&tokens, high)),
        ] {
            let fill = match style.background {
                Some(iced::Background::Color(colour)) if colour.a > 0.0 => Some(colour),
                _ => None,
            };
            // The slash's own two colours, by the same branch `slash_colors` takes.
            let (ink, ground) = match fill {
                Some(fill) => (page, as_design(fill)),
                None => {
                    assert!(
                        style.border.width > 0.0 && style.border.color.a > 0.0,
                        "{} {which}: no fill and no edge, so the slash is the label's colour and \
                         this reads the wrong pair",
                        preset.name()
                    );
                    (as_design(style.border.color), page)
                }
            };
            let ratio = contrast_ratio(ink, ground);
            assert!(
                ratio >= mark_floor(high),
                "{} {which}: the slash was drawn at {ratio:.2} : 1 against what it is cut out of, \
                 below the mark floor of {} : 1",
                preset.name(),
                mark_floor(high)
            );
            println!(
                "{} {which}: the slash {ratio:.2} : 1 (floor {})",
                preset.name(),
                mark_floor(high)
            );
        }
    }
}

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

/// **Snora's own disabled style is below the floors** — the fact stikk's override exists for
/// (RFC 065 M4 measured 1.48–2.90 : 1), asserted here from the tokens rather than from a picture,
/// so the reason is as cheap to see as the fix.
#[test]
fn snoras_own_disabled_alpha_is_below_the_label_floor() {
    for preset in Preset::every() {
        let tokens = tokens(preset, Overrides::stikk());
        let p = &tokens.palette;
        // What `snora_style::button::disabled_alpha` does: every alpha times 0.45, composited over
        // the surface behind it.
        let faded = snora::design::contrast::composite_over(
            snora::design::Color {
                a: p.accent_text.a * 0.45,
                ..p.accent_text
            },
            snora::design::Color { a: 1.0, ..p.accent },
        );
        let over = snora::design::contrast::composite_over(
            snora::design::Color {
                a: p.accent.a * 0.45,
                ..p.accent
            },
            p.background,
        );
        let ratio = contrast_ratio(faded, over);
        assert!(
            ratio < label_floor(preset.is_high_contrast()),
            "{}: Snora's own disabled label measured {ratio:.2} : 1, which is why stikk overrides \
             it",
            preset.name()
        );
        println!(
            "{}: Snora's own disabled label {ratio:.2} : 1",
            preset.name()
        );
    }
}

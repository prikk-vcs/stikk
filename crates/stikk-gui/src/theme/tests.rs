//! **Rule 3's logic level:** who decides the preset, and what the desktop may not override.
//!
//! `iced_test` can answer nothing the desktop says — its emulator drops `Action::System` with a
//! `TODO` (`emulator.rs:262-265`) and runs no subscription at all, so Snora's own reader never
//! starts headless either — and the rule's H tests therefore go through the program's own message,
//! which is what a real desktop's answer becomes anyway (RFC 070 F4). What a real desktop answers,
//! on each of the three platforms, is RFC 085 §6's measurement and not this level's.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use stikk_gui_design::Preset;
use stikk_state::config::Theme as Configured;

use super::{Choice, Desktop, Source};

/// **With no preference at all, `light_aaa`** — knotra's *"for many older eyes"*.
#[test]
fn nothing_chosen_and_nothing_reported_opens_light_aaa() {
    let choice = Choice::from_config(Configured::System);
    assert_eq!(choice.preset(), Preset::LightAaa);
    // **And the row says so** (RFC 092 decision 4): nothing has been reported, so this is not the
    // desktop's setting -- it is what stikk draws until the desktop answers, if it ever does.
    assert_eq!(choice.source(), Source::DesktopAskedForNeither);
}

/// **The desktop decides when nothing is chosen**, at launch and while the app is open.
#[test]
fn the_desktop_switches_the_preset_when_none_is_chosen() {
    let mut choice = Choice::from_config(Configured::System);
    assert!(choice.desktop_says(Desktop::dark()), "the preset changed");
    assert_eq!(choice.preset(), Preset::DarkAaa);
    assert!(choice.desktop_says(Desktop::light()), "and back again");
    assert_eq!(choice.preset(), Preset::LightAaa);
    // **No preference is not light**: it leaves the fallback in place rather than forcing one.
    let mut none = Choice::from_config(Configured::System);
    assert!(!none.desktop_says(Desktop::no_preference()));
    assert_eq!(none.preset(), Preset::LightAaa);
}

/// **A chosen preset wins, and the desktop never overrides it** (rule 3).
///
/// **This is the one that must fail** if a version lets the desktop through: the assertion is on
/// the preset after the desktop has said the opposite of the configuration, in both directions.
#[test]
fn a_chosen_mode_is_left_alone_however_the_desktop_changes() {
    for (configured, preset) in [
        (Configured::Light, Preset::LightAaa),
        (Configured::Dark, Preset::DarkAaa),
    ] {
        let mut choice = Choice::from_config(configured);
        assert_eq!(choice.preset(), preset);
        assert_eq!(choice.source(), Source::Configured);
        for mode in [Desktop::dark(), Desktop::light(), Desktop::no_preference()] {
            assert!(
                !choice.desktop_says(mode),
                "{configured:?}: the desktop saying {mode:?} changed nothing"
            );
            assert_eq!(
                choice.preset(),
                preset,
                "{configured:?} still draws {preset:?} after the desktop said {mode:?}"
            );
        }
    }
}

/// **The run that fails it**, written as the rule's own counterfactual: a choice whose mode the
/// desktop is allowed to replace draws the other preset, which is what the assertion above forbids.
///
/// Written against the same type rather than a second copy of the logic: `desktop_says` records
/// what the desktop said either way, and `preset` is where the precedence lives — so taking the
/// recorded answer instead of the configured one is exactly the mistake, and it is visible here.
#[test]
fn letting_the_desktop_replace_a_chosen_mode_draws_the_other_preset() {
    let mut choice = Choice::from_config(Configured::Dark);
    let _ = choice.desktop_says(Desktop::light());
    // What the rule's own precedence gives:
    assert_eq!(choice.preset(), Preset::DarkAaa);
    // What a version without the precedence would give, from the same recorded answer:
    assert_eq!(
        Preset::of(false, choice.desktop_reported_dark().unwrap_or(false)),
        Preset::LightAaa,
        "the desktop's own answer was Light, so a version that used it would draw light_aaa \
         against a configuration that says dark"
    );
}

/// **High contrast is the level, and the desktop chooses the mode within it** — which is how all
/// four presets are reachable from a configuration key that has no high-contrast-dark value.
#[test]
fn high_contrast_keeps_its_level_and_follows_the_mode() {
    let mut choice = Choice::from_config(Configured::HighContrast);
    assert_eq!(choice.preset(), Preset::HcLight);
    assert_eq!(choice.source(), Source::ConfiguredLevelOnly);
    assert!(choice.desktop_says(Desktop::dark()));
    assert_eq!(choice.preset(), Preset::HcDark);
    assert!(choice.desktop_says(Desktop::light()));
    assert_eq!(choice.preset(), Preset::HcLight);
}

/// **`plain` is the terminal's, and means nothing in a window** — so it reads as `system` rather
/// than as a surprise for a user who set it for the terminal.
#[test]
fn plain_follows_the_desktop_as_system_does() {
    let mut choice = Choice::from_config(Configured::Plain);
    assert_eq!(choice.source(), Source::DesktopAskedForNeither);
    assert!(choice.desktop_says(Desktop::dark()));
    assert_eq!(choice.preset(), Preset::DarkAaa);
    // Once the desktop has answered, it **is** the desktop's own setting, and the row says that.
    assert_eq!(
        choice.source(),
        Source::Desktop {
            more_contrast: false
        }
    );
}

/// **Every answer the desktop can give, against every configuration** (RFC 085 §5.8): five values
/// of stikk's own `theme` key, three schemes, and both contrast answers — thirty rows, each with
/// the preset it draws and who decided it.
///
/// **The table is the test.** Rule 3's precedence is three sentences of prose, and a reader of the
/// code can check a sentence; only a table can show that every pair of answers lands where the
/// prose says, including the pairs nobody thought about — a desktop that asks for more contrast
/// while the configuration names a level, or one that says nothing about either.
#[test]
fn every_answer_the_desktop_can_give_against_every_configuration() {
    let configured = [
        Configured::System,
        Configured::Plain,
        Configured::Light,
        Configured::Dark,
        Configured::HighContrast,
    ];
    let schemes = [
        ("light", Desktop::light()),
        ("dark", Desktop::dark()),
        ("no preference", Desktop::no_preference()),
    ];
    let mut rows = Vec::new();
    for config in configured {
        for (scheme, desktop) in schemes {
            for more_contrast in [false, true] {
                let desktop = if more_contrast {
                    desktop.with_more_contrast()
                } else {
                    desktop
                };
                let mut choice = Choice::from_config(config);
                let changed = choice.desktop_says(desktop);
                rows.push((
                    config,
                    scheme,
                    more_contrast,
                    choice.preset(),
                    choice.source(),
                    changed,
                ));
            }
        }
    }
    assert_eq!(
        rows.len(),
        30,
        "five configurations, three schemes, two contrasts"
    );
    for (config, scheme, more_contrast, preset, source, changed) in &rows {
        println!(
            "RFC 085 §5 | {config:?} | {scheme} | {} | {} | {source:?} | {} |",
            if *more_contrast {
                "more contrast"
            } else {
                "no more contrast"
            },
            preset.name(),
            if *changed {
                "the preset changed"
            } else {
                "it did not change"
            }
        );
    }
    for (config, scheme, more_contrast, preset, source, _) in rows {
        let dark = scheme == "dark";
        match config {
            // **Nothing chosen**: the desktop decides both halves. `plain` is the terminal's
            // *"no colour of stikk's own"*, which has no meaning in a window that must paint a
            // background, so it reads as `system` here.
            Configured::System | Configured::Plain => {
                assert_eq!(
                    preset,
                    Preset::of(more_contrast, dark),
                    "{config:?} with a {scheme} desktop asking for \
                     {more_contrast} more contrast"
                );
                // **Who decided**, and the fourth answer (RFC 092 decision 4): a desktop that
                // named no scheme and asked for no more contrast decided nothing, so the row
                // cannot call the drawing its setting. A desktop that asked for more contrast
                // and no scheme *did* ask for something, and the row names that.
                let expected = if scheme == "no preference" && !more_contrast {
                    Source::DesktopAskedForNeither
                } else {
                    Source::Desktop { more_contrast }
                };
                assert_eq!(
                    source, expected,
                    "{config:?} with a {scheme} desktop asking for {more_contrast} more contrast"
                );
            }
            // **The mode is chosen and so is the level**: the AAA pair, whatever the desktop says.
            // A desktop asking for more contrast **cannot raise a level the reader named**.
            Configured::Light => {
                assert_eq!(
                    preset,
                    Preset::LightAaa,
                    "{config:?}, {scheme}, {more_contrast}"
                );
                assert_eq!(source, Source::Configured);
            }
            Configured::Dark => {
                assert_eq!(
                    preset,
                    Preset::DarkAaa,
                    "{config:?}, {scheme}, {more_contrast}"
                );
                assert_eq!(source, Source::Configured);
            }
            // **The level is chosen and the desktop decides the mode within it** — which is how
            // both high-contrast presets are reachable from a key that names only one.
            Configured::HighContrast => {
                assert_eq!(
                    preset,
                    Preset::of(true, dark),
                    "{config:?}, {scheme}, {more_contrast}"
                );
                assert_eq!(source, Source::ConfiguredLevelOnly);
            }
        }
    }
}

/// **A desktop that asks for more contrast is answered where the configuration left the level
/// open** (RFC 085 decision 2) — and the answer is withdrawn when the desktop stops asking.
#[test]
fn a_desktop_that_asks_for_more_contrast_raises_the_level_it_was_not_given() {
    let mut choice = Choice::from_config(Configured::System);
    assert_eq!(choice.preset(), Preset::LightAaa);
    assert!(
        choice.desktop_says(Desktop::light().with_more_contrast()),
        "the preset changed"
    );
    assert_eq!(choice.preset(), Preset::HcLight);
    assert_eq!(
        choice.source(),
        Source::Desktop {
            more_contrast: true
        },
        "and the row says the desktop's own request is what chose the level"
    );
    // **The mode moves within the raised level**, because the desktop decides both halves here.
    assert!(choice.desktop_says(Desktop::dark().with_more_contrast()));
    assert_eq!(choice.preset(), Preset::HcDark);
    // **And a reader who turns the setting off gets the AAA pair back**: a desktop that stops
    // asking has asked for nothing, which is not the same as asking for less.
    assert!(choice.desktop_says(Desktop::dark()));
    assert_eq!(choice.preset(), Preset::DarkAaa);
    assert_eq!(
        choice.source(),
        Source::Desktop {
            more_contrast: false
        }
    );
}

/// **The run that fails it**: a version that let the desktop's contrast request through against a
/// configuration that named a level would draw a preset the reader did not ask for.
///
/// Written against the same type, as rule 3's own counterfactual is: `desktop_says` records the
/// request either way, and `preset` is where the precedence lives — so taking the recorded request
/// instead of the configured level is exactly the mistake, and it is visible here.
#[test]
fn letting_the_desktop_raise_a_chosen_level_draws_a_preset_nobody_asked_for() {
    for (configured, chosen) in [
        (Configured::Light, Preset::LightAaa),
        (Configured::Dark, Preset::DarkAaa),
    ] {
        let mut choice = Choice::from_config(configured);
        let _ = choice.desktop_says(Desktop::light().with_more_contrast());
        // What the rule's own precedence gives:
        assert_eq!(choice.preset(), chosen);
        // What a version without it would give, from the same recorded request:
        assert!(choice.desktop_asked_for_more_contrast());
        assert_eq!(
            Preset::of(
                choice.desktop_asked_for_more_contrast(),
                choice.preset().is_dark()
            ),
            Preset::of(true, chosen.is_dark()),
            "{configured:?}: the desktop asked for more contrast, so a version that used it would \
             draw a high-contrast preset against a configuration that named the AAA pair"
        );
    }
}

/// **Snora's own type, converted in one place** — including the value it says may be added.
#[test]
fn what_snora_says_becomes_what_this_app_knows() {
    use snora::system::{SystemAppearance, SystemContrast};
    let of = |appearance| Desktop::of(appearance);
    assert_eq!(
        of(SystemAppearance::default()),
        Desktop::no_preference(),
        "a desktop that says nothing asks for nothing"
    );
    assert_eq!(
        of(SystemAppearance::default().with_scheme(snora::design::Scheme::Dark)),
        Desktop::dark()
    );
    assert_eq!(
        of(SystemAppearance::default().with_scheme(snora::design::Scheme::Light)),
        Desktop::light()
    );
    assert_eq!(
        of(SystemAppearance::default()
            .with_scheme(snora::design::Scheme::Light)
            .with_contrast(SystemContrast::More)),
        Desktop::light().with_more_contrast()
    );
    assert_eq!(
        of(SystemAppearance::default().with_contrast(SystemContrast::NoPreference)),
        Desktop::no_preference(),
        "and no preference about contrast is no request"
    );
}

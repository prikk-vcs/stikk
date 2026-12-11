//! **Rules 6 and 7:** the keys are the catalog's, an input method's own key is no action, and focus
//! settles after every update.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use iced::keyboard::{Modifiers, key::Named};
use stikk_app::Intent;
use stikk_core::{Key, actions};
use stikk_gui_design::Preset;

use super::dispatch;
use crate::harness::{self, Screen, character, named};

/// **Rule 6: `Named(Process)` is no action.**
///
/// RFC 065's W3 measured Windows sending `Process` keys while an input method composes. Taken as a
/// letter it would act, which is how a Japanese user would find a card opening under their
/// composition.
#[test]
fn an_input_methods_own_key_is_no_action() {
    for text_focus in [false, true] {
        assert_eq!(
            dispatch(&named(Named::Process), Modifiers::empty(), text_focus),
            Intent::None,
            "a Process key with text_focus {text_focus}"
        );
    }
}

/// **A `Process` key changes no state**, through the whole app and not only the table.
#[test]
fn a_process_key_changes_no_state() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = Screen::open(harness::on_orientation(), &settings, size);
    screen.window_says(size, 1.0);
    let before = screen.stikk().state_line();
    screen.key(named(Named::Process));
    assert_eq!(screen.stikk().state_line(), before);
}

/// **Rule 7: the desktop app binds exactly the terminal's keys, from the catalog.**
///
/// Every key the catalog binds resolves to that key's own action, and the aliases are the ones
/// `stikk_core::Key` itself documents.
#[test]
fn every_key_the_catalog_binds_runs_its_own_action() {
    let run = |key: Key| actions::by_key(key).map(Intent::Run);
    let cases: Vec<(iced::keyboard::Key, Option<Intent>)> = vec![
        (named(Named::Enter), run(Key::Enter)),
        (named(Named::Escape), run(Key::Back)),
        (character("q"), run(Key::Back)),
        (character("Q"), run(Key::Back)),
        (named(Named::ArrowRight), run(Key::Right)),
        (named(Named::Space), run(Key::Space)),
        (character("?"), run(Key::Help)),
        (character(":"), run(Key::Palette)),
    ];
    for (pressed, expected) in cases {
        let Some(expected) = expected else { continue };
        assert_eq!(
            dispatch(&pressed, Modifiers::empty(), false),
            expected,
            "{pressed:?}"
        );
    }
    // The two halves of `app.move`, and the gentler half of `app.back`.
    assert_eq!(
        dispatch(&named(Named::ArrowUp), Modifiers::empty(), false),
        Intent::Up
    );
    assert_eq!(
        dispatch(&character("k"), Modifiers::empty(), false),
        Intent::Up
    );
    assert_eq!(
        dispatch(&character("J"), Modifiers::empty(), false),
        Intent::Down
    );
    assert_eq!(
        dispatch(&named(Named::ArrowLeft), Modifiers::empty(), false),
        Intent::BackWithoutQuit,
        "the left arrow goes back and never quits"
    );
}

/// **Every letter the catalog binds is folded**, so Caps Lock on is the same keyboard.
#[test]
fn a_letter_means_one_action_in_either_case() {
    for action in actions::all() {
        let Some(letter) = action.key.and_then(Key::letter) else {
            continue;
        };
        let lower: String = letter.to_lowercase().collect();
        let upper: String = letter.to_uppercase().collect();
        assert_eq!(
            dispatch(&character(&lower), Modifiers::empty(), false),
            dispatch(&character(&upper), Modifiers::empty(), false),
            "{letter:?} means one action in either case"
        );
    }
}

/// **Ctrl-C always quits**, whatever is open — the terminal's own first line.
#[test]
fn control_c_quits() {
    assert_eq!(
        dispatch(&character("c"), Modifiers::CTRL, false),
        Intent::Quit
    );
    assert_eq!(
        dispatch(&character("c"), Modifiers::CTRL, true),
        Intent::Quit,
        "even with a text field focused"
    );
}

/// **Rule 6: a letter never acts while a text field has focus.**
///
/// There is no text field in the app until Handoff C, so the only source of `text_focus` today is
/// the program's own `wants_text_input`; the table is already shaped for the second.
#[test]
fn a_letter_never_acts_while_a_text_field_has_focus() {
    for letter in ["c", "h", "q", "?", ":", "j", "k"] {
        let with = dispatch(&character(letter), Modifiers::empty(), true);
        assert_eq!(with, Intent::None, "{letter:?} acts nothing in a field");
    }
    // The keys a field does not take still reach the program.
    assert_eq!(
        dispatch(&named(Named::Backspace), Modifiers::empty(), true),
        Intent::Backspace
    );
    assert_eq!(
        dispatch(&named(Named::Escape), Modifiers::empty(), true),
        actions::by_key(Key::Back).map(Intent::Run).unwrap()
    );
}

/// **Rule 6, H: every catalog action Orientation and History offer is reachable by its key.**
#[test]
fn every_action_offered_here_is_reachable_by_its_key() {
    for fixture in [
        harness::on_orientation as fn() -> stikk_app::App,
        harness::on_history as fn() -> stikk_app::App,
    ] {
        let settings = harness::drawing(Preset::LightAaa);
        let size = harness::logical(harness::WINDOW, 1.0);
        let screen = Screen::open(fixture(), &settings, size);
        for action in screen.stikk().keys_here() {
            let Some(key) = action.key else { continue };
            // **Snora's zone key is listed and never routed** (Handoff D §2): `F6` is answered by
            // `snora::keyboard::cycle_zones` before this function is asked, and the catalog entry
            // exists so a sheet can teach it. **Nothing here may turn a key event into it**, which
            // is what this arm asserts by checking the one key it names reaches no intent.
            if key == Key::Zone {
                let pressed = named(Named::F6);
                assert_eq!(
                    dispatch(&pressed, Modifiers::empty(), false),
                    Intent::None,
                    "F6 is Snora's, and stikk adds no key model beside it"
                );
                assert_eq!(super::zoom(&pressed, Modifiers::CTRL), None);
                continue;
            }
            // **The window's own keys reach the window, not the program** (rule 5, §2): a zoom is
            // nothing `stikk_app` can be asked for, so what must answer them is `keys::zoom`.
            if let Key::Zoom(wanted) = key {
                for pressed in [
                    character(match wanted {
                        stikk_core::ZoomKey::In => "+",
                        stikk_core::ZoomKey::Out => "-",
                        stikk_core::ZoomKey::Reset => "0",
                    }),
                    // The second key `Ctrl+=` is `In`'s, and nothing else answers it.
                    character(match wanted {
                        stikk_core::ZoomKey::In => "=",
                        stikk_core::ZoomKey::Out => "_",
                        stikk_core::ZoomKey::Reset => "0",
                    }),
                ] {
                    assert_eq!(
                        super::zoom(&pressed, Modifiers::CTRL),
                        Some(wanted),
                        "{:?} is offered here and Ctrl+{pressed:?} reaches nothing",
                        action.name
                    );
                    assert_eq!(
                        super::zoom(&pressed, Modifiers::empty()),
                        None,
                        "without Ctrl it is not a zoom key"
                    );
                    // **And it never becomes an intent of the program's**, which is the half of
                    // this that matters: `dispatch` answering `Intent::None` is what keeps a zoom
                    // key out of `App`, where there is nothing for it to do.
                    assert_eq!(dispatch(&pressed, Modifiers::CTRL, false), Intent::None);
                }
                continue;
            }
            let pressed = match key {
                Key::Letter(c) => character(&c.to_string()),
                Key::Enter => named(Named::Enter),
                Key::Right => named(Named::ArrowRight),
                Key::Back => named(Named::Escape),
                Key::Move => named(Named::ArrowDown),
                // **The two keys of RFC 082 Handoff B §2**, each by the half of it a reader
                // reaches for: the assertion below is that the key reaches *an* intent, and
                // `the_four_keys_of_a_long_text_reach_the_program` holds all four to their own.
                Key::Page => named(Named::PageDown),
                Key::Ends => named(Named::End),
                Key::Help => character("?"),
                Key::Palette => character(":"),
                Key::Space => named(Named::Space),
                Key::Zoom(_) | Key::Zone => unreachable!("answered above"),
            };
            let intent = dispatch(&pressed, Modifiers::empty(), false);
            assert_ne!(
                intent,
                Intent::None,
                "{:?} is offered here and {pressed:?} reaches nothing",
                action.name
            );
        }
    }
}

/// **Rule 6: focus settles after every update** — a card takes focus on its own entry, and gives
/// it back where it was when it closes.
///
/// **knotra never proved this.** The assertion is on the app's own focus target, which is the one
/// thing both the headless level and the real window agree about; the ring itself is the R pass's.
#[test]
fn focus_returns_where_it_was_when_a_card_closes() {
    for fixture in [
        harness::on_orientation as fn() -> stikk_app::App,
        harness::on_history as fn() -> stikk_app::App,
    ] {
        let settings = harness::drawing(Preset::LightAaa);
        let size = harness::logical(harness::WINDOW, 1.0);
        let mut screen = Screen::open(fixture(), &settings, size);
        screen.window_says(size, 1.0);
        let before = screen.stikk().focus();
        assert_eq!(before, None, "no control has focus on a reading screen");

        screen.press(stikk_core::Key::Help);
        assert!(
            screen.stikk().app().top_overlay().is_some(),
            "the Glossary opened"
        );
        assert_eq!(
            screen.stikk().focus(),
            Some(crate::CARD_EXIT),
            "the card's focus is on its own way out, which is never a control that starts a change"
        );

        screen.key(named(Named::Escape));
        assert!(
            screen.stikk().app().top_overlay().is_none(),
            "the Glossary closed"
        );
        assert_eq!(
            screen.stikk().focus(),
            before,
            "focus is where it was before the card opened"
        );
    }
}

/// **The run that fails it:** without the settle step, focus stays on a control that is no longer
/// drawn.
///
/// The step is one function, so the counterfactual is that function not being called — which is
/// what this asserts, against the same state the test above walks.
#[test]
fn without_the_settle_step_focus_stays_on_a_closed_cards_control() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = Screen::open(harness::on_orientation(), &settings, size);
    screen.window_says(size, 1.0);
    screen.press(stikk_core::Key::Help);
    assert_eq!(screen.stikk().focus(), Some(crate::CARD_EXIT));

    // Close the card **without** the update step that settles focus: the program's own close,
    // reached directly, which is what an open or close site touching focus itself would look like.
    screen.stikk_mut().close_card_without_settling_for_test();
    assert!(screen.stikk().app().top_overlay().is_none());
    assert_eq!(
        screen.stikk().focus(),
        Some(crate::CARD_EXIT),
        "with no settle step, focus is still on the control the closed card drew — which is the \
         defect the step exists to prevent"
    );
}

/// **Rule 6: a key held down moves, and does nothing else** — found in the real window.
///
/// RFC 070 Handoff B §5.1's first run sent one `Enter` and the keyboard repeated it **thirty-five
/// times**, which walked the app out of the action list, into History, into Block detail and into
/// Patch detail before the session was stopped. Handoff A ignored the repeat flag altogether, and
/// its 50 ms beat happened to hide this; with the beat gone (§1.3) the repeats reach the app.
#[test]
fn a_key_held_down_moves_and_does_nothing_else() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = Screen::open(harness::on_history(), &settings, size);
    screen.window_says(size, 1.0);
    assert_eq!(cursor_of(&screen), Some(0));

    // **Moving repeats**: a reader holding `↓` in a long list means *keep going*. This fixture's
    // History has two rows, so one move is all there is to make — and the second ask below is the
    // program's own clamp answering, not the repeat being refused.
    screen.key_held(named(Named::ArrowDown));
    assert_eq!(cursor_of(&screen), Some(1), "a held arrow moves");
    screen.key_held(named(Named::ArrowDown));
    assert_eq!(
        cursor_of(&screen),
        Some(1),
        "and the program clamps at the last row"
    );
    screen.key_held(named(Named::ArrowUp));
    assert_eq!(cursor_of(&screen), Some(0), "a held arrow moves back, too");

    // **Opening does not.** One `Enter` opens the row's action list; holding it must not then run
    // the list's first entry, open the next screen, and so on.
    screen.key(named(Named::Enter));
    let opened = screen
        .stikk()
        .app()
        .top_overlay()
        .map(|overlay| overlay.title().trim().to_string());
    assert_eq!(opened.as_deref(), Some("What can be done here"));
    for _ in 0..20 {
        screen.key_held(named(Named::Enter));
    }
    assert_eq!(
        screen
            .stikk()
            .app()
            .top_overlay()
            .map(|overlay| overlay.title().trim().to_string())
            .as_deref(),
        Some("What can be done here"),
        "twenty repeats of a held Enter left the app exactly where one press put it"
    );

    // And the same for going back: holding `Esc` does not unwind the stack.
    screen.key(named(Named::Escape));
    assert!(screen.stikk().app().top_overlay().is_none());
    let before = screen.stikk().state_line();
    for _ in 0..20 {
        screen.key_held(named(Named::Escape));
    }
    assert_eq!(
        screen.stikk().state_line(),
        before,
        "twenty repeats of a held Esc changed nothing"
    );

    // **And a held zoom key does not walk the range**: four steps is a choice, not a slider.
    screen.key_with(harness::character("+"), Modifiers::CTRL);
    assert_eq!(screen.stikk().zoom().percent(), 115);
    for _ in 0..10 {
        let _ = screen.stikk_mut().update(crate::Message::Key(
            harness::character("+"),
            Modifiers::CTRL,
            true,
        ));
    }
    assert_eq!(
        screen.stikk().zoom().percent(),
        115,
        "ten repeats of a held Ctrl+ left the zoom on the step one press chose"
    );
}

/// The History cursor, for the repeat test.
fn cursor_of(screen: &Screen) -> Option<usize> {
    match screen.stikk().app().focus() {
        stikk_app::Focus::History(_, cursor) => Some(cursor),
        _ => None,
    }
}

/// **The four keys of a long text, and the two a field keeps** (RFC 082 Handoff B §3).
///
/// Outside a text field all four resolve. **With a field focused, `Home` and `End` are the
/// field's** — in this window a real `text_input`, which moves its own caret to either end from
/// the same key event, through the widget. An intent here as well would scroll the card *and* move
/// the caret on one press. **The page keys still scroll the card**: a typed confirmation is read
/// before it is typed into, and its text can be taller than the card.
///
/// **The run that fails it:** the text branch answering `Home` with `Intent::Edge`. Every other
/// test here passes, and a reader typing a repository's name finds the card jumping to its start
/// under their hand.
#[test]
fn the_four_keys_of_a_long_text_and_the_two_a_field_keeps() {
    use stikk_app::Direction;
    for (key, wanted) in [
        (Named::PageUp, Intent::Page(Direction::Up)),
        (Named::PageDown, Intent::Page(Direction::Down)),
        (Named::Home, Intent::Edge(Direction::Up)),
        (Named::End, Intent::Edge(Direction::Down)),
    ] {
        assert_eq!(
            dispatch(&named(key), Modifiers::empty(), false),
            wanted,
            "{key:?} with no field focused"
        );
    }
    for (key, wanted) in [
        (Named::PageUp, Intent::Page(Direction::Up)),
        (Named::PageDown, Intent::Page(Direction::Down)),
        (Named::Home, Intent::None),
        (Named::End, Intent::None),
    ] {
        assert_eq!(
            dispatch(&named(key), Modifiers::empty(), true),
            wanted,
            "{key:?} with a field focused"
        );
    }
}

/// **Holding a page key moves on; holding `End` does not mean the end twice** (§3, rule 6).
///
/// A key held down repeats, and `keys::repeats` says which intents that is allowed to mean. A
/// reader holding `Page Down` means *keep going*, the same sentence as holding `↓`. `End` is one
/// place, reached once.
///
/// **Why it matters that `End` does not repeat:** RFC 070 Handoff B §5.1 measured one `Enter` from
/// a session script arriving as thirty-six presses. A repeat of `End` cannot move a card already
/// at its end, but it would fill the state log with a line per repeat and hide what the reader
/// actually did.
#[test]
fn a_held_page_key_moves_on_and_a_held_end_key_does_not_repeat() {
    use stikk_app::Direction;
    assert!(super::repeats(&Intent::Page(Direction::Down)));
    assert!(super::repeats(&Intent::Page(Direction::Up)));
    assert!(!super::repeats(&Intent::Edge(Direction::Down)));
    assert!(!super::repeats(&Intent::Edge(Direction::Up)));
}

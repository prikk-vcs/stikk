//! **Dispatch's own tests: the catalog's keys, and Caps Lock** (RFC 061 decision 2).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use stikk_core::actions;

use super::*;

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

/// What a key runs, by catalog id — the only way these tests name an action (RFC 061 trap 1).
fn id(code: KeyCode) -> Option<&'static str> {
    match dispatch(key(code), false) {
        Intent::Run(action) => Some(action.id),
        _ => None,
    }
}

#[test]
fn back_is_esc_and_q() {
    for code in [KeyCode::Char('q'), KeyCode::Esc] {
        assert_eq!(id(code), Some("app.back"), "{code:?}");
    }
}

/// **The left arrow goes back and never quits** (RFC 061 review v1 C2): it is the same action, by the
/// one of its three keys that stops at the root.
#[test]
fn the_left_arrow_is_backs_gentler_half() {
    assert_eq!(dispatch(key(KeyCode::Left), false), Intent::BackWithoutQuit);
    // And the catalog still binds all three to one action, which is what the Glossary teaches.
    let back = actions::by_key(Key::Back).expect("back is bound");
    assert_eq!(back.id, "app.back");
    assert_eq!(back.key.expect("a key").tokens(), ["\u{2190}", "Esc", "q"]);
}

#[test]
fn enter_asks_what_can_be_done_and_the_right_arrow_opens_the_row() {
    assert_eq!(id(KeyCode::Enter), Some("row.actions"));
    assert_eq!(id(KeyCode::Right), Some("row.open"));
}

#[test]
fn ctrl_c_always_quits_even_in_text_entry() {
    let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    assert_eq!(dispatch(ctrl_c, false), Intent::Quit);
    assert_eq!(dispatch(ctrl_c, true), Intent::Quit);
}

#[test]
fn the_arrows_and_their_letters_move() {
    assert_eq!(dispatch(key(KeyCode::Up), false), Intent::Up);
    assert_eq!(dispatch(key(KeyCode::Char('k')), false), Intent::Up);
    assert_eq!(dispatch(key(KeyCode::Down), false), Intent::Down);
    assert_eq!(dispatch(key(KeyCode::Char('j')), false), Intent::Down);
    // The catalog lists them as one key, which is what the key line shows.
    assert!(actions::by_id("app.move").is_some_and(|m| m.key == Some(Key::Move)));
}

/// **Every key the catalog binds is one dispatch resolves, and to that same action** (RFC 061 §1's
/// test: no phantom `g o`).
#[test]
fn every_key_the_catalog_binds_is_dispatched() {
    for action in actions::all() {
        let Some(key) = action.key else { continue };
        let codes: Vec<KeyCode> = match key {
            Key::Letter(c) => vec![KeyCode::Char(c), KeyCode::Char(c.to_ascii_uppercase())],
            Key::Enter => vec![KeyCode::Enter],
            Key::Right => vec![KeyCode::Right],
            // **The left arrow is `the_left_arrow_is_backs_gentler_half`'s**: the same action, by a
            // key that must not quit at the root, so dispatch answers it with its own intent.
            Key::Back => vec![KeyCode::Esc, KeyCode::Char('q')],
            // `app.move` is the one entry dispatch answers with its own halves, because up and down
            // are two intents under one key.
            Key::Move => {
                for code in [KeyCode::Up, KeyCode::Char('k')] {
                    assert_eq!(dispatch(key2(code), false), Intent::Up);
                }
                for code in [KeyCode::Down, KeyCode::Char('j')] {
                    assert_eq!(dispatch(key2(code), false), Intent::Down);
                }
                continue;
            }
            // **The two keys of RFC 082 Handoff B §2**, each answered with its own two intents,
            // for `Key::Move`'s reason: one entry, two directions, and the program is told which.
            Key::Page => {
                assert_eq!(
                    dispatch(key2(KeyCode::PageUp), false),
                    Intent::Page(stikk_app::Direction::Up)
                );
                assert_eq!(
                    dispatch(key2(KeyCode::PageDown), false),
                    Intent::Page(stikk_app::Direction::Down)
                );
                continue;
            }
            Key::Ends => {
                assert_eq!(
                    dispatch(key2(KeyCode::Home), false),
                    Intent::Edge(stikk_app::Direction::Up)
                );
                assert_eq!(
                    dispatch(key2(KeyCode::End), false),
                    Intent::Edge(stikk_app::Direction::Down)
                );
                continue;
            }
            Key::Help => vec![KeyCode::Char('?')],
            Key::Palette => vec![KeyCode::Char(':')],
            Key::Space => vec![KeyCode::Char(' ')],
            // **The terminal's catalog binds no zoom key** (RFC 070 Handoff B §2): the three are
            // `actions::desktops_own`, which `all()` does not list, so this arm cannot be reached
            // — and if a release ever moved one into the shared table, this is where it would say
            // so rather than a terminal quietly binding a key it has nothing to do with.
            // **The same for Snora's zone key** (RFC 070 Handoff D §2): `F6` is the window's
            // desktop convention, listed in `desktops_own` so a sheet can teach it, and the
            // terminal has no zones to move between.
            Key::Zone => {
                unreachable!("the terminal's catalog listed F6, which belongs to the window")
            }
            Key::Zoom(which) => unreachable!(
                "the terminal's catalog listed a zoom key ({which:?}), which belongs to the window"
            ),
        };
        for code in codes {
            assert_eq!(id(code), Some(action.id), "{:?} -> {}", code, action.id);
        }
    }
}

/// `key`, under another name, for use inside a match arm.
fn key2(code: KeyCode) -> KeyEvent {
    key(code)
}

/// **Caps Lock is the same keyboard** (RFC 061 decision 2, F1): for *every* letter, upper and lower
/// case resolve to one action — so no capital can reach a card its lower case would not.
#[test]
fn caps_lock_changes_nothing_for_any_letter() {
    for c in 'a'..='z' {
        let lower = dispatch(key(KeyCode::Char(c)), false);
        let upper = dispatch(key(KeyCode::Char(c.to_ascii_uppercase())), false);
        assert_eq!(lower, upper, "{c:?} and its capital differ");
    }
    // And the nine pairs F1 named are each one action now.
    for c in ['q', 's', 'u', 'a', 'i', 'm', 'v', 'r', 't'] {
        assert_eq!(
            id(KeyCode::Char(c)),
            id(KeyCode::Char(c.to_ascii_uppercase())),
            "{c:?}"
        );
    }
}

/// **Decision 2's table, exactly** — read off the catalog, so the table and the code cannot drift.
#[test]
fn decision_2s_table_is_what_dispatch_does() {
    let table = [
        ('b', "ref.pick"),
        ('w', "view.changes"),
        ('p', "view.queue"),
        ('v', "view.verify"),
        ('t', "view.trust"),
        ('o', "bundle.open"),
        ('c', "op.commit"),
        ('s', "op.seal"),
        ('r', "view.refresh"),
        ('d', "op.compare"),
        ('m', "block.mark"),
        ('f', "view.raw"),
        ('u', "changes.untracked"),
    ];
    for (letter, expected) in table {
        assert_eq!(id(KeyCode::Char(letter)), Some(expected), "{letter:?}");
    }
    assert_eq!(id(KeyCode::Char('?')), Some("view.glossary"));
    assert_eq!(id(KeyCode::Char(':')), Some("view.palette"));
    assert_eq!(id(KeyCode::Char(' ')), Some("seal.consent"));
    // **The letters the fourteen gave up are free** (decision 2): nothing answers them.
    for letter in ['n', 'x', 'e', 'g', 'h', 'l', 'y', 'z'] {
        assert_eq!(id(KeyCode::Char(letter)), None, "{letter:?} is bound");
    }
}

/// **The fourteen that lost their letter are still reachable**, by name, in the palette.
#[test]
fn the_fourteen_moved_actions_are_in_the_palette() {
    let moved = [
        "ref.switch",
        "ref.merge-plan",
        "ref.close",
        "ref.branch",
        "ref.tag",
        "bundle.import",
        "ref.export",
        "trust.adopt",
        "trust.remove",
        "block.undo",
        "file.save",
        "file.save-all",
        "session.refusals",
        "view.operations",
    ];
    assert_eq!(moved.len(), 14);
    let palette: Vec<&str> = actions::matching("")
        .into_iter()
        .map(|action| action.id)
        .collect();
    for id in moved {
        assert!(palette.contains(&id), "{id} is not in the palette");
        // And it has no key of its own any more.
        assert!(
            actions::by_id(id).expect(id).key.is_none(),
            "{id} still has a key"
        );
    }
}

#[test]
fn text_entry_routes_printables_to_input() {
    // With a text-entry overlay open, letters that are keys elsewhere type into the filter.
    assert_eq!(dispatch(key(KeyCode::Char('b')), true), Intent::Input('b'));
    assert_eq!(dispatch(key(KeyCode::Char('r')), true), Intent::Input('r'));
    assert_eq!(dispatch(key(KeyCode::Char('?')), true), Intent::Input('?'));
    assert_eq!(dispatch(key(KeyCode::Backspace), true), Intent::Backspace);
    // Esc/Enter/arrows still steer the overlay.
    assert!(matches!(dispatch(key(KeyCode::Esc), true), Intent::Run(a) if a.id == "app.back"));
    assert!(matches!(dispatch(key(KeyCode::Enter), true), Intent::Run(a) if a.id == "row.actions"));
    assert_eq!(dispatch(key(KeyCode::Up), true), Intent::Up);
    // `←` and `→` do nothing in a prompt, as before RFC 061.
    assert_eq!(dispatch(key(KeyCode::Left), true), Intent::None);
    assert_eq!(dispatch(key(KeyCode::Right), true), Intent::None);
}

/// **A typed key id still tells `A` from `a`** (RFC 061 trap 2): the fold is for keys only, and a
/// prompt takes every character as typed.
#[test]
fn a_prompt_takes_every_character_as_typed() {
    for c in ['Q', 'S', 'x', 'A', 'a', 'U', ' '] {
        assert_eq!(
            dispatch(key(KeyCode::Char(c)), true),
            Intent::Input(c),
            "{c:?}"
        );
    }
    // The whole of a key id, as `prikk key status` prints one.
    let typed: String = "SSH-ED25519-AbC"
        .chars()
        .map(|c| match dispatch(key(KeyCode::Char(c)), true) {
            Intent::Input(c) => c,
            other => panic!("{c:?} became {other:?}"),
        })
        .collect();
    assert_eq!(typed, "SSH-ED25519-AbC");
}

#[test]
fn unbound_key_is_none() {
    assert_eq!(dispatch(key(KeyCode::Char('z')), false), Intent::None);
    assert_eq!(dispatch(key(KeyCode::F(5)), false), Intent::None);
}

/// **The four keys of a long text reach the program, and a prompt keeps its own two** (RFC 082
/// Handoff B §3).
///
/// Outside a prompt all four resolve; inside one, `Page Up` and `Page Down` still scroll the card
/// — a typed confirmation is read before it is typed into — and **`Home` and `End` belong to the
/// field**. A terminal prompt appends and backspaces and has no caret inside the typed text to
/// move, as `←` and `→` have had none since RFC 061, so they reach the field and it does nothing
/// with them. This handoff teaches a prompt no new editing keys; what it must not do is scroll the
/// card out from under a reader who meant their own text.
///
/// **The run that fails it:** `Home` and `End` answered with `Intent::Edge` in the text branch
/// too. The assertion below is the one thing that separates a key belonging to the field from a
/// key belonging to the card.
#[test]
fn the_four_keys_of_a_long_text_reach_the_program() {
    use stikk_app::Direction;
    for (code, wanted) in [
        (KeyCode::PageUp, Intent::Page(Direction::Up)),
        (KeyCode::PageDown, Intent::Page(Direction::Down)),
        (KeyCode::Home, Intent::Edge(Direction::Up)),
        (KeyCode::End, Intent::Edge(Direction::Down)),
    ] {
        assert_eq!(
            dispatch(key(code), false),
            wanted,
            "{code:?} outside a prompt"
        );
    }
    for (code, wanted) in [
        (KeyCode::PageUp, Intent::Page(Direction::Up)),
        (KeyCode::PageDown, Intent::Page(Direction::Down)),
        (KeyCode::Home, Intent::None),
        (KeyCode::End, Intent::None),
    ] {
        assert_eq!(dispatch(key(code), true), wanted, "{code:?} in a prompt");
    }
}

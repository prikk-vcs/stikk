//! **Key dispatch, from the catalog** (design `TU-05`; RFC 061 decision 2).
//!
//! There is no list of bindings here. A key event resolves to one of RFC 061's [`Key`]s, that key's
//! action comes from [`stikk_core::actions`], and [`stikk_app::App::run_action`] says what it does.
//! So a key exists only where the catalog binds it — which is how the phantom `g o` the palette used
//! to print became impossible (RFC 061 F2).
//!
//! # One letter, one action, in either case
//!
//! Outside a text prompt a letter is folded to lower case before the catalog is asked, so Caps Lock
//! on is the same keyboard (RFC 061 decision 2). Nine letters used to mean one thing in lower case
//! and another in upper (F1); now each means one.
//!
//! # The one documented exception to being context-free
//!
//! When a **text-entry** overlay is open (the palette's filter, a commit message, a ref name, a
//! path), printable keys become [`Intent::Input`] and Backspace [`Intent::Backspace`] — **every
//! character as typed, upper case included** (RFC 061 trap 2: a typed key id must still tell `A`
//! from `a`). The run loop passes [`stikk_app::App::wants_text_input`].

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use stikk_core::{Key, actions};

use crate::shell::Drawn;
use stikk_app::{App, Effect, Intent};

/// **A key that still quits while the "window too small" notice is up** (RFC 073 decision 1), and
/// the name the notice gives it.
///
/// **One list, read twice:** [`handle_key`] decides a key press by it, and the notice's own sentence
/// is built from it ([`quits_behind_the_notice_said`]). That is what decision 3 asks for — the keys
/// in the sentence come from the function that decides them — so the notice can neither name a key
/// that does nothing nor stay silent about one that works.
struct QuitsAnyway {
    /// How the notice names it.
    said: &'static str,
    /// Whether this key press is it.
    is: fn(KeyEvent) -> bool,
    /// **Whether it still quits with a text field open** (Q1, answered B). `q` there is a letter
    /// like any other, and a letter typed into a field is never a command — so `q` does nothing
    /// and the field keeps what was typed. Ctrl-C quits everywhere, as it always has.
    even_in_a_text_field: bool,
}

/// See [`QuitsAnyway`]. **In the order the notice names them.**
const QUITS_BEHIND_THE_NOTICE: [QuitsAnyway; 2] = [
    QuitsAnyway {
        // **No backticks.** The RFC writes the sentence in markdown, where `q` is how prose
        // names a key; what the notice draws is plain text, and stikk names keys there the way
        // `stikk_core::Key::label` does -- "<-, Esc or q", no fencing. A fenced letter in a
        // shipped string is also what RFC 061 decision 2's guard reads as a key bound as a
        // letter, which `q` is not: it is one of `Key::Back`'s three tokens.
        said: "q",
        is: is_q,
        even_in_a_text_field: false,
    },
    QuitsAnyway {
        said: "Ctrl-C",
        is: is_ctrl_c,
        even_in_a_text_field: true,
    },
];

/// `q` or `Q`, and not Ctrl-Q: the letter, folded as every other letter is (RFC 061 decision 2).
fn is_q(key: KeyEvent) -> bool {
    matches!(key.code, KeyCode::Char('q' | 'Q')) && !key.modifiers.contains(KeyModifiers::CONTROL)
}

/// Ctrl-C, which quits whatever is open — the same test [`dispatch`] makes.
fn is_ctrl_c(key: KeyEvent) -> bool {
    key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL)
}

/// **The keys the notice may name, in order**, for the state the reader is in.
pub(crate) fn quits_behind_the_notice_said(text_entry: bool) -> Vec<&'static str> {
    QUITS_BEHIND_THE_NOTICE
        .iter()
        .filter(|quit| quit.even_in_a_text_field || !text_entry)
        .map(|quit| quit.said)
        .collect()
}

/// **Behind the notice, a key does nothing unless it quits** (RFC 073 decision 1).
///
/// The program is not called for anything else: `c` cannot open the commit flow, `Enter` cannot open
/// a screen, `j` cannot move a selection. So when the window grows back, stikk is where the reader
/// left it.
fn behind_the_notice(key: KeyEvent, text_entry: bool) -> Intent {
    if QUITS_BEHIND_THE_NOTICE
        .iter()
        .any(|quit| (quit.is)(key) && (quit.even_in_a_text_field || !text_entry))
    {
        Intent::Quit
    } else {
        Intent::None
    }
}

/// The catalog action a [`Key`] runs, or [`Intent::None`] when the catalog binds that key to nothing.
fn run(key: Key) -> Intent {
    actions::by_key(key).map_or(Intent::None, Intent::Run)
}

/// Resolve a key press into an [`Intent`]. `text_entry` is true when a text-entry overlay is open,
/// routing printable keys to it.
///
/// **This function translates key events into [`Key`]s and nothing else.** Which action a key runs is
/// the catalog's to say (RFC 061 trap 1). The aliases are the ones [`Key`] itself documents: `←`,
/// `Esc` and `q` are [`Key::Back`]; `↑` `↓` and `k` `j` are [`Key::Move`].
#[must_use]
pub fn dispatch(key: KeyEvent, text_entry: bool) -> Intent {
    // Ctrl-C always quits, whatever is open.
    if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
        return Intent::Quit;
    }
    if text_entry {
        return match key.code {
            KeyCode::Esc => run(Key::Back),
            KeyCode::Enter => run(Key::Enter),
            KeyCode::Up => Intent::Up,
            KeyCode::Down => Intent::Down,
            KeyCode::Backspace => Intent::Backspace,
            // **A page key still scrolls the card the field sits on** (RFC 082 Handoff B §3): a
            // typed confirmation is read before it is typed into, and its text can be longer than
            // the card.
            KeyCode::PageUp => Intent::Page(stikk_app::Direction::Up),
            KeyCode::PageDown => Intent::Page(stikk_app::Direction::Down),
            // **Home and End belong to the field**, not to the card (§3). A prompt here appends
            // and backspaces and has no cursor inside the typed text to move, as `←` and `→`
            // have had none since RFC 061 — so they reach the field and it does nothing with
            // them. **This handoff teaches a prompt no new editing keys**; what it must not do is
            // let `End` scroll the card out from under a reader who meant their own text.
            KeyCode::Home | KeyCode::End => Intent::None,
            // **As typed**: the fold is for keys, never for text.
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => Intent::Input(c),
            // `←` and `→` do nothing in a prompt, as before RFC 061: there is no cursor inside the
            // typed text to move (it appends and backspaces), so they would have nowhere to go.
            _ => Intent::None,
        };
    }
    match key.code {
        // **The left arrow goes back and never quits** (RFC 061 review v1 C2): one action, and the
        // one of its three keys that must not end the session at the root.
        KeyCode::Left => Intent::BackWithoutQuit,
        KeyCode::Esc => run(Key::Back),
        KeyCode::Enter => run(Key::Enter),
        KeyCode::Right => run(Key::Right),
        // **Folded like every other letter** (decision 2): `K` moves up, and `Q` goes back.
        KeyCode::Up | KeyCode::Char('k' | 'K') => Intent::Up,
        KeyCode::Down | KeyCode::Char('j' | 'J') => Intent::Down,
        // **Through a long text, in one press** (RFC 082 Handoff B §3): `app.page` and `app.ends`,
        // which the catalog binds and the program answers only where there is text to scroll.
        KeyCode::PageUp => Intent::Page(stikk_app::Direction::Up),
        KeyCode::PageDown => Intent::Page(stikk_app::Direction::Down),
        KeyCode::Home => Intent::Edge(stikk_app::Direction::Up),
        KeyCode::End => Intent::Edge(stikk_app::Direction::Down),
        KeyCode::Char('?') => run(Key::Help),
        KeyCode::Char(':') => run(Key::Palette),
        KeyCode::Char(' ') => run(Key::Space),
        // **The catalog decides the rest**, folded (decision 2). `q` is `Key::Back`'s letter, so it
        // is asked for as that and not as a letter of its own.
        KeyCode::Char('q' | 'Q') => run(Key::Back),
        KeyCode::Char(c) => actions::by_letter(c).map_or(Intent::None, Intent::Run),
        _ => Intent::None,
    }
}

/// **What a key press does** -- the one function from a crossterm `KeyEvent` to the program (RFC 067
/// decision 1).
///
/// A free function, and not a method, because **the program takes intents, not key events**: `App`
/// has no method that accepts a [`KeyEvent`] any more, so a front end cannot reach it with one, and
/// the next front end is not obliged to invent crossterm events to drive the program.
///
/// The run loop calls this and nothing else, and **tests press keys through it**. That is the point:
/// every scrolling test used to call a handler directly (`nav_down`, `select`), so no test could see
/// that `↓` reached nothing at all in the help overlay. A test that calls a handler proves the
/// handler works; only a test that presses a key proves the key is wired to it.
///
/// # `drawn` — what the reader is looking at
///
/// **[`Drawn::TheNoticeAlone`] stops every key but the ones that quit** (RFC 073 decision 2). It is
/// the one piece of state this function takes about the window, and it comes from the frame that was
/// drawn rather than from the terminal's size, because those two can differ by one resize.
pub fn handle_key(app: &mut App, key: KeyEvent, drawn: Drawn) -> Effect {
    let text_entry = app.wants_text_input();
    let intent = match drawn {
        // **The notice is a stop** (RFC 073 decision 1). `drawn` is what the *last frame* drew, not
        // a second reading of the size: a key acts on what the reader was looking at when they
        // pressed it, and a resize arrives as its own event with a redraw of its own (F1).
        Drawn::TheNoticeAlone => behind_the_notice(key, text_entry),
        Drawn::Shell => dispatch(key, text_entry),
    };
    app.handle(intent)
}

#[cfg(test)]
mod tests;

//! **From an iced key event to the program's intent** (RFC 069 rules 6 and 7, RFC 070 decision 4).
//!
//! **The same table as the terminal's** `stikk_tui::keys::dispatch`, because the desktop app binds
//! exactly the terminal's keys, from `stikk_core::actions` (rule 7). There is no list of bindings
//! here either: a key event resolves to one of RFC 061's [`Key`]s, that key's action comes from the
//! catalog, and the program says what it does. So a key exists only where the catalog binds it.
//!
//! # What is the desktop's own, and why
//!
//! - **`Named(Process)` is no action** (rule 6). RFC 065's W3 measured Windows sending `Process`
//!   keys while an input method composes. Treated as a letter it would act, which is how a
//!   Japanese user would find a card opening under their composition.
//! - **A letter never acts while a text field has focus** (rule 6). **Focus decides, not the
//!   card**, because in a GUI a field can have focus outside a text card. Until Handoff C there is
//!   no text field in the app, so the only answer is the program's own `wants_text_input`; the
//!   parameter is already shaped for the second source rather than discovered later.
//! - **Tab is answered inside the view** (rule 6, RFC 087 decision 11). From Snora 0.77
//!   `snora::design::render` answers Tab and Shift+Tab itself, so the key never becomes a message
//!   this function is asked about; the window's own `traverse` call is gone, and nothing stands in
//!   its place. **F6 and Snora's `Escape` routing still come first**, through `cycle_zones` in
//!   `Stikk::key`. stikk adds no key model beside Snora's.
//! - **And from 0.78 the ring goes round** (RFC 092 F2, decision 2): within a card the first
//!   control follows the last, so a reader never presses Tab into nothing. **A card's own text is
//!   a stop only when the card opens** — which is where `Enter` reaches the program, and the whole
//!   of what *its entry is its text* means now. One press still moves one stop, and no control is
//!   unreachable; what changed is that the walk no longer passes back through the text, so after
//!   the first Tab every `Enter` belongs to a control.
//! - **The zoom keys are the window's own** (rule 5, RFC 070 Handoff B §2), so they do not resolve
//!   to an [`Intent`]: there is nothing for the program to do about the size of the text in a
//!   window. [`zoom`] answers them, and `Stikk::key` asks it first.
//! - **A key held down moves, and does nothing else** ([`repeats`], rule 6). Found in the real
//!   window, 2026-11-29.

use iced::keyboard::{self, Key as IcedKey, Modifiers, key::Named};
use stikk_app::Intent;
use stikk_core::{Key, ZoomKey, actions};

/// **Every key this window answers to, for the shortcuts sheet** (rule 7, Handoff D §2).
///
/// The shared catalog, then the window's own — the zoom keys and Snora's `F6`, which no terminal
/// has. **A sheet built from anything else would teach a key that is not there**, which is the
/// drift RFC 061 found in the terminal's own Keys section: it still taught five keys that had
/// changed.
#[must_use]
pub fn every_key_here() -> Vec<&'static stikk_core::Action> {
    actions::all()
        .iter()
        .chain(actions::desktops_own())
        .filter(|action| action.key.is_some())
        .collect()
}

/// The catalog action a [`Key`] runs, or [`Intent::None`] when the catalog binds that key to
/// nothing.
fn run(key: Key) -> Intent {
    actions::by_key(key).map_or(Intent::None, Intent::Run)
}

/// **Whether holding this key down means doing it again** (rule 6).
///
/// **Moving, yes; anything else, no.** A reader holding `↓` in a long card means *keep going*, and
/// that is how a card is read. A reader holding `Enter` does not mean *open the next thing, and the
/// next, and the next* — and a reader holding `Esc` does not mean *unwind the whole stack*.
///
/// **Measured in the real window** (RFC 070 Handoff B §5.1, 2026-11-29): one `Enter` from the
/// session's own script arrived, and then **thirty-five more as repeats**, which walked the app from
/// the action list into History, into Block detail and into Patch detail before the run was stopped.
/// Handoff A's shape ignored the repeat flag altogether, and its 50 ms beat happened to hide this;
/// with the beat gone (§1.3) the repeats reach the app.
///
/// **Not a rule about which key it is, but about what the key does**: an intent that moves the
/// selection repeats, and the catalog can bind any key to it.
#[must_use]
pub fn repeats(intent: &Intent) -> bool {
    // **A page key repeats; an end key does not** (RFC 082 Handoff B §3). Holding `Page Down` is
    // *keep going*, which is the same sentence as holding `↓`. Holding `End` is not *the end,
    // and the end, and the end*: it is one place, reached once, and a repeat of it can only
    // arrive after the card is already there.
    matches!(intent, Intent::Up | Intent::Down | Intent::Page(_))
}

/// **Which zoom key this is, if it is one** (rule 5, §2).
///
/// `Ctrl` and `+`, `-` or `0`, from the catalog's own [`Key::Zoom`] entries — asked before
/// everything else, because `Ctrl+0` would otherwise reach this module's own letter arm as `0`
/// and `Ctrl+-` as
/// `-`, and the catalog could one day bind either as a letter.
///
/// **`Ctrl+=` is `ZoomKey::In` too.** On a keyboard where `+` needs Shift, `=` is the key under the
/// finger; browsers and editors have bound both for thirty years. It is the same action and the
/// same catalog entry, which is why the catalog spells both in `Key::tokens` and neither is a
/// second entry.
///
/// **`Shift` is not looked at.** `Ctrl+Shift+=` *is* `Ctrl++` on most layouts, and a reader
/// pressing it means the same thing either way.
#[must_use]
pub fn zoom(key: &IcedKey, modifiers: Modifiers) -> Option<ZoomKey> {
    if !modifiers.control() {
        return None;
    }
    match key.as_ref() {
        keyboard::Key::Character("+" | "=") => Some(ZoomKey::In),
        // The hyphen-minus a keyboard sends, not the typographic minus the label shows.
        keyboard::Key::Character("-" | "_") => Some(ZoomKey::Out),
        keyboard::Key::Character("0") => Some(ZoomKey::Reset),
        _ => None,
    }
}

/// **Resolve a key press into an [`Intent`].**
///
/// `text_focus` is true when the keyboard belongs to a text field — the program's own
/// `wants_text_input`, and later a focused field outside a text card (rule 6).
///
/// Returns [`Intent::None`] for a key that means nothing here, which the program takes as no
/// action. A `None` is never a silent drop: the state log records the key beside the state it did
/// not change.
#[must_use]
pub fn dispatch(key: &IcedKey, modifiers: Modifiers, text_focus: bool) -> Intent {
    // Ctrl-C always quits, whatever is open — the terminal's own first line.
    if modifiers.control() && matches!(key.as_ref(), keyboard::Key::Character("c")) {
        return Intent::Quit;
    }
    // **Rule 6: an input method's own key is no action.** Before anything else, so no later arm
    // can see it as a character.
    if matches!(key.as_ref(), keyboard::Key::Named(Named::Process)) {
        return Intent::None;
    }
    if text_focus {
        return match key.as_ref() {
            keyboard::Key::Named(Named::Escape) => run(Key::Back),
            keyboard::Key::Named(Named::Enter) => run(Key::Enter),
            keyboard::Key::Named(Named::ArrowUp) => Intent::Up,
            keyboard::Key::Named(Named::ArrowDown) => Intent::Down,
            keyboard::Key::Named(Named::Backspace) => Intent::Backspace,
            // **A page key still scrolls the card the field sits on** (RFC 082 Handoff B §3): a
            // typed confirmation is read before it is typed into, and its text can be taller than
            // the card.
            keyboard::Key::Named(Named::PageUp) => Intent::Page(stikk_app::Direction::Up),
            keyboard::Key::Named(Named::PageDown) => Intent::Page(stikk_app::Direction::Down),
            // **Home and End belong to the field** (§3), which in this window is a real
            // `text_input`: it moves its own caret to either end of what has been typed, and it
            // does so from the same key event, through the widget. Answering an intent here as
            // well would scroll the card **and** move the caret on one press.
            keyboard::Key::Named(Named::Home | Named::End) => Intent::None,
            // **As typed**: the fold is for keys, never for text. A typed key id must still tell
            // `A` from `a` (RFC 061 trap 2). Text itself arrives as text, through the field, so
            // this arm is only for the keys a field does not take.
            _ => Intent::None,
        };
    }
    match key.as_ref() {
        // **The left arrow goes back and never quits** (RFC 061 review v1 C2).
        keyboard::Key::Named(Named::ArrowLeft) => Intent::BackWithoutQuit,
        keyboard::Key::Named(Named::Escape) => run(Key::Back),
        keyboard::Key::Named(Named::Enter) => run(Key::Enter),
        keyboard::Key::Named(Named::ArrowRight) => run(Key::Right),
        keyboard::Key::Named(Named::ArrowUp) => Intent::Up,
        keyboard::Key::Named(Named::ArrowDown) => Intent::Down,
        // **Through a long text, in one press** (RFC 082 Handoff B §3): `app.page` and
        // `app.ends`, the same two catalog entries the terminal binds.
        keyboard::Key::Named(Named::PageUp) => Intent::Page(stikk_app::Direction::Up),
        keyboard::Key::Named(Named::PageDown) => Intent::Page(stikk_app::Direction::Down),
        keyboard::Key::Named(Named::Home) => Intent::Edge(stikk_app::Direction::Up),
        keyboard::Key::Named(Named::End) => Intent::Edge(stikk_app::Direction::Down),
        keyboard::Key::Named(Named::Space) => run(Key::Space),
        keyboard::Key::Character(s) => character(s),
        _ => Intent::None,
    }
}

/// One typed character, outside a text field: the terminal's own arms, in its order.
fn character(s: &str) -> Intent {
    match s {
        "?" => run(Key::Help),
        ":" => run(Key::Palette),
        " " => run(Key::Space),
        // **Folded like every other letter** (RFC 061 decision 2): `K` moves up, `Q` goes back.
        "k" | "K" => Intent::Up,
        "j" | "J" => Intent::Down,
        // `q` is `Key::Back`'s letter, so it is asked for as that and not as a letter of its own.
        "q" | "Q" => run(Key::Back),
        // **The catalog decides the rest**, folded.
        other => other
            .chars()
            .next()
            .and_then(actions::by_letter)
            .map_or(Intent::None, Intent::Run),
    }
}

#[cfg(test)]
mod tests;

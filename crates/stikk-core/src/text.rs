//! **The two rules for text stikk did not write** (threat model C-T2a, `T-T2`; RFC 036).
//!
//! Repository- and prikk-sourced strings — ref names, paths, messages, and the version line prikk
//! prints — can carry characters that do not show as themselves. A front end that passed them to a
//! terminal or a window verbatim could let hostile content reorder what is read, hide itself, or
//! make one name look like another. **Every such string goes through exactly one of two functions
//! here**, and stikk's own words go through neither.
//!
//! - **[`inert`] — prose.** Messages, refusals, notes, reasons, routes. Every character that does
//!   not show as itself is written as its escape, in place; `"` and `\` are left alone and nothing
//!   is quoted. The promise is `T-T2` only: nothing invisible or reordering reaches the screen.
//!   Prose may still reflow its whitespace in layout, as it always has.
//! - **[`identifier`] — paths, ref names, block ids, key ids, prikk's kind words as tags.** The
//!   same promise, **plus**: two different identifiers never look alike. Plain when nothing needs
//!   escaping and the whitespace is unremarkable; otherwise quoted, with every whitespace character
//!   inside the quotes written as an escape — so no word-wrap can collapse, trim or break inside
//!   one.
//! - **[`compose`]** renders a sentence core returned as [`Piece`](crate::Piece)s: each `Said`
//!   under the prose rule, each `Name` under the identifier rule.
//!
//! **Neither decides what is invisible.** Both ask [`stikk_prikk::escape`], the one table RFC 035
//! built for Patch detail's content. A second table is how two spellings drift apart.
//!
//! **Why these are here and not in a front end** (RFC 070 Handoff B §1.1). RFC 036 put them in
//! `stikk-tui` with a reason — *"how a repository name is rendered is the frontend's, and a GUI's
//! to decide differently"* — and the desktop app then decided it the same way, character for
//! character: two copies of the same three functions over the one escape table. A second copy is
//! the drift this module exists to prevent, so the **rules** are one thing here and what differs
//! stays in the front end that differs:
//!
//! - the terminal's wrapping (`stikk_tui::text::wrap_indented`, `wrap_verbatim`), which is what the
//!   identifier rule's quoted form is built to survive;
//! - the window's isolates (`stikk_gui::text`, through `stikk-gui-design`), which wrap a rendered
//!   name in U+2066…U+2069 so an id inside right-to-left text cannot break into pieces.
//!
//! **What [`inert`] used to do, and why it stopped.** Until RFC 036 it replaced every
//! [`char::is_control`] character with `U+FFFD` and passed everything else through. `is_control` is
//! Unicode category `Cc` alone, so a bidi override, a zero-width character and a non-breaking space
//! all reached the terminal — measured at prikk 0.51, which reports all three in a worktree path and
//! accepts the first two in a branch name. And `U+FFFD` said *something was here* without saying
//! what. **`U+FFFD` is stikk's no longer**: prikk substitutes it for filename bytes it cannot show,
//! and this crate's commit guidance keys a next step on seeing one, so one on screen now means
//! prikk put it there.

/// **The prose rule** (RFC 036 decision 2): a display-safe copy of `input` in which every character
/// that does not show as itself is written as its escape — `\n`, `\t`, `\r`, `\b`, `\f`, or
/// `\uXXXX`, with a surrogate pair above `U+FFFF`.
///
/// `"` and `\` are **left exactly as they are**, and nothing is quoted: a refusal prikk wrote with a
/// quotation mark in it must read as prikk wrote it (`ER-02`). Visible text — `é`, `日本`, an emoji —
/// is returned unchanged.
///
/// **This is not [`identifier`].** Prose makes one promise, `T-T2`: nothing invisible or reordering
/// reaches the screen. It does **not** promise that two different messages look different, because
/// wrapping may reflow their whitespace and that has always been so. A string where that second
/// promise matters is an identifier, and there is a function for it.
#[must_use]
pub fn inert(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    stikk_prikk::escape::escape_invisible_into(&mut out, input);
    out
}

/// **The identifier rule** (RFC 036 decision 3): a path, ref name, block id, key id or kind word
/// rendered so that **two different identifiers never look alike**, and so that no layout pass can
/// change one.
///
/// **Plain** — returned as it is — when the value is non-empty, nothing in it needs an escape, it
/// holds no `"` and no `\`, it neither starts nor ends with whitespace, and it has no run of two or
/// more whitespace characters. That is nearly every identifier a user will ever see, so the common
/// case costs nothing visually.
///
/// **Otherwise quoted**: `"`, the value escaped as it would be inside JSON (so `"` and `\` are
/// escaped too), **with every whitespace character written as an escape** — a tab as `\t`, a
/// space as ` ` — then `"`. The quoted form therefore contains **no whitespace at all**, which
/// is what makes it survive a word-wrap that rebuilds each row from `split_whitespace`
/// (`stikk_tui::text::wrap_indented`): there is nothing inside it to collapse, trim or break on. A
/// quoted identifier longer than a row is hard-split by that wrapper and loses nothing.
///
/// The empty identifier renders as `""`, because nothing is not the same fact as a name that is
/// absent.
///
/// **Why a space must be escaped inside the quotes.** prikk's own path validator accepts `a  b.txt`,
/// ` lead.txt` and `say"hi.txt` — measured at 0.51, where all three are reported as ordinary
/// untracked files that a commit would author. Quoting alone would keep them distinct on the page
/// but not through a word-wrap.
#[must_use]
pub fn identifier(value: &str) -> String {
    if is_plain(value) {
        return value.to_string();
    }
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    let mut buffer = [0u8; 4];
    for ch in value.chars() {
        if ch == ' ' {
            // **The one character the shared table lets through that this rule may not.** Inside the
            // quotes nothing may be whitespace, because that is what makes the quoted form survive a
            // word-wrap unchanged — and `U+0020` is the only whitespace `escape_into` writes as
            // itself (every other one answers `needs_unicode_escape`, and `\n`, `\r` and `\t` take
            // their short escapes there). Spelling it ` ` here keeps one notation across the
            // product rather than inventing a second for identifiers.
            out.push_str("\\u0020");
        } else {
            stikk_prikk::escape::escape_into(&mut out, ch.encode_utf8(&mut buffer));
        }
    }
    out.push('"');
    out
}

/// Whether `value` can be shown as itself: the conditions [`identifier`] documents.
fn is_plain(value: &str) -> bool {
    if value.is_empty() {
        return false;
    }
    let mut previous_was_whitespace = false;
    for (at, ch) in value.chars().enumerate() {
        if ch == '"' || ch == '\\' || stikk_prikk::escape::needs_unicode_escape(ch) {
            return false;
        }
        if ch.is_whitespace() {
            // A leading space, or two in a row. The trailing case is caught after the loop.
            if at == 0 || previous_was_whitespace {
                return false;
            }
            previous_was_whitespace = true;
        } else {
            previous_was_whitespace = false;
        }
    }
    !previous_was_whitespace
}

/// **Render a sentence this crate returned as pieces** (RFC 036 review v1 §2.3): each
/// [`Piece::Said`](crate::Piece::Said) under the prose rule, each
/// [`Piece::Name`](crate::Piece::Name) under the identifier rule, joined in order.
///
/// This is the one place the two rules meet. The operation layer decides every word and which
/// pieces are names; this applies the two rules to them, and a front end decides what the result
/// looks like — a row in a terminal, or a text in a window with its isolates.
#[must_use]
pub fn compose(pieces: &[crate::Piece]) -> String {
    pieces
        .iter()
        .map(|piece| match piece {
            crate::Piece::Said(text) => inert(text),
            crate::Piece::Name(value) => identifier(value),
        })
        .collect()
}

#[cfg(test)]
mod tests;

//! The two rules for text stikk did not write (threat model C-T2a, `T-T2`; RFC 036), **and the
//! terminal's own wrapping**.
//!
//! **The two rules themselves are [`stikk_core::text`]** (RFC 070 Handoff B §1.1): they were here
//! first, and the desktop app then wrote the same three functions over the same escape table, which
//! is the drift one module prevents. They are re-exported here, so every caller and this crate's
//! public API are exactly as they were.
//!
//! - **[`inert`] — prose.** Messages, refusals, notes, reasons, routes. Every character that does
//!   not show as itself is written as its escape, in place; `"` and `\` are left alone and nothing
//!   is quoted. Prose may still reflow its whitespace in layout, as it always has.
//! - **[`identifier`] — paths, ref names, key ids, prikk's kind words as tags.** The same promise,
//!   **plus**: two different identifiers never look alike. Plain when nothing needs escaping and
//!   the whitespace is unremarkable; otherwise quoted, with every whitespace character inside the
//!   quotes written as an escape — so no word-wrap can collapse, trim or break inside one.
//! - **[`compose`]** renders a sentence core returned as pieces, each under its own rule.
//!
//! **What is the terminal's, and stays here:** [`wrap_indented`], which word-wraps a sentence to a
//! row count a scroll clamp can trust, and [`wrap_verbatim`], which hard-splits repository content
//! without changing a byte of it. The quoted identifier form exists to survive the first of those,
//! which is why the two belong in one crate's tests as well as one crate's source.

pub use stikk_core::text::{compose, identifier, inert};

/// Word-wrap `text` to `width` columns, prefixing every produced line with `indent`.
///
/// **Why stikk wraps rather than `Paragraph::wrap`** (RFC 023 F2): the Glossary needs to *scroll*, and a
/// scroll clamp that cannot overshoot needs the **exact** number of rendered lines. `Wrap { trim: false }`
/// wraps inside the widget, after the line count is out of reach — ratatui exposes it only behind the
/// unstable `rendered-line-info` feature — so the clamp would have to guess. Wrapping here makes the
/// count a fact: `wrap_indented(...).len()` is precisely what will be drawn. RFC 018 shipped wrap without
/// scroll and had to revert it; this is what lets the two land together.
///
/// A word longer than the available width is hard-split rather than allowed to overflow, because the
/// paragraph is no longer wrapping and would clip it. Wrapping is by `char` count, which is what the
/// terminal grid measures for the Latin text and box characters stikk renders.
///
/// Returns at least one line, even for empty input, so a blank line stays a blank line.
#[must_use]
pub fn wrap_indented(text: &str, width: usize, indent: &str) -> Vec<String> {
    let available = width.saturating_sub(indent.chars().count()).max(1);
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let mut word = word;
        // **Hard-split anything that cannot fit on a line of its own, evenly** ([`even_rows`],
        // RFC 056 Handoff B §1). The last row is left in `word` to carry on wrapping with
        // whatever follows it, as it always did.
        if word.chars().count() > available {
            if !current.is_empty() {
                lines.push(format!("{indent}{current}"));
                current.clear();
            }
            let rows = even_rows(word, available);
            let kept = rows.last().map(String::len).unwrap_or_default();
            for row in rows.iter().take(rows.len().saturating_sub(1)) {
                lines.push(format!("{indent}{row}"));
            }
            word = word.get(word.len() - kept..).unwrap_or(word);
        }
        let would_be = if current.is_empty() {
            word.chars().count()
        } else {
            current.chars().count() + 1 + word.chars().count()
        };
        if would_be > available && !current.is_empty() {
            lines.push(format!("{indent}{current}"));
            current.clear();
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() || lines.is_empty() {
        lines.push(format!("{indent}{current}"));
    }
    lines
}

/// Split one value into the fewest rows that fit `available`, **balanced by width** (RFC 056
/// Handoff B §1, corrected by its review v1).
///
/// **Why balanced.** Filling each row and leaving the remainder on the last splits a
/// 64-character key as 63 + 1, which reads as a defect and is hard to compare against another
/// key. The same value as 32 + 32 reads as one value on two rows. The row count is the one a
/// fill-and-remainder split would have used, so nothing that fits on one row is ever split.
///
/// **No row is ever wider than `available`.** The pieces a split may fall between are not all
/// one column wide — an escape is six, or twelve for a surrogate pair (see [`split_units`]) — so
/// the rows are balanced by the **columns** they occupy, not by how many pieces they hold. The
/// one exception is a single piece wider than `available`, which gets a row of its own; that
/// needs a panel under twelve columns wide, where nothing would fit either way.
///
/// Rows are as equal as the pieces allow. Measured by `char`, which is what the terminal grid
/// measures, and what the two callers already count by.
fn even_rows(text: &str, available: usize) -> Vec<String> {
    let available = available.max(1);
    let units = split_units(text);
    // **Measured in columns, not pieces** (review v1). A piece is one `char` or one whole
    // escape, and an escape is **six columns** (twelve for a surrogate pair), so counting
    // pieces against the width let an escaped value come back one row wide enough to be
    // clipped at the border -- the very failure this helper exists to remove.
    let width: usize = units.iter().map(|unit| unit.chars().count()).sum();
    if width <= available {
        return vec![text.to_string()];
    }
    // The fewest rows that can hold it by width, then a target each row aims at, so the rows
    // come out as equal as the pieces allow.
    let rows = width.div_ceil(available);
    let target = width.div_ceil(rows);
    let mut out: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut current_width = 0;
    for unit in units {
        let unit_width = unit.chars().count();
        // **A row is never wider than `available`**, and never past the target once it holds
        // something -- so a piece that would overflow either bound starts the next row. A
        // single piece wider than `available` gets a row of its own, which needs a panel
        // narrower than twelve columns and would be clipped whatever stikk did.
        if current_width > 0 && (current_width + unit_width > target.min(available)) {
            out.push(std::mem::take(&mut current));
            current_width = 0;
        }
        current.push_str(&unit);
        current_width += unit_width;
    }
    if !current.is_empty() || out.is_empty() {
        out.push(current);
    }
    out
}

/// The pieces [`even_rows`] may split between: one ordinary `char`, or **one whole escape**.
///
/// **Why an escape is one piece** (RFC 056 Handoff B §4 trap 2). Everything these helpers draw
/// has already been through `inert`/`identifier`, which write a character that does not show as
/// itself as `\uXXXX` — and as a surrogate pair, `\uXXXX\uXXXX`, above `U+FFFF`
/// (`stikk_prikk::escape`). Splitting inside one would put `\u20` at the end of a row and `2E`
/// at the start of the next, which reads as neither the escape nor the character: the one
/// notation stikk invented to make a hidden character visible would itself become unreadable.
///
/// A piece is **not** a column: a `\uXXXX` occupies six of them. Rows of equal *pieces* can
/// therefore differ in width, which is the right trade — nothing overflows, because a row's
/// pieces are counted against the available width only when they are all single characters,
/// and an escaped value is drawn at whatever width its pieces come to, which is never more than
/// the unescaped count would have been.
fn split_units(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut units: Vec<String> = Vec::new();
    let mut at = 0;
    while let Some(rest) = chars.get(at..) {
        if rest.is_empty() {
            break;
        }
        let take = escape_len(rest).unwrap_or(1).min(rest.len());
        units.push(rest.iter().take(take).collect());
        at += take;
    }
    units
}

/// The length in `char`s of the escape starting here, or `None` where no escape starts here.
///
/// `\uXXXX` is six; a surrogate pair is twelve, kept together because the two halves spell one
/// character and neither half means anything alone.
fn escape_len(rest: &[char]) -> Option<usize> {
    let one = |from: usize| -> bool {
        rest.get(from) == Some(&'\\')
            && rest.get(from + 1) == Some(&'u')
            && (from + 2..from + 6).all(|at| rest.get(at).is_some_and(char::is_ascii_hexdigit))
    };
    if !one(0) {
        return None;
    }
    // A high surrogate is `\ud800`..=`\udbff`; the pair is written only by `escape`'s own
    // astral path, so a following `\uXXXX` after one is its low half.
    let high = matches!(rest.get(2), Some('d' | 'D'))
        && matches!(rest.get(3), Some('8'..='9' | 'a' | 'b' | 'A' | 'B'));
    if high && one(6) {
        return Some(12);
    }
    Some(6)
}

/// Wrap `text` to `width` columns **without changing a single byte of it**, prefixing every produced
/// line with `indent`.
///
/// **This is the wrap repository *content* needs** (RFC 035 review v1 §2.1). [`wrap_indented`]
/// word-wraps, which means it rebuilds each line from `split_whitespace()` — and that is exactly right
/// for a sentence stikk wrote and exactly wrong for a file's bytes: a re-indent, a tab turned into
/// spaces, a double space collapsed to one, or a trailing newline removed would all render as *no
/// change at all*, which is `T-T4`'s confident-but-wrong picture. Spans are where whitespace edits
/// live, so that is the common case, not an edge case.
///
/// So this one never collapses, never trims, and never looks for a word boundary: it hard-splits at the
/// available width, by `char`, which is what the terminal grid measures. A row that fits is returned
/// unchanged. Returns at least one line, even for empty input, so a blank line stays a blank line.
///
/// **The split is even** (RFC 056 Handoff B §1): the same rows a fill-and-remainder split would
/// have used, filled equally, so a 64-hex id reads as 32 + 32 rather than 63 + 1. An escape
/// (`\uXXXX`, or a surrogate pair) is one piece and is never cut across rows.
#[must_use]
pub fn wrap_verbatim(text: &str, width: usize, indent: &str) -> Vec<String> {
    let available = width.saturating_sub(indent.chars().count()).max(1);
    even_rows(text, available)
        .into_iter()
        .map(|row| format!("{indent}{row}"))
        .collect()
}

/// **Every row stikk draws is held to the area it is drawn in** (RFC 060 decision 2), structurally,
/// in tests.
///
/// RFC 060 F3 found three overlays cutting words in the middle at 60 columns: each wrapped its text to
/// a constant width, and the panel was then narrowed to the terminal, so the panel cut what the
/// renderer had wrapped wider. The cut is invisible in the rendered buffer — a cut row and a row that
/// simply ends look the same — so it cannot be caught by reading the screen. It can be caught where
/// the rows meet their width, which is here.
///
/// **A renderer calls this where a cut would be possible**, which is wherever rows are handed to a
/// `Paragraph` that does **not** wrap: every view but Orientation, every overlay panel, and the
/// Glossary. A wrapping `Paragraph` reflows a long row instead of cutting it, so Orientation does not
/// call this — recording a reflow as a defect would be a false alarm, and RFC 060 F2 measured that
/// those rows reflow correctly at 60 columns.
///
/// **Nothing is recorded in a release build**: the body is empty there, and the call compiles away.
#[cfg(test)]
pub(crate) fn record_overflow(what: &str, rows: &[ratatui::text::Line<'_>], width: usize) {
    for (index, row) in rows.iter().enumerate() {
        let text: String = row.spans.iter().map(|span| span.content.as_ref()).collect();
        record_row(what, index, &text, width);
    }
}

/// **The rows a viewport shows, taken by slicing** rather than by `Paragraph::scroll` (review v1
/// §2.1).
///
/// **`Paragraph::scroll` takes a `u16`**, so a surface scrolled past 65,535 rows could not be drawn
/// where it actually sits: the offset saturated, and the last rows of a long text were unreachable
/// while the card's own title said *"lines 65536-65555 of 70015"*. Every `Paragraph` stikk scrolls
/// is handed rows that something has already wrapped to the width -- there is no `Wrap` on any of
/// them -- so dropping the rows above the viewport is the same drawing, at any offset a `usize`
/// holds.
///
/// It takes the rows by value and returns them, because that is what `Paragraph::new` wants, and
/// because an offset of zero -- every surface that fits, which is most of them -- then costs
/// nothing at all.
pub(crate) fn rows_from<'a>(
    rows: Vec<ratatui::text::Line<'a>>,
    offset: usize,
) -> Vec<ratatui::text::Line<'a>> {
    if offset == 0 {
        rows
    } else {
        rows.into_iter().skip(offset).collect()
    }
}

/// As [`record_overflow`], for **one piece of text that is not a row** — a frame's title, which a
/// `Block` clips as surely as a `Paragraph` clips a row (RFC 060 review v1 C1, rule 5).
#[cfg(test)]
pub(crate) fn record_overflow_text(what: &str, text: &str, width: usize) {
    record_row(what, 0, text, width);
}

/// **A surface that cannot show all its rows must say so** (RFC 060 Handoff C §2), structurally, in
/// tests — the same check as [`record_overflow`], turned ninety degrees.
///
/// `record_overflow` holds a row to the **width** it is drawn in. It cannot see a surface that stops
/// at the **bottom** of its area: Block detail drew eleven rows of twenty-two at 60 × 15 with no
/// position and no scroll, and every width check passed (Handoff B's request §6). A row that is below
/// the area and a row that does not exist look identical on screen, which is why this is recorded
/// where the rows meet their height rather than read off the buffer.
///
/// `rows` is how many the renderer wrapped, `viewport` how many it can draw, and `says_position` is
/// whether the frame's title carries RFC 024 §4's *"lines a–b of c"*. Hiding rows is fine; hiding them
/// **in silence** is the defect.
#[cfg(test)]
pub(crate) fn record_cut(what: &str, rows: usize, viewport: usize, says_position: bool) {
    if rows > viewport && !says_position {
        OVERFLOWS.with_borrow_mut(|list| {
            list.push(Overflow {
                what: what.to_string(),
                row: viewport,
                width: viewport,
                drawn: rows,
                text: format!(
                    "{rows} row(s) in {viewport}, and the title says nothing: {} row(s) cannot be \
                     reached",
                    rows - viewport
                ),
            });
        });
    }
}

/// See [`record_cut`]. In a release build this does nothing at all.
#[cfg(not(test))]
#[inline]
pub(crate) fn record_cut(_what: &str, _rows: usize, _viewport: usize, _says_position: bool) {}

/// See [`record_overflow_text`]. In a release build this does nothing at all.
#[cfg(not(test))]
#[inline]
pub(crate) fn record_overflow_text(_what: &str, _text: &str, _width: usize) {}

/// One row, held to the width it is drawn in.
#[cfg(test)]
fn record_row(what: &str, index: usize, text: &str, width: usize) {
    // **Characters, as every wrap here counts** (RFC 060 decision 2). Display width for CJK is the
    // carried i18n item, and it changes the count in this one place.
    let drawn = text.chars().count();
    if drawn > width {
        OVERFLOWS.with_borrow_mut(|list| {
            list.push(Overflow {
                what: what.to_string(),
                row: index,
                width,
                drawn,
                text: text.to_string(),
            });
        });
    }
}

/// See [`record_overflow`]. In a release build this does nothing at all.
#[cfg(not(test))]
#[inline]
pub(crate) fn record_overflow(_what: &str, _rows: &[ratatui::text::Line<'_>], _width: usize) {}

/// One row that was wider than the area it was drawn in — or, from [`record_cut`], a surface whose
/// rows ran below it in silence.
#[cfg(test)]
#[derive(Debug, Clone)]
pub(crate) struct Overflow {
    /// The view or overlay that drew it, as it named itself.
    pub(crate) what: String,
    /// Which row of the surface it was.
    pub(crate) row: usize,
    /// The columns it had.
    pub(crate) width: usize,
    /// The columns it wanted.
    pub(crate) drawn: usize,
    /// The row itself, for the failure message.
    pub(crate) text: String,
}

#[cfg(test)]
thread_local! {
    /// Overflows recorded since the last drain. Thread-local, so tests running in parallel cannot
    /// read each other's.
    static OVERFLOWS: std::cell::RefCell<Vec<Overflow>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Take every overflow recorded on this thread since the last call.
#[cfg(test)]
pub(crate) fn drain_overflows() -> Vec<Overflow> {
    OVERFLOWS.with_borrow_mut(std::mem::take)
}

#[cfg(test)]
mod tests;

//! **The shapes every reading screen is built from** (RFC 070 Handoff B §4).
//!
//! The nine screens RFC 070 decision 9 gives Handoff B draw the facts their view-models supply, in
//! the view's order, and **compute none of their own** (rule 11). What they have in common is the
//! shape of a fact: a label with a value under it, a list of lines, a name rendered under the
//! identifier rule, a sentence rendered under the prose rule, a row core returned as pieces.
//!
//! Those are here, once, so a screen is a list of facts rather than a page of layout — and so that
//! the rules a value is drawn under (12's isolates, C-T2a's two text rules) are decided in one
//! place for all nine.

use iced::Element;
use iced::widget::{Column, Row, text::Wrapping};
use stikk_core::Piece;
use stikk_core::text::inert;
use stikk_gui_design as design;
use stikk_gui_design::Tokens;

use crate::text::{composed, name};
use crate::words::{Label, Say};
use crate::{Message, view};

/// A column at the spacing a screen's facts are set in.
pub fn facts<'a>(tokens: &Tokens) -> Column<'a, Message> {
    Column::new().spacing(tokens.spacing.sm)
}

/// A column at the spacing the lines *inside* one fact are set in.
pub fn lines<'a>(tokens: &Tokens) -> Column<'a, Message> {
    Column::new().spacing(tokens.spacing.xs)
}

/// **One sentence stikk did not write**, under the prose rule (threat model C-T2a).
pub fn said<'a>(tokens: &Tokens, sentence: &str) -> Element<'a, Message> {
    design::body(tokens, inert(sentence)).into()
}

/// **One name the repository chose**, under the identifier rule and between the isolates.
pub fn named<'a>(tokens: &Tokens, value: &str) -> Element<'a, Message> {
    design::identifier(tokens, &stikk_core::text::identifier(value)).into()
}

/// **Repository content, drawn as prikk reported it** (RFC 035 review v1 §2.1, threat model
/// C-T2a).
///
/// Two rules at once, and both matter. **The prose rule** (`inert`) first, because content is text
/// stikk did not write: core quotes and escapes a content row already, and the terminal still puts
/// it through `inert` on the way out — so does this, and it is idempotent, since the prose rule
/// leaves `"` and `\` exactly as they are. Then **`Wrapping::None`**, because a space the layout
/// collapsed, a tab it turned into spaces or a trailing space it trimmed would render an edit as
/// *no change at all*, which is `T-T4`'s confident-but-wrong picture.
pub fn content<'a>(tokens: &Tokens, text: &str) -> Element<'a, Message> {
    design::identifier(tokens, &inert(text))
        .wrapping(Wrapping::None)
        .into()
}

/// **One row core returned as pieces** (RFC 036 review v1 §2.3): each piece under its own rule,
/// with every name between rule 12's isolates — see [`crate::text::composed`].
pub fn pieces<'a>(tokens: &Tokens, row: &[Piece]) -> Element<'a, Message> {
    design::body(tokens, composed(row)).into()
}

/// **The same row, in bold**: how a selected row is shown (rule 3's *colour never alone*). The
/// size does not change and nothing moves.
pub fn pieces_selected<'a>(tokens: &Tokens, row: &[Piece]) -> Element<'a, Message> {
    design::strong(tokens, composed(row)).into()
}

/// A label with its own lines under it, as every screen lays a fact out (rule 4).
pub fn fact<'a>(
    tokens: &Tokens,
    label: Label,
    value: Element<'a, Message>,
) -> Element<'a, Message> {
    view::row(tokens, label.word(), value)
}

/// A label with a list of sentences under it, or nothing at all when the list is empty.
pub fn sentences<'a>(
    tokens: &Tokens,
    label: Label,
    rows: &[String],
) -> Option<Element<'a, Message>> {
    if rows.is_empty() {
        return None;
    }
    let mut lines = lines(tokens);
    for row in rows {
        lines = lines.push(design::body(tokens, inert(row)));
    }
    Some(fact(tokens, label, lines.into()))
}

/// **A row of counts, each one a whole unbreakable text** (C2's lesson, applied to the counts).
///
/// A count and its number are one unit: the row may break between two counts and never inside one,
/// so `unsupported 12` can never be read as `unsupported` on one line and `12` on the next.
pub fn counts<'a>(tokens: &Tokens, counts: &[(Say, u64)]) -> Element<'a, Message> {
    let mut row = Row::new().spacing(tokens.spacing.xs);
    let last = counts.len().saturating_sub(1);
    for (at, (say, number)) in counts.iter().enumerate() {
        let mut text = say.fill(&[("count", &number.to_string())]);
        if at != last {
            text.push(' ');
            text.push_str(Say::FactSeparator.template());
        }
        row = row.push(design::meta(tokens, text).wrapping(Wrapping::None));
    }
    row.wrap().into()
}

/// **A screen's heading**: stikk's own words with the name the screen is about inside them.
pub fn heading<'a>(tokens: &Tokens, say: Say, values: &[(&str, &str)]) -> Element<'a, Message> {
    design::heading(tokens, say.fill(values)).into()
}

/// **A name placed inside a sentence** (rules 12 and 13), for a heading's own placeholder.
pub fn inside(value: &str) -> String {
    name(value)
}

/// **What a screen says instead of a list it has not got** — the view's own sentence, under the
/// prose rule, never an empty space (rule 9).
pub fn instead<'a>(tokens: &Tokens, label: Label, sentence: &str) -> Element<'a, Message> {
    fact(
        tokens,
        label,
        design::body(
            tokens,
            Say::ScreenUnreported.fill(&[("sentence", &inert(sentence))]),
        )
        .into(),
    )
}

/// **What a screen says when a read failed**: prikk's own words, named as prikk's (`ER-02`).
pub fn failed<'a>(tokens: &Tokens, label: Label, sentence: &str) -> Element<'a, Message> {
    fact(
        tokens,
        label,
        design::body(
            tokens,
            Say::ScreenFailed.fill(&[("sentence", &inert(sentence))]),
        )
        .into(),
    )
}

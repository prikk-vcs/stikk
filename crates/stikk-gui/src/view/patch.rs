//! **The Patch detail screen** (design VW-06, FR-040; RFC 035), drawn to RFC 069's rules.
//!
//! One patch: its id, the rows core put under it, and every operation prikk listed — each with
//! stikk's rendering of what it did and, behind `v`, prikk's own fields.
//!
//! **Three kinds of row, and the difference is the whole point** (RFC 035 review v1 §2.1):
//! stikk's own words wrap like prose; **repository content does not** — it is drawn with
//! `Wrapping::None` so a space, a tab or a double space is never collapsed by the layout, which is
//! `T-T4`'s confident-but-wrong picture; and a row that mixes the two is core's pieces, each under
//! its own rule.

use iced::Element;
use iced::widget::text::Wrapping;
use stikk_core::{OperationRow, PatchDetailView};
use stikk_gui_design as design;
use stikk_gui_design::Tokens;

use super::facts::{facts, heading, inside, lines, pieces, said, sentences};
use crate::words::{Label, Say};
use crate::{Message, Stikk};

/// The screen.
pub fn view<'a>(
    view: &'a PatchDetailView,
    raw: bool,
    _stikk: &'a Stikk,
    tokens: &Tokens,
) -> Element<'a, Message> {
    let mut rows = facts(tokens);
    rows = rows.push(heading(
        tokens,
        Say::PatchHeading,
        &[("id", &inside(&view.patch_id))],
    ));
    for line in &view.heading {
        rows = rows.push(said(tokens, line));
    }
    rows = rows.push(design::line(tokens));

    // **Empty only when prikk listed none, or when `unreported` is set** — never as a stand-in for
    // either (`C-T2c′`), which is what the foot says.
    if view.operations.is_empty() {
        if let Some(foot) = &view.foot {
            rows = rows.push(said(tokens, foot));
        } else {
            rows = rows.push(design::body(tokens, Say::ScreenEmpty.template()));
        }
        return rows.into();
    }
    for operation in &view.operations {
        let mut body = lines(tokens);
        // The title is prikk's kind word and its paths: core's pieces, each under its own rule.
        body = body.push(pieces(tokens, &operation.title));
        for row in &operation.rows {
            body = body.push(match row {
                OperationRow::Said(text) => said(tokens, text),
                // **Verbatim, and never re-wrapped** (RFC 035 review v1 §2.1). The content has
                // already been quoted and escaped by core, so it carries no whitespace a layout
                // could change — and `Wrapping::None` is what makes that true of the drawing too.
                OperationRow::Content(text) => design::identifier(tokens, text)
                    .wrapping(Wrapping::None)
                    .into(),
                OperationRow::Named(row) => pieces(tokens, row),
            });
        }
        // prikk's own fields, behind the raw view's key (RFC 035 decision 5).
        if raw && let Some(fields) = sentences(tokens, Label::Raw, &operation.raw) {
            body = body.push(fields);
        }
        rows = rows.push(body);
    }
    if let Some(foot) = &view.foot {
        rows = rows.push(design::line(tokens));
        rows = rows.push(said(tokens, foot));
    }
    rows.into()
}

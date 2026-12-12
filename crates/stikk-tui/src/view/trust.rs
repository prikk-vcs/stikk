//! The Trust view: which maintainer keys this repository trusts (RFC 054 decision 2), and
//! choosing them (RFC 056 decisions 2 and 3).
//!
//! # What this view is careful to say
//!
//! - **The title says which keys apply.** Where there is a list, it names `a` and `x`; where
//!   there is none — below the band, or after a refused read — it says *read only*, because
//!   neither key does anything there (`adoptable`). The view's own keys are the cursor, `a`,
//!   `x`, `r` and `Esc`; every write is previewed and confirmed by typing the key id.
//! - **What trust means is stikk's own sentence**, because prikk says it in the prose listing
//!   and not in the JSON stikk reads (RFC 054 F1). Saying it costs no second spawn, and leaving
//!   it out would let a reader take *trusted* for authority over their own branches.
//! - **No key material.** Ids and public keys, and nothing else — not a seed, not a seed path,
//!   not `key status`'s own `path` field (`NFR-S03`). `nothing_in_the_view_carries_a_path`
//!   asserts that against the rendered buffer, not against the model.
//! - **The empty state is an answer, with what to do.** prikk's own command as *text*; stikk
//!   runs nothing, and says where the public key should come from, which is the one thing a
//!   newcomer gets wrong.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use stikk_core::{HOW_TO_ADOPT, NONE_ADOPTED, TrustView, WHAT_TRUST_MEANS, WHERE_TO_GET_THE_KEY};

use crate::text::{identifier, inert, wrap_indented, wrap_verbatim};
use crate::theme::Palette;
use crate::title::{Position, Title};

/// Indents: the heading rows, and the values under them.
const TOP: &str = "  ";
const UNDER: &str = "    ";

/// Render `view` into `area`, scrolled to `offset` (clamped here and written back).
pub fn render(
    view: &TrustView,
    cursor: usize,
    scrolled: &crate::overlay::Scroll,
    palette: &Palette,
    frame: &mut Frame,
    area: Rect,
) {
    let width = usize::from(area.width.saturating_sub(3));
    // The width the rows are drawn in, one wider than they wrap to (RFC 061 decision 4).
    let inner = usize::from(area.width.saturating_sub(2));
    let (lines, cursor_row) = lines(view, cursor, palette, width, inner);

    // **Rows counted in `usize`** (review v1 §2.1): a `u16` max saturated at 65,535, which told
    // the program the end was on screen when it was not.
    let viewport = usize::from(area.height.saturating_sub(2));
    let max_offset = lines.len().saturating_sub(viewport);
    let mut scroll = scrolled.offset().min(max_offset);
    // **The selected row is always drawn** (RFC 056 decision 3). `x` acts on it, so a cursor
    // scrolled out of sight would leave a reader confirming a key they cannot see -- and the
    // typed id is the only thing that would have told them which one it was.
    if let Some(row) = cursor_row {
        if row < scroll {
            scroll = row;
        } else if viewport > 0 && row >= scroll.saturating_add(viewport) {
            scroll = row.saturating_sub(viewport.saturating_sub(1));
        }
        scroll = scroll.min(max_offset);
    }
    // **The program is told how far this goes** (RFC 067 decision 4): it holds no
    // offsets any more, so without the max it could not know the end was on screen.
    // **One call, so the end is settled from the offset this draw used** (review v2 §2.3).
    scrolled.note(scroll, max_offset, viewport);

    // One title builder, for every frame (RFC 060 review v1 C1). `a adopts` and `x removes` are key
    // hints, so they go with the group.
    let position = Position::of(scroll, viewport, lines.len());
    // **The name says whether this list can be written to**, and the keys that write are found by
    // name in Enter's list (RFC 061 decision 2): `a` and `x` are gone.
    // **Whether the list can be written to is core's claim** (Handoff C §3, B9), and this is the
    // terminal's wording of it. No `_` arm.
    let title = match view.writing() {
        stikk_core::TrustWriting::Possible => Title::of("Trust"),
        stikk_core::TrustWriting::ReadOnly => Title::of("Trust \u{00b7} read only"),
    }
    .position(position)
    .render(area.width);

    let block = Block::default()
        .borders(Borders::ALL)
        .title(title)
        .style(Style::default().fg(palette.fg));
    // **No row may be wider than the area it is drawn in** (RFC 060 decision 2). This view
    // wraps its own rows to a width taken from `area`, and draws them through a `Paragraph`
    // with no `Wrap`: a row too wide would be cut, so it is recorded in tests instead.
    crate::text::record_overflow("Trust", &lines, usize::from(area.width.saturating_sub(2)));
    crate::text::record_cut("Trust", lines.len(), viewport, position.is_some());
    // **Sliced, not scrolled** (review v1 §2.1): `Paragraph::scroll` counts in `u16`.
    frame.render_widget(
        Paragraph::new(crate::text::rows_from(lines, scroll)).block(block),
        area,
    );
}

/// The rows, and the index of the one the cursor is on -- `None` where nothing is selectable.
fn lines<'a>(
    view: &TrustView,
    cursor: usize,
    palette: &Palette,
    width: usize,
    inner: usize,
) -> (Vec<Line<'a>>, Option<usize>) {
    match view {
        TrustView::Unavailable(message) | TrustView::Failed(message) => {
            (said(message, width, palette.warn), None)
        }
        TrustView::Listed {
            rows,
            own_key_unknown,
        } => {
            let mut lines = vec![Line::from(Span::styled(
                "  Keys this repository trusts",
                crate::theme::heading(palette.fg),
            ))];
            // **stikk's sentence, above the list** — what being on it means, and what it does
            // not mean. A reader who skips it is the reader this view is for.
            for row in wrap_indented(WHAT_TRUST_MEANS, width, TOP) {
                lines.push(Line::from(Span::styled(
                    row,
                    Style::default().fg(palette.dim),
                )));
            }
            lines.push(Line::from(""));

            if let Some(note) = own_key_unknown {
                for row in wrap_indented(note, width, TOP) {
                    lines.push(Line::from(Span::styled(
                        row,
                        Style::default().fg(palette.warn),
                    )));
                }
                lines.push(Line::from(""));
            }

            if rows.is_empty() {
                lines.extend(empty_state(palette, width));
                return (lines, None);
            }
            let mut cursor_row = None;
            for (at, key) in rows.iter().enumerate() {
                // **The marker History and the patch list already use**, so a selection looks
                // the same wherever stikk offers one.
                let selected = at == cursor.min(rows.len().saturating_sub(1));
                if selected {
                    cursor_row = Some(lines.len());
                }
                let mut spans = vec![
                    Span::styled(
                        crate::theme::marker(selected),
                        Style::default().fg(palette.accent),
                    ),
                    // The id. prikk's id is repository text.
                    Span::styled(identifier(&key.key_id), Style::default().fg(palette.accent)),
                ];
                // **One wording for one claim** (Handoff C §2 and §3, A10): this row said
                // `— yours`, and the desktop app's sentence says what that means. Measured at
                // 60 and 72 columns — the widths `no_row_overflows_its_area_below_the_minimum`
                // draws every screen at — and the row is whole at both.
                if key.yours {
                    spans.push(Span::styled(
                        "  \u{2014} this is the key that would sign here",
                        Style::default().fg(palette.fg),
                    ));
                }
                lines.push(Line::from(spans));
                if selected {
                    // The whole row, to the view's edge (RFC 061 decision 4).
                    let row = lines.len() - 1;
                    if let Some(rows) = lines.get_mut(row..) {
                        crate::view::select_rows(rows, inner);
                    }
                }
                // The public key, **hard-split** the way Block detail splits a 64-hex id: it is
                // one value, and a word wrap would break it on nothing.
                for row in wrap_verbatim(&identifier(&key.public_key), width, UNDER) {
                    lines.push(Line::from(Span::styled(
                        row,
                        Style::default().fg(palette.dim),
                    )));
                }
                // **And prikk's own sentence where prikk marks the binding** (RFC 077 decision
                // 2): prikk 0.61 refuses two bindings it used to store and marks the ones an
                // earlier prikk stored, so a row drawn with the id alone would let a reader take
                // that id for a fingerprint of the key above it. The claim is core's, the
                // sentence is prikk's, drawn verbatim. **The key stays listed.** No `_` arm.
                match &key.soundness {
                    stikk_core::KeySoundness::Sound => {}
                    stikk_core::KeySoundness::Defective(message) => {
                        for row in wrap_indented(&inert(message), width, UNDER) {
                            lines.push(Line::from(Span::styled(
                                row,
                                Style::default().fg(palette.warn),
                            )));
                        }
                    }
                }
            }
            (lines, cursor_row)
        }
    }
}

/// What to show, and what to do, where nothing is adopted.
fn empty_state<'a>(palette: &Palette, width: usize) -> Vec<Line<'a>> {
    let mut lines = Vec::new();
    for row in wrap_indented(NONE_ADOPTED, width, TOP) {
        lines.push(Line::from(Span::styled(
            row,
            Style::default().fg(palette.fg),
        )));
    }
    lines.push(Line::from(""));
    // **prikk's command as text.** stikk does not run it, and a key that did would be a write
    // this view has no business offering.
    lines.push(Line::from(Span::styled(
        format!("{UNDER}{HOW_TO_ADOPT}"),
        Style::default().fg(palette.accent),
    )));
    lines.push(Line::from(""));
    for row in wrap_indented(WHERE_TO_GET_THE_KEY, width, TOP) {
        lines.push(Line::from(Span::styled(
            row,
            Style::default().fg(palette.warn),
        )));
    }
    lines
}

/// One message, wrapped — a band's reason, or prikk's refusal, and nothing else.
fn said<'a>(message: &str, width: usize, colour: ratatui::style::Color) -> Vec<Line<'a>> {
    wrap_indented(&inert(message), width, TOP)
        .into_iter()
        .map(|row| Line::from(Span::styled(row, Style::default().fg(colour))))
        .collect()
}

#[cfg(test)]
mod tests;

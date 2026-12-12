//! The History view (design VW-03, FR-010/011; RFC 006).
//!
//! Renders a ref's block lineage newest-first, preceded by a "queued" tier — the patches in the active
//! WAL that are *not yet history* (FR-010). prikk's history is block-granular (RFC 006, UD-09), so a
//! row is one sealed block: its short id, update-seq, kind, patch count, and lineage markers. Every
//! repository-sourced string is routed through [`crate::text::inert`] (threat model C-T2a).

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use stikk_core::HistoryView;
use stikk_prikk::BlockRow;

use crate::text::{compose, identifier, wrap_indented};
use crate::theme::Palette;
use crate::title::{Position, Title};
use crate::view::wrap_row;

/// The queued tier's label, and the indent its continuation rows line up under — the same columns,
/// so a wrapped sentence reads as one tier rather than as a second row of the lineage.
const TIER_LABEL: &str = "  queued   ";
const TIER_INDENT: &str = "           ";

/// The column a wrapped block row continues at: under the short id, past the two marker columns
/// (RFC 038 decision 3), so a row too long for the terminal still reads as one block rather than as
/// a second entry in the lineage.
const ROW_INDENT: &str = "    ";

/// Render the History view for `view`, with `cursor` marking the selected block, into `area`.
pub fn render(
    view: &HistoryView,
    cursor: usize,
    marked: Option<&str>,
    palette: &Palette,
    frame: &mut Frame,
    area: Rect,
) {
    let mut lines: Vec<Line> = Vec::new();

    // The "not yet history" tier (FR-010), in core's words: whose queue it is, and no line at all when
    // nothing is queued (RFC 028 decision 5). Core composes a ref name into its own sentence, so this
    // is a string of both kinds and takes **prose** — the rule that cannot drop a character (RFC 036
    // decision 4). The same ref is an identifier in this view's title.
    let text_width = usize::from(area.width.saturating_sub(2));
    if let Some(tier) = view.queued_tier() {
        // **Wrapped, never clipped** (RFC 024; carried into RFC 037 Handoff A §5 from RFC 036's
        // review). This was one `Line`, so at 80 columns the sentence was cut at the border
        // mid-word — and a long ref name in it was cut with it, which is the same defect RFC 036
        // fixed one view over in Changes.
        //
        // `wrap_indented` is the word wrap, and it is safe for this string even though it collapses
        // runs of whitespace: the prose around the name is stikk's own and holds single spaces, and
        // the name itself comes through the identifier rule, whose quoted form spells every space
        // ` ` precisely so that it survives a wrap (RFC 036 decision 3). A name too long for a
        // row is hard-split by `wrap_indented` rather than dropped, so every character of it is on
        // screen, in order.
        let sentence = compose(&tier);
        let first_row_room = text_width.saturating_sub(TIER_LABEL.chars().count()).max(1);
        let mut rows = wrap_indented(&sentence, first_row_room, "").into_iter();
        let head = rows.next().unwrap_or_default();
        lines.push(Line::from(vec![
            Span::styled(TIER_LABEL, Style::default().fg(palette.dim)),
            Span::styled(head, Style::default().fg(palette.warn)),
        ]));
        for row in rows {
            lines.push(Line::from(Span::styled(
                format!("{TIER_INDENT}{row}"),
                Style::default().fg(palette.warn),
            )));
        }
    }
    lines.push(Line::from(Span::styled(
        "  ─────────",
        Style::default().fg(palette.dim),
    )));
    // **The selected row's last line, not `cursor` plus a header count** (RFC 037 Handoff C §1).
    // A block row used to be exactly one `Line`, so the scroll could be arithmetic on the cursor.
    // Now that a long row wraps, the only thing that knows where a row sits is the loop that emits
    // it — the same reason stikk wraps by hand at all (RFC 023 F2). Recording the end line keeps
    // the whole of the selected row on screen, not just its first line.
    // **Rows counted in `usize`** (review v1 §2.1): a selected row past 65,535 could not be
    // brought on screen, because the scroll that follows the cursor saturated short of it.
    let mut selected_end = lines.len();

    if view.blocks.is_empty() {
        lines.push(Line::from(Span::styled(
            "  no sealed blocks on this ref yet",
            Style::default().fg(palette.dim),
        )));
    } else {
        for (i, row) in view.blocks.iter().enumerate() {
            let is_marked = marked == Some(row.block_id.as_str());
            let spans = block_spans(row, i == cursor, i == 0, is_marked, palette);
            // **Wrapped, never clipped** (RFC 024). A row carrying every marker at once — a
            // rollback merge that needs attestations and is the tip — is 85 columns, so at 80 it
            // lost `\u{2190} tip` entirely, and was cut mid-word before reaching it. Measured, not assumed.
            lines.extend(wrap_row(spans, text_width, ROW_INDENT, i == cursor));
            if i == cursor {
                selected_end = lines.len().saturating_sub(1);
            }
        }
    }

    // The title says a mark is set, because the marked row can be scrolled off screen.
    // One title builder, for every frame (RFC 060 review v1 C1). The mark is a state, so it stays
    // with the name; `d` is a key hint, so it goes with the group.
    let name = match marked {
        Some(_) => format!(
            "History \u{00b7} {} \u{00b7} \u{25cf} marked",
            identifier(&view.reff)
        ),
        None => format!("History \u{00b7} {}", identifier(&view.reff)),
    };
    // Keep the selected row visible, all of it: scroll so its last line is the bottom one.
    let inner_height = usize::from(area.height.saturating_sub(2)); // borders
    let scroll = selected_end.saturating_sub(inner_height.saturating_sub(1));

    // **And the title says what is hidden** (RFC 024 §4; RFC 060 Handoff C §2). The window has
    // always followed the cursor here, but a reader at 60 × 15 with forty blocks was never told that
    // there were rows above or below the six they could see — the same silence Block detail had.
    let position = Position::of(scroll, inner_height, lines.len());
    let title = Title::of(&name).position(position).render(area.width);
    let block = Block::default()
        .borders(Borders::ALL)
        .title(title)
        .style(Style::default().fg(palette.fg));

    // **No row may be wider than the area it is drawn in** (RFC 060 decision 2). This view
    // wraps its own rows to a width taken from `area`, and draws them through a `Paragraph`
    // with no `Wrap`: a row too wide would be cut, so it is recorded in tests instead.
    crate::text::record_overflow("History", &lines, usize::from(area.width.saturating_sub(2)));
    // **History's window follows the cursor and its title says nothing** — so where rows are hidden,
    // the guard names it (RFC 060 Handoff C §2).
    crate::text::record_cut("History", lines.len(), inner_height, position.is_some());
    // **Sliced, not scrolled** (review v1 §2.1): `Paragraph::scroll` counts in `u16`.
    frame.render_widget(
        Paragraph::new(crate::text::rows_from(lines, scroll)).block(block),
        area,
    );
}

/// One block row's fields: a selection marker, short id, update-seq, kind, patch count, and lineage
/// markers. Returned as spans rather than a `Line` so the caller can wrap it ([`wrap_spans`]) --
/// each field carries its own style, which a string wrap would flatten away.
fn block_spans<'a>(
    row: &'a BlockRow,
    selected: bool,
    is_tip: bool,
    marked: bool,
    palette: &Palette,
) -> Vec<Span<'a>> {
    // **Two different marks, in two columns** (RFC 038 decision 3): the cursor is where you are,
    // and `m`'s mark is what you set. One column could not show a row that is both, which is the
    // ordinary case right before `d`.
    let marker = crate::theme::marker(selected);
    let mark = if marked { "\u{25cf} " } else { "  " };
    let id_style = if selected {
        crate::theme::selected(palette)
    } else {
        Style::default().fg(palette.fg)
    };

    let mut spans = vec![
        Span::styled(marker, Style::default().fg(palette.accent)),
        Span::styled(mark, Style::default().fg(palette.warn)),
        Span::styled(short_id(&row.block_id), id_style),
        // **The padding is a minimum, and the separator comes after it** (RFC 037 Handoff C review
        // v1 §2). `{:<4}` and `{:<8}` pad a short value but add nothing to one that already fills
        // its width, so a 6-digit update-seq and an 8-character kind used to run straight into
        // what follows: `#123456ordinary9 patch(es)`, and `#4   ordinary1 patch(es)` one row down.
        // A reader cannot see where one value ends and the next begins, which is a wrong picture
        // rather than a narrow one. The trailing space is unconditional, so the columns separate
        // whatever either value's width.
        Span::styled(
            format!("  #{:<4} ", row.update_seq),
            Style::default().fg(palette.dim),
        ),
        Span::styled(
            format!("{:<8} ", identifier(&row.kind)),
            Style::default().fg(palette.fg),
        ),
        Span::styled(
            format!("{} patch(es)", row.patches),
            Style::default().fg(palette.dim),
        ),
    ];
    if row.rollback_block {
        spans.push(Span::styled(
            "  [rollback]",
            Style::default().fg(palette.warn),
        ));
    }
    if row.required_attestations > 0 {
        spans.push(Span::styled(
            format!("  needs {} attestation(s)", row.required_attestations),
            Style::default().fg(palette.warn),
        ));
    }
    if is_tip {
        spans.push(Span::styled("  ← tip", Style::default().fg(palette.ok)));
    }
    spans
}

/// A short, display-only prefix of an object id (never fabricated — a plain prefix, rendered as the
/// identifier it is).
fn short_id(id: &str) -> String {
    let inert_id = identifier(id);
    // The same form a seal confirmation names a patch by (`stikk_core::confirm::SHORT_ID_CHARS`).
    let short: String = inert_id
        .chars()
        .take(stikk_core::confirm::SHORT_ID_CHARS)
        .collect();
    short
}

#[cfg(test)]
mod tests;

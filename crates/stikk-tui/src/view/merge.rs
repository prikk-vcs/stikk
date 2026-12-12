//! The Merge plan view: prikk's own plan for bringing one branch into another (`FR-080`/`FR-081`;
//! RFC 047 decision 4).
//!
//! # What this view is careful to say
//!
//! - **The plan is prikk's, word for word.** Exactly one line of it is read anywhere in stikk
//!   (`evidence outcome:`), and that read decides only whether a merge is offered. Everything
//!   drawn here is drawn verbatim, wrapped and never reflowed, and nothing is summarised,
//!   ranked or coloured by what it says.
//! - **The baseline is shown because the reader should be able to check it.** stikk chose it
//!   (decision 3), prikk did not, and a plan is only as true as the block it was computed from.
//! - **`Enter` is offered only where prikk would merge** (decision 6). prikk merges nothing but
//!   a pair it has proven `Confluent`, so for any other outcome the view says so in one line
//!   rather than offering a key whose only answer is a refusal.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use stikk_core::MergePlanView;

use crate::text::{identifier, inert, wrap_indented, wrap_verbatim};
use crate::theme::Palette;
use crate::title::{Position, Title};

/// Indents: the heading rows, and prikk's own lines under them.
const TOP: &str = "  ";
const PLAN: &str = "    ";
/// The heading's hanging indent, under the first name and past the opening margin.
const HEADING_HANG: &str = "      ";

/// Render the Merge plan for `view` into `area`, scrolled to `offset` (clamped here and written
/// back).
pub fn render(
    view: &MergePlanView,
    scrolled: &crate::overlay::Scroll,
    palette: &Palette,
    frame: &mut Frame,
    area: Rect,
) {
    let width = usize::from(area.width.saturating_sub(3));
    let lines = merge_lines(view, palette, width);

    // **Rows counted in `usize`** (review v1 §2.1): a `u16` max saturated at 65,535, which told
    // the program the end was on screen when it was not.
    let viewport = usize::from(area.height.saturating_sub(2));
    let max_offset = lines.len().saturating_sub(viewport);
    let scroll = scrolled.offset().min(max_offset);
    // **The program is told how far this goes** (RFC 067 decision 4): it holds no
    // offsets any more, so without the max it could not know the end was on screen.
    // **One call, so the end is settled from the offset this draw used** (review v2 §2.3).
    scrolled.note(scroll, max_offset, viewport);

    // **"prikk's plan"**, not "the merge": nothing here merges, and a title that implied one
    // would be the view promising what the keys do not do.
    // One title builder, for every frame (RFC 060 review v1 C1).
    let position = Position::of(scroll, viewport, lines.len());
    let title = Title::of("Merge plan \u{00b7} prikk's own")
        .position(position)
        .render(area.width);

    let block = Block::default()
        .borders(Borders::ALL)
        .title(title)
        .style(Style::default().fg(palette.fg));
    // **No row may be wider than the area it is drawn in** (RFC 060 decision 2). This view
    // wraps its own rows to a width taken from `area`, and draws them through a `Paragraph`
    // with no `Wrap`: a row too wide would be cut, so it is recorded in tests instead.
    crate::text::record_overflow(
        "Merge plan",
        &lines,
        usize::from(area.width.saturating_sub(2)),
    );
    crate::text::record_cut("Merge plan", lines.len(), viewport, position.is_some());
    // **Sliced, not scrolled** (review v1 §2.1): `Paragraph::scroll` counts in `u16`.
    frame.render_widget(
        Paragraph::new(crate::text::rows_from(lines, scroll)).block(block),
        area,
    );
}

/// Every row, already wrapped to `width`, so the caller's scroll clamp is exact (RFC 023 F2).
fn merge_lines<'a>(view: &MergePlanView, palette: &Palette, width: usize) -> Vec<Line<'a>> {
    let mut lines: Vec<Line> = Vec::new();

    // The two names under the identifier rule and stikk's role words under the prose one (RFC
    // 036). `(marked)` and `(selected)` are the picker's own words, said here because only this
    // layer knows which key chose which side -- Compare's heading, for Compare's reason.
    let heading = format!(
        "{} (marked)  \u{2192}  {} (selected)",
        identifier(&view.from),
        identifier(&view.into)
    );
    for row in crate::view::wrap_hanging(&heading, width, TOP, HEADING_HANG) {
        lines.push(Line::from(Span::styled(
            row,
            crate::theme::heading(palette.accent),
        )));
    }
    // **stikk's sentence, naming stikk's own choice.** The baseline is not prikk's answer to a
    // question stikk asked; it is stikk's answer, which prikk then computed the plan from.
    for row in wrap_indented(
        &format!(
            "from the baseline block {} \u{2014} the latest block both branches hold, which \
             stikk found and prikk was given",
            identifier(&view.baseline_short())
        ),
        width,
        TOP,
    ) {
        lines.push(Line::from(Span::styled(
            row,
            Style::default().fg(palette.dim),
        )));
    }

    // **prikk's own sentence for the next step** (RFC 076 decision 4, prikk ≥ 0.60): verbatim
    // under the prose rule, never matched on. Absent below 0.60.
    if let Some(next) = &view.next_step {
        for row in wrap_indented(
            &crate::text::compose(&[stikk_core::Piece::said(next)]),
            width,
            TOP,
        ) {
            lines.push(Line::from(Span::styled(
                row,
                Style::default().fg(palette.fg),
            )));
        }
    }

    // **The one line about what can be done here** (decision 6), and it is stikk's: prikk's
    // plan says what the pair is, not what stikk offers for it.
    lines.push(Line::from(""));
    let (offer, style) = if view.outcome.is_confluent() {
        (
            "Enter merges the marked branch into the selected one \u{2014} you confirm first."
                .to_string(),
            Style::default().fg(palette.accent),
        )
    } else {
        (
            stikk_core::not_confluent(view.outcome),
            Style::default().fg(palette.warn),
        )
    };
    for row in wrap_indented(&offer, width, TOP) {
        lines.push(Line::from(Span::styled(row, style)));
    }

    lines.push(Line::from(""));
    for row in wrap_indented("prikk's plan, as prikk printed it:", width, TOP) {
        lines.push(Line::from(Span::styled(
            row,
            Style::default().fg(palette.dim),
        )));
    }
    // **Verbatim, in order, and hard-wrapped** (`ER-02`, RFC 024): prikk's plan is laid out --
    // `label: value` rows and an indented report -- so re-flowing it on whitespace would lose the
    // shape prikk gave it. A long line wraps rather than clips, as every other verbatim block in
    // stikk does.
    for line in &view.lines {
        if line.trim().is_empty() {
            lines.push(Line::from(""));
            continue;
        }
        for row in wrap_verbatim(&inert(line), width, PLAN) {
            lines.push(Line::from(Span::styled(
                row,
                Style::default().fg(palette.fg),
            )));
        }
    }
    lines
}

#[cfg(test)]
mod tests;

//! The Verify view: prikk's verdict on whether the repository is sound (`FR-100`; RFC 040).
//!
//! **Opened on demand only** (`V`, or the palette), because `verify` scans the whole repository.
//! `r` re-runs it, `v` shows prikk's own JSON.
//!
//! # What this view is careful to say
//!
//! - **The verdict is from this run.** A verdict is about the moment it was taken (RFC 040
//!   decision 4), so the heading says so and nothing is cached across runs.
//! - **stikk never says *prikk refused* about a damaged repository.** prikk exits 1 *with* a
//!   complete report when it finds damage (F2), and the seam reads that as the report it is. By
//!   the time anything reaches this view, the only question left is what prikk said.
//! - **The standing sentence is always here**, sound or damaged (decision 3). prikk's
//!   `item-failure` message ends *"see item outcomes above"*, and in JSON there is no "above":
//!   those outcomes live only in the prose report. Naming the terminal is what makes showing
//!   prikk's pointer honest instead of a dead end.
//! - **Nothing is acted on.** Verify repairs nothing and clears no lock (decision 4).

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use stikk_core::{JSON_OMITS, VerifyView};

use crate::text::{compose, wrap_indented, wrap_verbatim};
use crate::theme::Palette;
use crate::title::{Position, Title};

const TOP: &str = "  ";
const ROW: &str = "    ";
const DETAIL: &str = "      ";
/// One step further in than [`DETAIL`]: where prikk's own words sit under the label that names
/// them (RFC 089 decision 3).
const QUOTE: &str = "        ";

/// **The label this front end draws over prikk's own words** (`ER-02`), as Changes' warning band
/// and the refusal card draw it. **stikk's words are never under it.**
const PRIKK_REPORTED: &str = "prikk reported \u{2014}";

/// Render the Verify view into `area`.
pub fn render(
    view: &VerifyView,
    raw: bool,
    refreshing: bool,
    scrolled: &crate::overlay::Scroll,
    palette: &Palette,
    frame: &mut Frame,
    area: Rect,
) {
    let width = usize::from(area.width.saturating_sub(3));
    let lines = verify_lines(view, raw, palette, width);

    // **Rows counted in `usize`** (review v1 §2.1): a `u16` max saturated at 65,535, which told
    // the program the end was on screen when it was not.
    let viewport = usize::from(area.height.saturating_sub(2));
    let max_offset = lines.len().saturating_sub(viewport);
    let scroll = scrolled.offset().min(max_offset);
    // **The program is told how far this goes** (RFC 067 decision 4): it holds no
    // offsets any more, so without the max it could not know the end was on screen.
    // **One call, so the end is settled from the offset this draw used** (review v2 §2.3).
    scrolled.note(scroll, max_offset, viewport);

    // **"from this run"**, never a time: stikk has no clock policy beyond its own session (RFC
    // 040 decision 4), and a wall-clock time would be a precision it has not earned.
    // **One title builder, for every frame** (RFC 060 review v1 C1): the name is shortened from its
    // end where it must be, and the position is never cut. **The keys are on the key line** (RFC 061
    // decision 5), so the title is a name and a position, and nothing of it has to pay for them.
    let position = Position::of(scroll, viewport, lines.len());
    // **What the reader is looking at is core's claim** (Handoff C §3, B2), and this is the
    // terminal's wording of it. No `_` arm.
    let name = match stikk_core::Showing::of(refreshing) {
        stikk_core::Showing::ThePreviousVerdict => {
            "Verify \u{00b7} re-running \u{2014} the previous verdict"
        }
        // The body labels the raw block itself, so the title does not repeat it.
        stikk_core::Showing::ThisRun => "Verify \u{00b7} this run",
    };
    let title = Title::of(name).position(position).render(area.width);

    let block = Block::default()
        .borders(Borders::ALL)
        .title(title)
        .style(Style::default().fg(palette.fg));
    // **No row may be wider than the area it is drawn in** (RFC 060 decision 2). This view
    // wraps its own rows to a width taken from `area`, and draws them through a `Paragraph`
    // with no `Wrap`: a row too wide would be cut, so it is recorded in tests instead.
    crate::text::record_overflow("Verify", &lines, usize::from(area.width.saturating_sub(2)));
    crate::text::record_cut("Verify", lines.len(), viewport, position.is_some());
    // **Sliced, not scrolled** (review v1 §2.1): `Paragraph::scroll` counts in `u16`.
    frame.render_widget(
        Paragraph::new(crate::text::rows_from(lines, scroll)).block(block),
        area,
    );
}

/// Every row, already wrapped to `width`, so the caller's scroll clamp is exact (RFC 023 F2).
fn verify_lines<'a>(
    view: &VerifyView,
    raw: bool,
    palette: &Palette,
    width: usize,
) -> Vec<Line<'a>> {
    let mut lines: Vec<Line> = Vec::new();
    let say = |lines: &mut Vec<Line<'a>>, text: &str, indent: &str, style: Style| {
        for row in wrap_indented(text, width, indent) {
            lines.push(Line::from(Span::styled(row, style)));
        }
    };

    let Some(checked) = view.checked() else {
        // Below the band: stikk's own voice about stikk's own limit (`C-T4d`). **Never a
        // verdict** -- a repository nobody checked is not a repository found sound.
        if let Some(reason) = view.unreported_reason() {
            say(&mut lines, &reason, TOP, Style::default().fg(palette.dim));
        }
        return lines;
    };

    // **The verdict first**, in stikk's words: prikk has no single sentence for "sound".
    say(
        &mut lines,
        &checked.verdict(),
        TOP,
        Style::default().fg(if checked.ok { palette.ok } else { palette.warn }),
    );

    // Then each failing condition, in prikk's own words (`ER-02`). The id is a name and the
    // message is prose, so `compose` renders each under its own rule (RFC 036).
    //
    // **And a sentence where there is none** (Handoff C §3, B1): this view was silent there, and
    // silence under a verdict can read as *nothing was checked*. The claim is core's. No `_` arm.
    if let stikk_core::Conditions::NoneFailed = checked.condition_claim() {
        lines.push(Line::from(""));
        say(
            &mut lines,
            "prikk reported no failed condition.",
            TOP,
            Style::default().fg(palette.dim),
        );
    }
    // **And what prikk attached to the verdict** (RFC 076 decision 3). prikk 0.60 stopped failing
    // a verdict over received history signed by a key this repository has not adopted: it says so
    // beside a sound verdict instead. A screen that showed only the verdict and the conditions
    // would say *sound* and *no failed condition* over history nothing has verified. The claim is
    // core's; each sentence under it is prikk's own, verbatim. No `_` arm.
    let attached = checked.attached();
    let heading = match attached {
        stikk_core::Attached::Nothing => None,
        stikk_core::Attached::ReceivedHistory(count) => Some(format!(
            "{count} object(s) of received history signed by keys this repository has not adopted \
             — not verified"
        )),
        stikk_core::Attached::Publications(count) => {
            Some(format!("{count} ref publication(s) still in flight"))
        }
        stikk_core::Attached::Both(received, publications) => Some(format!(
            "{received} object(s) of received history signed by keys this repository has not \
             adopted — not verified, and {publications} ref publication(s) still in flight"
        )),
    };
    if let Some(heading) = heading {
        lines.push(Line::from(""));
        say(&mut lines, &heading, TOP, Style::default().fg(palette.warn));
        for row in &checked.received {
            let text = compose(&[stikk_core::Piece::said(&row.message)]);
            for line in crate::view::wrap_hanging(&text, width, &format!("{ROW}· "), DETAIL) {
                lines.push(Line::from(Span::styled(
                    line,
                    Style::default().fg(palette.fg),
                )));
            }
        }
        for row in &checked.publications {
            let text = compose(&[stikk_core::Piece::said(&row.message)]);
            for line in crate::view::wrap_hanging(&text, width, &format!("{ROW}· "), DETAIL) {
                lines.push(Line::from(Span::styled(
                    line,
                    Style::default().fg(palette.fg),
                )));
            }
        }
    }

    // **And what prikk set aside** (RFC 084 decision 7): from prikk 0.66 a record only closed
    // branches reach, signed by a key that does not count here, is reported and the verdict stays
    // sound. Drawn as information, as received history above is -- the claim and its count are
    // core's, each sentence under it prikk's own, and **the verdict is prikk's, unchanged**.
    if let Some(heading) = checked.set_aside_claim() {
        lines.push(Line::from(""));
        say(&mut lines, &heading, TOP, Style::default().fg(palette.warn));
        // **prikk's sentence alone** (amended 2026-12-14): it already names the record, the key
        // and the closed branch, so the row stikk drew above it said the same three things again
        // -- a 64-character id twice on an 80-column screen. Drawn as `received_unadopted[]`'s
        // sentence is, which is the shape this list was always meant to follow.
        for row in &checked.set_aside {
            let text = compose(&[stikk_core::Piece::said(&row.message)]);
            for line in crate::view::wrap_hanging(&text, width, &format!("{ROW}\u{b7} "), DETAIL) {
                lines.push(Line::from(Span::styled(
                    line,
                    Style::default().fg(palette.fg),
                )));
            }
        }
    }

    // **And what prikk noted about a block that doesn't replay** (RFC 089 decision 3): from prikk
    // 0.71 a block nothing local reaches is noted and the repository passes, where 0.70 failed the
    // verdict over the same delivery. So this view would have said *sound* and nothing else over
    // the one thing prikk said about that block.
    //
    // **Two voices, one row each, and never run together** (`C-T2b`, `ER-02`): stikk's own
    // sentence for what prikk's fields establish, then prikk's reason **under the label that says
    // whose words follow** -- the same label this front end draws over prikk's text everywhere
    // else. prikk writes no sentence for a note, which is why stikk has one at all here.
    if let Some(heading) = checked.not_replayed_claim() {
        lines.push(Line::from(""));
        say(&mut lines, &heading, TOP, Style::default().fg(palette.warn));
        for row in &checked.not_replayed {
            // **stikk's sentence**, composed from core's pieces so the block's id is drawn under
            // the identifier rule and the rest as prose (RFC 036).
            let text = compose(&row.claim_row());
            for line in crate::view::wrap_hanging(&text, width, &format!("{ROW}\u{b7} "), DETAIL) {
                lines.push(Line::from(Span::styled(
                    line,
                    Style::default().fg(palette.fg),
                )));
            }
            // **And then prikk's, labelled.** stikk's sentence is never under this label.
            say(
                &mut lines,
                PRIKK_REPORTED,
                DETAIL,
                Style::default().fg(palette.dim),
            );
            let reason = compose(&[stikk_core::Piece::said(&row.reason)]);
            for line in crate::view::wrap_hanging(&reason, width, QUOTE, QUOTE) {
                lines.push(Line::from(Span::styled(
                    line,
                    Style::default().fg(palette.fg),
                )));
            }
        }
    }

    // **And the temporary files prikk warned about** (RFC 077 decision 3): prikk 0.61 reports the
    // debris an atomic replace left and leaves the verdict sound, so this view would have said
    // *sound* over files prikk had just named. The claim is core's; the paths are prikk's. **No
    // action is offered** -- removing files inside `.prikk/` is not stikk's to do, so prikk's own
    // way out is named as text. No `_` arm.
    let temps = match checked.temps_found() {
        stikk_core::TempsFound::Nothing => None,
        stikk_core::TempsFound::Stale(count) => Some(format!(
            "{count} temporary file(s) left by a writer that is gone \u{2014} nothing is lost"
        )),
        stikk_core::TempsFound::CannotJudge(count) => Some(format!(
            "{count} temporary file(s) whose writer cannot be judged \u{2014} nothing is lost"
        )),
        stikk_core::TempsFound::Both(stale, cannot) => Some(format!(
            "{stale} temporary file(s) left by a writer that is gone, and {cannot} whose writer \
             cannot be judged \u{2014} nothing is lost"
        )),
    };
    if let Some(heading) = temps {
        lines.push(Line::from(""));
        say(&mut lines, &heading, TOP, Style::default().fg(palette.warn));
        for row in &checked.temps.stale {
            let text = compose(&[stikk_core::Piece::name(&row.path)]);
            for line in crate::view::wrap_hanging(&text, width, &format!("{ROW}\u{b7} "), DETAIL) {
                lines.push(Line::from(Span::styled(
                    line,
                    Style::default().fg(palette.fg),
                )));
            }
        }
        for row in &checked.temps.unjudgeable {
            let text = compose(&[
                stikk_core::Piece::name(&row.path),
                stikk_core::Piece::said("  \u{2014}  "),
                stikk_core::Piece::said(why_not_judged(row.reason)),
            ]);
            for line in crate::view::wrap_hanging(&text, width, &format!("{ROW}\u{b7} "), DETAIL) {
                lines.push(Line::from(Span::styled(
                    line,
                    Style::default().fg(palette.fg),
                )));
            }
        }
        // **prikk's way out, as words.** Planned first, which is what prikk's own warning says.
        say(
            &mut lines,
            &format!(
                "prikk removes them: run `{}` first, then `{}`.",
                stikk_core::REMOVE_STALE_TEMPS_PLAN,
                stikk_core::REMOVE_STALE_TEMPS
            ),
            DETAIL,
            Style::default().fg(palette.dim),
        );
    }

    // **And how many warnings prikk printed that this view does not draw** (RFC 078 decision 4).
    // prikk counts every kind in `warning_counts` and leaves the verdict sound, so Verify said
    // *sound* alone over 19 kinds of warning at 0.63 -- the two above being the only ones stikk
    // shows. **The claim is core's and the number is prikk's**; no sentence here is written for
    // any kind, because prikk's JSON carries none for most of them and stikk is not the author of
    // prikk's findings. No `_` arm.
    match checked.other_warnings() {
        stikk_core::OtherWarnings::Nothing => {}
        stikk_core::OtherWarnings::Printed(count) => {
            lines.push(Line::from(""));
            say(
                &mut lines,
                &format!(
                    "prikk printed {count} other warning(s) that stikk doesn't show. `{}` shows \
                     them.",
                    stikk_core::SHOW_PRIKK_WARNINGS
                ),
                TOP,
                Style::default().fg(palette.warn),
            );
        }
    }

    if !checked.conditions.is_empty() {
        lines.push(Line::from(""));
        for condition in &checked.conditions {
            // **Wrapped to its own gutter, not to the panel's width.** prikk's condition
            // messages are a sentence long and wrap at 80 columns; laying them out to the full
            // width and then pushing them right by the marker lost a word off the border, which
            // is how this was caught.
            let text = compose(&condition.row());
            let mut rows =
                crate::view::wrap_hanging(&text, width, &format!("{ROW}! "), DETAIL).into_iter();
            if let Some(head) = rows.next() {
                let (marker, rest) = head.split_at(ROW.len() + 2);
                lines.push(Line::from(vec![
                    Span::styled(marker.to_string(), Style::default().fg(palette.warn)),
                    Span::styled(rest.to_string(), Style::default().fg(palette.fg)),
                ]));
            }
            for rest in rows {
                lines.push(Line::from(Span::styled(
                    rest,
                    Style::default().fg(palette.fg),
                )));
            }
        }
    }

    // **And what prikk found wrong with publication trust** (RFC 077 §4, finding F-A). prikk's
    // `publication-trust` condition above says only *"repository has publication-trust issues"*;
    // a reader was told their repository failed and not what failed, while prikk's own `verify`
    // named the damaged chain and said how to get out of it. prikk's sentence, whole, with
    // prikk's code as its label and the object or key it is about where prikk names one.
    if !checked.trust_issues.is_empty() {
        lines.push(Line::from(""));
        say(
            &mut lines,
            &format!(
                "publication trust \u{2014} {} reported by prikk:",
                checked.trust_issues.len()
            ),
            TOP,
            Style::default().fg(palette.warn),
        );
        for issue in &checked.trust_issues {
            let mut pieces = vec![
                stikk_core::Piece::name(&issue.code),
                stikk_core::Piece::said("  "),
                stikk_core::Piece::said(&issue.message),
            ];
            for (label, value) in [("block", &issue.object_id), ("key", &issue.key_id)] {
                if let Some(value) = value {
                    pieces.push(stikk_core::Piece::said(format!("  ({label} ")));
                    pieces.push(stikk_core::Piece::name(value));
                    pieces.push(stikk_core::Piece::said(")"));
                }
            }
            let text = compose(&pieces);
            for line in crate::view::wrap_hanging(&text, width, &format!("{ROW}! "), DETAIL) {
                lines.push(Line::from(Span::styled(
                    line,
                    Style::default().fg(palette.fg),
                )));
            }
        }
    }

    // **Always, sound or damaged** (RFC 040 decision 3). It is a standing property of prikk's
    // JSON, not of this verdict, and a sentence that appeared only on failure would read as part
    // of the failure instead of as a limit of the report.
    lines.push(Line::from(""));
    say(
        &mut lines,
        JSON_OMITS,
        TOP,
        Style::default().fg(palette.dim),
    );

    // prikk's session coverage, where prikk reported any. Silence means prikk said nothing, never
    // zero sessions (`C-T2c'`).
    if let Some(sentence) = checked.sessions_sentence() {
        lines.push(Line::from(""));
        say(&mut lines, &sentence, TOP, Style::default().fg(palette.dim));
    }

    // The stages, in prikk's order. **Nothing counts or names them**: 0.39 reports 14 and 0.51
    // reports 17, both measured.
    lines.push(Line::from(""));
    say(
        &mut lines,
        &format!(
            "stages \u{2014} {} reported by prikk:",
            checked.stages.len()
        ),
        TOP,
        Style::default().fg(palette.dim),
    );
    for stage in &checked.stages {
        let text = compose(&stage.row());
        let style = if stage.is_evaluated() {
            Style::default().fg(palette.fg)
        } else {
            // Anything that is not prikk's plain `evaluated` is worth a reader's eye -- including
            // a word stikk has not measured, which is exactly the case it must not quietly
            // normalise.
            Style::default().fg(palette.warn)
        };
        // A `failed` stage carries prikk's whole message, so these wrap too.
        for row in crate::view::wrap_hanging(&text, width, ROW, DETAIL) {
            lines.push(Line::from(Span::styled(row, style)));
        }
    }

    if raw {
        // prikk's own report, bounded by core and laid out verbatim: its nesting and the
        // whitespace inside its strings are part of what a raw view is for.
        lines.push(Line::from(""));
        say(
            &mut lines,
            "prikk's own report:",
            TOP,
            Style::default().fg(palette.dim),
        );
        for row in &checked.raw {
            for wrapped in wrap_verbatim(row, width, ROW) {
                lines.push(Line::from(Span::styled(
                    wrapped,
                    Style::default().fg(palette.fg),
                )));
            }
        }
    }

    lines
}

/// **Why prikk could not judge a temporary file's writer, in stikk's words** (RFC 077 decision 3).
///
/// prikk's JSON gives an id here and no sentence -- the prose is in its text output, which stikk
/// does not read -- so this is stikk's own wording of prikk's closed set, matched with no `_` arm:
/// a reason prikk adds is refused by the reader, never worded by a guess here.
fn why_not_judged(reason: stikk_prikk::UnjudgeableReason) -> &'static str {
    match reason {
        stikk_prikk::UnjudgeableReason::OldStyleName => {
            "its name does not say which machine wrote it (an earlier prikk)"
        }
        stikk_prikk::UnjudgeableReason::OtherMachineOrNamespace => {
            "its name says another machine, or another pid namespace, wrote it"
        }
        stikk_prikk::UnjudgeableReason::MachineNotEstablished => {
            "this machine's own identity cannot be read, so the name cannot be compared"
        }
        stikk_prikk::UnjudgeableReason::PidUnreadable => {
            "the system would not say whether that writer is still running"
        }
    }
}

#[cfg(test)]
mod tests;

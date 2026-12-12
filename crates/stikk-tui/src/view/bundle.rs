//! The Bundle view: what one bundle file **is**, and what importing it would **change**
//! (`FR-091`; RFC 050 decision 3).
//!
//! # What this view is careful to say
//!
//! - **prikk's verification is prikk's, word for word** — including the caveat that the check is
//!   structural only and *"a verified bundle is not yet a trusted one"*. That sentence is why
//!   the view shows the verification at all rather than a green tick.
//! - **"Sealed by" is never a trust claim.** prikk's key ids are drawn with prikk's own
//!   continuity note beside them, because the ids alone read as an assurance nobody gave.
//! - **The sentence is stikk's and the names are prikk's**, drawn in different spans: *"your
//!   branch"* is stikk's chrome, `heads/main` is repository text through `identifier`, and a
//!   path is repository text through `inert` (`C-T2a`, RFC 036).
//! - **Nothing here acts.** Importing is RFC 050's Handoff B, so the view advertises no key
//!   that would do nothing.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use stikk_core::{BUNDLE_EFFECTS_SHOWN, BundleOpened, BundleView, unshown_effects_line};
use stikk_prikk::BundleEffect;

use crate::text::{identifier, inert, wrap_indented, wrap_verbatim};
use crate::theme::Palette;
use crate::title::{Position, Title};

/// Indents: the heading rows, and prikk's own lines and the lists under them.
const TOP: &str = "  ";
const QUOTED: &str = "    ";
/// One step further in: what stikk says **about** a line drawn at [`QUOTED`].
const BENEATH: &str = "      ";

/// Render `opened` into `area`, scrolled to `offset` (clamped here and written back).
pub fn render(
    opened: &BundleOpened,
    scrolled: &crate::overlay::Scroll,
    palette: &Palette,
    frame: &mut Frame,
    area: Rect,
) {
    let width = usize::from(area.width.saturating_sub(3));
    let lines = match opened {
        BundleOpened::Read(view) => read_lines(view, palette, width),
        BundleOpened::Refused { path, message } => refused_lines(path, message, palette, width),
        BundleOpened::Unavailable(message) => stikk_said(message, palette, width),
    };

    // **Rows counted in `usize`** (review v1 §2.1): a `u16` max saturated at 65,535, which told
    // the program the end was on screen when it was not.
    let viewport = usize::from(area.height.saturating_sub(2));
    let max_offset = lines.len().saturating_sub(viewport);
    let scroll = scrolled.offset().min(max_offset);
    // **The program is told how far this goes** (RFC 067 decision 4): it holds no
    // offsets any more, so without the max it could not know the end was on screen.
    // **One call, so the end is settled from the offset this draw used** (review v2 §2.3).
    scrolled.note(scroll, max_offset, viewport);

    // **"Bundle"**, not "Import": nothing here imports, and a title that implied one would be
    // the view promising what the keys do not do.
    // One title builder, for every frame (RFC 060 review v1 C1).
    let position = Position::of(scroll, viewport, lines.len());
    let title = Title::of("Bundle \u{00b7} read only")
        .position(position)
        .render(area.width);

    let block = Block::default()
        .borders(Borders::ALL)
        .title(title)
        .style(Style::default().fg(palette.fg));
    // **No row may be wider than the area it is drawn in** (RFC 060 decision 2). This view
    // wraps its own rows to a width taken from `area`, and draws them through a `Paragraph`
    // with no `Wrap`: a row too wide would be cut, so it is recorded in tests instead.
    crate::text::record_overflow("Bundle", &lines, usize::from(area.width.saturating_sub(2)));
    crate::text::record_cut("Bundle", lines.len(), viewport, position.is_some());
    // **Sliced, not scrolled** (review v1 §2.1): `Paragraph::scroll` counts in `u16`.
    frame.render_widget(
        Paragraph::new(crate::text::rows_from(lines, scroll)).block(block),
        area,
    );
}

/// A band: **stikk's own sentence**, and nothing else. There is no file to name beyond the one
/// the reader just typed and no prikk to quote, because nothing was spawned.
fn stikk_said<'a>(message: &str, palette: &Palette, width: usize) -> Vec<Line<'a>> {
    let mut lines = Vec::new();
    for row in wrap_indented(message, width, TOP) {
        lines.push(Line::from(Span::styled(
            row,
            Style::default().fg(palette.dim),
        )));
    }
    lines
}

/// A file prikk would not read: **the path, a label naming prikk, and prikk's words** — and no
/// preview, because `open_bundle` never asked for one.
///
/// **The path is here because prikk's refusal often is not** (review v1 C1): *"malformed
/// persisted data: …"* names no file, so without this a mistyped path and a damaged download
/// read the same. **The label is here because the words are prikk's**: the read screen puts
/// prikk's lines under *"prikk's verification, as prikk printed it:"*, and bare prose in the
/// same panel would read as stikk's own.
fn refused_lines<'a>(path: &str, message: &str, palette: &Palette, width: usize) -> Vec<Line<'a>> {
    let mut lines: Vec<Line> = Vec::new();
    for row in wrap_verbatim(&inert(path), width, TOP) {
        lines.push(Line::from(Span::styled(
            row,
            crate::theme::heading(palette.accent),
        )));
    }
    lines.push(Line::from(""));
    lines.push(dim("prikk could not read it:", palette, width));
    // **Wrapped as prikk's lines are on the read screen**, not as stikk's prose: hard-wrapped
    // at the quoted indent, so a long refusal keeps the shape prikk gave it (RFC 024).
    for line in message.lines() {
        if line.trim().is_empty() {
            lines.push(Line::from(""));
            continue;
        }
        for row in wrap_verbatim(&inert(line), width, QUOTED) {
            lines.push(Line::from(Span::styled(
                row,
                Style::default().fg(palette.warn),
            )));
        }
    }
    lines
}

/// Every row, already wrapped to `width`, so the caller's scroll clamp is exact (RFC 023 F2).
fn read_lines<'a>(view: &BundleView, palette: &Palette, width: usize) -> Vec<Line<'a>> {
    let mut lines: Vec<Line> = Vec::new();

    // The path, resolved, as the reader must be able to check it: it is what prikk read.
    for row in wrap_verbatim(&inert(&view.path), width, TOP) {
        lines.push(Line::from(Span::styled(
            row,
            crate::theme::heading(palette.accent),
        )));
    }

    // ---- prikk's verification, verbatim, under prikk's own bar.
    lines.push(Line::from(""));
    lines.push(dim(
        "prikk's verification, as prikk printed it:",
        palette,
        width,
    ));
    for line in &view.verified {
        if line.trim().is_empty() {
            lines.push(Line::from(""));
            continue;
        }
        for row in wrap_verbatim(&inert(line), width, QUOTED) {
            lines.push(Line::from(Span::styled(
                row,
                Style::default().fg(palette.fg),
            )));
        }
    }

    // ---- what it would change, against which branch.
    lines.push(Line::from(""));
    // **The bundle's own ref, alone.** The local side used to be here too, as
    // `<bundle> -> your <local>`; the label below now says it, and saying it twice in two rows
    // made the sentence under them read as a statement about both (review v1 C1).
    let heading = format!(
        "This bundle carries {}",
        identifier(&view.preview.bundle_ref)
    );
    for row in crate::view::wrap_hanging(&heading, width, TOP, "      ") {
        lines.push(Line::from(Span::styled(
            row,
            crate::theme::heading(palette.accent),
        )));
    }
    // **The same label the import card carries** (review v1 C1): beside an advertised `I`, a
    // sentence like *"it would bring it forward"* reads as what the key does. It is what prikk's
    // preview measured about a branch an import leaves exactly as it is.
    for row in crate::view::wrap_hanging(
        &format!(
            "{} {} {}",
            stikk_core::COMPARED_WITH_BEFORE,
            identifier(&view.preview.local_ref),
            stikk_core::COMPARED_WITH_AFTER
        ),
        width,
        TOP,
        "    ",
    ) {
        lines.push(Line::from(Span::styled(
            row,
            Style::default().fg(palette.dim),
        )));
    }
    for row in wrap_indented(view.sentence, width, QUOTED) {
        lines.push(Line::from(Span::styled(
            row,
            Style::default().fg(palette.fg),
        )));
    }
    // **prikk's reason, verbatim, under stikk's sentence** (`ER-02`) -- why it conflicts is
    // prikk's to say, and stikk's sentence above says only that it does.
    if let Some(detail) = view.conflict_detail() {
        lines.push(Line::from(""));
        for row in wrap_verbatim(&inert(detail), width, QUOTED) {
            lines.push(Line::from(Span::styled(
                row,
                Style::default().fg(palette.warn),
            )));
        }
    }

    // ---- the effects.
    lines.push(Line::from(""));
    // **How many files would change is core's claim** (Handoff C §3, A8); these are its three
    // sentences, which both front ends say now. No `_` arm.
    let total = view.preview.effects.len();
    lines.push(dim(
        &match view.effect_count() {
            stikk_core::EffectCount::Nothing => "No files would change.".to_string(),
            stikk_core::EffectCount::One => "One file would change:".to_string(),
            stikk_core::EffectCount::Many(many) => format!("{many} files would change:"),
        },
        palette,
        width,
    ));
    for effect in view.preview.effects.iter().take(BUNDLE_EFFECTS_SHOWN) {
        for row in wrap_verbatim(&effect_row(effect), width, QUOTED) {
            lines.push(Line::from(Span::styled(
                row,
                Style::default().fg(palette.fg),
            )));
        }
    }
    // **Never a silent cut** (§4c): what is not drawn is counted, with the route to the rest.
    if total > BUNDLE_EFFECTS_SHOWN {
        for row in wrap_indented(
            &unshown_effects_line(total - BUNDLE_EFFECTS_SHOWN, total),
            width,
            QUOTED,
        ) {
            lines.push(Line::from(Span::styled(
                row,
                Style::default().fg(palette.dim),
            )));
        }
    }
    if total > 0 {
        // prikk's rename note, verbatim -- a delete and a create in this list may be one move,
        // and prikk says so itself rather than stikk paraphrasing the limit.
        for row in wrap_indented(&inert(&view.preview.rename_note), width, QUOTED) {
            lines.push(Line::from(Span::styled(
                row,
                Style::default().fg(palette.dim),
            )));
        }
    }

    // ---- what can be done here, and only where it can.
    //
    // **The view advertises `I` exactly when the key would act** (RFC 050 Handoff B §3b): the
    // same `received_branch()` answers both, so a bundle whose tip line stikk could not read
    // shows no key rather than a key whose preview would only block.
    lines.push(Line::from(""));
    // **Which of the three claims holds is core's decision** (Handoff C §3, B3); these are the
    // terminal's words for each, and this front end has the key, so it names it. No `_` arm.
    match view.import_offer() {
        // **prikk says it would refuse this, so the key is not offered** (RFC 063 decision 6).
        // The section below says so and lists prikk's own sentences; a key advertised here
        // would be a key whose preview could only withhold.
        stikk_core::ImportOffer::WouldRefuse => {
            for row in wrap_indented(
                "stikk does not offer to import this: prikk says it would refuse it, below.",
                width,
                TOP,
            ) {
                lines.push(Line::from(Span::styled(
                    row,
                    Style::default().fg(palette.warn),
                )));
            }
        }
        stikk_core::ImportOffer::WouldLandAs(received) => {
            for row in crate::view::wrap_hanging(
                &format!(
                    "I imports this as {}, after a confirmation.",
                    identifier(&received)
                ),
                width,
                TOP,
                "    ",
            ) {
                lines.push(Line::from(Span::styled(
                    row,
                    Style::default().fg(palette.accent),
                )));
            }
        }
        // **Why there is no key**, rather than its silent absence: prikk's verification is on
        // screen above, and a reader comparing the two should not have to infer the link.
        stikk_core::ImportOffer::TipUnreadable => {
            for row in wrap_indented(
                "stikk could not read a tip block from prikk's verification above, so it cannot \
                 tell whether this bundle is older than work you have already received — and does \
                 not offer to import it.",
                width,
                TOP,
            ) {
                lines.push(Line::from(Span::styled(
                    row,
                    Style::default().fg(palette.warn),
                )));
            }
        }
    }

    // ---- who sealed it, and prikk's note that this is not trust.
    lines.push(Line::from(""));
    if view.preview.sealed_by.is_empty() {
        lines.push(dim("No author key material is recorded.", palette, width));
    } else {
        lines.push(Line::from(Span::styled(
            format!("{TOP}Sealed by"),
            Style::default().fg(palette.fg),
        )));
        // **The id, then stikk's answer on the row beneath it** (RFC 054 decision 3, as
        // amended). The id is repository text; the answer is stikk's chrome, and they stay in
        // separate spans and now on separate rows.
        //
        // **Why beneath, and why the id is hard-split.** A sealer id is chosen by whoever
        // sealed the bundle — prikk's `check` accepted `not-a-key-id` — so a long one drawn on
        // one unwrapped row would push the answer past the border and leave a bare id reading
        // as an assurance. The id is split the way the Trust view splits a public key, and the
        // answer always gets a row of its own: there is no width at which an id is drawn
        // without what this repository says about it.
        //
        // **Below the band there is no answer**, and the ids are drawn alone, exactly as
        // 0.16.0 drew them: `judged()` is empty there, so the fallback is the same loop over
        // prikk's own list.
        let judged = view.sealers.judged();
        if judged.is_empty() {
            for id in &view.preview.sealed_by {
                for row in wrap_verbatim(&identifier(id), width, QUOTED) {
                    lines.push(Line::from(Span::styled(
                        row,
                        Style::default().fg(palette.accent),
                    )));
                }
            }
        } else {
            for sealer in judged {
                for row in wrap_verbatim(&identifier(&sealer.key_id), width, QUOTED) {
                    lines.push(Line::from(Span::styled(
                        row,
                        Style::default().fg(palette.accent),
                    )));
                }
                // **`invalid` is the only one of prikk's three that warns** (RFC 063 §7 trap
                // 2): `unverifiable` means this repository trusts no key under that id, which
                // is the ordinary case for a first exchange and a plain statement of fact.
                let colour = match sealer.trust {
                    stikk_core::SealerTrust::NamesATrustedKey
                    | stikk_core::SealerTrust::NamesYourKey
                    | stikk_core::SealerTrust::Checked(stikk_prikk::SealVerdict::Sound)
                    | stikk_core::SealerTrust::Checked(stikk_prikk::SealVerdict::Unverifiable) => {
                        palette.fg
                    }
                    // **Exhaustive, with no `_` arm** (Handoff D §1.3): a new verdict took the
                    // warning colour silently, which is a weaker claim than a sentence but still
                    // one.
                    stikk_core::SealerTrust::NotTrusted
                    | stikk_core::SealerTrust::Unknown
                    | stikk_core::SealerTrust::Checked(stikk_prikk::SealVerdict::Invalid) => {
                        palette.warn
                    }
                };
                for row in wrap_indented(
                    &format!("\u{2014} {}", sealer.trust.sentence()),
                    width,
                    BENEATH,
                ) {
                    lines.push(Line::from(Span::styled(row, Style::default().fg(colour))));
                }
            }
            // **What a name is worth, beneath the rows and above prikk's note.** A reader who
            // stops at a row that names an adopted key has been told something the preview
            // cannot know; this is the sentence that says where prikk checks it.
            if view.sealers.names_an_adopted_key() {
                for row in wrap_indented(stikk_core::NAMES_BUT_DOES_NOT_PROVE, width, QUOTED) {
                    lines.push(Line::from(Span::styled(
                        row,
                        Style::default().fg(palette.warn),
                    )));
                }
            }
        }
        // **prikk's own words, and they are the point of the row.** The ids above read as an
        // assurance without this; prikk said it, so prikk says it here.
        for row in wrap_indented(&inert(&view.preview.sealed_by_note), width, QUOTED) {
            lines.push(Line::from(Span::styled(
                row,
                Style::default().fg(palette.dim),
            )));
        }
    }

    // ---- what prikk would refuse (RFC 063 decision 6), from prikk 0.58.
    //
    // **Each message verbatim, wrapped, never clipped** (`ER-02`, RFC 024): these are the
    // reason the key above is not offered, and a sentence cut mid-clause would leave a reader
    // with a refusal they cannot act on. The refusal **ids** are not drawn: they are prikk's
    // vocabulary, and stikk keyed on them rather than showing them.
    let refusals = view.preview.import_refusals.as_deref().unwrap_or_default();
    if !refusals.is_empty() {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            format!("{TOP}prikk would refuse this import"),
            Style::default().fg(palette.warn),
        )));
        for refusal in refusals {
            for row in wrap_indented(&inert(&refusal.message), width, QUOTED) {
                lines.push(Line::from(Span::styled(
                    row,
                    Style::default().fg(palette.fg),
                )));
            }
        }
    }

    lines
}

/// One effect: prikk's kind, the path, and the sizes it reported.
///
/// **The path is repository text and the rest is stikk's chrome**, so the row is built with the
/// path already neutralized and never reflowed afterwards.
fn effect_row(effect: &BundleEffect) -> String {
    let sizes = match (effect.current_bytes, effect.after_bytes) {
        (Some(before), Some(after)) => format!(" ({before} \u{2192} {after} bytes)"),
        (None, Some(after)) => format!(" ({after} bytes)"),
        (Some(before), None) => format!(" (was {before} bytes)"),
        (None, None) => String::new(),
    };
    format!("{:<19}{}{sizes}", effect.kind.name(), inert(&effect.path))
}

fn dim<'a>(text: &str, palette: &Palette, width: usize) -> Line<'a> {
    let row = wrap_indented(text, width, TOP)
        .into_iter()
        .next()
        .unwrap_or_default();
    Line::from(Span::styled(row, Style::default().fg(palette.dim)))
}

#[cfg(test)]
mod tests;

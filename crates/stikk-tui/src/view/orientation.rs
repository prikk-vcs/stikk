//! The Orientation view (design VW-01, FR-002; use case UC-01).
//!
//! Renders the `stikk_core::OrientationView` the operation layer produces: prikk version and support,
//! the session's derived capability, signing readiness, queue depth, a torn-tail warning, and the
//! `heads/main` state. Every repository-sourced string is routed through [`crate::text::inert`] before
//! it reaches a cell (threat model C-T2a).

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};

use stikk_core::{OrientationView, SigningClaim, SigningWords};
use stikk_model::CurrentBranch;

use crate::text::{identifier, inert};
use crate::theme::Palette;

/// Render the Orientation view into `area`.
///
/// `colours` is the session's own colour row (RFC 059 decision 10), which the app resolved at
/// startup — a fact about this terminal rather than about the repository, so it arrives beside the
/// view-model rather than inside it.
pub fn render(
    view: &OrientationView,
    colours: &str,
    palette: &Palette,
    frame: &mut Frame,
    area: Rect,
) {
    let mut lines: Vec<Line> = Vec::new();

    // RFC 009 decisions 6–7: the range has two ends that behave differently. Below the floor stikk
    // degrades to read-only; above the validated ceiling it still runs, but says so rather than
    // silently asserting a validation it has not done (text-first, NFR-A03 — never colour alone).
    // **Whether stikk validated this prikk is core's claim** (Handoff C §3, A3); these are the
    // terminal's words for each, and the ceiling's number comes from the claim rather than from a
    // copy here — it drifted silently once already (still said "0.30" after RFC 012 F-e had
    // raised the real ceiling to 31). No `_` arm.
    let (support_text, support_style) = match view.support() {
        stikk_core::PrikkSupport::OutsideTheRange => (
            "outside stikk's validated range — read-only".to_string(),
            Style::default().fg(palette.warn),
        ),
        stikk_core::PrikkSupport::NotValidated(through) => (
            format!(
                "validated through {through} — this prikk is newer; its output shapes have not \
                 been checked against stikk"
            ),
            Style::default().fg(palette.warn),
        ),
        stikk_core::PrikkSupport::Supported => {
            ("supported".to_string(), Style::default().fg(palette.dim))
        }
    };
    lines.push(field(
        palette,
        "prikk",
        vec![
            Span::styled(inert(&view.prikk_version), Style::default().fg(palette.fg)),
            Span::raw("  "),
            Span::styled(support_text, support_style),
        ],
    ));

    lines.push(field(
        palette,
        "capability",
        vec![Span::styled(
            view.capability.name(),
            Style::default().fg(palette.accent),
        )],
    ));

    lines.push(field(
        palette,
        "signing",
        vec![Span::raw(signing_line(view))],
    ));

    let mut queued_spans = vec![Span::styled(
        view.queued_patches.to_string(),
        Style::default().fg(palette.fg),
    )];
    // RFC 009 F1/F4: showing the queue's target ref (now that the parser carries it) is strictly more
    // honest than a bare count — it is the same fact behind the Changes view's queued-elsewhere
    // warning.
    if let Some(target) = &view.queued_target {
        queued_spans.push(Span::styled(
            " · targeting ",
            Style::default().fg(palette.dim),
        ));
        queued_spans.push(Span::styled(
            identifier(target),
            Style::default().fg(palette.fg),
        ));
    }
    lines.push(field(palette, "queued", queued_spans));

    // RFC 034 §7: a checkout or branch switch that stopped part-way. **A state of the repository, not
    // an error** — reads keep working, and only `commit` refuses — so it is a field here rather than a
    // fault, in prikk's own words, which name both ways out. Wrapped rather than clipped: the sentence
    // carries two commands a user has to be able to read (RFC 024).
    if let Some(routes) = &view.interrupted_materialization {
        // **The lead-in is stikk's now** (RFC 057 decision 2): the JSON gives the ways out as
        // commands and no sentence, so there is nothing of prikk's to quote here -- and saying
        // *"prikk reports"* over stikk's own words would be the wrong attribution.
        //
        // **Which lead-in is core's decision, from the number of routes** (RFC 078 decision 2):
        // prikk 0.63 sends one command where it sent two, and *"run one of:"* over a single
        // command asks the reader to choose between one thing. This view words nothing itself.
        lines.push(field(
            palette,
            "interrupted",
            vec![Span::styled(
                stikk_core::interrupted_lead_in(routes),
                Style::default().fg(palette.warn),
            )],
        ));
        // **One row per route, prikk's command verbatim**, wrapped by this view's own
        // `Paragraph` (which trims, so a hand-made indent would be dropped anyway) rather than
        // clipped: a clipped command is worse than none.
        for route in routes {
            lines.push(Line::from(Span::styled(
                inert(route).to_string(),
                Style::default().fg(palette.fg),
            )));
        }
    }

    if view.trailing_partial_wal_bytes != 0 {
        lines.push(field(
            palette,
            "warning",
            vec![Span::styled(
                format!(
                    "{} trailing partial WAL byte(s) — an interrupted commit left a torn tail",
                    view.trailing_partial_wal_bytes
                ),
                Style::default().fg(palette.warn),
            )],
        ));
    }

    // RFC 029 Handoff B (review v1 §2.1): prikk's current branch, whole. The status bar may shorten it to
    // fit its one line; this row never does, and wraps with the view. Below 0.42 prikk reports none.
    // **Unresolved is a sentence, not a name** (RFC 057 decision 3), so it is drawn as one: no
    // `identifier`, which is for repository text, and no *"— prikk's current branch"* clause
    // after it, which would read as a second em-dash aside on a row that already has one.
    if let CurrentBranch::Unresolved(said) = &view.current_branch {
        lines.push(field(
            palette,
            "branch",
            vec![Span::styled(
                inert(said).to_string(),
                Style::default().fg(palette.warn),
            )],
        ));
    }
    // **A closed current branch is named like any other, and said to be closed** (RFC 084
    // decision 2). The row still names the branch -- it is the branch the reader is on, and every
    // read goes on reading it -- and the word beside the name is core's, outside the isolates.
    let branch = match &view.current_branch {
        CurrentBranch::Branch(branch) => Some((branch.as_str(), false)),
        CurrentBranch::Closed(branch) => Some((branch.as_str(), true)),
        CurrentBranch::Unresolved(_) | CurrentBranch::NotReported => None,
    };
    if let Some((branch, closed)) = branch {
        let mut spans = vec![Span::styled(
            identifier(branch),
            Style::default().fg(palette.fg),
        )];
        if closed {
            spans.push(Span::styled(
                format!(" ({})", stikk_core::CLOSED_BESIDE_THE_NAME),
                Style::default().fg(palette.warn),
            ));
        }
        spans.push(Span::styled(
            " — prikk's current branch",
            Style::default().fg(palette.dim),
        ));
        lines.push(field(palette, "branch", spans));
        // **Core's one sentence, under the row that names the branch** (RFC 084 decision 2): the
        // same words Commit, Seal and Undo answer with, so a reader meets one wording for one
        // fact, with the reopen clause this prikk can honour. **No second sentence of this view's
        // own** -- the row above says where the reader is, and this says what it costs them.
        if closed {
            lines.push(Line::from(Span::styled(
                stikk_core::no_write_onto_a_closed_branch(branch, view.prikk_minor),
                Style::default().fg(palette.warn),
            )));
        }
    }

    let main_ref = match &view.main_ref_state {
        Some(id) => identifier(id),
        None => "<unpublished>".to_string(),
    };
    lines.push(field(
        palette,
        "heads/main",
        vec![Span::styled(main_ref, Style::default().fg(palette.fg))],
    ));

    // RFC 059 decision 10: **which colours are in use, and why.** Last, because it is the one row
    // that says nothing about the repository -- and the support line when a user says the colours
    // look wrong: it names whether the terminal was asked, whether it answered, what depth stikk is
    // drawing at, and how many colours decision 6's guard sent back to the terminal's own.
    lines.push(field(
        palette,
        "colours",
        vec![Span::styled(
            colours.to_string(),
            Style::default().fg(palette.fg),
        )],
    ));

    let block = Block::default()
        .borders(Borders::ALL)
        .title(crate::title::Title::of("Orientation").render(area.width))
        .style(Style::default().fg(palette.fg));
    // The unvalidated-ceiling notice (RFC 009 decision 7) is long enough to overflow a narrow terminal;
    // wrap rather than silently truncate it out of view (design TU-11).
    frame.render_widget(
        Paragraph::new(lines).block(block).wrap(Wrap { trim: true }),
        area,
    );
}

/// A `label: value` line with the label dimmed and left-padded to a column.
fn field<'a>(palette: &Palette, label: &'a str, mut value: Vec<Span<'a>>) -> Line<'a> {
    let mut spans = vec![Span::styled(
        format!("  {label:<12}"),
        Style::default().fg(palette.dim),
    )];
    spans.append(&mut value);
    Line::from(spans)
}

/// The signing-readiness summary (never key material — presence only, design C-I1).
///
/// **This is where the two unknowns are told apart.** The status bar's one-cell badge cannot carry the
/// distinction and renders both as `?`; here there is room for a sentence, and the sentence is the
/// difference between *"stikk cannot check this"* and *"stikk cannot see whether there is anything to
/// check"*. Neither renders as a pass (`C-T2c′`), and the second names its fix, because a user on
/// prikk 0.40 has one (RFC 026 Q1(b)).
fn signing_line(view: &OrientationView) -> String {
    let mut s = String::new();
    for claim in view.signing_claims() {
        match claim {
            SigningClaim::Author(words) => {
                s.push_str("author ");
                s.push_str(role_words(words));
            }
            SigningClaim::Maintainer(words) => {
                s.push_str(" \u{b7} maintainer ");
                s.push_str(role_words(words));
            }
            SigningClaim::ReadOnly => s.push_str(" \u{b7} read-only"),
            SigningClaim::WhyUnknown => s.push_str(
                " \u{2014} prikk 0.40 moved signing keys to a key directory and does not report \
                 them; prikk 0.41 answers this directly",
            ),
            SigningClaim::StaleSeed => {
                s.push_str(" \u{2014} a PRIKK_*_SEED variable is set; this prikk ignores it");
            }
            // **Core's sentence, composed here** (RFC 090 decision 2): the key id inside it is
            // prikk's, so it is drawn under this front end's identifier rule and not pushed as
            // prose. The id is the view's -- a claim carries no text.
            SigningClaim::AuthorRetired => {
                if let Some(key_id) = view.retired_author_key_id.as_deref() {
                    s.push_str(" \u{2014} ");
                    s.push_str(&stikk_core::text::compose(
                        &stikk_core::author_retired_sentence(key_id),
                    ));
                }
            }
        }
    }
    s
}

/// **One role's claim, in this front end's words** (Handoff C §3, A1).
///
/// The claim is core's ([`stikk_core::SigningWords`]) and this is the terminal's wording of it.
/// **Matched exhaustively, with no `_` arm**, so a claim added to core fails to compile here.
fn role_words(words: SigningWords) -> &'static str {
    match words {
        SigningWords::NotReady => "not ready",
        SigningWords::PresentUnverified => "present, unverified",
        SigningWords::PresentAdoptionUnknown => "present, adoption unknown",
        SigningWords::CannotTell => "unknown",
        SigningWords::Ready => "ready",
        SigningWords::ReadyNotYetBound => "ready, not yet bound",
        SigningWords::PresentNotAdopted => "present, not adopted by this repository",
        SigningWords::PresentMismatch => "present, does not match this repository's record",
    }
}

#[cfg(test)]
mod tests;

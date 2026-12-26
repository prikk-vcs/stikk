//! The Changes view (design VW-06, FR-034; RFC 008; RFC 009 F4; RFC 027).
//!
//! Renders `stikk_core::ChangesView` — worktree-vs-baseline for the focused ref, at the **path level**
//! prikk's `worktree-status` reports (changed / missing / untracked / unsupported). It is honest about
//! one ceiling — commits are **whole-worktree** (UD-06) — and, since RFC 038, it points at the view
//! that answers the other: `d` compares the worktree with what `commit` would author against, from
//! prikk's own hunks. Until prikk 0.46 that foot row said a per-file content diff *awaited prikk
//! support*, which `prikk diff` made false. The untracked group has a display-only filter
//! (UD-08) that never hides that a commit would still capture those files. Every worktree path is
//! routed through [`crate::text::inert`] (threat model C-T2a).
//!
//! **prikk's commit verdict** (RFC 027 decisions 3 and 4). At prikk ≥ 0.39 an entry `commit` would
//! refuse carries a text marker on its own row, under the path, with prikk's reason verbatim and inert —
//! never colour alone (`NFR-A03`) — and the header counts refusals. Below 0.39 one line says the verdict
//! is not reported; `refused 0` never appears there.
//!
//! When [`stikk_core::ChangesView::queued_elsewhere`] is present, it renders as a distinct warning band
//! **above** the entries. Below prikk 0.39 that band is prikk's own sentence, verbatim and inert, under
//! "prikk reported —" (ER-02/C-T2a). At ≥ 0.39 prikk reports only the queued ref, so the band is
//! **stikk's words** ([`stikk_core::queued_elsewhere_clauses`]), labelled as stikk's and drawn outside
//! the quote band, which stays reserved for prikk's text (RFC 027 F6, `C-T2b`). Either way it is prikk's
//! statement that some "untracked" paths below may be committed-but-unsealed work queued on another
//! ref, and while it is present the untracked filter's "a commit still captures them" claim is
//! **suppressed and replaced** by a pointer to the warning: the two would otherwise contradict each
//! other, and prikk's fact is the true one (RFC 009 decision 3) — showing both would be exactly the
//! confident-but-wrong picture (`T-T4`) this project treats as its worst failure.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use stikk_core::{Authoring, ChangeEntry, ChangeKind, ChangesView, QueuedElsewhere, RefHistory};

use crate::text::{compose, identifier, inert, wrap_indented, wrap_verbatim};
use crate::theme::Palette;
use crate::title::{Position, Title};

/// The columns an entry row spends before its path: two of margin, an 11-column kind tag, one space.
/// A refused entry's marker row starts here, so the marker costs the path row nothing.
const ENTRY_INDENT: &str = "              ";
/// The refused marker, in stikk's words; prikk's reason follows it.
const REFUSED_MARKER: &str = "refused — ";

/// The prikk-version fact this view's wording depends on, in a struct rather than a loose
/// argument beside the others.
///
/// **Not a claim.** It is the number the decisions in `stikk-core` are computed from (Handoff C
/// §3): [`stikk_core::ChangesView::renames_claim`] and [`stikk_core::ComparesHere::of`]. It
/// carried a second field, `compares`, which this view banded on itself — that is core's now.
#[derive(Debug, Clone, Copy)]
pub struct Bands {
    /// **prikk's parsed minor version**, which [`stikk_core::ChangesView::renames_claim`] bands on
    /// (Handoff C §3, A6). This front end used to band on it itself.
    pub prikk_minor: u32,
}

#[allow(clippy::too_many_arguments)] // one more: the scroll offset (RFC 060 Handoff C §2)
pub fn render(
    view: &ChangesView,
    history: &RefHistory,
    hide_untracked: bool,
    bands: Bands,
    scrolled: &crate::overlay::Scroll,
    palette: &Palette,
    frame: &mut Frame,
    area: Rect,
) {
    // Inside the border. Rows that carry prikk's prose wrap to this rather than clip.
    let text_width = usize::from(area.width.saturating_sub(2));
    let dim = Style::default().fg(palette.dim);
    let mut lines: Vec<Line> = Vec::new();

    // Headline: clean vs changed (text-forward — colour is never the only signal, NFR-A03). **It counts
    // what is listed** (RFC 027 §5): every entry, an unmodelled kind's included, so the number matches
    // the list below it rather than the sum of the four kinds stikk names.
    //
    // RFC 032 decision 5, A2: a ref with no published history has no baseline to be "against", so core's
    // words replace the headline — chosen from `refs()` and the queue, in warn, wrapped.
    //
    // **Which of the three is core's decision** (Handoff C §3, A4), and the rule is applied **per
    // piece, before formatting** (RFC 036 §3): the ref goes in as an identifier, and what comes
    // back is that plus stikk's own words, which need neither rule. No `_` arm.
    match view.headline(history, &identifier(&view.reff)) {
        stikk_core::Headline::NoPublishedHistory(headline) => {
            for row in wrap_indented(&headline, text_width, "  ") {
                lines.push(Line::from(Span::styled(
                    row,
                    crate::theme::heading(palette.warn),
                )));
            }
        }
        stikk_core::Headline::Clean => lines.push(Line::from(Span::styled(
            "  clean against the baseline",
            Style::default().fg(palette.ok),
        ))),
        stikk_core::Headline::Changes(count) => lines.push(Line::from(Span::styled(
            format!("  {count} change(s) against the baseline"),
            crate::theme::heading(palette.warn),
        ))),
    }

    // Counts, on two rows (RFC 027 Handoff A's ask 2). On one row the counts clipped `unsupported N` at
    // 80 columns, and `refused N` makes the line longer still — every number is now on screen.
    lines.push(Line::from(Span::styled(
        format!(
            "  tracked {} · unchanged {} · modified {} · missing {}",
            view.tracked, view.unchanged, view.modified, view.missing
        ),
        dim,
    )));
    // **Whether prikk reported a verdict on what a commit would refuse is core's claim**
    // (Handoff C §3, A5): `None` is not `Some(0)` (`C-T2c′`). No `_` arm.
    let refused_claim = view.refused_claim();
    let mut second = match refused_claim {
        stikk_core::RefusedCount::Reported(refused) => format!(
            "  untracked {} · unsupported {} · refused {refused}",
            view.untracked, view.unsupported
        ),
        stikk_core::RefusedCount::NotReported | stikk_core::RefusedCount::NothingToRefuse => {
            format!(
                "  untracked {} · unsupported {}",
                view.untracked, view.unsupported
            )
        }
    };
    // **RFC 032 decision 1: paired renames only, and only where prikk can declare one** — the
    // claim is core's (Handoff C §3, A6), and this is the terminal's wording of it. No `_` arm.
    match view.renames_claim(bands.prikk_minor) {
        stikk_core::RenamesClaim::Reported(renames) => {
            second.push_str(&format!(" · renames {renames}"));
        }
        stikk_core::RenamesClaim::NotReported => {}
    }
    lines.push(Line::from(Span::styled(second, dim)));
    // Below prikk 0.39 the verdict is unreported, which is not zero (`C-T2c′`). Said once, and only
    // where there are entries a verdict would be about.
    if refused_claim == stikk_core::RefusedCount::NotReported {
        for row in wrap_indented(
            "refused: not reported by this prikk (commit's verdict needs prikk 0.39 or later)",
            text_width,
            "  ",
        ) {
            lines.push(Line::from(Span::styled(row, dim)));
        }
    }
    lines.push(Line::from(Span::styled("  ─────────", dim)));

    match &view.queued_elsewhere {
        // RFC 009 F4: prikk's queued-elsewhere warning, verbatim and inert, in a quoted band clearly
        // distinct from stikk's own chrome (C-T2a/C-T2b) — the same "prikk reported" pattern the
        // refusal overlay uses for prikk's own text.
        //
        // **Wrapped, with the bar on every row** (RFC 027 B). Unwrapped, prikk's sentence clipped at 80
        // columns after "not hea", so a user below prikk 0.39 never saw "real, committed work" or "do
        // not delete" — the claims this band exists for. The words are unchanged; only where the rows
        // break is stikk's, exactly as the refusal card wraps prikk's text (RFC 026 Handoff C §1).
        Some(QueuedElsewhere::Note(note)) => {
            lines.push(Line::from(Span::styled("  prikk reported —", dim)));
            for raw in note.lines() {
                for row in wrap_indented(&inert(raw), text_width, "    ") {
                    lines.push(Line::from(vec![
                        Span::styled("  │ ", Style::default().fg(palette.warn)),
                        Span::styled(
                            row.get(4..).unwrap_or_default().to_string(),
                            Style::default().fg(palette.fg),
                        ),
                    ]));
                }
            }
            lines.push(Line::from(""));
        }
        // RFC 027 F6: prikk ≥ 0.39 reports the queued ref and not its sentence. This band is stikk's
        // words, says so in its label, and uses its own bar — never the `│` of the quote band above.
        Some(QueuedElsewhere::Ref(queued_ref)) => {
            lines.push(Line::from(Span::styled(
                "  stikk's warning, from prikk's queued-work report —",
                dim,
            )));
            // **Core returns pieces, and the two ref names are names** (RFC 037 Handoff C §2).
            // This used to hand core `identifier(queued_ref)` — a frontend's rendering, decided
            // one layer too early. `compose` applies the two rules here instead, where the
            // renderer is, so a GUI front-end can draw a name as a name.
            //
            // Word-wrapping the composed sentence is safe for the reason the queued tier in
            // History is: a name that needs escaping comes back quoted with every space spelled
            // `\u0020`, so its rendered form holds no whitespace for a word wrap to collapse
            // (RFC 036 decision 3).
            for clause in stikk_core::queued_elsewhere_clauses(queued_ref, &view.reff).iter() {
                for row in wrap_indented(&compose(clause), text_width, "    ") {
                    lines.push(Line::from(vec![
                        Span::styled("  ! ", Style::default().fg(palette.warn)),
                        Span::styled(
                            row.get(4..).unwrap_or_default().to_string(),
                            Style::default().fg(palette.fg),
                        ),
                    ]));
                }
            }
            lines.push(Line::from(""));
        }
        None => {}
    }

    // Entries, in prikk's order; untracked hidden when filtered (UD-08).
    let mut untracked_hidden = 0u64;
    let mut shown = 0usize;
    for entry in &view.entries {
        // RFC 032 decision 3: a paired destination is half of a rename the commit will author, never an
        // ordinary untracked file, so the filter never hides it — and never counts it as hidden.
        let paired_destination = entry
            .rename
            .as_ref()
            .is_some_and(stikk_core::RenameHalf::is_destination);
        if hide_untracked && entry.kind.is_untracked() && !paired_destination {
            untracked_hidden += 1;
            continue;
        }
        shown += 1;
        lines.extend(entry_lines(entry, palette, text_width));
    }
    // **What an empty screen means is core's decision** (Handoff C §3, B6), and these are the
    // terminal's words for each. It used to say the first of the three and nothing at all for the
    // other two — so a filter that hid every row left the entries section silent. No `_` arm.
    if let Some(nothing) = view.nothing_listed(shown) {
        let said = match nothing {
            stikk_core::NothingListed::TheWorktreeMatchesTheBaseline => {
                "  the worktree matches the baseline"
            }
            stikk_core::NothingListed::EveryRowIsHidden => {
                "  every change prikk listed is hidden by the filter — the worktree does not \
                 match the baseline"
            }
            stikk_core::NothingListed::NothingWasListed => "  nothing is listed",
        };
        for row in wrap_indented(said, text_width, "  ") {
            lines.push(Line::from(Span::styled(row, dim)));
        }
    }

    // **What prikk left out of the report, after the changes** (RFC 086 decision 8): the rows come
    // from core's one builder, which the commit card uses too, so the two places say it alike.
    // Empty below prikk 0.70, where the field does not exist.
    let left_out = stikk_core::left_out_by_prikk(&view.skipped);
    if !left_out.is_empty() {
        lines.push(Line::from(""));
        for row in wrap_indented(stikk_core::LEFT_OUT_BY_PRIKK, text_width, "  ") {
            lines.push(Line::from(Span::styled(
                row,
                Style::default().fg(palette.warn),
            )));
        }
        for path in &left_out {
            // The path as this view draws a path, and prikk's own sentence under it, dimmed as
            // every other note of prikk's on this screen is.
            for row in wrap_indented(&inert(&path.path), text_width, "    ") {
                lines.push(Line::from(Span::styled(
                    row,
                    Style::default().fg(palette.warn),
                )));
            }
            for row in wrap_indented(&inert(&path.detail), text_width, "      ") {
                lines.push(Line::from(Span::styled(row, dim)));
            }
        }
    }

    // RFC 032 decisions 1 and 2, extended by RFC 034 §3–§4: under the entries, one sentence per
    // declaration — what prikk will do with it instead of a rename, or, for a rename prikk resolves,
    // what else that rename carries. A declaration prikk **refuses** says nothing here: commit is
    // prevented instead, and prikk's own refusal is shown there (RFC 034 §5).
    let notices: Vec<String> = view
        .declared_renames
        .iter()
        .filter_map(|declaration| {
            declaration
                .notice()
                .or_else(|| declaration.content_sentence())
        })
        .collect();
    let content_note = view.content_note();
    if !notices.is_empty() || content_note.is_some() {
        lines.push(Line::from(""));
    }
    for notice in &notices {
        for row in wrap_indented(&inert(notice), text_width, "  ") {
            lines.push(Line::from(Span::styled(
                row,
                Style::default().fg(palette.warn),
            )));
        }
    }
    // RFC 032 A7: withheld while prikk reports a refusal — core decides, the view only renders.
    if let Some(note) = content_note {
        for row in wrap_indented(note, text_width, "  ") {
            lines.push(Line::from(Span::styled(row, dim)));
        }
    }

    // UD-08: the filter is display-only. Its usual claim — "a commit still captures the hidden
    // files" — is suppressed while a queued-elsewhere warning is present (RFC 009 decision 3): that
    // claim can be the opposite of true here (the files may already be committed, queued elsewhere),
    // so pointing back at the warning is the only honest thing to say. The pointer names whose words
    // the warning is in.
    if hide_untracked && untracked_hidden > 0 {
        lines.push(Line::from(""));
        // **The claim is core's** (Handoff C §3, A2); these are the terminal's words for it, and
        // the count of hidden rows is this view's. No `_` arm.
        let text = match view.hidden_untracked_claim() {
            stikk_core::HiddenUntracked::ReadTheWarning(stikk_core::WarningVoice::Prikks) => {
                format!(
                    "{untracked_hidden} untracked hidden (display only) — see prikk's warning \
                     above before assuming these are safe to lose",
                )
            }
            stikk_core::HiddenUntracked::ReadTheWarning(stikk_core::WarningVoice::Stikks) => {
                format!(
                    "{untracked_hidden} untracked hidden (display only) — see the queued-work \
                     warning above before assuming these are safe to lose",
                )
            }
            stikk_core::HiddenUntracked::ACommitCapturesThem => format!(
                "{untracked_hidden} untracked hidden (display only) — a commit still captures them",
            ),
        };
        for row in wrap_indented(&text, text_width, "  ") {
            lines.push(Line::from(Span::styled(
                row,
                Style::default().fg(palette.warn),
            )));
        }
    }

    // UD-06 honesty, and — since prikk 0.46 — the content diff that no longer awaits anything.
    lines.push(Line::from(""));
    // **Wrapped to the view's own width** (RFC 060 decision 2): at 60 and at 72 columns these two
    // rows were cut at the border, which the structural check now catches.
    for row in crate::text::wrap_indented(stikk_core::COMMITS_ARE_WHOLE_WORKTREE, text_width, "  ")
    {
        lines.push(Line::from(Span::styled(row, dim)));
    }
    // **What Compare compares, by band** — core's claim and core's sentence (Handoff C §3, B5),
    // because it is stikk's own voice in both cases and both front ends say it.
    let compare_hint = stikk_core::ComparesHere::of(bands.prikk_minor).sentence();
    for row in crate::text::wrap_indented(&compare_hint, text_width, "  ") {
        lines.push(Line::from(Span::styled(row, dim)));
    }

    // **The scroll, and the position that says what is hidden** (RFC 060 Handoff C §2). This view
    // has no selectable row — what `d` compares is the whole worktree — so `↑`/`↓` scroll its
    // content, which is Patch detail's idiom; the renderer clamps the offset and writes it back,
    // because only it knows the wrapped height.
    // **Rows counted in `usize`** (review v1 §2.1): a `u16` max saturated at 65,535, which told
    // the program the end was on screen when it was not.
    let viewport = usize::from(area.height.saturating_sub(2));
    let max_offset = lines.len().saturating_sub(viewport);
    let scroll = scrolled.offset().min(max_offset);
    // **The program is told how far this goes** (RFC 067 decision 4): it holds no
    // offsets any more, so without the max it could not know the end was on screen.
    // **One call, so the end is settled from the offset this draw used** (review v2 §2.3).
    scrolled.note(scroll, max_offset, viewport);

    // One title builder, for every frame (RFC 060 review v1 C1).
    let position = Position::of(scroll, viewport, lines.len());
    let title = Title::of(&format!("Changes \u{00b7} {}", identifier(&view.reff)))
        .position(position)
        .render(area.width);
    let block = Block::default()
        .borders(Borders::ALL)
        .title(title)
        .style(Style::default().fg(palette.fg));
    // **No row may be wider than the area it is drawn in** (RFC 060 decision 2). This view
    // wraps its own rows to a width taken from `area`, and draws them through a `Paragraph`
    // with no `Wrap`: a row too wide would be cut, so it is recorded in tests instead.
    crate::text::record_overflow("Changes", &lines, usize::from(area.width.saturating_sub(2)));
    crate::text::record_cut("Changes", lines.len(), viewport, position.is_some());
    // **Sliced, not scrolled** (review v1 §2.1): `Paragraph::scroll` counts in `u16`.
    frame.render_widget(
        Paragraph::new(crate::text::rows_from(lines, scroll)).block(block),
        area,
    );
}

/// One change: a text-forward kind tag, the inert path, and prikk's dimmed note — then, for an entry
/// prikk reports `commit` would refuse, a marker row under the path with prikk's reason.
///
/// **The marker has its own row** (RFC 027 Handoff A's ask 1): the path row already spends 14 columns
/// on the tag, and a marker there would take more from the path at 80 columns. Here the path row is
/// unchanged, and the reason — prikk's, verbatim — wraps under the marker instead of clipping. Its kind
/// stays on the path row: refused is orthogonal to kind (RFC 027 F1).
fn entry_lines(entry: &ChangeEntry, palette: &Palette, text_width: usize) -> Vec<Line<'static>> {
    let (tag, tag_style) = match &entry.kind {
        ChangeKind::Modified => ("modified".to_string(), Style::default().fg(palette.warn)),
        ChangeKind::Missing => ("missing".to_string(), Style::default().fg(palette.warn)),
        ChangeKind::Untracked => ("untracked".to_string(), Style::default().fg(palette.dim)),
        ChangeKind::Unsupported => ("unsupported".to_string(), Style::default().fg(palette.warn)),
        // Handoff A's ask 3: prikk's own word, inert, in the tag position — not stikk's `changed`,
        // which would paraphrase the one thing prikk said about a kind stikk does not know (`ER-02`).
        ChangeKind::Other(word) => (identifier(word), Style::default().fg(palette.warn)),
    };
    // **The path never clips** (RFC 036 decision 6). It used to share one `Line` with the tag and
    // prikk's note, and a path wider than the row was cut at the border — the ceiling half of RFC
    // 027's carried row budget. Now the tag keeps the first row, the path follows it and continues
    // on further rows at the entry's indent, **hard-split** so nothing is lost, and prikk's note
    // comes after it wrapping as the prose it is.
    //
    // Hard-split, not word-wrapped: a plain path's single spaces are part of the name (prikk accepts
    // `a b.txt`), and a quoted one holds no whitespace at all, so there is nothing to wrap on.
    let path = identifier(&entry.path);
    let tag_width = ENTRY_INDENT.chars().count();
    let first_row_room = text_width.saturating_sub(tag_width).max(1);
    let mut path_rows = Vec::new();
    let head = if path.chars().count() <= first_row_room {
        path.clone()
    } else {
        let cut = path
            .char_indices()
            .nth(first_row_room)
            .map_or(path.len(), |(byte, _)| byte);
        let (head, tail) = path.split_at(cut);
        path_rows = wrap_verbatim(tail, text_width, ENTRY_INDENT);
        head.to_string()
    };
    let mut row = Line::from(vec![
        Span::styled(format!("  {tag:<11} "), tag_style),
        Span::styled(head, Style::default().fg(palette.fg)),
    ]);
    // prikk's note, as prose: on the path's last row when it fits, otherwise wrapped under it.
    let note = format!("  — {}", inert(&entry.note));
    let mut note_rows = Vec::new();
    if path_rows.is_empty() && row.width() + note.chars().count() <= text_width {
        row.spans
            .push(Span::styled(note, Style::default().fg(palette.dim)));
    } else {
        for wrapped in wrap_indented(&note, text_width, ENTRY_INDENT) {
            note_rows.push(Line::from(Span::styled(
                wrapped,
                Style::default().fg(palette.dim),
            )));
        }
    }
    // RFC 032 Q1 (a): half of a paired declared rename, annotated after prikk's note in stikk's style —
    // on the same row when it fits, otherwise wrapped under the path rather than clipped (RFC 024).
    let mut annotation_rows = Vec::new();
    if let Some(half) = &entry.rename {
        // The other half's path comes back as its own piece (RFC 036 review v1 §2.3).
        let annotation = compose(&half.annotation());
        let style = Style::default().fg(palette.accent);
        if row.width() + 1 + annotation.chars().count() <= text_width {
            row.spans
                .push(Span::styled(format!(" {annotation}"), style));
        } else {
            for wrapped in wrap_indented(&annotation, text_width, ENTRY_INDENT) {
                annotation_rows.push(Line::from(Span::styled(wrapped, style)));
            }
        }
    }
    let mut lines = vec![row];
    lines.extend(
        path_rows
            .into_iter()
            .map(|r| Line::from(Span::styled(r, Style::default().fg(palette.fg)))),
    );
    lines.extend(note_rows);
    lines.extend(annotation_rows);

    if let Authoring::Refused(reason) = &entry.authoring {
        // Wrapped with the marker's width as indent, then the first row's indent replaced by the
        // marker — so every row of prikk's reason starts in the same column, and the marker (stikk's)
        // and the reason (prikk's) carry different styles.
        let reason_indent = " ".repeat(ENTRY_INDENT.len() + REFUSED_MARKER.chars().count());
        let reason = inert(reason);
        for (i, row) in wrap_indented(&reason, text_width, &reason_indent)
            .into_iter()
            .enumerate()
        {
            let text = row
                .get(reason_indent.len()..)
                .unwrap_or_default()
                .to_string();
            let lead = if i == 0 {
                Span::styled(
                    format!("{ENTRY_INDENT}{REFUSED_MARKER}"),
                    Style::default().fg(palette.warn),
                )
            } else {
                Span::raw(reason_indent.clone())
            };
            lines.push(Line::from(vec![
                lead,
                Span::styled(text, Style::default().fg(palette.fg)),
            ]));
        }
    }
    lines
}

#[cfg(test)]
mod tests;

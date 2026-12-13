//! The status bar (design TU-03; handoff §2 `status_bar.rs`; RFC 010).
//!
//! One line: repository, focused ref (never "HEAD" — it does not exist), with prikk's current branch
//! beside it as `prikk's default: <branch>` when the two differ, or `no ref focused` (RFC 029 Handoff B
//! §3), queue depth, worktree marker, the `⟳ n` background-operation indicator
//! (TU-03; RFC 010 — the count of requests the worker has not yet answered), and the
//! capability/readiness badges. Every badge has a text form so a monochrome terminal loses nothing
//! (design NFR-A03).
//!
//! **When the line is wider than the terminal, it sheds by priority, never by position** (RFC 029 Handoff
//! B review v1 §2.1) — see [`fit`].

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use stikk_model::{Binding, CurrentBranch, Readiness, RoleReadiness};

use crate::text::{identifier, inert};
use crate::theme::Palette;
use stikk_app::{App, OrientationState, RefFocus};

/// The mark a shortened value ends with.
const ELLIPSIS: &str = "…";

/// Render the status bar for `app` into the one-line `area`.
pub fn render(app: &App, palette: &Palette, frame: &mut Frame, area: Rect) {
    let parts = Parts {
        repo: app
            .repo()
            .file_name()
            .map(|n| identifier(&n.to_string_lossy()))
            .unwrap_or_else(|| "?".to_string()),
        focus: focus_spans(app),
        default: prikks_default(app),
        tail: tail_spans(app, palette),
    };
    frame.render_widget(
        Paragraph::new(fit(&parts, palette, usize::from(area.width))),
        area,
    );
}

/// What the line says about the focus (RFC 029 Handoff B §3's table).
///
/// A value rather than finished spans since RFC 060 decision 5: the focused ref is the line's last
/// resort, and shortening it means rebuilding the piece, marked.
enum Focused {
    /// Pending — nothing at all; the `(loading)` or `(error)` marker says why.
    Nothing,
    /// `no ref focused`. stikk's own words, and short: never shortened.
    Unfocused,
    /// The focused ref, already inert.
    Ref(String),
}

/// The line's pieces, before anything is shed. Every string is already inert (`C-T2a`).
struct Parts {
    /// The repository's short name.
    repo: String,
    /// The focus, or `no ref focused`. **Shortened only as the last step** (RFC 060 decision 5).
    focus: Focused,
    /// prikk's current branch or its unresolved text, when it belongs beside the focus.
    default: Option<String>,
    /// `(loading)`/`(error)`, or `●n queued` and the badges; then `⟳ n`. Never shortened.
    tail: Vec<Span<'static>>,
}

/// Build the line from `parts`, with the given repository name and default value.
///
/// **No key hint** (RFC 061 decision 5): the keys are named on the key line, one row above, which is
/// the one place they are named. The hint here said three of the nineteen a reader had.
fn line(
    parts: &Parts,
    palette: &Palette,
    repo: &str,
    focus: Option<usize>,
    default: Option<&str>,
) -> Line<'static> {
    let mut spans = vec![Span::styled(
        repo.to_string(),
        Style::default().fg(palette.fg),
    )];
    match &parts.focus {
        Focused::Nothing => {}
        Focused::Unfocused => {
            spans.push(sep(palette));
            spans.push(Span::styled(
                "no ref focused",
                Style::default().fg(palette.warn),
            ));
        }
        // The focused ref — a client-side pointer, not a HEAD (design FR-055). **Shortened from its
        // end and marked when it has to be** (RFC 060 decision 5): a cut name with nothing to show
        // it can read as another ref, which is the one thing a ref name must never do.
        Focused::Ref(name) => {
            spans.push(sep(palette));
            let chars: Vec<char> = name.chars().collect();
            let text = match focus {
                Some(keep) if keep < chars.len() => shortened(&chars, keep),
                _ => name.clone(),
            };
            spans.push(Span::styled(text, Style::default().fg(palette.accent)));
        }
    }
    if let Some(value) = default {
        spans.push(sep(palette));
        spans.push(Span::styled(
            "prikk's default: ",
            Style::default().fg(palette.dim),
        ));
        spans.push(Span::styled(
            value.to_string(),
            Style::default().fg(palette.fg),
        ));
    }
    spans.extend(parts.tail.iter().cloned());
    Line::from(spans)
}

/// The line that fits `width` terminal cells, shedding in this order and each step only if the line still
/// does not fit:
///
/// 1. shorten the repository name from its end, marked with `…`, down to one character and `…` — the
///    header already shows the name, so it is the first thing worth giving up (review v2 §2);
/// 2. shorten prikk's default from its end, marked with `…`, down to `prikk's default: …`;
/// 3. drop the `prikk's default` segment, separator included;
/// 4. shorten the focused ref from its end, marked with `…`, down to one character and `…` (RFC 060
///    decision 5) — last, because the ref is what the line is about.
///
/// **Never shortened, and never dropped:** `no ref focused`, `(loading)`/`(error)`, `●n queued`, every
/// badge, and `⟳ n` — `[MNT ?]` must never go missing (`C-T2c′`, `FR-104`), and the badges are the
/// signing state. Beyond step 4 the line clips at the right edge, as it always did. Widths are cells ([`Line::width`]), not bytes or chars, because `inert` can
/// emit wide characters; shortening cuts on a character boundary and then measures.
fn fit(parts: &Parts, palette: &Palette, width: usize) -> Line<'static> {
    let default = parts.default.as_deref();
    let full = line(parts, palette, &parts.repo, None, default);
    if full.width() <= width {
        return full;
    }
    // 1. The repository name, shortened from its end, down to one character.
    let repo_chars: Vec<char> = parts.repo.chars().collect();
    let mut repo = parts.repo.clone();
    for keep in (1..repo_chars.len()).rev() {
        repo = shortened(&repo_chars, keep);
        let candidate = line(parts, palette, &repo, None, default);
        if candidate.width() <= width {
            return candidate;
        }
    }
    // 2. prikk's default, shortened from its end.
    if let Some(value) = default {
        let chars: Vec<char> = value.chars().collect();
        for keep in (0..chars.len()).rev() {
            let candidate = line(parts, palette, &repo, None, Some(&shortened(&chars, keep)));
            if candidate.width() <= width {
                return candidate;
            }
        }
    }
    // 3. The whole segment.
    let without_default = line(parts, palette, &repo, None, None);
    if without_default.width() <= width {
        return without_default;
    }
    // 4. **The focused ref, shortened from its end and marked** (RFC 060 decision 5) — last, and only
    // once everything else has gone, because the ref is what the line is about. The badges are never
    // dropped: they are the signing state (`C-T2c′`, `FR-104`). Past this the line clips at the right
    // edge, as it always did.
    if let Focused::Ref(name) = &parts.focus {
        let chars: Vec<char> = name.chars().collect();
        for keep in (1..chars.len()).rev() {
            let candidate = line(parts, palette, &repo, Some(keep), None);
            if candidate.width() <= width {
                return candidate;
            }
        }
        return line(parts, palette, &repo, Some(1), None);
    }
    without_default
}

/// The first `keep` characters of `chars`, marked as shortened.
fn shortened(chars: &[char], keep: usize) -> String {
    let mut out: String = chars.iter().take(keep).collect();
    out.push_str(ELLIPSIS);
    out
}

/// The focus piece, led by its separator (RFC 029 Handoff B §3's table): nothing while pending (the
/// `(loading)` or `(error)` marker says why), `no ref focused`, or the focused ref.
fn focus_spans(app: &App) -> Focused {
    match app.ref_focus() {
        RefFocus::Pending => Focused::Nothing,
        RefFocus::Unfocused => Focused::Unfocused,
        // **The word beside the name when the focus is the closed current branch** (RFC 084
        // decision 2), which is the ordinary case: stikk opens on prikk's current branch. The word
        // is core's, and sits outside the isolates the name is drawn between.
        RefFocus::Ref(name) if closed_current_branch(app).as_deref() == Some(name) => {
            Focused::Ref(format!(
                "{} ({})",
                identifier(name),
                stikk_core::CLOSED_BESIDE_THE_NAME
            ))
        }
        RefFocus::Ref(name) => Focused::Ref(identifier(name)),
    }
}

/// **The name of prikk's current branch when that branch is closed** (RFC 084 decision 2), and
/// `None` in every other state.
///
/// **Every arm listed, with no `_`**, so a fifth state of
/// [`stikk_model::CurrentBranch`] is a compile error here rather than a branch quietly drawn as any
/// other. Below prikk 0.66 this is never `Some`: a closed current branch is reported as `null`
/// there, which arrives as `Unresolved` and is drawn as the sentence prikk gave.
fn closed_current_branch(app: &App) -> Option<String> {
    let OrientationState::Loaded(view) = app.state() else {
        return None;
    };
    match &view.current_branch {
        CurrentBranch::Closed(branch) => Some(branch.as_str().to_string()),
        CurrentBranch::Branch(_) | CurrentBranch::Unresolved(_) | CurrentBranch::NotReported => {
            None
        }
    }
}

/// What goes beside a focused ref as `prikk's default: `, inert: prikk's current branch when it differs
/// from the focus, or prikk's unresolved text verbatim.
///
/// **Computed from the loaded Orientation on every render**, so it follows every Orientation read — and
/// only those: stikk reads on open, on `r`, and after a commit or seal. Between reads a terminal
/// `prikk branch switch` is not seen here, so nothing in this segment claims to be live. The label is
/// exactly `prikk's default: `, never `HEAD` or anything that reads as an authority (RFC 029 decision 4).
fn prikks_default(app: &App) -> Option<String> {
    let RefFocus::Ref(focused) = app.ref_focus() else {
        return None;
    };
    let OrientationState::Loaded(view) = app.state() else {
        return None;
    };
    match &view.current_branch {
        CurrentBranch::Branch(branch) if branch.as_str() != focused => {
            Some(identifier(branch.as_str()))
        }
        // **A closed current branch carries the word beside its name** (RFC 084 decision 2), from
        // core, so the reader sees it on every screen and not only on Orientation. When it **is**
        // the focus the word goes on the focus itself ([`focus_spans`]), which is where the name is
        // drawn -- this segment exists to name a branch the focus is not.
        CurrentBranch::Closed(branch) if branch.as_str() != focused => Some(format!(
            "{} ({})",
            identifier(branch.as_str()),
            stikk_core::CLOSED_BESIDE_THE_NAME
        )),
        CurrentBranch::Unresolved(text) => Some(inert(text)),
        CurrentBranch::Branch(_) | CurrentBranch::Closed(_) | CurrentBranch::NotReported => None,
    }
}

/// Everything after the focus that is never shortened: the load marker, or the queue and the badges; then
/// the in-flight indicator.
fn tail_spans(app: &App, palette: &Palette) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    match app.state() {
        OrientationState::Loaded(view) => {
            if view.queued_patches > 0 {
                spans.push(sep(palette));
                spans.push(Span::styled(
                    format!("●{} queued", view.queued_patches),
                    Style::default().fg(palette.warn),
                ));
            }
            spans.push(sep(palette));
            spans.append(&mut badges(palette, view.readiness));
        }
        OrientationState::Loading | OrientationState::Failed(_) => {
            spans.push(sep(palette));
            spans.push(Span::styled(
                match app.state() {
                    OrientationState::Failed(_) => "(error)",
                    _ => "(loading)",
                },
                Style::default().fg(palette.dim),
            ));
        }
    }

    let in_flight = app.in_flight_count();
    if in_flight > 0 {
        spans.push(sep(palette));
        spans.push(Span::styled(
            format!("⟳ {in_flight}"),
            Style::default().fg(palette.accent),
        ));
    }
    spans
}

fn sep(palette: &Palette) -> Span<'static> {
    Span::styled("  ·  ", Style::default().fg(palette.dim))
}

/// The capability/readiness badges (design TU-03): `[RO]` when read-only, then author and maintainer
/// readiness. Text-forward so colour is never load-bearing.
fn badges(palette: &Palette, readiness: Readiness) -> Vec<Span<'static>> {
    let mut out = Vec::new();
    if readiness.read_only {
        out.push(Span::styled("[RO] ", Style::default().fg(palette.warn)));
    }
    out.push(role_badge(palette, "AUT", readiness.author));
    out.push(Span::raw(" "));
    out.push(role_badge(palette, "MNT", readiness.maintainer));
    out
}

/// One role's badge (RFC 016 §4, extended to both roles by RFC 026 §3): every state rendered
/// distinctly, never collapsed to two.
///
/// **`?` and `✓` must never be shared** — `C-T2c′`: a claim stikk cannot verify must not render as a
/// pass. Three glyphs carry four ideas:
///
/// | state | glyph | why |
/// |---|---|---|
/// | `Known(Matches)` | `✓` | prikk answered and the key binds |
/// | `Known(Unrecorded)` | `✓` | prikk answered and will bind on first signature — it *can* sign |
/// | `Unknown` | `?` | key material present, binding unanswerable on this prikk |
/// | `Unverifiable` | `?` | stikk cannot see whether there is key material at all (prikk 0.40) |
/// | `Known(NotAdopted \| Mismatch)` | `✗` | prikk answered, and the answer is that it will refuse |
/// | `NotReady` | `–` | nothing to sign with |
///
/// `?` covers both unknowns deliberately at *this* size — a one-cell badge cannot carry the
/// distinction, and both mean "stikk is not claiming". The distinction that matters is in what the
/// session can *do*, which `Capability::derive` already separates, and in the Orientation view's
/// full-sentence rendering, which has room to say which unknown it is.
fn role_badge(palette: &Palette, label: &str, readiness: RoleReadiness) -> Span<'static> {
    let (mark, style) = match readiness {
        RoleReadiness::Known(Binding::Matches | Binding::Unrecorded) => {
            ("✓", Style::default().fg(palette.ok))
        }
        RoleReadiness::Known(Binding::NotAdopted | Binding::Mismatch) => {
            ("✗", Style::default().fg(palette.warn))
        }
        RoleReadiness::Known(Binding::Absent) | RoleReadiness::NotReady => {
            ("–", Style::default().fg(palette.dim))
        }
        RoleReadiness::Unknown | RoleReadiness::Unverifiable => {
            ("?", Style::default().fg(palette.warn))
        }
    };
    Span::styled(format!("[{label} {mark}]"), style)
}

#[cfg(test)]
mod tests;

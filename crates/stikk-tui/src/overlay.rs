//! The overlay layer (design TU-02/07/08; RFC 007; RFC 010).
//!
//! An overlay is drawn above the active view without destroying it. This increment ships: the
//! **glossary / help** browser (FR-111), the **ref picker** (RFC 006), the **refusal explanation**
//! overlay (TU-08/FR-110), the **command palette** (TU-07/FR-125), the **recent-refusals** list
//! (FR-112), and the **Background Operations** listing (TU-01; RFC 010 — no cancel action this
//! increment). Overlays form a stack; the top one renders and receives navigation keys.
//!
//! [`Overlay::Loading`] is the pending-overlay counterpart to [`stikk_app::Screen::Loading`] (RFC 010
//! §5): pushed immediately for an overlay-bound request (currently only the ref picker's), replaced or
//! removed by `App::apply` (crate-private), and popped directly by `back()` like any other overlay.
//!
//! The refusal overlay is the load-bearing one: prikk's message is shown **verbatim and inert**, in a
//! quoted content region visibly distinct from stikk's chrome (C-T2a/C-T2b); the gloss and the
//! next-steps are stikk's own, separate from and below the message (ER-02/C-T4c). [`Overlay::Stale`]
//! (RFC 013 §5) looks similar but is a **distinct type**, not a `Refusal` carrying stikk's own words:
//! it exists precisely so nothing stikk itself says can be labelled as prikk's (design-review C1).

use ratatui::Frame;
use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};

use stikk_app::{Operation, OperationStatus, Overlay, RefNameKind, RefWriteKind, SavePathKind};
use stikk_core::{
    ConfirmationSummary, CountKind, Key, KeyClaim, NextStep, RecordedChange, RecordedChanges,
    RefusalCard, RefusalRecord, RefusedPath, RenameAlso, actions, glossary,
};
use stikk_model::{Capability, Tier};

use crate::text::{identifier, inert, wrap_indented};
use crate::theme::Palette;
/// Render the top overlay centred over `area`, clearing the region beneath it first (TU-02).
/// Draw the top overlay.
///
/// `marked_ref` is the ref the picker has marked for a comparison (RFC 041 decision 1), or `None`.
/// **It is passed in rather than stored in [`Overlay::RefPicker`]** because the mark outlives the
/// picker -- it survives closing and reopening, and only a ref change ends it -- so `App` owns it
/// and there is one source of truth. This is the shape History's renderer already takes for its
/// block mark, for the same reason.
pub fn render(
    overlay: &Overlay,
    marked_ref: Option<&str>,
    palette_rows: &[&'static stikk_core::Action],
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    match overlay {
        Overlay::Glossary => render_glossary(palette, scroll, frame, area),
        Overlay::Loading { what, .. } => render_loading(what, palette, frame, area),
        Overlay::Operations { operations } => render_operations(operations, palette, frame, area),
        Overlay::RefPicker {
            refs,
            cursor,
            unpublished_main,
            unpublished_current,
        } => render_ref_picker(
            RefPickerRows {
                refs,
                cursor: *cursor,
                unpublished_main: *unpublished_main,
                unpublished_current: *unpublished_current,
                marked_ref,
            },
            palette,
            frame,
            area,
        ),
        Overlay::BundlePath { typed } => render_bundle_path(typed, palette, scroll, frame, area),
        Overlay::TrustPublicKey { typed, error } => {
            render_trust_public_key(typed, error.as_deref(), palette, scroll, frame, area);
        }
        Overlay::TrustKeyId {
            public_key,
            typed,
            error,
        } => render_trust_key_id(
            public_key,
            typed,
            error.as_deref(),
            palette,
            scroll,
            frame,
            area,
        ),
        Overlay::TrustConflict { warning } => {
            render_trust_conflict(warning, palette, scroll, frame, area)
        }
        Overlay::TrustResult {
            printed,
            see_verify,
            stikk_said,
            also_trusted_as,
            ..
        } => render_trust_result(
            TrustResultCard {
                printed,
                see_verify: *see_verify,
                stikk_said: stikk_said.as_deref(),
                also_trusted_as: also_trusted_as.as_deref(),
                title: overlay.title(),
            },
            palette,
            scroll,
            frame,
            area,
        ),
        Overlay::SavePath {
            what,
            heading,
            typed,
        } => render_save_path(what, heading, typed, palette, scroll, frame, area),
        Overlay::SaveResult { saved } => render_save_result(saved, palette, scroll, frame, area),
        Overlay::ExportPath { reff, typed } => {
            render_export_path(reff, typed, palette, scroll, frame, area);
        }
        Overlay::Refusal { card, cursor } => {
            render_refusal(card, *cursor, palette, scroll, frame, area)
        }
        Overlay::Stale {
            operation,
            cause: _,
            headline,
            gloss,
            next_steps,
            cursor,
        } => render_stale(
            operation, headline, gloss, next_steps, *cursor, palette, scroll, frame, area,
        ),
        Overlay::CommitWouldRefuse { paths } => {
            render_commit_would_refuse(paths, palette, scroll, frame, area);
        }
        Overlay::CommitWouldRefuseDeclarations { declarations } => {
            render_commit_would_refuse_declarations(declarations, palette, scroll, frame, area);
        }
        Overlay::ActionList {
            subject,
            entries,
            cursor,
            readiness,
            ref_focused,
        } => render_action_list(
            subject,
            entries,
            *cursor,
            *readiness,
            *ref_focused,
            palette,
            frame,
            area,
        ),
        Overlay::Palette {
            filter,
            cursor,
            readiness,
            ref_focused,
        } => render_palette(
            (palette_rows, filter),
            *cursor,
            *readiness,
            *ref_focused,
            palette,
            frame,
            area,
        ),
        Overlay::Refusals { records, cursor } => {
            render_refusals(records, *cursor, palette, frame, area);
        }
        Overlay::Confirmation {
            summary,
            tier,
            typed,
            error,
        } => render_confirmation(
            summary,
            *tier,
            typed,
            error.as_deref(),
            palette,
            scroll,
            frame,
            area,
        ),
        Overlay::CommitMessage {
            reff,
            typed,
            messages_persist,
        } => {
            render_commit_message(reff, typed, *messages_persist, palette, scroll, frame, area);
        }
        // **The title is the program's** (RFC 079 Handoff B §1.3): `Overlay::title` already
        // decides this card's title, and the dispatch was choosing the same words a second time.
        // The next step stays here, because the dispatch chooses it by matching on the variant.
        Overlay::CommitResult { result } => {
            render_commit_result(result, None, overlay.title(), palette, scroll, frame, area);
        }
        Overlay::UndoMessage { block, typed } => {
            render_undo_message(block, typed, palette, scroll, frame, area);
        }
        Overlay::UndoRecorded { result } => render_commit_result(
            result,
            Some(stikk_core::SEAL_THE_UNDO),
            overlay.title(),
            palette,
            scroll,
            frame,
            area,
        ),
        Overlay::UndoStopped { changed, text } => {
            render_undo_stopped(changed, text, palette, scroll, frame, area);
        }
        Overlay::SealConsent { reff, acknowledged } => {
            render_seal_consent(reff, *acknowledged, palette, scroll, frame, area);
        }
        Overlay::SealResult { result } => render_seal_result(result, palette, scroll, frame, area),
        Overlay::RefName {
            kind,
            source,
            typed,
        } => render_ref_name(*kind, source, typed, palette, scroll, frame, area),
        Overlay::TagMessage {
            name,
            target,
            typed,
        } => render_tag_message(name, target, typed, palette, scroll, frame, area),
        Overlay::RefWriteResult { kind, lines } => {
            render_ref_write_result(*kind, lines, palette, scroll, frame, area);
        }
        Overlay::SwitchResult { printed, noted } => {
            render_switch_result(printed, noted, palette, scroll, frame, area);
        }
        Overlay::MergeResult { printed } => {
            render_merge_result(printed, palette, scroll, frame, area)
        }
        Overlay::ImportResult { printed } => {
            render_import_result(printed, palette, scroll, frame, area)
        }
        Overlay::ExportResult { printed } => {
            render_export_result(printed, palette, scroll, frame, area)
        }
    }
}

/// The Glossary & Help overlay: key reference, Git → prikk terminology, and — since RFC 023 F2 — the
/// **code explanations**, which shipped authored, reviewed, tested and rendered nowhere.
///
/// **Wrap, scroll and the explanations are one change, not three.** RFC 018 shipped wrapping alone and
/// reverted it: without somewhere to scroll to, wrapping turns *truncated-but-present* into *absent*,
/// and at 80×24 left exactly one of eleven terms reachable. That revert is why the explanations waited
/// too — `code_entries()` roughly doubles this panel's height, so adding them to an unscrollable pane
/// would have made the terminology worse to reach in order to make the codes reachable at all.
///
/// The wrap is stikk's own ([`crate::text::wrap_indented`]) rather than `Paragraph::wrap`, so the line
/// count is exact and the scroll clamp cannot overshoot; see that function for why that matters.
///
/// **Does not use [`Panel`], deliberately** (RFC 024 §2): this is the one overlay the user *scrolls*,
/// so its viewport position is state (`offset`) rather than a consequence of the content's height, and
/// it has no action region to anchor — every row is prose. It satisfies the gate's first assertion by
/// the other branch, advertising `lines X–Y of Z` in its title, which is the idiom `Panel` and
/// `ListPanel` then adopted from it.
fn render_glossary(palette: &Palette, scroll: &Scroll, frame: &mut Frame, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .style(Style::default().fg(palette.fg));
    let region = centered(74, area.height.saturating_sub(2), area);
    // Inside the border. `MIN_WIDTH` is 80 and this overlay is 74 wide, so `text_width` is 72 in every
    // terminal stikk renders in at all — but it is derived rather than written, because a width that is
    // "always N" until someone changes a constant is exactly the shape this project keeps correcting.
    // `- 2` for the border columns, `- 1` for a right gutter: wrapping to the full inner width puts
    // prose flush against the box edge, which reads as if it were cut off.
    let text_width = usize::from(region.width.saturating_sub(3));

    // **Wrapped to the width it is drawn at** (RFC 060 decision 2), like every panel: at 60 columns
    // several key rows used to run into the border.
    let lines = glossary_lines(palette).rows(text_width);
    crate::text::record_overflow(
        "Glossary & Help",
        &lines,
        usize::from(region.width.saturating_sub(2)),
    );

    // **The same foot line every scrolling surface has** (RFC 060 decision 3), which costs the text
    // a row — so whether it is needed is decided before the viewport is.
    let inner_height = region.height.saturating_sub(2);
    let rows = u16::try_from(lines.len()).unwrap_or(u16::MAX);
    let foot_needed = rows > inner_height;
    let viewport = if foot_needed {
        inner_height.saturating_sub(1)
    } else {
        inner_height
    };

    // **The shared clamp** (RFC 060 decision 3, as Handoff B corrects it): the renderer is the only
    // thing that knows the viewport and the wrapped height, so it tells the scroll its extent and
    // takes back the clamped offset — exactly as `Panel` does. `fit` gives 0 when everything fits,
    // so a tall terminal simply cannot scroll.
    let offset = scroll.fit(lines.len(), usize::from(viewport));
    let at_end = scroll.at_end();

    // `NFR-A03`: whatever scrolls this panel is discoverable *from* this panel — the Keys section below
    // names the keys, and the title says where you are, so "there is more" is never something a user has
    // to guess. Only shown when there is somewhere to go.
    // **The title no longer names the scroll key** (RFC 060 decision 3, held by review v1 C1): the
    // foot line below names it, and two idioms for one fact is what that decision removed.
    let position = crate::title::Position::of(offset, usize::from(viewport), lines.len());
    let title = crate::title::Title::of("Glossary & Help")
        .position(position)
        .render(region.width);
    // **And no row is left below the area in silence** (RFC 060 Handoff C §2).
    crate::text::record_cut(
        "Glossary & Help",
        lines.len(),
        usize::from(viewport),
        position.is_some(),
    );

    frame.render_widget(Clear, region);
    let block = block.title(title);
    let inner = block.inner(region);
    frame.render_widget(block, region);
    let [text_area, foot_area] = Layout::vertical([
        Constraint::Length(viewport),
        Constraint::Length(u16::from(foot_needed)),
    ])
    .areas(inner);
    // **Sliced, not scrolled** (review v1 §2.1): `Paragraph::scroll` counts in `u16`.
    frame.render_widget(
        Paragraph::new(crate::text::rows_from(lines, offset)),
        text_area,
    );
    if foot_needed {
        // **Which key**, said once, in the label colour — the Glossary says it the same way a card
        // does (RFC 060 decision 3).
        let hint = if at_end {
            "  \u{2191} more above"
        } else {
            "  \u{2193} more below"
        };
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                hint,
                Style::default().fg(palette.dim),
            ))),
            foot_area,
        );
    }
}

/// Every line of the Glossary panel, already wrapped to `text_width`, so the caller's scroll clamp is
/// exact. Split out from the renderer so a test can count and inspect the lines without a terminal.
fn glossary_lines<'a>(palette: &Palette) -> Body<'a> {
    // RFC 018 F1: the line this replaced ("stikk reads prikk; it never writes your repository") was
    // true when written and false the moment stikk gained a mutation — anchored to a feature set, not
    // to anything that could not change. A user-facing claim may rest on an invariant this project
    // enforces (CON-1, C-E2); it must never rest on the set of features that happen to exist today. The
    // replacement rests on CON-1: every repository write happens inside prikk itself, through its
    // public surface, never as a direct write stikk performs — true before commit/seal existed, true
    // after, and true of whatever mutation lands next.
    let mut lines = Body::new();
    lines.prose(
        Style::default().fg(palette.dim),
        "  ",
        "Every repository write happens inside prikk itself, never in stikk.",
    );
    lines.blank();
    section(&mut lines, palette, "Keys");
    // **From the catalog** (RFC 061 decision 6): this section used to be a list of its own, and it
    // was the list that drifted furthest -- it still taught `Q`, `C`, `S`, `i` and `I` after the
    // keys changed, and `v` for two different things. Every key here is one `keys.rs` dispatches,
    // because both read `actions`.
    lines.prose(
        Style::default().fg(palette.dim),
        "  ",
        "A letter means one action, in either case.",
    );
    // **As wide as the widest key the catalog binds, and two columns of gap** -- computed, so a
    // key added later cannot collide with its own description (see [`key_line`]).
    let column = actions::all()
        .iter()
        .filter_map(|action| action.key)
        .map(|key| key.every().chars().count())
        .max()
        .unwrap_or(13)
        + 2;
    for action in actions::all() {
        let Some(key) = action.key else { continue };
        key_line(&mut lines, palette, &key.every(), action.name, column);
    }
    // The actions with no key of their own are found by name.
    lines.prose(
        Style::default().fg(palette.dim),
        "  ",
        "Every other action is found by name: press : for the list, or Enter for what can be done \
         with the selected row.",
    );
    lines.blank();
    section(&mut lines, palette, "Git → prikk");
    // Review v1 C1: a literal `22` broke the moment a term ("checkout / switch branch", "merge conflict
    // / resolve") ran 24 chars long — the prikk half ran straight into it, unseparated. Computed from
    // the actual terms so a future long one still lines up — `+ 2` for a real gap, since padding a term
    // to *exactly* its own length (the first fix attempt here) leaves zero space before the next column
    // for whichever term is longest, the same defect in miniature.
    let git_column_width = glossary::terminology()
        .iter()
        .map(|term| term.git.chars().count())
        .max()
        .unwrap_or(0)
        + 2;
    for term in glossary::terminology() {
        // **The prikk half hangs under its own column** (RFC 060 decision 2), so a pair that does not
        // fit the panel continues rather than running into the border.
        lines.hanging(
            Style::default().fg(palette.accent),
            Style::default().fg(palette.fg),
            &format!("  {:<git_column_width$}", term.git),
            &" ".repeat(git_column_width + 2),
            term.prikk,
        );
        // Wrapped, not truncated — the RFC 018 fix, now that there is somewhere for the overflow to go.
        lines.prose(Style::default().fg(palette.dim), "    ", term.note);
    }

    // RFC 035 review v2 §2: quoted content rows are **stikk's own notation**, not prikk's word and
    // not a Git word, so the Glossary names them. A reader meets `\u202e` on a row in Patch detail
    // with nothing else to ask; without this section they would be right to suspect stikk mangled
    // the file.
    for notation in glossary::notations() {
        lines.blank();
        section(&mut lines, palette, notation.title);
        lines.prose(Style::default().fg(palette.dim), "  ", notation.note);
    }

    // RFC 023 F2: `code_entries()` had **zero call sites** outside `glossary.rs`. A refusal card's
    // `glossary: <code>` line named a code with nowhere to read it; this is the somewhere.
    lines.blank();
    section(&mut lines, palette, "Codes you may see on a refusal");
    for entry in glossary::code_entries() {
        lines.prose(Style::default().fg(palette.accent), "  ", entry.code);
        lines.prose(Style::default().fg(palette.fg), "    ", entry.title);
        lines.prose(Style::default().fg(palette.dim), "    ", entry.explanation);
        if !entry.see_also.is_empty() {
            lines.prose(
                Style::default().fg(palette.dim),
                "    ",
                format!("see also: {}", entry.see_also.join(" · ")),
            );
        }
        lines.blank();
    }
    lines
}

/// Everything the ref picker's renderer needs. One struct rather than five positional arguments,
/// for the reason [`stikk_app::CompareFocus`] is one: four of these are `bool` and `usize` side
/// by side, which is where a caller swaps two without the compiler noticing.
struct RefPickerRows<'a> {
    refs: &'a [String],
    cursor: usize,
    unpublished_main: bool,
    unpublished_current: bool,
    /// The ref marked for a comparison (RFC 041 decision 1), or `None`.
    marked_ref: Option<&'a str>,
}

fn render_ref_picker(picker: RefPickerRows<'_>, palette: &Palette, frame: &mut Frame, area: Rect) {
    let RefPickerRows {
        refs,
        cursor,
        unpublished_main,
        unpublished_current,
        marked_ref,
    } = picker;
    // RFC 029 Handoff B §4. The row states a fact — nothing named `heads/main` is published — and makes
    // no claim about what prikk would do there.
    // **What this picker is looking at is core's claim** (RFC 070 Handoff D §3.3), from the two
    // facts the program holds.
    let shape = stikk_core::PickerShape::of(unpublished_main, unpublished_current);
    if shape == stikk_core::PickerShape::NothingPublished {
        ListPanel {
            title: " Choose ref ",
            width: 52,
            header: {
                let mut header = Body::new();
                header.prose(Style::default().fg(palette.dim), "  ", "no published refs");
                header
            },
            items: vec![{
                let mut row = Body::new();
                row.selectable(palette, true, "heads/main (not published)");
                row
            }],
            cursor: Some(0),
            style: Style::default().fg(palette.fg),
        }
        .render(frame, area);
        return;
    }
    // **The sentence goes in the header, the tag on the row** (RFC 037 decision 4) — the pattern
    // the `unpublished_main` branch above already uses, and for the same reason: this panel is a
    // fixed-width list with one row per entry, so prose appended to a ref name is prose that gets
    // cut off. The header says it once, in full; the row carries a tag short enough to survive
    // beside a name.
    let mut header = Body::new();
    if shape == stikk_core::PickerShape::ListedWithTheCurrentBranch {
        header.prose(
            Style::default().fg(palette.dim),
            "  ",
            "the first is the branch you are on, before its first seal",
        );
    }
    let (items, selection) = if refs.is_empty() {
        (
            vec![{
                let mut row = Body::new();
                row.prose(Style::default().fg(palette.dim), "  ", "no refs reported");
                row
            }],
            None,
        )
    } else {
        (
            refs.iter()
                .enumerate()
                .map(|(i, name)| {
                    // **The tag is stikk's own words; the name is the repository's** (RFC 037
                    // decision 4, RFC 036). prikk reports the branch, not a sentence about it, so
                    // stikk says what it means in its own voice rather than inventing a quotation.
                    let label =
                        if shape == stikk_core::PickerShape::ListedWithTheCurrentBranch && i == 0 {
                            format!("{}  (not yet published)", identifier(name))
                        } else {
                            identifier(name)
                        };
                    // **Two marks in two columns**, as History draws its own (RFC 038 decision
                    // 3): the cursor is where you are, `\u{25cf}` is what you set, and one row can
                    // be both -- which is the ordinary case right before `d`.
                    let marked = marked_ref == Some(name.as_str());
                    let mut row = Body::new();
                    row.selectable_marked(palette, i == cursor, marked, label);
                    row
                })
                .collect(),
            Some(cursor),
        )
    };
    // **The title says a mark is set** (RFC 041 decision 1), because the marked row can be
    // scrolled out of sight -- the same reason History's title says it.
    let title = if marked_ref.is_some() {
        " Choose ref \u{00b7} \u{25cf} marked \u{2014} d compares it with the selected ref "
    } else {
        " Choose ref \u{00b7} m marks a ref to compare "
    };
    ListPanel {
        title,
        // Wider than the 52 this panel used, so a ref name and its tag fit side by side. The
        // picker's names were already the longest thing this overlay draws.
        width: 64,
        header,
        items,
        cursor: selection,
        style: Style::default().fg(palette.fg),
    }
    .render(frame, area);
}

fn render_refusal(
    card: &RefusalCard,
    cursor: usize,
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    // Two regions, not one `Paragraph` sized by a guess (review v2, C2): `lines.len()` counts
    // *logical* lines, but a long verbatim or gloss wraps to several rows each, and a `+N` headroom
    // guess starves whichever section it under-counts — which turned out to be the next-step list,
    // the one thing this card exists to make actionable, silently clipped since 0.3.0 on any card long
    // enough to wrap (schema-skew's `Upgrade prikk` step among them). Laying the next-steps out as
    // their own region, sized to their exact known height and anchored at the bottom, makes them
    // structurally unclippable: whatever runs out of room under pressure is prose, in the region above,
    // never an action.

    // ① prikk's message, verbatim and inert, in a quoted region distinct from stikk chrome (C-T2b).
    //
    // **Wrapped in stikk** (RFC 024 §2) rather than by `Paragraph::wrap`, so the prose height is a fact
    // and the panel can say when it is showing only part of it.
    //
    // **Every row of a wrapped verbatim line carries the quote bar** (RFC 026 Handoff C §1). It used
    // to stop at the first row, so a refusal long enough to wrap lost the bar exactly where the reader
    // most needs to know they are still inside prikk's words and not stikk's. RFC 024 left it
    // deliberately — fixing framing inside a sizing change was the bundling that increment ruled out —
    // and left it as a one-argument change.
    //
    // **The wrap call is unchanged, on purpose.** `QUOTE_BAR` is four display columns and so was the
    // four-space indent it replaces, so the wrap points cannot move; keeping the same
    // `wrap_indented(.., "    ")` call and re-labelling each row afterwards makes that true by
    // construction rather than by arithmetic, and `the_quote_bar_does_not_reflow_the_text` asserts it.
    let mut prose = Body::new();
    prose.prose(Style::default().fg(palette.dim), "  ", "prikk reported —");
    // **Every row of prikk's message carries the quote bar** (RFC 026 Handoff C §1), and the panel
    // wraps it to the width it is drawn at (RFC 060 decision 2).
    prose.quoted(palette, inert(&card.verbatim));
    prose.blank();

    // ② the gloss — stikk's own voice, separate and below (ER-02). Absent ⇒ verbatim-only (RR-5).
    if let Some(gloss) = &card.gloss {
        prose.prose(Style::default().fg(palette.dim), "  ", gloss.clone());
        prose.blank();
    }

    // ④ glossary links for any named code (FR-111).
    if !card.glossary_codes.is_empty() {
        prose.prose(
            Style::default().fg(palette.accent),
            "  ",
            format!("glossary: {}", card.glossary_codes.join(", ")),
        );
    }

    // ③ next-steps — stikk-authored, selectable (C-T2b). Their own region, below.
    let mut actions = Body::new();
    actions.prose(Style::default().fg(palette.dim), "  ", "What you can do:");
    for (i, step) in card.next_steps.iter().enumerate() {
        actions.selectable(palette, i == cursor, step.label.clone());
    }
    // The `+ 12` headroom estimate this used to carry is gone: `prose` is wrapped, so `Panel` sizes it
    // exactly instead of guessing generously and hoping.
    Panel {
        title: " prikk refused ",
        width: REFUSAL_WIDTH,
        prose,
        actions,
        style: Style::default().fg(palette.warn),
        scroll,
        confirms: false,
        dim: Style::default().fg(palette.dim),
    }
    .render(frame, area);
}

/// Render [`Overlay::Stale`] — deliberately its own function, not a `Stale`-flavoured
/// [`render_refusal`]: every line here is stikk's own voice, so the label must say so, never "prikk
/// reported" (design-review C1, RFC 013).
#[allow(clippy::too_many_arguments)] // one more than render_refusal: the headline now comes from core
fn render_stale(
    operation: &str,
    headline: &str,
    gloss: &str,
    next_steps: &[NextStep],
    cursor: usize,
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    // Same two-region layout `render_refusal` now uses (review v3, "before you push"): prose absorbs
    // any shortfall in the height estimate, the next-step list gets its own exact height and cannot be
    // clipped by construction. Today this card's gloss is always a fixed, stikk-authored constant (RFC
    // 013 §5), so the old single-`Paragraph` shape happened to survive at ordinary sizes — but this
    // overlay follows a mutation stopped mid-flight, and a card that clips its one action under
    // pressure is not a card to leave fragile just because nothing has lengthened it yet.

    // ① stikk's own explanation — attributed to stikk, never to prikk (C-T2b/design-review C1).
    let mut prose = Body::new();
    prose.prose(Style::default().fg(palette.dim), "  ", "stikk stopped —");
    prose.spans(
        "    ",
        vec![
            Span::styled("  │ ", Style::default().fg(palette.warn)),
            // **Not a heading** (RFC 060 decision 8): this row carries the operation *and* the
            // headline, so it is a sentence, in the body's own colour.
            Span::styled(inert(operation), Style::default().fg(palette.fg)),
            // RFC 030 amendment A3: the headline follows the cause and comes from `stikk-core`
            // (`stale_headline`), so a worktree change never reads as a repository change here.
            Span::styled(headline.to_string(), Style::default().fg(palette.fg)),
        ],
    );
    prose.blank();

    // ② the gloss, in stikk's own voice — never quoted as if it were prikk's. Wrapped by the panel,
    // to the width it is drawn at (RFC 060 decision 2).
    prose.prose(Style::default().fg(palette.dim), "  ", gloss);

    // ③ next-steps — stikk-authored, selectable (C-T2b); always exactly one this increment (`Refresh`).
    // Their own region, below.
    let mut actions = Body::new();
    actions.prose(Style::default().fg(palette.dim), "  ", "What you can do:");
    for (i, step) in next_steps.iter().enumerate() {
        actions.selectable(palette, i == cursor, step.label.clone());
    }
    Panel {
        title: " stikk stopped ",
        width: REFUSAL_WIDTH,
        prose,
        actions,
        style: Style::default().fg(palette.warn),
        scroll,
        confirms: false,
        dim: Style::default().fg(palette.dim),
    }
    .render(frame, area);
}

/// Render [`Overlay::CommitWouldRefuseDeclarations`] (RFC 034 §5).
///
/// The same shape as [`render_commit_would_refuse`], with one deliberate difference: **stikk offers no
/// next steps of its own.** prikk's refusal for a declaration already names its measured ways out — run
/// `prikk mv` again, or move the destination back — and RFC 032 A3's stikk-authored suffix is for below
/// prikk 0.44, where prikk said nothing at all. Repeating prikk's advice in stikk's voice would make it
/// stikk's claim (`ER-02`), and inventing a second route would be worse.
fn render_commit_would_refuse_declarations(
    declarations: &[stikk_core::RefusedDeclaration],
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    // **The width the panel will draw at** (RFC 060 decision 2), which is also what the declarations
    // below must be fitted to before their row count can be known.
    let text_width = panel_text_width(REFUSAL_WIDTH, area);
    let intro = wrap_indented(
        "Commit is unavailable: prikk reports that it would refuse the declared rename below, and a \
         refused declaration refuses the whole commit. Nothing was armed.",
        text_width,
        "  ",
    );
    let mut prose = Body::new();
    let mut prose_len = intro.len() + 1;
    for row in intro {
        prose.row(Line::from(Span::styled(
            row,
            Style::default().fg(palette.fg),
        )));
    }
    prose.blank();

    let mut actions = Body::new();
    actions.prose(
        Style::default().fg(palette.dim),
        "  ",
        "prikk's refusal above names what to do.",
    );
    actions.row(Line::from(Span::styled(
        "  Esc: close",
        Style::default().fg(palette.dim),
    )));

    // **The budget, exactly as `Panel` will spend it** (RFC 034 Handoff C): it draws
    // `area.height − 2 − actions` prose rows, and the intro above is already wrapped, so what is
    // left for the declarations is a count rather than a guess.
    let prose_rows = usize::from(area.height.saturating_sub(2)).saturating_sub(2);
    let available = prose_rows.saturating_sub(prose_len);
    prose_len += available;
    let _ = prose_len;
    for row in declaration_lines(declarations, available, text_width, palette) {
        prose.row(row);
    }

    Panel {
        title: " Commit unavailable ",
        width: REFUSAL_WIDTH,
        prose,
        actions,
        style: Style::default().fg(palette.warn),
        scroll,
        confirms: false,
        dim: Style::default().fg(palette.dim),
    }
    .render(frame, area);
}

/// The refused declarations, fitted to `available` rows **whole** (RFC 034 Handoff C), in
/// [`frozen_lines`]'s shape and for the same reason.
///
/// **This overlay does not scroll.** `↓` falls through it (`app::App::nav_down`), so a row past
/// the fold is a row the reader can never reach — the card's honest `lines 1–20 of 42` told them
/// something was missing and gave them no way to see it. Worse, the cut landed anywhere: the last
/// visible rows could be a declaration's heading and `prikk reported —` with nothing under it.
///
/// So the card drops **whole declarations** and says how many, and **the first is always kept
/// whole** even if it alone overflows: it is the one prikk's commit would stop on first, and a
/// card showing none of them would say nothing at all. That last case is the only one where this
/// card still clips, and `Panel` still says so in the title.
///
/// **Rows are counted as drawn** — cells, not characters (`wrap_cells`) — so a path in a wide
/// script cannot make the count disagree with what is on screen.
fn declaration_lines(
    declarations: &[stikk_core::RefusedDeclaration],
    available: usize,
    text_width: usize,
    palette: &Palette,
) -> Vec<Line<'static>> {
    // One declaration's rows: its heading, stikk's attribution, prikk's reason quoted, a blank.
    let block = |declaration: &stikk_core::RefusedDeclaration| -> Vec<Line<'static>> {
        let mut out: Vec<Line<'static>> = Vec::new();
        // The rule per piece, before formatting (RFC 036 §3): two paths, then stikk's words.
        let heading = format!(
            "declared rename {} → {}",
            identifier(&declaration.old_path),
            identifier(&declaration.new_path)
        );
        for row in wrap_cells(&heading, text_width, "  ") {
            out.push(Line::from(Span::styled(
                row,
                Style::default().fg(palette.fg),
            )));
        }
        out.push(Line::from(Span::styled(
            "  prikk reported —",
            Style::default().fg(palette.dim),
        )));
        for row in wrap_cells(&inert(&declaration.reason), text_width, QUOTE_INDENT) {
            out.push(Line::from(vec![
                Span::styled(QUOTE_BAR, Style::default().fg(palette.warn)),
                Span::styled(
                    row.get(QUOTE_INDENT.len()..)
                        .unwrap_or_default()
                        .to_string(),
                    Style::default().fg(palette.fg),
                ),
            ]));
        }
        out.push(Line::from(""));
        out
    };
    let remainder = |unshown: usize| -> Vec<Line<'static>> {
        wrap_cells(
            &stikk_core::unshown_declarations_line(unshown),
            text_width,
            "  ",
        )
        .into_iter()
        .map(|row| Line::from(Span::styled(row, Style::default().fg(palette.dim))))
        .collect()
    };

    let blocks: Vec<Vec<Line<'static>>> = declarations.iter().map(block).collect();
    if blocks.iter().map(Vec::len).sum::<usize>() <= available {
        return blocks.into_iter().flatten().collect();
    }
    // Room for the remainder is kept **before** any declaration is laid out: a list that stops
    // without saying so is the defect this shape exists to prevent.
    let foot = remainder(blocks.len());
    let room = available.saturating_sub(foot.len());
    let mut out: Vec<Line<'static>> = Vec::new();
    let mut shown = 0usize;
    for rows in &blocks {
        // **The first is kept whatever its size**, and every later one only if it fits whole.
        if shown > 0 && out.len() + rows.len() > room {
            break;
        }
        out.extend(rows.clone());
        shown += 1;
    }
    out.extend(remainder(blocks.len() - shown));
    out
}

/// Render [`Overlay::CommitWouldRefuse`] (RFC 027 decision 5).
///
/// Three parts, each in one voice:
/// 1. **stikk's statement** of why commit is unavailable — stikk's words, above everything prikk said.
/// 2. **Each refused entry**: its kind and path (inert, hard-wrapped so a long path stays whole), then
///    `prikk reported —` and prikk's reason verbatim, under the quote bar on every wrapped row, exactly
///    as the refusal card quotes prikk (RFC 026 Handoff C §1).
/// 3. **stikk's next steps** ([`stikk_core::would_refuse_next_steps`]) in the panel's action region,
///    which [`Panel`] never clips while a row remains — when there are more refused paths than rows,
///    the prose is what gives way, and the title says so.
fn render_commit_would_refuse(
    paths: &[RefusedPath],
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    let mut prose = Body::new();
    prose.prose(
        Style::default().fg(palette.fg),
        "  ",
        "Commit is unavailable: prikk reports that it would refuse the paths below, and one refused \
         path refuses the whole commit. Nothing was armed.",
    );
    prose.blank();

    for path in paths {
        // **A path, not a heading** (RFC 060 decision 8): the row names a refused path, which is a
        // value, so it takes the body's colour and no emphasis.
        prose.prose(
            Style::default().fg(palette.fg),
            "  ",
            format!(
                "{} {}",
                identifier(path.kind.label()),
                identifier(&path.path)
            ),
        );
        prose.prose(Style::default().fg(palette.dim), "  ", "prikk reported —");
        prose.quoted(palette, inert(&path.reason));
        prose.blank();
    }

    let mut actions = Body::new();
    actions.prose(Style::default().fg(palette.dim), "  ", "What you can do:");
    for step in stikk_core::would_refuse_next_steps(paths) {
        // The bullet opens the row and the rest hangs under the text, so a step that wraps does not
        // grow a second bullet.
        actions.hanging(
            Style::default().fg(palette.fg),
            Style::default().fg(palette.fg),
            "  · ",
            "    ",
            step,
        );
    }
    actions.row(Line::from(Span::styled(
        "  Esc: close",
        Style::default().fg(palette.dim),
    )));

    Panel {
        title: " Commit unavailable ",
        width: REFUSAL_WIDTH,
        prose,
        actions,
        style: Style::default().fg(palette.warn),
        scroll,
        confirms: false,
        dim: Style::default().fg(palette.dim),
    }
    .render(frame, area);
}

/// **The action list** (RFC 061 decision 3): what can be done with the selected row, then with the
/// screen.
///
/// One row per entry, its key beside its name where it has one, and an unavailable entry **dimmed
/// with its reason on the row below it** (`TU-07`) rather than hidden — the same rule the palette
/// keeps, from the same catalog method, so the two cannot disagree.
// Eight: the overlay's four fields, plus the palette, the frame and the area every renderer takes.
#[allow(clippy::too_many_arguments)]
fn render_action_list(
    subject: &str,
    entries: &[&'static stikk_core::Action],
    cursor: usize,
    readiness: stikk_model::Readiness,
    ref_focused: bool,
    palette: &Palette,
    frame: &mut Frame,
    area: Rect,
) {
    let mut lines: Vec<Body> = Vec::new();
    for (i, action) in entries.iter().enumerate() {
        let reason = action.unavailable_reason(readiness, ref_focused);
        let disabled = reason.is_some();
        let name_style = match (i == cursor, disabled) {
            (_, true) => Style::default().fg(palette.dim),
            (true, false) => crate::theme::selected(palette),
            (false, false) => Style::default().fg(palette.fg),
        };
        let mut row = Body::new();
        row.spans(
            "    ",
            vec![
                Span::styled(
                    crate::theme::marker(i == cursor),
                    Style::default().fg(palette.accent),
                ),
                Span::styled(format!("{:<38}", action.name), name_style),
                Span::styled(
                    action.key.map(Key::label).unwrap_or_default(),
                    Style::default().fg(palette.dim),
                ),
            ],
        );
        if i == cursor {
            row.select();
        }
        lines.push(row);
        if let Some(reason) = reason {
            // **On the row below it**, not beside it: an entry's name and its reason both read whole
            // at 60 columns that way, where the palette's one-row form needs 80.
            let mut row = Body::new();
            row.prose(
                Style::default().fg(palette.warn),
                "      ",
                format!("— {reason}").as_str(),
            );
            lines.push(row);
        }
    }
    // The cursor indexes entries, and a disabled entry adds a row of its own, so the panel's
    // selection is the row the entry starts on.
    let selected_row = entries
        .iter()
        .take(cursor)
        .filter(|action| action.unavailable_reason(readiness, ref_focused).is_some())
        .count()
        + cursor;
    let title = format!(" {} ", inert(subject));
    ListPanel {
        title: &title,
        // Narrower than the palette's 80: an entry here is a name and a key, with its reason on its
        // own row, and the list belongs beside the row it is about.
        width: 56,
        header: Body::new(),
        items: lines,
        cursor: (!entries.is_empty()).then_some(selected_row),
        style: Style::default().fg(palette.fg),
    }
    .render(frame, area);
}

fn render_palette(
    rows: (&[&'static stikk_core::Action], &str),
    cursor: usize,
    readiness: stikk_model::Readiness,
    ref_focused: bool,
    palette: &Palette,
    frame: &mut Frame,
    area: Rect,
) {
    let (hits, filter) = rows;
    // **The program's own list** (review C3), so a front end that is given entries of its own
    // and one that is given none both draw exactly what the program will act on.
    // The filter box is chrome the list is read *through* — it stays put while the list scrolls under
    // it, which is why it is the `ListPanel`'s header rather than its first row.
    let mut header = Body::new();
    header.spans(
        "    ",
        vec![
            Span::styled("  › ", Style::default().fg(palette.accent)),
            Span::styled(
                if filter.is_empty() {
                    "type to filter…"
                } else {
                    filter
                },
                Style::default().fg(if filter.is_empty() {
                    palette.dim
                } else {
                    palette.fg
                }),
            ),
        ],
    );
    header.row(Line::from(Span::styled(
        "  ─────────",
        Style::default().fg(palette.dim),
    )));
    let mut lines: Vec<Body> = Vec::new();
    if hits.is_empty() {
        let mut row = Body::new();
        row.prose(Style::default().fg(palette.dim), "  ", "no matching action");
        lines.push(row);
    }
    for (i, cmd) in hits.iter().enumerate() {
        let selected = i == cursor;
        let reason = cmd.unavailable_reason(readiness, ref_focused);
        let disabled = reason.is_some();
        let name_style = match (selected, disabled) {
            (_, true) => Style::default().fg(palette.dim),
            (true, false) => crate::theme::selected(palette),
            (false, false) => Style::default().fg(palette.fg),
        };
        let marker = crate::theme::marker(selected);
        let mut spans = vec![
            Span::styled(marker, Style::default().fg(palette.accent)),
            Span::styled(format!("{:<28}", cmd.name), name_style),
            // **A key only where the catalog binds one** (RFC 061 decision 1): the phantom `g o`
            // the palette used to print is gone, because a key now exists only here.
            Span::styled(
                cmd.key
                    .map(|key| format!("[{}]", key.label()))
                    .unwrap_or_default(),
                Style::default().fg(palette.dim),
            ),
        ];
        if let Some(reason) = reason {
            spans.push(Span::styled(
                format!("  — {reason}"),
                Style::default().fg(palette.warn),
            ));
        }
        // **Hard-split under the name column** (RFC 060 decision 2): the row's parts are columns, so
        // it cannot be wrapped as one string, and at 60 columns a disabled command's reason used to be
        // cut at the border.
        let mut row = Body::new();
        row.spans("    ", spans);
        if selected {
            row.select();
        }
        lines.push(row);
    }
    ListPanel {
        title: " Command palette ",
        // Widened from 64 (RFC 013 v1) to fit a disabled entry's name + binding + reason on one line
        // without truncating it (RFC 014 §6: "Commit worktree changes" is the first command whose
        // disabled reason is long enough to hit the old width) — `unmet_reason`'s text must actually be
        // readable, not merely present in the `Line`.
        width: 80,
        header,
        items: lines,
        cursor: (!hits.is_empty()).then_some(cursor),
        style: Style::default().fg(palette.fg),
    }
    .render(frame, area);
}

/// A small centred note for a pending overlay-bound request (RFC 010 §5) — the overlay counterpart to
/// `shell`'s `Focus::Loading` rendering for a pending screen.
///
/// **Does not use [`Panel`], and the reason is that it cannot overflow** (RFC 024 §2's requirement to
/// say so rather than leave it inferred): its content is one line of stikk's own text in a fixed
/// three-row box, with nothing that grows — `what` is a `&'static str` from a closed set of request
/// labels. There is no prose to lose and no affordance to anchor. The gate classifies it
/// `Coverage::CannotOverflow` for the same reason, in the same words.
fn render_loading(what: &str, palette: &Palette, frame: &mut Frame, area: Rect) {
    let lines = vec![Line::from(Span::styled(
        format!("  loading {what}…"),
        Style::default().fg(palette.dim),
    ))];
    let region = centered(40, 3, area);
    let block = Block::default()
        .borders(Borders::ALL)
        .title(crate::title::Title::of("Loading").render(region.width))
        .style(Style::default().fg(palette.fg));
    frame.render_widget(Clear, region);
    frame.render_widget(Paragraph::new(lines).block(block), region);
}

/// The Background Operations listing (TU-01; RFC 010): running and finished requests this session,
/// newest-first. A listing only — no cancel action this increment (RFC 010 decision 6).
fn render_operations(operations: &[Operation], palette: &Palette, frame: &mut Frame, area: Rect) {
    let lines: Vec<Body> = if operations.is_empty() {
        vec![{
            let mut row = Body::new();
            row.prose(
                Style::default().fg(palette.dim),
                "  ",
                "no background operations this session",
            );
            row
        }]
    } else {
        operations
            .iter()
            .rev()
            .map(|op| {
                let finished = match op.status {
                    OperationStatus::Running => None,
                    OperationStatus::Finished { ok } => Some(ok),
                };
                let (status, style) = match stikk_core::OperationWord::of(finished) {
                    // **What an operation is doing is core's claim** (RFC 070 Handoff D §3.3);
                    // these are the terminal's words and colours for it. No `_` arm.
                    stikk_core::OperationWord::Running => {
                        ("running", Style::default().fg(palette.accent))
                    }
                    stikk_core::OperationWord::Done => ("done", Style::default().fg(palette.ok)),
                    stikk_core::OperationWord::Failed => {
                        ("failed", Style::default().fg(palette.warn))
                    }
                };
                let mut row = Body::new();
                row.spans(
                    "    ",
                    vec![
                        Span::styled(
                            format!("  {:<14}", op.label),
                            Style::default().fg(palette.fg),
                        ),
                        Span::styled(status, style),
                    ],
                );
                row
            })
            .collect()
    };
    // No cursor: this listing is a snapshot, not a chooser (RFC 010 decision 6 — no cancel action, so
    // nothing to select). It still windows and still says when it is showing only part of the list,
    // which is assertion 1 of the gate.
    ListPanel {
        title: " Background operations ",
        width: 56,
        header: Body::new(),
        items: lines,
        cursor: None,
        style: Style::default().fg(palette.fg),
    }
    .render(frame, area);
}

/// The session's refusal history (`LC-8`) — one row per record, newest first.
///
/// **Checked for `render_refusal`'s quote-bar defect and does not share it** (RFC 026 Handoff C §1,
/// which asked rather than assumed from the name). This renders the **first line only** of each
/// record, through `selectable`, with no quote bar and no wrapping: there is no continuation row for
/// a bar to be missing from. A long headline is truncated at the panel edge instead, which is what a
/// one-row-per-entry index is for — the full message, quoted and wrapped, is one `Enter` away in
/// [`render_refusal`].
fn render_refusals(
    records: &[RefusalRecord],
    cursor: usize,
    palette: &Palette,
    frame: &mut Frame,
    area: Rect,
) {
    let lines: Vec<Body> = if records.is_empty() {
        vec![{
            let mut row = Body::new();
            row.prose(
                Style::default().fg(palette.dim),
                "  ",
                "no refusals this session",
            );
            row
        }]
    } else {
        records
            .iter()
            .enumerate()
            .map(|(i, record)| {
                let head = record.verbatim.lines().next().unwrap_or("");
                let mut row = Body::new();
                row.selectable(palette, i == cursor, inert(head));
                row
            })
            .collect()
    };
    ListPanel {
        title: " Recent refusals ",
        width: 72,
        header: Body::new(),
        items: lines,
        cursor: (!records.is_empty()).then_some(cursor),
        style: Style::default().fg(palette.fg),
    }
    .render(frame, area);
}
/// **The terminal's word for a count** (RFC 079 Handoff C §0.5).
///
/// **The number decides the word**, so a seal with one queued patch says *1 patch* and not
/// *"1 patches"*, and a commit with one paired rename says *1 rename*. Six of the eight kinds are
/// participles that read the same at any number — which is how `switch_preview` avoided
/// *"1 files deleted"* by choosing `written` and `deleted` in the first place.
///
/// **No `_` arm**, and no catch-all on the kind: a count core starts handing out is a compile
/// error here until someone writes its word. The window's own words are held to these by rule 11,
/// read out of this source.
fn count_word(kind: CountKind, count: u64) -> &'static str {
    let one = count == 1;
    match kind {
        CountKind::Patches if one => "patch",
        CountKind::Patches => "patches",
        CountKind::Written => "written",
        CountKind::Deleted => "deleted",
    }
}

/// **One recorded change, in stikk's own word for what the commit does to that path** (RFC 082
/// decision 1).
///
/// **No `_` arm**, as `count_word` has none: a case added to [`RecordedChange`] is a compile error
/// here until someone words it. The window's words are held to these by its own rule.
fn record_row(change: &RecordedChange) -> String {
    match change {
        // **One space, not a column.** These rows are prose rows, which wrap -- and wrapping
        // collapses runs of spaces, so padding here would survive in some rows and vanish in
        // others. The window words the same row as `{operation} {path}`, and this matches it.
        RecordedChange::New(path) => format!("new {}", inert(path)),
        RecordedChange::Changed(path) => format!("changed {}", inert(path)),
        RecordedChange::Deleted(path) => format!("deleted {}", inert(path)),
        // **The arrow a reader can follow**, and both paths inert: prikk records one operation
        // here, and the card says so in one row.
        //
        // **What the rename also does is on this row** (decision 2; review §2.2), in RFC 034
        // §4's words without its *"declared rename a → b:"* prefix -- the row already names both
        // paths. `Nothing` adds nothing: silence is the true statement where prikk said
        // *unchanged* and where prikk said nothing at all.
        RecordedChange::Renamed { from, to, also } => {
            let moved = format!("renamed {} → {}", inert(from), inert(to));
            match also {
                RenameAlso::Nothing => moved,
                RenameAlso::Content => format!("{moved} — its content changed too"),
                RenameAlso::Mode => format!("{moved} — its mode changed too"),
                RenameAlso::ContentAndMode => {
                    format!("{moved} — its content and mode changed too")
                }
            }
        }
    }
}

/// **The commit's own list** (RFC 082 decisions 1, 3 and 5): the total in the label, every row
/// drawn, and the two other lists under labels of their own.
///
/// **Nothing here is clipped** (decision 5). The card scrolls and the reading gate holds Confirm
/// until the last row has been on screen, which is what makes drawing the whole list safe: a list
/// cut short on this card would be the defect the RFC exists to fix, in a new form.
fn records_rows(lines: &mut Body, palette: &Palette, records: &RecordedChanges) {
    if !records.changes.is_empty() {
        let total = records.changes.len();
        // The plural is this front end's, from the number, as `count_word` does for a count.
        let label = if total == 1 {
            "Records 1 change:".to_string()
        } else {
            format!("Records {total} changes:")
        };
        lines.prose(Style::default().fg(palette.fg), "  ", label);
        for change in &records.changes {
            lines.prose(Style::default().fg(palette.fg), "    ", record_row(change));
        }
        lines.blank();
    }
    // **Apart, each under its own label** (decision 3; RFC 050 review v1 C1): a fact of another
    // kind never sits among the rows above. Empty for almost every commit.
    // **What prikk left out of the report altogether** (RFC 086 decision 8): not a change the
    // commit records, and not a path it declines to record either -- prikk never looked at it.
    // **The words are core's, read from the constant**, not copied: a card holding its own copy
    // would keep saying the old heading the day core's changed, and the golden frames would not
    // notice, because they hold whatever this card drew. The colon is this card's, as its two
    // siblings' are.
    let left_out_label = format!("{}:", stikk_core::LEFT_OUT_BY_PRIKK);
    for (label, paths) in [
        ("Not recorded:", &records.not_recorded),
        (
            "stikk hasn't measured what a commit records for these:",
            &records.unmeasured,
        ),
        (left_out_label.as_str(), &records.left_out),
    ] {
        if paths.is_empty() {
            continue;
        }
        lines.prose(Style::default().fg(palette.warn), "  ", label);
        for path in paths {
            let detail = if path.detail.is_empty() {
                String::new()
            } else {
                format!(" — {}", inert(&path.detail))
            };
            lines.prose(
                Style::default().fg(palette.warn),
                "    ",
                format!("{} {}{detail}", inert(&path.kind), inert(&path.path)),
            );
        }
        lines.blank();
    }
}

/// The `TU-09` confirmation overlay (RFC 013 §6): restates `summary` from the preview — never a fresh
/// read (RFC 013 §3) — and shows the evidence shape `tier` requires. `typed` is the user's in-progress
/// input for a tier-3-typed exact match (unused otherwise); `error` is an inline message from a
/// declined confirmation attempt (`StikkError::Declined`), shown in place rather than as a separate
/// popup (RFC 013 §4 — the user is still mid-confirmation, not facing a new failure).
///
/// `target_ids`, `target_name`, and the user's own `typed` input are rendered through [`inert`]
/// (`C-T2a`/`C-T4e`): the first two are prikk-authoritative and a hostile repository must not be able
/// to forge chrome through them; `typed` is defensive against a pasted control character. `operation`
/// and `consequence` are stikk's own words and need no such treatment.
// One more than the lint allows, and the one is RFC 060's `scroll`: this card is the reason the
// reading latch exists, and threading it through a struct would hide what the extra argument is.
#[allow(clippy::too_many_arguments)]
fn render_confirmation(
    summary: &ConfirmationSummary,
    tier: Tier,
    typed: &str,
    error: Option<&str>,
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    // **The width the panel will draw at** (RFC 060 decision 2) — needed here only for the lists
    // below, which choose what to show from how many rows it takes.
    let text_width = panel_text_width(CONFIRM_WIDTH, area);
    let mut lines = Body::new();
    lines.prose(
        crate::theme::heading(palette.fg),
        "  ",
        summary.operation.clone(),
    );
    lines.blank();

    // **stikk's own words, under the heading and above the targets** (RFC 058 decision 5): what
    // this operation is, for a card that must say that before it names what it acts on. stikk's
    // own, so no `inert` -- the same treatment `consequence` gets at the other end of the card.
    if let Some(preamble) = &summary.preamble {
        lines.prose(Style::default().fg(palette.fg), "  ", preamble.clone());
        lines.blank();
    }

    if !summary.target_ids.is_empty()
        || summary.branch_notice.is_some()
        || summary.history_notice.is_some()
    {
        if !summary.target_ids.is_empty() {
            lines.row(Line::from(Span::styled(
                "  Targets:",
                Style::default().fg(palette.dim),
            )));
        }
        // **The role is chrome, the id is repository text** (RFC 047 review v1 C1): the label is
        // written in `stikk-core` and drawn as itself, the value goes through `identifier` like
        // every other repository string. They are two spans so the escape cannot reach the one
        // and skip the other. The column is computed from the labels actually present, so a
        // longer word later still lines up.
        let role_width = summary
            .target_ids
            .iter()
            .filter_map(|target| target.role)
            .map(|role| role.chars().count())
            .max();
        for target in &summary.target_ids {
            // **A value too wide for the row is split, never clipped** (RFC 056 Handoff B §2).
            // The **escaped** text is what is split, so an escape is never cut in half, and the
            // continuation rows sit under the value's own column rather than under the label.
            let gutter = match role_width {
                Some(width) => 4 + width + 2,
                None => 4,
            };
            let hang = " ".repeat(gutter);
            // The label opens the row and the id hangs under its own column, split evenly where it
            // cannot fit (RFC 060 decision 4) — the panel does the splitting, at the width it draws.
            let opening = match (role_width, target.role) {
                (Some(width), Some(role)) => format!("    {role:<width$}  "),
                // A labelled list with an unlabelled row keeps the column, so the ids still line
                // up under each other rather than one of them stepping left.
                (Some(width), None) => format!("    {:width$}  ", ""),
                (None, _) => "    ".to_string(),
            };
            lines.hanging_value(
                Style::default().fg(palette.dim),
                Style::default().fg(palette.accent),
                &opening,
                &hang,
                identifier(&target.id),
            );
        }
        // Safeguard 3 (RFC 029 Handoff B §5): directly under the targets and in warn, because it is about
        // where the change goes — above the counts and `C-S2`'s line. The words carry it in a monochrome
        // terminal (`NFR-A03`); the colour only adds. Inert, since it names refs and may carry prikk's
        // own text (`C-T2a`).
        if let Some(notice) = &summary.branch_notice {
            lines.prose(Style::default().fg(palette.warn), "    ", inert(notice));
        }
        // RFC 032 decision 5, A2: beside the branch notice, in warn — also about where the change goes.
        if let Some(notice) = &summary.history_notice {
            lines.prose(Style::default().fg(palette.warn), "    ", inert(notice));
        }
        lines.blank();
    }

    // **Labelled asides, outside Targets** (RFC 050 review v1 C1). A row under `Targets:` reads
    // as something the operation acts on; these are facts about something it does not touch, so
    // each carries its own label and sits in its own block. The label is stikk's chrome and the
    // name is repository text, drawn as two spans so the escape cannot reach one and skip the
    // other -- the rule the target rows follow.
    for aside in &summary.asides {
        let mut heading = vec![Span::styled(
            format!("  {} ", aside.before),
            Style::default().fg(palette.dim),
        )];
        if !aside.name.is_empty() {
            heading.push(Span::styled(
                identifier(&aside.name),
                Style::default().fg(palette.accent),
            ));
            heading.push(Span::raw(" "));
        }
        heading.push(Span::styled(
            aside.after.to_string(),
            Style::default().fg(palette.dim),
        ));
        lines.spans("    ", heading);
        for sentence in &aside.body {
            lines.prose(Style::default().fg(palette.fg), "    ", inert(sentence));
        }
        lines.blank();
    }

    if !summary.counts.is_empty() {
        let counts_line = summary
            .counts
            .iter()
            .map(|(kind, count)| format!("{count} {}", count_word(*kind, *count)))
            .collect::<Vec<_>>()
            .join(", ");
        lines.prose(Style::default().fg(palette.fg), "  ", counts_line);
        lines.blank();
    }
    // RFC 028 decision 4: what the seal freezes goes directly under the counts line. It is spliced in last,
    // once everything it must never displace has been laid out (Handoff B §4).
    let frozen_at = if summary.counts.is_empty() {
        lines.len()
    } else {
        lines.len() - 1
    };

    // **RFC 082: what the commit records, where the counts used to be.** `None` for every other
    // operation, so nothing above or below this moves for them.
    if let Some(records) = &summary.records {
        records_rows(&mut lines, palette, records);
    }
    // **RFC 034 §3 and §4, out from under the counts** (RFC 082): these say what prikk will do
    // with a declaration it will not author as a rename, and what else a rename carries. They
    // used to be drawn inside the `counts` block, which a commit no longer fills -- so a card
    // that needs them most would have drawn none of them. In warn, and prose rows like the rest,
    // so they never displace the consequence or the footer.
    if !summary.declaration_notices.is_empty() {
        for notice in &summary.declaration_notices {
            lines.prose(Style::default().fg(palette.warn), "  ", inert(notice));
        }
        lines.blank();
    }

    // **An operation that consumes no capability says so** (RFC 045 §3c). A branch switch signs
    // nothing, and prikk needs no key for it — an absent row would read as an omission, and a
    // `Consumes:` row naming a capability would state a requirement stikk invented.
    lines.prose(
        Style::default().fg(palette.dim),
        "  ",
        match summary.capability {
            Some(capability) => format!("Consumes: {}", capability_label(capability)),
            None => "Consumes: no signing key".to_string(),
        },
    );
    // `FL-05` step 5, unmet since before 0.4.0: the confirmation must name **which key** will sign,
    // not only which capability is consumed. `FL-06` asks the same of seal, as amended by RFC 023
    // Handoff B — RFC 016 decision 3 removed a typed key-id *act*, not the information.
    //
    // Absent renders as nothing at all. There is no placeholder line, because an operation cannot
    // reach a confirmation without the readiness this id accompanies (`capability_gate` refuses on
    // `NotReady` first), so any text here would be stikk inventing a fact.
    if let Some(id) = &summary.signing_key_id {
        // An **identifier** (RFC 036 decision 3), like every other id: it is a label a user or a
        // repository's conventions chose, and two different key ids must never look alike in the one
        // place that names which key will sign. It hangs under the label where it does not fit.
        lines.hanging_value(
            Style::default().fg(palette.dim),
            Style::default().fg(palette.accent),
            "  Signing key id: ",
            "    ",
            identifier(id),
        );
        // **The id alone is not a statement** (RFC 026 §5). Naming it plainly claims a binding, and on
        // a fresh repository there is none yet — which is the first commit every new user makes.
        if let Some(sentence) = claim_sentence(summary.signing_key_claim) {
            lines.prose(Style::default().fg(palette.dim), "    ", sentence);
        }
        // `C-S2`. **Above the consequence and in warn**, because it is not a note about the key — it
        // is a statement that this signature would be worthless, and it must not read as one more
        // detail in a list the user is scanning past.
        if summary.signing_key_is_published_example {
            lines.prose(
                Style::default().fg(palette.warn),
                "    ",
                "This key is published in prikk's own documentation as an example. It is public, so \
                 anyone can forge this signature — generate your own key before signing anything you \
                 intend to be trusted.",
            );
        }
    }
    lines.blank();

    // **Cautions about what confirming will produce** (RFC 053 decision 5), above the
    // consequence and in warn. Unconditional, unlike `declaration_notices`, which is drawn only
    // inside the counts block: a card with no counts carried those and showed nothing.
    if !summary.notices.is_empty() {
        for notice in &summary.notices {
            lines.prose(Style::default().fg(palette.warn), "  ", notice.clone());
        }
        lines.blank();
    }

    // The consequence — stikk's own words. The operation's own plan/content (prikk's verbatim text,
    // for Class A previews — RFC 013 F1) lives in the preview view itself, never restated here
    // (RFC 013 Q1: the confirmation restates the fixed summary, not the preview).
    //
    // **Wrapped here, in stikk** (RFC 024 §2). This is the line that made seal's confirmation ship for
    // three releases without its confirm affordance: seal's `Unknown` maintainer consequence
    // is one *logical* line that draws as four rows, the old `lines.len() + 4` headroom was spent on
    // it, and the footer fell outside the box at every terminal height. Wrapping it makes the count a
    // fact — and the footer is in `actions` below, so even a future mis-measurement costs prose.
    lines.prose(
        Style::default().fg(palette.fg),
        "  ",
        summary.consequence.clone(),
    );
    // The message the write will carry -- a tag's (RFC 044 decision 6) or a commit's (RFC 082
    // decision 6) -- restated under the consequence that said what the write does. **Inert and on
    // its own rows**, because unlike everything else on this card it is text the user wrote, and
    // it is about to become repository content.
    if let Some(message) = &summary.message_note {
        lines.blank();
        lines.row(Line::from(Span::styled(
            "  Message:",
            Style::default().fg(palette.dim),
        )));
        lines.prose(Style::default().fg(palette.fg), "    ", inert(message));
    }
    lines.blank();

    // The affordances, anchored: whatever runs out of room is prose, never the thing the user must
    // press (RFC 016 C2's rule, now held structurally for this overlay too).
    let mut actions = Body::new();
    match tier {
        Tier::One => {} // never reaches this overlay in practice — tier 1 has no confirmation
        Tier::Two | Tier::Three => {
            actions.confirm_line(
                Line::from(Span::styled(
                    "  Enter to confirm · Esc to cancel",
                    Style::default().fg(palette.accent),
                )),
                Line::from(Span::styled(
                    stikk_core::READ_TO_THE_END_TO_CONFIRM,
                    Style::default().fg(palette.dim),
                )),
            );
        }
        Tier::ThreeTyped => {
            // **The id the reader must type back is never cut off** (RFC 056 Handoff B §2).
            // Where the prompt fits, it is the one it has always been; where it does not, the
            // sentence and the id separate, so the id can be split evenly beneath it.
            let target = identifier(summary.target_name.as_deref().unwrap_or(""));
            let inline = format!("  Type \"{target}\" to confirm:");
            if inline.chars().count() <= text_width {
                actions.row(Line::from(Span::styled(
                    inline,
                    Style::default().fg(palette.dim),
                )));
            } else {
                actions.row(Line::from(Span::styled(
                    "  Type this to confirm:",
                    Style::default().fg(palette.dim),
                )));
                actions.verbatim(Style::default().fg(palette.accent), "    ", target);
            }
            // **The echo is split too**, its continuation rows under the first typed
            // character, so a reader can see the whole of what they have typed so far.
            actions.hanging(
                Style::default().fg(palette.accent),
                Style::default().fg(palette.fg),
                "  \u{203a} ",
                "    ",
                inert(typed),
            );
            // **Typing is accepted; confirming is not, until the card has been read** (RFC 060
            // decision 3). This tier's affordance is the typed prompt above, which keeps its place;
            // the row that changes is this one, which says what is missing while it is missing and
            // is blank once it is not — so the card's height does not jump as the latch flips.
            actions.confirm_line(
                Line::from(""),
                Line::from(Span::styled(
                    stikk_core::READ_TO_THE_END_TO_CONFIRM,
                    Style::default().fg(palette.dim),
                )),
            );
        }
    }

    // An inline error belongs with the affordances, not above them: it is the reason the user is being
    // asked again, and it is useless if it is the row that falls off.
    //
    // **Under its own word** (RFC 079 Handoff C review, finding 3), and the same word the window
    // draws: `warn` alone is the class the card's own cautions about the operation are in, and on
    // the adoption's card two of those sit a few rows above this one.
    if let Some(error) = error {
        actions.hanging(
            Style::default().fg(palette.warn),
            Style::default().fg(palette.warn),
            "  declined  ",
            "            ",
            error,
        );
    }

    // **The list is the one part of this card that gives up height** (RFC 028 Handoff B §4). Exact, not
    // estimated: `Panel` draws `area.height − 2 − actions` prose rows when the card does not fit, and every
    // line above is already wrapped, so what remains for the list is a count. The consequence, its
    // trust-refusal warning and the affordances are laid out first and never displaced.
    if let Some(freezes) = &summary.freezes {
        let prose_rows = usize::from(area.height.saturating_sub(2))
            .saturating_sub(actions.count_rows(text_width));
        let available = prose_rows.saturating_sub(lines.count_rows(text_width));
        // **RFC 090 decision 3, above the list and laid out before it.** What prikk doubts is not
        // part of the inventory that may give up height: the list yields to it, exactly as it
        // yields to the consequence and the affordances.
        let mut list = match &summary.unsound {
            Some(unsound) => unsound_lines(unsound, text_width, palette),
            None => Vec::new(),
        };
        let available = available.saturating_sub(list.len());
        list.extend(frozen_lines(freezes, available, text_width, palette));
        lines.splice(frozen_at, list);
    }
    // RFC 045 §3c: a switch's file plan gives up height the same way, in the same place, for the
    // same reason — and **never silently**: what it gives up, it says.
    if let Some(plan) = &summary.materializes {
        let prose_rows = usize::from(area.height.saturating_sub(2))
            .saturating_sub(actions.count_rows(text_width));
        let available = prose_rows.saturating_sub(lines.count_rows(text_width));
        let list = plan_lines(plan, available, text_width, palette);
        lines.splice(frozen_at, list);
    }
    // RFC 058 decision 5: an undo's plan, in the same place as a switch's -- but **never
    // clipped** (§4.3). It is the whole content of this card: a path dropped from it is a file the
    // reader would not know was going back, and unlike a switch's counts there is no number above
    // it to fall back on. A card too short for it scrolls nothing, so the plan is drawn whole and
    // the card's own height is what gives.
    if let Some(plan) = &summary.undo_plan {
        let list = undo_plan_lines(plan, text_width, palette);
        lines.splice(frozen_at, list);
    }
    // RFC 047 decision 6: prikk's merge plan gives up height in the same place, by the same
    // rule, and says what it gave up.
    if let Some(plan) = &summary.merge_plan {
        let prose_rows = usize::from(area.height.saturating_sub(2))
            .saturating_sub(actions.count_rows(text_width));
        let available = prose_rows.saturating_sub(lines.count_rows(text_width));
        let list = merge_plan_lines(plan, available, text_width, palette);
        lines.splice(frozen_at, list);
    }

    Panel {
        title: " Confirm ",
        width: CONFIRM_WIDTH,
        prose: lines,
        actions,
        style: Style::default().fg(palette.warn),
        scroll,
        // **The card that offers a confirmation** — so the one that offers none when its pinned part
        // cannot fit above a row of text (RFC 060 decision 3).
        confirms: true,
        dim: Style::default().fg(palette.dim),
    }
    .render(frame, area);
}

/// The rows an undo's plan draws: one per path, its verb in stikk's words and the path inert
/// (`C-T2a`), with a rename naming both of its paths (RFC 058 decision 5).
///
/// **Every row, always.** [`plan_lines`] gives up height because a switch's card still says
/// *written n, deleted n* above it; this list is the card's content, and a reader who cannot see a
/// path cannot know that file is going back.
///
/// **The verbs are padded to one column**, so the paths line up under each other -- the width is
/// computed from the verbs actually present, as the target rows' labels are, so the longest verb
/// still fits beside its path.
fn undo_plan_lines(
    plan: &stikk_core::UndoPlan,
    text_width: usize,
    palette: &Palette,
) -> Vec<Line<'static>> {
    let width = plan
        .steps
        .iter()
        .map(|step| step.verb().chars().count())
        .max()
        .unwrap_or(0);
    let mut out = Vec::new();
    for step in &plan.steps {
        let verb = step.verb();
        let style = if matches!(step.action, stikk_core::UndoAction::Remove) {
            Style::default().fg(palette.warn)
        } else {
            Style::default().fg(palette.fg)
        };
        let head = format!("    {verb:<width$}  ");
        // A rename names where it goes as well as what moves, in that order: the path the block
        // has, then the name the parent holds it under.
        let text = match &step.action {
            stikk_core::UndoAction::RenameBack { earlier } => {
                format!("{} \u{2192} {}", inert(&step.path), inert(earlier))
            }
            _ => inert(&step.path),
        };
        let mut rows =
            crate::text::wrap_verbatim(&text, text_width, &" ".repeat(head.chars().count()))
                .into_iter();
        let first = rows
            .next()
            .unwrap_or_default()
            .get(head.len()..)
            .unwrap_or_default()
            .to_string();
        out.push(Line::from(vec![
            Span::styled(head, Style::default().fg(palette.dim)),
            Span::styled(first, style),
        ]));
        for row in rows {
            out.push(Line::from(Span::styled(row, style)));
        }
    }
    if !out.is_empty() {
        out.push(Line::from(""));
    }
    out
}

/// The rows naming the files a switch will write and delete, fitted to `available` rows
/// (RFC 045 §3c) — [`frozen_lines`]'s shape, for the same reason and with the same rule.
///
/// - **Every row fits:** every row.
/// - **Otherwise:** as many rows as fit with room kept for the remainder line, then that line —
///   its count exactly the rows not shown, in [`stikk_core::unshown_paths_line`]'s words.
/// - **Not even one row and the remainder fit:** the remainder line alone.
///
/// **The mark is stikk's and the path is prikk's.** The mark is a fixed word this module styles;
/// the path is repository text and is rendered inert (`C-T2a`), wrapped by cells so a path in a
/// wide script cannot draw past the card while counting as one row.
fn plan_lines(
    plan: &stikk_core::FilePlan,
    available: usize,
    text_width: usize,
    palette: &Palette,
) -> Vec<Line<'static>> {
    let rows = plan.rows();
    if rows.is_empty() {
        return Vec::new();
    }
    let drawn = |(kind, path): &(stikk_core::PlanKind, &str)| -> Vec<Line<'static>> {
        // **Core says which half the row is in** (RFC 079 decision 3); this was a comparison with
        // the word `"deleted"`, which would have gone quiet the day the word changed. No `_` arm.
        let style = match kind {
            stikk_core::PlanKind::Written => Style::default().fg(palette.fg),
            stikk_core::PlanKind::Deleted => Style::default().fg(palette.warn),
        };
        let mark = kind.mark();
        let head = format!("    {mark}  ");
        let text = inert(path);
        if Span::raw(text.as_str()).width() + Span::raw(head.as_str()).width() <= text_width {
            return vec![Line::from(vec![
                Span::styled(head, Style::default().fg(palette.dim)),
                Span::styled(text, style),
            ])];
        }
        // Too wide beside its mark: the mark takes its own row so the path keeps the full width.
        let mut out = vec![Line::from(Span::styled(
            format!("    {mark}"),
            Style::default().fg(palette.dim),
        ))];
        for row in wrap_cells(&text, text_width, "      ") {
            out.push(Line::from(Span::styled(row, style)));
        }
        out
    };
    let remainder = |unshown: usize| -> Vec<Line<'static>> {
        wrap_indented(
            &stikk_core::unshown_paths_line(unshown, rows.len()),
            text_width,
            "    ",
        )
        .into_iter()
        .map(|row| Line::from(Span::styled(row, Style::default().fg(palette.dim))))
        .collect()
    };
    let every: Vec<Vec<Line<'static>>> = rows.iter().map(drawn).collect();
    if every.iter().map(Vec::len).sum::<usize>() <= available {
        return every.into_iter().flatten().collect();
    }
    // Room is kept for the remainder line **first**: a list that silently stops is the defect
    // this whole shape exists to prevent.
    let foot = remainder(rows.len());
    let room = available.saturating_sub(foot.len());
    let mut out: Vec<Line<'static>> = Vec::new();
    let mut shown = 0usize;
    for row in &every {
        if out.len() + row.len() > room {
            break;
        }
        out.extend(row.clone());
        shown += 1;
    }
    out.extend(remainder(rows.len() - shown));
    out
}

/// prikk's merge plan under the confirmation card, fitted to `available` rows **whole lines
/// first** (RFC 047 decision 6), in [`plan_lines`]'s shape and for the same reason.
///
/// A plan line is `label: value`, and prikk's indented report rows are part of its layout, so a
/// line wraps hard rather than reflowing and is kept or dropped **entire**. Room for the
/// remainder line is kept first: a plan that silently stops is the defect this shape exists to
/// prevent, and a confirmation showing half a plan is worse than one showing none and saying so.
fn merge_plan_lines(
    plan: &[String],
    available: usize,
    text_width: usize,
    palette: &Palette,
) -> Vec<Line<'static>> {
    if plan.is_empty() {
        return Vec::new();
    }
    let drawn = |line: &String| -> Vec<Line<'static>> {
        if line.trim().is_empty() {
            return vec![Line::from("")];
        }
        crate::text::wrap_verbatim(&inert(line), text_width, "    ")
            .into_iter()
            .map(|row| Line::from(Span::styled(row, Style::default().fg(palette.fg))))
            .collect()
    };
    let remainder = |unshown: usize| -> Vec<Line<'static>> {
        wrap_indented(
            &stikk_core::unshown_plan_lines_line(unshown, plan.len()),
            text_width,
            "    ",
        )
        .into_iter()
        .map(|row| Line::from(Span::styled(row, Style::default().fg(palette.dim))))
        .collect()
    };
    let every: Vec<Vec<Line<'static>>> = plan.iter().map(drawn).collect();
    if every.iter().map(Vec::len).sum::<usize>() <= available {
        return every.into_iter().flatten().collect();
    }
    let foot = remainder(plan.len());
    let room = available.saturating_sub(foot.len());
    let mut out: Vec<Line<'static>> = Vec::new();
    let mut shown = 0usize;
    for row in &every {
        if out.len() + row.len() > room {
            break;
        }
        out.extend(row.clone());
        shown += 1;
    }
    out.extend(remainder(plan.len() - shown));
    out
}

/// The rows naming what a seal freezes, fitted to `available` rows (RFC 028 Handoff B §4), in core's words.
///
/// - **Every row fits:** every row, then the foot if any.
/// - **Otherwise:** as many rows as fit with room kept for the remainder line, then that line — its count
///   exactly the rows not shown — then the foot, **kept whole before any patch row is given up**, since it
///   says what the rows cannot.
/// - **Not even one row and the remainder fit:** the remainder line alone (`and {n} more — …`), with the foot
///   only if both fit.
/// - **Unlisted** (below prikk 0.39): one line, which never yields.
///
/// Every row is repository text, so every one is inert (`C-T2a`), and wrapped here so the count is exact.
/// **What prikk does not call sound, above the frozen list** (RFC 090 decision 3).
///
/// stikk's heading in `warn` -- it is a caution about what is being frozen, not one more detail --
/// then, per patch, its row, prikk's own word under this front end's label for whose word it is
/// (`ER-02`: the same label the Changes view's band uses), and stikk's sentence under that.
///
/// **Every line is counted as drawn**, like the frozen list's, so the height the list gives up is
/// still exact: this block is laid out first and the list yields to it.
fn unsound_lines(
    unsound: &stikk_core::UnsoundPatches,
    text_width: usize,
    palette: &Palette,
) -> Vec<Line<'static>> {
    let wrap = |text: &str, indent: &str| {
        let text = inert(text);
        if Span::raw(text.as_str()).width() + indent.len() <= text_width {
            vec![format!("{indent}{text}")]
        } else {
            wrap_cells(&text, text_width, indent)
        }
    };
    let styled = |rows: Vec<String>, style: Style| -> Vec<Line<'static>> {
        rows.into_iter()
            .map(|row| Line::from(Span::styled(row, style)))
            .collect()
    };
    let mut out = styled(
        wrap(&unsound.heading, "  "),
        Style::default().fg(palette.warn),
    );
    for patch in &unsound.rows {
        out.extend(styled(
            wrap(&patch.row, "    "),
            Style::default().fg(palette.fg),
        ));
        if let Some(word) = &patch.word {
            out.extend(styled(
                wrap(&format!("prikk reported: {word}"), "      "),
                Style::default().fg(palette.dim),
            ));
        }
        out.extend(styled(
            wrap(&patch.says, "      "),
            Style::default().fg(palette.dim),
        ));
    }
    out.push(Line::raw(""));
    out
}

fn frozen_lines(
    freezes: &stikk_core::FrozenPatches,
    available: usize,
    text_width: usize,
    palette: &Palette,
) -> Vec<Line<'static>> {
    // A row that fits is drawn exactly as core wrote it: wrapping joins words with single spaces, which
    // would turn core's `{short id}  {message}` into one space. Only a row too wide for the card is wrapped
    // — and either way the rows are counted as drawn, so the fit stays exact. **Widths are cells** (review
    // v1 §2.2): a message in a wide script is two cells a character, and counting characters would call a
    // row fitting that draws past the card, so the rows drawn would stop matching the rows counted.
    let wrap = |text: &str| {
        let text = inert(text);
        if Span::raw(text.as_str()).width() + 4 <= text_width {
            vec![format!("    {text}")]
        } else {
            wrap_cells(&text, text_width, "    ")
        }
    };
    let styled = |rows: Vec<String>, style: Style| -> Vec<Line<'static>> {
        rows.into_iter()
            .map(|row| Line::from(Span::styled(row, style)))
            .collect()
    };
    let (rows, foot) = match freezes {
        stikk_core::FrozenPatches::Unlisted(line) => {
            return styled(wrap(line), Style::default().fg(palette.dim));
        }
        stikk_core::FrozenPatches::Listed { rows, foot } => (rows, foot),
    };
    let wrapped: Vec<Vec<String>> = rows.iter().map(|row| wrap(row)).collect();
    let foot_rows = foot.as_deref().map(wrap).unwrap_or_default();
    let every_row: usize = wrapped.iter().map(Vec::len).sum();

    let mut out = Vec::new();
    if every_row + foot_rows.len() <= available {
        for row in wrapped {
            out.extend(styled(row, Style::default().fg(palette.fg)));
        }
        out.extend(styled(foot_rows, Style::default().fg(palette.dim)));
        return out;
    }

    let total = rows.len();
    let remainder = |unshown: usize| wrap(&stikk_core::unshown_patches_line(unshown, total));
    let mut shown = 0;
    let mut used = 0;
    for row in &wrapped {
        let with_row = used + row.len();
        if with_row + remainder(total - shown - 1).len() + foot_rows.len() > available {
            break;
        }
        used = with_row;
        shown += 1;
    }
    for row in wrapped.into_iter().take(shown) {
        out.extend(styled(row, Style::default().fg(palette.fg)));
    }
    let remainder_rows = remainder(total - shown);
    let keep_foot = shown > 0 || remainder_rows.len() + foot_rows.len() <= available;
    out.extend(styled(remainder_rows, Style::default().fg(palette.dim)));
    if keep_foot {
        out.extend(styled(foot_rows, Style::default().fg(palette.dim)));
    }
    out
}

/// `text` wrapped to `width` terminal **cells**, every row prefixed with `indent` (RFC 028 B review v1 §2.2).
///
/// `wrap_indented` counts characters, which is exact for the Latin text and box characters most of stikk
/// renders, and wrong for a seal row whose message is in a wide script. Here words are kept whole where
/// they fit, a word wider than a line is split between characters, and a character wider than the whole
/// line still takes a row of its own rather than looping. Returns at least one row.
fn wrap_cells(text: &str, width: usize, indent: &str) -> Vec<String> {
    let cells = |s: &str| Span::raw(s).width();
    let available = width.saturating_sub(cells(indent)).max(1);
    let mut rows = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let mut word = word;
        while cells(word) > available {
            if !current.is_empty() {
                rows.push(format!("{indent}{current}"));
                current.clear();
            }
            let mut split_at = word.len();
            let mut head_cells = 0;
            for (index, ch) in word.char_indices() {
                let ch_cells = Span::raw(ch.encode_utf8(&mut [0; 4]).to_string()).width();
                if head_cells + ch_cells > available && index > 0 {
                    split_at = index;
                    break;
                }
                head_cells += ch_cells;
            }
            rows.push(format!("{indent}{}", &word[..split_at]));
            word = &word[split_at..];
        }
        if word.is_empty() {
            continue;
        }
        let joined = if current.is_empty() {
            cells(word)
        } else {
            cells(&current) + 1 + cells(word)
        };
        if joined > available && !current.is_empty() {
            rows.push(format!("{indent}{current}"));
            current.clear();
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() || rows.is_empty() {
        rows.push(format!("{indent}{current}"));
    }
    rows
}

/// `FL-05` step 2: the commit message prompt, required non-empty (`UD-01`) — its own step, before any
/// confirmation exists to restate (RFC 014 §3). `reff` is shown so the prompt names what it targets.
fn render_commit_message(
    reff: &str,
    typed: &str,
    messages_persist: bool,
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    // `UD-01` retired at prikk 0.32 (RFC 015 F2): stikk supports prikk on both sides of that boundary,
    // so neither a blanket "not persisted" nor a blanket "persisted" claim is true — this session's own
    // handshake decides which sentence is honest here.
    //
    // **The claim is core's and the words are this front end's** (RFC 079 decision 3): the choice
    // between these two sentences says something different about prikk each way, so
    // `stikk_core::message_fate` names which is true and this match only words it. Every variant,
    // with no `_` arm, so a third fate fails to build here.
    let notice = match stikk_core::message_fate(messages_persist) {
        stikk_core::MessageFate::Stored => {
            "  A message is required — it is stored and will appear in `prikk log`."
        }
        stikk_core::MessageFate::Discarded => {
            "  A message is required — core does not yet persist it (it will not appear in `prikk log`)."
        }
    };
    // RFC 024 F2: the notice is one logical line that wraps to two rows at this width, which cost the
    // footer its place under `lines.len() + 2`. Wrapped here so the count is exact.
    let mut prose = Body::new();
    prose.prose(
        crate::theme::heading(palette.fg),
        "  ",
        format!("Commit to {}", identifier(reff)),
    );
    prose.blank();
    prose.prose(Style::default().fg(palette.dim), "  ", notice.trim_start());
    prose.blank();

    // The typed input and the footer are affordances, not prose: the prompt is the whole point of this
    // overlay, and a user who cannot see what they have typed cannot decide whether to press Enter.
    let mut actions = Body::new();
    actions.hanging(
        Style::default().fg(palette.accent),
        Style::default().fg(palette.fg),
        "  \u{203a} ",
        "    ",
        inert(typed),
    );
    actions.blank();
    actions.row(Line::from(Span::styled(
        "  Enter to continue · Esc to cancel",
        Style::default().fg(palette.accent),
    )));

    Panel {
        title: " Commit message ",
        width: CONFIRM_WIDTH,
        prose,
        actions,
        style: Style::default().fg(palette.fg),
        scroll,
        confirms: false,
        dim: Style::default().fg(palette.dim),
    }
    .render(frame, area);
}

/// `FL-05` step 4's tail: prikk's own commit result, verbatim (`C-T4a`/`C-T4c`) — the patch id and
/// counts prikk reported, every changed path, and every `note:` line, never summarised (`ER-02`).
fn render_commit_result(
    result: &stikk_prikk::CommitResult,
    next: Option<&str>,
    title: &'static str,
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    let mut lines = Body::new();
    lines.prose(
        crate::theme::heading(palette.fg),
        "  ",
        "recorded worktree patch in active WAL",
    );
    lines.blank();
    lines.labelled(
        Style::default().fg(palette.dim),
        Style::default().fg(palette.accent),
        "patch id: ",
        identifier(&result.patch_id),
    );
    lines.prose(
        Style::default().fg(palette.fg),
        "  ",
        format!(
            "operations {} · referenced blobs {} · text edits {}",
            result.operations, result.referenced_blobs, result.text_edits
        ),
    );
    if !result.changes.is_empty() {
        lines.blank();
        for change in &result.changes {
            // A repository path can be long; wrapped with a deeper hanging indent so a continued path
            // is visibly a continuation rather than a second entry.
            lines.prose(
                Style::default().fg(palette.fg),
                "    ",
                format!(
                    "{} {}",
                    identifier(&change.operation),
                    identifier(&change.path)
                ),
            );
        }
    }
    if !result.notes.is_empty() {
        lines.blank();
        for note in &result.notes {
            lines.prose(Style::default().fg(palette.dim), "  ", inert(note));
        }
    }
    // **stikk's own next step, when the commit was one half of something larger** (RFC 058
    // decision 5): an undo is a commit, and a commit is not history until it is sealed. stikk's
    // own words, so no `inert` -- and absent for an ordinary commit, whose own next step the
    // Orientation and the Queue already say.
    if let Some(next) = next {
        lines.blank();
        lines.prose(Style::default().fg(palette.accent), "  ", next);
    }
    lines.blank();
    Panel {
        title,
        width: SEAL_WIDTH,
        prose: lines,
        // The dismiss hint is the only affordance here; a result card the user cannot leave is the
        // worst thing this overlay could clip.
        actions: dismiss(palette),
        style: Style::default().fg(palette.fg),
        scroll,
        confirms: false,
        dim: Style::default().fg(palette.dim),
    }
    .render(frame, area);
}

/// RFC 058 decision 5's first step: the message the undo's commit will carry, prefilled.
///
/// **The prefill is prikk's text inside stikk's**, so the whole line goes through [`inert`] like
/// every other repository string that reaches a cell (`C-T2a`) -- the same treatment the commit
/// prompt gives what the user typed, for the same reason.
fn render_undo_message(
    block: &str,
    typed: &str,
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    let mut prose = Body::new();
    prose.row(Line::from(vec![
        Span::styled("  Undo block ", crate::theme::heading(palette.fg)),
        Span::styled(
            identifier(&stikk_core::block_short(block)),
            Style::default().fg(palette.accent),
        ),
    ]));
    prose.blank();
    prose.prose(
        Style::default().fg(palette.dim),
        "  ",
        "A message is required. The undo is an ordinary commit, and this is what `prikk log` will \
         show for it.",
    );
    prose.blank();

    // **The typed line is split, never clipped** (RFC 056 Handoff B §2's rule): the prefill is as
    // long as the block's own first message, which is repository text and can be any length.
    let mut actions = Body::new();
    actions.hanging(
        Style::default().fg(palette.accent),
        Style::default().fg(palette.fg),
        "  \u{203a} ",
        "    ",
        inert(typed),
    );
    actions.blank();
    actions.row(Line::from(Span::styled(
        "  Enter to continue \u{b7} Esc to cancel",
        Style::default().fg(palette.accent),
    )));

    Panel {
        title: " Undo message ",
        width: CONFIRM_WIDTH,
        prose,
        actions,
        style: Style::default().fg(palette.fg),
        scroll,
        confirms: false,
        dim: Style::default().fg(palette.dim),
    }
    .render(frame, area);
}

/// RFC 058 decision 6: an undo that stopped with the worktree already changed.
///
/// The order is the order a reader needs it in: **the paths it changed**, then that nothing was
/// committed and where to look at them, then the cause -- prikk's words verbatim where they are
/// prikk's. Every path is repository text and goes through [`inert`]; the two sentences are
/// stikk's own, from `stikk-core`.
fn render_undo_stopped(
    changed: &[String],
    text: &str,
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    let mut prose = Body::new();
    prose.row(Line::from(Span::styled(
        "  The undo stopped part-way.",
        crate::theme::heading(palette.warn),
    )));
    prose.blank();
    // **The claim is core's and the words are this front end's** (RFC 079 decision 3): *no file
    // had been changed* and *these were changed* are two different claims about the worktree, and
    // the renderer was making the choice from the list's own emptiness. No `_` arm, so a third
    // answer fails to build here.
    match stikk_core::changed_before_the_stop(changed) {
        stikk_core::ChangedBeforeTheStop::Nothing => {
            prose.row(Line::from(Span::styled(
                "  No file had been changed yet.",
                Style::default().fg(palette.fg),
            )));
        }
        stikk_core::ChangedBeforeTheStop::Changed(paths) => {
            prose.row(Line::from(Span::styled(
                "  Changed:",
                Style::default().fg(palette.dim),
            )));
            for path in paths {
                prose.verbatim(Style::default().fg(palette.fg), "    ", inert(path));
            }
        }
    }
    prose.blank();
    prose.prose(
        Style::default().fg(palette.accent),
        "  ",
        stikk_core::NOTHING_WAS_COMMITTED,
    );
    if !text.is_empty() {
        prose.blank();
        prose.prose(Style::default().fg(palette.warn), "  ", inert(text));
    }
    prose.blank();

    Panel {
        title: " Undo stopped ",
        width: SEAL_WIDTH,
        prose,
        actions: dismiss(palette),
        style: Style::default().fg(palette.warn),
        scroll,
        confirms: false,
        dim: Style::default().fg(palette.dim),
    }
    .render(frame, area);
}

/// `FL-06`'s consent step (RFC 016 §8): its own act, unchecked and undefaultable. The copy is
/// [`stikk_core::SEAL_CONSENT_COPY`] verbatim — stikk's own words, not repository content, so it needs
/// no `inert()` — tied to the ceremony's own irreversibility, never to prikk's `--allow-no-audit` flag
/// (that flag is scaffolding prikk may retire; a claim tied to it would go false the day it does).
fn render_seal_consent(
    reff: &str,
    acknowledged: bool,
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    let (mark, mark_style) = if acknowledged {
        ("[x]", Style::default().fg(palette.ok))
    } else {
        ("[ ]", Style::default().fg(palette.warn))
    };
    let mut lines = Body::new();
    lines.row(Line::from(Span::styled(
        format!("  Seal {}", identifier(reff)),
        crate::theme::heading(palette.fg),
    )));
    lines.blank();
    // RFC 024: `SEAL_CONSENT_COPY` is one logical line that wraps to several rows, which is why this
    // renderer carried a hand-tuned `+ 6` — added after its own render tests caught the mark and the
    // Enter hint being clipped. Wrapping it makes the count exact and the tuning unnecessary.
    lines.prose(
        Style::default().fg(palette.fg),
        "  ",
        stikk_core::SEAL_CONSENT_COPY,
    );
    lines.blank();

    // The acknowledgement mark and the key hint are the ceremony's two affordances — the second act
    // RFC 016 decision 3 made distinct. Anchored: they are the last thing that may be lost, not the
    // first.
    let mut actions = Body::new();
    actions.row(Line::from(vec![
        Span::styled(format!("  {mark} "), mark_style),
        Span::styled(
            "I understand — Space to toggle",
            Style::default().fg(palette.dim),
        ),
    ]));
    actions.blank();
    actions.row(Line::from(Span::styled(
        if acknowledged {
            "  Enter to seal · Esc to cancel"
        } else {
            "  Space to acknowledge before Enter will do anything · Esc to cancel"
        },
        Style::default().fg(if acknowledged {
            palette.accent
        } else {
            palette.dim
        }),
    )));
    Panel {
        title: " Before you seal ",
        width: SEAL_WIDTH,
        prose: lines,
        actions,
        style: Style::default().fg(palette.warn),
        scroll,
        confirms: false,
        dim: Style::default().fg(palette.dim),
    }
    .render(frame, area);
}

/// `FL-06`'s tail: prikk's own seal result, verbatim (`C-T4a`/`C-T4c`) — the block id, the ref's new
/// `RefState`, and every `note:` line, never summarised (`ER-02`).
fn render_seal_result(
    result: &stikk_prikk::SealResult,
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    let mut lines = Body::new();
    lines.row(Line::from(Span::styled(
        "  sealed active WAL into block",
        crate::theme::heading(palette.fg),
    )));
    lines.blank();
    lines.labelled(
        Style::default().fg(palette.dim),
        Style::default().fg(palette.accent),
        "block id: ",
        identifier(&result.block_id),
    );
    lines.row(Line::from(Span::styled(
        format!("  patches {}", result.patches),
        Style::default().fg(palette.fg),
    )));
    lines.labelled(
        Style::default().fg(palette.dim),
        Style::default().fg(palette.accent),
        format!("{} RefState: ", identifier(&result.reff)),
        identifier(&result.ref_state),
    );
    if !result.notes.is_empty() {
        lines.blank();
        for note in &result.notes {
            lines.prose(Style::default().fg(palette.dim), "  ", inert(note));
        }
    }
    lines.blank();
    Panel {
        title: " Sealed ",
        width: SEAL_WIDTH,
        prose: lines,
        // The dismiss hint is the only affordance here; a result card the user cannot leave is the
        // worst thing this overlay could clip.
        actions: dismiss(palette),
        style: Style::default().fg(palette.fg),
        scroll,
        confirms: false,
        dim: Style::default().fg(palette.dim),
    }
    .render(frame, area);
}

/// RFC 044 decision 5: the name prompt for a new branch or tag — the prefix fixed, the rest typed.
///
/// **The prefix is shown, never typed.** prikk refuses an unprefixed name (F2), and a prompt that
/// made the user remember `heads/` would be collecting that refusal on purpose. Everything after it
/// is the user's: stikk applies no rule of its own beyond refusing to send nothing at all.
fn render_ref_name(
    kind: RefNameKind,
    source: &str,
    typed: &str,
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    let (heading, notice) = match kind {
        RefNameKind::Branch => (
            "Branch from",
            "A name is required. It will start at that ref's tip; nothing in the worktree \
             changes. stikk adds no naming rules of its own — prikk judges the name, and says so \
             in its own words.",
        ),
        RefNameKind::Tag => (
            "Tag",
            "A name is required. The tag will point there and nothing else moves. stikk adds no \
             naming rules of its own — prikk judges the name, and says so in its own words.",
        ),
    };
    let mut prose = Body::new();
    prose.labelled(
        crate::theme::heading(palette.fg),
        Style::default().fg(palette.accent),
        format!("{heading} "),
        identifier(source),
    );
    prose.blank();
    prose.prose(Style::default().fg(palette.dim), "  ", notice);
    prose.blank();

    // The prompt is the whole point of this overlay, so it sits with the footer in the region that
    // is never clipped — the commit message prompt's own reasoning.
    let mut actions = Body::new();
    actions.row(Line::from(vec![
        Span::styled("  › ", Style::default().fg(palette.accent)),
        Span::styled(kind.prefix(), Style::default().fg(palette.dim)),
        Span::styled(inert(typed), Style::default().fg(palette.fg)),
    ]));
    actions.blank();
    actions.row(Line::from(Span::styled(
        "  Enter to continue · Esc to cancel",
        Style::default().fg(palette.accent),
    )));

    Panel {
        title: match kind {
            RefNameKind::Branch => " New branch ",
            RefNameKind::Tag => " New tag ",
        },
        width: CONFIRM_WIDTH,
        prose,
        actions,
        style: Style::default().fg(palette.fg),
        scroll,
        confirms: false,
        dim: Style::default().fg(palette.dim),
    }
    .render(frame, area);
}

/// RFC 050 decision 3: the path of a bundle file to open.
///
/// **No prefix, and nothing is validated here.** A ref prompt fixes `heads/` or `tags/` and this
/// one fixes nothing: what a path may contain is the filesystem's business, and whether the file
/// is a bundle is prikk's. The notice says what will happen — a read, and nothing written —
/// because that is the question a reader typing a path into a version-control tool is actually
/// asking.
fn render_bundle_path(
    typed: &str,
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    let mut prose = Body::new();
    prose.row(Line::from(Span::styled(
        "Open a bundle file",
        crate::theme::heading(palette.fg),
    )));
    prose.blank();
    prose.prose(
        Style::default().fg(palette.dim),
        "  ",
        "A path is required. stikk asks prikk what the file is and what importing it would \
         change, and writes nothing. A relative path is taken from the directory stikk was \
         started in, and the view shows the path it used.",
    );
    prose.blank();

    let mut actions = Body::new();
    actions.row(Line::from(vec![
        Span::styled("  › ", Style::default().fg(palette.accent)),
        Span::styled(inert(typed), Style::default().fg(palette.fg)),
    ]));
    actions.blank();
    actions.row(Line::from(Span::styled(
        "  Enter to open · Esc to cancel",
        Style::default().fg(palette.accent),
    )));

    Panel {
        title: " Open a bundle ",
        width: CONFIRM_WIDTH,
        prose,
        actions,
        style: Style::default().fg(palette.fg),
        scroll,
        confirms: false,
        dim: Style::default().fg(palette.dim),
    }
    .render(frame, area);
}

/// RFC 050 decision 5: where to write a branch's bundle, **prefilled** with stikk's suggestion.
///
/// **The suggestion is outside the repository by construction** (the repository's parent), so a
/// reader who accepts it never meets the one rule stikk adds. The notice says both rules anyway,
/// because the reader editing the path is the one who needs them.
fn render_export_path(
    reff: &str,
    typed: &str,
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    let mut prose = Body::new();
    prose.labelled(
        crate::theme::heading(palette.fg),
        Style::default().fg(palette.accent),
        "Export ",
        identifier(reff),
    );
    prose.blank();
    prose.prose(
        Style::default().fg(palette.dim),
        "  ",
        "A path is required. stikk writes nowhere inside the repository -- the bundle would sit \
         in your worktree as an untracked file -- and never over a file that is already there. \
         A relative path is taken from the directory stikk was started in.",
    );
    prose.blank();

    let mut actions = Body::new();
    actions.row(Line::from(vec![
        Span::styled("  \u{203a} ", Style::default().fg(palette.accent)),
        Span::styled(inert(typed), Style::default().fg(palette.fg)),
    ]));
    actions.blank();
    actions.row(Line::from(Span::styled(
        "  Enter to continue \u{b7} Esc to cancel",
        Style::default().fg(palette.accent),
    )));

    Panel {
        title: " Export a bundle ",
        width: CONFIRM_WIDTH,
        prose,
        actions,
        style: Style::default().fg(palette.fg),
        scroll,
        confirms: false,
        dim: Style::default().fg(palette.dim),
    }
    .render(frame, area);
}

/// RFC 053 decision 4: where to write a copy, **prefilled** with stikk's suggestion.
///
/// **The suggestion is outside the repository by construction**, so a reader who accepts it
/// never meets the one rule stikk adds. The notice says both rules anyway, because the reader
/// editing the path is the one who needs them.
fn render_save_path(
    what: &SavePathKind,
    heading: &str,
    typed: &str,
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    let (label, title, notice) = match what {
        SavePathKind::File { .. } => (
            "Save ",
            " Save this file ",
            "A path is required. stikk writes nowhere inside the repository -- the copy would \
             sit in your worktree as untracked files -- and never over a path that is already \
             there. A relative path is taken from the directory stikk was started in. Nothing \
             in the repository or your worktree changes.",
        ),
        SavePathKind::All { .. } => (
            "Save every file at ",
            " Save this block's files ",
            "A folder is required, and stikk creates it. It writes nowhere inside the \
             repository, and never over a path that is already there. A relative path is taken \
             from the directory stikk was started in. Nothing in the repository or your \
             worktree changes.",
        ),
    };
    let mut prose = Body::new();
    prose.labelled(
        crate::theme::heading(palette.fg),
        Style::default().fg(palette.accent),
        label,
        identifier(heading),
    );
    prose.blank();
    prose.prose(Style::default().fg(palette.dim), "  ", notice);
    prose.blank();

    let mut actions = Body::new();
    actions.row(Line::from(vec![
        Span::styled("  \u{203a} ", Style::default().fg(palette.accent)),
        Span::styled(inert(typed), Style::default().fg(palette.fg)),
    ]));
    actions.blank();
    actions.row(Line::from(Span::styled(
        "  Enter to continue \u{b7} Esc to cancel",
        Style::default().fg(palette.accent),
    )));

    Panel {
        title,
        width: CONFIRM_WIDTH,
        prose,
        actions,
        style: Style::default().fg(palette.fg),
        scroll,
        confirms: false,
        dim: Style::default().fg(palette.dim),
    }
    .render(frame, area);
}

/// RFC 056 decision 2: the public key, asked first.
///
/// **Nothing is prefilled.** The key comes from its owner, and the caution this prompt repeats
/// is the one a newcomer gets wrong: not from the bundle they were sent.
fn render_trust_public_key(
    typed: &str,
    error: Option<&str>,
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    let mut prose = Body::new();
    prose.row(Line::from(Span::styled(
        "  The public key of the key to adopt",
        crate::theme::heading(palette.fg),
    )));
    prose.blank();
    for sentence in [
        stikk_core::WHERE_TO_GET_THE_KEY,
        stikk_core::PUBLIC_KEY_SHAPE,
        stikk_core::WHAT_TRUST_MEANS,
    ] {
        prose.prose(Style::default().fg(palette.dim), "  ", sentence);
    }
    prose.blank();
    // **Hard-split, as the Trust view splits a public key**: it is one value, and a word wrap
    // would break it on nothing.
    let mut actions = Body::new();
    actions.hanging(
        Style::default().fg(palette.accent),
        Style::default().fg(palette.fg),
        "  \u{203a} ",
        "    ",
        inert(typed),
    );
    // Directly after the field it judges (finding 3), not above it among the card's own notes.
    actions.extend(trust_prompt_error(error, palette));
    actions.blank();
    actions.row(Line::from(Span::styled(
        "  Enter to continue \u{b7} Esc to cancel",
        Style::default().fg(palette.accent),
    )));

    Panel {
        title: " Adopt a key \u{b7} public key ",
        width: CONFIRM_WIDTH,
        prose,
        actions,
        style: Style::default().fg(palette.fg),
        scroll,
        confirms: false,
        dim: Style::default().fg(palette.dim),
    }
    .render(frame, area);
}

/// RFC 056 decision 2: the key id, **prefilled with the key's own default** and editable.
fn render_trust_key_id(
    public_key: &str,
    typed: &str,
    error: Option<&str>,
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    let mut prose = Body::new();
    prose.row(Line::from(Span::styled(
        "  The id this key signs under",
        crate::theme::heading(palette.fg),
    )));
    prose.blank();
    // The key itself, so the reader can see which key the id is for.
    prose.verbatim(
        Style::default().fg(palette.accent),
        "  ",
        identifier(public_key),
    );
    prose.blank();
    // **The comparison is core's** (RFC 079 decision 3): whether what was typed is the id prikk
    // gives this key is a fact about the key, and the renderer was deriving it. Both sentences are
    // core's too, as `not_the_default_id` already was, so the two front ends cannot state the same
    // two claims differently. No `_` arm.
    let notice = match stikk_core::key_id_typed(public_key, typed) {
        stikk_core::KeyIdTyped::TheDefault => stikk_core::THE_DEFAULT_ID.to_string(),
        stikk_core::KeyIdTyped::Another => stikk_core::not_the_default_id(public_key),
    };
    prose.prose(Style::default().fg(palette.dim), "  ", &notice);
    prose.blank();

    let mut actions = Body::new();
    actions.row(Line::from(vec![
        Span::styled("  \u{203a} ", Style::default().fg(palette.accent)),
        Span::styled(inert(typed), Style::default().fg(palette.fg)),
    ]));
    // Directly after the field it judges (finding 3), not above it among the card's own notes.
    actions.extend(trust_prompt_error(error, palette));
    actions.blank();
    actions.row(Line::from(Span::styled(
        "  Enter to continue \u{b7} Esc to cancel",
        Style::default().fg(palette.accent),
    )));

    Panel {
        title: " Adopt a key \u{b7} key id ",
        width: CONFIRM_WIDTH,
        prose,
        actions,
        style: Style::default().fg(palette.fg),
        scroll,
        confirms: false,
        dim: Style::default().fg(palette.dim),
    }
    .render(frame, area);
}

/// **stikk's judgement of the reader's last attempt, where there was one** — drawn directly
/// after the field it judges, under its own word (RFC 079 Handoff C review, finding 3).
///
/// It was drawn in `prose`, above the field, in `warn` and with no word of its own: the same
/// class as prikk's own cautions about the operation. A reader scanning the card had nothing to
/// tell them which line was about what **they** had typed. The word is `declined`, and it is the
/// same word the window draws (`stikk_gui::words::Label::Declined`, rule 11): it is the
/// program's own vocabulary already (`StikkError::Declined`), and deliberately not *refused*,
/// which is prikk's — prikk refuses an operation, stikk declines an attempt.
fn trust_prompt_error<'a>(error: Option<&str>, palette: &Palette) -> Body<'a> {
    let mut lines = Body::new();
    if let Some(error) = error {
        lines.hanging(
            Style::default().fg(palette.warn),
            Style::default().fg(palette.warn),
            "  declined  ",
            "            ",
            error,
        );
    }
    lines
}

/// RFC 056 decision 4: **the security event**, and it offers nothing to confirm.
///
/// Both public keys are drawn, hard-split, so a reader can see that they differ — which is the
/// whole of what this card is for. The id is repository text and is drawn as its own row, so
/// stikk's sentence stays stikk's (`C-T2a`, RFC 044 C1).
fn render_trust_conflict(
    warning: &stikk_core::SecurityWarning,
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    // **The heading wraps**, because decision 8's is longer than RFC 056's and a clipped
    // heading on this card would cut the one sentence that says what the event is.
    let mut prose = Body::new();
    prose.prose(crate::theme::heading(palette.warn), "  ", warning.heading);
    prose.blank();
    // **The first row is the id, inline; the rest are keys, on their own lines.** A 64-character
    // public key does not fit beside a label at this width, and it is the one value a reader may
    // compare character by character, so it is wrapped rather than clipped.
    for (position, row) in warning.rows.iter().enumerate() {
        if position == 0 {
            prose.hanging_value(
                Style::default().fg(palette.dim),
                Style::default().fg(palette.accent),
                &format!("  {:<16}", row.label),
                "                  ",
                identifier(&row.value),
            );
            continue;
        }
        prose.row(Line::from(Span::styled(
            format!("  {}", row.label),
            Style::default().fg(palette.dim),
        )));
        prose.verbatim(
            Style::default().fg(palette.accent),
            "    ",
            identifier(&row.value),
        );
    }
    for paragraph in &warning.body {
        prose.blank();
        prose.prose(Style::default().fg(palette.warn), "  ", paragraph);
    }
    // **prikk's own sentence, verbatim and labelled as prikk's** (`ER-02`), where prikk is the
    // one who refused.
    if let Some(detail) = &warning.detail {
        prose.blank();
        prose.row(Line::from(Span::styled(
            "  prikk refused \u{2014}",
            Style::default().fg(palette.dim),
        )));
        // **Wrapped on whitespace, like every other prikk sentence** (`render_refusal`'s own
        // call): this is prose, not a key, and hard-splitting it broke words mid-letter.
        prose.prose(Style::default().fg(palette.fg), "  ", inert(detail));
    }

    Panel {
        title: " Two keys, one id ",
        width: CONFIRM_WIDTH,
        prose,
        // **No confirm key.** There is nothing here to approve.
        actions: {
            let mut actions = Body::new();
            actions.row(Line::from(Span::styled(
                "  Esc to dismiss",
                Style::default().fg(palette.accent),
            )));
            actions
        },
        style: Style::default().fg(palette.warn),
        scroll,
        confirms: false,
        dim: Style::default().fg(palette.dim),
    }
    .render(frame, area);
}

/// **What a trust result is made of**: prikk's lines, the pointers around them, and the title
/// the program chose -- one argument, because the title made them four and a renderer of eight
/// arguments is one clippy stops. An `allow` would have kept the long list and the reason it
/// grew. Drawn by [`render_trust_result`], which is where all of it is explained.
struct TrustResultCard<'a> {
    /// prikk's printed lines, verbatim -- empty where prikk answered in JSON.
    printed: &'a [String],
    /// The pointer a removal that changed the list carries.
    see_verify: Option<&'static str>,
    /// **stikk's own sentence about this write** (review v1 C1, renamed by review v2 C2), drawn
    /// in stikk's voice above prikk's band -- never inside it.
    stikk_said: Option<&'a str>,
    /// RFC 084 decision 5's sentence, drawn above `printed`.
    also_trusted_as: Option<&'a str>,
    /// **The overlay's own title**, from `Overlay::title()` -- never a copy made here.
    title: &'static str,
}

/// RFC 056 decision 1: prikk's own lines, then the pointer a removal carries.
///
/// **RFC 084 decision 5 puts one sentence above them**: where the key is still trusted under another
/// id, prikk's lines are true about the id and untrue about the key, and a reader meets stikk's
/// correction before the lines it corrects -- not after, where it would read as an afterthought to
/// news they have already taken in.
///
/// **The title is the overlay's own** (RFC 086 decision 6, point 2), as
/// [`render_commit_result`]'s is: this panel held its own copy of *" Trust changed "*, so the
/// day core began answering *" Trust unchanged "* the terminal would have gone on saying the
/// first -- the defect Handoff A fixed for the left-out heading, in the same file.
///
/// **The four facts travel as one [`TrustResultCard`]**, because the title made them four and a
/// renderer of eight arguments is one clippy stops. An `allow` would have kept the long list and
/// the reason it grew; the struct names what a trust result is made of.
fn render_trust_result(
    card: TrustResultCard<'_>,
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    let TrustResultCard {
        printed,
        see_verify,
        stikk_said,
        also_trusted_as,
        title,
    } = card;
    let mut prose = Body::new();
    // **stikk's own sentence first, and outside prikk's band** (review v1 C1). From prikk 0.56 an
    // adopt answers in JSON and prikk prints nothing, so this is the whole of what the card says
    // about the adopt -- and it stood inside the band below, under *"prikk reported --"*, from
    // `4185b1c` until now. The two sentences here never arrive together: this one is an adopt's,
    // `also_trusted_as` a removal's.
    if let Some(said) = stikk_said {
        prose.prose(Style::default().fg(palette.fg), "  ", said);
        prose.blank();
    }
    if let Some(said) = also_trusted_as {
        prose.prose(Style::default().fg(palette.warn), "  ", said);
        prose.blank();
    }
    if !printed.is_empty() {
        prose.row(Line::from(Span::styled(
            "  prikk reported \u{2014}",
            Style::default().fg(palette.dim),
        )));
        for line in printed {
            quote_prikks_lines(&mut prose, palette, line);
        }
        prose.blank();
    }
    if let Some(pointer) = see_verify {
        prose.prose(Style::default().fg(palette.warn), "  ", pointer);
    }

    Panel {
        title,
        width: SEAL_WIDTH,
        prose,
        actions: dismiss(palette),
        style: Style::default().fg(palette.fg),
        scroll,
        confirms: false,
        dim: Style::default().fg(palette.dim),
    }
    .render(frame, area);
}

/// RFC 053 decision 6: what stikk wrote.
///
/// **stikk's own sentence, and no quote bar** — unlike every other result card here. prikk
/// prints nothing at all on a successful `cat --output`, and `extract`'s answer is a JSON report
/// rather than prose, so there is nothing of prikk's to show verbatim and a `prikk reported --`
/// heading over stikk's own words would be a lie.
fn render_save_result(
    saved: &stikk_core::Saved,
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    let mut prose = Body::new();
    // **Each line says which kind it is** (RFC 079 Handoff B §1.2). This loop used to draw the
    // first line as the result and every later one as a caution — so *which line is a caution*
    // was its own index, and the desktop app would have had to count the same way.
    for (at, (kind, line)) in saved.rows().into_iter().enumerate() {
        if at > 0 {
            prose.blank();
        }
        let style = match kind {
            stikk_core::SavedLine::Result => Style::default().fg(palette.fg),
            stikk_core::SavedLine::Caution => Style::default().fg(palette.warn),
        };
        prose.prose(style, "  ", inert(line));
    }

    Panel {
        title: " Saved ",
        width: SEAL_WIDTH,
        prose,
        actions: dismiss(palette),
        style: Style::default().fg(palette.fg),
        scroll,
        confirms: false,
        dim: Style::default().fg(palette.dim),
    }
    .render(frame, area);
}

/// RFC 044 decision 5: a tag's message, prompted after its name. **Empty is a valid answer** — it
/// sends no `-m`, which is prikk's own shape for a tag that carries no message, so the footer says
/// so rather than leaving the reader to guess that Enter on an empty line is allowed here and
/// refused on the commit prompt.
fn render_tag_message(
    name: &str,
    target: &str,
    typed: &str,
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    let mut prose = Body::new();
    prose.labelled(
        crate::theme::heading(palette.fg),
        Style::default().fg(palette.accent),
        "Tag ",
        identifier(name),
    );
    prose.labelled(
        Style::default().fg(palette.dim),
        Style::default().fg(palette.accent),
        "at ",
        identifier(target),
    );
    prose.blank();
    prose.prose(
        Style::default().fg(palette.dim),
        "  ",
        "A message is optional. Leave it empty and the tag carries none.",
    );
    prose.blank();

    let mut actions = Body::new();
    actions.row(Line::from(vec![
        Span::styled("  › ", Style::default().fg(palette.accent)),
        Span::styled(inert(typed), Style::default().fg(palette.fg)),
    ]));
    actions.blank();
    actions.row(Line::from(Span::styled(
        "  Enter to continue · Esc to cancel",
        Style::default().fg(palette.accent),
    )));

    Panel {
        title: " Tag message ",
        width: CONFIRM_WIDTH,
        prose,
        actions,
        style: Style::default().fg(palette.fg),
        scroll,
        confirms: false,
        dim: Style::default().fg(palette.dim),
    }
    .render(frame, area);
}

/// RFC 044 decision 8: what prikk printed after a ref write, **verbatim** (`C-T4a`/`ER-02`).
///
/// Unlike the commit and seal result cards, which relabel fields prikk reported in JSON, there is
/// no JSON here (F1) — this is prikk's own prose, unparsed. So it is rendered the way the refusal
/// card renders prikk's own prose: a quoted region, inert, visibly distinct from stikk's chrome
/// (`C-T2a`/`C-T2b`), under one line of stikk's own saying whose words these are.
///
/// **Wrapped verbatim, not word-wrapped**: these lines are mostly 64-hex ids beside a short label,
/// and the word wrap collapses runs of whitespace, which would make prikk's line a line prikk did
/// not print.
fn render_ref_write_result(
    kind: RefWriteKind,
    lines: &[String],
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    let mut prose = Body::new();
    prose.row(Line::from(Span::styled(
        match kind {
            RefWriteKind::CreateBranch => "  the branch exists",
            RefWriteKind::CreateTag => "  the tag exists",
            RefWriteKind::CloseBranch => "  the branch is closed",
        },
        crate::theme::heading(palette.fg),
    )));
    prose.blank();
    prose.row(Line::from(Span::styled(
        "  prikk reported —",
        Style::default().fg(palette.dim),
    )));
    for line in lines {
        quote_prikks_lines(&mut prose, palette, line);
    }
    prose.blank();

    Panel {
        title: kind.done_title(),
        width: SEAL_WIDTH,
        prose,
        // The dismiss hint is the only affordance here; a result card the user cannot leave is the
        // worst thing this overlay could clip.
        actions: dismiss(palette),
        style: Style::default().fg(palette.fg),
        scroll,
        confirms: false,
        dim: Style::default().fg(palette.dim),
    }
    .render(frame, area);
}

/// RFC 045 decision 8: what prikk printed after a switch, **verbatim** (`C-T4a`/`ER-02`), in the
/// quoted region [`render_ref_write_result`] uses and for the same reason: there is no JSON here
/// (F1), so this is prikk's own prose, unparsed.
///
/// **The two streams are labelled and kept apart.** stdout carries the result — which branch, and
/// the three counts. stderr, at exit 0, carries a note about *how* prikk got there (a snapshot
/// fallback). Running them together would make one sentence out of two different statements.
fn render_switch_result(
    printed: &[String],
    noted: &[String],
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    let mut prose = Body::new();
    prose.row(Line::from(Span::styled(
        "  the worktree is the new branch's files",
        crate::theme::heading(palette.fg),
    )));
    prose.blank();
    let quoted = |label: &str, lines: &[String], prose: &mut Body<'static>| {
        if lines.is_empty() {
            return;
        }
        prose.prose(Style::default().fg(palette.dim), "  ", label);
        for line in lines {
            quote_prikks_lines(prose, palette, line);
        }
        prose.blank();
    };
    quoted("prikk reported \u{2014}", printed, &mut prose);
    quoted("and noted \u{2014}", noted, &mut prose);

    Panel {
        title: " Switched ",
        width: SEAL_WIDTH,
        prose,
        actions: dismiss(palette),
        style: Style::default().fg(palette.fg),
        scroll,
        confirms: false,
        dim: Style::default().fg(palette.dim),
    }
    .render(frame, area);
}

/// The result of a merge that landed (RFC 047 decision 6).
///
/// **prikk's lines verbatim, and one line of stikk's.** prikk names the baseline, the parent and
/// adopted blocks, the adopted patches, the new block and the new RefState; stikk adds only what
/// prikk does not say and the reader will otherwise discover by surprise — that the worktree is
/// unchanged, and where the merged files are.
fn render_merge_result(
    printed: &[String],
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    let mut prose = Body::new();
    prose.row(Line::from(Span::styled(
        "  the merge block is sealed",
        crate::theme::heading(palette.fg),
    )));
    prose.blank();
    if !printed.is_empty() {
        prose.row(Line::from(Span::styled(
            "  prikk reported \u{2014}",
            Style::default().fg(palette.dim),
        )));
        for line in printed {
            quote_prikks_lines(&mut prose, palette, line);
        }
        prose.blank();
    }
    // **stikk's own sentence, and it is not optional.** prikk writes no file here, and a reader
    // who looks for the merged files in the worktree will not find them (F3's neighbour).
    prose.prose(
        Style::default().fg(palette.dim),
        "  ",
        stikk_core::SWITCH_TO_SEE_THE_FILES,
    );

    Panel {
        title: " Merged ",
        width: SEAL_WIDTH,
        prose,
        actions: dismiss(palette),
        style: Style::default().fg(palette.fg),
        scroll,
        confirms: false,
        dim: Style::default().fg(palette.dim),
    }
    .render(frame, area);
}

/// The result of an import that landed (RFC 050 decision 4).
///
/// **prikk's lines verbatim, and one line of stikk's.** prikk names the received ref, the
/// RefState, the object counts and -- in its own note -- that no local ref was created or
/// advanced and no MAINTAINER key was trusted. stikk adds only what prikk does not say and the
/// reader will otherwise go looking for: that taking this work into a branch of theirs is a
/// merge stikk does not offer from a received ref yet.
fn render_import_result(
    printed: &[String],
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    let mut prose = Body::new();
    prose.row(Line::from(Span::styled(
        "  the bundle is stored as a received branch",
        crate::theme::heading(palette.fg),
    )));
    prose.blank();
    if !printed.is_empty() {
        prose.row(Line::from(Span::styled(
            "  prikk reported \u{2014}",
            Style::default().fg(palette.dim),
        )));
        for line in printed {
            quote_prikks_lines(&mut prose, palette, line);
        }
        prose.blank();
    }
    prose.prose(
        Style::default().fg(palette.dim),
        "  ",
        stikk_core::RECEIVED_IS_READ_ONLY,
    );

    Panel {
        title: " Imported ",
        width: SEAL_WIDTH,
        prose,
        actions: dismiss(palette),
        style: Style::default().fg(palette.fg),
        scroll,
        confirms: false,
        dim: Style::default().fg(palette.dim),
    }
    .render(frame, area);
}

/// The result of an export that landed (RFC 050 decision 5).
///
/// **prikk's lines verbatim, and nothing of stikk's.** prikk names the tip block, the object
/// count and its own continuity note about the author keys; there is nothing here a reader will
/// discover by surprise, so stikk adds no sentence -- unlike a merge, where the worktree's being
/// unchanged is exactly such a surprise.
fn render_export_result(
    printed: &[String],
    palette: &Palette,
    scroll: &Scroll,
    frame: &mut Frame,
    area: Rect,
) {
    let mut prose = Body::new();
    prose.row(Line::from(Span::styled(
        "  the bundle is written",
        crate::theme::heading(palette.fg),
    )));
    prose.blank();
    if !printed.is_empty() {
        prose.row(Line::from(Span::styled(
            "  prikk reported \u{2014}",
            Style::default().fg(palette.dim),
        )));
        for line in printed {
            quote_prikks_lines(&mut prose, palette, line);
        }
    }

    Panel {
        title: " Exported ",
        width: SEAL_WIDTH,
        prose,
        actions: dismiss(palette),
        style: Style::default().fg(palette.fg),
        scroll,
        confirms: false,
        dim: Style::default().fg(palette.dim),
    }
    .render(frame, area);
}

fn capability_label(capability: Capability) -> &'static str {
    match capability {
        Capability::Viewer => "read-only (no signing needed)",
        Capability::Author => "AUTHOR",
        Capability::Maintainer => "MAINTAINER",
    }
}

/// A selectable list row with a marker and consistent highlight styling.
/// The one affordance every result card has: a dismiss hint, which must never be the row that falls
/// off (RFC 024 §2).
/// prikk's own printed lines, under the quote bar, **not reflowed** — they are prikk's layout, not
/// prose (`ER-02`).
fn quote_prikks_lines(into: &mut Body<'static>, palette: &Palette, text: &str) {
    into.quoted_in(
        Style::default().fg(palette.accent),
        Style::default().fg(palette.fg),
        false,
        inert(text),
    );
}

fn dismiss<'a>(palette: &Palette) -> Body<'a> {
    let mut actions = Body::new();
    actions.row(Line::from(Span::styled(
        "  Enter \u{00b7} Esc to dismiss",
        Style::default().fg(palette.accent),
    )));
    actions
}

fn section<'a>(into: &mut Body<'a>, palette: &Palette, title: &'a str) {
    into.prose(crate::theme::heading(palette.accent), "  ", title);
}

fn key_line(into: &mut Body<'_>, palette: &Palette, key: &str, desc: &str, column: usize) {
    // **The description hangs under its own column** (RFC 060 decision 2): at 60 columns several of
    // these ran into the border, which is the Glossary's half of F3.
    //
    // **The column is measured, never a literal** (RFC 082 Handoff B §4). It was `13`, and
    // `app.page`'s *"Page Up, Page Down"* is eighteen columns wide: the key ran straight into its
    // own description, unseparated -- *"Page Up, Page DownMove a page at a time"*, found by
    // reading the golden frame rather than its hash. The *Git → prikk* section below had already
    // been corrected for exactly this (review v1 C1, a literal `22`), so this is that correction,
    // here.
    into.hanging(
        Style::default().fg(palette.accent),
        Style::default().fg(palette.fg),
        &format!("  {key:<column$}"),
        &" ".repeat(column + 2),
        desc,
    );
}

/// The overlay widths this module uses, named so the wrap width beside each one cannot drift from it.
const CONFIRM_WIDTH: u16 = 70;
/// The result/consent card width.
const SEAL_WIDTH: u16 = 78;

/// The quote bar prefixing every row of prikk's verbatim message, and the placeholder indent the
/// wrap is computed against.
///
/// **Both are four display columns**, which is what lets the bar be substituted for the indent after
/// wrapping without moving a single wrap point.
const QUOTE_BAR: &str = "  │ ";
/// See [`QUOTE_BAR`].
const QUOTE_INDENT: &str = "    ";

/// The refusal/stale card width.
const REFUSAL_WIDTH: u16 = 72;

/// What to say under a signing key id, given how firmly it may be claimed (RFC 026 §5).
///
/// `Bound` says nothing extra: prikk confirmed the key binds, and a plain id is the honest rendering.
/// The other two each add one sentence, wrapped, because the sentence is the point — a user meeting
/// `Unbound` is looking at the first commit in a new repository and should be told, in the affirmative,
/// what is about to happen rather than warned about a hedge.
fn claim_sentence(claim: KeyClaim) -> Option<&'static str> {
    let text = match claim {
        KeyClaim::Bound | KeyClaim::None => return None,
        KeyClaim::Unbound => {
            "Nothing has signed under this id in this repository yet — this signature binds it."
        }
        KeyClaim::Unchecked => {
            "This prikk cannot report which key will sign, so stikk is naming the id it will \
             pass, not one prikk has confirmed."
        }
    };
    Some(text)
}

/// **Where one surface is scrolled to** (RFC 060 decision 3; RFC 067 decision 4).
///
/// One of these belongs to each surface the reader has looked at, and
/// `crate::viewports::Viewports` — in the drawing, never in the program — holds them by
/// [`stikk_app::Surface`]. A new surface has no entry, so a new card always starts at the top.
///
/// **Whether the card has been read is not here.** That is a fact about the reader, which the
/// program keeps, from the [`stikk_app::Reading`] each draw produces. What is here is only where
/// the text sits.
///
/// Both fields are `Cell`s, for the reason the Glossary's offset already was: the renderer clamps
/// the offset against a height only it knows and writes the clamp back, so the keys and the panel
/// cannot disagree about where the text is.
#[derive(Debug, Default)]
pub struct Scroll {
    /// How many rows of text are scrolled off the top.
    ///
    /// **`usize`, not `u16`** (review v1 §2.1). A commit card records a row per changed file, and
    /// a repository with an unignored dependency folder can hold more files than a `u16` counts.
    /// While these were `u16`, `fit` saturated the max at 65,535 and [`Self::at_end`] therefore
    /// said *yes* there: past that row the terminal reported a card read to the end that it had
    /// never drawn to the end, and the gate rule 8 keeps let the commit through. No key could
    /// reach the last rows at all.
    offset: std::cell::Cell<usize>,
    /// The largest offset with anything left to show — written by the renderer, which is the only
    /// thing that knows how the text wrapped.
    max: std::cell::Cell<usize>,
    /// **Whether this card's last row has been on screen since it was first drawn.**
    ///
    /// The drawing's own latch, for the drawing's own question: may the confirm line say it is
    /// ready? That is a statement about the text this renderer has just laid out, so it is answered
    /// from what this renderer measured, **in the same frame**, and the affordance never flickers.
    ///
    /// **The evidence is a different latch, in the program** (RFC 067 decision 4), fed by the
    /// [`stikk_app::Reading`] each draw produces: `Seen::WholeCard` is made there and nowhere else.
    /// The two agree because the run loop reports immediately after it draws and before it reads the
    /// next key — so by the time a reader can press `Enter` on a line this said was ready, the
    /// program has been told the same thing.
    ///
    /// **That is a claim, so it is tested** (review v1 F2):
    /// `app::tests::the_two_latches_agree_after_every_report_on_a_card_taller_than_the_window`
    /// drives a card that does not fit through the run loop's own cycle and holds the two to each
    /// other after every report, and
    /// `app::tests::the_two_latches_agree_on_the_first_draw_of_a_card_that_fits` does the same for
    /// the first frame of a card that does.
    seen: std::cell::Cell<bool>,
    /// **How many rows of this surface were on screen** when it was last drawn (RFC 082 Handoff B
    /// §4).
    ///
    /// **What a page is**, and the only place that can say: a page is the visible height less one
    /// row, and the visible height is a fact about the drawing. Written by the two calls a
    /// renderer makes — [`Self::fit`] and [`Self::note`] — beside the max, because a surface
    /// that knows how far it goes and not how much of it shows could not page.
    ///
    /// `0` until a renderer has drawn this surface, which is what
    /// [`crate::viewports::Viewports::apply`] reads as *"a page of an undrawn text is one row"*.
    viewport: std::cell::Cell<usize>,
    /// **Whether the last row is on screen, as the last draw measured it** (review v1 §2.1).
    ///
    /// *The* answer, computed once per draw by [`Self::fit`] or [`Self::note`], and read by
    /// both of the things that ask: the foot line the reader sees, and the
    /// [`stikk_app::Reading`] the program is handed. **They cannot disagree because there is one
    /// fact**, which is what §2.1 asked for: before this, the foot line computed the end from the
    /// rows it had just drawn and the report computed it from `offset >= max`, and past 65,535
    /// rows the card said *"read to the end to confirm"* while the program recorded it as read.
    at_end: std::cell::Cell<bool>,
    /// **Whether a renderer has actually laid this surface out** (Handoff C §2.1).
    ///
    /// `Default` leaves it false, and only [`Self::fit`] and [`Self::note`] -- the two calls a
    /// renderer makes while drawing -- set it. So an entry that exists because
    /// [`crate::viewports::Viewports::apply`] carried out a scroll, or because `of` was asked for
    /// one, is **not** measured until it is drawn.
    ///
    /// It is what lets [`crate::viewports::Viewports::reading`] answer *"not drawn"* rather than
    /// guess. Having an entry is not having been drawn, which is the second cause of the 0.22.0
    /// regression: with the too-small notice up, `shell::render` returns before any card is drawn,
    /// and the report still said the end was on screen.
    measured: std::cell::Cell<bool>,
}

impl Scroll {
    /// Whether the text is scrolled as far as it goes — what the foot line says, and what the
    /// program is told through a [`stikk_app::Reading`]. **One fact, measured by the draw** — see
    /// [`Self::at_end`](#structfield.at_end).
    ///
    /// **False for a surface no renderer has drawn** (review v2 §2.4 corrected this, which said
    /// *true*): `Default` leaves it false, and only a draw settles it. Nothing in the program
    /// reads it there — [`crate::viewports::Viewports::reading`] answers `None` for an undrawn
    /// surface, and `App::at_end`'s *"no report means at the end"* comes from that **missing
    /// report**, not from this cell. The old `offset >= max` was true with both at zero, which is
    /// where the wrong sentence came from.
    pub(crate) fn at_end(&self) -> bool {
        self.at_end.get()
    }

    /// Whether anything is scrolled off the top.
    pub(crate) fn more_above(&self) -> bool {
        self.offset.get() > 0
    }

    /// Where the text is now.
    pub(crate) fn offset(&self) -> usize {
        self.offset.get()
    }

    /// Move the text, unclamped: the renderer clamps, because only it knows the wrapped height.
    pub(crate) fn set_offset(&self, offset: usize) {
        self.offset.set(offset);
    }

    /// **What the renderer found the largest offset to be, and how much of the text it showed**,
    /// for a view that clamps its own offset rather than calling [`Self::fit`]. Without the max the
    /// program would be told a view's end was always on screen; without the viewport a page key
    /// would have no page to move (RFC 082 Handoff B §4).
    /// **It settles *"at the end"* too**, from the offset it is given: one computation, read by
    /// the foot line and by the report alike (review v1 §2.1). A view drawn into no rows at all
    /// is not at the end of anything, so a zero viewport is false.
    ///
    /// **The offset is an argument because it cannot be read** (review v2 §2.3). This was
    /// `note_max(max, viewport)` and took the offset from the cell, which every caller then
    /// overwrote on the next line -- so the end was judged against the offset of the *previous*
    /// draw. Where the text follows the cursor (Block detail, the Queue, Trust) the two differ,
    /// and the draw that brought the last row on screen reported *not at the end*, with the draw
    /// after it correcting itself. No reader could see it, because the program asks about the end
    /// only for cards and cards call [`Self::fit`] -- but this is the one place that decides the
    /// fact, and it may not depend on the order of two calls.
    pub(crate) fn note(&self, offset: usize, max: usize, viewport: usize) {
        self.measured.set(true);
        self.offset.set(offset);
        self.max.set(max);
        self.viewport.set(viewport);
        self.settle_the_end(viewport > 0 && offset >= max);
    }

    /// **Where *"the last row is on screen"* is decided, and the only place** (review v1 §2.1).
    ///
    /// Both of the renderer's calls end here, so the foot line and the program's report are the
    /// same fact rather than two computations that agreed until a `u16` saturated. The latch
    /// follows it: once the end has been on screen it stays seen, which is
    /// [`Self::seen`](#structfield.seen)'s whole purpose.
    fn settle_the_end(&self, at_end: bool) {
        self.at_end.set(at_end);
        if at_end {
            self.seen.set(true);
        }
    }

    /// **How far one press of a page key moves this surface** (§4): the visible height less one
    /// row, so a line of context stays on screen and nothing is stepped over unread.
    ///
    /// **Never zero.** A surface no renderer has drawn knows no height, and a page that moved
    /// nothing would be a key that did nothing — so it is one row, which is what `↓` would have
    /// done.
    pub(crate) fn page(&self) -> usize {
        self.viewport.get().saturating_sub(1).max(1)
    }

    /// **The largest offset the last draw found**, for the key that goes to the end (§4).
    ///
    /// **Unclamped where nothing has been drawn**: `max` is 0 until a renderer writes it, and
    /// [`crate::viewports::Viewports::apply`] sets the offset past the end instead, exactly as it
    /// moves a row past the end — the next draw clamps it.
    pub(crate) fn largest_offset(&self) -> usize {
        self.max.get()
    }

    /// **Whether the confirm line may say it is ready** — see [`Self::seen`].
    pub(crate) fn seen_whole_card(&self) -> bool {
        self.seen.get()
    }

    /// Whether a renderer has laid this surface out — see [`Self::measured`].
    pub(crate) fn was_measured(&self) -> bool {
        self.measured.get()
    }

    /// Clamp the offset to a viewport of `viewport` rows over `rows` rows of text, and latch
    /// *"seen"* when the last row is among those on screen. Called by the renderer, once per draw.
    ///
    /// **`pub(crate)` so that a test of the offsets can use the real clamp** rather than a
    /// stand-in: since review v1 §2.1, *"at the end"* is what a draw measured and not a
    /// comparison anyone can make later, so a test that wants the answer a draw gives has to make
    /// a draw's call. [`crate::viewports::tests`] does.
    pub(crate) fn fit(&self, rows: usize, viewport: usize) -> usize {
        self.measured.set(true);
        let max = rows.saturating_sub(viewport);
        self.max.set(max);
        self.viewport.set(viewport);
        let offset = self.offset.get().min(max);
        self.offset.set(offset);
        // **Nothing saturates now**, so this is the question it reads as: are the rows from
        // `offset` on screen all the way to the last one? (review v1 §2.1)
        self.settle_the_end(viewport > 0 && offset + viewport >= rows);
        offset
    }
}

/// **What a panel's text is, before anything knows how wide it will be drawn** (RFC 060 decision 2).
///
/// Until RFC 060 every renderer wrapped its own prose to a constant — `PANEL_PROSE_WIDTH` and its
/// siblings — and handed [`Panel`] finished rows. [`centered`] then narrowed the panel to the
/// terminal, and the panel cut what the renderer had wrapped wider: RFC 024's *wrap, never clip* held
/// only at the width the renderer happened to pick, and broke at every width below it (RFC 060 F3).
///
/// **The fix is ownership.** A renderer says what its text *is* — a paragraph, prikk's quoted words, a
/// `label: value` row, a bullet — and the panel wraps it to the inner width it is finally drawn at.
/// No renderer can wrap for a panel again, because no renderer is told the width.
#[derive(Default, Clone)]
pub(crate) struct Body<'a> {
    items: Vec<Item<'a>>,
    /// Which items are the selection (RFC 061 decision 4) — every row they wrap to is drawn in
    /// reverse video, padded to the panel's width.
    selected: Vec<usize>,
}

/// **How much of the panel's inner width an item may use** (RFC 024 §2, kept by RFC 060).
///
/// Prose stops one column short of the border: a sentence flush against the box reads as if it were
/// cut. A *value* — an id, a path, a key — takes the whole inner width, because `block id: ` plus a
/// 64-hex id is exactly the inner width of a 78-wide card, and a gutter would fold it onto a second
/// row for no reader's benefit (`an_identifier_row_still_uses_the_last_inner_column`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Room {
    /// The whole inner width.
    Full,
    /// One column less, so prose never touches the border.
    Gutter,
}

/// One piece of a [`Body`], unwrapped.
#[derive(Clone)]
enum Item<'a> {
    /// An empty row.
    Blank,
    /// Word-wrapped prose, every row opening at `indent`. Counted in characters, as `text.rs` counts.
    Prose {
        text: String,
        indent: String,
        style: Style,
    },
    /// Repository content or a long value: never reflowed, and split evenly where it cannot fit
    /// (RFC 060 decision 4, through `text::wrap_verbatim`).
    Verbatim {
        text: String,
        indent: String,
        style: Style,
    },
    /// prikk's own words, with the quote bar on **every** row (RFC 026 Handoff C §1). One source line
    /// per `\n`, each wrapped on its own.
    Quoted {
        text: String,
        bar: Style,
        style: Style,
        /// Whether to word-wrap (prose) or split without reflowing (a path, a key).
        reflow: bool,
    },
    /// A row that opens with `first` and hangs its continuations at `hang` — a bullet, a key, a
    /// selectable label.
    Hanging {
        text: String,
        first: String,
        hang: String,
        first_style: Style,
        style: Style,
        room: Room,
    },
    /// A `label: value` row, whose value moves to a row of its own rather than being split beside the
    /// label (see [`labelled`]).
    Labelled {
        label: String,
        value: String,
        label_style: Style,
        value_style: Style,
    },
    /// A selectable row with a mark column — see [`Body::selectable_marked`].
    Marked {
        cursor: String,
        mark: String,
        cursor_style: Style,
        mark_style: Style,
        text: String,
        style: Style,
    },
    /// A row of several spans, each with its own style, **hard-split** across rows by
    /// [`crate::view::wrap_spans`] — the wrap for a row whose parts are columns and so cannot be
    /// wrapped as one string.
    Spans {
        spans: Vec<Span<'a>>,
        indent: String,
    },
    /// **The confirm line, in both of its forms** (RFC 060 decision 3).
    ///
    /// Which one is drawn cannot be decided by the renderer: it depends on whether the whole card
    /// fits, which only the panel knows once it has wrapped the text against the height it has. So
    /// the renderer gives both, and [`Panel::render`] picks — with no flicker on the first frame,
    /// which is what deciding from last frame's latch would have cost.
    ConfirmLine { ready: Line<'a>, not_yet: Line<'a> },
    /// A row that is one row **by construction** — a marker, a short key hint, a separator. Nothing
    /// wraps it, so the structural check (`text::record_overflow`) is what keeps one from growing past
    /// the panel unnoticed.
    Row(Line<'a>),
}

impl<'a> Body<'a> {
    /// An empty body.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// How many items are in it — the index a later [`Self::splice`] can aim at.
    pub(crate) fn len(&self) -> usize {
        self.items.len()
    }

    /// **How many rows this would draw at `width`.** For the few cards that must fit a list to a
    /// height budget: the budget is in rows, and an item can be several.
    pub(crate) fn count_rows(&self, width: usize) -> usize {
        self.clone().rows(width).len()
    }

    /// Insert finished rows at item index `at` — for a list spliced in after everything it must
    /// never displace has been laid out.
    pub(crate) fn splice(&mut self, at: usize, rows: Vec<Line<'a>>) {
        let at = at.min(self.items.len());
        self.items.splice(at..at, rows.into_iter().map(Item::Row));
    }

    /// An empty row.
    pub(crate) fn blank(&mut self) -> &mut Self {
        self.items.push(Item::Blank);
        self
    }

    /// A paragraph of prose, wrapped on whitespace, every row at `indent`.
    pub(crate) fn prose(&mut self, style: Style, indent: &str, text: impl AsRef<str>) -> &mut Self {
        self.items.push(Item::Prose {
            text: text.as_ref().to_string(),
            indent: indent.to_string(),
            style,
        });
        self
    }

    /// A value that must not be reflowed: a path, an id, a typed string.
    pub(crate) fn verbatim(
        &mut self,
        style: Style,
        indent: &str,
        text: impl AsRef<str>,
    ) -> &mut Self {
        self.items.push(Item::Verbatim {
            text: text.as_ref().to_string(),
            indent: indent.to_string(),
            style,
        });
        self
    }

    /// prikk's own words, quoted.
    pub(crate) fn quoted(&mut self, palette: &Palette, text: impl AsRef<str>) -> &mut Self {
        let bar = Style::default().fg(palette.warn);
        self.quoted_in(bar, Style::default().fg(palette.fg), true, text)
    }

    /// As [`Self::quoted`], with the bar's own colour and the choice of wrap: prikk's *lines* (a
    /// result card) are not reflowed, prikk's *sentences* (a refusal) are.
    pub(crate) fn quoted_in(
        &mut self,
        bar: Style,
        style: Style,
        reflow: bool,
        text: impl AsRef<str>,
    ) -> &mut Self {
        self.items.push(Item::Quoted {
            text: text.as_ref().to_string(),
            bar,
            style,
            reflow,
        });
        self
    }

    /// A row of **prose** opening with `first` and hanging at `hang` — a bullet, a key, a label.
    pub(crate) fn hanging(
        &mut self,
        first_style: Style,
        style: Style,
        first: &str,
        hang: &str,
        text: impl AsRef<str>,
    ) -> &mut Self {
        self.hanging_in(Room::Gutter, first_style, style, first, hang, text)
    }

    /// As [`Self::hanging`], for a **value** under a label: an id, a path, a key, which takes the
    /// whole inner width (see [`Room`]).
    pub(crate) fn hanging_value(
        &mut self,
        first_style: Style,
        style: Style,
        first: &str,
        hang: &str,
        text: impl AsRef<str>,
    ) -> &mut Self {
        self.hanging_in(Room::Full, first_style, style, first, hang, text)
    }

    fn hanging_in(
        &mut self,
        room: Room,
        first_style: Style,
        style: Style,
        first: &str,
        hang: &str,
        text: impl AsRef<str>,
    ) -> &mut Self {
        self.items.push(Item::Hanging {
            text: text.as_ref().to_string(),
            first: first.to_string(),
            hang: hang.to_string(),
            first_style,
            style,
            room,
        });
        self
    }

    /// A `label: value` row.
    pub(crate) fn labelled(
        &mut self,
        label_style: Style,
        value_style: Style,
        label: impl AsRef<str>,
        value: impl AsRef<str>,
    ) -> &mut Self {
        self.items.push(Item::Labelled {
            label: label.as_ref().to_string(),
            value: value.as_ref().to_string(),
            label_style,
            value_style,
        });
        self
    }

    /// Everything in `other`, appended.
    pub(crate) fn extend(&mut self, other: Self) -> &mut Self {
        self.items.extend(other.items);
        self
    }

    /// A row that is one row by construction.
    pub(crate) fn row(&mut self, line: Line<'a>) -> &mut Self {
        self.items.push(Item::Row(line));
        self
    }

    /// The confirm line, in the form for a card that has been read to the end and the form for one
    /// that has not (RFC 060 decision 3).
    pub(crate) fn confirm_line(&mut self, ready: Line<'a>, not_yet: Line<'a>) -> &mut Self {
        self.items.push(Item::ConfirmLine { ready, not_yet });
        self
    }

    /// A row of several styled spans, hard-split across rows under `indent`.
    pub(crate) fn spans(&mut self, indent: &str, spans: Vec<Span<'a>>) -> &mut Self {
        self.items.push(Item::Spans {
            spans,
            indent: indent.to_string(),
        });
        self
    }

    /// **Mark the row just pushed as the selection** (RFC 061 decision 4), so every row it wraps to
    /// is drawn in reverse video and padded to the panel's width.
    pub(crate) fn select(&mut self) -> &mut Self {
        if let Some(last) = self.items.len().checked_sub(1) {
            self.selected.push(last);
        }
        self
    }

    /// A selectable row (RFC 024 §2): the cursor marker, then the label, hanging under the label.
    pub(crate) fn selectable(
        &mut self,
        palette: &Palette,
        selected: bool,
        text: impl AsRef<str>,
    ) -> &mut Self {
        let marker = crate::theme::marker(selected);
        let style = if selected {
            crate::theme::selected(palette)
        } else {
            Style::default().fg(palette.fg)
        };
        self.hanging(
            Style::default().fg(palette.accent),
            style,
            marker,
            "  ",
            text,
        );
        if selected {
            self.select();
        }
        self
    }

    /// A selectable row that also carries a **mark** (RFC 041 decision 1): two marker columns, then
    /// the label, hanging under the label.
    pub(crate) fn selectable_marked(
        &mut self,
        palette: &Palette,
        selected: bool,
        marked: bool,
        text: impl AsRef<str>,
    ) -> &mut Self {
        let cursor = crate::theme::marker(selected);
        let mark = if marked { "\u{25cf} " } else { "  " };
        let style = if selected {
            crate::theme::selected(palette)
        } else {
            Style::default().fg(palette.fg)
        };
        // The two markers share one span so the wrap can substitute them for a blank of the same
        // width; the mark's own colour is kept by drawing it as part of that span's prefix.
        self.items.push(Item::Marked {
            cursor: cursor.to_string(),
            mark: mark.to_string(),
            cursor_style: Style::default().fg(palette.accent),
            mark_style: Style::default().fg(palette.warn),
            text: text.as_ref().to_string(),
            style,
        });
        if selected {
            self.select();
        }
        self
    }

    /// **The rows, wrapped to `width`** — the inner width of the region the panel is finally drawn in,
    /// less its right gutter. The only place a panel's text learns how wide it is.
    fn rows(self, inner: usize) -> Vec<Line<'a>> {
        self.rows_marking(inner).0
    }

    /// As [`Self::rows`], and **where the confirm lines landed**: each index, with the row to put
    /// there once the card has been read to the end.
    fn rows_marking(self, inner: usize) -> (Vec<Line<'a>>, Vec<(usize, Line<'a>)>) {
        let full = inner.max(1);
        let gutter = inner.saturating_sub(1).max(1);
        let width = gutter;
        let mut out: Vec<Line<'a>> = Vec::new();
        let mut confirm_lines: Vec<(usize, Line<'a>)> = Vec::new();
        let selected = self.selected;
        for (index, item) in self.items.into_iter().enumerate() {
            // **Where this item's rows begin** (RFC 061 decision 4): one entry can wrap to several
            // rows, and the whole of a selected entry is reversed, not only its first row.
            let from = out.len();
            match item {
                Item::Blank => out.push(Line::from("")),
                Item::Prose {
                    text,
                    indent,
                    style,
                } => {
                    for row in wrap_indented(&text, width, &indent) {
                        out.push(Line::from(Span::styled(row, style)));
                    }
                }
                Item::Verbatim {
                    text,
                    indent,
                    style,
                } => {
                    for row in crate::text::wrap_verbatim(&text, full, &indent) {
                        out.push(Line::from(Span::styled(row, style)));
                    }
                }
                Item::Quoted {
                    text,
                    bar,
                    style,
                    reflow,
                } => {
                    for source in text.lines() {
                        // **The wrap width is the bar's own**: `QUOTE_BAR` and `QUOTE_INDENT` are the
                        // same four columns, so wrapping against the indent and substituting the bar
                        // afterwards cannot move a wrap point.
                        let rows = if reflow {
                            wrap_indented(source, gutter, QUOTE_INDENT)
                        } else {
                            crate::text::wrap_verbatim(source, full, QUOTE_INDENT)
                        };
                        for row in rows {
                            out.push(Line::from(vec![
                                Span::styled(QUOTE_BAR, bar),
                                Span::styled(
                                    row.get(QUOTE_INDENT.len()..)
                                        .unwrap_or_default()
                                        .to_string(),
                                    style,
                                ),
                            ]));
                        }
                    }
                }
                Item::Hanging {
                    text,
                    first,
                    hang,
                    first_style,
                    style,
                    room,
                } => {
                    // Wrapped against a blank of the same width as `first`, so the opening marker can
                    // be substituted for it without moving a wrap point — the quote bar's trick.
                    let pad = " ".repeat(first.chars().count());
                    let room = match room {
                        Room::Full => full,
                        Room::Gutter => gutter,
                    };
                    let rows = crate::view::wrap_hanging(&text, room, &pad, &hang);
                    for (index, row) in rows.into_iter().enumerate() {
                        if index == 0 {
                            let rest: String = row.chars().skip(first.chars().count()).collect();
                            out.push(Line::from(vec![
                                Span::styled(first.clone(), first_style),
                                Span::styled(rest, style),
                            ]));
                        } else {
                            out.push(Line::from(Span::styled(row, style)));
                        }
                    }
                }
                Item::Labelled {
                    label,
                    value,
                    label_style,
                    value_style,
                } => {
                    // A value, so the full inner width (see [`Room`]).
                    out.extend(labelled(&label, &value, full, label_style, value_style));
                }
                Item::Marked {
                    cursor,
                    mark,
                    cursor_style,
                    mark_style,
                    text,
                    style,
                } => {
                    let pad = " ".repeat(cursor.chars().count() + mark.chars().count());
                    // **Not reflowed**: a picker row's label is composed text whose own spacing
                    // places a tag beside a name (RFC 037 decision 4), and a word wrap would
                    // collapse that gap. Split evenly where it cannot fit, like any other value.
                    let rows = crate::text::wrap_verbatim(&text, full, &pad);
                    for (index, row) in rows.into_iter().enumerate() {
                        if index == 0 {
                            let rest: String = row.chars().skip(pad.chars().count()).collect();
                            out.push(Line::from(vec![
                                Span::styled(cursor.clone(), cursor_style),
                                Span::styled(mark.clone(), mark_style),
                                Span::styled(rest, style),
                            ]));
                        } else {
                            out.push(Line::from(Span::styled(row, style)));
                        }
                    }
                }
                Item::Spans { spans, indent } => {
                    // **The full inner width** (see [`Room`]): a composed row's parts are columns
                    // placed by the renderer, not a sentence — and a gutter would push a reason that
                    // fits today onto a second row, splitting a word there for one blank column.
                    out.extend(crate::view::wrap_spans(spans, full, &indent));
                }
                Item::ConfirmLine { ready, not_yet } => {
                    confirm_lines.push((out.len(), ready));
                    out.push(not_yet);
                }
                Item::Row(line) => out.push(line),
            }
            if selected.contains(&index) {
                for row in out.iter_mut().skip(from) {
                    *row = crate::theme::select_row(std::mem::take(row), full);
                }
            }
        }
        (out, confirm_lines)
    }
}

/// The shared prose-plus-actions panel every overlay of that shape renders through (RFC 024 §2).
///
/// # Why one shape, and why these two mechanisms together
///
/// **RFC 016 C2 found this defect once and fixed one instance.** `lines.len()` counts *logical* lines
/// while the widget draws *wrapped* rows, so a `+ N` headroom guess starves whichever region it
/// under-counts. C2 fixed `render_refusal` by anchoring the actions; the fix reached three of fourteen
/// renderers and eleven kept guessing, which is how seal's confirmation shipped three releases without
/// ever showing `Enter to confirm` (RFC 024 F1) and the commit prompt lost its footer (F2).
///
/// C2 had to choose anchoring over measuring, and was right to: `Paragraph::wrap` wraps inside the
/// widget and ratatui's `line_count` is behind an unstable feature, so the rendered height could not be
/// known. **RFC 023 F2 built [`crate::text::wrap_indented`]**, which wraps in stikk so `lines.len()` is
/// a fact. The two now compose, and this type uses both:
///
/// - **Measured** — callers wrap their prose with `wrap_indented` before building `prose`, so the
///   height this computes is exact rather than estimated.
/// - **Anchored** — `actions` is laid out at the bottom at its own exact height, so even a caller that
///   forgets to wrap loses *prose* rather than the affordance the overlay exists to offer.
///
/// # And when it still does not fit
///
/// A terminal can always be shorter than the content. Then the panel **says so** in its title —
/// `lines 1–18 of 24`, the same idiom the Glossary uses (RFC 024 §4: follow it, do not invent a second) (RFC 023 F2) — rather than clipping in silence.
/// That is assertion 1 of the gate in `tests.rs`: clipped-and-honest is fine, clipped-and-quiet is the
/// defect.
pub(crate) struct Panel<'a> {
    /// Title text, without the viewport indicator — this type appends that when it is needed.
    pub(crate) title: &'a str,
    /// Outer width; clamped to the terminal by [`centered`].
    pub(crate) width: u16,
    /// The body, **unwrapped** (RFC 060 decision 2): this type wraps it to the width it is drawn at.
    pub(crate) prose: Body<'a>,
    /// The affordances — footer, next-steps, prompt. **Never clipped while any row remains**, and
    /// wrapped here like the body.
    pub(crate) actions: Body<'a>,
    /// The block's style (`palette.fg` for ordinary overlays, `palette.warn` for refusals).
    pub(crate) style: Style,
    /// Where the body is scrolled to, and whether it has been read to the end (RFC 060 decision 3).
    pub(crate) scroll: &'a Scroll,
    /// **Whether this card offers a confirmation.** One that does and cannot show its pinned part
    /// with a row of text above it offers nothing at all: decision 3's fail-closed rule.
    pub(crate) confirms: bool,
    /// The label colour, for the foot line that names the scroll key.
    pub(crate) dim: Style,
}

impl Panel<'_> {
    /// Render the panel centred in `area`.
    fn render(self, frame: &mut Frame, area: Rect) {
        // **The width the panel will really be**, which is what its text is wrapped to (RFC 060
        // decision 2): `centered` clamps the outer width to the terminal, two columns are the border,
        // and one is the right gutter — prose flush against the box edge reads as if it were cut.
        let outer = self.width.min(area.width);
        let inner_width = usize::from(outer.saturating_sub(2));
        let title = self.title;
        // The same name, kept for the height guard below, which runs after `title` is consumed.
        let title_text_for_cut = self.title;
        let prose = self.prose.rows(inner_width);
        let (actions, confirm_lines) = self.actions.rows_marking(inner_width);
        crate::text::record_overflow(title.trim(), &prose, inner_width);
        crate::text::record_overflow(title.trim(), &actions, inner_width);

        let mut actions = actions;
        let actions_height = u16::try_from(actions.len()).unwrap_or(u16::MAX);
        let prose_len = u16::try_from(prose.len()).unwrap_or(u16::MAX);
        // Exact, not estimated: `prose` is already wrapped, so this is the height that fits
        // everything, with one row for the foot line where one is needed.
        let wanted = prose_len.saturating_add(actions_height).saturating_add(2);
        let region = centered(self.width, wanted.min(area.height), area);

        let inner_height = region.height.saturating_sub(2);

        // The actions keep their exact height; prose takes what is left. When even the actions do not
        // fit, they take everything — losing the last affordance is worse than losing all prose, and
        // this is the direction C2's rule points.
        let actions_area_height = actions_height.min(inner_height);
        let room_for_text = inner_height.saturating_sub(actions_area_height);
        // **One foot line, only while something is hidden** (RFC 060 decision 3), on its own row
        // below the text and above the pinned actions. It costs the text a row, so it is decided
        // before the text's own height is.
        let foot_needed = room_for_text < prose_len;
        let prose_area_height = if foot_needed {
            room_for_text.saturating_sub(1)
        } else {
            room_for_text
        };

        // **Fail closed** (RFC 060 decision 3). A card that offers a confirmation and cannot show its
        // pinned part above one row of text offers nothing: the reader would be pressing Enter on a
        // consequence they cannot see. It says so, and only `Esc` works.
        if self.confirms && prose_area_height == 0 {
            let mut body = Body::new();
            body.prose(self.style, "  ", stikk_core::MAKE_THE_WINDOW_BIGGER);
            let rows = body.rows(inner_width);
            let esc = vec![Line::from(Span::styled("  Esc: close", self.dim))];
            let height = u16::try_from(rows.len() + esc.len())
                .unwrap_or(u16::MAX)
                .saturating_add(2);
            let region = centered(self.width, height.min(area.height), area);
            let block = Block::default()
                .borders(Borders::ALL)
                .title(crate::title::Title::of(title.trim()).render(outer))
                .style(self.style);
            frame.render_widget(Clear, region);
            let inner = block.inner(region);
            frame.render_widget(block, region);
            let [body_area, esc_area] = Layout::vertical([
                Constraint::Min(1),
                Constraint::Length(u16::try_from(esc.len()).unwrap_or(1)),
            ])
            .areas(inner);
            frame.render_widget(Paragraph::new(rows), body_area);
            frame.render_widget(Paragraph::new(esc), esc_area);
            return;
        }

        // The scroll, clamped by the one thing that knows the height — which is also where
        // *"seen to the end"* is latched.
        let offset = self.scroll.fit(prose.len(), usize::from(prose_area_height));
        // **Now that the card knows what fits, the confirm line can say the truth** (RFC 060
        // decision 3) — in the same frame, so the affordance never flickers.
        if self.scroll.seen_whole_card() {
            for (at, ready) in confirm_lines {
                if let Some(slot) = actions.get_mut(at) {
                    *slot = ready;
                }
            }
        }
        let last = offset + usize::from(prose_area_height);

        // **The one title builder** (RFC 060 review v1 C1): the position is never cut, and an
        // overlay's title never names the scroll key — the foot line below does.
        let position =
            crate::title::Position::of(offset, usize::from(prose_area_height), prose.len());
        let title = crate::title::Title::of(title.trim())
            .position(position)
            .render(outer);
        // **And no row of prose is left below the area in silence** (RFC 060 Handoff C §2). The
        // actions are anchored at the bottom and are never hidden, so only the prose can be.
        crate::text::record_cut(
            title_text_for_cut.trim(),
            prose.len(),
            usize::from(prose_area_height),
            position.is_some(),
        );
        let _ = last;
        if foot_needed {
            // **Which key**, said once, in the label colour: down while there is more below, and up
            // once there is not.
            let hint = if self.scroll.at_end() {
                "  \u{2191} more above"
            } else {
                "  \u{2193} more below"
            };
            actions.insert(0, Line::from(Span::styled(hint, self.dim)));
        }

        let block = Block::default()
            .borders(Borders::ALL)
            .title(title)
            .style(self.style);
        frame.render_widget(Clear, region);
        let inner = block.inner(region);
        frame.render_widget(block, region);
        let [prose_area, actions_area] = Layout::vertical([
            Constraint::Length(prose_area_height),
            Constraint::Length(
                u16::try_from(actions.len())
                    .unwrap_or(u16::MAX)
                    .min(inner_height),
            ),
        ])
        .areas(inner);
        // **Sliced, not scrolled** (review v1 §2.1) — this is the card a commit's every changed
        // file is drawn on, so it is the one that outgrew a `u16`.
        frame.render_widget(
            Paragraph::new(crate::text::rows_from(prose, offset)),
            prose_area,
        );
        frame.render_widget(Paragraph::new(actions), actions_area);
    }
}

/// The shared list panel: a fixed header, a scrollable list, and a window that follows the cursor
/// (RFC 024 §3/F5).
///
/// The sibling of [`Panel`] for the other overlay shape. Where `Panel`'s rule is *whatever runs out of
/// room is prose, never an action*, this one's is **whatever runs out of room is not the selection**:
/// the window moves to keep the cursor on screen, and the title says how much of the list is showing.
///
/// `render_ref_picker` had neither. It drew from row zero and clipped, so with forty refs at 80×24 a
/// user holding ↓ watched nothing move while the selection travelled somewhere invisible — shipped
/// that way since 0.1.0.
pub(crate) struct ListPanel<'a> {
    /// Title text, without the viewport indicator.
    pub(crate) title: &'a str,
    /// Outer width.
    pub(crate) width: u16,
    /// Rows pinned above the list — a filter prompt, a separator. Never scrolled out of view.
    pub(crate) header: Body<'a>,
    /// The list itself, one entry per row **before wrapping**: an entry too long for the panel
    /// continues on a row of its own rather than being cut (RFC 060 decision 2).
    pub(crate) items: Vec<Body<'a>>,
    /// The selected index into `items`, when this list has a selection.
    pub(crate) cursor: Option<usize>,
    /// The block's style.
    pub(crate) style: Style,
}

impl ListPanel<'_> {
    fn render(self, frame: &mut Frame, area: Rect) {
        // As [`Panel::render`]: the width the panel will really be, less border and gutter.
        let outer = self.width.min(area.width);
        let inner_width = usize::from(outer.saturating_sub(2));
        let title_text = self.title;
        let header = self.header.rows(inner_width);
        // **One entry can be several rows.** The window below moves in rows, and keeps every row of
        // the selected entry on screen — a selection half off the bottom is the fault `window_start`
        // exists to prevent, and wrapping made an entry taller than one row.
        let entries: Vec<Vec<Line>> = self
            .items
            .into_iter()
            .map(|item| item.rows(inner_width))
            .collect();
        let rows: Vec<Line> = entries.iter().flatten().cloned().collect();
        crate::text::record_overflow(title_text.trim(), &header, inner_width);
        crate::text::record_overflow(title_text.trim(), &rows, inner_width);

        let header_len = u16::try_from(header.len()).unwrap_or(u16::MAX);
        let items_len = u16::try_from(rows.len()).unwrap_or(u16::MAX);
        let wanted = header_len.saturating_add(items_len).saturating_add(2);
        let region = centered(self.width, wanted.min(area.height), area);

        let inner_height = region.height.saturating_sub(2);
        // The header is chrome the list is read *through* — a filter box the user is typing into, above
        // all else. It keeps its rows; the list takes what remains.
        let header_height = header_len.min(inner_height);
        let viewport = inner_height.saturating_sub(header_height);

        // The selected entry's **last** row is what has to be on screen, so a two-row entry does not
        // hang half off the bottom.
        let anchor = self.cursor.map(|cursor| {
            entries
                .iter()
                .take(cursor + 1)
                .map(Vec::len)
                .sum::<usize>()
                .saturating_sub(1)
        });
        let start = anchor.map_or(0, |anchor| {
            window_start(rows.len(), anchor, usize::from(viewport))
        });
        let end = (start + usize::from(viewport)).min(rows.len());
        let visible: Vec<Line> = rows
            .get(start..end)
            .map(<[Line]>::to_vec)
            .unwrap_or_default();

        // The one title builder (RFC 060 review v1 C1); the window moves in rows, so the position is
        // the rows it shows.
        let position = (items_len > viewport).then_some(crate::title::Position {
            first: start + 1,
            last: end,
            total: rows.len(),
        });
        let title = crate::title::Title::of(title_text.trim())
            .position(position)
            .render(outer);
        // **And no entry is left below the area in silence** (RFC 060 Handoff C §2).
        crate::text::record_cut(
            title_text.trim(),
            rows.len(),
            usize::from(viewport),
            position.is_some(),
        );

        let block = Block::default()
            .borders(Borders::ALL)
            .title(title)
            .style(self.style);
        frame.render_widget(Clear, region);
        let inner = block.inner(region);
        frame.render_widget(block, region);
        let [header_area, list_area] = Layout::vertical([
            Constraint::Length(header_height),
            Constraint::Length(viewport),
        ])
        .areas(inner);
        frame.render_widget(Paragraph::new(header), header_area);
        frame.render_widget(Paragraph::new(visible), list_area);
    }
}

/// A `label: value` row, wrapped so a long value continues on the next row instead of being cut off at
/// the border.
///
/// [`Panel`] does not wrap — that is what makes its height exact — so anything it is handed must
/// already fit. Most prose goes through [`wrap_indented`] directly; this exists for the two-span rows
/// where a dim label introduces an accented value, because those cannot be wrapped as one string
/// without losing the distinction. A 64-hex block id under a `heads/main RefState:` label is 87
/// columns, which is where this was needed: `Paragraph::wrap` used to fold it and the switch to exact
/// sizing would otherwise have truncated it.
///
/// A value that does not fit beside its label **moves to its own row whole** rather than being split
/// across the label's remaining columns. That is what `Paragraph::wrap` did here before, and it is the
/// right behaviour for prikk's identifiers: a 64-hex id broken at column 53 is two fragments a reader
/// has to reassemble, while the same id alone on the next row can be read and compared in one glance.
/// (`stikk-tui`'s own test asserted exactly that — 64 contiguous characters on screen — and caught this
/// when the first version of this helper split them.) Only a value too long for a whole row of its own
/// wraps at all.
fn labelled<'a>(
    label: &str,
    value: &str,
    width: usize,
    label_style: Style,
    value_style: Style,
) -> Vec<Line<'a>> {
    let head = format!("  {label}");
    let beside = width.saturating_sub(head.chars().count());
    if value.chars().count() <= beside {
        return vec![Line::from(vec![
            Span::styled(head, label_style),
            Span::styled(value.to_string(), value_style),
        ])];
    }
    let mut out = vec![Line::from(Span::styled(head, label_style))];
    for row in wrap_indented(value, width, "  ") {
        out.push(Line::from(Span::styled(row, value_style)));
    }
    out
}

/// The first row a list should draw so that `cursor` is on screen (RFC 024 F5).
///
/// `render_ref_picker` rendered from row zero and clipped: with forty refs at 80×24 the cursor could
/// travel past the fold while nothing on screen moved, and it has shipped that way since 0.1.0. A list
/// that cannot show you what is selected is worse than one that cannot show you everything, which is
/// why the gate's second assertion has no "or an indicator" clause.
///
/// Keeps the cursor on screen with the window moving as little as possible: scroll only when the cursor
/// would fall outside it.
fn window_start(total: usize, cursor: usize, viewport: usize) -> usize {
    if viewport == 0 || total <= viewport {
        return 0;
    }
    let cursor = cursor.min(total.saturating_sub(1));
    // Show the cursor with the rest of the window following it.
    cursor
        .saturating_sub(viewport.saturating_sub(1))
        .min(total - viewport)
}

/// **The text columns a panel of this outer width will have in `area`** — the same arithmetic
/// [`Panel::render`] does, in one place.
///
/// For the two helpers that must count their own rows against a height budget before the panel sees
/// them ([`declaration_lines`] and [`frozen_lines`]): they decide *what to show* from how many rows it
/// takes, which cannot be deferred to the panel. **It is the drawn width, never a constant**, so the
/// fault RFC 060 F3 found cannot come back through them.
fn panel_text_width(outer: u16, area: Rect) -> usize {
    usize::from(outer.min(area.width).saturating_sub(3))
}

/// A `width`×`height` rectangle centred within `area` (clamped to fit).
fn centered(width: u16, height: u16, area: Rect) -> Rect {
    let [h] = Layout::horizontal([Constraint::Length(width.min(area.width))])
        .flex(Flex::Center)
        .areas(area);
    let [v] = Layout::vertical([Constraint::Length(height.min(area.height))])
        .flex(Flex::Center)
        .areas(h);
    v
}

#[cfg(test)]
mod tests;

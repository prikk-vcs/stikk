//! **The Merge plan screen** (design FR-070; RFC 042), drawn to RFC 069's rules.
//!
//! prikk's own plan for merging one branch into another: the two branches, the baseline they
//! share, prikk's outcome word, and prikk's own lines verbatim.
//!
//! **A preview, and nothing more.** The merge itself is a writing card, which the desktop app does
//! not open yet (RFC 070's *What this RFC does not do*), so this screen has no action on it.

use iced::Element;
use stikk_core::MergePlanView;
use stikk_gui_design as design;
use stikk_gui_design::Tokens;

use super::facts::{fact, facts, heading, inside, named, said, sentences};
use crate::words::{Label, Say};
use crate::{Message, Stikk};

/// The screen.
pub fn view<'a>(
    view: &'a MergePlanView,
    _stikk: &'a Stikk,
    tokens: &Tokens,
) -> Element<'a, Message> {
    let mut rows = facts(tokens);
    rows = rows.push(heading(
        tokens,
        Say::MergeHeading,
        &[("from", &inside(&view.from)), ("into", &inside(&view.into))],
    ));
    // **prikk's own outcome word, verbatim** (`ER-02`): stikk does not translate it, because a
    // word prikk has and stikk has not would then read as one stikk recognised.
    rows = rows.push(design::body(
        tokens,
        Say::MergeOutcome.fill(&[("outcome", &inside(view.outcome.name()))]),
    ));
    // **And why it is not offered, where it is not** — core's own sentence about the outcome, not
    // this view's. prikk's plan says what the pair is; what stikk does about it is stikk's, and
    // the merge itself is a writing card this handoff does not open.
    if !view.outcome.is_confluent() {
        rows = rows.push(said(tokens, &stikk_core::not_confluent(view.outcome)));
    }
    // **prikk's own sentence for the next step** (RFC 076 decision 4, prikk ≥ 0.60): shown
    // verbatim under the prose rule and never matched on — its wording is not promised, and the
    // id stikk may branch on is `action`, which this screen does not need. Absent below 0.60,
    // where prikk's plan carries no such sentence.
    if let Some(next) = &view.next_step {
        rows = rows.push(fact(tokens, Label::NextStep, said(tokens, next)));
    }
    rows = rows.push(fact(tokens, Label::Baseline, named(tokens, &view.baseline)));
    rows = rows.push(design::line(tokens));
    match sentences(tokens, Label::Lines, &view.lines) {
        Some(lines) => rows = rows.push(lines),
        None => rows = rows.push(design::body(tokens, Say::ScreenEmpty.template())),
    }
    rows.into()
}

//! **The Verify screen** (design FR-100; RFC 040), drawn to RFC 069's rules.
//!
//! prikk's own verification report: its verdict, every condition it failed, every stage it ran, the
//! sessions it counted, and behind `v` its own fields.
//!
//! **A Verify screen *is* the report**, so prikk's words carry it: the verdict sentence, each
//! condition's id and message, each stage's status word. stikk adds the labels and nothing else.

use iced::Element;
use stikk_core::{Conditions, Showing, VerifyView};
use stikk_gui_design as design;
use stikk_gui_design::Tokens;

use super::facts::{fact, facts, heading, instead, lines, pieces, said, sentences};
use crate::words::{Label, Say};
use crate::{Message, Stikk};

/// The screen.
pub fn view<'a>(
    view: &'a VerifyView,
    raw: bool,
    rerunning: bool,
    _stikk: &'a Stikk,
    tokens: &Tokens,
) -> Element<'a, Message> {
    let mut rows = facts(tokens);
    let Some(checked) = view.checked() else {
        // Below the band: stikk's own voice about stikk's own limit (`C-T4d`).
        if let Some(reason) = view.unreported_reason() {
            rows = rows.push(instead(tokens, Label::Unreported, &reason));
        }
        return rows.into();
    };
    // **prikk's verdict, in prikk's own words**, and text-forward: the word is the signal, never a
    // colour alone (rule 3).
    rows = rows.push(heading(
        tokens,
        Say::VerifyHeading,
        &[("verdict", &stikk_core::text::inert(&checked.verdict()))],
    ));
    // **What the reader is looking at is core's claim** (Handoff C §3, B2). This screen said only
    // that a run was in flight and left the reader to guess whether the verdict above it was this
    // run's — it is the one before. No `_` arm.
    match Showing::of(rerunning) {
        Showing::ThePreviousVerdict => {
            rows = rows.push(design::meta(tokens, Say::VerifyRerunning.template()));
        }
        Showing::ThisRun => {}
    }
    if let Some(sessions) = checked.sessions_sentence() {
        rows = rows.push(fact(tokens, Label::Sessions, said(tokens, &sessions)));
    }
    rows = rows.push(design::line(tokens));

    // Every condition prikk reported, as core's pieces: the id is a name its tooling chose, the
    // message is prikk's prose.
    // **Whether anything failed is core's claim** (Handoff C §3, B1), and never nothing: silence
    // under a verdict can read as *nothing was checked*. No `_` arm.
    match checked.condition_claim() {
        Conditions::NoneFailed => {
            rows = rows.push(design::meta(tokens, Say::VerifyNoConditions.template()));
        }
        Conditions::Failed(_) => {
            let mut conditions = lines(tokens);
            for condition in &checked.conditions {
                conditions = conditions.push(pieces(tokens, &condition.row()));
            }
            rows = rows.push(fact(tokens, Label::Conditions, conditions.into()));
        }
    }

    // Every stage prikk ran, the same way.
    if checked.stages.is_empty() {
        rows = rows.push(design::body(tokens, Say::ScreenEmpty.template()));
    } else {
        let mut stages = lines(tokens);
        for stage in &checked.stages {
            stages = stages.push(pieces(tokens, &stage.row()));
        }
        rows = rows.push(fact(tokens, Label::Stages, stages.into()));
    }

    // prikk's own fields, behind the raw view's key.
    if raw && let Some(fields) = sentences(tokens, Label::Raw, &checked.raw) {
        rows = rows.push(design::line(tokens));
        rows = rows.push(fields);
    }
    rows.into()
}

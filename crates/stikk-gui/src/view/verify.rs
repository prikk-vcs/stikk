//! **The Verify screen** (design FR-100; RFC 040), drawn to RFC 069's rules.
//!
//! prikk's own verification report: its verdict, every condition it failed, every stage it ran, the
//! sessions it counted, and behind `v` its own fields.
//!
//! **A Verify screen *is* the report**, so prikk's words carry it: the verdict sentence, each
//! condition's id and message, each stage's status word. stikk adds the labels and nothing else.

use iced::Element;
use stikk_core::{Attached, Conditions, OtherWarnings, Showing, TempsFound, VerifyView};
use stikk_gui_design as design;
use stikk_gui_design::Tokens;

use super::facts::{fact, facts, heading, inside, instead, lines, named, pieces, said, sentences};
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

    // **And what prikk found wrong with publication trust** (RFC 077 §4, finding F-A). The
    // condition above says only *"repository has publication-trust issues"*: a reader was told
    // their repository failed and not what failed, while prikk's own `verify` named the damaged
    // chain and said how to get out of it. prikk's sentence, whole, with prikk's code beside it.
    if !checked.trust_issues.is_empty() {
        let mut issues = lines(tokens);
        for issue in &checked.trust_issues {
            let about = issue
                .object_id
                .as_deref()
                .map(|id| ("block", id))
                .or_else(|| issue.key_id.as_deref().map(|id| ("key", id)));
            issues = issues.push(design::body(
                tokens,
                match about {
                    None => Say::VerifyTrustIssue.fill(&[
                        ("code", &inside(&issue.code)),
                        ("message", &inside(&issue.message)),
                    ]),
                    Some((label, value)) => Say::VerifyTrustIssueAbout.fill(&[
                        ("code", &inside(&issue.code)),
                        ("message", &inside(&issue.message)),
                        ("label", &inside(label)),
                        ("value", &inside(value)),
                    ]),
                },
            ));
        }
        rows = rows.push(fact(tokens, Label::PublicationTrust, issues.into()));
    }

    // **And what prikk attached to the verdict without failing it** (RFC 076 decision 3): at 0.60
    // received history signed by a key this repository has not adopted is information beside a
    // sound verdict, not a failure, and a screen that drew only the verdict and the conditions
    // would say *sound* and *no failed condition* over history nothing has verified. The claim is
    // core's, the sentence under each row is prikk's own, and there is no `_` arm.
    let heading = match checked.attached() {
        Attached::Nothing => None,
        Attached::ReceivedHistory(count) => Some(
            Say::VerifyReceivedHistory
                .fill(&[("count", &stikk_core::text::inert(&count.to_string()))]),
        ),
        Attached::Publications(count) => Some(
            Say::VerifyPublicationsInFlight
                .fill(&[("count", &stikk_core::text::inert(&count.to_string()))]),
        ),
        Attached::Both(received, publications) => Some(Say::VerifyReceivedAndPublications.fill(&[
            ("received", &stikk_core::text::inert(&received.to_string())),
            (
                "publications",
                &stikk_core::text::inert(&publications.to_string()),
            ),
        ])),
    };
    if let Some(heading) = heading {
        let mut attached = lines(tokens);
        attached = attached.push(design::body(tokens, heading));
        for row in &checked.received {
            attached = attached.push(said(tokens, &row.message));
        }
        for row in &checked.publications {
            attached = attached.push(said(tokens, &row.message));
        }
        rows = rows.push(fact(tokens, Label::Attached, attached.into()));
    }

    // **And what prikk set aside** (RFC 084 decision 7): from prikk 0.66 a record only closed
    // branches reach, signed by a key that does not count here, is reported and the verdict stays
    // sound -- so this screen would have drawn *sound* over records prikk had just named. The count
    // is core's, the sentence under each row is prikk's own, and **the verdict is prikk's,
    // unchanged**.
    if !checked.set_aside.is_empty() {
        let mut aside = lines(tokens);
        aside = aside.push(design::body(
            tokens,
            Say::VerifySetAside.fill(&[(
                "count",
                &stikk_core::text::inert(&checked.set_aside.len().to_string()),
            )]),
        ));
        // **prikk's sentence alone** (amended 2026-12-14), as received history's is above: the
        // row this screen drew beside it named the record, the key and the closed branch a second
        // time, because prikk's own sentence names all three.
        for row in &checked.set_aside {
            aside = aside.push(said(tokens, &row.message));
        }
        rows = rows.push(fact(tokens, Label::SetAside, aside.into()));
    }

    // **And what prikk noted about a block that doesn't replay** (RFC 089 decision 3): from prikk
    // 0.71 such a block is noted and the repository passes, where 0.70 failed the verdict over the
    // same delivery -- so this screen would have drawn *sound* over the one thing prikk said about
    // it. The count is core's, and **the verdict is prikk's, unchanged**.
    //
    // **Two voices, and the window's own words for one of them.** prikk writes no sentence for a
    // note, so stikk's sentence is the catalog's (the GUI rules' i18n requirement) and prikk's
    // reason is drawn **under `Label::PrikkReported`** -- the label this app draws over prikk's
    // words everywhere else, and one stikk's own words are never under (`ER-02`, `C-T2b`). No `_`
    // arm.
    if !checked.not_replayed.is_empty() {
        let mut noted = lines(tokens);
        noted = noted.push(design::body(
            tokens,
            Say::VerifyNotReplayed.fill(&[(
                "count",
                &stikk_core::text::inert(&checked.not_replayed.len().to_string()),
            )]),
        ));
        for row in &checked.not_replayed {
            let says = match row.reach {
                stikk_prikk::ReachedBy::Received => Say::VerifyNotReplayedReceived,
                stikk_prikk::ReachedBy::Nothing => Say::VerifyNotReplayedNothing,
            };
            noted = noted.push(design::body(
                tokens,
                says.fill(&[("id", &inside(&row.short_id))]),
            ));
            // **prikk's reason, under the label that says whose words it is**, and whole.
            noted = noted.push(design::meta(tokens, Label::PrikkReported.word()));
            noted = noted.push(said(tokens, &row.reason));
        }
        rows = rows.push(fact(tokens, Label::NotReplayed, noted.into()));
    }

    // **And the temporary files prikk warned about** (RFC 077 decision 3): prikk 0.61 reports the
    // debris an atomic replace left and leaves the verdict sound, so this screen would have drawn
    // *sound* over files prikk had just named. The claim is core's, the paths are prikk's, and
    // **no action is offered** -- removing files inside `.prikk/` is not stikk's to do, so prikk's
    // own way out is named as words. No `_` arm.
    let count = |n: usize| stikk_core::text::inert(&n.to_string());
    let temps = match checked.temps_found() {
        TempsFound::Nothing => None,
        TempsFound::Stale(n) => Some(Say::VerifyStaleTemps.fill(&[("count", &count(n))])),
        TempsFound::CannotJudge(n) => {
            Some(Say::VerifyUnjudgeableTemps.fill(&[("count", &count(n))]))
        }
        TempsFound::Both(stale, cannot) => {
            Some(Say::VerifyTempsBoth.fill(&[("stale", &count(stale)), ("cannot", &count(cannot))]))
        }
    };
    if let Some(heading) = temps {
        let mut found = lines(tokens);
        found = found.push(design::body(tokens, heading));
        for row in &checked.temps.stale {
            found = found.push(named(tokens, &row.path));
        }
        for row in &checked.temps.unjudgeable {
            found = found.push(design::body(
                tokens,
                Say::VerifyTempRow.fill(&[
                    ("path", &inside(&row.path)),
                    ("why", &inside(why_not_judged(row.reason))),
                ]),
            ));
        }
        found = found.push(design::meta(
            tokens,
            Say::VerifyTempsWayOut.fill(&[
                ("plan", &inside(stikk_core::REMOVE_STALE_TEMPS_PLAN)),
                ("command", &inside(stikk_core::REMOVE_STALE_TEMPS)),
            ]),
        ));
        rows = rows.push(fact(tokens, Label::TempFiles, found.into()));
    }

    // **And how many warnings prikk printed that this screen does not draw** (RFC 078 decision
    // 4): prikk counts every kind and leaves the verdict sound, so Verify drew *sound* alone over
    // 19 kinds at 0.63. **The claim is core's, the number is prikk's,** and no kind is worded
    // here. No `_` arm.
    match checked.other_warnings() {
        OtherWarnings::Nothing => {}
        OtherWarnings::Printed(n) => {
            rows = rows.push(fact(
                tokens,
                Label::OtherWarnings,
                design::body(
                    tokens,
                    Say::VerifyOtherWarnings.fill(&[
                        ("count", &stikk_core::text::inert(&n.to_string())),
                        ("command", &inside(stikk_core::SHOW_PRIKK_WARNINGS)),
                    ]),
                )
                .into(),
            ));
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

/// **Why prikk could not judge a temporary file's writer, in stikk's words** (RFC 077 decision 3).
///
/// prikk's JSON gives an id here and no sentence -- the prose is in its text output, which stikk
/// does not read -- so this is stikk's own wording of prikk's closed set, matched with no `_` arm:
/// a reason prikk adds is refused by the reader, never worded by a guess here. The terminal's
/// `why_not_judged` says the same of each; one claim, two front ends, each in its own voice.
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

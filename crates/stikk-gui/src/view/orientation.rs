//! **The Orientation screen** (design VW-01, FR-002), drawn to RFC 069's rules.
//!
//! The same facts, in the same order, in the same words as the terminal's own Orientation (rule
//! 11): prikk's version and support, the session's capability, signing readiness, the queue, a
//! torn tail, prikk's current branch, and `heads/main`. **Every repository-sourced string goes
//! through [`stikk_core::text`]** (threat model C-T2a), and every id, ref and path is isolated
//! by the design crate (rule 12).
//!
//! **One row is the desktop's own:** which preset is drawing, and who decided. It is the
//! counterpart of the terminal's `colours` row (RFC 059 decision 10) — the one row that says
//! nothing about the repository, and the first thing to ask about when a user says the window
//! looks wrong.

use iced::Element;
use iced::widget::Column;
use stikk_app::OrientationState;
use stikk_core::text::{identifier, inert};
use stikk_core::{OrientationView, PrikkSupport, SigningClaim, SigningWords};
use stikk_gui_design as design;
use stikk_gui_design::Tokens;
use stikk_model::CurrentBranch;

use crate::text::name;
use crate::theme::Source;
use crate::words::{Label, Say};
use crate::{Message, Stikk, view};

/// The screen.
pub fn view<'a>(
    state: &'a OrientationState,
    stikk: &'a Stikk,
    tokens: &Tokens,
) -> Element<'a, Message> {
    match state {
        OrientationState::Loading => design::body(
            tokens,
            Say::LoadingScreen.fill(&[("screen", "orientation")]),
        )
        .into(),
        // prikk's own message, verbatim (NFR-I03), under the prose rule.
        OrientationState::Failed(said) => design::body(tokens, inert(said)).into(),
        OrientationState::Loaded(loaded) => loaded_view(loaded, stikk, tokens),
    }
}

fn loaded_view<'a>(
    loaded: &'a OrientationView,
    stikk: &'a Stikk,
    tokens: &Tokens,
) -> Element<'a, Message> {
    let mut rows = Column::new().spacing(tokens.spacing.sm);

    // prikk's version line is prose — prikk's own sentence, not an identifier — beside stikk's own
    // word about whether this version is one it validated.
    rows = rows.push(view::row(
        tokens,
        Label::Prikk.word(),
        iced::widget::column![
            design::body(tokens, inert(&loaded.prikk_version)),
            design::meta(tokens, support(loaded)),
        ]
        .spacing(tokens.spacing.xs)
        .into(),
    ));
    rows = rows.push(view::row(
        tokens,
        Label::Capability.word(),
        design::body(tokens, loaded.capability.name()).into(),
    ));
    rows = rows.push(view::row(
        tokens,
        Label::Signing.word(),
        design::body(tokens, signing(loaded)).into(),
    ));
    rows = rows.push(view::row(
        tokens,
        Label::Queued.word(),
        queued(loaded, tokens),
    ));
    // RFC 034 §7: a checkout or branch switch that stopped part-way. **A state of the repository,
    // not an error** — the lead-in is stikk's, and each route is prikk's own command, shown whole
    // and wrapped rather than clipped, because a clipped command is worse than none.
    //
    // **The lead-in fits the number of routes, and core decides which** (RFC 078 decision 2):
    // prikk 0.63 sends the one command the marker names, where it sent two. This screen words
    // nothing itself, exactly as the terminal's Orientation view does not.
    if let Some(routes) = &loaded.interrupted_materialization {
        let mut lines = Column::new().spacing(tokens.spacing.xs).push(design::body(
            tokens,
            Say::Interrupted.fill(&[("sentence", stikk_core::interrupted_lead_in(routes))]),
        ));
        for route in routes {
            lines = lines.push(design::identifier(tokens, &identifier(route)));
        }
        rows = rows.push(view::row(tokens, Label::Interrupted.word(), lines.into()));
    }
    if loaded.trailing_partial_wal_bytes != 0 {
        rows = rows.push(view::row(
            tokens,
            Label::Warning.word(),
            design::body(
                tokens,
                Say::TornTail.fill(&[("bytes", &loaded.trailing_partial_wal_bytes.to_string())]),
            )
            .into(),
        ));
    }
    rows = rows.push(branch(loaded, tokens));
    let main = match &loaded.main_ref_state {
        Some(id) => design::identifier(tokens, &identifier(id)),
        None => design::body(tokens, Say::Unpublished.template()),
    };
    rows = rows.push(view::row(tokens, Label::HeadsMain.word(), main.into()));
    rows = rows.push(view::row(
        tokens,
        Label::Drawing.word(),
        design::meta(tokens, drawing(stikk)).into(),
    ));
    rows.into()
}

/// **Whether stikk validated this prikk**, in stikk's own words.
///
/// The range has two ends that behave differently (RFC 009 decisions 6–7): below the floor stikk
/// degrades to read-only; above the validated ceiling it still runs, and says so rather than
/// asserting a validation it has not done. **The ceiling's number is never written here** — it
/// comes from the view, which reads `stikk_prikk`'s own constant.
fn support(loaded: &OrientationView) -> String {
    // **The claim is core's** (Handoff C §3, A3), and the order the two flags are asked in with
    // it: asking `prikk_validated` first would report a prikk below the floor as merely
    // unvalidated. No `_` arm.
    match loaded.support() {
        PrikkSupport::OutsideTheRange => Say::PrikkUnsupported.template().to_string(),
        PrikkSupport::NotValidated(through) => Say::PrikkUnvalidated.fill(&[("through", &through)]),
        PrikkSupport::Supported => Say::PrikkSupported.template().to_string(),
    }
}

/// **Signing readiness, presence only** — never key material (design C-I1).
///
/// **Each claim is core's and each wording is the table's** (Handoff C §3, A1): the roles and a
/// read-only session join with the fact separator, as the terminal's row does, and each note
/// follows on an em dash.
fn signing(loaded: &OrientationView) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut notes: Vec<&'static str> = Vec::new();
    let mut filled: Vec<String> = Vec::new();
    for claim in loaded.signing_claims() {
        match claim {
            SigningClaim::Author(words) => {
                parts.push(Say::SigningAuthor.fill(&[("words", role_words(words))]));
            }
            SigningClaim::Maintainer(words) => {
                parts.push(Say::SigningMaintainer.fill(&[("words", role_words(words))]));
            }
            SigningClaim::ReadOnly => parts.push(Say::SigningReadOnly.template().to_string()),
            // Named cause, named fix. The band is one prikk version wide and has a remedy, so
            // saying only "unknown" would be honest and useless.
            SigningClaim::WhyUnknown => notes.push(Say::SigningUnverifiable.template()),
            // RFC 026 §4: the variable is set, this prikk ignores it, and it is not what will sign.
            SigningClaim::StaleSeed => notes.push(Say::SigningStaleSeed.template()),
            // **Core's sentence, with the id under the identifier rule and its isolates** (RFC 090
            // decision 2). Held as an owned note, because this one is filled rather than a bare
            // template -- the only part of it the window chooses is where it goes.
            SigningClaim::AuthorRetired => {
                if let Some(key_id) = loaded.retired_author_key_id.as_deref() {
                    filled.push(Say::SigningAuthorRetired.fill(&[(
                        "sentence",
                        &crate::text::composed(&stikk_core::author_retired_sentence(key_id)),
                    )]));
                }
            }
        }
    }
    // **Joined, never formatted** (rule 13's check): each part is a whole template and the
    // separator is one too, so nothing here assembles a sentence.
    let mut text = String::new();
    for part in parts {
        if !text.is_empty() {
            text.push(' ');
            text.push_str(Say::FactSeparator.template());
            text.push(' ');
        }
        text.push_str(&part);
    }
    for note in notes {
        text.push(' ');
        text.push_str(Say::NoteSeparator.template());
        text.push(' ');
        text.push_str(note);
    }
    // The filled notes, on the same separator: a sentence with a value in it joins the row exactly
    // as a fixed one does (RFC 090 decision 2).
    for note in filled {
        text.push(' ');
        text.push_str(Say::NoteSeparator.template());
        text.push(' ');
        text.push_str(&note);
    }
    text
}

/// **One role's claim, in this front end's words** (Handoff C §3, A1).
///
/// The claim is core's ([`stikk_core::SigningWords`]); the words are the table's (rule 13).
/// **Matched exhaustively, with no `_` arm**, so a claim added to core fails to compile here.
///
/// Reachable as `words_for` for rule 11's fact list, which builds what this screen must draw from
/// the view and so needs the same mapping — read from here rather than written down twice.
#[cfg(test)]
pub(crate) fn words_for(words: SigningWords) -> &'static str {
    role_words(words)
}

fn role_words(words: SigningWords) -> &'static str {
    match words {
        SigningWords::NotReady => Say::SigningNotReady.template(),
        SigningWords::PresentUnverified => Say::SigningPresentUnverified.template(),
        SigningWords::PresentAdoptionUnknown => Say::SigningPresentAdoptionUnknown.template(),
        SigningWords::CannotTell => Say::SigningCannotTell.template(),
        SigningWords::Ready => Say::SigningReady.template(),
        SigningWords::ReadyNotYetBound => Say::SigningReadyNotYetBound.template(),
        SigningWords::PresentNotAdopted => Say::SigningPresentNotAdopted.template(),
        SigningWords::PresentMismatch => Say::SigningPresentMismatch.template(),
    }
}

/// The queue's depth, and the ref it targets when prikk reports one.
fn queued<'a>(loaded: &'a OrientationView, tokens: &Tokens) -> Element<'a, Message> {
    let mut lines = Column::new()
        .spacing(tokens.spacing.xs)
        .push(design::body(tokens, loaded.queued_patches.to_string()));
    if let Some(target) = &loaded.queued_target {
        lines = lines.push(design::meta(
            tokens,
            Say::QueuedTargeting.fill(&[("ref", &name(target))]),
        ));
    }
    lines.into()
}

/// prikk's current branch: an unresolved answer is a sentence, not a name (RFC 057 decision 3).
///
/// **A closed one is named like any other, and said to be closed** (RFC 084 decision 2): it is the
/// branch the reader is on, and every read goes on reading it. The row's own words are the
/// catalog's; the sentence under it is core's, the one Commit, Seal and Undo answer with, so the
/// reader meets one wording for one fact. **No second sentence of this view's own.**
fn branch<'a>(loaded: &'a OrientationView, tokens: &Tokens) -> Element<'a, Message> {
    match &loaded.current_branch {
        CurrentBranch::Unresolved(said) => view::row(
            tokens,
            Label::Branch.word(),
            design::body(tokens, inert(said)).into(),
        ),
        CurrentBranch::Branch(branch) => view::row(
            tokens,
            Label::Branch.word(),
            iced::widget::column![
                design::identifier(tokens, &identifier(branch.as_str())),
                design::meta(tokens, Say::CurrentBranch.template()),
            ]
            .spacing(tokens.spacing.xs)
            .into(),
        ),
        CurrentBranch::Closed(branch) => view::row(
            tokens,
            Label::Branch.word(),
            iced::widget::column![
                design::identifier(tokens, &identifier(branch.as_str())),
                design::meta(tokens, Say::CurrentBranchClosed.template()),
                design::body(
                    tokens,
                    stikk_core::no_write_onto_a_closed_branch(branch.as_str(), loaded.prikk_minor),
                ),
            ]
            .spacing(tokens.spacing.xs)
            .into(),
        ),
        CurrentBranch::NotReported => view::row(
            tokens,
            Label::Branch.word(),
            design::body(tokens, Say::Unpublished.template()).into(),
        ),
    }
}

/// **Which preset is drawing, and who decided** (rule 3).
fn drawing(stikk: &Stikk) -> String {
    let choice = stikk.theme_choice();
    let source = match choice.source() {
        // **A desktop that asks for more contrast says so in the row** (RFC 085 §5.6): the level
        // it chose is the one thing a reader cannot tell from the preset's name alone, because
        // the same `hc_light` is reachable from their own configuration.
        Source::Desktop {
            more_contrast: true,
        } => Say::DrawingFollowsWithContrast,
        Source::Desktop {
            more_contrast: false,
        } => Say::DrawingFollows,
        Source::Configured => Say::DrawingChosen,
        Source::ConfiguredLevelOnly => Say::DrawingChosenLevel,
        // **A desktop that asked for neither is not a desktop with a setting** (RFC 092 decision
        // 4). What the row said before was true of a desktop that answered and false of one that
        // did not, and a reader cannot tell the two apart from the preset's name.
        Source::DesktopAskedForNeither => Say::DrawingFollowsNothingAsked,
    };
    Say::Drawing.fill(&[
        ("preset", stikk.preset().name()),
        ("source", source.template()),
    ])
}

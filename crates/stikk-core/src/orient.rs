//! The orientation operation (design VW-01, FR-002; use case UC-01).
//!
//! When a session opens a repository, orientation is what it shows first: the prikk version and
//! whether it is supported, the repository's queue depth and worktree marker, and — derived from
//! signing readiness — what this session is capable of. It is read-only and needs no signing.
//!
//! This is the shape every operation follows: gather from the seam, derive a view-model, hand it up.
//! The frontends render the view-model; they do not compute it.

use std::path::Path;

use stikk_model::{Binding, Capability, Readiness, Result, RoleReadiness};

use crate::Piece;
use stikk_prikk::Prikk;

/// The lowest prikk version where a commit message actually persists (schema 4, upstream RFC 123;
/// RFC 015 F2) rather than being validated and discarded (`UD-01`, retired at this version). Named
/// here rather than on `stikk_prikk::Version` itself: that type's own floor/ceiling
/// (`SUPPORTED_MIN_MINOR`/`VALIDATED_MAX_MINOR`) are about what stikk has validated *its own parsing*
/// against, a different question from what a specific prikk release does with a message.
const MESSAGES_PERSIST_MIN: (u32, u32, u32) = (0, 32, 0);

/// **stikk's lead-in over prikk's routes out of an interrupted materialization** (RFC 057
/// decision 2, RFC 078 decision 2), where each route gets **a row of its own** — the Orientation
/// view.
///
/// `status-report-v1` gives the routes as a list and no sentence at all, so the framing is
/// stikk's. **The routes themselves are prikk's**, carried verbatim beneath this, one per row.
///
/// **The lead-in fits the number of routes, and the count decides it here** (RFC 078 decision 2).
/// prikk 0.63 made `interrupted_materialization.routes` hold **the one command the marker names**,
/// where it held two: *"… then run one of:"* above a single command invited the reader to choose
/// between one thing. **Every prikk version goes through this**, because the count decides it and
/// not the version — 0.63 still sends two where the marker names no target, and an older prikk
/// sends two on the current branch.
///
/// **This is a function, not two constants, so a caller cannot pick the wrong one.** It replaces
/// `INTERRUPTED_MATERIALIZATION` (RFC 078: Breaking, and named as such), whose value a front end
/// had to use without knowing how many routes it was about to draw.
///
/// A surface that cannot give each route a row wants [`interrupted_sentence`] instead, which takes
/// the same list.
#[must_use]
pub fn interrupted_lead_in(routes: &[String]) -> &'static str {
    if routes.len() == 1 {
        "A checkout or branch switch stopped part-way. Move aside any file it named, then run:"
    } else {
        "A checkout or branch switch stopped part-way. Move aside any file it named, then run one \
         of:"
    }
}

/// **The same fact as one sentence**, for a card that cannot give each route a row (review v1).
///
/// **The routes are delimited, because they are commands the reader is meant to copy.** A
/// confirmation card's text goes through `wrap_indented`, which splits on whitespace, so a line
/// break between two routes cannot survive it and *"… then run one of: prikk checkout
/// --patch-materialize --ref heads/main prikk branch switch heads/main"* leaves no way to tell
/// where the first command ends. Each route is wrapped in backticks, as stikk's other sentences
/// quote a command, and they are joined with *"or"* — prikk's own conjunction in the prose form
/// of this line.
///
/// **One fact, one wording**: this is [`interrupted_lead_in`]'s first clause with the
/// routes folded into it, never a second account of what happened.
///
/// prikk sends two routes today. Three or more join with commas and *"or"* before the last,
/// so a longer list stays a sentence rather than becoming a run of names.
#[must_use]
pub fn interrupted_sentence(routes: &[String]) -> String {
    let quoted: Vec<String> = routes.iter().map(|route| format!("`{route}`")).collect();
    let joined = match quoted.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, [first])) => format!("{first} or {last}"),
        Some((last, rest)) => format!("{}, or {last}", rest.join(", ")),
    };
    format!(
        "A checkout or branch switch stopped part-way. Move aside any file it named, then run \
         {joined}."
    )
}

/// **What this prikk does with a commit message** (RFC 079 decision 3).
///
/// The commit prompt says one of two things that are not the same claim: that the message is kept
/// and `prikk log` will show it, or that this prikk validates it and throws it away. Which one is
/// true is a fact about the prikk in use ([`OrientationView::prikk_persists_messages`], from
/// `MESSAGES_PERSIST_MIN`), and **the claim is named here rather than derived from the flag in a
/// renderer** — where the terminal was making it (`stikk-tui`'s `render_commit_message`), and
/// where the desktop app would have made it a second time.
///
/// Each front end matches every variant with no `_` arm and words it, so a third state would
/// fail to build in both rather than be drawn by one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageFate {
    /// The message is stored, and `prikk log` shows it (prikk 0.32 and later).
    Stored,
    /// This prikk validates the message and discards it, so nothing will show it.
    Discarded,
}

/// [`MessageFate`], from the flag the view carries.
///
/// **A function of the view's own fact, not of the version**: a front end holding the flag can ask
/// without knowing which prikk it came from, and the band stays in one place
/// (`MESSAGES_PERSIST_MIN`).
#[must_use]
pub fn message_fate(prikk_persists_messages: bool) -> MessageFate {
    if prikk_persists_messages {
        MessageFate::Stored
    } else {
        MessageFate::Discarded
    }
}

/// The active-patch warning, in whichever voice prikk's report allows (RFC 057 decision 2).
///
/// **Below the JSON band these are prikk's own words**, carried verbatim (`ER-02`), which is
/// what stikk has always shown. **At or above it prikk states the threshold as data** — a
/// vocabulary word and two numbers, with no sentence anywhere in the report — so the sentence
/// is stikk's and prikk's numbers are carried inside it.
///
/// One function, so the Orientation view and the commit card cannot word the same fact
/// differently.
#[must_use]
pub fn active_patch_sentence(warning: &stikk_prikk::ActivePatchWarning) -> String {
    match warning {
        stikk_prikk::ActivePatchWarning::Said(said) => said.clone(),
        stikk_prikk::ActivePatchWarning::Threshold {
            blocking: false,
            count,
            threshold,
        } => format!(
            "{count} patches are queued, at or above prikk's recommended threshold of \
             {threshold}. Consider sealing."
        ),
        stikk_prikk::ActivePatchWarning::Threshold {
            blocking: true,
            count,
            threshold,
        } => format!(
            "{count} patches are queued, at prikk's limit of {threshold}. prikk refuses to \
             commit until you seal."
        ),
    }
}

/// Everything the Orientation view shows (design VW-01). A plain value handed to a frontend to
/// render; it is never authority and is re-derived on refresh (data model INV-8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrientationView {
    /// prikk's raw version line, verbatim.
    pub prikk_version: String,
    /// **prikk's routes out of an interrupted materialization**, verbatim, when a checkout or
    /// branch switch stopped part-way (prikk ≥ 0.43; RFC 034 §7, RFC 057 decision 2). `None`
    /// when prikk reports none, and below 0.43, where prikk reports the state nowhere at all.
    ///
    /// **A state of the repository, not an error.** Reads keep working — Changes and History are
    /// unaffected, measured — and only `commit` refuses, which is why commit's preview blocks on it and
    /// the Orientation view merely says so. The lead-in is stikk's
    /// ([`interrupted_lead_in`], chosen by their count); each route is prikk's own command,
    /// shown whole.
    pub interrupted_materialization: Option<Vec<String>>,
    /// Whether this prikk version is at or above the floor stikk requires; when false the UI degrades
    /// mutation to read-only and says why (NFR-R03).
    pub prikk_supported: bool,
    /// Whether this prikk version is within the range stikk has actually validated its output shapes
    /// against (RFC 009 decision 7). A `prikk_supported` version that is not `prikk_validated` still
    /// runs; the UI states that its shapes have not been checked, rather than asserting a validation
    /// stikk has not done.
    pub prikk_validated: bool,
    /// The validated ceiling as a display string (e.g. `"0.42"`), for the `!prikk_validated` UI copy
    /// (`NFR-R03`) — read from [`stikk_prikk::validated_ceiling_display`] rather than hardcoded, so a
    /// renderer can never carry a stale number the way `stikk-tui`'s Orientation view once did (RFC
    /// 015: still said "0.30" after RFC 012 F-e had already raised the ceiling to 31).
    pub validated_through: String,
    /// Whether this prikk version persists a commit message (schema 4, upstream RFC 123) rather than
    /// validating and discarding it (`UD-01`, retired at prikk 0.32 — RFC 015 F2). stikk supports both
    /// sides of that boundary, so the commit message prompt's copy reads this rather than asserting
    /// either blanket claim.
    pub prikk_persists_messages: bool,
    /// Patches queued in the active WAL, not yet sealed.
    pub queued_patches: u64,
    /// The ref the queue targets, when prikk reports one — absent only when the queue is empty
    /// (RFC 009 F1). The same fact behind the Changes view's `queued_elsewhere` warning.
    pub queued_target: Option<String>,
    /// Trailing partial WAL bytes, if any — a torn tail worth surfacing.
    pub trailing_partial_wal_bytes: u64,
    /// The current `heads/main` RefState id, if published.
    pub main_ref_state: Option<String>,
    /// The capability this session has, derived from signing readiness (design AC-01…04).
    pub capability: Capability,
    /// The readiness the capability was derived from, for the signing-readiness badges (FR-104).
    pub readiness: Readiness,
    /// prikk's parsed minor version — the same number the seam bands on, carried so a renderer can
    /// narrow copy that is only true on some versions without re-parsing `prikk_version`'s text
    /// (RFC 026 Handoff C §2).
    pub prikk_minor: u32,
    /// Which `PRIKK_*_SEED` variables are set on a prikk that no longer reads them (RFC 026 §4).
    ///
    /// **Only this, not the seam's whole `RoleDetail`.** The Orientation view renders one sentence
    /// about stale variables and nothing else from that struct; the key id and prikk's `reason` are
    /// read where they are used — on the confirmation cards, straight from
    /// [`stikk_prikk::Prikk::readiness`]. Carrying the rest here would be a view holding data it does
    /// not render, and it pushed `OrientationState` past the size at which its variants diverge.
    pub stale_seed_variables: stikk_prikk::env::StaleSeedVariables,
    /// **The author key id this repository retired** (RFC 090 decision 2), for
    /// [`SigningClaim::AuthorRetired`]'s sentence -- `Some` only when prikk says the key is retired
    /// *and* gives an id, which it always does at and above the band (it defaults the id to the
    /// role's own name).
    ///
    /// **prikk's text, not stikk's**, so a front end renders it under its identifier rule: the
    /// sentence is built as [`Piece`](crate::Piece)s by [`author_retired_sentence`] and never as a
    /// `String` here.
    pub retired_author_key_id: Option<String>,
    /// prikk's current branch, as `status` reports it (RFC 030 decision 1): not reported below 0.42,
    /// prikk's unresolved text verbatim, or a validated branch. **Carried through unrendered** — RFC 029
    /// Handoff B decides where it shows.
    pub current_branch: stikk_model::CurrentBranch,
}

/// **Whether stikk has validated this prikk** (Handoff C §3, A3).
///
/// The range has two ends that behave differently (RFC 009 decisions 6–7): below the floor stikk
/// degrades to read-only; above the validated ceiling it still runs, and says so rather than
/// asserting a validation it has not done. Both front ends read the two flags and wrote the same
/// three sentences, so the **order** they are asked in was written twice — and asking
/// `prikk_validated` first would report an unsupported prikk as merely unvalidated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrikkSupport {
    /// **Below the floor**: outside stikk's validated range, and it degrades to read-only.
    OutsideTheRange,
    /// **Above the ceiling**: it runs, carrying the ceiling stikk did validate through, and says
    /// the shapes above it have not been checked.
    NotValidated(String),
    /// Inside the range stikk validated its parsing against.
    Supported,
}

impl OrientationView {
    /// **Whether stikk has validated this prikk** (Handoff C §3, A3).
    #[must_use]
    pub fn support(&self) -> PrikkSupport {
        if !self.prikk_supported {
            PrikkSupport::OutsideTheRange
        } else if !self.prikk_validated {
            PrikkSupport::NotValidated(self.validated_through.clone())
        } else {
            PrikkSupport::Supported
        }
    }
}

/// **What stikk can say about one role's signing readiness** (Handoff C §3, A1).
///
/// The claim, not the words: a front end words each variant, and **the state this is derived from
/// is read in one place** ([`OrientationView::signing_claims`]). Both front ends used to map
/// `(RoleReadiness, Role)` to a sentence themselves, in two copies that agreed character for
/// character — the shape a second copy of the text rules had before RFC 070 Handoff B §1.1, and
/// the largest duplicated claim in the product: thirteen sentences about whether a key can sign.
///
/// **AUTHOR and MAINTAINER differ in exactly one state.** At prikk ≤ 0.39 `binding` does not
/// exist, so what is unknown differs by role: for MAINTAINER it is trust-policy *adoption* (RFC
/// 016 F3's wording, kept); for AUTHOR there is no adoption to speak of, and what is unknown is
/// whether the key binds. Saying *"adoption unknown"* of an author key would name a mechanism
/// that does not apply to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SigningWords {
    /// No key material this session can use.
    NotReady,
    /// Present, and this prikk cannot say whether it binds — AUTHOR at ≤ 0.39.
    PresentUnverified,
    /// Present, and whether the repository has adopted it is unanswerable here — MAINTAINER at
    /// ≤ 0.39.
    PresentAdoptionUnknown,
    /// **stikk cannot see whether there is key material at all** — prikk 0.40 exactly, where
    /// seeds moved to a key directory and nothing reports them. Never rendered as a pass
    /// (`C-T2c′`), and [`SigningClaim::WhyUnknown`] names the cause and the fix.
    CannotTell,
    /// prikk answered, and the key binds.
    Ready,
    /// **Can sign, and is about to be bound for the first time.** *"ready"* alone would overstate
    /// it, and the card that matters says what will happen (RFC 026 §5).
    ReadyNotYetBound,
    /// Present, and this repository has not adopted it.
    PresentNotAdopted,
    /// Present, and it does not match this repository's record.
    PresentMismatch,
}

impl SigningWords {
    /// The claim for one role, from the readiness prikk reported.
    #[must_use]
    pub fn of(readiness: RoleReadiness, role: SigningRole) -> Self {
        match readiness {
            RoleReadiness::NotReady | RoleReadiness::Known(Binding::Absent) => Self::NotReady,
            RoleReadiness::Unknown => match role {
                SigningRole::Author => Self::PresentUnverified,
                SigningRole::Maintainer => Self::PresentAdoptionUnknown,
            },
            RoleReadiness::Unverifiable => Self::CannotTell,
            RoleReadiness::Known(Binding::Matches) => Self::Ready,
            RoleReadiness::Known(Binding::Unrecorded) => Self::ReadyNotYetBound,
            RoleReadiness::Known(Binding::NotAdopted) => Self::PresentNotAdopted,
            RoleReadiness::Known(Binding::Mismatch) => Self::PresentMismatch,
        }
    }
}

/// **What stikk says when this repository retired the author key** (RFC 090 decision 2), as
/// [`Piece`](crate::Piece)s: stikk's own words with the key id as a
/// [`Name`](crate::Piece::Name).
///
/// **Core's sentence, drawn by both front ends**, for the reason [`SigningWords`]'s documentation
/// gives: thirteen sentences about whether a key can sign were once two copies that agreed
/// character for character, and this one holds a value in its middle, where two copies drift
/// first.
///
/// **It points at prikk and stops there.** prikk's own text names a seed path and
/// `prikk key generate`; neither is repeated. stikk manages no key material (`ASM-3`, `DM-N1`),
/// and the steps for making a key are prikk's to print -- a copy here is a copy that goes stale
/// the first time prikk changes them, in the one place a reader has no way to check.
#[must_use]
pub fn author_retired_sentence(key_id: &str) -> Vec<Piece> {
    vec![
        Piece::said("Your author key "),
        Piece::name(key_id),
        Piece::said(
            " was retired in this repository, so prikk won't sign a commit with it. prikk makes a \
             new one, outside stikk: `prikk key status` says how.",
        ),
    ]
}

/// Which role a claim is being made about — the two differ in exactly one state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SigningRole {
    /// The key that authors a patch.
    Author,
    /// The key that seals a block, and whose adoption a repository records.
    Maintainer,
}

/// **One claim of the signing line, in the order it is said** (Handoff C §3, A1).
///
/// A front end words each variant and chooses how the row joins them; **which claims there are is
/// decided here**, from the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SigningClaim {
    /// What can be said about the AUTHOR key.
    Author(SigningWords),
    /// What can be said about the MAINTAINER key.
    Maintainer(SigningWords),
    /// This session will not write, whatever the keys say.
    ReadOnly,
    /// **Why a role's claim is [`SigningWords::CannotTell`]**, with its remedy: prikk 0.40 moved
    /// signing keys to a key directory and reports them nowhere; 0.41 answers directly. The band
    /// is one version wide and has a fix, so saying only *unknown* would be honest and useless
    /// (RFC 026 Q1(b)).
    WhyUnknown,
    /// **A `PRIKK_*_SEED` variable is set and this prikk ignores it** (RFC 026 §4). A user who
    /// exported it has every reason to believe otherwise, so it is said rather than left out.
    StaleSeed,
    /// **This repository retired the author key** (RFC 090 decision 2), so prikk will not sign a
    /// commit with it and stikk offers none.
    ///
    /// **Said beside the role's own claim, not instead of it.** prikk leaves a retired key
    /// `usable: true` (RFC 090 F3, measured), so the author row still reads *ready* -- truthfully:
    /// the key material is fine. What is gone is this repository's acceptance of it, and that is a
    /// different fact, with its own sentence.
    ///
    /// **The words are [`author_retired_sentence`]'s**, and the id it names is
    /// [`OrientationView::retired_author_key_id`]: a claim carries no text, so that each front end
    /// renders the id under its own identifier rule.
    AuthorRetired,
}

impl OrientationView {
    /// **Every claim the signing line makes, in order** (Handoff C §3, A1).
    ///
    /// Always both roles, then the conditions that apply. A front end matches each variant
    /// exhaustively, so a variant added here fails to compile in both — the guarantee two copies
    /// of this `match` never had.
    #[must_use]
    pub fn signing_claims(&self) -> Vec<SigningClaim> {
        let mut claims = vec![
            SigningClaim::Author(SigningWords::of(self.readiness.author, SigningRole::Author)),
            SigningClaim::Maintainer(SigningWords::of(
                self.readiness.maintainer,
                SigningRole::Maintainer,
            )),
        ];
        if self.readiness.read_only {
            claims.push(SigningClaim::ReadOnly);
        }
        if self.readiness.author_retired {
            claims.push(SigningClaim::AuthorRetired);
        }
        if self.readiness.author == RoleReadiness::Unverifiable
            || self.readiness.maintainer == RoleReadiness::Unverifiable
        {
            claims.push(SigningClaim::WhyUnknown);
        }
        if self.stale_seed_variables.any() {
            claims.push(SigningClaim::StaleSeed);
        }
        claims
    }
}

/// Produce the orientation view for the repository rooted at `repo`, driving `prikk` through the seam.
///
/// Signing readiness comes from the seam's own [`stikk_prikk::Prikk::readiness`] method (RFC 026),
/// which picks its band by prikk version: environment presence at ≤ 0.39, unverifiable at 0.40, and
/// prikk's `key status` at ≥ 0.41. **No seed value is read on any band** (threat model C-I1); the
/// read-only override is folded in by the seam.
///
/// # Errors
/// Propagates any [`stikk_model::StikkError`] the seam raises (an environment fault reaching prikk,
/// a refusal such as a retired repository format, a lock conflict).
pub fn orient(prikk: &impl Prikk, repo: &Path) -> Result<OrientationView> {
    let handshake = prikk.handshake()?;
    let orientation = prikk.orientation(repo)?;
    let report = prikk.readiness(repo)?;
    let readiness = report.readiness;
    let capability = Capability::derive(readiness);
    let version = handshake.version;
    let prikk_persists_messages =
        (version.major, version.minor, version.patch) >= MESSAGES_PERSIST_MIN;
    Ok(OrientationView {
        prikk_version: handshake.raw_version,
        prikk_supported: handshake.supported,
        prikk_validated: handshake.validated,
        validated_through: stikk_prikk::validated_ceiling_display(),
        prikk_persists_messages,
        prikk_minor: version.minor,
        queued_patches: orientation.queued_patches,
        queued_target: orientation.queued_target,
        trailing_partial_wal_bytes: orientation.trailing_partial_wal_bytes,
        main_ref_state: orientation.main_ref_state,
        current_branch: orientation.current_branch,
        interrupted_materialization: orientation.interrupted_materialization,
        capability,
        readiness,
        stale_seed_variables: stikk_prikk::env::StaleSeedVariables {
            author: report.author.stale_seed_variable,
            maintainer: report.maintainer.stale_seed_variable,
        },
        // Only when there is something to say: an id carried for a key that was not retired is an
        // id a later front end could draw by mistake.
        retired_author_key_id: readiness
            .author_retired
            .then(|| report.author.key_id.clone())
            .flatten(),
    })
}

#[cfg(test)]
mod tests;

//! Verify: whether the repository is sound, in prikk's own verdict (design `FR-100`; RFC 040).
//!
//! **prikk decides; this module shapes the answer for a frontend to draw.** Nothing here decides
//! that a repository is sound, re-derives a verdict from the stages, or infers which object failed.
//! prikk's `verify` is the only authority, and its verdict and its conditions arrive from one
//! declaration in prikk (RFC 040 F1), so there is nothing here to reconcile.
//!
//! # The two things this module is careful about
//!
//! - **Unreported is not sound** (`C-T2c'`). Below prikk 0.39 stikk spawns nothing, and the view
//!   says so in stikk's own voice (`C-T4d`). A repository nobody checked must never read like one
//!   prikk found no fault in — which is the same mistake in the opposite direction from the one
//!   RFC 040 F2 is about.
//! - **The standing sentence is always shown** (decision 3). prikk's own `item-failure` message
//!   says *"see item outcomes above"*, and in JSON there is no "above": the item outcomes exist
//!   only in the prose report (F3). stikk names where "above" actually is. It is shown on a sound
//!   report too, because it is true there as well, and a sentence that appeared only on failure
//!   would read as part of the failure rather than as a standing limit of the JSON.

use std::path::Path;

use stikk_model::Result;
use stikk_prikk::{
    ActiveSessions, FailedCondition, Prikk, STALE_TEMPS_KIND, StageStatus, TempFiles,
    UNJUDGEABLE_TEMPS_KIND, Verification, VerifyReport, VerifyStage, WarningCounts,
};

use crate::patch::bounded_rows;
use crate::piece::Piece;

/// The first prikk minor whose verify report stikk reads, re-exported so a view says the same
/// number the seam gates on — the one-constant rule the other views follow.
pub use stikk_prikk::JSON_REPORTS_FROM_MINOR as VERIFY_FROM_MINOR;

/// **stikk's standing sentence about what prikk's JSON leaves out** (RFC 040 decision 3, F3).
///
/// Always shown, sound or damaged. prikk's `item-failure` condition ends *"see item outcomes
/// above"*, and a JSON consumer has no "above" to look at: prikk's emitter puts item-level
/// findings and counts deliberately outside `verify-report-v1`. Naming the terminal is what makes
/// repeating prikk's sentence honest rather than a dead pointer.
pub const JSON_OMITS: &str = "prikk's JSON report does not list which objects or refs failed, or \
                             count unverifiable signatures. Run `prikk verify` in a terminal for \
                             those.";

/// One verify run, ready to render (RFC 040 decision 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerifyView {
    /// prikk ran, and this is what it said.
    ///
    /// **Boxed** (RFC 077), as [`stikk_prikk::VerifyReport::Listed`] is and for the same reason: a
    /// shaped report carries seven collections, and the other variant carries a version number, so
    /// the whole view would be the size of a report wherever there is no report at all.
    Checked(Box<Checked>),
    /// **Below prikk 0.39**, carrying prikk's minor. stikk's own voice (`C-T4d`): it reads prikk's
    /// verify report from 0.39 on. **Never a sound verdict**, which would say stikk had checked.
    Unreported(u32),
}

impl VerifyView {
    /// The run, or `None` where stikk did not check.
    #[must_use]
    pub fn checked(&self) -> Option<&Checked> {
        match self {
            Self::Checked(checked) => Some(checked),
            Self::Unreported(_) => None,
        }
    }

    /// Why there is no verdict, in stikk's own words — `None` when there is one.
    #[must_use]
    pub fn unreported_reason(&self) -> Option<String> {
        match self {
            Self::Checked(_) => None,
            Self::Unreported(minor) => Some(format!(
                "stikk reads prikk's verify report from prikk 0.{VERIFY_FROM_MINOR} on; this is \
                 0.{minor}."
            )),
        }
    }
}

/// One verify run, shaped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    /// Whether prikk found the repository sound.
    pub ok: bool,
    /// Every failing condition, in prikk's order.
    pub conditions: Vec<ConditionRow>,
    /// Every stage prikk ran, in prikk's order.
    pub stages: Vec<StageRow>,
    /// prikk's session coverage, when it reported any.
    pub sessions: Option<ActiveSessions>,
    /// **Received history signed by keys this repository has not adopted** (prikk ≥ 0.60), in
    /// prikk's order. Information attached to a verdict, never a failure — and empty below 0.60,
    /// where prikk failed the verdict instead.
    pub received: Vec<ReceivedRow>,
    /// **What prikk set aside** (prikk ≥ `CLOSED_BRANCH_SET_ASIDE_FROM_MINOR`; RFC 084
    /// decision 7), in prikk's order: records only closed branches reach, signed by a key that does
    /// not count here. Information attached to a verdict prikk did **not** fail -- and empty below
    /// 0.66, where such a record failed the verdict instead and is a `trust_issues` row.
    pub set_aside: Vec<SetAsideRow>,
    /// **What prikk noted about a block that does not replay** (prikk >=
    /// `stikk_prikk::NOT_REPLAYED_NOTES_FROM_MINOR`; RFC 089 decision 2), in prikk's order: a block
    /// nothing local reaches, which prikk notes while **passing the repository**. Empty below 0.71,
    /// where the same delivery failed the verdict instead and stikk showed the failure.
    pub not_replayed: Vec<NotReplayedRow>,
    /// **A ref publication prikk did not fail the verdict over** (prikk ≥ 0.60): in flight, not
    /// broken. A blocking one is already a failed condition and is not repeated here.
    pub publications: Vec<PublicationRow>,
    /// **The temporary files prikk warned about** (prikk ≥ 0.61, RFC 077 decision 3), as prikk
    /// reported them: both lists empty below 0.61, and empty here whenever prikk warned about
    /// none.
    pub temps: TempFiles,
    /// **What prikk found wrong with publication trust**, in prikk's order (RFC 077 §4, finding
    /// F-A) — the detail its `publication-trust` condition leaves out.
    pub trust_issues: Vec<TrustIssueRow>,
    /// **prikk's own count of every warning line it printed, by kind** (prikk ≥ 0.60; RFC 078
    /// decision 4), as prikk sent it — [`WarningCounts::not_reported`] below that version.
    ///
    /// Read by [`Self::other_warnings`], which is what a view draws. The field is here because
    /// the count is prikk's, like `temps` beside it, and because the `v` raw view already holds
    /// the object itself.
    pub warnings: WarningCounts,
    /// prikk's own JSON, as bounded rows for `v`.
    pub raw: Vec<String>,
}

/// **One publication-trust finding, as a row to draw** (RFC 077 §4, finding F-A).
///
/// prikk's `publication-trust` condition says only *"repository has publication-trust issues"*.
/// What the issue is — a damaged trust chain, an invalid transition, a block signed after its
/// signer was retired — is in `publication_trust_issues[]`, which stikk did not read: a reader
/// was told their repository failed and not what failed, while prikk's own `verify` named it and
/// said how to get out.
///
/// **prikk's sentence, verbatim**, with prikk's code beside it. The two optional fields are the
/// object and the key the finding is about, where prikk names them — a repository-wide finding,
/// such as a damaged chain, names neither.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustIssueRow {
    /// prikk's code for the finding, shown as a label and **never routed on**.
    pub code: String,
    /// prikk's own sentence, drawn whole.
    pub message: String,
    /// The object the finding is about, where prikk names one.
    pub object_id: Option<String>,
    /// The signing key the finding is about, where prikk names one.
    pub key_id: Option<String>,
}

/// One object of received history whose signing key this repository has not adopted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceivedRow {
    /// **prikk's own sentence**, drawn verbatim under the prose rule.
    pub message: String,
    /// The key that signed it, for a reader who wants to name it.
    pub key_id: String,
}

/// **One record only closed branches reach, signed by a key that does not count here** (RFC 084
/// decision 7).
///
/// **Set aside, not failed.** prikk reports these and still exits 0, so stikk draws them as
/// information under [`Checked::set_aside_claim`] and says nothing about soundness: the verdict is
/// prikk's, unchanged.
///
/// Four facts, in the order a reader needs them: **which closed branch** reaches the record, **what
/// the record is**, **which key** signed it, and **prikk's own sentence** whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetAsideRow {
    /// **prikk's own sentence**, drawn verbatim under the prose rule — and the whole of the row
    /// (RFC 084 decision 7, amended 2026-12-14).
    ///
    /// **It already names the three things the first text drew beside it**: the record, the key
    /// that signed it and the closed branch that reaches it, because stikk's row and prikk's
    /// sentence were built from the same JSON fields. On an 80-column screen a reader met the
    /// 64-character object id twice. The shape prikk promised is still checked --
    /// [`stikk_prikk::ClosedBranchSetAside`] keeps every field, and the seam reads them -- but what
    /// is **drawn** is the sentence, as `received_unadopted[]`'s is.
    pub message: String,
}

/// **One block prikk could not replay, which nothing local reaches** (RFC 089 decision 3).
///
/// **Noted, not failed.** prikk notes these and still exits 0: nothing local builds on them, so
/// there is nothing to stop. The same delivery at 0.70 failed the verdict (RFC 089 F1), which is
/// why this list is empty below the band rather than silent about a failure.
///
/// **Two voices, held apart.** prikk writes no sentence for a note -- four fields and no `message`
/// (F1) -- so [`Self::claim`] is **stikk's own sentence** for what those fields establish, and
/// [`Self::reason`] is **prikk's**, whole. They are separate so that no front end can join them
/// into one line: prikk's words are drawn under prikk's label and stikk's never are (`C-T2b`,
/// `ER-02`).
///
/// **No action is offered.** prikk's own text names `received remove` for a received block. stikk
/// does not run it, and a card that suggested it would be a write stikk has not designed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotReplayedRow {
    /// **What reaches the block**, as prikk answered -- the one thing [`Self::claim`] is chosen by.
    pub reach: stikk_prikk::ReachedBy,
    /// The block, shortened the way History, every preview and every confirmation shorten an id.
    ///
    /// **prikk's reason names the whole id today**, so the row does not repeat it -- and the short
    /// id still names the block if a later reason does not.
    pub short_id: String,
    /// **prikk's own reason**, drawn verbatim under prikk's label and never parsed.
    pub reason: String,
}

impl NotReplayedRow {
    /// **stikk's own sentence for the note**, chosen by [`Self::reach`] (RFC 089 decision 3).
    ///
    /// The whole sentence is core's, as [`Checked::set_aside_claim`] is: the terminal and the
    /// window must say the same thing about a verdict prikk did not fail. **No `_` arm** -- a third
    /// answer from prikk is refused by the seam, never worded by a guess here.
    #[must_use]
    pub fn claim(&self) -> String {
        crate::piece::flatten(&self.claim_row())
    }

    /// The same sentence **as pieces**: the block's id is a name the repository chose, and the rest
    /// is stikk's prose, so each is drawn under its own rule (RFC 036).
    #[must_use]
    pub fn claim_row(&self) -> Vec<Piece> {
        let tail = match self.reach {
            stikk_prikk::ReachedBy::Received => {
                " doesn't replay. Only received history reaches it."
            }
            stikk_prikk::ReachedBy::Nothing => " doesn't replay. Nothing reaches it.",
        };
        vec![
            Piece::said("Block "),
            Piece::name(&self.short_id),
            Piece::said(tail),
        ]
    }
}

/// One ref publication prikk reported without failing the verdict over it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicationRow {
    /// **prikk's own sentence**, drawn verbatim.
    pub message: String,
    /// The ref it is about, where prikk named one.
    pub reff: Option<String>,
}

impl Checked {
    /// **The verdict, in stikk's words** — never prikk's, which has no one sentence for "sound".
    ///
    /// The count is of prikk's own failing conditions, so it cannot drift from what is listed
    /// beneath it.
    #[must_use]
    pub fn verdict(&self) -> String {
        if self.ok {
            return "prikk reports this repository sound".to_string();
        }
        format!("prikk reports {} problem(s)", self.conditions.len())
    }

    /// **What prikk set aside, as the heading over the list** (RFC 084 decision 7), or `None`
    /// where prikk set nothing aside.
    ///
    /// **The whole sentence is core's**, not an enum for each front end to compose: the terminal
    /// and the window must say the same thing about a verdict prikk did not fail, and a count
    /// assembled twice drifts. It says *set aside, still readable*, which is prikk's own framing,
    /// and claims nothing about soundness -- the verdict above it is prikk's and unchanged.
    #[must_use]
    pub fn set_aside_claim(&self) -> Option<String> {
        (!self.set_aside.is_empty()).then(|| {
            format!(
                "{} record(s) only closed branches reach, signed by a key that does not count \
                 here \u{2014} set aside, still readable",
                self.set_aside.len()
            )
        })
    }

    /// **What prikk noted, as the heading over the list** (RFC 089 decision 3), or `None` where
    /// prikk noted nothing.
    ///
    /// **The whole sentence is core's**, as [`Self::set_aside_claim`] is, and for the same reason:
    /// the terminal and the window must say the same thing about a verdict prikk did not fail, and
    /// a count assembled twice drifts. It says what the list is and **claims nothing about
    /// soundness** -- prikk passed the repository, and the verdict above it is prikk's, unchanged.
    #[must_use]
    pub fn not_replayed_claim(&self) -> Option<String> {
        (!self.not_replayed.is_empty()).then(|| {
            format!(
                "{} block(s) that don't replay, which nothing local reaches. prikk notes them and \
                 doesn't count them against the verdict.",
                self.not_replayed.len()
            )
        })
    }

    /// **What the condition list says** (Handoff C §3, B1) — never nothing.
    ///
    /// Named `condition_claim` rather than `conditions`, which is the field beside it: the two
    /// would be legal together and confusing to read.
    #[must_use]
    pub fn condition_claim(&self) -> Conditions {
        if self.conditions.is_empty() {
            Conditions::NoneFailed
        } else {
            Conditions::Failed(self.conditions.len())
        }
    }

    /// **What prikk attached to this verdict** (RFC 076 decision 3) — the claim, for a front end
    /// to word.
    ///
    /// **Not conditional on the verdict being sound.** A failed verdict can carry received
    /// history too, and hiding it under a failure would be the same defect in the other
    /// direction.
    #[must_use]
    pub fn attached(&self) -> Attached {
        match (self.received.len(), self.publications.len()) {
            (0, 0) => Attached::Nothing,
            (received, 0) => Attached::ReceivedHistory(received),
            (0, publications) => Attached::Publications(publications),
            (received, publications) => Attached::Both(received, publications),
        }
    }

    /// **What prikk warned about beside the verdict** (RFC 077 decision 3) — the claim, for a
    /// front end to word.
    ///
    /// **Not conditional on the verdict being sound**, for [`Self::attached`]'s reason: prikk
    /// reports these beside a failed verdict too, and hiding them under a failure would be the
    /// same defect in the other direction.
    #[must_use]
    pub fn temps_found(&self) -> TempsFound {
        match (self.temps.stale.len(), self.temps.unjudgeable.len()) {
            (0, 0) => TempsFound::Nothing,
            (stale, 0) => TempsFound::Stale(stale),
            (0, cannot) => TempsFound::CannotJudge(cannot),
            (stale, cannot) => TempsFound::Both(stale, cannot),
        }
    }

    /// **The warnings prikk printed that stikk does not draw itself** (RFC 078 decision 4) — the
    /// claim, for a front end to word.
    ///
    /// prikk prints a `warning:` line for each kind and **leaves the verdict sound**, so a screen
    /// showing the verdict alone said *"prikk reports this repository sound"* over anything prikk
    /// had just warned about. RFC 077 fixed that for the two kinds of temporary file; this is the
    /// same defect for **every other kind at once**, of which there were 19 at 0.63 and will be
    /// more.
    ///
    /// **A count, not a sentence per kind.** prikk's JSON carries no sentence for most kinds, so
    /// stikk would have had to write one for each — making stikk the author of prikk's findings,
    /// and leaving the next kind unsaid again. **A count cannot be wrong about what it counts**,
    /// and it names prikk's own command for the rest.
    ///
    /// **The sum, less the kinds stikk already says in prikk's words** ([`STALE_TEMPS_KIND`] and
    /// [`UNJUDGEABLE_TEMPS_KIND`], drawn by [`Self::temps_found`]): a reader must not be told
    /// *"1 other warning"* about the very temporary file listed above it. Subtraction saturates,
    /// so a report whose counts disagree with its own lists can never make this larger than the
    /// sum.
    ///
    /// **Nothing is claimed where prikk counted nothing:** below prikk 0.60 there is no object,
    /// and `Nothing` is returned — the same answer as a 0.63 report with no warning in it, which
    /// is correct for both, because in neither case is there a warning stikk is hiding.
    ///
    /// **Not conditional on the verdict being sound**, for [`Self::attached`]'s reason.
    #[must_use]
    pub fn other_warnings(&self) -> OtherWarnings {
        let drawn = self.warnings.of(STALE_TEMPS_KIND) + self.warnings.of(UNJUDGEABLE_TEMPS_KIND);
        match self.warnings.total().saturating_sub(drawn) {
            0 => OtherWarnings::Nothing,
            other => OtherWarnings::Printed(other),
        }
    }

    /// prikk's session coverage as a sentence, or `None` where prikk reported none.
    ///
    /// **Not reported is silence, never `0 of 0`** (`C-T2c'`).
    #[must_use]
    pub fn sessions_sentence(&self) -> Option<String> {
        self.sessions.map(|s| {
            format!(
                "prikk verified {} of {} active session(s)",
                s.verified_count, s.count
            )
        })
    }
}

/// **What prikk warned about beside the verdict** (RFC 077 decision 3).
///
/// prikk 0.61 reports the temporary files an atomic replace left: a file written whole beside its
/// destination and renamed over it, so **removing one loses nothing**. prikk prints a `warning:`
/// line for each and **leaves the verdict sound**, so a screen showing the verdict alone would say
/// *"prikk reports this repository sound"* over debris prikk had just named. **This is RFC 076's
/// F2 again, smaller**: not integrity, but something prikk said and stikk did not.
///
/// **A claim of its own, beside [`Attached`], not inside it.** `Attached`'s four variants are
/// already the product of two counts; a third count would make eight, and the two say different
/// things — received history is about what the verdict covers, while a temporary file is debris
/// beside the containers, with prikk's own way out. The two headings are drawn one after the
/// other.
///
/// **Which of the four it is, is decided here**, and each front end only words it, with no `_`
/// arm. The way out is named as **words** ([`REMOVE_STALE_TEMPS`]); **stikk offers no action**,
/// because removing files inside `.prikk/` is not stikk's to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TempsFound {
    /// prikk warned about none.
    Nothing,
    /// **This many whose writer prikk judges gone**, which `doctor` can remove.
    Stale(usize),
    /// **This many prikk cannot judge**, which only a person can decide about.
    CannotJudge(usize),
    /// Both, with their own counts: the gone writers' first.
    Both(usize, usize),
}

/// **The warnings prikk printed that stikk does not draw** (RFC 078 decision 4).
///
/// **Which of the two it is, is decided in core** ([`Checked::other_warnings`]), and each front
/// end only words it, **with no `_` arm** — so a third answer, if one is ever added, cannot be
/// drawn as nothing by a view that forgot to look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OtherWarnings {
    /// prikk counted no warning stikk does not already draw itself.
    Nothing,
    /// **This many warning lines prikk printed** that stikk does not show. prikk's number, and
    /// prikk's own command ([`SHOW_PRIKK_WARNINGS`]) for seeing them.
    Printed(u64),
}

/// **prikk's own command for the warnings stikk does not draw** (RFC 078 decision 4), named as
/// words.
///
/// **Never run by stikk**, like [`REMOVE_STALE_TEMPS`]: it is the command the reader runs to see
/// what stikk is telling them is there. The `v` raw view already holds prikk's own JSON for the
/// same report, which is the other way to the same facts without leaving stikk.
pub const SHOW_PRIKK_WARNINGS: &str = "prikk verify";

/// **prikk's own way out of a stale temporary** (RFC 077 decision 3), named as words.
///
/// prikk's report says to run it `--plan-only` first, and [`REMOVE_STALE_TEMPS_PLAN`] is that
/// form. **Neither is ever run by stikk**: the command is shown, and the reader decides.
pub const REMOVE_STALE_TEMPS: &str = "prikk doctor --remove-stale-temps";

/// prikk's way out, **planned first** — what prikk's own warning line names.
pub const REMOVE_STALE_TEMPS_PLAN: &str = "prikk doctor --remove-stale-temps --plan-only";

/// **What prikk attached to this verdict** (RFC 076 decision 3).
///
/// prikk 0.60 stopped failing a verdict over received history signed by a key this repository has
/// not adopted: it exits 0 and lists that history instead. A screen that showed only the verdict
/// and the failed conditions would then say *"prikk reports this repository sound"* and *"prikk
/// reported no failed condition."* over history **nothing has verified** — both true, and
/// together misleading. **stikk says what prikk says.**
///
/// The same holds for a ref publication still in flight, which prikk reports without failing the
/// verdict over it.
///
/// **Which of the four it is, is decided here**; each front end only words it, and matches every
/// variant with no `_` arm. A count heads the rows, and each row's own sentence is prikk's,
/// verbatim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attached {
    /// prikk attached nothing: the verdict stands on its own.
    Nothing,
    /// **Received history that nothing has verified**, this many objects.
    ReceivedHistory(usize),
    /// **A publication in flight**, this many — not broken, not finished.
    Publications(usize),
    /// Both, with their own counts: received history first, publications second.
    Both(usize, usize),
}

/// **What the condition list says** (Handoff C §3, B1).
///
/// The window said *"prikk reported no failed condition."* where the list was empty and the
/// terminal said nothing at all — and silence under a verdict can read as *nothing was checked*,
/// which is the one thing `C-T2c′` is about on this screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conditions {
    /// **prikk ran and reported no failing condition.** Said rather than left blank.
    NoneFailed,
    /// prikk reported this many, each listed beneath.
    Failed(usize),
}

/// **What the reader is looking at while a verify run is in flight** (Handoff C §3, B2).
///
/// The terminal's title said *"re-running — the previous verdict"*; the window said only
/// *"Running it again…"* and left the reader to guess whether the verdict beneath it was this
/// run's. **It is not**: it is the one before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Showing {
    /// This verdict is the run that has finished.
    ThisRun,
    /// **A run is in flight, and the verdict on screen is the previous one.**
    ThePreviousVerdict,
}

impl Showing {
    /// Which it is, from whether a run is in flight.
    #[must_use]
    pub fn of(rerunning: bool) -> Self {
        if rerunning {
            Self::ThePreviousVerdict
        } else {
            Self::ThisRun
        }
    }
}

/// One failing condition: prikk's id and prikk's sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConditionRow {
    /// prikk's identifier for the condition.
    pub id: String,
    /// prikk's sentence, verbatim.
    pub message: String,
}

impl ConditionRow {
    /// The row as pieces: the id is a **name** the repository's tooling chose, the message is
    /// prikk's prose. The frontend renders each under its own rule (RFC 036).
    #[must_use]
    pub fn row(&self) -> Vec<Piece> {
        vec![
            Piece::name(&self.id),
            Piece::said("  "),
            Piece::said(&self.message),
        ]
    }
}

/// One stage: prikk's name, prikk's status word, and whatever prikk paired with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageRow {
    /// prikk's stage name.
    pub stage: String,
    /// prikk's status word, exactly as prikk wrote it.
    pub status: String,
    /// prikk's message, `blocked_by` or `after`, where it gave one.
    pub detail: Option<String>,
}

impl StageRow {
    /// The row as pieces: the stage name is a **name**, the status word is prikk's, and the
    /// detail — a message, or another stage's name — follows as prose.
    #[must_use]
    pub fn row(&self) -> Vec<Piece> {
        let mut pieces = vec![
            Piece::name(&self.stage),
            Piece::said("  "),
            Piece::said(&self.status),
        ];
        if let Some(detail) = &self.detail {
            pieces.push(Piece::said("  \u{2014}  "));
            pieces.push(Piece::said(detail));
        }
        pieces
    }

    /// Whether this stage is prikk's plain `evaluated`.
    #[must_use]
    pub fn is_evaluated(&self) -> bool {
        self.status == "evaluated"
    }
}

/// Run `verify` and shape the answer.
///
/// # Errors
/// Propagates any [`stikk_model::StikkError`] the seam raises. **A refusal is propagated, not
/// carried**, as in Compare: a Verify screen *is* the report, so there is nothing left to show
/// beside the failure. **An exit 1 that carried a report is not a refusal** and never reaches
/// here as one (RFC 040 decision 1) — that is the seam's rule, and the whole point of it.
pub fn verify(prikk: &impl Prikk, repo: &Path) -> Result<VerifyView> {
    match prikk.verify(repo)? {
        VerifyReport::Unreported => Ok(VerifyView::Unreported(prikk.handshake()?.version.minor)),
        VerifyReport::Listed(report) => Ok(VerifyView::Checked(Box::new(checked(*report)))),
    }
}

/// Shape one report. Separate from [`verify`] so a test can drive it without a backend.
#[must_use]
pub fn checked(report: Verification) -> Checked {
    Checked {
        ok: report.verdict.ok,
        conditions: report
            .verdict
            .failed_conditions
            .iter()
            .map(|FailedCondition { id, message }| ConditionRow {
                id: id.clone(),
                message: message.clone(),
            })
            .collect(),
        stages: report.stages.iter().map(stage_row).collect(),
        sessions: report.active_sessions,
        received: report
            .received_unadopted
            .iter()
            .map(|item| ReceivedRow {
                message: item.message.clone(),
                key_id: item.key_id.clone(),
            })
            .collect(),
        // **What prikk set aside** (RFC 084 decision 7). Nothing is filtered: prikk already
        // decided that only closed branches reach each of these, which is the whole of why it did
        // not fail the verdict over them, and that is not a judgement stikk makes again.
        set_aside: report
            .closed_branch_set_aside
            .iter()
            .map(|item| SetAsideRow {
                message: item.message.clone(),
            })
            .collect(),
        // **What prikk noted** (RFC 089 decision 3). Nothing is filtered: prikk already decided
        // that nothing local reaches each of these, which is the whole of why it passed the
        // repository, and that is not a judgement stikk makes again. **The sentence is chosen
        // here, once**, from the one field it depends on.
        not_replayed: report
            .not_replayed_notes
            .iter()
            .map(|note| NotReplayedRow {
                reach: note.reached_by,
                short_id: crate::bundle::short_id(&note.object_id),
                reason: note.reason.clone(),
            })
            .collect(),
        // **Only the ones prikk did not fail the verdict over.** A blocking item is already a
        // failed condition, and listing it twice would read as two findings.
        publications: report
            .ref_publication_issues
            .iter()
            .filter(|item| !item.blocking)
            .map(|item| PublicationRow {
                message: item.message.clone(),
                reff: item.ref_name.clone(),
            })
            .collect(),
        // **The detail behind prikk's `publication-trust` condition** (RFC 077 §4, F-A). Nothing
        // is filtered: every one of these is the reason a condition stikk already shows failed,
        // and prikk's own `verify` prints them all.
        trust_issues: report
            .publication_trust_issues
            .iter()
            .map(|issue| TrustIssueRow {
                code: issue.code.clone(),
                message: issue.message.clone(),
                object_id: issue.object_id.clone(),
                key_id: issue.key_id.clone(),
            })
            .collect(),
        // **prikk's two lists, as prikk reported them** (RFC 077 decision 3). Nothing is filtered:
        // unlike a blocking publication, a temporary file is never also a failed condition.
        temps: report.temp_files.clone(),
        // **prikk's counts, whole, exactly as prikk sent them** (RFC 078 decision 4). Nothing is
        // filtered or renamed here: what stikk says about them is `Checked::other_warnings`, and
        // a reader who wants the kinds has prikk's own object in the `v` view.
        warnings: report.warning_counts.clone(),
        // The same bound and the same helper as Patch detail's and Compare's raw views: a toggle
        // must not be the way around a bound that exists to keep a large report off the screen.
        raw: bounded_rows(&report.raw),
    }
}

/// One stage, flattened to prikk's word plus the one field prikk paired with it.
///
/// **The status word is prikk's in every case**, including one stikk has not measured — which is
/// why this returns a `String` rather than re-deriving an enum the view would have to match on.
fn stage_row(stage: &VerifyStage) -> StageRow {
    let (status, detail) = match &stage.status {
        StageStatus::Evaluated => ("evaluated", None),
        StageStatus::Failed { message } => ("failed", Some(message.clone())),
        StageStatus::NotEvaluated { blocked_by } => {
            ("not_evaluated", Some(format!("blocked by {blocked_by}")))
        }
        StageStatus::Halted { after } => ("halted", Some(format!("after {after}"))),
        StageStatus::Other(word) => (word.as_str(), None),
    };
    StageRow {
        stage: stage.stage.clone(),
        status: status.to_string(),
        detail,
    }
}

#[cfg(test)]
mod tests;

//! Switching the repository to another branch (design `FR-053`; RFC 045).
//!
//! **The first stikk operation that changes files on disk.** prikk makes the switch itself safe
//! (F2, F3): every refusal writes nothing, a tracked file is replaced only after the worktree was
//! found clean, an old file is deleted only if its bytes still match the branch being left, an
//! untracked file is never read or deleted, and the pointer is written last. Switching back
//! restores every byte.
//!
//! What is left for stikk is the half prikk cannot do: **the user sees exactly which files will
//! change before saying yes** (`FR-053`), and the one case prikk allows but gets wrong is not
//! offered. Three things are worth reading here.
//!
//! - **The plan is stikk's own Compare, read inside the preview** (decision 5). Measured at
//!   0.52.0: `diff --from <current> --to <target>` listed `a.txt modified`, `b.txt deleted`,
//!   `c.txt added`, and the switch then reported written 2, deleted 1, with the worktree holding
//!   exactly the target's files (F4). Read in the preview, not earlier, so the plan the user
//!   confirms is the plan as it stands at that moment.
//! - **A plan that is not whole is not a plan** (§6 trap 2). A status stikk has not measured, or
//!   any `unsupported_paths`, blocks the switch and says so. `FR-053` asks the user to confirm
//!   what will happen; a list with a silent hole in it is not that.
//! - **No signing key is asked for** (decision 2). prikk needs none (F1, measured with every key
//!   variable unset), and [`stikk_model::RequestCategory::Materialization`] says so: the gate
//!   reads the requirement from the category, so a Tier Three operation can need no key.

use std::path::Path;

use stikk_model::{CurrentBranch, RequestCategory, Result, StikkError};
use stikk_prikk::{Comparison, DiffReport, Prikk, SwitchResult};

use crate::confirm::{
    self, ConfirmationSummary, CountKind, Evidence, FilePlan, Intent, Outcome, PreviewToken,
};
use crate::orient::interrupted_sentence;

/// stikk's own short name for the operation, used in `Intent` and in stale/declined messages.
pub const SWITCH_OPERATION: &str = "switch branch";

/// The first prikk minor that offers a switch **with its file plan** (decision 4), re-exported so
/// a view says the number the seam gates on -- the one-constant rule every other band follows.
///
/// `branch switch` itself arrived at 0.42, with the current-branch pointer. It is not offered
/// below 0.46 because the plan comes from `diff --from --to`, which stikk reads from there: a
/// switch without its file list is the idea, not the plan, and `FR-053` asks for the plan.
pub use stikk_prikk::DIFF_FROM_MINOR as SWITCH_FROM_MINOR;

/// **Already there** (decision 6). prikk prints `already on heads/main` and does nothing; stikk
/// says so without spawning, because a confirmation for a no-op is a question not worth asking.
///
/// **A stopped checkout or switch is answered before this** (RFC 078 decision 3): over one, prikk
/// 0.63's own way out *is* `prikk branch switch <the current branch>`, so answering *already the
/// current branch* for that target would contradict the route the Orientation view is showing at
/// the same moment.
pub const ALREADY_THE_CURRENT_BRANCH: &str = "this is already the current branch.";

/// **A closed branch is not switched to** (RFC 045 decision 6; moved into core by RFC 083
/// decision 3).
///
/// **The same sentence the program has said since RFC 045**, in the one place every closed-branch
/// decision is now made. The program keeps answering `s` from the picker's own list, as it does
/// for [`ALREADY_THE_CURRENT_BRANCH`] -- being told by the list you are looking at beats being
/// told by a spawn -- and [`switch_preview`] asks the same question of a list it reads itself, so
/// a caller that reaches the preview by another route gets the same answer.
///
/// **No reopen clause here**, unlike the writers' sentence: a reader who wants to work on this
/// branch is told to switch to an open one, and reopening a branch in order to switch to it is a
/// different intention from the one `s` expressed.
pub const CLOSED_IS_NOT_SWITCHED_TO: &str = "this branch is closed; switch to an open one.";

/// The first prikk that refuses this switch itself (RFC 074 F4; prikk 0.59.0's `### Output
/// changes`, answering stikk's letter 024 §4).
///
/// Below it, prikk **writes**: at 0.52 it wrote the target's sealed files and left the queued ones
/// absent; at 0.58 it reported `files deleted: 1` and the queued file was gone from the worktree.
/// That is what [`WORK_IS_QUEUED_FOR_THIS_BRANCH`] exists to prevent, and why the guard stays at
/// every version below this one.
pub const PRIKK_REFUSES_THE_SWITCH_FROM_MINOR: u32 = 59;

/// **Why stikk will not switch to a branch the queue holds work for** (decision 6, F5).
///
/// Measured at 0.52.0: prikk allows it and writes the target's **sealed** files only. The queued
/// files are then absent from the worktree, `worktree-status` reports them missing, and the next
/// `commit --from-worktree` would queue their deletion.
///
/// **Re-measured at 0.58** (RFC 063 F3, decision 3), where it is sharper: prikk reports
/// `files deleted: 1` and the queued file is **gone from the worktree**, `worktree-status` then
/// says the worktree is behind the target, and the next commit is refused. Nothing is lost —
/// sealing puts the work into the block — but the reader watches their own file vanish, so the
/// guard stays at every version and its words say what a switch would do rather than what the
/// report would show.
///
/// The words hold below 0.56 too, where the work was simply absent from the target's sealed files.
pub const WORK_IS_QUEUED_FOR_THIS_BRANCH: &str = "work is queued for this branch; seal it first. A switch now would take those files out of \
     your folder until they are sealed.";

/// **Why stikk will not switch without a file plan** (decision 6).
///
/// `FR-053` is that the user confirms the plan, not the idea. Where the current branch cannot be
/// compared -- prikk reports no current branch, or one it cannot resolve, or the branch has no
/// published history -- there is nothing to compare from, so there is no plan to show and no
/// switch offered. prikk's own command is the way out, and it writes only files that are absent
/// or already identical (F3).
pub const NO_FILE_PLAN: &str = "stikk cannot list what this switch would write, so it does not offer it. prikk's own \
     `prikk branch switch heads/<name>` does the switch; it writes only files that are absent or \
     already identical, and refuses rather than overwrite your work.";

/// What a switch can say before it runs.
#[derive(Debug)]
pub enum SwitchPreview {
    /// stikk will not run it, and says why in its own voice.
    Blocked(String),
    /// Ready to confirm.
    Ready {
        /// The confirmation token.
        token: Box<PreviewToken>,
    },
}

/// **stikk's own reason, below the band** (decision 4; `C-T4d`), given the minor prikk reported.
#[must_use]
pub fn switch_unavailable(minor: u32) -> String {
    format!(
        "Switching branch needs prikk ≥ 0.{SWITCH_FROM_MINOR} — this prikk is 0.{minor}. Below \
         0.{SWITCH_FROM_MINOR} stikk cannot read the comparison the preview is made of, and a \
         switch is not offered without the list of files it would write. The rest of stikk works."
    )
}

/// Preview switching to `target`.
///
/// **Reads the plan itself**, so what the confirmation restates is what the repository holds now.
/// The three blocked cases that need no plan are decided before the comparison is read, so a
/// switch stikk will not make never costs a `diff`.
///
/// # Errors
/// Propagates any [`StikkError`] the orientation read raises, and every one the comparison
/// raises **except a refusal**. A comparison prikk *refused* is the fourth blocked case, because
/// a switch stikk cannot describe is one stikk does not offer; a comparison a **lock** or the
/// environment stopped is not a fact about the plan at all, and travels as itself.
pub fn switch_preview(prikk: &impl Prikk, repo: &Path, target: &str) -> Result<SwitchPreview> {
    let target = target.to_string();
    let intent = Intent {
        category: RequestCategory::Materialization,
        operation: SWITCH_OPERATION,
    };
    let (view, token): (ReadView, _) = confirm::preview(prikk, repo, intent, || {
        let orientation = prikk.orientation(repo)?;
        // **A stopped checkout or switch is the first thing asked, at every version and for every
        // target** (RFC 078 decision 3). prikk 0.63 names one command as the way out of it --
        // usually `prikk branch switch <the current branch>` -- and stikk does not run routes
        // (`NO_FILE_PLAN` says why a switch stikk cannot list is not offered), so it blocks with
        // **the same sentence the commit card shows**: one fact, one wording, prikk's commands
        // verbatim.
        //
        // **Before the *already the current branch* arm,** which would otherwise answer *this is
        // already the current branch* for exactly the command prikk is telling the reader to run.
        // **And before the plan is read at all:** a switch stikk will not make costs no `diff`.
        //
        // **Every target, and every prikk version.** Below 0.63 prikk *ran* a switch to another
        // branch over a stopped run and cleared the marker, leaving the stopped run's files to be
        // committed as the reader's own -- 0.63's own *Fixed* entry. One rule at every version is
        // what keeps stikk from handing a reader that state on an older prikk.
        if let Some(routes) = &orientation.interrupted_materialization {
            return Ok(blocked(&interrupted_sentence(routes)));
        }
        // **A closed current branch is a branch to switch away from** (RFC 084 decision 2): it is
        // where the reader is, the worktree holds its files, and the `diff` that makes the plan
        // reads it like any other ref. Switching *to* a closed branch is what stikk refuses, three
        // arms below, from the list's own flag.
        let current = match &orientation.current_branch {
            CurrentBranch::Branch(current) | CurrentBranch::Closed(current) => {
                current.as_str().to_string()
            }
            // prikk names no current branch, or one it cannot resolve: nothing to compare from.
            CurrentBranch::NotReported | CurrentBranch::Unresolved(_) => {
                return Ok(blocked(NO_FILE_PLAN));
            }
        };
        if current == target {
            return Ok(blocked(ALREADY_THE_CURRENT_BRANCH));
        }
        // **RFC 083 decision 3**: the program answers this from the picker's list before a
        // preview is ever asked for, and this is the same question asked of a list read here --
        // so the rule holds however `switch_preview` is reached. **After the stopped-run and
        // already-current arms**, which are about the state the reader is in rather than the
        // target they chose.
        if crate::refs::is_a_closed_branch(&prikk.refs(repo)?.refs, &target) {
            return Ok(blocked(CLOSED_IS_NOT_SWITCHED_TO));
        }
        // **F5, and only F5** (§6 trap 4). Work queued for *another* ref is prikk's own refusal,
        // which already names the way out; widening this guard would take a decision from prikk
        // that prikk makes better.
        //
        // **Below 0.59 only** (RFC 074 decision 4). From 0.59 prikk refuses this switch itself,
        // before any write, and names the paths and the seal that keeps them. Two refusals for one
        // state would be stikk repeating a decision prikk has already made, in weaker words than
        // prikk's; so above the band stikk asks, prikk refuses, and the refusal card shows prikk's
        // own sentence — with Seal offered beside it, because that sentence names a command a
        // stikk user cannot run.
        if prikk.handshake()?.version.minor < PRIKK_REFUSES_THE_SWITCH_FROM_MINOR
            && orientation.queued_patches > 0
            && orientation.queued_target.as_deref() == Some(target.as_str())
        {
            return Ok(blocked(WORK_IS_QUEUED_FOR_THIS_BRANCH));
        }
        let comparison = Comparison::Points {
            from: current.clone(),
            to: target.clone(),
        };
        let diff = match prikk.diff(repo, &comparison) {
            Ok(DiffReport::Listed(diff)) => diff,
            // **Below the band, or a comparison prikk refused** -- an unpublished current branch
            // among them, which refuses with *"does not exist"*. Either way there is no plan,
            // and stikk says that rather than passing on a sentence about the branch the reader
            // is standing on.
            Ok(DiffReport::Unreported) | Err(StikkError::Refusal { .. }) => {
                return Ok(blocked(NO_FILE_PLAN));
            }
            // **Everything else travels as itself** (review v1 C1). A lock conflict, an
            // environment fault or an internal error says nothing about whether a plan exists:
            // the way out of a held lock is not `prikk branch switch`, and a lock has its own
            // handling everywhere else in stikk. Answering *no file plan* here would hide a
            // failure behind a sentence about something that is not wrong.
            Err(other) => return Err(other),
        };
        let Some(plan) = FilePlan::classify(&diff) else {
            return Ok(blocked(INCOMPLETE_PLAN));
        };
        let tip = prikk
            .history(repo, &target, 1)
            .ok()
            .and_then(|history| history.blocks.first().map(|block| short(&block.block_id)));
        // RFC 047 review v1 C1: a switch names where it is going, and `Switch branch` plus the
        // file plan below say the rest -- there is no pair whose order could be read backwards.
        let mut target_ids = vec![
            crate::confirm::TargetId::bare(current),
            crate::confirm::TargetId::bare(target.clone()),
        ];
        target_ids.extend(tip.map(crate::confirm::TargetId::bare));
        Ok((
            ReadView::Ready,
            ConfirmationSummary {
                operation: "Switch branch".to_string(),
                target_ids,
                // **`written` and `deleted`, not `files written`** — the renderer draws
                // `{count} {label}`, and "1 files deleted" is a sentence nobody wrote on
                // purpose. The row marks below use the same two words.
                counts: vec![
                    (CountKind::Written, plan.written.len() as u64),
                    (CountKind::Deleted, plan.deleted.len() as u64),
                ],
                // **No key** (decision 2). prikk needs none, so the card says so rather than
                // naming a capability the operation never consumes.
                capability: None,
                consequence: consequence(plan.is_empty()),
                target_name: None,
                signing_key_id: None,
                signing_key_claim: crate::confirm::KeyClaim::None,
                signing_key_is_published_example: false,
                branch_notice: None,
                unsound: None,
                freezes: None,
                history_notice: None,
                declaration_notices: Vec::new(),
                notices: Vec::new(),
                message_note: None,
                materializes: Some(plan),
                merge_plan: None,
                preamble: None,
                undo_plan: None,
                records: None,
                asides: Vec::new(),
            },
        ))
    })?;
    Ok(match view {
        ReadView::Blocked(reason) => SwitchPreview::Blocked(reason),
        ReadView::Ready => SwitchPreview::Ready {
            token: Box::new(token),
        },
    })
}

/// Switch to the branch this token was previewed for.
///
/// # Errors
/// As [`switch_preview`], plus every refusal prikk raises — each of which writes nothing (F2).
pub fn switch_confirm_and_execute(
    prikk: &impl Prikk,
    repo: &Path,
    token: PreviewToken,
    readiness: stikk_model::Readiness,
    evidence: Evidence,
    target: &str,
) -> Result<Outcome<SwitchResult>> {
    let confirmed = confirm::confirm(prikk, repo, token, readiness, evidence)?;
    confirm::execute(prikk, repo, confirmed, || prikk.switch_branch(repo, target))
}

/// **Why stikk will not switch on a plan with a hole in it** (§6 trap 2).
pub const INCOMPLETE_PLAN: &str = "stikk cannot list every file this switch would change, so it does not offer it: prikk's \
     comparison holds a path or a kind of change stikk has not measured. A plan you confirm has \
     to be the whole plan.";

/// The sentence under the counts, in stikk's own words — **with no name in it** (RFC 044 review
/// C1): `consequence` is drawn unescaped, and every name is already restated in `target_ids`.
fn consequence(empty: bool) -> String {
    let opening = if empty {
        "The two branches hold the same files, so the switch moves the pointer and writes nothing."
    } else {
        "The worktree will be rewritten to the target's files."
    };
    format!(
        "{opening} Untracked files are not touched. prikk refuses, writing nothing, if a tracked \
         file has changes or an untracked file is in the way, and switching back restores every \
         byte."
    )
}

/// An object id, shortened the way History, seal and RFC 044's previews already shorten one.
fn short(id: &str) -> String {
    id.chars().take(crate::confirm::SHORT_ID_CHARS).collect()
}

/// The two shapes the read can produce -- never exposed; [`switch_preview`] unwraps it, attaching
/// the token to `Ready` alone (seal's own shape, for its own reason).
enum ReadView {
    Blocked(String),
    Ready,
}

/// A blocked preview still needs a summary for the token; nothing shows it.
fn blocked(reason: &str) -> (ReadView, ConfirmationSummary) {
    (
        ReadView::Blocked(reason.to_string()),
        ConfirmationSummary {
            operation: "Blocked".to_string(),
            target_ids: Vec::new(),
            counts: Vec::new(),
            capability: None,
            consequence: reason.to_string(),
            target_name: None,
            signing_key_id: None,
            signing_key_claim: crate::confirm::KeyClaim::None,
            signing_key_is_published_example: false,
            branch_notice: None,
            unsound: None,
            freezes: None,
            history_notice: None,
            declaration_notices: Vec::new(),
            notices: Vec::new(),
            message_note: None,
            materializes: None,
            merge_plan: None,
            preamble: None,
            undo_plan: None,
            records: None,
            asides: Vec::new(),
        },
    )
}

#[cfg(test)]
mod tests;

/// The branch prikk's own refusal says to seal, if it says so (RFC 074 decision 4).
///
/// From 0.59 prikk refuses a switch, a merge, an `--adopt` import or a `branch create` whose write
/// would overwrite work another ref's queue holds, and names the seal that keeps the files:
///
/// ```text
/// refusing to switch to heads/feature: its queue holds 1 commit(s) that change queued.txt, which
/// the switch would overwrite or delete on disk (nothing was written)
/// … `prikk seal --allow-no-audit --ref heads/feature` publishes them and keeps your files
/// ```
///
/// That command is **stikk's Seal for that branch**, so the refusal card offers it. prikk builds
/// the clause one way for all four refusals and both of its wordings (`queue_held.rs`'s
/// `refusal_sentence`, read at the 0.59.0 tag), which is why one prefix finds it.
///
/// **This is the one place a next-step is decided by prikk's words**, and the card's own rule says
/// so. Three things keep it inside `C-T2b`: the name is prikk's, not a user's display string; it is
/// parsed only out of prikk's exact command clause and **validated as a ref name**, so a sentence
/// that does not carry one offers nothing; and the offer is navigation to the seal ceremony, which
/// restates the ref and takes its own consent — never a mutation this card performs.
#[must_use]
pub fn seal_offer(message: &str) -> Option<String> {
    /// prikk's clause, verbatim up to the ref it names.
    const SEAL_CLAUSE: &str = "`prikk seal --allow-no-audit --ref ";

    let rest = message.split_once(SEAL_CLAUSE)?.1;
    // The ref runs to the closing backtick prikk always writes; no backtick, no offer.
    let reff = rest.split_once('`')?.0;
    // A ref name, or nothing. prikk's words still stand alone on the card either way.
    stikk_model::RefName::parse(reff).ok()?;
    Some(reff.to_string())
}

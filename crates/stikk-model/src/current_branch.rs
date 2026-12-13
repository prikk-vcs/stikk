//! prikk's current branch, as prikk's own `status` report names it (RFC 030 decision 1).
//!
//! From prikk 0.42, `.prikk/current-branch` names a default for `--ref` — *"a default, never an
//! authority"* in prikk's words, and not a HEAD. stikk never reads that file (`CON-1`); it reads the
//! `current branch:` line prikk prints in `status`, which the seam already parses.

use crate::RefName;

/// What prikk's `status` report says about its current branch.
///
/// **Four states, kept apart in the type** rather than folded into an `Option<String>` (`C-T2c′`):
/// "this prikk has no pointer", "prikk has a pointer it cannot resolve", "prikk names this branch" and
/// "prikk names this branch, and it is closed" are four different facts, and the change token hashes each
/// distinctly so no two of them can compose the same token.
///
/// **A closed current branch is still the branch the reader is on** (RFC 084 decision 2). Reads go on
/// reading it; what changes is that every screen which says where the reader is can say that it is closed,
/// instead of leaving them to learn it by trying to write. The writers were never in danger: RFC 083's
/// guards read the ref list's own `closed` flag, because they act on the **focused** ref, which needn't be
/// the current branch at all.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CurrentBranch {
    /// Below prikk 0.42, which prints no `current branch:` line: there is no pointer to report.
    NotReported,
    /// prikk has a pointer it cannot resolve — malformed, or naming a branch that is missing.
    /// Carries prikk's text after the label **verbatim** (`ER-02`), e.g.
    /// ``<unresolved; run `prikk doctor`>`` at prikk 0.42.0.
    ///
    /// **A closed current branch lands here below prikk 0.66 and nowhere else from it.** Up to 0.65 prikk
    /// reported one as `null`, which this variant carries; from 0.66 it names the branch and the row in
    /// `branch list --all` says it is closed, so it arrives as [`Self::Closed`]
    /// (`stikk_prikk::CLOSED_CURRENT_BRANCH_NAMED_FROM_MINOR`).
    Unresolved(String),
    /// The branch prikk's `--ref` default names, validated as a ref name at the parse boundary.
    Branch(RefName),
    /// **The branch prikk's `--ref` default names, which is closed** (prikk ≥ 0.66; RFC 084 decision 2).
    ///
    /// The name is prikk's `status` report's; *closed* is the flag on that branch's own row in
    /// `prikk branch list --all --format json`, which is the row prikk designed for the fact (its letter
    /// 044). Two reads answer it, and the seam refuses to guess [`Self::Branch`] if the list does not hold
    /// the branch `status` named.
    Closed(RefName),
}

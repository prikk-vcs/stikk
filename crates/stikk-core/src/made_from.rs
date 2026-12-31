//! **Which block a block was made from — asked once, here** (RFC 091 decision 1).
//!
//! stikk used to answer this question twice, in two places, the same wrong way: *the row below it
//! in `prikk log`*. Undo read `lineage.blocks.get(at + 1)` and History's `d` read
//! `blocks.get(at + 1)`, and both are right only while the list has no gap in it.
//!
//! **prikk's list can leave blocks out** (prikk's letter 056, measured in `m56.txt`). In letter
//! 056's case 3, Bob's `log` is `Z3, M, Y1, W` while Alice's is `Z3, Z2, Z1, M, X, W`: the row
//! below Z3 in Bob's copy is **M**, and Z3's own parent is **Z2**. Undoing Z3 there planned the
//! inverse of three blocks under a card that named one (RFC 091 F1), and `d` showed three blocks'
//! changes under the words *the previous block* (F2).
//!
//! **So the row below is not read anywhere any more**, not even as a fallback. prikk names each
//! block's own parents from 0.57 ([`stikk_prikk::PARENT_BLOCK_IDS_FROM_MINOR`]), stikk reads them
//! at the seam, and this function is the one place that turns them into an answer. A source check
//! holds the *once*: `lineage_guard.rs` in `stikk-real-binary` fails if any shipped crate indexes
//! a lineage by an offset again.
//!
//! **The four answers are the four cases, and no arm is a default.** A reader of a `_` arm would
//! get *the first block on this branch* for a merge, or a comparison against nothing at all below
//! the band — which is how both of the faults above read on the screen.

use stikk_prikk::{BlockRow, ParentsNamed};

/// **The block a block was made from**, as prikk's own report answers it (RFC 091 decision 1).
///
/// Built by [`made_from`] and by nothing else. Every caller matches it exhaustively: the whole
/// point is that *a merge*, *a root* and *this prikk does not say* are three different facts, each
/// with its own sentence, and none of them is "no parent".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MadeFrom {
    /// prikk named no parents: the first block on this branch.
    Root,
    /// Exactly one, by its object id. **It need not be in the lineage stikk loaded** — that is the
    /// whole gain: a gap below the block no longer hides its parent.
    One(String),
    /// More than one. **On `log-report-v1` prikk does not say which side the branch was on**
    /// (RFC 091 F4), so stikk does not pick one; the ids are prikk's, in prikk's order. prikk
    /// 0.73's `mainline_parent_id` answers that question, and the 0.73 re-baseline reads it.
    Merge(Vec<String>),
    /// Below [`stikk_prikk::PARENT_BLOCK_IDS_FROM_MINOR`]: this prikk's `log` does not carry the
    /// ids, so stikk cannot say. **Not a root, and not a guess.**
    NotReported,
}

/// **Which block `row` was made from**, from prikk's own `parent_block_ids` and nothing else.
///
/// **The count is the answer, not the block's `kind`.** A merge is *more than one parent*, which is
/// what makes it one; `kind == "Merge"` is prikk's word for the same fact, and the seam already
/// refuses a report whose `parent_block_ids` and `parent_count` disagree — so a block that was a
/// merge by its kind and not by its parents is a report stikk never reaches. Reading the kind here
/// as well would be a second answer to the one question this module exists to answer once.
#[must_use]
pub fn made_from(row: &BlockRow) -> MadeFrom {
    match &row.parent_block_ids {
        ParentsNamed::NotReported => MadeFrom::NotReported,
        ParentsNamed::Named(ids) => match ids.as_slice() {
            [] => MadeFrom::Root,
            [one] => MadeFrom::One(one.clone()),
            many => MadeFrom::Merge(many.to_vec()),
        },
    }
}

#[cfg(test)]
mod tests;

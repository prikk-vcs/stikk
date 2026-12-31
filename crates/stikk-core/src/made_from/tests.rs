//! `made_from` over its four answers (RFC 091 Handoff A §5).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use stikk_prikk::{BlockRow, ParentsNamed};

use super::{MadeFrom, made_from};

const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

/// One row, with the parents the case is about. **The kind is given separately** so a case can
/// put the two out of step on purpose: the answer is the parents', and this is where that is
/// proved rather than assumed.
fn row(kind: &str, parents: ParentsNamed) -> BlockRow {
    let parent_count = match &parents {
        ParentsNamed::Named(ids) => ids.len() as u64,
        ParentsNamed::NotReported => 0,
    };
    BlockRow {
        block_id: "c".repeat(64),
        ref_state_id: "r".repeat(64),
        update_seq: 7,
        kind: kind.to_string(),
        rollback_block: false,
        parents: parent_count,
        parent_block_ids: parents,
        patches: 1,
        rollback_patches: 0,
        required_attestations: 0,
        messages: Vec::new(),
        previous_ref_state: None,
    }
}

#[test]
fn no_parents_named_is_the_root() {
    assert_eq!(
        made_from(&row("Root", ParentsNamed::Named(Vec::new()))),
        MadeFrom::Root
    );
}

#[test]
fn one_parent_named_is_that_block() {
    assert_eq!(
        made_from(&row("Normal", ParentsNamed::Named(vec![A.to_string()]))),
        MadeFrom::One(A.to_string())
    );
}

/// **Both ids, in prikk's order.** stikk does not pick a side: on `log-report-v1` prikk does not
/// say which one the branch was on (RFC 091 F4).
#[test]
fn two_parents_named_is_a_merge_and_keeps_prikks_order() {
    assert_eq!(
        made_from(&row(
            "Merge",
            ParentsNamed::Named(vec![B.to_string(), A.to_string()])
        )),
        MadeFrom::Merge(vec![B.to_string(), A.to_string()])
    );
}

/// **Below the band, not reported — and that is not a root.** A reader meeting *the first block on
/// this branch* over a prikk that simply does not say would be told something stikk does not know.
#[test]
fn no_report_of_the_parents_is_not_a_root() {
    let answer = made_from(&row("Normal", ParentsNamed::NotReported));
    assert_eq!(answer, MadeFrom::NotReported);
    assert_ne!(answer, MadeFrom::Root, "the two must not read the same");
}

/// **The parents decide, not the kind.** prikk's `kind` is its word for the same fact, and the
/// seam refuses a report where the ids and `parent_count` disagree — but if a kind were ever read
/// here, a *Normal* block with two parents (which letter 056's own repository holds, under an
/// `--adopt` exchange) would be compared against one of them as if it were an ordinary block.
#[test]
fn the_kind_is_not_what_the_answer_is_read_from() {
    assert_eq!(
        made_from(&row(
            "Normal",
            ParentsNamed::Named(vec![A.to_string(), B.to_string()])
        )),
        MadeFrom::Merge(vec![A.to_string(), B.to_string()]),
        "two parents is a merge whatever prikk called the block"
    );
    assert_eq!(
        made_from(&row("Merge", ParentsNamed::Named(vec![A.to_string()]))),
        MadeFrom::One(A.to_string()),
        "one parent is one parent whatever prikk called the block"
    );
}

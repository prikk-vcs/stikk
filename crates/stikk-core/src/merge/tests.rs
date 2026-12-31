//! Tests for the baseline finder (RFC 047 decision 3).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use stikk_prikk::{BlockRow, History};

use super::*;

fn block(id: &str, seq: u64, kind: &str, parents: u64) -> BlockRow {
    BlockRow {
        block_id: id.to_string(),
        ref_state_id: format!("rs-{id}"),
        update_seq: seq,
        kind: kind.to_string(),
        rollback_block: false,
        parents,
        // **This fixture makes no claim about parentage** (RFC 091 decision 1): nothing in this
        // module asks which block a block was made from -- the baseline is the newest block two
        // lineages share, found by id -- so the rows say what a report that does not answer the
        // question says. A test that *does* read the answer names the ids (`undo/tests.rs`,
        // `app/tests.rs`).
        parent_block_ids: stikk_prikk::ParentsNamed::NotReported,
        patches: 1,
        rollback_patches: 0,
        required_attestations: 0,
        messages: Vec::new(),
        previous_ref_state: None,
    }
}

/// Newest-first, the order `prikk log` prints and [`History`] keeps.
fn lineage(reff: &str, blocks: Vec<BlockRow>) -> History {
    History {
        reff: reff.to_string(),
        blocks,
    }
}

/// The two measured lineages of `measure047.sh` scenario 1, newest-first, as 0.53.0 printed them
/// — `main` after the merge, `feature` the branch merged in. The baseline prikk accepted for that
/// merge was `88f34150`, the block both chains share.
fn measured_feature() -> History {
    lineage(
        "heads/feature",
        vec![
            block("01163541", 3, "Merge", 2),
            block("d967f478", 2, "Normal", 1),
            block("88f34150", 1, "Root", 0),
        ],
    )
}

fn measured_main() -> History {
    lineage(
        "heads/main",
        vec![
            block("9edf2f76", 3, "Normal", 1),
            block("2afe7bc4", 2, "Merge", 2),
            block("6ddf9541", 1, "Root", 0),
        ],
    )
}

#[test]
fn the_latest_shared_block_is_the_baseline() {
    let into = lineage(
        "heads/main",
        vec![
            block("mm2", 4, "Normal", 1),
            block("mm1", 3, "Normal", 1),
            block("base", 2, "Normal", 1),
            block("root", 1, "Root", 0),
        ],
    );
    let from = lineage(
        "heads/feature",
        vec![
            block("ff1", 5, "Normal", 1),
            block("base", 2, "Normal", 1),
            block("root", 1, "Root", 0),
        ],
    );
    assert_eq!(
        merge_baseline(&into, &from, 50),
        MergeBaseline::Found("base".into())
    );
}

#[test]
fn the_latest_is_taken_and_not_the_oldest_shared_block() {
    // `root` is shared too, and is the wrong answer: a baseline older than the true merge base
    // turned a confluent pair into a `Conflict` when measured (F2).
    let into = lineage(
        "heads/main",
        vec![
            block("mm1", 3, "Normal", 1),
            block("base", 2, "Normal", 1),
            block("root", 1, "Root", 0),
        ],
    );
    let from = lineage(
        "heads/feature",
        vec![
            block("ff1", 4, "Normal", 1),
            block("base", 2, "Normal", 1),
            block("root", 1, "Root", 0),
        ],
    );
    let MergeBaseline::Found(id) = merge_baseline(&into, &from, 50) else {
        panic!("expected a baseline")
    };
    assert_eq!(id, "base");
    assert_ne!(id, "root");
}

#[test]
fn a_tip_already_in_the_other_lineage_is_itself_the_baseline() {
    // `from` has nothing `into` does not: the latest shared block is `from`'s own tip.
    let into = lineage(
        "heads/main",
        vec![
            block("mm1", 3, "Normal", 1),
            block("ff1", 2, "Normal", 1),
            block("root", 1, "Root", 0),
        ],
    );
    let from = lineage(
        "heads/feature",
        vec![block("ff1", 2, "Normal", 1), block("root", 1, "Root", 0)],
    );
    assert_eq!(
        merge_baseline(&into, &from, 50),
        MergeBaseline::Found("ff1".into())
    );
}

#[test]
fn a_merge_above_the_shared_block_on_either_side_declines() {
    let shared = vec![block("base", 2, "Normal", 1), block("root", 1, "Root", 0)];
    let plain = {
        let mut blocks = vec![block("mm1", 3, "Normal", 1)];
        blocks.extend(shared.clone());
        lineage("heads/main", blocks)
    };
    let merged = {
        let mut blocks = vec![block("ff1", 4, "Merge", 2)];
        blocks.extend(shared.clone());
        lineage("heads/feature", blocks)
    };
    let also_merged = {
        let mut blocks = vec![block("gg1", 5, "Merge", 2)];
        blocks.extend(shared.clone());
        lineage("heads/other", blocks)
    };
    for (into, from, side) in [
        (&plain, &merged, "from"),
        (&merged, &plain, "into"),
        (&merged, &also_merged, "both"),
    ] {
        let MergeBaseline::None(why) = merge_baseline(into, from, 50) else {
            panic!("a merge above the shared block on {side} should decline")
        };
        assert_eq!(why, MERGED_ALREADY);
    }
}

#[test]
fn a_merge_at_or_below_the_shared_block_is_fine() {
    // Everything above the shared block is linear on both sides, which is the whole condition.
    let shared = vec![
        block("base", 3, "Merge", 2),
        block("old", 2, "Normal", 1),
        block("root", 1, "Root", 0),
    ];
    let mut into_blocks = vec![block("mm1", 4, "Normal", 1)];
    into_blocks.extend(shared.clone());
    let mut from_blocks = vec![block("ff1", 5, "Normal", 1)];
    from_blocks.extend(shared);
    assert_eq!(
        merge_baseline(
            &lineage("heads/main", into_blocks),
            &lineage("heads/feature", from_blocks),
            50
        ),
        MergeBaseline::Found("base".into())
    );
}

#[test]
fn disjoint_lineages_read_whole_carry_their_own_reason() {
    let into = lineage(
        "heads/main",
        vec![block("mm1", 2, "Normal", 1), block("mr", 1, "Root", 0)],
    );
    let from = lineage(
        "heads/other",
        vec![block("ff1", 2, "Normal", 1), block("fr", 1, "Root", 0)],
    );
    assert_eq!(
        merge_baseline(&into, &from, 50),
        MergeBaseline::None(NO_SHARED_BLOCK.to_string())
    );
}

#[test]
fn a_truncated_read_is_not_called_disjoint() {
    // The same disjoint pair, with a limit the lineages reached: stikk has not proved anything.
    let into = lineage(
        "heads/main",
        vec![block("mm1", 2, "Normal", 1), block("mr", 1, "Root", 0)],
    );
    let from = lineage(
        "heads/other",
        vec![block("ff1", 2, "Normal", 1), block("fr", 1, "Root", 0)],
    );
    assert_eq!(
        merge_baseline(&into, &from, 2),
        MergeBaseline::None(LINEAGE_TRUNCATED.to_string())
    );
    // One full side is enough to doubt, even when the other is short.
    let short = lineage("heads/other", vec![block("ff1", 2, "Normal", 1)]);
    assert_eq!(
        merge_baseline(&into, &short, 2),
        MergeBaseline::None(LINEAGE_TRUNCATED.to_string())
    );
}

#[test]
fn a_full_read_that_found_a_baseline_is_not_truncated() {
    // Truncation only matters when nothing was found: the shared block was found before the end.
    let into = lineage(
        "heads/main",
        vec![block("mm1", 3, "Normal", 1), block("base", 2, "Normal", 1)],
    );
    let from = lineage(
        "heads/feature",
        vec![block("ff1", 4, "Normal", 1), block("base", 2, "Normal", 1)],
    );
    assert_eq!(
        merge_baseline(&into, &from, 2),
        MergeBaseline::Found("base".into())
    );
}

#[test]
fn an_empty_lineage_shares_nothing() {
    let empty = lineage("heads/new", Vec::new());
    let into = lineage("heads/main", vec![block("mm1", 1, "Root", 0)]);
    assert_eq!(
        merge_baseline(&into, &empty, 50),
        MergeBaseline::None(NO_SHARED_BLOCK.to_string())
    );
    assert_eq!(
        merge_baseline(&empty, &into, 50),
        MergeBaseline::None(NO_SHARED_BLOCK.to_string())
    );
}

#[test]
fn the_two_merge_signals_agree() {
    // Measured at 0.53.0 on a real merged lineage: `kind` and `parent_count` say the same thing.
    // The finder checks both, so this pins the shape the measurement showed rather than the
    // finder's own behaviour.
    for lineage in [measured_feature(), measured_main()] {
        for block in &lineage.blocks {
            assert_eq!(
                block.kind == "Merge",
                block.parents > 1,
                "{} in {}",
                block.block_id,
                lineage.reff
            );
        }
    }
}

#[test]
fn either_signal_alone_declines() {
    // If the two ever disagree, the block is one stikk does not understand -- and that is not a
    // reason to merge across it.
    let shared = vec![block("base", 1, "Root", 0)];
    for odd in [block("x", 2, "Merge", 1), block("x", 2, "Normal", 2)] {
        let mut blocks = vec![odd];
        blocks.extend(shared.clone());
        let MergeBaseline::None(why) = merge_baseline(
            &lineage("heads/main", blocks),
            &lineage("heads/feature", shared.clone()),
            50,
        ) else {
            panic!("a block with one merge signal should decline")
        };
        assert_eq!(why, MERGED_ALREADY);
    }
}

#[test]
fn the_measured_scenario_one_lineages_decline_after_their_merge() {
    // Both measured lineages carry a `Merge` block and share nothing -- scenario 1's repository
    // after its merge. stikk declines, and does so for the reason it can prove.
    assert_eq!(
        merge_baseline(&measured_main(), &measured_feature(), 50),
        MergeBaseline::None(NO_SHARED_BLOCK.to_string())
    );
}

#[test]
fn the_band_reason_names_the_minor_and_the_floor() {
    let why = merge_unavailable(41);
    assert!(why.contains("0.42"), "{why}");
    assert!(why.contains("0.41"), "{why}");
    assert_eq!(MERGE_FROM_MINOR, 42);
}

// ---------------------------------------------------------------------------------------------
// The view (decision 4): the baseline is found first, and prikk is asked only when it is truthful
// ---------------------------------------------------------------------------------------------

use std::path::Path;

use stikk_prikk::{MergeOutcome, NullBackend};

/// Two lineages that share `88f34150` with nothing merged above it -- the shape of scenario 1
/// *before* its merge, which is when a merge is actually offered.
fn sharing_backend() -> NullBackend {
    NullBackend::supported()
        .with_history_of(
            "heads/main",
            lineage(
                "heads/main",
                vec![
                    block("6d17f5f2", 3, "Normal", 1),
                    block("88f34150", 1, "Root", 0),
                ],
            ),
        )
        .with_history_of(
            "heads/feature",
            lineage(
                "heads/feature",
                vec![
                    block("d967f478", 2, "Normal", 1),
                    block("88f34150", 1, "Root", 0),
                ],
            ),
        )
}

const PLAN: &[&str] = &[
    "merge plan",
    "baseline block: 88f34150e099",
    "status: ConfluentSubset",
    "evidence outcome: Confluent",
];

#[test]
fn the_view_carries_both_names_the_baseline_and_the_plan_verbatim() {
    let backend = sharing_backend().with_merge_plan(
        PLAN.iter().map(ToString::to_string).collect(),
        MergeOutcome::Confluent,
    );
    let read =
        merge_plan_view(&backend, Path::new("."), "heads/main", "heads/feature", 50).unwrap();
    let MergePlanRead::Read(view) = read else {
        panic!("expected a plan")
    };
    assert_eq!(view.into, "heads/main");
    assert_eq!(view.from, "heads/feature");
    assert_eq!(view.baseline, "88f34150");
    assert_eq!(view.outcome, MergeOutcome::Confluent);
    assert_eq!(view.lines, PLAN);
}

#[test]
fn a_conflicting_plan_is_read_the_same_way() {
    // Decision 2: the outcome decides only whether a merge is *offered*; the read itself succeeds
    // for all eight words, and the lines are shown either way.
    let backend = sharing_backend().with_merge_plan(
        vec![
            "evidence outcome: Conflict".into(),
            "reason: pair_conflict".into(),
        ],
        MergeOutcome::Conflict,
    );
    let MergePlanRead::Read(view) =
        merge_plan_view(&backend, Path::new("."), "heads/main", "heads/feature", 50).unwrap()
    else {
        panic!("expected a plan")
    };
    assert_eq!(view.outcome, MergeOutcome::Conflict);
    assert!(!view.outcome.is_confluent());
    assert_eq!(view.lines.len(), 2);
}

#[test]
fn no_truthful_baseline_asks_prikk_for_no_plan() {
    let merged = lineage(
        "heads/feature",
        vec![block("ff1", 4, "Merge", 2), block("88f34150", 1, "Root", 0)],
    );
    let backend = sharing_backend()
        .with_history_of("heads/feature", merged)
        // A plan that would succeed if asked for: the decline has to come from the baseline.
        .with_merge_plan(vec!["unreachable".into()], MergeOutcome::Confluent);
    assert_eq!(
        merge_plan_view(&backend, Path::new("."), "heads/main", "heads/feature", 50).unwrap(),
        MergePlanRead::Declined(MERGED_ALREADY.to_string())
    );
}

#[test]
fn below_the_band_the_view_declines_in_stikks_voice() {
    // `NullBackend::supported()` leaves `merge_plan` at `Unavailable`, which is what the seam
    // answers below the band without spawning.
    assert_eq!(
        merge_plan_view(
            &sharing_backend(),
            Path::new("."),
            "heads/main",
            "heads/feature",
            50
        )
        .unwrap(),
        MergePlanRead::Declined(PLAN_UNAVAILABLE.to_string())
    );
}

#[test]
fn prikks_refusal_of_the_plan_travels_verbatim() {
    // `ER-02`: a baseline prikk rejects is prikk's sentence, not stikk's paraphrase.
    let backend = sharing_backend().with_merge_plan_refusal(
        "baseline Block 88f34150e099 is not an ancestor of target Block …",
    );
    let error =
        merge_plan_view(&backend, Path::new("."), "heads/main", "heads/feature", 50).unwrap_err();
    assert!(
        error.to_string().contains("is not an ancestor of target"),
        "{error}"
    );
}

#[test]
fn a_history_refusal_is_not_dressed_as_a_missing_baseline() {
    let backend = NullBackend::supported()
        .with_history_refusal("ref heads/gone does not exist")
        .with_merge_plan(vec!["unreachable".into()], MergeOutcome::Confluent);
    let error =
        merge_plan_view(&backend, Path::new("."), "heads/gone", "heads/feature", 50).unwrap_err();
    assert!(error.to_string().contains("does not exist"), "{error}");
}

#[test]
fn the_lineage_limit_is_the_one_history_lists() {
    assert_eq!(MERGE_LINEAGE_LIMIT, 200);
}

// ---------------------------------------------------------------------------------------------
// The preview (decision 6): everything read again, because everything can have changed
// ---------------------------------------------------------------------------------------------

use stikk_prikk::{Orientation, RefEntry};

fn ref_entry(name: &str, closed: bool) -> RefEntry {
    RefEntry {
        name: name.to_string(),
        id: "e".repeat(64),
        closed,
        received: false,
    }
}

fn orientation(current: &str, queued: u64, target: Option<&str>) -> Orientation {
    Orientation {
        queued_patches: queued,
        queued_target: target.map(str::to_string),
        main_ref_state: None,
        trailing_partial_wal_bytes: 0,
        interrupted_materialization: None,
        active_patch_warning: None,
        current_branch: stikk_model::CurrentBranch::Branch(
            stikk_model::RefName::parse(current).expect("a ref name"),
        ),
    }
}

/// A repository where the merge is offered: two branches sharing `88f34150e099`, neither of them
/// current, nothing queued, and a confluent plan.
fn mergeable() -> NullBackend {
    sharing_backend()
        .with_refs(vec![
            ref_entry("heads/main", false),
            ref_entry("heads/feature", false),
        ])
        .with_orientation(orientation("heads/other", 0, None))
        .with_merge_plan(
            vec!["evidence outcome: Confluent".into()],
            MergeOutcome::Confluent,
        )
}

fn preview(backend: &NullBackend, shown: &str) -> MergePreview {
    merge_preview(
        backend,
        Path::new("."),
        "heads/main",
        "heads/feature",
        shown,
        50,
    )
    .expect("a preview")
}

fn blocked_for(backend: &NullBackend, shown: &str) -> String {
    match preview(backend, shown) {
        MergePreview::Blocked(reason) => reason,
        MergePreview::Ready { .. } => panic!("expected a block"),
    }
}

#[test]
fn a_ready_preview_restates_both_names_the_baseline_and_the_adopted_tip() {
    let MergePreview::Ready { token } = preview(&mergeable(), "88f34150") else {
        panic!("expected a ready preview")
    };
    let summary = token.summary();
    assert_eq!(summary.operation, "Merge");
    // **from, into, the baseline, the adopted tip -- each with stikk's own word for it**
    // (review v1 C1). The labels are the point: four bare ids leave a reader unable to tell
    // which branch gains the merge block, and the wrong `into` costs a worktree (F3).
    assert_eq!(
        summary.target_ids,
        vec![
            crate::confirm::TargetId::named("from", "heads/feature"),
            crate::confirm::TargetId::named("into", "heads/main"),
            crate::confirm::TargetId::named("baseline", "88f34150"),
            crate::confirm::TargetId::named("from's tip", "d967f478"),
        ]
    );
    // **No name in the consequence** (RFC 044 C1): it is drawn unescaped.
    assert!(
        !summary.consequence.contains("heads/"),
        "{}",
        summary.consequence
    );
    // prikk's plan rides along, to be restated under the card.
    assert_eq!(
        summary.merge_plan.as_deref(),
        Some(["evidence outcome: Confluent".to_string()].as_slice())
    );
    // A merge is signed, and the card says by whom.
    assert_eq!(
        summary.capability,
        Some(stikk_model::Capability::Maintainer)
    );
}

#[test]
fn every_guard_is_asked_again_at_preview() {
    // Into the branch the repository is now on (F3) -- the case that can newly become true
    // between the view opening and `Enter`.
    assert_eq!(
        blocked_for(
            &mergeable().with_orientation(orientation("heads/main", 0, None)),
            "88f34150"
        ),
        INTO_THE_CURRENT_BRANCH
    );
    // Work queued for the branch merged into (F4).
    assert_eq!(
        blocked_for(
            &mergeable().with_orientation(orientation("heads/other", 2, Some("heads/main"))),
            "88f34150"
        ),
        WORK_IS_QUEUED_FOR_INTO
    );
    // Either side closed since the view opened …
    for closed in ["heads/main", "heads/feature"] {
        let refs = vec![
            ref_entry("heads/main", closed == "heads/main"),
            ref_entry("heads/feature", closed == "heads/feature"),
        ];
        assert_eq!(
            blocked_for(&mergeable().with_refs(refs), "88f34150"),
            CLOSED_IS_NOT_MERGED,
            "closed: {closed}"
        );
    }
    // … or a tag on either side, whichever side names it.
    let with_tag = mergeable().with_refs(vec![
        ref_entry("heads/main", false),
        ref_entry("heads/feature", false),
        ref_entry("tags/v1", false),
    ]);
    for (into, from) in [("heads/main", "tags/v1"), ("tags/v1", "heads/feature")] {
        let MergePreview::Blocked(reason) =
            merge_preview(&with_tag, Path::new("."), into, from, "88f34150", 50)
                .expect("a preview")
        else {
            panic!("a tag is never merged: {into} <- {from}")
        };
        assert_eq!(reason, TAGS_ARE_NOT_MERGED, "{into} <- {from}");
    }
}

#[test]
fn the_same_branch_twice_is_blocked_before_anything_is_read() {
    // No refs, no orientation, no plan scripted: reaching any of them would be the bug.
    let bare = NullBackend::supported().with_refs_refusal("nothing should ask");
    let blocked = merge_preview(
        &bare,
        Path::new("."),
        "heads/main",
        "heads/main",
        "88f34150",
        50,
    )
    .expect("a preview");
    let MergePreview::Blocked(reason) = blocked else {
        panic!("a branch is never merged into itself")
    };
    assert_eq!(reason, THE_SAME_BRANCH_TWICE);
}

#[test]
fn a_baseline_that_moved_blocks_rather_than_confirming_an_old_plan() {
    // The card was built from a block that is no longer the one they parted from.
    assert_eq!(blocked_for(&mergeable(), "aaaaaaaa"), THE_BASELINE_MOVED);
}

#[test]
fn a_plan_that_is_no_longer_confluent_blocks_and_names_prikks_word() {
    for outcome in [
        MergeOutcome::Conflict,
        MergeOutcome::Deferred,
        MergeOutcome::EvidenceFailure,
    ] {
        let backend = mergeable().with_merge_plan(vec!["evidence outcome: …".into()], outcome);
        let reason = blocked_for(&backend, "88f34150");
        assert!(reason.contains(outcome.name()), "{reason}");
        assert!(reason.contains("Nothing was written"), "{reason}");
    }
}

#[test]
fn no_truthful_baseline_blocks_the_preview_too() {
    let merged = lineage(
        "heads/feature",
        vec![block("ff1", 4, "Merge", 2), block("88f34150", 1, "Root", 0)],
    );
    assert_eq!(
        blocked_for(
            &mergeable().with_history_of("heads/feature", merged),
            "88f34150"
        ),
        MERGED_ALREADY
    );
}

#[test]
fn the_view_keeps_prikks_full_baseline_and_shortens_only_for_the_reader() {
    let long = "88f34150e09929a618d75865609d7ba5d88a6f24937dbbb6f53d2214a1312d52";
    let backend = NullBackend::supported()
        .with_history_of(
            "heads/main",
            lineage(
                "heads/main",
                vec![block("mm1", 3, "Normal", 1), block(long, 1, "Root", 0)],
            ),
        )
        .with_history_of(
            "heads/feature",
            lineage(
                "heads/feature",
                vec![block("ff1", 2, "Normal", 1), block(long, 1, "Root", 0)],
            ),
        )
        .with_merge_plan(vec!["x".into()], MergeOutcome::Confluent);
    let MergePlanRead::Read(view) =
        merge_plan_view(&backend, Path::new("."), "heads/main", "heads/feature", 50).unwrap()
    else {
        panic!("expected a plan")
    };
    // **The full id**, because that is what the merge itself is run with …
    assert_eq!(view.baseline, long);
    // … and the short one only where a reader looks at it.
    assert_eq!(view.baseline_short(), "88f34150e099");
}

// ---------------------------------------------------- RFC 063: a merge into the current branch

/// **The guard is a version gate now** (RFC 063 decision 2, F2). At 0.55 a merge into the branch
/// the repository is on left the worktree behind its new tip, and stikk refused it; at 0.56 prikk
/// materializes the merged files, so the merge a reader asked for is the merge they get.
#[test]
fn merging_into_the_current_branch_is_refused_below_0_56_and_offered_from_it() {
    let on_main = |minor: u32| {
        mergeable()
            .with_version(0, minor, 0)
            .with_orientation(orientation("heads/main", 0, None))
    };
    assert_eq!(
        blocked_for(&on_main(55), "88f34150"),
        INTO_THE_CURRENT_BRANCH,
        "at 0.55 the merged files would not be in the worktree (RFC 047 F3)"
    );
    let MergePreview::Ready { token } = preview(&on_main(56), "88f34150") else {
        panic!("from 0.56 the merge is offered")
    };
    // **And the card says what it will do to the reader's own folder.**
    assert!(
        token
            .summary()
            .consequence
            .contains(MERGE_WRITES_THIS_WORKTREE),
        "{}",
        token.summary().consequence
    );
    // The clause it replaces is gone: a card that said both would contradict itself.
    assert!(
        !token
            .summary()
            .consequence
            .contains("Nothing is written to the worktree"),
        "{}",
        token.summary().consequence
    );
}

/// **The line is only for that one case.** A merge into another branch writes no file at any
/// version, and its card still says so.
#[test]
fn the_worktree_line_is_absent_for_a_merge_into_another_branch() {
    for minor in [55, 56, 58] {
        let backend = mergeable().with_version(0, minor, 0);
        let MergePreview::Ready { token } = preview(&backend, "88f34150") else {
            panic!("0.{minor}: the merge is offered")
        };
        let consequence = &token.summary().consequence;
        assert!(
            !consequence.contains(MERGE_WRITES_THIS_WORKTREE),
            "0.{minor}: {consequence}"
        );
        assert!(
            consequence.contains("Nothing is written to the worktree"),
            "0.{minor}: {consequence}"
        );
    }
}

/// **Work queued for the branch merged into still declines, at every version** (RFC 063 decision
/// 2's last line): it is a different fact from F3, and 0.56 changed nothing about it.
#[test]
fn work_queued_for_into_declines_at_every_version() {
    for minor in [55, 56, 58] {
        let backend = mergeable()
            .with_version(0, minor, 0)
            .with_orientation(orientation("heads/other", 2, Some("heads/main")));
        assert_eq!(
            blocked_for(&backend, "88f34150"),
            WORK_IS_QUEUED_FOR_INTO,
            "0.{minor}"
        );
    }
}

/// The helper both the preview and the ref picker read, over its three answers — including the two
/// states prikk can report instead of a branch.
#[test]
fn into_current_branch_answers_the_three_cases() {
    let on = |name: &str| {
        stikk_model::CurrentBranch::Branch(stikk_model::RefName::parse(name).expect("a ref name"))
    };
    assert_eq!(
        into_current_branch(56, "heads/main", &on("heads/main")),
        IntoCurrentBranch::WritesTheWorktree
    );
    assert_eq!(
        into_current_branch(55, "heads/main", &on("heads/main")),
        IntoCurrentBranch::LeavesTheWorktreeBehind
    );
    assert_eq!(
        into_current_branch(58, "heads/main", &on("heads/other")),
        IntoCurrentBranch::No,
        "another branch is not this question"
    );
    for reported in [
        stikk_model::CurrentBranch::NotReported,
        stikk_model::CurrentBranch::Unresolved("detached".to_string()),
    ] {
        assert_eq!(
            into_current_branch(58, "heads/main", &reported),
            IntoCurrentBranch::No,
            "prikk names no branch: {reported:?}"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// RFC 079 decision 9 — Merge refuses over a stopped run, at every prikk version
// ---------------------------------------------------------------------------------------------

/// prikk's own route out of the stopped switch measured at 0.63 (RFC 078's §5 fixture).
const STOPPED_ROUTE: &str = "prikk branch switch heads/main";

/// [`mergeable`], over a checkout or switch that stopped part-way, with `current` as the branch
/// the repository is on.
fn over_a_stopped_run(current: &str) -> NullBackend {
    mergeable().with_orientation(Orientation {
        interrupted_materialization: Some(vec![STOPPED_ROUTE.to_string()]),
        ..orientation(current, 0, None)
    })
}

/// The sentence both front ends draw for it — core's, and the same one Commit, Undo and Switch
/// show (RFC 078 decision 3).
fn the_stopped_sentence() -> String {
    crate::interrupted_sentence(&[STOPPED_ROUTE.to_string()])
}

/// **The merge into another branch, over a stopped run: blocked, in prikk's route** (decision 9).
#[test]
fn rfc079_a_stopped_run_blocks_a_merge_into_another_branch() {
    assert_eq!(
        blocked_for(&over_a_stopped_run("heads/other"), "88f34150"),
        the_stopped_sentence()
    );
}

/// **And the merge into the current branch, at 0.63 — where prikk means that one** (its letter
/// 040 §3.3: into the current branch, a merge finishes the stopped switch).
///
/// stikk blocks it all the same: one rule for Commit, Undo, Switch and Merge, and the plan this
/// card was made from says nothing about finishing a switch.
#[test]
fn rfc079_a_stopped_run_blocks_a_merge_into_the_current_branch_at_0_63() {
    let backend = over_a_stopped_run("heads/main").with_version(0, 63, 0);
    assert_eq!(blocked_for(&backend, "88f34150"), the_stopped_sentence());
    // **At every version**, including the band where prikk's own merge cleared the marker and left
    // the stopped run's files to be committed (0.63's *Fixed*).
    let below = over_a_stopped_run("heads/main").with_version(0, 55, 0);
    assert_eq!(blocked_for(&below, "88f34150"), the_stopped_sentence());
}

/// **Asked before every other guard** (decision 9): over a stopped run the card says the stopped
/// run, not the second thing that is also wrong.
#[test]
fn rfc079_the_stopped_run_is_asked_before_every_other_guard() {
    let backend = over_a_stopped_run("heads/main").with_version(0, 63, 0);
    // The same branch twice, which `blocked_reason` answers first of all.
    let both_ways = merge_preview(
        &backend,
        Path::new("."),
        "heads/main",
        "heads/main",
        "88f34150",
        50,
    )
    .expect("a preview");
    match both_ways {
        MergePreview::Blocked(reason) => assert_eq!(reason, the_stopped_sentence()),
        MergePreview::Ready { .. } => panic!("expected a block"),
    }
    // A baseline that moved, which is decided after the plan is read: still the stopped run.
    assert_eq!(blocked_for(&backend, "deadbeef"), the_stopped_sentence());
}

/// **With no stopped run, nothing changed**: the same repository still arms the card.
#[test]
fn rfc079_a_merge_with_no_stopped_run_is_unchanged() {
    assert!(matches!(
        preview(&mergeable(), "88f34150"),
        MergePreview::Ready { .. }
    ));
}

// ------------------------------------- RFC 084 decision 2: the current branch, closed

/// **A closed current branch is still the current branch** (RFC 084 decision 2).
///
/// **The run that fails it:** the `let ... else` that answered `No` for `Closed`. `No` says *into*
/// is another branch, which is the one thing it is not, and the card would then have promised
/// nothing about the worktree the merge writes.
#[test]
fn rfc084_a_closed_current_branch_is_the_current_branch_here_too() {
    let closed =
        CurrentBranch::Closed(stikk_model::RefName::parse("heads/main").expect("a ref name"));
    assert_eq!(
        into_current_branch(56, "heads/main", &closed),
        IntoCurrentBranch::WritesTheWorktree
    );
    assert_eq!(
        into_current_branch(55, "heads/main", &closed),
        IntoCurrentBranch::LeavesTheWorktreeBehind
    );
    assert_eq!(
        into_current_branch(56, "heads/other", &closed),
        IntoCurrentBranch::No
    );
}

// ------------------------------------- RFC 086 decisions 2, 3 and 7

/// **From prikk 0.68 the baseline is prikk's, and no history is read for one** (RFC 086 decision
/// 2).
///
/// The lineages here are the ones stikk's own finder **declines**: `heads/feature` holds a merge
/// block above the shared one, which is `MERGED_ALREADY`'s case and the merge stikk has refused
/// for five releases. At the band it is offered, from the block prikk names.
///
/// **The run that fails it:** the finder asked at 0.68 — the test below pins both sides of the
/// band from one pair of lineages, so a band read the wrong way round fails by name.
#[test]
fn rfc086_at_the_band_prikk_finds_the_baseline_and_stikk_shows_it() {
    let merged = lineage(
        "heads/feature",
        vec![block("ff1", 4, "Merge", 2), block("88f34150", 1, "Root", 0)],
    );
    let scripted = |minor: u32| {
        sharing_backend()
            .with_version(0, minor, 0)
            .with_history_of("heads/feature", merged.clone())
            .with_merge_plan(
                vec!["baseline block: 8e366600af69".into()],
                MergeOutcome::Confluent,
            )
            // prikk's own choice: the block the first merge joined, which stikk never passed and
            // its finder would never reach.
            .with_merge_plan_baseline("8e366600af69")
            .with_merge_plan_adopting(1)
    };

    let MergePlanRead::Read(view) = merge_plan_view(
        &scripted(stikk_prikk::MERGE_FINDS_BASE_FROM_MINOR),
        Path::new("."),
        "heads/main",
        "heads/feature",
        50,
    )
    .expect("a plan at the band") else {
        panic!("at the band the merge is offered, not declined");
    };
    assert_eq!(
        view.baseline, "8e366600af69",
        "the plan's own baseline, which is prikk's"
    );

    // One below it, the same repository is declined by stikk's own finder, in stikk's words.
    assert_eq!(
        merge_plan_view(
            &scripted(stikk_prikk::MERGE_FINDS_BASE_FROM_MINOR - 1),
            Path::new("."),
            "heads/main",
            "heads/feature",
            50,
        )
        .expect("a read below the band"),
        MergePlanRead::Declined(MERGED_ALREADY.to_string()),
    );
}

/// **The sentence tells the truth** (RFC 086 decision 3): it no longer says prikk does not report
/// which blocks a merge joined — which was false, and measured false at 0.67 and 0.68 — and it
/// names the version from which stikk can find a baseline after a merge.
///
/// **The way out is one text**, shared with the ambiguous-baseline sentence.
#[test]
fn rfc086_the_declined_sentence_says_what_is_true() {
    assert!(
        !MERGED_ALREADY.contains("prikk does not report"),
        "the false clause is gone: {MERGED_ALREADY}"
    );
    assert!(
        MERGED_ALREADY.contains(
            "stikk finds a baseline after a merge only with prikk 0.68 or \
                                 later"
        ),
        "{MERGED_ALREADY}"
    );
    assert!(
        MERGED_ALREADY.ends_with(BASELINE_YOU_CHOOSE),
        "the way out is the shared clause: {MERGED_ALREADY}"
    );
    assert!(
        MERGED_ALREADY.contains(&format!(
            "prikk 0.{} or later",
            stikk_prikk::MERGE_FINDS_BASE_FROM_MINOR
        )),
        "the sentence names the band's own number: {MERGED_ALREADY}"
    );
    // `LINEAGE_TRUNCATED` is shown below the band too, and is unchanged.
    assert!(LINEAGE_TRUNCATED.contains("no shared block"));
}

/// **A criss-cross prikk will not pick a baseline for is declined in prikk's words** (RFC 086
/// decision 2, Q1 answered A), under stikk's heading, with the shared way out after it.
#[test]
fn rfc086_an_ambiguous_baseline_is_declined_in_prikks_words() {
    let prikks_words = "precondition not met: ref heads/b2 and ref heads/b3 have 2 newest Blocks \
                        in common, 3583 and 666e; either is accepted as the baseline, so prikk \
                        does not pick one";
    let backend = sharing_backend()
        .with_version(0, 68, 0)
        .with_merge_plan_ambiguous(prikks_words);
    let MergePlanRead::Declined(reason) =
        merge_plan_view(&backend, Path::new("."), "heads/main", "heads/feature", 50)
            .expect("an ambiguous baseline is a read, not an error")
    else {
        panic!("no Confirm for a baseline prikk will not pick");
    };
    assert!(reason.starts_with(AMBIGUOUS_BASELINE), "{reason}");
    assert!(
        reason.contains(BASELINE_YOU_CHOOSE),
        "the way out: {reason}"
    );
    // **prikk's words end the text**, with nothing of stikk's after them to be read as part of
    // prikk's last clause -- see `AMBIGUOUS_BASELINE`'s note and the 0.70 measurement behind it.
    assert!(
        reason.ends_with(prikks_words),
        "prikk's words, whole and last: {reason}"
    );
    assert!(
        reason.contains(&format!("{PRIKKS_OWN_REASON} {prikks_words}")),
        "and introduced as prikk's: {reason}"
    );
}

/// **A merge with nothing to adopt is not offered** (RFC 086 decision 7): `Some(0)` blocks the
/// card with stikk's sentence, `Some(1)` and `None` do not.
///
/// **The run that fails it:** the rule removed. Such a plan is `confluent` — prikk proves it,
/// because there is nothing to disagree about — so the outcome check could never catch it, and
/// the card offered a Confirm that prikk then refused with *"no patches to adopt"* (measured at
/// 0.67, 0.69 and 0.70).
#[test]
fn rfc086_a_merge_with_nothing_to_adopt_is_blocked_before_the_outcome() {
    let plan = |operations: Option<u64>| {
        let backend = mergeable().with_merge_plan(
            vec!["evidence outcome: Confluent".into()],
            MergeOutcome::Confluent,
        );
        match operations {
            Some(count) => backend.with_merge_plan_adopting(count),
            None => backend,
        }
    };
    assert_eq!(
        blocked_for(&plan(Some(0)), "88f34150"),
        nothing_to_merge("heads/feature", "heads/main"),
        "0 operations: stikk's own sentence, naming both branches"
    );
    for operations in [Some(1), Some(2), None] {
        assert!(
            matches!(
                preview(&plan(operations), "88f34150"),
                MergePreview::Ready { .. }
            ),
            "{operations:?} is something to adopt"
        );
    }
}

/// The sentence itself, as RFC 086 decision 7 words it.
#[test]
fn rfc086_the_nothing_to_merge_sentence_names_both_branches() {
    assert_eq!(
        nothing_to_merge("heads/feature", "heads/main"),
        "heads/feature holds nothing heads/main lacks, so there is nothing to merge."
    );
}

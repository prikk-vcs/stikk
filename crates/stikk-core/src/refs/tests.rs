//! Tests for the three ref writes (RFC 044).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use stikk_model::{ChangeToken, CurrentBranch, Readiness, RoleReadiness, Tier};
use stikk_prikk::{NullBackend, Orientation};

use super::*;

/// The ids a card restates, without their labels: **these three writes label nothing**, and a
/// test that compared whole `TargetId`s here would assert that absence in every case rather than
/// the ids it is about. RFC 047's own card is where labels are checked.
fn ids(targets: &[crate::confirm::TargetId]) -> Vec<&str> {
    targets.iter().map(|t| t.id.as_str()).collect()
}

fn orientation(current: CurrentBranch) -> Orientation {
    Orientation {
        interrupted_materialization: None,
        queued_patches: 0,
        queued_target: None,
        main_ref_state: None,
        trailing_partial_wal_bytes: 0,
        active_patch_warning: None,
        current_branch: current,
    }
}

fn backend_on(current: CurrentBranch) -> NullBackend {
    NullBackend::supported()
        .with_version(0, 52, 0)
        .with_orientation(orientation(current.clone()))
        .with_change_token(ChangeToken::compose(
            [("heads/main", "0".repeat(64).as_str())],
            0,
            None,
            &current,
        ))
}

fn ready() -> NullBackend {
    backend_on(CurrentBranch::Branch(
        stikk_model::RefName::parse("heads/main").expect("a ref name"),
    ))
}

/// The same session, with MAINTAINER readiness present -- `RoleReadiness::Unknown`, the only
/// value `stikk-prikk::env` can produce for presence (RFC 016 F3), and the one
/// `Capability::derive` grants `Maintainer` on.
fn maintainer_ready() -> NullBackend {
    ready().with_readiness(stikk_prikk::ReadinessReport {
        readiness: Readiness {
            author: RoleReadiness::Unknown,
            maintainer: RoleReadiness::Unknown,
            read_only: false,
            author_retired: false,
        },
        author: stikk_prikk::RoleDetail::default(),
        maintainer: stikk_prikk::RoleDetail::default(),
    })
}

fn repo() -> &'static std::path::Path {
    std::path::Path::new("/repo")
}

fn summary(preview: RefWritePreview) -> crate::confirm::ConfirmationSummary {
    match preview {
        RefWritePreview::Ready { token } => token.summary().clone(),
        RefWritePreview::Blocked(reason) => panic!("expected Ready, got blocked: {reason}"),
    }
}

fn blocked(preview: RefWritePreview) -> String {
    match preview {
        RefWritePreview::Blocked(reason) => reason,
        RefWritePreview::Ready { .. } => panic!("expected Blocked"),
    }
}

#[test]
fn creating_a_branch_restates_the_name_the_source_and_what_does_not_change() {
    let s = summary(
        create_branch_preview(&ready(), repo(), "heads/feature", "heads/main").expect("reads"),
    );
    assert_eq!(s.operation, "Create a branch");
    assert_eq!(ids(&s.target_ids), vec!["heads/feature", "heads/main"]);
    assert!(
        s.consequence
            .contains("The new branch will point at the source's tip"),
        "{s:?}"
    );
    // **What a ref write does not touch** is the half a reader most needs to be told.
    assert!(
        s.consequence.contains("Nothing in the worktree changes"),
        "{s:?}"
    );
}

#[test]
fn creating_a_tag_says_when_it_carries_no_message() {
    let with = summary(
        create_tag_preview(
            &ready(),
            repo(),
            NewTag {
                name: "tags/v1",
                target: "heads/main",
                message: "first release",
            },
        )
        .expect("reads"),
    );
    assert!(!with.consequence.contains("carries no message"), "{with:?}");
    // **The message itself is restated** (decision 6), in its own field rather than inside
    // stikk's prose: it is the one string on the card the user wrote.
    assert_eq!(with.message_note.as_deref(), Some("first release"));

    let without = summary(
        create_tag_preview(
            &ready(),
            repo(),
            NewTag {
                name: "tags/v1",
                target: "heads/main",
                message: "",
            },
        )
        .expect("reads"),
    );
    assert!(
        without.consequence.contains("It carries no message"),
        "{without:?}"
    );
    assert!(without.message_note.is_none(), "{without:?}");
}

/// The other two carry no message, ever.
#[test]
fn only_a_tag_can_carry_a_message() {
    for preview in [
        create_branch_preview(&ready(), repo(), "heads/f", "heads/main").expect("reads"),
        close_branch_preview(&ready(), repo(), "heads/old").expect("reads"),
    ] {
        assert!(summary(preview).message_note.is_none());
    }
}

#[test]
fn closing_a_branch_restates_prikks_promise_that_nothing_is_reclaimed() {
    let s = summary(close_branch_preview(&ready(), repo(), "heads/old").expect("reads"));
    assert_eq!(s.operation, "Close a branch");
    assert!(s.consequence.contains("Nothing is reclaimed"), "{s:?}");
    // **prikk's word, not an upgrade of it** (review v1 C3): prikk says *recoverable*, and has
    // no reopen command for stikk to point a reader at.
    assert!(s.consequence.contains("is recoverable"), "{s:?}");
    assert!(!s.consequence.contains("reopen"), "{s:?}");
}

/// **The one guard stikk adds** (RFC 044 decision 7, F3): prikk would close the branch the
/// repository is on, and leave it stranded.
#[test]
fn closing_the_current_branch_is_blocked_with_stikks_own_reason() {
    let reason = blocked(close_branch_preview(&ready(), repo(), "heads/main").expect("reads"));
    assert!(reason.contains("this is the branch you are on"), "{reason}");
    // **It names stikk's own way out** (RFC 045 decision 9), not prikk's command — and names the
    // action rather than a key (RFC 061 decision 2: switching lost its letter).
    assert!(
        reason.contains("Switch to another branch first, from its own actions in the ref picker"),
        "{reason}"
    );
    assert!(!reason.contains("prikk branch switch"), "{reason}");
    // Never prikk's words: prikk does not refuse this at all with an empty WAL.
    assert!(!reason.contains("non-empty active WAL"), "{reason}");
}

#[test]
fn another_branch_is_not_blocked_by_that_guard() {
    // The guard is about identity, not about closing in general.
    summary(close_branch_preview(&ready(), repo(), "heads/other").expect("reads"));
}

#[test]
fn the_guard_does_not_fire_when_prikk_does_not_name_a_current_branch() {
    // Below 0.42 there is no current branch to compare against. The frontend does not offer
    // these there at all; if one arrives anyway, stikk does not invent a match.
    let backend = backend_on(CurrentBranch::NotReported);
    summary(close_branch_preview(&backend, repo(), "heads/main").expect("reads"));
}

#[test]
fn an_empty_name_is_blocked_before_anything_runs() {
    for reason in [
        blocked(create_branch_preview(&ready(), repo(), "", "heads/main").expect("reads")),
        blocked(
            create_tag_preview(
                &ready(),
                repo(),
                NewTag {
                    name: "",
                    target: "heads/main",
                    message: "",
                },
            )
            .expect("reads"),
        ),
        blocked(close_branch_preview(&ready(), repo(), "").expect("reads")),
    ] {
        assert!(reason.contains("needs a name"), "{reason}");
    }
}

/// **stikk adds no naming rules of its own** (decision 5): a name prikk accepts, stikk sends.
#[test]
fn a_name_stikk_would_not_have_chosen_is_still_sent() {
    for name in [
        "heads/bad name",
        "heads/UPPER",
        "heads/x/y/z",
        "heads/\u{1f600}",
    ] {
        let s =
            summary(create_branch_preview(&ready(), repo(), name, "heads/main").expect("reads"));
        assert_eq!(
            s.target_ids.first().map(|t| t.id.as_str()),
            Some(name),
            "the name reaches prikk unaltered"
        );
    }
}

/// **Tier Three and the publish capability**, exactly as seal.
#[test]
fn every_ref_write_is_tier_three_and_maintainer() {
    for preview in [
        create_branch_preview(&ready(), repo(), "heads/f", "heads/main").expect("reads"),
        create_tag_preview(
            &ready(),
            repo(),
            NewTag {
                name: "tags/v",
                target: "heads/main",
                message: "",
            },
        )
        .expect("reads"),
        close_branch_preview(&ready(), repo(), "heads/old").expect("reads"),
    ] {
        match preview {
            RefWritePreview::Ready { token } => {
                assert_eq!(token.tier(), Tier::Three);
                assert_eq!(
                    token.summary().capability,
                    Some(stikk_model::Capability::Maintainer)
                );
            }
            RefWritePreview::Blocked(reason) => panic!("{reason}"),
        }
    }
}

/// **Without a maintainer key, stikk says what is missing** before prikk's signature refusal
/// could (decision 2).
#[test]
fn a_session_without_a_maintainer_key_is_told_what_is_missing() {
    let s =
        summary(create_branch_preview(&ready(), repo(), "heads/f", "heads/main").expect("reads"));
    assert!(
        s.consequence.contains("needs a MAINTAINER signing key"),
        "the default NullBackend is a Viewer: {s:?}"
    );
    // And never prikk's wording for it.
    assert!(!s.consequence.contains("invalid signature"), "{s:?}");
}

#[test]
fn the_band_is_the_one_constant() {
    assert_eq!(
        REF_WRITES_FROM_MINOR,
        stikk_prikk::CURRENT_BRANCH_FROM_MINOR
    );
    assert_eq!(REF_WRITES_FROM_MINOR, 42);
}

/// The operation names are stikk's own, and are what `Intent` carries.
#[test]
fn the_operation_names_are_stikks_own() {
    for name in [
        CREATE_BRANCH_OPERATION,
        CREATE_TAG_OPERATION,
        CLOSE_BRANCH_OPERATION,
    ] {
        assert!(!name.is_empty());
        assert_eq!(name, name.to_lowercase(), "{name}");
    }
}

/// The counterpart to [`a_session_without_a_maintainer_key_is_told_what_is_missing`]: with the key
/// present the sentence is **absent**, so the preview never warns about something that is in place.
#[test]
fn a_maintainer_ready_session_is_not_warned_about_a_missing_key() {
    let s = summary(
        create_branch_preview(&maintainer_ready(), repo(), "heads/f", "heads/main").expect("reads"),
    );
    assert!(!s.consequence.contains("MAINTAINER signing key"), "{s:?}");
    assert!(s.consequence.contains("the source's tip"), "{s:?}");
}

/// **No name is ever inside the consequence** (review v1 C1).
///
/// `consequence` is drawn unescaped, because [`crate::ConfirmationSummary`]'s contract is that
/// nothing a repository or a user wrote is in it. A ref name is both: prikk rejects `Cc` in a ref
/// name but not `Cf`, bidi controls or default-ignorables, so a received branch could reorder the
/// very sentence that says what is about to happen. Every name belongs in `target_ids`, which the
/// frontend renders through the identifier rule.
#[test]
fn no_name_reaches_the_consequence() {
    let cases = [
        (
            create_branch_preview(&ready(), repo(), "heads/feature", "heads/source")
                .expect("reads"),
            vec!["heads/feature", "heads/source"],
        ),
        (
            create_tag_preview(
                &ready(),
                repo(),
                NewTag {
                    name: "tags/v1",
                    target: "heads/source",
                    message: "a message",
                },
            )
            .expect("reads"),
            vec!["tags/v1", "heads/source"],
        ),
        (
            close_branch_preview(&ready(), repo(), "heads/old").expect("reads"),
            vec!["heads/old"],
        ),
    ];
    for (preview, names) in cases {
        let s = summary(preview);
        for name in &names {
            assert!(
                !s.consequence.contains(name),
                "{name:?} is in the consequence: {s:?}"
            );
            assert!(
                s.target_ids.iter().any(|t| t.id == *name),
                "{name:?} must still be restated, in the targets: {s:?}"
            );
        }
        // The tag's message is the user's text too, and has its own inert field.
        assert!(!s.consequence.contains("a message"), "{s:?}");
    }
}

/// **The source or target names the block it is on** (decision 6; review v1 C2), read **in the
/// preview** -- the read that can notice a ref moving since the picker listed it.
#[test]
fn the_source_and_target_name_the_block_they_are_on() {
    let tip = "a1b2c3d4e5f6".to_string() + &"0".repeat(52);
    let backend = ready().with_history(stikk_prikk::History {
        reff: "heads/main".to_string(),
        blocks: vec![stikk_prikk::BlockRow {
            block_id: tip.clone(),
            ref_state_id: "r".repeat(64),
            update_seq: 2,
            kind: "Normal".to_string(),
            rollback_block: false,
            parents: 1,
            // **This fixture makes no claim about parentage** (RFC 091 decision 1): nothing in this
            // module asks which block a block was made from -- a ref write reads the tip's id and
            // nothing about its lineage -- so the rows say what a report that does not answer the
            // question says. A test that *does* read the answer names the ids (`undo/tests.rs`,
            // `app/tests.rs`).
            parent_block_ids: stikk_prikk::ParentsNamed::NotReported,
            patches: 1,
            rollback_patches: 0,
            required_attestations: 0,
            messages: Vec::new(),
            previous_ref_state: None,
        }],
    });
    let short_tip: String = tip.chars().take(crate::SHORT_ID_CHARS).collect();

    let branch = summary(
        create_branch_preview(&backend, repo(), "heads/feature", "heads/main").expect("reads"),
    );
    assert_eq!(
        ids(&branch.target_ids),
        vec!["heads/feature", "heads/main", short_tip.as_str()],
        "the source's block follows the source"
    );

    let closed = summary(close_branch_preview(&backend, repo(), "heads/old").expect("reads"));
    assert_eq!(
        ids(&closed.target_ids),
        vec!["heads/old", short_tip.as_str()]
    );

    // **A tag of a block id needs no read, and shows the id once.**
    let at_block = summary(
        create_tag_preview(
            &backend,
            repo(),
            NewTag {
                name: "tags/v1",
                target: &tip,
                message: "",
            },
        )
        .expect("reads"),
    );
    assert_eq!(
        ids(&at_block.target_ids),
        vec!["tags/v1", short_tip.as_str()],
        "the block is the target; a second row would only repeat it"
    );

    // **And a ref that reports no block says nothing**, rather than inventing one.
    let silent = summary(
        create_branch_preview(&ready(), repo(), "heads/feature", "heads/main").expect("reads"),
    );
    assert_eq!(ids(&silent.target_ids), vec!["heads/feature", "heads/main"]);
}

/// **prikk refuses a blank tag message** (review v1 C4), so a blank one is a tag with no message
/// here too -- never an empty `-m` that would come back as a usage error.
#[test]
fn a_blank_tag_message_is_no_message() {
    for message in ["", "   ", "\t\n"] {
        let s = summary(
            create_tag_preview(
                &ready(),
                repo(),
                NewTag {
                    name: "tags/v1",
                    target: "heads/main",
                    message,
                },
            )
            .expect("reads"),
        );
        assert!(
            s.consequence.contains("It carries no message"),
            "{message:?}: {s:?}"
        );
        assert!(s.message_note.is_none(), "{message:?}: {s:?}");
    }
}

/// **What the ref picker is looking at** (Handoff D §3.3): nothing published at all, a list whose
/// first row is the branch before its first seal, or a list of published refs.
///
/// **`unpublished_main` wins**, because a repository with nothing published has no list to put a
/// current branch at the head of — and asking the second flag first would say there is one.
#[test]
fn the_picker_shape_asks_whether_anything_is_published_first() {
    assert_eq!(PickerShape::of(false, false), PickerShape::Listed);
    assert_eq!(
        PickerShape::of(false, true),
        PickerShape::ListedWithTheCurrentBranch
    );
    assert_eq!(PickerShape::of(true, false), PickerShape::NothingPublished);
    assert_eq!(PickerShape::of(true, true), PickerShape::NothingPublished);
}

// ============================================================ RFC 083 decision 3 and 4

/// A ref list in which `heads/side` is a closed branch and `heads/main` is open.
fn with_a_closed_side(minor: u32) -> NullBackend {
    maintainer_ready().with_version(0, minor, 0).with_refs(vec![
        stikk_prikk::RefEntry {
            name: "heads/main".to_string(),
            id: "0".repeat(64),
            closed: false,
            received: false,
        },
        stikk_prikk::RefEntry {
            name: "heads/side".to_string(),
            id: "1".repeat(64),
            closed: true,
            received: false,
        },
    ])
}

#[test]
fn a_closed_branch_already_has_its_name_and_branch_create_says_so_at_both_bands() {
    // **0.65 names the way back; 0.64 has none to name.** The guard itself is the same at both:
    // what is banded is one clause, not the refusal (RFC 083 decision 3).
    for (minor, expect_reopen) in [(64_u32, false), (65, true)] {
        let backend = with_a_closed_side(minor);
        let preview =
            create_branch_preview(&backend, Path::new("/repo"), "heads/side", "heads/main")
                .expect("the preview reads");
        let RefWritePreview::Blocked(reason) = preview else {
            panic!("0.{minor}: a closed branch's name must block, got {preview:?}");
        };
        assert!(
            reason.contains("a closed branch already has this name"),
            "0.{minor}: {reason}"
        );
        assert_eq!(
            reason.contains("prikk branch reopen heads/side"),
            expect_reopen,
            "0.{minor}: the reopen clause is banded at 0.{}: {reason}",
            stikk_prikk::BRANCH_REOPEN_FROM_MINOR
        );
    }
}

#[test]
fn an_open_branchs_name_is_free_and_branch_create_is_ready() {
    // **The other half of the guard**: without this, a guard that blocked every create would
    // pass the test above and break the feature.
    let backend = with_a_closed_side(65);
    let preview = create_branch_preview(&backend, Path::new("/repo"), "heads/new", "heads/main")
        .expect("the preview reads");
    assert!(
        matches!(preview, RefWritePreview::Ready { .. }),
        "an unused name is ready, got {preview:?}"
    );
}

#[test]
fn branch_closes_card_names_the_way_back_at_0_65_and_not_below() {
    // **RFC 083 decision 4.** prikk's own result says it from 0.65 -- measured in the suite,
    // where 0.64 ended *"and the branch is recoverable"* instead.
    for (minor, expect_reopen) in [(64_u32, false), (65, true)] {
        let backend = with_a_closed_side(minor);
        let preview = close_branch_preview(&backend, Path::new("/repo"), "heads/side")
            .expect("the preview reads");
        let RefWritePreview::Ready { token } = preview else {
            panic!("0.{minor}: closing another branch is offered, got {preview:?}");
        };
        let consequence = token.summary().consequence.clone();
        assert!(
            consequence.contains("every object remain"),
            "0.{minor}: {consequence}"
        );
        assert_eq!(
            consequence.contains("`prikk branch reopen` opens it again"),
            expect_reopen,
            "0.{minor}: {consequence}"
        );
        assert_eq!(
            consequence.contains("the branch is recoverable"),
            !expect_reopen,
            "0.{minor}: {consequence}"
        );
        // **The name is in the rows, never in the sentence** (`refs.rs`' rule).
        assert!(
            !consequence.contains("heads/side"),
            "0.{minor}: {consequence}"
        );
    }
}

// ------------------------------------- RFC 084 decision 2: the current branch, closed

/// **The guard fires over a closed current branch too** (RFC 084 decision 2).
///
/// It is about the branch the reader is on, which both variants name. **The run that fails it:**
/// the arm matching only `Branch`, which armed this card over the one state it exists for -- a
/// reader on a closed branch would have been offered Close over it and met prikk's refusal after
/// the typed confirmation instead of stikk's reason before it.
#[test]
fn rfc084_closing_a_closed_current_branch_is_blocked_by_the_same_guard() {
    let backend = backend_on(CurrentBranch::Closed(
        stikk_model::RefName::parse("heads/main").expect("a ref name"),
    ));
    let reason = blocked(close_branch_preview(&backend, repo(), "heads/main").expect("reads"));
    assert!(reason.contains("this is the branch you are on"), "{reason}");
}

/// **And not over another branch**, closed current branch or not: the guard is about identity.
#[test]
fn rfc084_another_branch_is_still_not_blocked_by_that_guard() {
    let backend = backend_on(CurrentBranch::Closed(
        stikk_model::RefName::parse("heads/main").expect("a ref name"),
    ));
    summary(close_branch_preview(&backend, repo(), "heads/other").expect("reads"));
}

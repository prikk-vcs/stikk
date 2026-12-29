//! Tests for the preview→confirm→execute gate (design `FR-120`/`FR-121`, `OPL-01…05`; RFC 013).
//!
//! This is a safety gate, so the negatives are tested hardest (handoff §7). The "scripted, non-mutating
//! operation exercising every tier" the handoff asks for as the test vehicle is [`scripted_op`] below —
//! a trivial `compute`/`run` pair with no seam mutation behind it, since none exists yet.
//!
//! **Structural guarantees, stated rather than tested** (handoff §7: "a test cannot prove this; the
//! type signatures can"): [`execute`] takes a [`ConfirmedToken`] by value, so a used token cannot be
//! passed again — the borrow checker refuses the second call to compile, not a runtime check. Neither
//! [`PreviewToken`] nor [`ConfirmedToken`] has a public constructor or field, and there is no
//! `From`/`Into` between them — `preview`/`confirm` are their only producers. Reading this file's
//! `use` list and the absence of any `PreviewToken { .. }`/`ConfirmedToken { .. }` literal anywhere in
//! it (including here, in the crate that defines them) is the evidence: even these tests build tokens
//! only by calling `preview`/`confirm`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::confirm::Seen;
use std::path::Path;

use stikk_model::{Capability, ChangeToken, Readiness, RequestCategory, RoleReadiness, StikkError};
use stikk_prikk::NullBackend;

use super::*;

fn intent(category: RequestCategory) -> Intent {
    Intent {
        category,
        operation: "test-op",
    }
}

fn summary(target_name: Option<&str>) -> ConfirmationSummary {
    ConfirmationSummary {
        operation: "Test operation".to_string(),
        target_ids: vec![TargetId::bare("abc123")],
        counts: vec![(crate::confirm::CountKind::Patches, 1)],
        capability: Some(Capability::Viewer),
        consequence: "Nothing real happens — this is the scripted test vehicle".to_string(),
        target_name: target_name.map(str::to_string),
        signing_key_id: None,
        signing_key_claim: KeyClaim::None,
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
    }
}

/// A scripted, non-mutating "operation": its preview computes a fixed view + summary, and its
/// execution just echoes a marker — standing in for a real seam mutation, which does not exist this
/// increment.
fn scripted_op(
    backend: &NullBackend,
    category: RequestCategory,
    target_name: Option<&str>,
) -> Result<(&'static str, PreviewToken)> {
    preview(backend, Path::new("/r"), intent(category), || {
        Ok(("scripted preview view", summary(target_name)))
    })
}

fn backend_with_token(seed: &str) -> NullBackend {
    NullBackend::supported().with_change_token(ChangeToken::compose(
        [("heads/main", seed)],
        0,
        None,
        &stikk_model::CurrentBranch::NotReported,
    ))
}

fn ready(author: bool, maintainer: bool, read_only: bool) -> Readiness {
    Readiness {
        author: if author {
            RoleReadiness::Unknown
        } else {
            RoleReadiness::NotReady
        },
        maintainer: if maintainer {
            RoleReadiness::Unknown
        } else {
            RoleReadiness::NotReady
        },
        read_only,
        author_retired: false,
    }
}

#[test]
fn preview_stamps_the_current_change_token_and_derives_the_tier() {
    let backend = backend_with_token("a");
    let (view, token) = scripted_op(&backend, RequestCategory::QueueMutation, None).unwrap();
    assert_eq!(view, "scripted preview view");
    assert_eq!(token.tier(), Tier::Two);
    assert_eq!(token.summary().operation, "Test operation");
}

#[test]
fn confirm_succeeds_when_nothing_moved() {
    let backend = backend_with_token("a");
    let (_, token) = scripted_op(&backend, RequestCategory::QueueMutation, None).unwrap();
    let readiness = ready(true, false, false); // AUTHOR present — enough for tier 2
    confirm(
        &backend,
        Path::new("/r"),
        token,
        readiness,
        Evidence::ExplicitYes(Seen::WholeCard),
    )
    .expect("confirm succeeds when the token is unchanged and evidence is correct");
}

#[test]
fn confirm_refuses_when_the_change_token_moved_between_preview_and_confirm() {
    let at_preview_time = backend_with_token("a");
    let (_, token) = scripted_op(&at_preview_time, RequestCategory::QueueMutation, None).unwrap();

    let at_confirm_time = backend_with_token("b"); // a different repository state
    let err = confirm(
        &at_confirm_time,
        Path::new("/r"),
        token,
        ready(true, false, false),
        Evidence::ExplicitYes(Seen::WholeCard),
    )
    .expect_err("must refuse — the world moved");
    assert_eq!(err.class(), "stale");
    assert!(matches!(err, StikkError::Stale { operation, .. } if operation == "test-op"));
}

#[test]
fn execute_refuses_when_the_change_token_moved_between_confirm_and_execute() {
    let backend = backend_with_token("a");
    let (_, token) = scripted_op(&backend, RequestCategory::QueueMutation, None).unwrap();
    let confirmed = confirm(
        &backend,
        Path::new("/r"),
        token,
        ready(true, false, false),
        Evidence::ExplicitYes(Seen::WholeCard),
    )
    .expect("confirm succeeds");

    // The world moves after confirmation, before execution — a different backend stands in for it.
    let at_execute_time = backend_with_token("b");
    let err = execute(&at_execute_time, Path::new("/r"), confirmed, || Ok(()))
        .expect_err("must refuse — the world moved again");
    assert_eq!(err.class(), "stale");
}

#[test]
fn execute_succeeds_and_carries_the_operation_name_when_nothing_moved() {
    let backend = backend_with_token("a");
    let (_, token) = scripted_op(&backend, RequestCategory::QueueMutation, None).unwrap();
    let confirmed = confirm(
        &backend,
        Path::new("/r"),
        token,
        ready(true, false, false),
        Evidence::ExplicitYes(Seen::WholeCard),
    )
    .expect("confirm succeeds");
    let outcome = execute(&backend, Path::new("/r"), confirmed, || Ok(7))
        .expect("execute succeeds when nothing moved");
    assert_eq!(outcome.operation, "test-op");
    assert_eq!(outcome.result, 7);
}

#[test]
fn read_only_refuses_tier_two_and_tier_three_with_keys_present() {
    let backend = backend_with_token("a");
    for category in [RequestCategory::QueueMutation, RequestCategory::Publication] {
        let (_, token) = scripted_op(&backend, category, None).unwrap();
        let fully_keyed_but_read_only = ready(true, true, true);
        let err = confirm(
            &backend,
            Path::new("/r"),
            token,
            fully_keyed_but_read_only,
            Evidence::ExplicitYes(Seen::WholeCard),
        )
        .expect_err("read-only must refuse even with every key present");
        assert_eq!(err.class(), "not-ready");
    }
}

#[test]
fn read_only_refuses_tier_two_and_tier_three_without_keys_either() {
    let backend = backend_with_token("a");
    for category in [RequestCategory::QueueMutation, RequestCategory::Publication] {
        let (_, token) = scripted_op(&backend, category, None).unwrap();
        let err = confirm(
            &backend,
            Path::new("/r"),
            token,
            ready(false, false, true),
            Evidence::ExplicitYes(Seen::WholeCard),
        )
        .expect_err("read-only must refuse regardless of key presence");
        assert_eq!(err.class(), "not-ready");
    }
}

#[test]
fn tier_one_is_never_blocked_by_read_only() {
    // Tier 1 never reaches `confirm` in real use (it has no preview step) — exercised directly against
    // `capability_gate` to prove the gate itself imposes no restriction at this tier.
    assert!(
        capability_gate(
            "read",
            RequestCategory::ReadHistory,
            ready(false, false, true)
        )
        .is_ok()
    );
}

#[test]
fn tier_two_refuses_at_viewer_capability() {
    let backend = backend_with_token("a");
    let (_, token) = scripted_op(&backend, RequestCategory::QueueMutation, None).unwrap();
    let err = confirm(
        &backend,
        Path::new("/r"),
        token,
        Readiness::none(), // Viewer: no keys, not read-only
        Evidence::ExplicitYes(Seen::WholeCard),
    )
    .expect_err("Viewer must not satisfy tier 2");
    assert_eq!(err.class(), "not-ready");
}

#[test]
fn tier_three_refuses_at_author_capability() {
    let backend = backend_with_token("a");
    let (_, token) = scripted_op(&backend, RequestCategory::Publication, None).unwrap();
    let err = confirm(
        &backend,
        Path::new("/r"),
        token,
        ready(true, false, false), // Author, not Maintainer
        Evidence::ExplicitYes(Seen::WholeCard),
    )
    .expect_err("Author must not satisfy tier 3");
    assert_eq!(err.class(), "not-ready");
}

#[test]
fn tier_three_succeeds_at_maintainer_capability() {
    let backend = backend_with_token("a");
    let (_, token) = scripted_op(&backend, RequestCategory::Publication, None).unwrap();
    confirm(
        &backend,
        Path::new("/r"),
        token,
        ready(true, true, false),
        Evidence::ExplicitYes(Seen::WholeCard),
    )
    .expect("Maintainer satisfies tier 3");
}

#[test]
fn tier_three_typed_needs_no_signing_capability_only_read_write() {
    // AC-04: Operator is orthogonal to the signing ladder. Viewer-level readiness (no keys) still
    // satisfies tier 3-typed's capability gate, as long as the session is not read-only.
    let backend = backend_with_token("a");
    let (_, token) = scripted_op(&backend, RequestCategory::Trust, Some("my-key")).unwrap();
    confirm(
        &backend,
        Path::new("/r"),
        token,
        Readiness::none(),
        Evidence::TypedName("my-key".to_string(), Seen::WholeCard),
    )
    .expect("no signing readiness is required for tier 3-typed, only read-write");
}

#[test]
fn tier_three_typed_exact_match_passes() {
    let backend = backend_with_token("a");
    let (_, token) = scripted_op(&backend, RequestCategory::Recovery, Some("heads/main")).unwrap();
    confirm(
        &backend,
        Path::new("/r"),
        token,
        Readiness::none(),
        Evidence::TypedName("heads/main".to_string(), Seen::WholeCard),
    )
    .expect("an exact match must pass");
}

#[test]
fn tier_three_typed_a_wrong_name_refuses() {
    let backend = backend_with_token("a");
    let (_, token) = scripted_op(&backend, RequestCategory::Recovery, Some("heads/main")).unwrap();
    let err = confirm(
        &backend,
        Path::new("/r"),
        token,
        Readiness::none(),
        Evidence::TypedName("heads/other".to_string(), Seen::WholeCard),
    )
    .expect_err("a wrong name must refuse");
    assert_eq!(err.class(), "declined");
}

#[test]
fn tier_three_typed_a_near_miss_refuses() {
    let backend = backend_with_token("a");
    let (_, token) = scripted_op(&backend, RequestCategory::Recovery, Some("heads/main")).unwrap();
    let err = confirm(
        &backend,
        Path::new("/r"),
        token,
        Readiness::none(),
        Evidence::TypedName("heads/mai".to_string(), Seen::WholeCard), // one character short
    )
    .expect_err("a near-miss must refuse — exact match only");
    assert_eq!(err.class(), "declined");
}

#[test]
fn tier_three_typed_empty_input_refuses() {
    let backend = backend_with_token("a");
    let (_, token) = scripted_op(&backend, RequestCategory::Recovery, Some("heads/main")).unwrap();
    let err = confirm(
        &backend,
        Path::new("/r"),
        token,
        Readiness::none(),
        Evidence::TypedName(String::new(), Seen::WholeCard),
    )
    .expect_err("empty input must refuse");
    assert_eq!(err.class(), "declined");
}

#[test]
fn wrong_evidence_shape_for_the_tier_also_refuses() {
    // An explicit yes offered where a typed name is required (or vice versa) must not accidentally
    // satisfy the tier — the match is exhaustive on (tier, evidence shape), not just the tier.
    let backend = backend_with_token("a");
    let (_, token) = scripted_op(&backend, RequestCategory::Recovery, Some("heads/main")).unwrap();
    let err = confirm(
        &backend,
        Path::new("/r"),
        token,
        Readiness::none(),
        Evidence::ExplicitYes(Seen::WholeCard),
    )
    .expect_err("an explicit yes must not satisfy a tier-3-typed requirement");
    assert_eq!(err.class(), "declined");

    let backend2 = backend_with_token("a");
    let (_, token2) = scripted_op(&backend2, RequestCategory::QueueMutation, None).unwrap();
    let err2 = confirm(
        &backend2,
        Path::new("/r"),
        token2,
        ready(true, false, false),
        Evidence::TypedName("anything".to_string(), Seen::WholeCard),
    )
    .expect_err("a typed name must not satisfy a tier-2 requirement");
    assert_eq!(err2.class(), "declined");
}

/// **The gate lives here, not only in the renderer** (RFC 060 decision 3): a confirmation whose card
/// had not been read to the end is refused, whatever the front end drew.
#[test]
fn confirm_refuses_a_card_that_was_not_read_to_the_end() {
    let backend = backend_with_token("a");
    let (_, token) = scripted_op(&backend, RequestCategory::QueueMutation, None).unwrap();
    let readiness = ready(true, false, false);
    let error = confirm(
        &backend,
        Path::new("/r"),
        token,
        readiness,
        Evidence::ExplicitYes(Seen::NotYet),
    )
    .expect_err("an unread card is not a confirmation");
    match error {
        StikkError::Declined { detail } => assert!(
            detail.contains("had not been read to the end"),
            "the refusal says why: {detail:?}"
        ),
        other => panic!("expected Declined, got {other:?}"),
    }
}

/// The same for a typed confirmation: typing the name is not reading the card.
#[test]
fn a_typed_confirmation_is_refused_unread_too() {
    let backend = backend_with_token("a");
    let (_, token) =
        scripted_op(&backend, RequestCategory::Publication, Some("heads/main")).unwrap();
    let readiness = ready(true, true, false);
    let error = confirm(
        &backend,
        Path::new("/r"),
        token,
        readiness,
        Evidence::TypedName("heads/main".to_string(), Seen::NotYet),
    )
    .expect_err("an unread card is not a confirmation");
    assert!(matches!(error, StikkError::Declined { .. }), "{error:?}");
}

/// **RFC 079 decision 3: a switch plan's row carries which half it is in, as a type** — the word
/// is drawn from the type, so a front end never decides a row is a deletion by comparing text.
#[test]
fn rfc079_a_plan_row_says_which_half_it_is_in() {
    let plan = FilePlan {
        written: vec!["kept.txt".to_string()],
        deleted: vec!["gone.txt".to_string()],
    };
    assert_eq!(
        plan.rows(),
        vec![
            (PlanKind::Written, "kept.txt"),
            (PlanKind::Deleted, "gone.txt"),
        ],
        "written first, then deleted"
    );
    // The marks the front ends draw, which were the only thing a row used to carry.
    assert_eq!(PlanKind::Written.mark(), "written");
    assert_eq!(PlanKind::Deleted.mark(), "deleted");
}

// -------------------------------------------------------------------------------------------
// RFC 079 Handoff C §0.5 — what each operation counts
// -------------------------------------------------------------------------------------------

/// **Every kind belongs to exactly one operation, and no kind is orphaned** (§0.5).
///
/// **Read out of core's own source**, because the per-operation tests assert the counts an
/// operation hands out and none of them can see a kind that *no* operation hands out. A kind
/// added to the enum and never produced would make both front ends write a word nobody ever
/// reads; a kind produced by two operations would mean one of the two is counting something it
/// named wrong. This holds the map the enum's own documentation states.
///
/// `seal`'s and `switch`'s counts are also asserted as values by their own previews
/// (`seal::tests` and `switch::tests`), and `commit`'s by `commit::tests`.
#[test]
fn every_count_kind_belongs_to_exactly_one_operation() {
    let map = [
        (crate::confirm::CountKind::Patches, "seal.rs"),
        // **Commit hands out none** (RFC 082 decision 4): its card's own list carries the total,
        // and the five kinds it used to produce are gone from the enum. `commit.rs` stays among
        // the producers below, because *"commit names no `CountKind` at all"* is exactly what
        // this test should fail on if a count ever comes back to that card.
        (crate::confirm::CountKind::Written, "switch.rs"),
        (crate::confirm::CountKind::Deleted, "switch.rs"),
    ];
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let read = |name: &str| {
        std::fs::read_to_string(src.join(name)).unwrap_or_else(|_| panic!("core's own {name}"))
    };
    let producers = ["seal.rs", "commit.rs", "switch.rs"];
    let sources: Vec<(&str, String)> = producers.iter().map(|name| (*name, read(name))).collect();

    for (kind, owner) in map {
        let token = format!("CountKind::{kind:?},");
        for (name, source) in &sources {
            let produced = source.contains(&token);
            assert_eq!(
                produced,
                *name == owner,
                "{kind:?} is handed out by {owner} and by nothing else; {name} \
                 {}",
                if produced { "also has it" } else { "does not" }
            );
        }
    }
    // **And the enum has no ninth variant**: a kind not in the map above would be produced by one
    // of these files and never checked here, so the count is asserted rather than assumed.
    let in_source: usize = sources
        .iter()
        .map(|(_, source)| source.matches("CountKind::").count())
        .sum();
    assert_eq!(
        sources
            .iter()
            .find(|(name, _)| *name == "commit.rs")
            .map(|(_, source)| source.matches("CountKind::").count()),
        Some(0),
        "RFC 082 decision 4: a commit's card counts nothing"
    );
    assert_eq!(
        in_source,
        map.len(),
        "the three producers name {} kinds between them, and the map lists {}",
        in_source,
        map.len()
    );
}

// -------------------------------------------------------------------------------------------
// RFC 079 Handoff C §0.4 — a mistyped name keeps the card open, and says why
// -------------------------------------------------------------------------------------------

/// **The one judgment, asked on its own** (§0.4): an empty name, a wrong name, and the right one.
///
/// **This is the function a front end asks before the token leaves.** It exists so the program
/// can keep the card open on a decline, and the property that matters is that its answer is the
/// one [`confirm`] gives — which `confirm_declines_through_the_same_judgment` holds below.
#[test]
fn the_typed_name_judgment_answers_each_case() {
    let backend = backend_with_token("a");
    let typed = |name: &str| Evidence::TypedName(name.to_string(), Seen::WholeCard);

    // Trust is the one category that takes a typed name today (`RequestCategory::tier`);
    // `Recovery` is `ThreeTyped` too and no operation uses it yet.
    let (_, token) = scripted_op(&backend, RequestCategory::Trust, Some("heads/main")).unwrap();
    assert_eq!(token.tier(), Tier::ThreeTyped);

    // **The right name.**
    judge_evidence(&token, &typed("heads/main")).expect("the name the card asked for");

    // **An empty name**, which is what a reader who pressed Enter on an untouched field sends.
    let empty = judge_evidence(&token, &typed("")).expect_err("an empty name is not the name");
    // **A wrong name.**
    let wrong =
        judge_evidence(&token, &typed("heads/other")).expect_err("another ref is not the name");
    // **An explicit yes**, which satisfies tier three and not this one: the ceremony *is* the
    // typing, so a front end that offered a plain Confirm here would be declined.
    let plain = judge_evidence(&token, &Evidence::ExplicitYes(Seen::WholeCard))
        .expect_err("a yes is not a typed name");

    for (what, error) in [
        ("empty", &empty),
        ("wrong", &wrong),
        ("a plain yes", &plain),
    ] {
        match error {
            stikk_model::StikkError::Declined { detail } => {
                assert!(
                    detail.contains("was not confirmed as this tier requires"),
                    "{what}: core's own sentence; it said {detail:?}"
                );
            }
            other => panic!("{what}: expected Declined, got {other:?}"),
        }
    }
    println!("§0.4: the judgment declined an empty name, a wrong name and a plain yes");

    // **And a tier that takes a yes still takes one**, so asking this function first cannot turn
    // an ordinary confirmation into a typed one.
    let (_, three) = scripted_op(
        &backend,
        RequestCategory::Materialization,
        Some("heads/main"),
    )
    .unwrap();
    assert_eq!(three.tier(), Tier::Three);
    judge_evidence(&three, &Evidence::ExplicitYes(Seen::WholeCard))
        .expect("tier three takes an explicit yes");
}

/// **`confirm` declines through the same judgment** (§0.4), so the gate does not depend on a front
/// end having asked first.
///
/// **The sentence is the same sentence**, character for character: a front end shows what the
/// worker would have said, and a reader who sees it on the card and a reader who sees it in the
/// banner are told the same thing.
#[test]
fn confirm_declines_through_the_same_judgment() {
    let typed = Evidence::TypedName("heads/other".to_string(), Seen::WholeCard);

    let backend = backend_with_token("a");
    let (_, asked) = scripted_op(&backend, RequestCategory::Trust, Some("heads/main")).unwrap();
    let from_the_function = judge_evidence(&asked, &typed).expect_err("the wrong name");

    let backend = backend_with_token("a");
    let (_, token) = scripted_op(&backend, RequestCategory::Trust, Some("heads/main")).unwrap();
    let from_confirm = confirm(
        &backend,
        Path::new("/r"),
        token,
        ready(true, true, false),
        typed,
    )
    .expect_err("confirm declines the wrong name");

    assert_eq!(
        format!("{from_confirm:?}"),
        format!("{from_the_function:?}"),
        "confirm declines with the judgment's own error"
    );
    println!("§0.4: confirm's refusal is the judgment's own: {from_confirm:?}");
}

// ------------------------------------- RFC 084 decision 2: the current branch, closed

/// **A closed current branch gets the same sentence, and the same silence** (RFC 084 decision 2).
///
/// The safeguard answers which ref the write targets, which is not the question *closed* answers.
/// That one is said once, where the reader is told where they are -- Orientation's row and the
/// status bar -- so there is nothing extra here. **The run that fails it:** an arm of its own with
/// a second sentence, which would reach a reader twice for one fact.
#[test]
fn rfc084_a_closed_current_branch_says_what_an_open_one_says() {
    let main = stikk_model::RefName::parse("heads/main").expect("a ref name");
    assert_eq!(
        branch_notice(
            "heads/main",
            &stikk_model::CurrentBranch::Closed(main.clone())
        ),
        None,
        "the write targets the branch the reader is on: nothing to say"
    );
    let said = branch_notice("heads/other", &stikk_model::CurrentBranch::Closed(main))
        .expect("a notice for another ref");
    assert_eq!(
        said,
        branch_notice(
            "heads/other",
            &stikk_model::CurrentBranch::Branch(
                stikk_model::RefName::parse("heads/main").expect("a ref name")
            )
        )
        .expect("a notice for another ref"),
        "one wording for one fact, closed or open"
    );
    assert!(!said.contains("closed"), "{said}");
}

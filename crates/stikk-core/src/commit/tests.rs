//! Tests for the commit operation (design `FR-050`/`FL-05`; RFC 014).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::confirm::Seen;
use stikk_model::ChangeToken;
use stikk_prikk::{CommitResult, NullBackend, Orientation, WorktreeStatus};

use super::*;
use stikk_model::RoleReadiness;

fn dirty_worktree() -> WorktreeStatus {
    WorktreeStatus {
        refused_declarations: None,
        reff: "heads/main".to_string(),
        clean: false,
        tracked: 1,
        unchanged: 0,
        missing: 0,
        modified: 1,
        untracked: 0,
        unsupported: 0,
        refused: None,
        entries: Vec::new(),
        queued_elsewhere: None,
        declarations: Vec::new(),
        skipped: Vec::new(),
    }
}

fn orientation(queued_patches: u64, queued_target: Option<&str>) -> Orientation {
    Orientation {
        interrupted_materialization: None,
        queued_patches,
        queued_target: queued_target.map(str::to_string),
        main_ref_state: None,
        trailing_partial_wal_bytes: 0,
        active_patch_warning: None,
        current_branch: stikk_model::CurrentBranch::NotReported,
    }
}

fn author_readiness() -> stikk_model::Readiness {
    stikk_model::Readiness {
        author: RoleReadiness::Unknown,
        maintainer: stikk_model::RoleReadiness::NotReady,
        read_only: false,
        author_retired: false,
    }
}

fn ready_backend() -> NullBackend {
    NullBackend::supported()
        .with_orientation(orientation(0, None))
        .with_worktree_status(dirty_worktree())
        .with_change_token(ChangeToken::compose(
            [("heads/main", "0".repeat(64).as_str())],
            0,
            None,
            &stikk_model::CurrentBranch::NotReported,
        ))
}

#[test]
fn a_clean_worktree_blocks_before_arming_anything() {
    let backend = ready_backend().with_worktree_status(WorktreeStatus {
        refused_declarations: None,
        reff: "heads/main".to_string(),
        clean: true,
        tracked: 1,
        unchanged: 1,
        missing: 0,
        modified: 0,
        untracked: 0,
        unsupported: 0,
        refused: None,
        entries: Vec::new(),
        queued_elsewhere: None,
        declarations: Vec::new(),
        skipped: Vec::new(),
    });
    match commit_preview(
        &backend,
        std::path::Path::new("/repo"),
        "heads/main",
        &a_message(),
    )
    .expect("reads")
    {
        CommitPreviewOutcome::Blocked(reason) => {
            assert!(reason.contains("nothing to commit"));
        }
        CommitPreviewOutcome::Ready { .. } => panic!("expected Blocked"),
        CommitPreviewOutcome::WouldRefuse(paths) => panic!("expected Blocked, got {paths:?}"),
        CommitPreviewOutcome::WouldRefuseDeclarations(declarations) => {
            panic!("expected Blocked, got {declarations:?}")
        }
    }
}

#[test]
fn a_cross_ref_queue_blocks_before_arming_anything() {
    let backend = ready_backend().with_orientation(orientation(2, Some("heads/other")));
    match commit_preview(
        &backend,
        std::path::Path::new("/repo"),
        "heads/main",
        &a_message(),
    )
    .expect("reads")
    {
        CommitPreviewOutcome::Blocked(reason) => {
            assert!(reason.contains("heads/other"));
            assert!(reason.contains("heads/main"));
        }
        CommitPreviewOutcome::Ready { .. } => panic!("expected Blocked"),
        CommitPreviewOutcome::WouldRefuse(paths) => panic!("expected Blocked, got {paths:?}"),
        CommitPreviewOutcome::WouldRefuseDeclarations(declarations) => {
            panic!("expected Blocked, got {declarations:?}")
        }
    }
}

#[test]
fn a_ready_preview_carries_the_worktree_counts_and_a_token() {
    let backend = ready_backend();
    match commit_preview(
        &backend,
        std::path::Path::new("/repo"),
        "heads/main",
        &a_message(),
    )
    .expect("reads")
    {
        CommitPreviewOutcome::Ready { preview, token } => {
            assert_eq!(preview.changes.modified, 1);
            assert_eq!(token.tier(), stikk_model::Tier::Two);
        }
        CommitPreviewOutcome::Blocked(reason) => panic!("expected Ready, got Blocked({reason})"),
        CommitPreviewOutcome::WouldRefuse(paths) => panic!("expected Ready, got {paths:?}"),
        CommitPreviewOutcome::WouldRefuseDeclarations(declarations) => {
            panic!("expected Ready, got {declarations:?}")
        }
    }
}

/// **Below the JSON band the warning is prikk's own line, carried verbatim** (RFC 057
/// decision 2): there is no report to read numbers from there, so there is nothing for stikk to
/// word.
#[test]
fn prikks_own_active_patch_warning_is_carried_verbatim_into_the_preview_and_consequence() {
    let backend = ready_backend().with_orientation(orientation(800, None)).with_orientation(
        Orientation {
            interrupted_materialization: None,
            active_patch_warning: Some(stikk_prikk::ActivePatchWarning::Said("warning: active patches (800) at or above the recommended threshold (800); consider running `prikk seal`".to_string())),
            ..orientation(800, None)
        },
    );
    match commit_preview(
        &backend,
        std::path::Path::new("/repo"),
        "heads/main",
        &a_message(),
    )
    .expect("reads")
    {
        CommitPreviewOutcome::Ready { preview, token } => {
            assert!(
                preview
                    .active_patch_notice
                    .as_deref()
                    .is_some_and(|n| n.contains("recommended threshold"))
            );
            assert!(
                token
                    .summary()
                    .consequence
                    .contains("recommended threshold")
            );
        }
        CommitPreviewOutcome::Blocked(reason) => panic!("expected Ready, got Blocked({reason})"),
        CommitPreviewOutcome::WouldRefuse(paths) => panic!("expected Ready, got {paths:?}"),
        CommitPreviewOutcome::WouldRefuseDeclarations(declarations) => {
            panic!("expected Ready, got {declarations:?}")
        }
    }
}

#[test]
fn confirm_and_execute_carries_the_commit_result_through() {
    let backend = ready_backend().with_commit(CommitResult {
        baseline_ref: "heads/main".to_string(),
        patch_id: "1".repeat(64),
        wal_sequence: 1,
        operations: 1,
        referenced_blobs: 1,
        text_edits: 0,
        changes: Vec::new(),
        notes: Vec::new(),
    });
    let repo = std::path::Path::new("/repo");
    let CommitPreviewOutcome::Ready { token, .. } =
        commit_preview(&backend, repo, "heads/main", &a_message()).expect("reads")
    else {
        panic!("expected Ready");
    };
    let outcome = commit_confirm_and_execute(
        &backend,
        repo,
        *token,
        author_readiness(),
        crate::confirm::Evidence::ExplicitYes(Seen::WholeCard),
    )
    .expect("confirm+execute succeeds");
    assert_eq!(outcome.operation, COMMIT_OPERATION);
    assert_eq!(outcome.result.patch_id, "1".repeat(64));
}

#[test]
fn execute_refuses_when_the_change_token_moved_between_preview_and_confirm() {
    let backend = ready_backend();
    let repo = std::path::Path::new("/repo");
    let CommitPreviewOutcome::Ready { token, .. } =
        commit_preview(&backend, repo, "heads/main", &a_message()).expect("reads")
    else {
        panic!("expected Ready");
    };
    let moved = backend.with_change_token(ChangeToken::compose(
        [("heads/main", "1".repeat(64).as_str())],
        0,
        None,
        &stikk_model::CurrentBranch::NotReported,
    ));
    let err = commit_confirm_and_execute(
        &moved,
        repo,
        *token,
        author_readiness(),
        crate::confirm::Evidence::ExplicitYes(Seen::WholeCard),
    )
    .expect_err("must refuse");
    assert_eq!(err.class(), "stale");
}

#[test]
fn a_cross_ref_race_reaching_the_seam_propagates_as_cross_ref_not_lock_conflict() {
    let backend = ready_backend().with_commit_cross_ref(
        "lock conflict: active WAL is owned by heads/main; requested ref heads/other",
    );
    let repo = std::path::Path::new("/repo");
    let CommitPreviewOutcome::Ready { token, .. } =
        commit_preview(&backend, repo, "heads/main", &a_message()).expect("reads")
    else {
        panic!("expected Ready");
    };
    let err = commit_confirm_and_execute(
        &backend,
        repo,
        *token,
        author_readiness(),
        crate::confirm::Evidence::ExplicitYes(Seen::WholeCard),
    )
    .expect_err("must refuse");
    assert_eq!(err.class(), "cross-ref");
}

#[test]
fn read_only_refuses_even_with_author_keys_present() {
    let backend = ready_backend();
    let repo = std::path::Path::new("/repo");
    let CommitPreviewOutcome::Ready { token, .. } =
        commit_preview(&backend, repo, "heads/main", &a_message()).expect("reads")
    else {
        panic!("expected Ready");
    };
    let read_only = stikk_model::Readiness {
        author: RoleReadiness::Unknown,
        maintainer: stikk_model::RoleReadiness::NotReady,
        read_only: true,
        author_retired: false,
    };
    let err = commit_confirm_and_execute(
        &backend,
        repo,
        *token,
        read_only,
        crate::confirm::Evidence::ExplicitYes(Seen::WholeCard),
    )
    .expect_err("must refuse");
    assert_eq!(err.class(), "not-ready");
}

#[test]
fn viewer_capability_refuses() {
    let backend = ready_backend();
    let repo = std::path::Path::new("/repo");
    let CommitPreviewOutcome::Ready { token, .. } =
        commit_preview(&backend, repo, "heads/main", &a_message()).expect("reads")
    else {
        panic!("expected Ready");
    };
    let err = commit_confirm_and_execute(
        &backend,
        repo,
        *token,
        stikk_model::Readiness::none(),
        crate::confirm::Evidence::ExplicitYes(Seen::WholeCard),
    )
    .expect_err("must refuse");
    assert_eq!(err.class(), "not-ready");
}

#[test]
fn declined_evidence_refuses_without_touching_the_seam() {
    // Tier 2 needs an explicit yes; a typed name is the wrong shape for this tier.
    let backend = ready_backend().with_commit_refusal("should never be reached");
    let repo = std::path::Path::new("/repo");
    let CommitPreviewOutcome::Ready { token, .. } =
        commit_preview(&backend, repo, "heads/main", &a_message()).expect("reads")
    else {
        panic!("expected Ready");
    };
    let err = commit_confirm_and_execute(
        &backend,
        repo,
        *token,
        author_readiness(),
        crate::confirm::Evidence::TypedName("heads/main".to_string(), Seen::WholeCard),
    )
    .expect_err("must refuse");
    assert_eq!(err.class(), "declined");
}

// RFC 027 decision 5 — commit's prevention, on prikk's verdict and nothing else.

fn entry(kind: &str, path: &str, authoring: stikk_prikk::Authoring) -> stikk_prikk::WorktreeEntry {
    stikk_prikk::WorktreeEntry {
        kind: kind.to_string(),
        path: path.to_string(),
        note: "a note".to_string(),
        authoring,
    }
}

/// A dirty ≥ 0.39 tree: prikk 0.41's own measured shape — an authored modification beside an untracked
/// symlink `commit` refuses, with the reason `commit` prints.
fn refused_symlink_worktree() -> WorktreeStatus {
    WorktreeStatus {
        refused_declarations: None,
        untracked: 1,
        refused: Some(1),
        entries: vec![
            entry(
                "untracked",
                "link.txt",
                stikk_prikk::Authoring::Refused(
                    "precondition not met: link.txt: worktree symlink authoring is out of scope"
                        .to_string(),
                ),
            ),
            entry("modified", "readme.txt", stikk_prikk::Authoring::Authored),
        ],
        ..dirty_worktree()
    }
}

#[test]
fn a_refused_entry_makes_commit_unavailable_and_carries_the_entry() {
    let backend = ready_backend()
        .with_version(0, 41, 0)
        .with_worktree_status(refused_symlink_worktree());
    match commit_preview(
        &backend,
        std::path::Path::new("/repo"),
        "heads/main",
        &a_message(),
    )
    .expect("reads")
    {
        CommitPreviewOutcome::WouldRefuse(paths) => {
            assert_eq!(
                paths,
                vec![RefusedPath {
                    kind: ChangeKind::Untracked,
                    path: "link.txt".to_string(),
                    reason: "precondition not met: link.txt: worktree symlink authoring is out of \
                             scope"
                        .to_string(),
                }],
                "only the refused entry is carried, with its kind and prikk's reason verbatim"
            );
        }
        other => panic!("expected WouldRefuse, got {other:?}"),
    }
}

#[test]
fn the_cross_ref_and_clean_checks_still_come_first() {
    // Decision 5: after both. A cross-ref commit is refused whatever the entries say, and says so.
    let backend = ready_backend()
        .with_version(0, 41, 0)
        .with_worktree_status(refused_symlink_worktree())
        .with_orientation(orientation(2, Some("heads/other")));
    assert!(matches!(
        commit_preview(
            &backend,
            std::path::Path::new("/repo"),
            "heads/main",
            &a_message()
        )
        .expect("reads"),
        CommitPreviewOutcome::Blocked(_)
    ));
}

#[test]
fn an_unreported_verdict_offers_commit_exactly_as_before() {
    // Below 0.39: prikk states no verdict, so stikk infers no refusal (decision 5).
    let mut status = dirty_worktree();
    status.untracked = 1;
    status.entries = vec![entry(
        "untracked",
        "link.txt",
        stikk_prikk::Authoring::Unreported,
    )];
    let backend = ready_backend()
        .with_version(0, 28, 1)
        .with_worktree_status(status);
    assert!(matches!(
        commit_preview(
            &backend,
            std::path::Path::new("/repo"),
            "heads/main",
            &a_message()
        )
        .expect("reads"),
        CommitPreviewOutcome::Ready { .. }
    ));
}

#[test]
fn at_0_41_an_unsupported_path_prikk_marks_authored_does_not_block() {
    // Q1 ruled (b): prevention rests on prikk's verdict alone. **A prikk 0.41 fact, kept true of 0.41**
    // (RFC 029 Handoff A §5): 0.41 marks these `authored`. 0.42 marks them refused, and the next test is
    // the same rule doing what it waited for.
    let mut status = dirty_worktree();
    status.unsupported = 1;
    status.refused = Some(0);
    status.entries = vec![entry(
        "unsupported-path",
        "/tmp/repo/back\\slash.txt",
        stikk_prikk::Authoring::Authored,
    )];
    let backend = ready_backend()
        .with_version(0, 41, 0)
        .with_worktree_status(status);
    assert!(matches!(
        commit_preview(
            &backend,
            std::path::Path::new("/repo"),
            "heads/main",
            &a_message()
        )
        .expect("reads"),
        CommitPreviewOutcome::Ready { .. }
    ));
}

#[test]
fn at_0_42_a_refused_unsupported_path_makes_commit_unavailable() {
    // RFC 029 Handoff A §5: prikk 0.42 reports an unrepresentable name as refused, with `commit`'s own
    // reason, so RFC 027's Q1 ruling (b) now prevents that commit — **with no change in stikk**. The entry
    // is in prikk 0.42's captured shape (`WORKTREE_UNSUPPORTED_JSON_0_42`): relative path, refused.
    let reason = "invalid name: backslashes are not allowed in repository paths";
    let mut status = dirty_worktree();
    status.modified = 0;
    status.unsupported = 1;
    status.refused = Some(1);
    status.entries = vec![entry(
        "unsupported-path",
        "back\\slash.txt",
        stikk_prikk::Authoring::Refused(reason.to_string()),
    )];
    let backend = ready_backend()
        .with_version(0, 42, 0)
        .with_worktree_status(status);
    match commit_preview(
        &backend,
        std::path::Path::new("/repo"),
        "heads/main",
        &a_message(),
    )
    .expect("reads")
    {
        CommitPreviewOutcome::WouldRefuse(paths) => assert_eq!(
            paths,
            vec![RefusedPath {
                kind: ChangeKind::Unsupported,
                path: "back\\slash.txt".to_string(),
                reason: reason.to_string(),
            }]
        ),
        other => panic!("expected WouldRefuse at 0.42, got {other:?}"),
    }
}

#[test]
fn the_next_steps_say_prikkignore_is_committed_too() {
    // RFC 027 F3: `.prikkignore` is authored into the same commit. A step without that clause is false.
    let steps = would_refuse_next_steps(&[RefusedPath {
        kind: ChangeKind::Untracked,
        path: "link.txt".to_string(),
        reason: "r".to_string(),
    }]);
    assert!(steps.iter().any(|s| s.contains("Remove or replace")));
    let ignore = steps
        .iter()
        .find(|s| s.contains(".prikkignore"))
        .expect("a .prikkignore step");
    assert!(
        ignore.contains("part of this commit"),
        "the .prikkignore step must say the file is committed: {ignore:?}"
    );
    assert!(
        !steps.iter().any(|s| s.contains('\u{FFFD}')),
        "no substituted name, so no caution about one: {steps:?}"
    );
}

#[test]
fn a_substituted_name_gets_the_caution_that_it_is_not_the_real_name() {
    let steps = would_refuse_next_steps(&[RefusedPath {
        kind: ChangeKind::Untracked,
        path: "bad\u{FFFD}name.txt".to_string(),
        reason: "r".to_string(),
    }]);
    let caution = steps
        .iter()
        .find(|s| s.contains('\u{FFFD}'))
        .expect("a caution for a name shown with U+FFFD");
    assert!(caution.contains("not the file's real name"));
    assert!(caution.contains("will not match"));
}

// RFC 030 decision 3 — commit's confirmation re-reads the worktree (handoff v2 §5d, tests 1–6).
//
// Every `Stale` and refusal path below also asserts `commit_calls() == 0`: the re-read exists so that
// `prikk commit` does not run on a worktree the preview never showed, and a test that only checked the
// error would pass on code that committed first and complained after.

/// The worktree a preview lists: one modified file, authored.
fn previewed_worktree() -> WorktreeStatus {
    WorktreeStatus {
        refused_declarations: None,
        modified: 1,
        entries: vec![entry(
            "modified",
            "readme.txt",
            stikk_prikk::Authoring::Authored,
        )],
        ..dirty_worktree()
    }
}

/// Preview, then confirm at once with an explicit yes — the only two steps a commit has.
fn preview_then_confirm(backend: &NullBackend) -> Result<Outcome<CommitResult>> {
    let repo = std::path::Path::new("/repo");
    let CommitPreviewOutcome::Ready { token, .. } =
        commit_preview(backend, repo, "heads/main", &a_message()).expect("reads")
    else {
        panic!("expected Ready");
    };
    commit_confirm_and_execute(
        backend,
        repo,
        *token,
        author_readiness(),
        crate::confirm::Evidence::ExplicitYes(Seen::WholeCard),
    )
}

fn is_stale(result: &Result<Outcome<CommitResult>>, want: StaleCause) -> bool {
    matches!(
        result,
        Err(StikkError::Stale { operation, cause }) if operation == COMMIT_OPERATION && *cause == want
    )
}

#[test]
fn an_equal_re_read_commits() {
    let backend = ready_backend()
        .with_worktree_status(previewed_worktree())
        .with_worktree_status_on_reread(previewed_worktree());
    let result = preview_then_confirm(&backend);
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(backend.commit_calls(), 1);
}

#[test]
fn an_entry_added_before_confirmation_is_stale_worktree_and_never_commits() {
    let mut grown = previewed_worktree();
    grown.untracked = 1;
    grown.entries.push(entry(
        "untracked",
        "notes.tmp",
        stikk_prikk::Authoring::Authored,
    ));
    let backend = ready_backend()
        .with_worktree_status(previewed_worktree())
        .with_worktree_status_on_reread(grown);
    let result = preview_then_confirm(&backend);
    assert!(is_stale(&result, StaleCause::Worktree), "{result:?}");
    assert_eq!(backend.commit_calls(), 0, "commit must not run");
}

#[test]
fn only_a_count_differing_is_stale_worktree_and_never_commits() {
    let mut counted = previewed_worktree();
    counted.modified = 2;
    let backend = ready_backend()
        .with_worktree_status(previewed_worktree())
        .with_worktree_status_on_reread(counted);
    let result = preview_then_confirm(&backend);
    assert!(is_stale(&result, StaleCause::Worktree), "{result:?}");
    assert_eq!(backend.commit_calls(), 0, "commit must not run");
}

#[test]
fn only_the_declarations_differing_is_stale_worktree_and_never_commits() {
    // M7's shape: the shell moved a.txt to b.txt before the preview; `prikk mv` declared it after. The
    // entries are identical, and only the declaration says `commit` would now author `rename-path`.
    let moved = WorktreeStatus {
        refused_declarations: None,
        missing: 1,
        modified: 0,
        untracked: 1,
        entries: vec![
            entry("missing", "a.txt", stikk_prikk::Authoring::Authored),
            entry("untracked", "b.txt", stikk_prikk::Authoring::Authored),
        ],
        ..dirty_worktree()
    };
    let declared = WorktreeStatus {
        refused_declarations: None,
        declarations: vec![stikk_prikk::RenameDeclaration {
            resolution: None,
            refusal: None,
            content_changed: None,
            mode_changed: None,
            old_path: "a.txt".to_string(),
            new_path: "b.txt".to_string(),
        }],
        ..moved.clone()
    };
    let backend = ready_backend()
        .with_worktree_status(moved)
        .with_worktree_status_on_reread(declared);
    let result = preview_then_confirm(&backend);
    assert!(is_stale(&result, StaleCause::Worktree), "{result:?}");
    assert_eq!(backend.commit_calls(), 0, "commit must not run");
}

#[test]
fn a_refused_re_read_propagates_and_never_commits() {
    let backend = ready_backend()
        .with_worktree_status(previewed_worktree())
        .with_worktree_status_refusal_on_reread("error: ref does not exist: heads/main");
    let result = preview_then_confirm(&backend);
    match &result {
        Err(StikkError::Refusal { message }) => {
            assert_eq!(message, "error: ref does not exist: heads/main");
        }
        other => panic!("expected the re-read's refusal, got {other:?}"),
    }
    assert_eq!(backend.commit_calls(), 0, "commit must not run");
}

#[test]
fn a_current_branch_moved_alone_is_stale_repository_before_any_re_read() {
    // M6: refs and queue unchanged, prikk's current branch moved, the worktree unchanged. The token
    // catches it first — and the re-read here is scripted to refuse, so reaching it would have returned
    // that refusal instead of `Stale { Repository }`.
    let token_on = |branch: &str| {
        ChangeToken::compose(
            [("heads/main", "0".repeat(64).as_str())],
            0,
            None,
            &stikk_model::CurrentBranch::Branch(
                stikk_model::RefName::parse(branch).expect("a ref name"),
            ),
        )
    };
    let backend = ready_backend()
        .with_worktree_status(previewed_worktree())
        .with_worktree_status_refusal_on_reread("the re-read must not be reached")
        .with_change_token(token_on("heads/main"));
    let repo = std::path::Path::new("/repo");
    let CommitPreviewOutcome::Ready { token, .. } =
        commit_preview(&backend, repo, "heads/main", &a_message()).expect("reads")
    else {
        panic!("expected Ready");
    };
    let switched = backend.clone().with_change_token(token_on("heads/dev"));
    let result = commit_confirm_and_execute(
        &switched,
        repo,
        *token,
        author_readiness(),
        crate::confirm::Evidence::ExplicitYes(Seen::WholeCard),
    );
    assert!(is_stale(&result, StaleCause::Repository), "{result:?}");
    assert_eq!(switched.commit_calls(), 0, "commit must not run");
}

/// RFC 029 Handoff B §5, safeguard 3: commit's notice in each row of the table, byte-exact, computed
/// from the preview's own Orientation read.
///
/// **This runs below prikk 0.42** — `NullBackend::supported()`'s own default — which is now
/// load-bearing: from 0.42 a commit to a branch that is not the current one is **blocked** rather
/// than noticed (RFC 063 decision 4), and the next test is that rule. The notice is what the rows
/// below 0.42 still get, and what `Unresolved` gets at every version.
#[test]
fn commits_branch_notice_follows_each_row_of_safeguard_three_exactly() {
    use stikk_model::{CurrentBranch, RefName};
    let rows = [
        (
            CurrentBranch::Branch(RefName::parse("heads/dev").unwrap()),
            Some(
                "This targets heads/main. prikk's current branch is heads/dev, the ref prikk uses \
                 when no --ref is given.",
            ),
        ),
        (
            CurrentBranch::Branch(RefName::parse("heads/main").unwrap()),
            None,
        ),
        (
            CurrentBranch::Unresolved("<unresolved; run `prikk doctor`>".to_string()),
            Some(
                "This targets heads/main. prikk's current branch is <unresolved; run `prikk doctor`>.",
            ),
        ),
        (CurrentBranch::NotReported, None),
    ];
    for (current, expected) in rows {
        let backend = ready_backend().with_orientation(Orientation {
            interrupted_materialization: None,
            current_branch: current.clone(),
            ..orientation(0, None)
        });
        match commit_preview(
            &backend,
            std::path::Path::new("/repo"),
            "heads/main",
            &a_message(),
        )
        .expect("reads")
        {
            CommitPreviewOutcome::Ready { token, .. } => {
                assert_eq!(
                    token.summary().branch_notice.as_deref(),
                    expected,
                    "{current:?}"
                );
            }
            other => panic!("expected Ready for {current:?}, got {other:?}"),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// RFC 032: the confirmation counts renames honestly, names declarations prikk will not author, names a ref
// with no published history, and — trap 1 — never makes an unpublished ref's commit stale.
// ---------------------------------------------------------------------------------------------

fn declared(old: &str, new: &str) -> stikk_prikk::RenameDeclaration {
    stikk_prikk::RenameDeclaration {
        resolution: None,
        refusal: None,
        content_changed: None,
        mode_changed: None,
        old_path: old.into(),
        new_path: new.into(),
    }
}

/// A report shaped like a measured row: `entries` as `(kind, path)`, and `declarations`.
fn row(
    entries: &[(&str, &str)],
    declarations: Vec<stikk_prikk::RenameDeclaration>,
) -> WorktreeStatus {
    let count = |kind: &str| entries.iter().filter(|(k, _)| *k == kind).count() as u64;
    WorktreeStatus {
        refused_declarations: None,
        clean: entries.is_empty(),
        tracked: 2,
        missing: count("missing"),
        modified: count("modified"),
        untracked: count("untracked"),
        refused: Some(0),
        entries: entries
            .iter()
            .map(|(kind, path)| entry(kind, path, stikk_prikk::Authoring::Authored))
            .collect(),
        declarations,
        ..dirty_worktree()
    }
}

fn ready_summary(backend: &NullBackend) -> ConfirmationSummary {
    match commit_preview(
        backend,
        std::path::Path::new("/repo"),
        "heads/main",
        &a_message(),
    )
    .expect("reads")
    {
        CommitPreviewOutcome::Ready { token, .. } => token.summary().clone(),
        other => panic!("expected Ready, got {other:?}"),
    }
}

/// **RFC 082 decisions 2 and 4: a paired rename is one recorded change, and nothing is counted.**
///
/// **This test used to assert the opposite**, and that is the defect RFC 082 names: the card
/// counted the rename three times -- once as a rename, once as a missing path and once as an
/// untracked one -- and carried a sentence whose only job was to explain the arithmetic. prikk
/// records **one** `rename-path` (measured at 0.65 by the suite's `rfc082_*` legs), and the card
/// now says that and only that.
#[test]
fn a_paired_rename_is_one_recorded_change_and_nothing_is_counted() {
    let backend = ready_backend().with_worktree_status(row(
        &[("missing", "a.txt"), ("untracked", "b.txt")],
        vec![declared("a.txt", "b.txt")],
    ));
    let summary = ready_summary(&backend);
    let records = summary.records.as_ref().expect("a commit records");
    assert_eq!(
        records.changes,
        [crate::confirm::RecordedChange::Renamed {
            from: "a.txt".to_string(),
            to: "b.txt".to_string(),
            // This fixture's declaration carries no resolution and no content words, which is
            // every prikk below 0.44: silence, and the row says only the move.
            also: crate::confirm::RenameAlso::Nothing,
        }],
        "one row, and neither half listed again"
    );
    assert!(
        records.not_recorded.is_empty() && records.unmeasured.is_empty(),
        "nothing is held back: {records:?}"
    );
    assert!(
        summary.counts.is_empty(),
        "decision 4: the counts leave this card: {:?}",
        summary.counts
    );
    assert!(summary.declaration_notices.is_empty());
    assert_eq!(summary.history_notice, None, "heads/main is published");
}

/// **Every mapping decision 1 makes, in one card** (RFC 082 decision 1), in prikk's own order.
#[test]
fn each_entry_becomes_the_word_for_what_the_commit_records() {
    let backend = ready_backend().with_worktree_status(row(
        &[
            ("untracked", "added.txt"),
            ("modified", "edited.txt"),
            ("missing", "gone.txt"),
        ],
        Vec::new(),
    ));
    let records = ready_summary(&backend).records.expect("a commit records");
    assert_eq!(
        records.changes,
        [
            crate::confirm::RecordedChange::New("added.txt".to_string()),
            crate::confirm::RecordedChange::Changed("edited.txt".to_string()),
            crate::confirm::RecordedChange::Deleted("gone.txt".to_string()),
        ],
        "prikk's words for the folder become stikk's for what is recorded, in prikk's order"
    );
}

/// **The two labelled lists, and nothing of them among the rows** (RFC 082 decision 3).
///
/// **`unsupported` is here on measured grounds**: prikk marks such an entry `Refused` from 0.39
/// and stikk already blocks the commit before any card (`compute`), so the only prikk that
/// reaches a card with one is below 0.39, where prikk states no verdict -- which is what
/// `Unreported` is here. §1.2 of the handoff measured both.
#[test]
fn what_is_not_recorded_and_what_stikk_has_not_measured_each_get_their_own_list() {
    let backend = ready_backend().with_worktree_status(stikk_prikk::WorktreeStatus {
        entries: vec![
            entry("modified", "edited.txt", stikk_prikk::Authoring::Authored),
            entry(
                "unsupported-path",
                "back\\slash.txt",
                stikk_prikk::Authoring::Unreported,
            ),
            entry("typechange", "odd.txt", stikk_prikk::Authoring::Unreported),
        ],
        ..dirty_worktree()
    });
    let records = ready_summary(&backend).records.expect("a commit records");
    assert_eq!(
        records.changes,
        [crate::confirm::RecordedChange::Changed(
            "edited.txt".to_string()
        )],
        "only what is recorded is under Records: {records:?}"
    );
    // **Each list whole, as pairs**: the kind is prikk's own word, verbatim and not stikk's
    // shortening of it, and the path is the one prikk reported.
    assert_eq!(
        records
            .not_recorded
            .iter()
            .map(|held| (held.kind.as_str(), held.path.as_str()))
            .collect::<Vec<_>>(),
        vec![("unsupported-path", "back\\slash.txt")],
        "{records:?}"
    );
    assert_eq!(
        records
            .unmeasured
            .iter()
            .map(|held| (held.kind.as_str(), held.path.as_str()))
            .collect::<Vec<_>>(),
        vec![("typechange", "odd.txt")],
        "{records:?}"
    );
}

#[test]
fn rows_1_and_2_are_named_on_the_card_and_never_counted_as_renames() {
    let row_1 = ready_backend().with_worktree_status(row(
        &[("missing", "a.txt")],
        vec![declared("a.txt", "b.txt")],
    ));
    let summary = ready_summary(&row_1);
    // **Not a rename row** (RFC 082 decision 2): prikk will not author this declaration as one,
    // so its one listed entry is a row by decision 1's mapping and the notice says why.
    let records = summary.records.as_ref().expect("a commit records");
    assert_eq!(
        records.changes,
        [crate::confirm::RecordedChange::Deleted("a.txt".to_string())],
        "{records:?}"
    );
    assert_eq!(
        summary.declaration_notices,
        [
            "declared rename a.txt → b.txt: prikk's report does not list b.txt, so prikk will not author it as a rename"
        ]
    );

    let row_2 = ready_backend().with_worktree_status(row(
        &[("untracked", "b.txt")],
        vec![declared("a.txt", "b.txt")],
    ));
    assert_eq!(
        ready_summary(&row_2).declaration_notices,
        [
            "declared rename a.txt → b.txt: a.txt is present again, and prikk refuses to commit until the declaration is resolved"
        ]
    );
}

#[test]
fn row_5_is_blocked_as_clean_with_the_source_present_notice_and_its_way_out() {
    let backend = ready_backend().with_worktree_status(row(&[], vec![declared("a.txt", "b.txt")]));
    match commit_preview(
        &backend,
        std::path::Path::new("/repo"),
        "heads/main",
        &a_message(),
    )
    .expect("reads")
    {
        CommitPreviewOutcome::Blocked(reason) => assert_eq!(
            reason,
            "the worktree matches this ref's replay baseline — there is nothing to commit; declared rename a.txt → b.txt: a.txt is present again, and prikk refuses to commit until the declaration is resolved; in a terminal, prikk mv b.txt a.txt drops it"
        ),
        other => panic!("expected Blocked, got {other:?}"),
    }
    // A clean worktree with no declaration keeps the reason it always had.
    let plain = ready_backend().with_worktree_status(row(&[], Vec::new()));
    match commit_preview(
        &plain,
        std::path::Path::new("/repo"),
        "heads/main",
        &a_message(),
    )
    .expect("reads")
    {
        CommitPreviewOutcome::Blocked(reason) => assert_eq!(
            reason,
            "the worktree matches this ref's replay baseline — there is nothing to commit"
        ),
        other => panic!("expected Blocked, got {other:?}"),
    }
}

fn first_commit_worktree() -> WorktreeStatus {
    WorktreeStatus {
        refused_declarations: None,
        tracked: 0,
        ..row(
            &[("untracked", "x.txt"), ("untracked", "y.txt")],
            Vec::new(),
        )
    }
}

#[test]
fn the_card_names_a_ref_with_no_published_history_from_refs_and_the_queue() {
    let unpublished = |queued, target| {
        ready_backend()
            .with_refs(Vec::new())
            .with_orientation(orientation(queued, target))
            .with_worktree_status(first_commit_worktree())
    };
    assert_eq!(
        ready_summary(&unpublished(0, None))
            .history_notice
            .as_deref(),
        Some("heads/main has no published history: this would be its first commit")
    );
    assert_eq!(
        ready_summary(&unpublished(2, Some("heads/main")))
            .history_notice
            .as_deref(),
        Some(
            "heads/main has no published history: this adds to its 2 queued patch(es), and nothing is sealed until the queue is sealed"
        )
    );
    // A count with no target reported: nothing is claimed about the queue.
    assert_eq!(
        ready_summary(&unpublished(3, None))
            .history_notice
            .as_deref(),
        Some("heads/main has no published history")
    );
    // The preview's view carries nothing from `refs()` (trap 1).
    let backend = unpublished(0, None);
    let CommitPreviewOutcome::Ready { preview, .. } = commit_preview(
        &backend,
        std::path::Path::new("/repo"),
        "heads/main",
        &a_message(),
    )
    .expect("reads") else {
        panic!("expected Ready");
    };
    assert_eq!(
        preview.changes,
        crate::changes::from_status(first_commit_worktree())
    );
}

#[test]
fn a_failed_refs_read_fails_the_preview() {
    let backend = ready_backend().with_refs_refusal("branch list failed");
    assert!(
        commit_preview(
            &backend,
            std::path::Path::new("/repo"),
            "heads/main",
            &a_message()
        )
        .is_err()
    );
}

/// **Trap 1, in core** (handoff §8 test 5): preview a commit on an unpublished ref, re-read an equal worktree,
/// confirm — and the commit runs. Were publication state inside the view, the re-read would not carry it and
/// every such commit would be `Stale`.
#[test]
fn an_unpublished_refs_commit_is_not_stale_when_the_worktree_is_unchanged() {
    let backend = ready_backend()
        .with_refs(Vec::new())
        .with_worktree_status(first_commit_worktree())
        .with_worktree_status_on_reread(first_commit_worktree());
    let result = preview_then_confirm(&backend);
    assert!(result.is_ok(), "{result:?}");
    assert!(!is_stale(&result, StaleCause::Worktree));
    assert_eq!(backend.commit_calls(), 1);
}

// ---------------------------------------------------------------------------------------------
// RFC 034 decision 4 §5 and §7: a declaration prikk would refuse prevents the commit, and a checkout
// that stopped part-way makes the preview unavailable in prikk's own words.
// ---------------------------------------------------------------------------------------------

/// prikk's verbatim refusal for the measured source-back row, at 0.44.0 and 0.46.0 alike.
const SOURCE_BACK_REFUSAL: &str = "a.txt -> b.txt: the source is present in the worktree again, so \
                                   the declared move is not what the worktree holds. Run `prikk mv \
                                   b.txt a.txt` to drop the declaration, or `prikk mv a.txt b.txt` \
                                   to make the move again";

fn refused_declaration(old: &str, new: &str, reason: &str) -> stikk_prikk::RenameDeclaration {
    stikk_prikk::RenameDeclaration {
        old_path: old.into(),
        new_path: new.into(),
        resolution: Some(stikk_prikk::DeclarationResolution::Refused),
        refusal: Some(reason.into()),
        content_changed: None,
        mode_changed: None,
    }
}

#[test]
fn a_refused_declaration_prevents_the_commit_before_the_clean_check() {
    // **The measured row this exists for**: after `prikk mv a.txt b.txt` and a shell `mv b.txt a.txt`,
    // prikk reports `clean: true` and exits 0 — and refuses the commit. Checking clean first would hide
    // prikk's verdict behind stikk's own "nothing to commit" (RFC 034 §5).
    let mut status = row(
        &[],
        vec![refused_declaration("a.txt", "b.txt", SOURCE_BACK_REFUSAL)],
    );
    status.clean = true;
    status.refused = Some(0);
    status.refused_declarations = Some(1);
    let backend = ready_backend().with_worktree_status(status);
    match commit_preview(
        &backend,
        std::path::Path::new("/repo"),
        "heads/main",
        &a_message(),
    )
    .expect("reads")
    {
        CommitPreviewOutcome::WouldRefuseDeclarations(declarations) => {
            let [refused] = declarations.as_slice() else {
                panic!("expected exactly one refused declaration: {declarations:?}");
            };
            assert_eq!(refused.old_path, "a.txt");
            assert_eq!(refused.new_path, "b.txt");
            assert_eq!(
                refused.reason, SOURCE_BACK_REFUSAL,
                "prikk's own refusal, verbatim — it already names the ways out"
            );
        }
        other => panic!("expected the declaration prevention, got {other:?}"),
    }
}

#[test]
fn a_refused_path_and_a_refused_declaration_are_different_preventions() {
    // The symlink row: a path refused, no declaration refused — RFC 027's prevention, unchanged.
    let mut symlink = row(
        &[("missing", "a.txt"), ("untracked", "b.txt")],
        vec![stikk_prikk::RenameDeclaration {
            old_path: "a.txt".into(),
            new_path: "b.txt".into(),
            resolution: Some(stikk_prikk::DeclarationResolution::Rename),
            refusal: None,
            content_changed: None,
            mode_changed: None,
        }],
    );
    symlink.refused = Some(1);
    symlink.refused_declarations = Some(0);
    for entry in symlink.entries.iter_mut().filter(|e| e.path == "b.txt") {
        entry.authoring = stikk_prikk::Authoring::Refused(
            "b.txt: worktree symlink authoring is out of scope".into(),
        );
    }
    let backend = ready_backend().with_worktree_status(symlink);
    match commit_preview(
        &backend,
        std::path::Path::new("/repo"),
        "heads/main",
        &a_message(),
    )
    .expect("reads")
    {
        CommitPreviewOutcome::WouldRefuse(paths) => {
            let [refused] = paths.as_slice() else {
                panic!("expected exactly one refused path: {paths:?}");
            };
            assert_eq!(refused.path, "b.txt");
        }
        other => panic!("expected the path prevention, got {other:?}"),
    }
}

/// **stikk's sentence, with prikk's routes delimited inside it** (RFC 057 decision 2, as
/// review v1 refined it). The card's text wraps on whitespace, so two commands run together
/// would leave no way to see where the first ends — and these are the commands the reader is
/// meant to copy.
#[test]
fn an_interrupted_materialization_makes_the_preview_unavailable_with_prikks_routes() {
    const ROUTES: [&str; 2] = [
        "prikk checkout --patch-materialize --ref heads/main",
        "prikk branch switch heads/main",
    ];
    let mut orientation = orientation(0, None);
    orientation.interrupted_materialization =
        Some(ROUTES.iter().map(ToString::to_string).collect());
    let backend = ready_backend().with_orientation(orientation);
    match commit_preview(
        &backend,
        std::path::Path::new("/repo"),
        "heads/main",
        &a_message(),
    )
    .expect("reads")
    {
        CommitPreviewOutcome::Blocked(reason) => {
            assert!(
                reason.starts_with("A checkout or branch switch stopped part-way."),
                "stikk's sentence, and no \"prikk reports:\": {reason}"
            );
            assert!(!reason.contains("prikk reports"), "{reason}");
            // **Each route whole, inside backticks, joined by " or "** -- so the two commands
            // cannot read as one.
            assert!(
                reason.contains(&format!("`{}` or `{}`.", ROUTES[0], ROUTES[1])),
                "delimited and joined: {reason}"
            );
        }
        other => panic!("expected Blocked, got {other:?}"),
    }
}

/// **The sentence generalises past prikk's two routes.** prikk sends two today; three join with
/// commas and *"or"* before the last, so a longer list stays a sentence.
#[test]
fn the_interrupted_sentence_joins_two_routes_with_or_and_more_with_commas() {
    let routes =
        |n: usize| -> Vec<String> { (1..=n).map(|i| format!("prikk route-{i}")).collect() };
    assert!(
        crate::interrupted_sentence(&routes(1)).ends_with("then run `prikk route-1`."),
        "{}",
        crate::interrupted_sentence(&routes(1))
    );
    assert!(
        crate::interrupted_sentence(&routes(2))
            .ends_with("then run `prikk route-1` or `prikk route-2`."),
        "{}",
        crate::interrupted_sentence(&routes(2))
    );
    assert!(
        crate::interrupted_sentence(&routes(3))
            .ends_with("then run `prikk route-1`, `prikk route-2`, or `prikk route-3`."),
        "{}",
        crate::interrupted_sentence(&routes(3))
    );
}

#[test]
fn the_card_carries_prikks_content_words_for_a_resolved_rename() {
    let status = row(
        &[("missing", "a.txt"), ("untracked", "b.txt")],
        vec![stikk_prikk::RenameDeclaration {
            old_path: "a.txt".into(),
            new_path: "b.txt".into(),
            resolution: Some(stikk_prikk::DeclarationResolution::Rename),
            refusal: None,
            content_changed: Some(true),
            mode_changed: Some(false),
        }],
    );
    let backend = ready_backend().with_worktree_status(status);
    let summary = ready_summary(&backend);
    assert_eq!(
        summary.records.as_ref().expect("a commit records").changes,
        [crate::confirm::RecordedChange::Renamed {
            from: "a.txt".to_string(),
            to: "b.txt".to_string(),
            also: crate::confirm::RenameAlso::Content,
        }],
        "still one row, and what the rename also does is on it"
    );
    // **The card says it once** (review §2.2): on the row, where decision 2 puts it, and **not**
    // in the notices, which the window labels *Warning*. A content change is not a warning -- it
    // is `edit-text` beside `rename-path`, part of what the commit records.
    assert!(
        summary.declaration_notices.is_empty(),
        "the content words left the notices: {:?}",
        summary.declaration_notices
    );
}

// ---------------------------------------------------------------------------------------------
// RFC 063 decision 4: a commit goes to prikk's current branch, and nowhere else.
// ---------------------------------------------------------------------------------------------

/// **Blocked when the branches differ, from 0.42** (F4), and the sentence names both of them and
/// the keys that get the reader to the other one.
///
/// **Nothing is read past the orientation**: the worktree read is scripted to refuse, so reaching
/// it would return that refusal instead of this block — which is also why no token can exist for
/// this outcome.
#[test]
fn a_commit_to_another_branch_is_blocked_from_0_42_and_reads_no_worktree() {
    use stikk_model::{CurrentBranch, RefName};
    for minor in [42, 55, 56, 58] {
        let backend = ready_backend()
            .with_version(0, minor, 0)
            .with_worktree_status_refusal("the worktree must not be read")
            .with_orientation(Orientation {
                interrupted_materialization: None,
                current_branch: CurrentBranch::Branch(RefName::parse("heads/dev").unwrap()),
                ..orientation(0, None)
            });
        match commit_preview(
            &backend,
            std::path::Path::new("/repo"),
            "heads/main",
            &a_message(),
        )
        .expect("reads")
        {
            CommitPreviewOutcome::Blocked(reason) => {
                assert_eq!(
                    reason,
                    "This commits the files in your folder, and your folder is on heads/dev. To \
                     commit to heads/main, switch to it first: b, then the branch, then s.",
                    "0.{minor}"
                );
                assert_eq!(
                    reason,
                    commits_to_the_current_branch("heads/dev", "heads/main"),
                    "0.{minor}: the sentence is the one function's"
                );
            }
            other => panic!("0.{minor}: expected a block, got {other:?}"),
        }
    }
}

/// **Allowed when they match**, which is the ordinary case: the commit's files are the files prikk
/// last wrote into the folder.
#[test]
fn a_commit_to_the_current_branch_is_offered() {
    use stikk_model::{CurrentBranch, RefName};
    for minor in [42, 58] {
        let backend = ready_backend()
            .with_version(0, minor, 0)
            .with_orientation(Orientation {
                interrupted_materialization: None,
                current_branch: CurrentBranch::Branch(RefName::parse("heads/main").unwrap()),
                ..orientation(0, None)
            });
        match commit_preview(
            &backend,
            std::path::Path::new("/repo"),
            "heads/main",
            &a_message(),
        )
        .expect("reads")
        {
            CommitPreviewOutcome::Ready { token, .. } => assert_eq!(
                token.summary().branch_notice,
                None,
                "0.{minor}: nothing to say about a branch you are on"
            ),
            other => panic!("0.{minor}: expected Ready, got {other:?}"),
        }
    }
}

/// **`Unresolved` and below 0.42 are allowed, with today's notice** (decision 4): stikk infers no
/// current branch prikk did not name (`C-T2c′`), and below 0.42 prikk names none at all.
#[test]
fn an_unnamed_current_branch_keeps_the_notice_rather_than_blocking() {
    use stikk_model::{CurrentBranch, RefName};
    let unresolved = ready_backend()
        .with_version(0, 58, 0)
        .with_orientation(Orientation {
            interrupted_materialization: None,
            current_branch: CurrentBranch::Unresolved(
                "<unresolved; run `prikk doctor`>".to_string(),
            ),
            ..orientation(0, None)
        });
    match commit_preview(
        &unresolved,
        std::path::Path::new("/repo"),
        "heads/main",
        &a_message(),
    )
    .expect("reads")
    {
        CommitPreviewOutcome::Ready { token, .. } => assert_eq!(
            token.summary().branch_notice.as_deref(),
            Some(
                "This targets heads/main. prikk's current branch is <unresolved; run `prikk doctor`>."
            ),
        ),
        other => panic!("expected Ready, got {other:?}"),
    }

    // Below 0.42 prikk reports a branch nowhere, and a scripted one is not stikk's to act on.
    let old = ready_backend()
        .with_version(0, 41, 0)
        .with_orientation(Orientation {
            interrupted_materialization: None,
            current_branch: CurrentBranch::Branch(RefName::parse("heads/dev").unwrap()),
            ..orientation(0, None)
        });
    assert!(
        matches!(
            commit_preview(
                &old,
                std::path::Path::new("/repo"),
                "heads/main",
                &a_message()
            )
            .expect("reads"),
            CommitPreviewOutcome::Ready { .. }
        ),
        "below 0.42 the commit is offered"
    );
}

// ============================================================ RFC 083 decision 3

/// `heads/main` closed, at the minor given.
fn on_a_closed_main(minor: u32) -> NullBackend {
    ready_backend()
        .with_version(0, minor, 0)
        .with_refs(vec![stikk_prikk::RefEntry {
            name: "heads/main".to_string(),
            id: "0".repeat(64),
            closed: true,
            received: false,
        }])
}

#[test]
fn a_commit_onto_a_closed_branch_is_blocked_at_both_bands() {
    for (minor, expect_reopen) in [(64_u32, false), (65, true)] {
        let backend = on_a_closed_main(minor);
        match commit_preview(
            &backend,
            std::path::Path::new("/repo"),
            "heads/main",
            &a_message(),
        )
        .expect("reads")
        {
            CommitPreviewOutcome::Blocked(reason) => {
                assert!(
                    reason.contains("heads/main is closed"),
                    "0.{minor}: {reason}"
                );
                assert!(
                    reason.contains("b, then the branch, then s"),
                    "0.{minor}: the way out is stikk's own Switch: {reason}"
                );
                assert_eq!(
                    reason.contains("prikk branch reopen heads/main"),
                    expect_reopen,
                    "0.{minor}: {reason}"
                );
            }
            other => panic!("0.{minor}: a closed branch blocks the commit, got {other:?}"),
        }
    }
}

#[test]
fn the_closed_branch_is_the_reason_given_over_a_clean_worktree() {
    // **RFC 083 decision 3's ordering, and the point of it.** With the worktree clean *and* the
    // branch closed, the old guard order would have said *nothing to commit* -- true, and the
    // one thing not to act on, because an edit would not make this commit possible either.
    let backend = on_a_closed_main(65).with_worktree_status(WorktreeStatus {
        refused_declarations: None,
        reff: "heads/main".to_string(),
        clean: true,
        tracked: 1,
        unchanged: 1,
        missing: 0,
        modified: 0,
        untracked: 0,
        unsupported: 0,
        refused: None,
        entries: Vec::new(),
        queued_elsewhere: None,
        declarations: Vec::new(),
        skipped: Vec::new(),
    });
    match commit_preview(
        &backend,
        std::path::Path::new("/repo"),
        "heads/main",
        &a_message(),
    )
    .expect("reads")
    {
        CommitPreviewOutcome::Blocked(reason) => {
            assert!(reason.contains("is closed"), "{reason}");
            assert!(
                !reason.contains("there is nothing to commit"),
                "the closed branch is the reason, not the empty worktree: {reason}"
            );
        }
        other => panic!("a closed branch blocks the commit, got {other:?}"),
    }
}

#[test]
fn an_open_branch_still_commits() {
    // The run that would pass a guard blocking everything.
    let backend = ready_backend()
        .with_version(0, 65, 0)
        .with_refs(vec![stikk_prikk::RefEntry {
            name: "heads/main".to_string(),
            id: "0".repeat(64),
            closed: false,
            received: false,
        }]);
    match commit_preview(
        &backend,
        std::path::Path::new("/repo"),
        "heads/main",
        &a_message(),
    )
    .expect("reads")
    {
        CommitPreviewOutcome::Ready { .. } => {}
        other => panic!("an open branch commits, got {other:?}"),
    }
}

/// **A commit message for these tests** (RFC 082 decision 7): core's own type, so a test cannot
/// preview a commit with a message core would refuse.
fn a_message() -> crate::CommitMessage {
    crate::CommitMessage::new("a patch").expect("not blank")
}

// ================================================ RFC 082: the message is a type core owns

/// **What is a commit message** (RFC 082 decision 7): text that is not blank once trimmed, kept
/// trimmed, and nothing else.
#[test]
fn a_commit_message_is_text_that_is_not_blank() {
    for empty in ["", " ", "\t", "\n", "   \t \n  ", "\u{3000}"] {
        assert!(
            CommitMessage::new(empty).is_none(),
            "{empty:?} is not a message"
        );
    }
    for (typed, kept) in [
        ("a note", "a note"),
        ("  a note  ", "a note"),
        ("\na note\n", "a note"),
        // **An inner newline is kept.** A commit message has a subject and a body, and trimming
        // the ends is not a licence to reshape the middle.
        ("subject\n\nbody", "subject\n\nbody"),
        ("  subject\n\nbody\n", "subject\n\nbody"),
        (
            "設定ファイルを3つ直しました。",
            "設定ファイルを3つ直しました。",
        ),
    ] {
        assert_eq!(
            CommitMessage::new(typed).map(|message| message.as_str().to_string()),
            Some(kept.to_string()),
            "{typed:?}"
        );
    }
}

/// **What prikk records is the message the card showed** (RFC 082 decision 7), through the seam.
///
/// `commit_confirm_and_execute` takes no message: the token carries it. **So there is no second
/// place a message could come from**, and this follows the one there is -- typed, trimmed, shown
/// on the card, and handed to the seam -- byte for byte.
#[test]
fn the_message_prikk_records_is_the_one_the_card_showed() {
    let backend = ready_backend();
    let typed = "  trimmed at the ends, kept in the middle\n\nand a body\n";
    let message = CommitMessage::new(typed).expect("not blank");
    let outcome = commit_preview(&backend, Path::new("/repo"), "heads/main", &message)
        .expect("the preview reads");
    let CommitPreviewOutcome::Ready { token, .. } = outcome else {
        panic!("the fixture arms the card: {outcome:?}");
    };

    // **The card says it**, before anything is confirmed (decision 6).
    assert_eq!(
        token.summary().message_note.as_deref(),
        Some("trimmed at the ends, kept in the middle\n\nand a body"),
        "the card restates what will be recorded"
    );

    commit_confirm_and_execute(
        &backend,
        Path::new("/repo"),
        *token,
        author_readiness(),
        Evidence::ExplicitYes(Seen::WholeCard),
    )
    .expect("the commit goes through");

    assert_eq!(
        backend.commit_messages(),
        vec!["trimmed at the ends, kept in the middle\n\nand a body".to_string()],
        "and the seam was handed exactly that"
    );
}

/// **The run that fails it**: today's summary, with the counts a commit used to carry and no
/// message on the card.
///
/// Without this, a card that still filled `counts` and left `message_note` empty would pass every
/// assertion above -- the mapping would be right and the card would say none of it. Here the
/// armed summary is read for both properties at once: **no counts**, because a commit's counts
/// were prikk's words for the folder (decision 1), and **a message**, because the reader typed
/// one (decision 6).
#[test]
fn a_commit_card_carries_records_and_a_message_and_no_counts() {
    let backend = ready_backend();
    let message = CommitMessage::new("a note").expect("not blank");
    let outcome = commit_preview(&backend, Path::new("/repo"), "heads/main", &message)
        .expect("the preview reads");
    let CommitPreviewOutcome::Ready { token, .. } = outcome else {
        panic!("the fixture arms the card: {outcome:?}");
    };
    let summary = token.summary();
    assert!(
        summary.counts.is_empty(),
        "a commit's card has no counts left: {:?}",
        summary.counts
    );
    assert!(
        summary.records.is_some(),
        "and it says what it records instead: {summary:?}"
    );
    assert_eq!(
        summary.message_note.as_deref(),
        Some("a note"),
        "and the message is on it"
    );
}

// ------------------------------------- RFC 084 decision 2: the current branch, closed

/// **A commit aimed away from a closed current branch is still aimed away from it** (RFC 084
/// decision 2, RFC 063 decision 4).
///
/// **The run that fails it:** the `if let` that read only `Branch`, which let a commit onto
/// another ref through over a closed current branch -- the state prikk refuses at 0.56 and above,
/// after the reader has typed their message, and that silently mixed two branches' work below it.
#[test]
fn rfc084_a_commit_elsewhere_over_a_closed_current_branch_is_blocked() {
    let closed = stikk_model::CurrentBranch::Closed(
        stikk_model::RefName::parse("heads/main").expect("a ref name"),
    );
    let backend = NullBackend::supported()
        .with_version(0, 66, 0)
        .with_orientation(Orientation {
            current_branch: closed.clone(),
            ..orientation(0, None)
        })
        .with_worktree_status(dirty_worktree())
        .with_change_token(ChangeToken::compose(
            [("heads/main", "0".repeat(64).as_str())],
            0,
            None,
            &closed,
        ))
        .with_readiness(stikk_prikk::ReadinessReport {
            readiness: author_readiness(),
            author: stikk_prikk::RoleDetail::default(),
            maintainer: stikk_prikk::RoleDetail::default(),
        });
    match commit_preview(
        &backend,
        std::path::Path::new("/repo"),
        "heads/other",
        &a_message(),
    )
    .expect("reads")
    {
        CommitPreviewOutcome::Blocked(reason) => {
            assert!(reason.contains("heads/main"), "{reason}");
            assert!(reason.contains("heads/other"), "{reason}");
        }
        other => panic!("a commit away from the current branch is blocked: {other:?}"),
    }
}

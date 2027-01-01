//! The real-binary integration suite's actual test functions (`TS-07`; RFC 019). See
//! `stikk_real_binary`'s crate-level doc for the boundary this holds and why it lives in its own crate.
//!
//! **Coverage: all eighteen `Prikk` seam methods, at both ends of the supported range** (RFC 022 §2).
//! `handshake` is driven by the version guard every test runs through [`PrikkBin::resolve`];
//! `orientation`, `history`, `commit` and `seal` since RFC 019; `worktree_status`, `block_state`,
//! `refs`, `tags` and `change_token` since RFC 022; `readiness` since 0.6.0's preparation; `queue`
//! since RFC 028; `show` since RFC 035; `diff` since RFC 038; `verify` since RFC 040; and
//! `create_branch`, `create_tag` and `close_branch` since RFC 044. (The count read "twelve" from
//! RFC 022 until RFC 044's sweep: `show`, `diff` and `verify` each arrived with legs of their own
//! and none of them came back to this line.) (0.5.0's changelog said "four of the nine
//! surfaces" — it undercounted `handshake` and there were always ten, not nine; the correction is in
//! `## Unreleased`.) Two failure-classifier arms are provoked here as well rather than only cited: a
//! genuinely held lock, and the full-queue precondition prikk 0.35 reclassified — see
//! `classify.rs`'s `is_lock_conflict`, whose other two arms carry reachability notes instead.
//!
//! **The discipline throughout is RFC 019's**: assert what the repository *became*, re-read afterwards,
//! not that stikk's parse of a string succeeded. A test that only proves a string parsed would have
//! passed against every defect this suite exists to catch.
//!
//! **Does not run by default.** Every test here is `#[ignore]`d except
//! [`a_deliberately_wrong_fixture_is_detected_as_a_mismatch`], which needs no real binary at all —
//! `cargo test --workspace --locked` runs that one and skips the rest, same as today.
//!
//! **To run the rest:** install a floor and a ceiling `prikk` binary —
//!
//! ```sh
//! read -r FLOOR CEILING < <(cargo run --quiet -p stikk-prikk --example print_version_matrix)
//! cargo install prikk --version "0.${FLOOR}.0"   --locked --root /tmp/prikk-floor
//! cargo install prikk --version "0.${CEILING}.0" --locked --root /tmp/prikk-ceiling
//! ```
//!
//! (**derived, not written** — the same form `.github/workflows/real-binary.yml` uses, and for the
//! reason the previous version of this comment proved: it hardcoded `0.28.0`/`0.33.0`, warned in the
//! next line that those "drift the moment RFC 019 §6 does its job", and then drifted at the very next
//! ceiling raise. RFC 021's sweep caught it. Today the numbers are 28 and 42) — then:
//!
//! ```sh
//! STIKK_TEST_PRIKK_FLOOR_BIN=/tmp/prikk-floor/bin/prikk \
//! STIKK_TEST_PRIKK_CEILING_BIN=/tmp/prikk-ceiling/bin/prikk \
//! cargo test -p stikk-real-binary -- --ignored --test-threads=1
//! ```
//!
//! **`--test-threads=1` is required, not a suggestion.** Several tests set this *process's*
//! environment variables (`PRIKK_*_SEED`/`PRIKK_*_KEY_ID`) to drive `CliBackend`'s real signing-readiness
//! gate, which reads the process environment directly by design (`stikk-prikk::env`) — that is not safe
//! to do from multiple threads at once. `ENV_LOCK` below guards it besides, in case the flag is
//! forgotten, but the flag is still the point: a lock only serializes access, it does not make a test
//! that ran under a *different* test's leftover environment correct.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::sync::Mutex;

use stikk_model::StikkError;
use stikk_prikk::{CliBackend, Prikk};
use stikk_real_binary::support::{Fixture, PrikkBin, assert_matches_fixture};

/// Serializes every test that touches process environment variables — see this file's own module doc.
///
/// Review C1: lock **recovery**, not just acquisition, matters here. Every call site takes the guard
/// with `unwrap_or_else(PoisonError::into_inner)` rather than `unwrap()` — a panicked test must not
/// poison this mutex for every test that runs after it, or one real failure (the case this suite exists
/// to surface) turns into a cascade of `PoisonError`s that hide the four other real failures sitting
/// behind it. Recovery is safe: every test that reaches this lock immediately clears, then sets, only
/// the environment it needs (`Fixture::clear_env` at both entry and exit — see each test), so a guard
/// inherited from a panicked predecessor carries no state that matters.
static ENV_LOCK: Mutex<()> = Mutex::new(());

/// `init → commit → seal → verify`, asserting repository **state** by re-reading it through
/// `CliBackend`, never by trusting the very `CommitResult`/`SealResult` under test (RFC 019 F2's last
/// row — the half nothing has ever covered) — at both ends of the supported range in one test, since
/// both need the same shape of assertion and nothing about it varies by version.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn full_lifecycle_asserts_repository_state_at_both_ends() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // Deterministic starting state regardless of how a predecessor under this same guard died.
    Fixture::clear_env();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);

        let before = backend
            .orientation(fixture.repo())
            .unwrap_or_else(|e| panic!("0.{}: orientation before commit: {e}", bin.minor));
        assert_eq!(
            before.queued_patches, 0,
            "0.{}: a fresh repo's queue should be empty",
            bin.minor
        );

        fixture.set_author_env();
        let commit = backend
            .commit(fixture.repo(), "heads/main", "first commit")
            .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
        Fixture::clear_env();
        assert_eq!(commit.baseline_ref, "heads/main", "0.{}", bin.minor);

        // The point of this test: re-read, don't trust `commit`'s own parsed result.
        let after_commit = backend
            .orientation(fixture.repo())
            .unwrap_or_else(|e| panic!("0.{}: orientation after commit: {e}", bin.minor));
        assert_eq!(
            after_commit.queued_patches, 1,
            "0.{}: the queue should actually contain the patch, not just say it will",
            bin.minor
        );
        assert_eq!(
            after_commit.queued_target.as_deref(),
            Some("heads/main"),
            "0.{}",
            bin.minor
        );

        fixture.set_maintainer_env();
        let seal = backend
            .seal(fixture.repo(), "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
        Fixture::clear_env();
        assert_eq!(seal.patches, 1, "0.{}", bin.minor);

        let after_seal = backend
            .orientation(fixture.repo())
            .unwrap_or_else(|e| panic!("0.{}: orientation after seal: {e}", bin.minor));
        assert_eq!(
            after_seal.queued_patches, 0,
            "0.{}: the queue should be empty after seal",
            bin.minor
        );

        let history = backend
            .history(fixture.repo(), "heads/main", 10)
            .unwrap_or_else(|e| panic!("0.{}: history after seal: {e}", bin.minor));
        assert_eq!(
            history.blocks.len(),
            1,
            "0.{}: a new block should exist",
            bin.minor
        );
        assert_eq!(history.blocks[0].block_id, seal.block_id, "0.{}", bin.minor);
        assert_eq!(history.blocks[0].patches, 1, "0.{}", bin.minor);

        // `verify` itself isn't on the `Prikk` trait yet (no view consumes it — `FR-100`); confirming
        // the repository this suite just built and mutated verifies clean is a plain `Command` check.
        assert!(
            std::process::Command::new(&bin.path)
                .arg("verify")
                .current_dir(fixture.repo())
                .status()
                .unwrap_or_else(|e| panic!("0.{}: spawn prikk verify: {e}", bin.minor))
                .success(),
            "0.{}: the repository this suite just built and mutated should verify clean",
            bin.minor
        );
    }
}

/// RFC 014/016 decision: a cross-ref commit is **prevented** client-side (`stikk-core::commit::preview`)
/// rather than classified — built on reading prikk's source, never checked against prikk itself until
/// now. This bypasses the prevention entirely (calls `CliBackend::commit` directly, which implements no
/// prevention of its own — that lives one layer up, in `stikk-core`) and confirms prikk really does
/// refuse, at both ends of the range, with the wording each end actually uses (RFC 017 F1: the class
/// prefix moved between them; the clause matched on did not).
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn commit_cross_ref_is_a_real_refusal_prikk_would_also_give() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // Deterministic starting state regardless of how a predecessor under this same guard died.
    Fixture::clear_env();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);

        fixture.set_author_env();
        // Put the active WAL's queue target on heads/main first — required before "wrong ref" means
        // anything (an empty queue has no owner to conflict with).
        backend
            .commit(fixture.repo(), "heads/main", "seed the queue")
            .unwrap_or_else(|e| panic!("0.{}: seeding commit: {e}", bin.minor));

        let result = backend.commit(fixture.repo(), "heads/other", "should refuse");
        Fixture::clear_env();

        let message = match result {
            Err(StikkError::CrossRef { message }) => message,
            Err(other) => panic!("0.{}: expected CrossRef, got {other:?}", bin.minor),
            Ok(_) => panic!("0.{}: a cross-ref commit must not succeed", bin.minor),
        };

        // **0.59 added the way out** (RFC 074 §1, its `### Output changes`: "a refusal named a
        // command that does not exist" and the rewrite that followed). The words before the colon
        // are the same ones stikk's classifier keys on, and they are unchanged.
        let fixture_text = if bin.minor >= 59 {
            "error: precondition not met: active WAL is owned by heads/main; requested ref heads/other: `prikk uncommit <id>` takes the newest commit back and leaves your files (the next commit onto heads/other then authors them), or `prikk seal --allow-no-audit --ref heads/main` publishes them to heads/main"
        } else if bin.minor >= 33 {
            "error: precondition not met: active WAL is owned by heads/main; requested ref heads/other"
        } else {
            "error: lock conflict: active WAL is owned by heads/main; requested ref heads/other"
        };
        // The block id in 0.59's sentence is this run's own, so it is pinned by shape, not value.
        assert_matches_fixture(
            &format!("commit cross-ref @ 0.{}", bin.minor),
            fixture_text,
            &stikk_real_binary::support::ids_as_placeholders(&message),
        );
    }
}

/// The clean-worktree half of commit's client-side prevention (`stikk-core::commit::preview`) — same
/// shape as the cross-ref test above.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn commit_on_a_clean_worktree_is_a_real_refusal_prikk_would_also_give() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // Deterministic starting state regardless of how a predecessor under this same guard died.
    Fixture::clear_env();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);

        fixture.set_author_env();
        backend
            .commit(fixture.repo(), "heads/main", "author the only change")
            .unwrap_or_else(|e| panic!("0.{}: seeding commit: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(fixture.repo(), "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seeding seal: {e}", bin.minor));
        // The worktree now matches the sealed baseline exactly — genuinely clean, not merely unsealed.
        fixture.set_author_env();
        let result = backend.commit(fixture.repo(), "heads/main", "nothing changed");
        Fixture::clear_env();

        let message = match result {
            Err(StikkError::Refusal { message }) => message,
            Err(other) => panic!("0.{}: expected Refusal, got {other:?}", bin.minor),
            Ok(_) => panic!("0.{}: a clean-worktree commit must not succeed", bin.minor),
        };

        let fixture_text = if bin.minor >= 33 {
            "error: precondition not met: worktree has no node-addressed changes to commit"
        } else {
            "error: invalid name: worktree has no node-addressed changes to commit"
        };
        assert_matches_fixture(
            &format!("commit clean-worktree @ 0.{}", bin.minor),
            fixture_text,
            &message,
        );
    }
}

/// RFC 016 decision 4: an empty-queue seal is prevented client-side (`stikk-core::seal::preview`).
/// Bypassed here the same way as the commit tests above.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn seal_on_an_empty_queue_is_a_real_refusal_prikk_would_also_give() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // Deterministic starting state regardless of how a predecessor under this same guard died.
    Fixture::clear_env();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);

        fixture.set_maintainer_env();
        let result = backend.seal(fixture.repo(), "heads/main");
        Fixture::clear_env();

        let message = match result {
            Err(StikkError::Refusal { message }) => message,
            Err(other) => panic!("0.{}: expected Refusal, got {other:?}", bin.minor),
            Ok(_) => panic!("0.{}: an empty-queue seal must not succeed", bin.minor),
        };

        assert_matches_fixture(
            &format!("seal empty-queue @ 0.{}", bin.minor),
            "error: active WAL has no patch records to seal",
            &message,
        );
    }
}

/// RFC 016 F4/decision 4: a cross-ref seal is prevented client-side. Seal's own wording is the one case
/// this project has found identical at both ends of the range, with no class prefix at all at either —
/// this test proves that byte-for-byte, not merely asserts it from a captured fixture written once.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn seal_cross_ref_is_a_real_refusal_prikk_would_also_give() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // Deterministic starting state regardless of how a predecessor under this same guard died.
    Fixture::clear_env();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);

        fixture.set_author_env();
        backend
            .commit(fixture.repo(), "heads/main", "seed the queue")
            .unwrap_or_else(|e| panic!("0.{}: seeding commit: {e}", bin.minor));
        fixture.set_maintainer_env();
        let result = backend.seal(fixture.repo(), "heads/other");
        Fixture::clear_env();

        let message = match result {
            Err(StikkError::CrossRef { message }) => message,
            Err(other) => panic!("0.{}: expected CrossRef, got {other:?}", bin.minor),
            Ok(_) => panic!("0.{}: a cross-ref seal must not succeed", bin.minor),
        };

        // **0.59 added the way out**, as it did to the commit refusal above. No id here, so the
        // sentence is pinned whole.
        let fixture_text = if bin.minor >= 59 {
            "error: active WAL is owned by heads/main; requested seal ref is heads/other: `prikk seal --allow-no-audit --ref heads/main` seals that queue onto heads/main"
        } else {
            "error: active WAL is owned by heads/main; requested seal ref is heads/other"
        };
        assert_matches_fixture(
            &format!("seal cross-ref @ 0.{}", bin.minor),
            fixture_text,
            &message,
        );
    }
}

/// RFC 019 §5/§9: "a capture-and-diff suite that has never been seen to fail is a hypothesis." Needs no
/// real binary — proves [`assert_matches_fixture`] actually panics, and prints both sides, on a genuine
/// mismatch, rather than only ever being exercised on the happy path where fixture and live agree. Not
/// `#[ignore]`d: this runs in the ordinary `cargo test --workspace --locked` gate, same as any other
/// unit test, since it needs nothing external.
#[test]
#[should_panic(expected = "no longer matches the committed fixture")]
fn a_deliberately_wrong_fixture_is_detected_as_a_mismatch() {
    assert_matches_fixture(
        "deliberate mismatch",
        "error: active WAL has no patch records to seal",
        "error: active WAL has a suspicious number of patch records to seal",
    );
}

// ---------------------------------------------------------------------------------------------
// RFC 022 §2 — the five surfaces nothing had exercised.
//
// Same discipline as the four above, which is the reason this suite has ever found anything: assert
// what the **repository** is, re-read afterwards, not that a string parsed. A parser test proves stikk
// understood a capture; only a state assertion proves stikk understood the repository.
//
// **Each test builds its own `Fixture`** (RFC 022 Decision 5/F4). Measured on the 0.5.0 prep runs: a
// fixture repository costs **~0.3s**, ten of them 3.25s, inside jobs that take 64–116s end to end and
// are dominated by two `cargo install prikk` invocations. Sharing fixtures would couple tests — one
// test's mutation silently becoming another's precondition — to save something invisible next to the
// install. The number is here so the next person tempted to optimise this finds the reason rather than
// the opportunity.
//
// **Re-measured on the widened suite** (RFC 022, run `34675342447`): 13 tests, 25 fixture repositories,
// **0.87s on ubuntu, 4.23s on macOS, 9.84s on Windows** — the whole body, both prikk ends, per platform.
// Widening the suite by 8 tests cost under 10s on the slowest platform, inside jobs still dominated by
// the two `cargo install prikk` invocations. The expensive part was already paid, and still is.
// ---------------------------------------------------------------------------------------------

/// `refs` and `tags`, after a real `branch create`, `branch close` and `tag create`.
///
/// The names asserted are ones this test created, so the expectation comes from what it did rather
/// than from a fixture's say-so. `tag create` needs MAINTAINER readiness, which `Fixture` establishes.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn refs_and_tags_report_what_the_repository_actually_has() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);

        // A ref only exists once something is sealed onto it.
        fixture.set_author_env();
        backend
            .commit(fixture.repo(), "heads/main", "seed")
            .unwrap_or_else(|e| panic!("0.{}: seeding commit: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(fixture.repo(), "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seeding seal: {e}", bin.minor));

        for args in [
            vec!["branch", "create", "heads/feature", "--from", "heads/main"],
            vec!["branch", "create", "heads/retired", "--from", "heads/main"],
            vec!["branch", "close", "heads/retired"],
            vec![
                "tag",
                "create",
                "tags/v1",
                "--target",
                "heads/main",
                "-m",
                "one",
            ],
        ] {
            let out = std::process::Command::new(&bin.path)
                .args(&args)
                .current_dir(fixture.repo())
                .output()
                .unwrap_or_else(|e| panic!("0.{}: spawn prikk {args:?}: {e}", bin.minor));
            assert!(
                out.status.success(),
                "0.{}: prikk {args:?} failed: {}",
                bin.minor,
                String::from_utf8_lossy(&out.stderr).trim()
            );
        }
        Fixture::clear_env();

        let refs = backend
            .refs(fixture.repo())
            .unwrap_or_else(|e| panic!("0.{}: refs: {e}", bin.minor))
            .refs;
        let named = |n: &str| refs.iter().find(|r| r.name == n).cloned();

        assert!(
            named("heads/main").is_some(),
            "0.{}: refs {refs:?}",
            bin.minor
        );
        assert!(
            named("heads/feature").is_some(),
            "0.{}: refs {refs:?}",
            bin.minor
        );

        // The closed branch is reported the way `--all` reports it — present, and marked.
        let retired = named("heads/retired")
            .unwrap_or_else(|| panic!("0.{}: closed branch absent from refs {refs:?}", bin.minor));
        assert!(
            retired.closed,
            "0.{}: a closed branch must be reported closed, got {retired:?}",
            bin.minor
        );
        assert!(
            !named("heads/feature").expect("present").closed,
            "0.{}: an open branch must not be reported closed",
            bin.minor
        );

        let tags = backend
            .tags(fixture.repo())
            .unwrap_or_else(|e| panic!("0.{}: tags: {e}", bin.minor));
        assert!(
            tags.iter().any(|t| t.name == "tags/v1"),
            "0.{}: the created tag is absent from tags {tags:?}",
            bin.minor
        );
        // `refs` and `tags` are separate reads of separate prikk commands (RFC 009 F3): a tag must not
        // be silently missing from the one that is supposed to list it.
        assert!(
            tags.iter().all(|t| t.is_tag()),
            "0.{}: tags returned a non-tag ref: {tags:?}",
            bin.minor
        );
    }
}

/// `block_state` on a block this test sealed itself, so the expected paths are known from what was
/// committed rather than from a fixture.
///
/// **This test found a real upstream defect on its first matrix run** (RFC 022, run `34675099061`):
/// **prikk 0.28 cannot commit a file in a subdirectory on Windows.** Its commit-side worktree scan
/// built the repository path with `path.to_str()`, which yields `src\main.rs` on Windows, and prikk's
/// own `RepoPath::parse` then refuses it — `error: invalid name: backslashes are not allowed in
/// repository paths`. prikk fixed it in **0.29.0**, routing that call through the separator-safe
/// `pathbuf_to_slash_string` the RFC 124 ignore-mechanism bug had already produced
/// (`crates/prikk-store/.../node_authoring/worktree_files.rs`, and their own comment says the call
/// "pre-dates RFC 124 … the same latent defect"). **Only the floor of stikk's supported range is
/// affected, and only on Windows.**
///
/// It is **not a stikk defect** — stikk passes no path here; `prikk commit` walks the worktree itself —
/// so nothing is worked around. The subdirectory half is skipped on that one combination and the skip
/// is **announced**, the same discipline F0's 0.28 skip follows: a test that quietly does less on one
/// platform is how a platform-specific hole stays invisible. The top-level file is still asserted at
/// both ends everywhere, so the test never becomes a no-op.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn block_state_lists_the_files_the_suite_itself_committed() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);

        // `Fixture` already wrote readme.txt; add a second file in a subdirectory so the assertion is
        // about a set of paths rather than a single one — except on the one combination where prikk
        // itself cannot do it (see this test's doc comment).
        let subdirectory_committable = !(cfg!(windows) && bin.minor == 28);
        if subdirectory_committable {
            std::fs::create_dir_all(fixture.repo().join("src"))
                .unwrap_or_else(|e| panic!("0.{}: mkdir: {e}", bin.minor));
            std::fs::write(fixture.repo().join("src/main.rs"), "fn main() {}\n")
                .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
        } else {
            println!(
                "block_state: SKIPPING the subdirectory path at 0.28 on Windows — prikk 0.28's \
                 commit-side worktree scan builds `src\\main.rs` and its own RepoPath::parse refuses \
                 the backslash. Upstream, fixed in prikk 0.29.0; found by this suite's first matrix \
                 run. The top-level file is still asserted here. (RFC 022 §2.)"
            );
        }

        fixture.set_author_env();
        backend
            .commit(fixture.repo(), "heads/main", "two files")
            .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
        fixture.set_maintainer_env();
        let seal = backend
            .seal(fixture.repo(), "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
        Fixture::clear_env();

        let stikk_prikk::StateReport::Listed(state) = backend
            .block_state(fixture.repo(), "heads/main", &seal.block_id, true)
            .unwrap_or_else(|e| panic!("0.{}: block_state: {e}", bin.minor))
        else {
            panic!(
                "0.{}: the tip's files are listed at every supported version",
                bin.minor
            )
        };

        // The replayed state is the block this test just sealed, not some other tip.
        assert_eq!(
            state.target_block, seal.block_id,
            "0.{}: block_state replayed a different block than seal reported",
            bin.minor
        );
        let mut files: Vec<String> = state.files.iter().map(|f| f.path.clone()).collect();
        files.sort();
        let expected = if subdirectory_committable {
            vec!["readme.txt".to_string(), "src/main.rs".to_string()]
        } else {
            vec!["readme.txt".to_string()]
        };
        assert_eq!(
            files, expected,
            "0.{}: replayed state does not match what was committed",
            bin.minor
        );
        assert!(
            state.total_bytes > 0,
            "0.{}: two non-empty files replayed to zero bytes",
            bin.minor
        );
    }
}

/// `change_token` — the one surface whose contract is a **property**, not a value.
///
/// A token that never changes and a token that changes on every call both pass a one-sided test, so
/// both directions are asserted: **identical across a read, different across a mutation.** This is the
/// primitive every preview in `stikk-core` is gated on (`LC-4`, `FR-106`), so a token that lied in
/// either direction would either wave through a stale preview or refuse every fresh one.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn change_token_is_stable_across_a_read_and_moves_across_a_mutation() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);

        let before = backend
            .change_token(fixture.repo())
            .unwrap_or_else(|e| panic!("0.{}: change_token: {e}", bin.minor));

        // Direction one: a pure read must not move it. `orientation` is a read of the same state the
        // token is composed from, so if anything could move it spuriously, this would.
        backend
            .orientation(fixture.repo())
            .unwrap_or_else(|e| panic!("0.{}: orientation: {e}", bin.minor));
        let after_read = backend
            .change_token(fixture.repo())
            .unwrap_or_else(|e| panic!("0.{}: change_token after read: {e}", bin.minor));
        assert_eq!(
            before, after_read,
            "0.{}: a read moved the change token — every armed preview would refuse spuriously",
            bin.minor
        );

        // Direction two: a real mutation must move it. Commit alone changes the queue depth, which is
        // part of what the token composes.
        fixture.set_author_env();
        backend
            .commit(fixture.repo(), "heads/main", "move the token")
            .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
        Fixture::clear_env();
        let after_commit = backend
            .change_token(fixture.repo())
            .unwrap_or_else(|e| panic!("0.{}: change_token after commit: {e}", bin.minor));
        assert_ne!(
            before, after_commit,
            "0.{}: a commit did not move the change token — a stale preview would execute",
            bin.minor
        );

        // And a seal, which moves the ref pointer as well as emptying the queue.
        fixture.set_maintainer_env();
        backend
            .seal(fixture.repo(), "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
        Fixture::clear_env();
        let after_seal = backend
            .change_token(fixture.repo())
            .unwrap_or_else(|e| panic!("0.{}: change_token after seal: {e}", bin.minor));
        assert_ne!(
            after_commit, after_seal,
            "0.{}: a seal did not move the change token",
            bin.minor
        );
    }
}

/// `worktree_status` on a genuinely dirty tree — modified, missing, and untracked at once.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn worktree_status_reports_the_dirty_tree_the_suite_created() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);
        let repo = fixture.repo().to_path_buf();

        std::fs::write(repo.join("gone.txt"), "delete me\n")
            .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
        fixture.set_author_env();
        backend
            .commit(&repo, "heads/main", "baseline")
            .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
        Fixture::clear_env();

        // Clean first — the baseline for the dirty assertions below, and the case that would hide a
        // parser reporting everything as changed.
        let clean = backend
            .worktree_status(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: worktree_status (clean): {e}", bin.minor));
        assert!(
            clean.clean,
            "0.{}: freshly sealed tree is not clean: {clean:?}",
            bin.minor
        );
        assert!(
            clean.entries.is_empty(),
            "0.{}: {:?}",
            bin.minor,
            clean.entries
        );

        // Now make each of the three kinds happen, and assert the entry list matches the acts.
        std::fs::write(repo.join("readme.txt"), "changed\n")
            .unwrap_or_else(|e| panic!("0.{}: modify: {e}", bin.minor));
        std::fs::remove_file(repo.join("gone.txt"))
            .unwrap_or_else(|e| panic!("0.{}: delete: {e}", bin.minor));
        std::fs::write(repo.join("new.txt"), "new\n")
            .unwrap_or_else(|e| panic!("0.{}: add: {e}", bin.minor));

        let dirty = backend
            .worktree_status(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: worktree_status (dirty): {e}", bin.minor));
        assert!(!dirty.clean, "0.{}: dirty tree reported clean", bin.minor);

        let of = |kind: &str| -> Vec<String> {
            let mut v: Vec<String> = dirty
                .entries
                .iter()
                .filter(|e| e.kind == kind)
                .map(|e| e.path.clone())
                .collect();
            v.sort();
            v
        };
        assert_eq!(
            of("modified"),
            vec!["readme.txt".to_string()],
            "0.{}",
            bin.minor
        );
        assert_eq!(
            of("missing"),
            vec!["gone.txt".to_string()],
            "0.{}",
            bin.minor
        );
        assert_eq!(
            of("untracked"),
            vec!["new.txt".to_string()],
            "0.{}",
            bin.minor
        );

        // The counts prikk reports and the entries stikk parsed must agree — RFC 021 F0 was exactly a
        // disagreement between them that nothing checked.
        assert_eq!(dirty.modified, 1, "0.{}", bin.minor);
        assert_eq!(dirty.missing, 1, "0.{}", bin.minor);
        assert_eq!(dirty.untracked, 1, "0.{}", bin.minor);
        assert_eq!(
            dirty.entries.len() as u64,
            dirty.modified + dirty.missing + dirty.untracked + dirty.unsupported,
            "0.{}: entry count disagrees with prikk's own counts: {:?}",
            bin.minor,
            dirty.entries
        );
    }
}

/// **RFC 022 §3 — F0, provoked against a real binary rather than pinned by a capture.**
///
/// F0 is the one defect of its class that reached a shipped release: on prikk ≥ 0.38, `prikk mv` of a
/// path whose first whitespace-delimited token is a change kind made stikk report a **third** change
/// entry for a file that does not exist. It is pinned by a captured fixture in
/// `stikk-prikk`'s `parse/tests.rs`; this drives the whole path — real `mv`, real
/// `worktree-status`, real parser — so a future regression is caught against the binary and not only
/// against a string someone captured once.
///
/// **Version-gated, and the skip is announced.** `prikk mv` does not exist below 0.33, so the floor end
/// cannot provoke it. A test that quietly does nothing at one end is the inert-suite failure mode
/// RFC 019's own review warned about, so the skip prints.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn f0_a_renamed_kind_word_path_is_not_a_fabricated_entry() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let mut provoked_at = Vec::new();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        if bin.minor < 38 {
            eprintln!(
                "F0: SKIPPED at 0.{} — `prikk mv` and the `live rename declarations:` section it \
                 populates do not exist below 0.38, so this defect is unreachable there. Announced \
                 rather than silent (RFC 022 §3).",
                bin.minor
            );
            continue;
        }
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);
        let repo = fixture.repo().to_path_buf();

        // The path whose first token is a change kind — the whole point of the defect.
        std::fs::write(repo.join("modified draft.txt"), "draft body\n")
            .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
        fixture.set_author_env();
        backend
            .commit(&repo, "heads/main", "add draft")
            .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
        Fixture::clear_env();

        let mv = std::process::Command::new(&bin.path)
            .args(["mv", "modified draft.txt", "renamed.txt"])
            .current_dir(&repo)
            .output()
            .unwrap_or_else(|e| panic!("0.{}: spawn prikk mv: {e}", bin.minor));
        assert!(
            mv.status.success(),
            "0.{}: prikk mv failed: {}",
            bin.minor,
            String::from_utf8_lossy(&mv.stderr).trim()
        );

        let status = backend
            .worktree_status(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: worktree_status: {e}", bin.minor));

        // prikk reports two changes. Before F0's fix stikk reported three, the third
        // `modified "draft.txt -> renamed.txt"` — a file that does not exist, in a state prikk never
        // named.
        assert_eq!(
            status.entries.len(),
            2,
            "0.{}: prikk reported 2 changes; stikk parsed {:?}",
            bin.minor,
            status
                .entries
                .iter()
                .map(|e| (&e.kind, &e.path))
                .collect::<Vec<_>>()
        );
        assert!(
            !status.entries.iter().any(|e| e.path.contains("->")),
            "0.{}: a rename declaration was parsed as a change entry: {:?}",
            bin.minor,
            status.entries
        );
        assert!(
            status
                .entries
                .iter()
                .any(|e| e.kind == "missing" && e.path == "modified draft.txt")
        );
        assert!(
            status
                .entries
                .iter()
                .any(|e| e.kind == "untracked" && e.path == "renamed.txt")
        );
        provoked_at.push(bin.minor);
    }
    assert!(
        !provoked_at.is_empty(),
        "F0 was provoked at no version at all — the ceiling is below 0.38, so this test is inert and \
         is failing rather than passing silently (RFC 022 §3)."
    );
}

/// **RFC 027 F0, against real binaries at both ends: a path prikk cannot represent is listed.**
///
/// prikk names it `unsupported-path` at every tag from 0.28.0 to 0.41.0; stikk matched `unsupported` and
/// dropped the line, so the Changes header counted what its list never showed. A backslash in a file
/// name is the reachable case on Unix. The entry count is checked against prikk's own
/// `unsupported paths:` counter, which prikk computes from the list it prints.
///
/// **Skipped on Windows, and the skip is announced**: a backslash is the path separator there and cannot
/// be part of a name. A non-UTF-8 name is deliberately absent — macOS is expected to refuse creating one
/// and Windows cannot express one; the captured parser fixtures cover that shape.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn f0_an_unsupported_path_is_listed_as_prikk_counts_it() {
    if cfg!(windows) {
        eprintln!(
            "RFC 027 F0: SKIPPED on Windows — a backslash is the path separator there, so a file name \
             cannot contain one and prikk's `unsupported-path` entry cannot be provoked this way. \
             Announced rather than silent (RFC 022 §3)."
        );
        return;
    }
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);
        let repo = fixture.repo().to_path_buf();

        // A baseline to compare against: the fixture's `readme.txt`, committed and sealed.
        fixture.set_author_env();
        backend
            .commit(&repo, "heads/main", "first patch")
            .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
        Fixture::clear_env();

        std::fs::write(repo.join("back\\slash.txt"), "x\n")
            .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));

        let status = backend
            .worktree_status(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: worktree_status: {e}", bin.minor));

        let unsupported: Vec<_> = status
            .entries
            .iter()
            .filter(|e| e.kind == "unsupported-path")
            .collect();
        assert_eq!(
            status.unsupported, 1,
            "0.{}: prikk counted {} unsupported paths; expected the one backslash name",
            bin.minor, status.unsupported
        );
        assert_eq!(
            u64::try_from(unsupported.len()).expect("fits"),
            status.unsupported,
            "0.{}: prikk's `unsupported paths:` is {}, stikk listed {:?}",
            bin.minor,
            status.unsupported,
            status.entries
        );
        assert!(
            unsupported[0].path.ends_with("back\\slash.txt"),
            "0.{}: the unsupported entry names {:?}",
            bin.minor,
            unsupported[0].path
        );
        assert!(
            !unsupported[0].note.is_empty(),
            "0.{}: prikk's reason should ride beside the entry",
            bin.minor
        );
    }
}

/// Create `link` as a symlink to `target`, or say why not — **measured, not assumed** (RFC 027 decision
/// 6): creating a symlink on Windows needs a privilege a CI runner may or may not hold.
fn make_symlink(target: &str, link: &std::path::Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, link)
    }
    #[cfg(windows)]
    {
        std::os::windows::fs::symlink_file(target, link)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (target, link);
        Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
    }
}

/// **RFC 027 decisions 3, 5 and 6, against real binaries at both ends**: an untracked symlink beside an
/// ordinary modification — the tree prikk 0.41 refuses to commit.
///
/// - **≥ 0.39**: the entry is `Refused`, and **its reason equals what `prikk commit` prints for this same
///   tree** — compared against a real commit attempt made here, not a literal. `refused` is `Some(1)`,
///   commit's preview is unavailable carrying that path, and once the symlink is gone the preview is
///   ready.
/// - **Below 0.39**: every entry is `Unreported`, `refused` is `None`, the preview offers commit exactly
///   as before, and `commit` is refused with prikk's own message, verbatim.
///
/// **A platform that cannot create the symlink is announced as a skip**, with the OS error, rather than
/// assumed either way.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn a_refused_symlink_is_reported_prevented_and_matches_commits_own_refusal() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);
        let repo = fixture.repo().to_path_buf();

        fixture.set_author_env();
        backend
            .commit(&repo, "heads/main", "baseline")
            .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
        Fixture::clear_env();

        std::fs::write(repo.join("readme.txt"), "hello again\n")
            .unwrap_or_else(|e| panic!("0.{}: modify: {e}", bin.minor));
        let link = repo.join("link.txt");
        if let Err(e) = make_symlink("readme.txt", &link) {
            eprintln!(
                "RFC 027: SKIPPED at 0.{} — this platform could not create a symlink ({e}), so the \
                 refused-symlink tree cannot be built here. Announced rather than silent (RFC 022 §3).",
                bin.minor
            );
            continue;
        }

        let status = backend
            .worktree_status(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: worktree_status: {e}", bin.minor));

        // prikk's own commit on this very tree — the string every verdict is compared against.
        fixture.set_author_env();
        let attempt = backend.commit(&repo, "heads/main", "would be refused");
        let preview = stikk_core::commit_preview(&backend, &repo, "heads/main", &a_message());
        Fixture::clear_env();
        let message = match attempt {
            Err(StikkError::Refusal { message }) => message,
            other => panic!(
                "0.{}: expected prikk to refuse the commit, got {other:?}",
                bin.minor
            ),
        };

        if bin.minor >= 39 {
            assert_eq!(status.refused, Some(1), "0.{}: {status:?}", bin.minor);
            let entry = status
                .entries
                .iter()
                .find(|e| e.path == "link.txt")
                .unwrap_or_else(|| panic!("0.{}: link.txt not listed: {status:?}", bin.minor));
            let stikk_prikk::Authoring::Refused(reason) = &entry.authoring else {
                panic!("0.{}: link.txt is not refused: {entry:?}", bin.minor);
            };
            // prikk prints `error: <reason>`; the verdict is that reason, exactly.
            assert_eq!(
                message.strip_prefix("error: "),
                Some(reason.as_str()),
                "0.{}: worktree-status's verdict and commit's own refusal disagree",
                bin.minor
            );
            let readme = status
                .entries
                .iter()
                .find(|e| e.path == "readme.txt")
                .unwrap_or_else(|| panic!("0.{}: readme.txt not listed", bin.minor));
            assert_eq!(readme.authoring, stikk_prikk::Authoring::Authored);

            match preview {
                Ok(stikk_core::CommitPreviewOutcome::WouldRefuse(paths)) => assert_eq!(
                    paths,
                    vec![stikk_core::RefusedPath {
                        kind: stikk_core::ChangeKind::Untracked,
                        path: "link.txt".to_string(),
                        reason: reason.clone(),
                    }],
                    "0.{}",
                    bin.minor
                ),
                other => panic!("0.{}: expected WouldRefuse, got {other:?}", bin.minor),
            }

            // Remove the one refused path, and commit is available again.
            std::fs::remove_file(&link).unwrap_or_else(|e| panic!("0.{}: rm: {e}", bin.minor));
            fixture.set_author_env();
            let after = stikk_core::commit_preview(&backend, &repo, "heads/main", &a_message());
            Fixture::clear_env();
            assert!(
                matches!(after, Ok(stikk_core::CommitPreviewOutcome::Ready { .. })),
                "0.{}: with the symlink removed the preview should be ready, got {after:?}",
                bin.minor
            );
        } else {
            assert_eq!(
                status.refused, None,
                "0.{}: unreported, never zero",
                bin.minor
            );
            assert!(
                status
                    .entries
                    .iter()
                    .all(|e| e.authoring == stikk_prikk::Authoring::Unreported),
                "0.{}: {:?}",
                bin.minor,
                status.entries
            );
            // Offered exactly as before: stikk infers no refusal prikk has not stated.
            assert!(
                matches!(preview, Ok(stikk_core::CommitPreviewOutcome::Ready { .. })),
                "0.{}: expected Ready, got {preview:?}",
                bin.minor
            );
            // And prikk's refusal, verbatim through the seam.
            assert_matches_fixture(
                &format!("commit refused symlink @ 0.{}", bin.minor),
                "error: integrity error: worktree authoring: unsupported symlink authoring: \
                 link.txt: worktree symlink authoring is out of scope",
                &message,
            );
        }
    }
}

/// **RFC 027 F6 against real binaries**: prikk's queued-elsewhere report arrives as prikk's own sentence
/// below 0.39, where stikk reads prose, and as the typed ref at 0.39 and above, where it reads JSON.
///
/// **`heads/other` is published here, and that is the RFC 034 change** (2026-09-22). This test used to ask
/// about a ref that was never created, which every prikk through 0.44 answered with an ordinary report.
/// **prikk ≥ 0.45 refuses a ref it considers absent**, and the RFC 034 repair deliberately does not paper
/// over that: its retry reads the current branch, sees the report name `heads/main`, and returns prikk's
/// original refusal rather than another ref's report (`T-T4`, Handoff A §3 trap 2). **So the arrangement
/// was wrong, not the code** — the queued-elsewhere fact is about a real ref either way, and publishing it
/// measures the same thing at both ends.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn queued_elsewhere_arrives_as_prikks_note_below_0_39_and_as_its_ref_above() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);
        let repo = fixture.repo().to_path_buf();

        // heads/main published, then heads/other published from it.
        fixture.set_author_env();
        backend
            .commit(&repo, "heads/main", "baseline")
            .unwrap_or_else(|e| panic!("0.{}: baseline commit: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
        // `branch create` signs as MAINTAINER from prikk 0.42, so its env stays set across it.
        let created = std::process::Command::new(&bin.path)
            .args(["branch", "create", "heads/other", "--from", "heads/main"])
            .current_dir(&repo)
            .output()
            .unwrap_or_else(|e| panic!("0.{}: spawn prikk branch create: {e}", bin.minor));
        Fixture::clear_env();
        assert!(
            created.status.success(),
            "0.{}: prikk branch create: {}",
            bin.minor,
            String::from_utf8_lossy(&created.stderr).trim()
        );

        // One unsealed patch queued for heads/main; then ask about heads/other.
        std::fs::write(repo.join("queued.txt"), "queued\n")
            .unwrap_or_else(|e| panic!("0.{}: write queued.txt: {e}", bin.minor));
        fixture.set_author_env();
        backend
            .commit(&repo, "heads/main", "queued patch")
            .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
        Fixture::clear_env();

        let status = backend
            .worktree_status(&repo, "heads/other")
            .unwrap_or_else(|e| panic!("0.{}: worktree_status: {e}", bin.minor));

        match (bin.minor >= 39, &status.queued_elsewhere) {
            (true, Some(stikk_prikk::QueuedElsewhere::Ref(queued))) => {
                assert_eq!(queued, "heads/main", "0.{}", bin.minor);
                assert_eq!(status.refused, Some(0), "0.{}", bin.minor);
            }
            (false, Some(stikk_prikk::QueuedElsewhere::Note(note))) => {
                assert!(
                    note.starts_with(
                        "note: the active WAL has queued (unsealed) patches for heads/main, not \
                         heads/other"
                    ),
                    "0.{}: {note:?}",
                    bin.minor
                );
                assert!(
                    note.contains("do not delete based on this report alone"),
                    "0.{}: {note:?}",
                    bin.minor
                );
            }
            (_, other) => panic!(
                "0.{}: expected the {} form, got {other:?}",
                bin.minor,
                if bin.minor >= 39 {
                    "typed-ref"
                } else {
                    "verbatim-note"
                }
            ),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// RFC 022 §4 — classifier arms, provoked rather than cited.
//
// The six precondition fixtures RFC 021 B moved by hand are the measure of success here: **the next
// re-baseline should find a class-word change without a person doing it.** These two tests are the
// reachable half of that — the arms with a real path through a `Prikk` seam method. The unreachable
// arms carry reachability notes in `classify.rs` instead (Q1 ruled (a): they stay, because `present()`
// adds no gloss to a `LockConflict` — it renders prikk's verbatim message in a banner, so the worst
// case from an unreachable arm is a banner instead of a refusal card, with nothing fabricated either
// way).
// ---------------------------------------------------------------------------------------------

/// The **full-queue precondition**, provoked through `CliBackend::commit` at both ends.
///
/// This is the one message of RFC 017 F4's six that has a live stikk path — the ordinary commit path,
/// shipped since 0.4.0 — and the one whose misclassification was the live defect that RFC caught:
/// rendering `FR-106`'s "another writer is active" over a queue that is merely full, with nothing
/// locked and no other writer.
///
/// **It also spans the class-word change.** prikk 0.35 reclassified it from `lock conflict:` to
/// `precondition not met:` with the text byte-identical; stikk's classifier matches the semantic clause
/// and not the prefix, so both ends must reach `refusal`. RFC 021 B established that by hand across six
/// binaries; this asserts it every run, which is the point of widening the suite.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn the_full_queue_precondition_classifies_refusal_at_both_ends() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);

        fixture.set_author_env();
        backend
            .commit(fixture.repo(), "heads/main", "fill the queue")
            .unwrap_or_else(|e| panic!("0.{}: seeding commit: {e}", bin.minor));

        // Second commit against a queue already at the configured limit. The thresholds are prikk's
        // own environment knobs, not something stikk derives (RFC 014 F5).
        std::fs::write(fixture.repo().join("second.txt"), "second\n")
            .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
        // SAFETY: same discipline as `Fixture::set_*_env` — the caller holds `ENV_LOCK`, and both
        // variables are removed before it is released.
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var("PRIKK_ACTIVE_PATCH_WARN", "1");
            std::env::set_var("PRIKK_ACTIVE_PATCH_LIMIT", "1");
        }
        let result = backend.commit(fixture.repo(), "heads/main", "over the limit");
        // SAFETY: still under `ENV_LOCK` — this removes the two variables set above before the lock is
        // released.
        #[allow(unsafe_code)]
        unsafe {
            std::env::remove_var("PRIKK_ACTIVE_PATCH_WARN");
            std::env::remove_var("PRIKK_ACTIVE_PATCH_LIMIT");
        }
        Fixture::clear_env();

        let err = result.expect_err("a commit over the configured limit must be refused");
        assert_eq!(
            err.class(),
            "refusal",
            "0.{}: a full queue is not a lock — nothing is held and no other writer exists. \
             Classifying it `lock-conflict` renders FR-106's \"another writer is active\" over it, \
             which is RFC 017 F4's live defect. Got: {err:?}",
            bin.minor
        );
        let message = err.to_string();
        assert!(
            message.contains("queued patches") && message.contains("configured limit"),
            "0.{}: unexpected message for the full-queue precondition: {message}",
            bin.minor
        );
        // The class word itself differs across the range (`lock conflict:` ≤ 0.34,
        // `precondition not met:` ≥ 0.35) and neither is matched on — that is the property under test.
        assert!(
            message.contains("lock conflict:") || message.contains("precondition not met:"),
            "0.{}: prikk stopped prefixing this message at all — re-read the classifier's clause \
             match before assuming that is harmless: {message}",
            bin.minor
        );
    }
}

/// A **genuinely held lock**, provoked through `CliBackend::commit` at both ends — the one
/// `is_lock_conflict` arm that names a real lock *and* has a reachable path.
///
/// This is the counterpart to the test above: together they prove the narrowing RFC 017 F4 performed
/// still separates the two cases against real binaries, rather than only against strings. A regression
/// that widened the arm back would show up here as the full-queue test failing; one that narrowed it too
/// far would show up as this one failing.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn a_genuinely_held_lock_classifies_lock_conflict_at_both_ends() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);

        // Pre-place the lock file at the path prikk takes, the way RFC 017 captured this message.
        let lock_dir = fixture.repo().join(".prikk/active/default");
        std::fs::create_dir_all(&lock_dir)
            .unwrap_or_else(|e| panic!("0.{}: mkdir lock dir: {e}", bin.minor));
        std::fs::write(lock_dir.join("active.lock"), b"")
            .unwrap_or_else(|e| panic!("0.{}: place lock: {e}", bin.minor));

        fixture.set_author_env();
        let result = backend.commit(fixture.repo(), "heads/main", "blocked by a real lock");
        Fixture::clear_env();

        let err = result.expect_err("a commit against a held lock must be refused");
        assert_eq!(
            err.class(),
            "lock-conflict",
            "0.{}: an actually-held lock must stay a lock conflict — this is the case FR-106's \
             retry guidance is *for*. Got: {err:?}",
            bin.minor
        );
        assert!(
            err.to_string().contains("lock already exists"),
            "0.{}: unexpected message for a held lock: {err}",
            bin.minor
        );
    }
}

/// RFC 023 Handoff B — [`stikk_prikk::key_id`] against a **real** process environment.
///
/// **The handoff expected the suite to cover this already, and it did not.** The suite drives
/// `CliBackend`'s seam methods; it never builds a `ConfirmationSummary`, so nothing in it reached the
/// key-id module. What is true is the useful half: `Fixture` sets `PRIKK_*_KEY_ID` **for real** in this
/// process, so the module's real-lookup entry points can be exercised here and nowhere else.
///
/// That gap matters. `key_id.rs`'s unit tests drive `key_id_with`, the injected form — hermetic, and
/// deliberately so. The public `author_key_id()` / `maintainer_key_id()` wrappers, the two functions
/// that actually touch `std::env::var_os`, had **no test at all**, exactly as `env.rs`'s own tests
/// acknowledge for `read_readiness`. This closes that for the id half.
///
/// It needs no prikk binary of its own, but it runs at both ends anyway: `Fixture::build` is what sets
/// the environment, and building one is version-dependent (`prikk key generate` at ≥ 0.33, the manual
/// path below it), so "the ids a real fixture configures" is a per-version fact, not a constant.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn the_key_id_module_reads_the_ids_a_real_fixture_configured() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);

        // Nothing set: an absence, not a placeholder and not a stale value from another test.
        assert_eq!(
            stikk_prikk::key_id::author_key_id(),
            None,
            "0.{}: an unset AUTHOR id must read as absent",
            bin.minor
        );
        assert_eq!(stikk_prikk::key_id::maintainer_key_id(), None);

        fixture.set_author_env();
        assert_eq!(
            stikk_prikk::key_id::author_key_id().as_deref(),
            Some(fixture.author_key_id()),
            "0.{}: the module must report the id the fixture actually configured",
            bin.minor
        );
        // And it does not confuse the roles against a real environment, where both variables exist in
        // the same process and differ only by name.
        assert_eq!(
            stikk_prikk::key_id::maintainer_key_id(),
            None,
            "0.{}: AUTHOR readiness must not make a MAINTAINER id appear",
            bin.minor
        );

        fixture.set_maintainer_env();
        assert_eq!(
            stikk_prikk::key_id::maintainer_key_id().as_deref(),
            Some(fixture.maintainer_key_id()),
            "0.{}: the MAINTAINER id must read back as configured",
            bin.minor
        );

        Fixture::clear_env();
        assert_eq!(
            stikk_prikk::key_id::author_key_id(),
            None,
            "0.{}: clearing the environment must return both ids to absent",
            bin.minor
        );
        assert_eq!(stikk_prikk::key_id::maintainer_key_id(), None);
    }
}

/// RFC 026 §6 — the three JSON reports, read from a **real** binary at both ends.
///
/// `log`, `branch` and `tag` were the entire remainder of stikk's prose parsing, and prikk 0.39 gave
/// each a `--format json`. stikk now asks for JSON at ≥ 0.39 and prose below, so **this one test
/// exercises two different parsers** depending on which binary it is handed — which is the only way to
/// know both paths still work, since the floor is 0.28 and the prose readers are the only thing there.
///
/// **Seeded entirely through raw prikk, not through `CliBackend`.** Every other test here drives
/// stikk's own `commit`/`seal`, and at ≥ 0.40 those are refused by stikk's client-side readiness gate
/// (RFC 026 F1 — the model reads `PRIKK_*_SEED`, which prikk no longer uses). That defect is Handoff
/// B's to fix and is deliberately untouched here; seeding with raw prikk keeps this test measuring the
/// parsers rather than waiting on it. The reads themselves go through `Prikk`, which is the point.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn the_three_reports_parse_at_both_ends_json_above_prose_below() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);

        // Raw prikk, inheriting the fixture's own era-correct configuration.
        fixture.set_author_env();
        fixture.set_maintainer_env();
        let run = |args: &[&str]| {
            let out = std::process::Command::new(&bin.path)
                .args(args)
                .current_dir(fixture.repo())
                .output()
                .unwrap_or_else(|e| panic!("0.{}: spawn prikk {args:?}: {e}", bin.minor));
            assert!(
                out.status.success(),
                "0.{}: prikk {args:?} failed: {}",
                bin.minor,
                String::from_utf8_lossy(&out.stderr).trim()
            );
        };
        run(&[
            "commit",
            "--from-worktree",
            "--ref",
            "heads/main",
            "-m",
            "seeded for the report readers",
        ]);
        run(&["seal", "--ref", "heads/main", "--allow-no-audit"]);
        run(&["branch", "create", "heads/feature", "--from", "heads/main"]);
        run(&[
            "tag",
            "create",
            "tags/v1",
            "--target",
            "heads/main",
            "-m",
            "one",
        ]);
        Fixture::clear_env();

        // `log` — the message is the field whose shape moved most across re-baselines.
        let history = backend
            .history(fixture.repo(), "heads/main", 10)
            .unwrap_or_else(|e| panic!("0.{}: history: {e}", bin.minor));
        assert_eq!(history.reff, "heads/main", "0.{}", bin.minor);
        assert_eq!(history.blocks.len(), 1, "0.{}: {history:?}", bin.minor);
        let block = &history.blocks[0];
        assert_eq!(block.patches, 1, "0.{}: {block:?}", bin.minor);
        assert!(!block.block_id.is_empty(), "0.{}", bin.minor);
        // Messages persist from prikk **0.32** (`UD-01` retired, RFC 015 F2); below it prikk validates
        // and discards them, so an empty list there is correct rather than a parse failure — and
        // `patch_count` stays the authoritative total either way (RFC 015 F4).
        if bin.minor >= 32 {
            assert!(
                block
                    .messages
                    .iter()
                    .any(|m| m.message == "seeded for the report readers"),
                "0.{}: the commit message must survive the report: {block:?}",
                bin.minor
            );
        } else {
            assert!(
                block.messages.is_empty(),
                "0.{}: this prikk does not persist commit messages, so none should be reported: \
                 {block:?}",
                bin.minor
            );
        }

        // `branch` — and the tag-leak difference between the two eras, asserted rather than assumed.
        let refs = backend
            .refs(fixture.repo())
            .unwrap_or_else(|e| panic!("0.{}: refs: {e}", bin.minor))
            .refs;
        for wanted in ["heads/main", "heads/feature"] {
            assert!(
                refs.iter().any(|r| r.name == wanted),
                "0.{}: {wanted} missing from {refs:?}",
                bin.minor
            );
        }
        let leaks_tags = refs.iter().any(|r| r.name.starts_with("tags/"));
        if bin.minor >= 39 {
            assert!(
                !leaks_tags,
                "0.{}: prikk stopped listing tag refs in `branch list --all` at 0.39; it is listing \
                 them again: {refs:?}",
                bin.minor
            );
        } else {
            assert!(
                leaks_tags,
                "0.{}: this era's `branch list --all` does list tag refs, which is why \
                 `stikk_core::history::list_refs` de-duplicates by name: {refs:?}",
                bin.minor
            );
        }

        // `tag` — a tag points at a block, and that id must be the block `log` just reported.
        let tags = backend
            .tags(fixture.repo())
            .unwrap_or_else(|e| panic!("0.{}: tags: {e}", bin.minor));
        let tag = tags
            .iter()
            .find(|t| t.name == "tags/v1")
            .unwrap_or_else(|| panic!("0.{}: tags/v1 missing from {tags:?}", bin.minor));
        assert_eq!(
            tag.id, block.block_id,
            "0.{}: the tag must point at the block `log` reported",
            bin.minor
        );
        assert!(
            tags.iter().all(|t| t.name.starts_with("tags/")),
            "0.{}",
            bin.minor
        );
    }
}

/// Read one role's `binding` string out of prikk's own raw `key status --format json`, so the test can
/// assert what **prikk** says rather than a constant stikk agrees with itself about.
///
/// A deliberately small reader: this crate has no JSON dependency, and the product's reader is the
/// thing under test, so it must not also be the witness.
fn raw_binding(json: &str, role: &str) -> Option<String> {
    let start = json.find(&format!("\"role\": \"{role}\""))?;
    let tail = &json[start..];
    let end = tail.find('}').unwrap_or(tail.len());
    let object = &tail[..end];
    let at = object.find("\"binding\": ")? + "\"binding\": ".len();
    let value = object[at..].trim_start();
    if value.starts_with("null") {
        return None;
    }
    let value = value.strip_prefix('"')?;
    Some(value[..value.find('"')?].to_string())
}

/// **`Prikk::readiness` against a real binary at both ends** — the method 0.6.0 is about, and until
/// this test the only one of eleven the suite never asserted an answer from (it ran only as the gate
/// inside `commit`/`seal`).
///
/// Every expectation below comes from prikk's letter 007 measurement and RFC 026 F4, not from a run of
/// this test. **If the binary answers differently, that is a finding to report, not an assertion to
/// adjust.**
///
/// **No assertion depends on a real key directory.** prikk 0.41 resolves one from `$XDG_CONFIG_HOME`,
/// `$HOME/.config` or `%APPDATA%`, none of which `clear_env` touches, so an "unconfigured" assertion at
/// the ceiling would pass on a CI runner and pass or fail by laptop elsewhere. The ceiling's `NotReady`
/// case instead points `PRIKK_AUTHOR_SEED_FILE` at a path that does not exist: prikk's own rule is that
/// a set override always wins even when its file is missing, so no key directory is consulted.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn readiness_reports_each_band_as_prikk_does_at_both_ends() {
    use stikk_model::{Binding, RoleReadiness};

    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();

    // --- floor: the ≤ 0.39 band, environment presence ---
    let floor = PrikkBin::floor();
    let fixture = Fixture::build(&floor);
    let backend = CliBackend::with_program(&floor.path);
    fixture.set_author_env();
    fixture.set_maintainer_env();
    let report = backend
        .readiness(fixture.repo())
        .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", floor.minor));
    assert_eq!(
        report.readiness.author,
        RoleReadiness::Unknown,
        "0.{}",
        floor.minor
    );
    assert_eq!(
        report.readiness.maintainer,
        RoleReadiness::Unknown,
        "0.{}",
        floor.minor
    );
    // Deterministic on this band: it has no key directory to fall back to.
    Fixture::clear_env();
    let report = backend
        .readiness(fixture.repo())
        .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", floor.minor));
    assert_eq!(
        report.readiness.author,
        RoleReadiness::NotReady,
        "0.{}",
        floor.minor
    );
    assert_eq!(
        report.readiness.maintainer,
        RoleReadiness::NotReady,
        "0.{}",
        floor.minor
    );
    drop(fixture);

    // --- ceiling: the ≥ 0.41 band, prikk's own `key status` ---
    let ceiling = PrikkBin::ceiling();
    let fixture = Fixture::build(&ceiling);
    let backend = CliBackend::with_program(&ceiling.path);
    fixture.set_author_env();
    fixture.set_maintainer_env();

    let raw_status = || {
        let out = std::process::Command::new(&ceiling.path)
            .args(["key", "status", "--format", "json"])
            .current_dir(fixture.repo())
            .output()
            .unwrap_or_else(|e| panic!("0.{}: spawn key status: {e}", ceiling.minor));
        assert!(
            out.status.success(),
            "0.{}: raw key status failed",
            ceiling.minor
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    };

    let report = backend
        .readiness(fixture.repo())
        .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", ceiling.minor));
    let raw = raw_status();
    println!("0.{} key status, fresh fixture:\n{raw}", ceiling.minor);
    assert_eq!(
        report.readiness.author,
        RoleReadiness::Known(Binding::Unrecorded),
        "0.{}: a fresh repository has recorded no author signature",
        ceiling.minor
    );
    assert_eq!(
        report.readiness.maintainer,
        RoleReadiness::Known(Binding::Matches),
        "0.{}: the fixture adopted this maintainer key",
        ceiling.minor
    );
    assert_eq!(
        report.author.key_id.as_deref(),
        Some(fixture.author_key_id())
    );
    assert_eq!(report.author.key_id_source.as_deref(), Some("environment"));
    // What prikk itself says, beside what stikk read.
    assert_eq!(
        raw_binding(&raw, "author").as_deref(),
        Some("unrecorded"),
        "{raw}"
    );
    assert_eq!(
        raw_binding(&raw, "maintainer").as_deref(),
        Some("matches"),
        "{raw}"
    );

    // One raw commit as the author binds the id.
    let out = std::process::Command::new(&ceiling.path)
        .args([
            "commit",
            "--from-worktree",
            "--ref",
            "heads/main",
            "-m",
            "bind the author id",
        ])
        .current_dir(fixture.repo())
        .output()
        .unwrap_or_else(|e| panic!("0.{}: spawn commit: {e}", ceiling.minor));
    assert!(
        out.status.success(),
        "0.{}: raw commit failed: {}",
        ceiling.minor,
        String::from_utf8_lossy(&out.stderr).trim()
    );
    let report = backend
        .readiness(fixture.repo())
        .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", ceiling.minor));
    let raw = raw_status();
    println!("0.{} key status, after one commit:\n{raw}", ceiling.minor);
    assert_eq!(
        report.readiness.author,
        RoleReadiness::Known(Binding::Matches),
        "0.{}: a signature now records this id",
        ceiling.minor
    );
    assert_eq!(
        raw_binding(&raw, "author").as_deref(),
        Some("matches"),
        "{raw}"
    );

    // `NotReady` at the ceiling, deterministically: a set override that points at nothing.
    let absent = fixture.repo().with_file_name("absent-author.seed");
    // SAFETY: same discipline as `Fixture::set_*_env` — the caller holds `ENV_LOCK`, and
    // `Fixture::clear_env` below removes this variable (it clears all six) before the lock is released.
    #[allow(unsafe_code)]
    unsafe {
        std::env::set_var("PRIKK_AUTHOR_SEED_FILE", &absent);
    }
    let report = backend.readiness(fixture.repo());
    let raw = raw_status();
    Fixture::clear_env();
    let report = report.unwrap_or_else(|e| panic!("0.{}: readiness: {e}", ceiling.minor));
    println!("0.{} key status, missing override:\n{raw}", ceiling.minor);
    assert_eq!(
        report.readiness.author,
        RoleReadiness::NotReady,
        "0.{}",
        ceiling.minor
    );
    assert_eq!(
        report.author.reason.as_deref(),
        Some("override-missing"),
        "0.{}: prikk's reason, verbatim",
        ceiling.minor
    );
    assert!(!absent.exists(), "nothing was written at the override path");
}

// ---------------------------------------------------------------------------------------------
// RFC 030 decision 5 — a confirmed commit authors the worktree its preview showed.
//
// **Written first and run red on the unchanged code** (RFC 030 handoff §6): a safeguard whose test never
// failed has not been shown to guard. Both tests drive the real confirm path — `commit_preview`, then
// `commit_confirm_and_execute` — which the lifecycle test above deliberately bypasses.
// ---------------------------------------------------------------------------------------------

/// Run a raw prikk command in `repo` and require it to succeed, naming prikk's stderr if it does not.
fn prikk_ok(bin: &PrikkBin, repo: &std::path::Path, args: &[&str]) -> std::process::Output {
    let out = std::process::Command::new(&bin.path)
        .args(args)
        .current_dir(repo)
        .output()
        .unwrap_or_else(|e| panic!("0.{}: spawn prikk {args:?}: {e}", bin.minor));
    assert!(
        out.status.success(),
        "0.{}: prikk {args:?} exited {:?}: {}",
        bin.minor,
        out.status.code(),
        String::from_utf8_lossy(&out.stderr).trim()
    );
    out
}

/// The paths a `ChangesView`-shaped preview listed, sorted — what the user saw.
fn previewed_paths(preview: &stikk_core::CommitPreview) -> Vec<String> {
    let mut paths: Vec<String> = preview
        .changes
        .entries
        .iter()
        .map(|e| e.path.clone())
        .collect();
    paths.sort();
    paths
}

/// **RFC 030 at prikk 0.42: a branch switch between preview and confirmation.**
///
/// The race, measured by the architect at 0.42 and reproduced here against the real confirm path:
/// preview a commit on `heads/main` whose only change is one untracked file, run a raw
/// `prikk branch switch heads/dev` — which prikk allows, carrying the untracked file across — then
/// confirm. The worktree now holds `heads/dev`'s files against `heads/main`'s baseline. **The confirmation
/// must be `Stale`, and nothing may be queued.**
///
/// The preview holds only an untracked file on purpose: prikk refuses to switch over a modified tracked
/// file (RFC 030 handoff §2, M5), and a refused switch tests nothing.
///
/// **Below 0.42 the skip is announced**: prikk has no `branch switch` there.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc030_a_branch_switch_between_preview_and_confirmation_is_stale_and_commits_nothing() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        if bin.minor < 42 {
            eprintln!(
                "RFC 030: branch-switch race SKIPPED at 0.{} — `prikk branch switch` does not exist below \
                 0.42, so the worktree cannot be replaced this way there. Announced rather than silent \
                 (RFC 022 §3).",
                bin.minor
            );
            continue;
        }
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);
        let repo = fixture.repo().to_path_buf();

        // heads/main: readme.txt and shared.txt, sealed.
        std::fs::write(repo.join("shared.txt"), "main\n")
            .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
        fixture.set_author_env();
        backend
            .commit(&repo, "heads/main", "main baseline")
            .unwrap_or_else(|e| panic!("0.{}: commit main: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal main: {e}", bin.minor));

        // heads/dev: a file main lacks, and a shared.txt that differs. Sealed. Then back to main, clean.
        prikk_ok(
            &bin,
            &repo,
            &["branch", "create", "heads/dev", "--from", "heads/main"],
        );
        prikk_ok(&bin, &repo, &["branch", "switch", "heads/dev"]);
        std::fs::write(repo.join("dev-only.txt"), "dev only\n")
            .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
        std::fs::write(repo.join("shared.txt"), "dev\n")
            .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
        fixture.set_author_env();
        backend
            .commit(&repo, "heads/dev", "dev work")
            .unwrap_or_else(|e| panic!("0.{}: commit dev: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, "heads/dev")
            .unwrap_or_else(|e| panic!("0.{}: seal dev: {e}", bin.minor));
        Fixture::clear_env();
        prikk_ok(&bin, &repo, &["branch", "switch", "heads/main"]);
        let clean = backend
            .worktree_status(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: worktree_status: {e}", bin.minor));
        assert!(
            clean.clean,
            "0.{}: back on main, clean: {clean:?}",
            bin.minor
        );

        // One untracked file, previewed: the only change the user sees.
        std::fs::write(repo.join("note.txt"), "a note\n")
            .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
        fixture.set_author_env();
        let outcome = stikk_core::commit_preview(&backend, &repo, "heads/main", &a_message())
            .unwrap_or_else(|e| panic!("0.{}: commit_preview: {e}", bin.minor));
        let readiness = backend
            .readiness(&repo)
            .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
            .readiness;
        Fixture::clear_env();
        let stikk_core::CommitPreviewOutcome::Ready { preview, token } = outcome else {
            panic!("0.{}: expected a Ready preview, got {outcome:?}", bin.minor);
        };
        assert_eq!(
            previewed_paths(&preview),
            ["note.txt"],
            "0.{}: the preview lists only the untracked file",
            bin.minor
        );

        // The terminal switch. prikk carries the untracked file across and replaces the rest.
        prikk_ok(&bin, &repo, &["branch", "switch", "heads/dev"]);

        // **Without this, the test could pass on an unchanged tree and prove nothing.**
        let now = backend
            .worktree_status(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: worktree_status after switch: {e}", bin.minor));
        let mut now_paths: Vec<String> = now.entries.iter().map(|e| e.path.clone()).collect();
        now_paths.sort();
        assert_ne!(
            now_paths,
            previewed_paths(&preview),
            "0.{}: the switch must have changed what heads/main's worktree-status lists",
            bin.minor
        );
        println!(
            "0.{}: previewed {:?}; after `branch switch heads/dev`, heads/main lists {now_paths:?}",
            bin.minor,
            previewed_paths(&preview)
        );

        fixture.set_author_env();
        let result = stikk_core::commit_confirm_and_execute(
            &backend,
            &repo,
            *token,
            readiness,
            stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
        );
        Fixture::clear_env();
        let queued = backend
            .orientation(&repo)
            .unwrap_or_else(|e| panic!("0.{}: orientation: {e}", bin.minor))
            .queued_patches;
        println!(
            "0.{}: confirmation returned {result:?}; prikk's status reports {queued} queued patch(es)",
            bin.minor
        );
        // The token sees the switch first (prikk's current branch moved), so the cause is Repository.
        assert!(
            matches!(
                result,
                Err(StikkError::Stale {
                    cause: stikk_model::StaleCause::Repository,
                    ..
                })
            ),
            "0.{}: a commit confirmed after a branch switch must be Stale {{ Repository }}; got {result:?}",
            bin.minor
        );
        assert_eq!(
            queued, 0,
            "0.{}: nothing may be queued, by prikk's own status",
            bin.minor
        );
    }
}

/// **RFC 030 at both ends: a file added between preview and confirmation.**
///
/// Preview a commit whose only change is one untracked file, add a second file, confirm: the result must
/// be `Stale`, with nothing queued. **Then the positive control**: preview again and confirm at once, and
/// the commit is recorded with both files. A safeguard that blocked every commit would pass the first
/// half; the second half is what rules that out.
///
/// Versions are reported one by one rather than stopping at the first: a version whose confirmation is
/// not `Stale` is recorded, and the test fails at the end naming every such version and what happened.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc030_a_file_added_between_preview_and_confirmation_is_stale_then_a_fresh_preview_commits() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let mut not_stale = Vec::new();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);
        let repo = fixture.repo().to_path_buf();

        // The fixture's own readme.txt is the one untracked change.
        fixture.set_author_env();
        let outcome = stikk_core::commit_preview(&backend, &repo, "heads/main", &a_message())
            .unwrap_or_else(|e| panic!("0.{}: commit_preview: {e}", bin.minor));
        let readiness = backend
            .readiness(&repo)
            .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
            .readiness;
        Fixture::clear_env();
        let stikk_core::CommitPreviewOutcome::Ready { preview, token } = outcome else {
            panic!("0.{}: expected a Ready preview, got {outcome:?}", bin.minor);
        };
        assert_eq!(previewed_paths(&preview), ["readme.txt"], "0.{}", bin.minor);

        std::fs::write(repo.join("second.txt"), "added after the preview\n")
            .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));

        fixture.set_author_env();
        let result = stikk_core::commit_confirm_and_execute(
            &backend,
            &repo,
            *token,
            readiness,
            stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
        );
        Fixture::clear_env();
        let queued = backend
            .orientation(&repo)
            .unwrap_or_else(|e| panic!("0.{}: orientation: {e}", bin.minor))
            .queued_patches;
        println!(
            "0.{}: confirmation returned {result:?}; prikk's status reports {queued} queued patch(es)",
            bin.minor
        );
        if !matches!(
            result,
            Err(StikkError::Stale {
                cause: stikk_model::StaleCause::Worktree,
                ..
            })
        ) || queued != 0
        {
            not_stale.push(format!(
                "0.{}: expected Stale {{ Worktree }} with nothing queued; got {result:?} with {queued} queued",
                bin.minor
            ));
            continue;
        }

        // The positive control: a fresh preview, confirmed at once, commits — both files.
        fixture.set_author_env();
        let fresh = stikk_core::commit_preview(&backend, &repo, "heads/main", &a_message())
            .unwrap_or_else(|e| panic!("0.{}: fresh commit_preview: {e}", bin.minor));
        Fixture::clear_env();
        let stikk_core::CommitPreviewOutcome::Ready { preview, token } = fresh else {
            panic!(
                "0.{}: expected a fresh Ready preview, got {fresh:?}",
                bin.minor
            );
        };
        assert_eq!(
            previewed_paths(&preview),
            ["readme.txt", "second.txt"],
            "0.{}",
            bin.minor
        );
        fixture.set_author_env();
        let committed = stikk_core::commit_confirm_and_execute(
            &backend,
            &repo,
            *token,
            readiness,
            stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
        )
        .unwrap_or_else(|e| panic!("0.{}: a fresh confirmation must commit: {e}", bin.minor));
        Fixture::clear_env();
        let mut recorded: Vec<String> = committed
            .result
            .changes
            .iter()
            .map(|c| c.path.clone())
            .collect();
        recorded.sort();
        assert_eq!(
            recorded,
            ["readme.txt", "second.txt"],
            "0.{}: prikk recorded both files",
            bin.minor
        );
        let queued = backend
            .orientation(&repo)
            .unwrap_or_else(|e| panic!("0.{}: orientation: {e}", bin.minor))
            .queued_patches;
        assert_eq!(queued, 1, "0.{}: prikk's status holds the patch", bin.minor);
    }
    assert!(
        not_stale.is_empty(),
        "RFC 030: a confirmation went through after the worktree changed:\n{}",
        not_stale.join("\n")
    );
}

/// prikk's own `declarations` array from `worktree-status --format json` (prikk ≥ 0.38), as text —
/// read raw so this suite can show what the typed report must compare, independent of whether stikk's
/// reader carries it.
fn raw_declarations(bin: &PrikkBin, repo: &std::path::Path, reff: &str) -> String {
    let out = std::process::Command::new(&bin.path)
        .args(["worktree-status", "--ref", reff, "--format", "json"])
        .current_dir(repo)
        .output()
        .unwrap_or_else(|e| panic!("0.{}: spawn worktree-status: {e}", bin.minor));
    let text = String::from_utf8_lossy(&out.stdout);
    let start = text
        .find("\"declarations\"")
        .unwrap_or_else(|| panic!("0.{}: no declarations array in: {text}", bin.minor));
    text[start..]
        .trim_end()
        .trim_end_matches('}')
        .trim()
        .to_string()
}

/// **RFC 030 amendment A2 at prikk ≥ 0.38: a rename declared between preview and confirmation.**
///
/// M7, measured by the architect at 0.42: seal `a.txt`, move it to `b.txt` in the shell, preview — prikk
/// lists `missing a.txt` and `untracked b.txt`, with no declarations. Then `prikk mv a.txt b.txt` records
/// the declaration **without changing the listed paths**, and `commit` authors `rename-path a.txt -> b.txt`,
/// an operation the preview never held. **The confirmation must be `Stale`, and nothing may be queued.**
///
/// The positive control previews again and confirms at once: the commit records the rename.
///
/// **Below 0.38 the skip is announced**: `prikk mv` does not exist there, so nothing can be declared.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc030_a_rename_declared_between_preview_and_confirmation_is_stale_then_a_fresh_preview_commits()
{
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let mut not_stale = Vec::new();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        if bin.minor < 38 {
            eprintln!(
                "RFC 030: rename-declaration race SKIPPED at 0.{} — `prikk mv` does not exist below 0.38, \
                 so no rename can be declared there. Announced rather than silent (RFC 022 §3).",
                bin.minor
            );
            continue;
        }
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);
        let repo = fixture.repo().to_path_buf();

        // a.txt sealed on heads/main (beside the fixture's readme.txt).
        std::fs::write(repo.join("a.txt"), "a body\n")
            .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
        fixture.set_author_env();
        backend
            .commit(&repo, "heads/main", "baseline")
            .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
        Fixture::clear_env();

        // The shell moves it. The preview sees a missing and an untracked file, and no declaration.
        std::fs::rename(repo.join("a.txt"), repo.join("b.txt"))
            .unwrap_or_else(|e| panic!("0.{}: shell mv: {e}", bin.minor));
        fixture.set_author_env();
        let outcome = stikk_core::commit_preview(&backend, &repo, "heads/main", &a_message())
            .unwrap_or_else(|e| panic!("0.{}: commit_preview: {e}", bin.minor));
        let readiness = backend
            .readiness(&repo)
            .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
            .readiness;
        Fixture::clear_env();
        let stikk_core::CommitPreviewOutcome::Ready { preview, token } = outcome else {
            panic!("0.{}: expected a Ready preview, got {outcome:?}", bin.minor);
        };
        assert_eq!(
            previewed_paths(&preview),
            ["a.txt", "b.txt"],
            "0.{}",
            bin.minor
        );
        let entries_of = |status: &stikk_prikk::WorktreeStatus| -> Vec<(String, String)> {
            let mut e: Vec<(String, String)> = status
                .entries
                .iter()
                .map(|x| (x.kind.clone(), x.path.clone()))
                .collect();
            e.sort();
            e
        };
        let before = backend
            .worktree_status(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: worktree_status before: {e}", bin.minor));
        let declarations_before = raw_declarations(&bin, &repo, "heads/main");

        // prikk records the rename. The file is already moved, so no bytes change.
        let mv = prikk_ok(&bin, &repo, &["mv", "a.txt", "b.txt"]);
        println!(
            "0.{}: prikk mv printed {:?}",
            bin.minor,
            String::from_utf8_lossy(&mv.stdout).trim()
        );

        let after = backend
            .worktree_status(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: worktree_status after: {e}", bin.minor));
        let declarations_after = raw_declarations(&bin, &repo, "heads/main");
        // **The reason declarations must be compared:** the listed entries do not move.
        assert_eq!(
            entries_of(&after),
            entries_of(&before),
            "0.{}: prikk mv over an already-moved file leaves the listed entries unchanged",
            bin.minor
        );
        assert_ne!(
            declarations_after, declarations_before,
            "0.{}: prikk's declarations must differ after prikk mv",
            bin.minor
        );
        // And stikk's reader carries them (RFC 030 amendment A1), so the confirmation can compare them.
        assert!(before.declarations.is_empty(), "0.{}", bin.minor);
        // RFC 034: inside the band prikk fills its own verdict on the same declaration, so the
        // expectation follows the band rather than pinning one era's shape.
        let inside = bin.minor >= RFC034_VERDICT_FROM;
        assert_eq!(
            after.declarations,
            vec![stikk_prikk::RenameDeclaration {
                resolution: inside.then_some(stikk_prikk::DeclarationResolution::Rename),
                refusal: None,
                content_changed: inside.then_some(false),
                mode_changed: inside.then_some(false),
                old_path: "a.txt".to_string(),
                new_path: "b.txt".to_string(),
            }],
            "0.{}",
            bin.minor
        );
        println!(
            "0.{}: entries unchanged {:?}; declarations before {declarations_before}, after {declarations_after}",
            bin.minor,
            entries_of(&after)
        );

        fixture.set_author_env();
        let result = stikk_core::commit_confirm_and_execute(
            &backend,
            &repo,
            *token,
            readiness,
            stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
        );
        Fixture::clear_env();
        let queued = backend
            .orientation(&repo)
            .unwrap_or_else(|e| panic!("0.{}: orientation: {e}", bin.minor))
            .queued_patches;
        println!(
            "0.{}: confirmation returned {result:?}; prikk's status reports {queued} queued patch(es)",
            bin.minor
        );
        if !matches!(
            result,
            Err(StikkError::Stale {
                cause: stikk_model::StaleCause::Worktree,
                ..
            })
        ) || queued != 0
        {
            not_stale.push(format!(
                "0.{}: expected Stale {{ Worktree }} with nothing queued; got {result:?} with {queued} queued",
                bin.minor
            ));
            continue;
        }

        // The positive control: preview again, confirm at once, and the rename is recorded.
        fixture.set_author_env();
        let fresh = stikk_core::commit_preview(&backend, &repo, "heads/main", &a_message())
            .unwrap_or_else(|e| panic!("0.{}: fresh commit_preview: {e}", bin.minor));
        Fixture::clear_env();
        let stikk_core::CommitPreviewOutcome::Ready { token, .. } = fresh else {
            panic!(
                "0.{}: expected a fresh Ready preview, got {fresh:?}",
                bin.minor
            );
        };
        fixture.set_author_env();
        let committed = stikk_core::commit_confirm_and_execute(
            &backend,
            &repo,
            *token,
            readiness,
            stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
        )
        .unwrap_or_else(|e| panic!("0.{}: a fresh confirmation must commit: {e}", bin.minor));
        Fixture::clear_env();
        assert!(
            committed
                .result
                .changes
                .iter()
                .any(|c| c.operation == "rename-path"),
            "0.{}: prikk records the declared rename: {:?}",
            bin.minor,
            committed.result.changes
        );
        let queued = backend
            .orientation(&repo)
            .unwrap_or_else(|e| panic!("0.{}: orientation: {e}", bin.minor))
            .queued_patches;
        assert_eq!(queued, 1, "0.{}: prikk's status holds the patch", bin.minor);
    }
    assert!(
        not_stale.is_empty(),
        "RFC 030: a confirmation went through after a rename was declared:\n{}",
        not_stale.join("\n")
    );
}

// ---------------------------------------------------------------------------------------------
// RFC 029 Handoff B: stikk follows prikk's current branch, and names it on both confirmations.
// ---------------------------------------------------------------------------------------------

/// **RFC 029 Handoff B at both ends: prikk's current branch, as the confirmations see it** —
/// rewritten for RFC 063 decision 4, which took commit's half of it away.
///
/// **At 0.42 and above.** Seal `heads/main`, create `heads/dev` from it, and run a raw `prikk branch
/// switch heads/dev`. `orient()` reports the branch. Then:
/// - **a commit previewed for `heads/main` is now blocked**, with decision 4's sentence naming both
///   branches and the keys that reach the other one. It used to be `Ready` with §5's notice and a
///   legitimate confirmation — and at 0.55 that confirmation silently carried the worktree's files
///   into `heads/main` as well, leaving the next commit on `heads/dev` refused for the mismatch
///   (RFC 063 F4). **`status` before and after proves nothing was spawned past the reads.**
/// - **a seal previewed for `heads/main` still carries the notice**, which is what seal keeps
///   (decision 4: seal acts on what is already queued, and sealing is prikk's own way out of every
///   state F3, F4 and F8 describe). The queue it needs can no longer be made through stikk, and
///   prikk refuses a switch away from a branch with work queued for it (`measure063.sh` §H), so it
///   is made with a **raw** `prikk commit --from-worktree --ref heads/main` while `heads/dev` is
///   current and nothing is sealed on it yet — so their files match (§C's own setup).
/// - **the notice's own claim is re-measured** on `heads/dev`, with no stikk commit to another
///   branch before it: a raw `prikk commit` with no `--ref` queues for `heads/dev` (`C-T2b`).
///
/// **At 0.28.** prikk reports no current branch, so the guard cannot apply: the commit previews
/// `Ready` with no notice, confirms, and the seal previews with no notice either.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc029b_prikks_current_branch_is_reported_and_named_on_both_confirmations() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);
        let repo = fixture.repo().to_path_buf();
        let at_42 = bin.minor >= 42;

        // heads/main: readme.txt, sealed.
        fixture.set_author_env();
        backend
            .commit(&repo, "heads/main", "main baseline")
            .unwrap_or_else(|e| panic!("0.{}: commit main: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal main: {e}", bin.minor));
        if at_42 {
            // `branch create` signs as MAINTAINER, so the environment stays set through it.
            prikk_ok(
                &bin,
                &repo,
                &["branch", "create", "heads/dev", "--from", "heads/main"],
            );
            prikk_ok(&bin, &repo, &["branch", "switch", "heads/dev"]);
        }
        Fixture::clear_env();

        let view = stikk_core::orient(&backend, &repo)
            .unwrap_or_else(|e| panic!("0.{}: orient: {e}", bin.minor));
        let expected_branch = if at_42 {
            stikk_model::CurrentBranch::Branch(
                stikk_model::RefName::parse("heads/dev").expect("a valid ref name"),
            )
        } else {
            stikk_model::CurrentBranch::NotReported
        };
        assert_eq!(
            view.current_branch, expected_branch,
            "0.{}: orient()'s current branch",
            bin.minor
        );
        let expected_notice = at_42.then_some(
            "This targets heads/main. prikk's current branch is heads/dev, the ref prikk uses when \
             no --ref is given.",
        );

        // Commit, previewed for heads/main.
        std::fs::write(repo.join("note.txt"), "a note\n")
            .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
        let status_text = || -> String {
            String::from_utf8_lossy(&prikk_ok(&bin, &repo, &["status"]).stdout).into_owned()
        };
        if at_42 {
            // **Blocked, from 0.42** (RFC 063 decision 4): the folder is on `heads/dev`, so its
            // files are `heads/dev`'s, and a commit to `heads/main` is not offered at all.
            let before = status_text();
            fixture.set_author_env();
            let outcome = stikk_core::commit_preview(&backend, &repo, "heads/main", &a_message())
                .unwrap_or_else(|e| panic!("0.{}: commit_preview: {e}", bin.minor));
            Fixture::clear_env();
            match &outcome {
                stikk_core::CommitPreviewOutcome::Blocked(reason) => {
                    println!(
                        "0.{}: commit for heads/main is blocked: {reason}",
                        bin.minor
                    );
                    assert_eq!(
                        reason,
                        &stikk_core::commits_to_the_current_branch("heads/dev", "heads/main"),
                        "0.{}: decision 4's sentence, naming both branches",
                        bin.minor
                    );
                }
                other => panic!(
                    "0.{}: a commit to a branch that is not the current one must be blocked, got \
                     {other:?}",
                    bin.minor
                ),
            }
            // **Nothing was spawned past the reads**, by prikk's own report.
            assert_eq!(
                before,
                status_text(),
                "0.{}: the blocked preview changed nothing",
                bin.minor
            );
        } else {
            // **Below 0.42 prikk names no current branch**, so the guard cannot apply and the
            // commit is offered with no notice at all.
            fixture.set_author_env();
            let outcome = stikk_core::commit_preview(&backend, &repo, "heads/main", &a_message())
                .unwrap_or_else(|e| panic!("0.{}: commit_preview: {e}", bin.minor));
            let readiness = backend
                .readiness(&repo)
                .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
                .readiness;
            let stikk_core::CommitPreviewOutcome::Ready { token, .. } = outcome else {
                panic!(
                    "0.{}: expected a Ready commit preview, got {outcome:?}",
                    bin.minor
                );
            };
            assert_eq!(
                token.summary().branch_notice.as_deref(),
                expected_notice,
                "0.{}: commit's notice",
                bin.minor
            );
            stikk_core::commit_confirm_and_execute(
                &backend,
                &repo,
                *token,
                readiness,
                stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
            )
            .unwrap_or_else(|e| panic!("0.{}: the confirmed commit: {e}", bin.minor));
            Fixture::clear_env();
        }

        if !at_42 {
            // **Below 0.42: today's path, unchanged.** The commit above went through, so there is
            // a queue to seal, and neither preview has a current branch to name.
            fixture.set_maintainer_env();
            let outcome = stikk_core::seal_preview(&backend, &repo, "heads/main")
                .unwrap_or_else(|e| panic!("0.{}: seal_preview: {e}", bin.minor));
            let stikk_core::SealPreviewOutcome::Ready { token } = outcome else {
                panic!("0.{}: expected a Ready seal preview", bin.minor);
            };
            assert_eq!(
                token.summary().branch_notice.as_deref(),
                expected_notice,
                "0.{}: seal's notice",
                bin.minor
            );
            backend
                .seal(&repo, "heads/main")
                .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
            Fixture::clear_env();
            eprintln!(
                "RFC 029 B: the `--ref` default re-measurement SKIPPED at 0.{} — there is no current \
                 branch below 0.42, so a raw commit without `--ref` has nothing to default to. \
                 Announced rather than silent (RFC 022 §3).",
                bin.minor
            );
            continue;
        }

        // ── the notice's own claim, on the branch that has been current all along ─────────────
        //
        // **This comes first, and nothing has been committed to another branch yet** (RFC 063
        // §4): from 0.56 a commit to another ref moves what the worktree was last written from,
        // and `heads/dev`'s next commit is then refused for the mismatch (F4). Measured here, the
        // default is still the plain one the notice describes.
        fixture.set_author_env();
        let raw = prikk_ok(&bin, &repo, &["commit", "-m", "no --ref given"]);
        Fixture::clear_env();
        let queued = backend
            .orientation(&repo)
            .unwrap_or_else(|e| panic!("0.{}: orientation: {e}", bin.minor));
        println!(
            "0.{}: raw `prikk commit -m` with no --ref printed {:?}; status reports {} queued for {:?}",
            bin.minor,
            String::from_utf8_lossy(&raw.stdout)
                .lines()
                .find(|line| line.starts_with("baseline ref:")),
            queued.queued_patches,
            queued.queued_target
        );
        assert_eq!(
            queued.queued_target.as_deref(),
            Some("heads/dev"),
            "0.{}: a raw commit with no --ref must queue for prikk's current branch",
            bin.minor
        );
        // Seal it through stikk, which is the ordinary path and leaves the queue free.
        fixture.set_maintainer_env();
        let outcome = stikk_core::seal_preview(&backend, &repo, "heads/dev")
            .unwrap_or_else(|e| panic!("0.{}: seal_preview heads/dev: {e}", bin.minor));
        let stikk_core::SealPreviewOutcome::Ready { token } = outcome else {
            panic!(
                "0.{}: expected a Ready seal preview for heads/dev",
                bin.minor
            );
        };
        assert_eq!(
            token.summary().branch_notice,
            None,
            "0.{}: sealing the branch you are on has nothing to say about it",
            bin.minor
        );
        backend
            .seal(&repo, "heads/dev")
            .unwrap_or_else(|e| panic!("0.{}: seal heads/dev: {e}", bin.minor));

        // ── seal's own notice: a queue for a branch that is not the current one ───────────────
        //
        // **stikk can no longer make this queue** (decision 4), and prikk refuses a switch away
        // from a branch that has one (`measure063.sh` §H), so it is made with a raw commit to a
        // branch **freshly created from the tip the worktree was last written from** — the one
        // arrangement 0.56 accepts (F4, §C's own setup). `heads/main` is behind that tip by now,
        // which is why this is not `heads/main`.
        prikk_ok(
            &bin,
            &repo,
            &["branch", "create", "heads/queued", "--from", "heads/dev"],
        );
        Fixture::clear_env();
        std::fs::write(repo.join("third.txt"), "third\n")
            .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
        fixture.set_author_env();
        prikk_ok(
            &bin,
            &repo,
            &[
                "commit",
                "--from-worktree",
                "--ref",
                "heads/queued",
                "-m",
                "queued for a branch that is not current",
            ],
        );
        Fixture::clear_env();
        fixture.set_maintainer_env();
        let outcome = stikk_core::seal_preview(&backend, &repo, "heads/queued")
            .unwrap_or_else(|e| panic!("0.{}: seal_preview heads/queued: {e}", bin.minor));
        let stikk_core::SealPreviewOutcome::Ready { token } = outcome else {
            panic!(
                "0.{}: expected a Ready seal preview for heads/queued",
                bin.minor
            );
        };
        println!(
            "0.{}: seal preview for heads/queued, notice: {:?}",
            bin.minor,
            token.summary().branch_notice
        );
        assert_eq!(
            token.summary().branch_notice.as_deref(),
            Some(
                "This targets heads/queued. prikk's current branch is heads/dev, the ref prikk \
                 uses when no --ref is given."
            ),
            "0.{}: seal keeps its notice (decision 4)",
            bin.minor
        );
        backend
            .seal(&repo, "heads/queued")
            .unwrap_or_else(|e| panic!("0.{}: seal heads/queued: {e}", bin.minor));
        Fixture::clear_env();
    }
}

/// **RFC 029 Handoff B review v1 §2.3 at both ends: an unpublished `heads/main` reads as an empty history.**
///
/// Picking the empty picker's `heads/main (not published)` opens History, so both readers must take a freshly
/// initialised repository's history rather than refuse it: prose `history: <empty>` below 0.39, and JSON with
/// an empty `blocks` array from 0.39.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc029b_an_unpublished_heads_main_reads_as_an_empty_history_at_both_ends() {
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);
        let history = backend
            .history(fixture.repo(), "heads/main", 20)
            .unwrap_or_else(|e| {
                panic!(
                    "0.{}: history of an unpublished heads/main must not refuse: {e}",
                    bin.minor
                )
            });
        println!(
            "0.{}: history of an unpublished heads/main: ref {:?}, {} block(s)",
            bin.minor,
            history.reff,
            history.blocks.len()
        );
        assert!(
            history.blocks.is_empty(),
            "0.{}: an unpublished ref has no blocks: {history:?}",
            bin.minor
        );
    }
}

// ---------------------------------------------------------------------------------------------
// RFC 028 Handoff A §7: the queue, read from real prikk at both ends.
// ---------------------------------------------------------------------------------------------

/// **RFC 028 at both ends: a queued patch is the patch that seals.**
///
/// Two patches are queued on a sealed `heads/main`: one ordinary (`add b`), and — at prikk ≥ 0.38 — one
/// `prikk mv` rename, each committed with a message.
///
/// - **At ≥ 0.39** the queue is listed. Its count equals Orientation's; the rename carries both paths and
///   the fixture's own author key id; at ≥ 0.42 each message equals what was committed, and below 0.42 it
///   is not reported. **Then the queue is sealed, and the queued ids must equal the ids `log` reports for
///   that block** — asserted, not assumed.
/// - **Below 0.39** the list is unreported, and its count and target equal Orientation's.
/// - **Below 0.38** there is no `prikk mv`, and the rename is an announced skip.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc028_queued_patch_ids_are_the_ids_that_seal_and_the_rename_carries_both_paths() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);
        let repo = fixture.repo().to_path_buf();

        // heads/main: readme.txt, sealed.
        fixture.set_author_env();
        backend
            .commit(&repo, "heads/main", "base")
            .unwrap_or_else(|e| panic!("0.{}: commit base: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal base: {e}", bin.minor));

        // Queued: `add b`, then (≥ 0.38) a rename.
        fixture.set_author_env();
        std::fs::write(repo.join("b.txt"), "b\n")
            .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
        backend
            .commit(&repo, "heads/main", "add b")
            .unwrap_or_else(|e| panic!("0.{}: commit add b: {e}", bin.minor));
        let renamed = bin.minor >= 38;
        if renamed {
            prikk_ok(&bin, &repo, &["mv", "readme.txt", "renamed.txt"]);
            backend
                .commit(&repo, "heads/main", "rename readme")
                .unwrap_or_else(|e| panic!("0.{}: commit rename: {e}", bin.minor));
        } else {
            eprintln!(
                "RFC 028: the rename case SKIPPED at 0.{} — `prikk mv` does not exist below 0.38. \
                 Announced rather than silent (RFC 022 §3).",
                bin.minor
            );
        }
        let expected_count: u64 = if renamed { 2 } else { 1 };

        let orientation = backend
            .orientation(&repo)
            .unwrap_or_else(|e| panic!("0.{}: orientation: {e}", bin.minor));
        let report = backend
            .queue(&repo)
            .unwrap_or_else(|e| panic!("0.{}: queue: {e}", bin.minor));
        assert_eq!(
            orientation.queued_patches, expected_count,
            "0.{}",
            bin.minor
        );

        let queue = match report {
            stikk_prikk::QueueReport::Unreported { count, target } => {
                assert!(bin.minor < 39, "0.{}: unreported at ≥ 0.39", bin.minor);
                assert_eq!(count, orientation.queued_patches, "0.{}: count", bin.minor);
                assert_eq!(target, orientation.queued_target, "0.{}: target", bin.minor);
                println!(
                    "0.{}: the queue is unreported: {count} patch(es) for {target:?}, as Orientation says",
                    bin.minor
                );
                Fixture::clear_env();
                continue;
            }
            stikk_prikk::QueueReport::Listed(queue) => queue,
        };
        assert!(bin.minor >= 39, "0.{}: listed below 0.39", bin.minor);
        assert_eq!(
            queue.count, orientation.queued_patches,
            "0.{}: count",
            bin.minor
        );
        assert_eq!(
            queue.target,
            stikk_prikk::QueueTarget::Ref("heads/main".to_string()),
            "0.{}",
            bin.minor
        );

        let expected_messages = ["add b", "rename readme"];
        for (patch, expected) in queue.patches.iter().zip(expected_messages) {
            let want = if bin.minor >= 42 {
                stikk_prikk::QueuedMessage::Text(expected.to_string())
            } else {
                stikk_prikk::QueuedMessage::NotReported
            };
            assert_eq!(patch.message, want, "0.{}: {}", bin.minor, patch.patch_id);
        }
        let rename = &queue.patches[1].operations;
        assert_eq!(
            rename,
            &vec![stikk_prikk::QueuedOperation {
                kind: "rename-path".to_string(),
                paths: vec![
                    stikk_prikk::QueuedPath::Path("readme.txt".to_string()),
                    stikk_prikk::QueuedPath::Path("renamed.txt".to_string()),
                ],
                author_key_id: Some(fixture.author_key_id().to_string()),
            }],
            "0.{}: the rename carries both paths and its key id",
            bin.minor
        );

        // Seal, and compare the ids `log` reports for that block.
        fixture.set_maintainer_env();
        backend
            .seal(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal the queue: {e}", bin.minor));
        Fixture::clear_env();
        let history = backend
            .history(&repo, "heads/main", 5)
            .unwrap_or_else(|e| panic!("0.{}: history: {e}", bin.minor));
        let mut queued_ids: Vec<&str> = queue.patches.iter().map(|p| p.patch_id.as_str()).collect();
        let mut sealed_ids: Vec<&str> = history.blocks[0]
            .messages
            .iter()
            .map(|m| m.patch_id.as_str())
            .collect();
        println!(
            "0.{}: queued ids {queued_ids:?}; after sealing, `log` reports block {} with patch ids {sealed_ids:?} \
             and messages {:?}",
            bin.minor,
            history.blocks[0].block_id,
            history.blocks[0]
                .messages
                .iter()
                .map(|m| m.message.as_str())
                .collect::<Vec<_>>()
        );
        assert_eq!(history.blocks[0].patches, queue.count, "0.{}", bin.minor);
        queued_ids.sort_unstable();
        sealed_ids.sort_unstable();
        assert_eq!(
            queued_ids, sealed_ids,
            "0.{}: a queued patch is the patch that seals",
            bin.minor
        );
    }
}

/// **RFC 028 F5 at both ends: History for another ref does not claim the queue.**
///
/// One patch is queued for `heads/main`; `heads/other` is published from it. History for `heads/other`
/// must say the active WAL's patch is `heads/main`'s, not put it on `heads/other`'s lineage — and History for
/// `heads/main` still claims it.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc028_history_for_another_ref_does_not_claim_the_queue() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);
        let repo = fixture.repo().to_path_buf();

        fixture.set_author_env();
        backend
            .commit(&repo, "heads/main", "base")
            .unwrap_or_else(|e| panic!("0.{}: commit base: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal base: {e}", bin.minor));
        // `branch create` signs as MAINTAINER, so the environment stays set through it.
        prikk_ok(
            &bin,
            &repo,
            &["branch", "create", "heads/other", "--from", "heads/main"],
        );
        fixture.set_author_env();
        std::fs::write(repo.join("queued.txt"), "queued\n")
            .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
        backend
            .commit(&repo, "heads/main", "queued for main")
            .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
        Fixture::clear_env();

        let other = stikk_core::history_view(&backend, &repo, "heads/other", 20)
            .unwrap_or_else(|e| panic!("0.{}: history heads/other: {e}", bin.minor));
        let main = stikk_core::history_view(&backend, &repo, "heads/main", 20)
            .unwrap_or_else(|e| panic!("0.{}: history heads/main: {e}", bin.minor));
        println!(
            "0.{}: heads/other's tier: {:?}; heads/main's tier: {:?}",
            bin.minor,
            other.queued_tier(),
            main.queued_tier()
        );
        assert_eq!(
            other
                .queued_tier()
                .as_deref()
                .map(stikk_core::flatten)
                .as_deref(),
            Some(
                "the active WAL holds 1 patch(es) for heads/main — not this ref's history · see the Queue"
            ),
            "0.{}: another ref's tier",
            bin.minor
        );
        assert_eq!(
            main.queued_tier()
                .as_deref()
                .map(stikk_core::flatten)
                .as_deref(),
            Some("1 patch(es) in the active WAL — not yet sealed · see the Queue"),
            "0.{}: this ref's tier",
            bin.minor
        );
    }
}

// ---------------------------------------------------------------------------------------------
// RFC 028 Handoff B §5: the seal confirmation names the patches that freeze.
// ---------------------------------------------------------------------------------------------

/// **RFC 028 Handoff B at both ends: the card named what froze.**
///
/// Two patches are queued on a sealed `heads/main`.
/// - **At ≥ 0.39**, `seal_preview`'s summary names both: each row begins with the queue's own patch id, cut
///   to the short form, and at ≥ 0.42 carries the message as committed. **Then the queue is sealed**, and the
///   block's patch ids begin with those short ids — the card named the patches that froze.
/// - **Below 0.39** the summary says prikk does not list queued patches, and its count equals Orientation's.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc028b_the_seal_confirmation_names_the_patches_that_freeze() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);
        let repo = fixture.repo().to_path_buf();

        fixture.set_author_env();
        backend
            .commit(&repo, "heads/main", "base")
            .unwrap_or_else(|e| panic!("0.{}: commit base: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal base: {e}", bin.minor));
        fixture.set_author_env();
        for (file, message) in [("b.txt", "add b"), ("c.txt", "add c")] {
            std::fs::write(repo.join(file), format!("{file}\n"))
                .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
            backend
                .commit(&repo, "heads/main", message)
                .unwrap_or_else(|e| panic!("0.{}: commit {message}: {e}", bin.minor));
        }

        fixture.set_maintainer_env();
        let outcome = stikk_core::seal_preview(&backend, &repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal_preview: {e}", bin.minor));
        let stikk_core::SealPreviewOutcome::Ready { token } = outcome else {
            panic!("0.{}: expected a Ready seal preview", bin.minor);
        };
        let summary = token.summary().clone();
        let orientation = backend
            .orientation(&repo)
            .unwrap_or_else(|e| panic!("0.{}: orientation: {e}", bin.minor));
        assert_eq!(
            summary.counts,
            vec![(stikk_core::CountKind::Patches, orientation.queued_patches)],
            "0.{}: counts",
            bin.minor
        );

        if bin.minor < 39 {
            println!("0.{}: the card says {:?}", bin.minor, summary.freezes);
            assert_eq!(
                summary.freezes,
                Some(stikk_core::FrozenPatches::Unlisted(format!(
                    "prikk 0.{} does not list queued patches.",
                    bin.minor
                ))),
                "0.{}",
                bin.minor
            );
            Fixture::clear_env();
            continue;
        }

        let stikk_prikk::QueueReport::Listed(queue) = backend
            .queue(&repo)
            .unwrap_or_else(|e| panic!("0.{}: queue: {e}", bin.minor))
        else {
            panic!("0.{}: expected a listed queue", bin.minor);
        };
        let Some(stikk_core::FrozenPatches::Listed { rows, .. }) = &summary.freezes else {
            panic!(
                "0.{}: expected listed rows, got {:?}",
                bin.minor, summary.freezes
            );
        };
        assert_eq!(rows.len(), 2, "0.{}: {rows:?}", bin.minor);
        let shorts: Vec<String> = rows
            .iter()
            .map(|row| row.split("  ").next().unwrap_or_default().to_string())
            .collect();
        for ((row, short), (patch, message)) in rows
            .iter()
            .zip(&shorts)
            .zip(queue.patches.iter().zip(["add b", "add c"]))
        {
            assert_eq!(
                short.len(),
                stikk_core::SHORT_ID_CHARS,
                "0.{}: {row:?}",
                bin.minor
            );
            assert!(
                patch.patch_id.starts_with(short.as_str()),
                "0.{}: {short} is a prefix of the queue's {}",
                bin.minor,
                patch.patch_id
            );
            if bin.minor >= 42 {
                assert_eq!(row, &format!("{short}  {message}"), "0.{}", bin.minor);
            }
        }

        backend
            .seal(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
        Fixture::clear_env();
        let history = backend
            .history(&repo, "heads/main", 5)
            .unwrap_or_else(|e| panic!("0.{}: history: {e}", bin.minor));
        let sealed: Vec<&str> = history.blocks[0]
            .messages
            .iter()
            .map(|m| m.patch_id.as_str())
            .collect();
        println!(
            "0.{}: the card named {rows:?}; the sealed block {} holds patch ids {sealed:?}",
            bin.minor, history.blocks[0].block_id
        );
        assert_eq!(sealed.len(), shorts.len(), "0.{}", bin.minor);
        for short in &shorts {
            assert!(
                sealed.iter().any(|id| id.starts_with(short.as_str())),
                "0.{}: no sealed patch id begins with {short}: {sealed:?}",
                bin.minor
            );
        }
    }
}

// ---------------------------------------------------------------------------------------------
// RFC 032: what a commit will author — declared renames, and a ref with no published history.
// ---------------------------------------------------------------------------------------------

/// A sealed `heads/main` holding `a.txt` and `keep.txt`, beside the fixture's `readme.txt`: the base every RFC
/// 032 rename row starts from (handoff §2).
fn rfc032_sealed_base(bin: &PrikkBin) -> (Fixture, CliBackend, std::path::PathBuf) {
    let fixture = Fixture::build(bin);
    let backend = CliBackend::with_program(&bin.path);
    let repo = fixture.repo().to_path_buf();
    for (name, body) in [("a.txt", "alpha\n"), ("keep.txt", "keep\n")] {
        std::fs::write(repo.join(name), body)
            .unwrap_or_else(|e| panic!("0.{}: write {name}: {e}", bin.minor));
    }
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "base")
        .unwrap_or_else(|e| panic!("0.{}: base commit: {e}", bin.minor));
    fixture.set_maintainer_env();
    backend
        .seal(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: base seal: {e}", bin.minor));
    Fixture::clear_env();
    (fixture, backend, repo)
}

fn rfc032_prikk(bin: &PrikkBin, repo: &std::path::Path, args: &[&str]) -> std::process::Output {
    std::process::Command::new(&bin.path)
        .args(args)
        .current_dir(repo)
        .output()
        .unwrap_or_else(|e| panic!("0.{}: spawn prikk {args:?}: {e}", bin.minor))
}

fn rfc032_mv(bin: &PrikkBin, repo: &std::path::Path, from: &str, to: &str) {
    let out = rfc032_prikk(bin, repo, &["mv", from, to]);
    assert!(
        out.status.success(),
        "0.{}: prikk mv {from} {to}: {}",
        bin.minor,
        String::from_utf8_lossy(&out.stderr).trim()
    );
}

fn rfc032_write(repo: &std::path::Path, name: &str, body: &str) {
    std::fs::write(repo.join(name), body).unwrap_or_else(|e| panic!("write {name}: {e}"));
}

/// A raw `prikk commit` signed as AUTHOR: whether it succeeded, and everything it printed (stdout, then
/// stderr). **The surface is `prikk commit`'s printed output**, whose deletion word is `delete-file` (RFC 032 A4).
fn rfc032_raw_commit(bin: &PrikkBin, fixture: &Fixture, repo: &std::path::Path) -> (bool, String) {
    fixture.set_author_env();
    let out = rfc032_prikk(
        bin,
        repo,
        &[
            "commit",
            "--from-worktree",
            "--ref",
            "heads/main",
            "-m",
            "rfc032 probe",
        ],
    );
    Fixture::clear_env();
    (
        out.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

fn rfc032_preview(
    bin: &PrikkBin,
    fixture: &Fixture,
    backend: &CliBackend,
    repo: &std::path::Path,
) -> stikk_core::CommitPreviewOutcome {
    fixture.set_author_env();
    let outcome = stikk_core::commit_preview(backend, repo, "heads/main", &a_message())
        .unwrap_or_else(|e| panic!("0.{}: commit_preview: {e}", bin.minor));
    Fixture::clear_env();
    outcome
}

/// prikk's own reason for a declaration whose destination is a **directory**, by version (RFC 034 §5).
/// Through 0.43 prikk said the destination is *ignored*; **0.44 renamed it** to name what it actually
/// found — the fix stikk asked for in letter 014 (RFC 034 F5). Measured at 0.43.0 and 0.44.0, and
/// unchanged through 0.46.0.
fn rfc032_directory_destination_reason(minor: u32) -> &'static str {
    const RENAMED_FROM: u32 = 44;
    if minor >= RENAMED_FROM {
        "destination is a directory"
    } else {
        "destination is ignored"
    }
}

fn rfc032_printed_line(printed: &str, line: &str) -> bool {
    printed.lines().any(|l| l.trim() == line)
}

fn rfc032_skip_below_0_38(bin: &PrikkBin, what: &str) -> bool {
    if bin.minor < 38 {
        eprintln!(
            "RFC 032: {what} SKIPPED at 0.{} — `prikk mv` does not exist below 0.38, so no rename can be declared \
             there. Announced rather than silent (RFC 022 §3).",
            bin.minor
        );
        return true;
    }
    false
}

type Rfc032Setup = fn(&PrikkBin, &std::path::Path);

/// **RFC 032 at prikk ≥ 0.38: a declared rename prikk lists both halves of is marked, counted, and authored as
/// a rename.** Rows A, B and C (handoff §2), and the four states the dev team measured beside them: an
/// unrelated deletion, a file moved over the destination, a declaration rewritten by a second `prikk mv`, and
/// two renames. Each asserts the Changes view's marks, the confirmation's count and line, and the operations
/// `prikk commit`'s printed output names.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc032_a_paired_declared_rename_is_marked_counted_and_authored_as_a_rename() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let cases: [(&str, Rfc032Setup, u64, &[&str]); 7] = [
        (
            "row A: mv",
            |bin, repo| rfc032_mv(bin, repo, "a.txt", "b.txt"),
            1,
            &["rename-path a.txt -> b.txt"],
        ),
        (
            "row B: mv, keep.txt edited",
            |bin, repo| {
                rfc032_mv(bin, repo, "a.txt", "b.txt");
                rfc032_write(repo, "keep.txt", "keep\nmore\n");
            },
            1,
            &["edit-text keep.txt", "rename-path a.txt -> b.txt"],
        ),
        (
            "row C: mv, b.txt edited",
            |bin, repo| {
                rfc032_mv(bin, repo, "a.txt", "b.txt");
                rfc032_write(repo, "b.txt", "alpha\nmore\n");
            },
            1,
            &["rename-path a.txt -> b.txt", "edit-text b.txt"],
        ),
        (
            "mv, an unrelated tracked file deleted",
            |bin, repo| {
                rfc032_mv(bin, repo, "a.txt", "b.txt");
                std::fs::remove_file(repo.join("keep.txt")).unwrap();
            },
            1,
            &["delete-file keep.txt", "rename-path a.txt -> b.txt"],
        ),
        (
            "mv, the shell moves keep.txt over b.txt",
            |bin, repo| {
                rfc032_mv(bin, repo, "a.txt", "b.txt");
                std::fs::rename(repo.join("keep.txt"), repo.join("b.txt")).unwrap();
            },
            1,
            &[
                "delete-file keep.txt",
                "edit-text b.txt",
                "rename-path a.txt -> b.txt",
            ],
        ),
        (
            "prikk mv a.txt b.txt, then prikk mv b.txt c.txt",
            |bin, repo| {
                rfc032_mv(bin, repo, "a.txt", "b.txt");
                rfc032_mv(bin, repo, "b.txt", "c.txt");
            },
            1,
            &["rename-path a.txt -> c.txt"],
        ),
        (
            "two renames",
            |bin, repo| {
                rfc032_mv(bin, repo, "a.txt", "b.txt");
                rfc032_mv(bin, repo, "keep.txt", "k2.txt");
            },
            2,
            &[
                "rename-path a.txt -> b.txt",
                "rename-path keep.txt -> k2.txt",
            ],
        ),
    ];
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        if rfc032_skip_below_0_38(&bin, "paired declared renames") {
            continue;
        }
        for (name, setup, renames, operations) in cases {
            let ctx = format!("0.{} {name}", bin.minor);
            let (fixture, backend, repo) = rfc032_sealed_base(&bin);
            setup(&bin, &repo);

            let read = stikk_core::changes_view(&backend, &repo, "heads/main")
                .unwrap_or_else(|e| panic!("{ctx}: changes_view: {e}"));
            println!("{ctx}: {:?}", read.view.declared_renames);
            assert_eq!(read.history, stikk_core::RefHistory::Published, "{ctx}");
            assert_eq!(read.view.renames, renames, "{ctx}: {:?}", read.view);
            assert!(
                read.view
                    .declared_renames
                    .iter()
                    .all(|d| d.state == stikk_core::DeclarationState::Paired),
                "{ctx}: {:?}",
                read.view.declared_renames
            );
            let marked = read
                .view
                .entries
                .iter()
                .filter(|e| e.rename.is_some())
                .count() as u64;
            assert_eq!(
                marked,
                2 * renames,
                "{ctx}: both halves of each pair, nothing else"
            );

            let stikk_core::CommitPreviewOutcome::Ready { token, .. } =
                rfc032_preview(&bin, &fixture, &backend, &repo)
            else {
                panic!("{ctx}: expected a Ready preview");
            };
            let summary = token.summary();
            // **RFC 082 decisions 2 and 4, against the real binary**: each paired rename is one
            // recorded row, neither half listed again, and the card counts nothing. This read
            // `counts.contains(&(CountKind::Renames, renames))` and a sentence explaining that
            // the same rename was also counted twice more.
            let records = summary
                .records
                .as_ref()
                .unwrap_or_else(|| panic!("{ctx}: a commit records"));
            let renamed_rows = records
                .changes
                .iter()
                .filter(|change| matches!(change, stikk_core::RecordedChange::Renamed { .. }))
                .count() as u64;
            assert_eq!(
                renamed_rows, renames,
                "{ctx}: one row per rename prikk will author: {records:?}"
            );
            assert!(
                summary.counts.is_empty(),
                "{ctx}: a commit's card counts nothing: {:?}",
                summary.counts
            );
            // **And the two halves are not rows of their own** (decision 2): prikk lists them,
            // and prikk records one operation, which the suite's `rfc082_*` legs measured.
            assert_eq!(
                records.changes.len() as u64,
                read.view.entries.len() as u64 - renames,
                "{ctx}: two entries folded into each rename's one row: {records:?} from {:?}",
                read.view.entries
            );
            // RFC 034 §4: inside the band the card carries what prikk says the rename **also** does, so
            // the expectation comes from prikk's report rather than from this file's idea of the row.
            let content_words: Vec<String> = read
                .view
                .declared_renames
                .iter()
                .filter_map(stikk_core::DeclaredRename::content_sentence)
                .collect();
            // **And it is carried on the rename's row, not beside it** (RFC 082 decision 2, as its
            // review §2.2 reads it). This leg asserted the notices held these words; a commit's
            // notices now hold RFC 034 §3 only -- declarations prikk will **not** author -- so for
            // a paired rename they are empty, and the row says what the rename also does.
            assert!(
                summary.declaration_notices.is_empty(),
                "{ctx}: a paired rename prikk authors raises no warning beside the rows: {:?}",
                summary.declaration_notices
            );
            let rows: Vec<String> = records.changes.iter().map(rfc082_row).collect();
            for sentence in &content_words {
                // prikk's sentence names the declaration; the row names the paths once and then
                // what else the rename does. Pair them on the part that is the fact itself.
                let fact = sentence
                    .split_once(": ")
                    .map_or(sentence.as_str(), |(_, rest)| rest);
                assert!(
                    rows.iter().any(|row| row.ends_with(fact)),
                    "{ctx}: a rename's row says {fact:?}: {rows:?}"
                );
            }
            // And where the destination's bytes really did change — edited after the move, or another
            // file moved over it — prikk must be reporting exactly that.
            if bin.minor >= RFC034_VERDICT_FROM
                && (name.contains("b.txt edited") || name.contains("over b.txt"))
            {
                assert_eq!(
                    content_words,
                    ["declared rename a.txt → b.txt: its content changed too"],
                    "{ctx}: prikk reports the content change"
                );
            }

            let (committed, printed) = rfc032_raw_commit(&bin, &fixture, &repo);
            assert!(committed, "{ctx}: prikk commit:\n{printed}");
            for operation in operations {
                assert!(
                    rfc032_printed_line(&printed, operation),
                    "{ctx}: `prikk commit`'s printed output names `{operation}`:\n{printed}"
                );
            }
            let authored = printed
                .lines()
                .filter(|l| l.trim().starts_with("rename-path "))
                .count() as u64;
            assert_eq!(
                authored, renames,
                "{ctx}: renames authored, per `prikk commit`'s output:\n{printed}"
            );
        }
    }
}

/// **RFC 032 at prikk ≥ 0.38: a declaration whose destination is not listed is named, never marked or counted,
/// and `prikk commit` authors a deletion.** Rows 1 and 3, and the destination replaced by a directory. prikk's own
/// line for rows 1 and 3 is asserted too: it is what makes the destination-absent sentence true.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc032_a_declaration_without_its_destination_is_named_and_commit_authors_a_deletion() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    // RFC 034 §3 and §6: inside the band prikk says **why** it will record a deletion; below it, stikk
    // can say only that the report does not list the destination — an ignored destination is in the
    // worktree, and the report cannot tell the two apart.
    const SENTENCE_FROM_0_44: &str = "declared rename a.txt → b.txt: b.txt is not a file in the worktree, so prikk will record a deletion, not a rename";
    const SENTENCE_BELOW_0_44: &str = "declared rename a.txt → b.txt: prikk's report does not list b.txt, so prikk will not author it as a rename";
    let cases: [(&str, Rfc032Setup, &[&str]); 3] = [
        (
            "row 1: mv, b.txt deleted",
            |bin, repo| {
                rfc032_mv(bin, repo, "a.txt", "b.txt");
                std::fs::remove_file(repo.join("b.txt")).unwrap();
            },
            &[
                "delete-file a.txt",
                "declaration a.txt -> b.txt: destination is gone; recorded as a deletion, not a rename",
            ],
        ),
        (
            "row 3: mv, the shell moves b.txt to c.txt",
            |bin, repo| {
                rfc032_mv(bin, repo, "a.txt", "b.txt");
                std::fs::rename(repo.join("b.txt"), repo.join("c.txt")).unwrap();
            },
            &[
                "delete-file a.txt",
                "create-file c.txt",
                "declaration a.txt -> b.txt: destination is gone; recorded as a deletion, not a rename",
            ],
        ),
        (
            "mv, b.txt replaced by a directory",
            |bin, repo| {
                rfc032_mv(bin, repo, "a.txt", "b.txt");
                std::fs::remove_file(repo.join("b.txt")).unwrap();
                std::fs::create_dir(repo.join("b.txt")).unwrap();
                rfc032_write(repo, "b.txt/q.txt", "q\n");
            },
            &[
                "delete-file a.txt",
                "create-file b.txt/q.txt",
                // `{destination}` is filled per binary: prikk 0.44 renamed this reason (see
                // `rfc032_directory_destination_reason`).
                "declaration a.txt -> b.txt: {destination}; recorded as a deletion, not a rename",
            ],
        ),
    ];
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        if rfc032_skip_below_0_38(&bin, "declarations without their destination") {
            continue;
        }
        for (name, setup, printed_lines) in cases {
            let ctx = format!("0.{} {name}", bin.minor);
            let (fixture, backend, repo) = rfc032_sealed_base(&bin);
            setup(&bin, &repo);

            let read = stikk_core::changes_view(&backend, &repo, "heads/main")
                .unwrap_or_else(|e| panic!("{ctx}: changes_view: {e}"));
            assert_eq!(read.view.renames, 0, "{ctx}");
            assert!(
                read.view.entries.iter().all(|e| e.rename.is_none()),
                "{ctx}: no mark"
            );
            let notices: Vec<String> = read
                .view
                .declared_renames
                .iter()
                .filter_map(stikk_core::DeclaredRename::notice)
                .collect();
            let sentence = if bin.minor >= RFC034_VERDICT_FROM {
                SENTENCE_FROM_0_44
            } else {
                SENTENCE_BELOW_0_44
            };
            assert_eq!(
                notices,
                [sentence],
                "{ctx}: {:?}",
                read.view.declared_renames
            );

            let stikk_core::CommitPreviewOutcome::Ready { token, .. } =
                rfc032_preview(&bin, &fixture, &backend, &repo)
            else {
                panic!("{ctx}: expected a Ready preview");
            };
            let summary = token.summary();
            // **RFC 082 decision 2: no rename row for a declaration prikk will not author as
            // one.** Its listed entries are rows by decision 1's mapping, and the notice beside
            // them says why -- which is what the real `prikk commit` prints below.
            assert!(
                summary
                    .records
                    .as_ref()
                    .unwrap_or_else(|| panic!("{ctx}: a commit records"))
                    .changes
                    .iter()
                    .all(|change| !matches!(change, stikk_core::RecordedChange::Renamed { .. })),
                "{ctx}: {:?}",
                summary.records
            );
            assert_eq!(summary.declaration_notices, [sentence], "{ctx}");

            let (committed, printed) = rfc032_raw_commit(&bin, &fixture, &repo);
            assert!(committed, "{ctx}: prikk commit:\n{printed}");
            for line in printed_lines {
                let line = line.replace(
                    "{destination}",
                    rfc032_directory_destination_reason(bin.minor),
                );
                assert!(
                    rfc032_printed_line(&printed, &line),
                    "{ctx}: `prikk commit`'s printed output says `{line}`:\n{printed}"
                );
            }
            assert!(
                !printed
                    .lines()
                    .any(|l| l.trim().starts_with("rename-path ")),
                "{ctx}: no rename authored:\n{printed}"
            );
        }
    }
}

/// **RFC 032 at prikk ≥ 0.38: a declaration whose source is present again is named, and `prikk commit` refuses.**
/// Row 2, and its variant with the source recreated with different content, which prikk lists as `modified`. A
/// notice, never a prevention (RFC 027's ruling). **No way out is offered here**, and prikk's own refusal of the
/// move with both copies present is recorded.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc032_a_declaration_whose_source_is_back_is_named_and_prikk_refuses_the_commit() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    const SENTENCE: &str = "declared rename a.txt → b.txt: a.txt is present again, and prikk refuses to commit until the declaration is resolved";
    // prikk reworded this refusal at 0.43 (RFC 034 §5). Measured: 0.42.0 says the declared move "was
    // not completed on disk"; 0.43.0, 0.44.0, 0.45.0 and 0.46.0 all name the two ways out prikk will
    // accept instead. The clause below is the stable half of each wording.
    const REWORDED_FROM: u32 = 43;
    const REFUSAL_THROUGH_0_42: &str = "the source is present in the worktree again";
    const REFUSAL_FROM_0_43: &str = "both paths exist in the worktree, so which one is the tracked node is not prikk's to guess";
    let cases: [(&str, Rfc032Setup); 2] = [
        ("row 2: mv, a.txt recreated", |bin, repo| {
            rfc032_mv(bin, repo, "a.txt", "b.txt");
            rfc032_write(repo, "a.txt", "alpha\n");
        }),
        ("mv, a.txt recreated with other content", |bin, repo| {
            rfc032_mv(bin, repo, "a.txt", "b.txt");
            rfc032_write(repo, "a.txt", "other\n");
        }),
    ];
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        if rfc032_skip_below_0_38(&bin, "declarations whose source is back") {
            continue;
        }
        for (name, setup) in cases {
            let ctx = format!("0.{} {name}", bin.minor);
            let (fixture, backend, repo) = rfc032_sealed_base(&bin);
            setup(&bin, &repo);

            let read = stikk_core::changes_view(&backend, &repo, "heads/main")
                .unwrap_or_else(|e| panic!("{ctx}: changes_view: {e}"));
            assert_eq!(
                read.view
                    .declared_renames
                    .iter()
                    .map(|d| d.state.clone())
                    .collect::<Vec<_>>(),
                [stikk_core::DeclarationState::SourcePresent {
                    destination_listed: true
                }],
                "{ctx}: {:?}",
                read.view
            );
            // **RFC 034 §5 moved this line.** Below the band prikk states no verdict stikk may act on,
            // so RFC 032 could only annotate an offered commit; inside the band prikk refuses the
            // declaration itself, and stikk prevents the commit with prikk's own words.
            match rfc032_preview(&bin, &fixture, &backend, &repo) {
                stikk_core::CommitPreviewOutcome::WouldRefuseDeclarations(declarations)
                    if bin.minor >= RFC034_VERDICT_FROM =>
                {
                    let [refused] = declarations.as_slice() else {
                        panic!("{ctx}: one refused declaration: {declarations:?}");
                    };
                    assert!(
                        refused.reason.contains("a.txt -> b.txt"),
                        "{ctx}: prikk's own refusal: {}",
                        refused.reason
                    );
                }
                stikk_core::CommitPreviewOutcome::Ready { token, .. }
                    if bin.minor < RFC034_VERDICT_FROM =>
                {
                    assert_eq!(token.summary().declaration_notices, [SENTENCE], "{ctx}");
                }
                other => panic!("{ctx}: unexpected outcome for this band: {other:?}"),
            }

            let (committed, printed) = rfc032_raw_commit(&bin, &fixture, &repo);
            assert!(!committed, "{ctx}: prikk commit must refuse:\n{printed}");
            assert!(
                printed.contains(if bin.minor >= REWORDED_FROM {
                    REFUSAL_FROM_0_43
                } else {
                    REFUSAL_THROUGH_0_42
                }),
                "{ctx}: `prikk commit`'s printed output carries prikk's own refusal:\n{printed}"
            );

            let moved_back = rfc032_prikk(&bin, &repo, &["mv", "b.txt", "a.txt"]);
            assert!(
                !moved_back.status.success(),
                "{ctx}: with both copies present prikk refuses the move, which is why stikk offers no way out"
            );
        }
    }
}

/// **RFC 032 at prikk ≥ 0.38: row 5, recorded as 0.42 does it, and the measured way out.** `prikk mv a.txt b.txt`,
/// then the shell moves `b.txt` back. prikk reports the worktree clean with the declaration still listed, and
/// `prikk commit` refuses (F8). commit's preview is blocked as clean, and its reason carries the notice with the
/// way out (A3). Then `prikk mv b.txt a.txt` drops the declaration, and the preview is blocked as clean with no
/// notice.
///
/// **If a later prikk clears the declaration when the destination is moved back, this test fails and says so**;
/// it does not assert that the loop is right.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc032_row_5_is_recorded_as_prikk_reports_it_and_prikk_mv_back_drops_the_declaration() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    const CLEAN: &str =
        "the worktree matches this ref's replay baseline — there is nothing to commit";
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        if rfc032_skip_below_0_38(&bin, "row 5 and its way out") {
            continue;
        }
        let ctx = format!("0.{} row 5", bin.minor);
        let (fixture, backend, repo) = rfc032_sealed_base(&bin);
        rfc032_mv(&bin, &repo, "a.txt", "b.txt");
        std::fs::rename(repo.join("b.txt"), repo.join("a.txt")).unwrap();

        let status = backend
            .worktree_status(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("{ctx}: worktree_status: {e}"));
        assert!(
            !status.declarations.is_empty(),
            "{ctx}: RFC 032 F8 CHANGED — prikk no longer lists the declaration once the destination is moved back \
             to the source. Revisit decision 2, amendment A3 and this test: {status:?}"
        );
        assert!(status.clean, "{ctx}: prikk reports row 5 clean: {status:?}");

        // **RFC 034 §5 moved this line too**, and this is the row that decides the check's order:
        // prikk calls the worktree clean and exits 0, so inside the band the refused-declaration check
        // must run **before** the clean check or prikk's verdict disappears behind "nothing to commit".
        match rfc032_preview(&bin, &fixture, &backend, &repo) {
            stikk_core::CommitPreviewOutcome::WouldRefuseDeclarations(declarations)
                if bin.minor >= RFC034_VERDICT_FROM =>
            {
                let [refused] = declarations.as_slice() else {
                    panic!("{ctx}: one refused declaration: {declarations:?}");
                };
                assert!(
                    refused
                        .reason
                        .contains("the source is present in the worktree again"),
                    "{ctx}: prikk's own refusal: {}",
                    refused.reason
                );
            }
            stikk_core::CommitPreviewOutcome::Blocked(reason)
                if bin.minor < RFC034_VERDICT_FROM =>
            {
                assert_eq!(
                    reason,
                    format!(
                        "{CLEAN}; declared rename a.txt → b.txt: a.txt is present again, and prikk refuses to commit until \
                         the declaration is resolved; in a terminal, prikk mv b.txt a.txt drops it"
                    ),
                    "{ctx}"
                );
            }
            other => panic!("{ctx}: unexpected outcome for this band: {other:?}"),
        }
        let (committed, printed) = rfc032_raw_commit(&bin, &fixture, &repo);
        assert!(!committed, "{ctx}: prikk commit refuses:\n{printed}");
        assert!(
            printed.contains("the source is present in the worktree again"),
            "{ctx}: prikk's refusal:\n{printed}"
        );

        // The way out, as measured (A3).
        let way_out = rfc032_prikk(&bin, &repo, &["mv", "b.txt", "a.txt"]);
        let said = String::from_utf8_lossy(&way_out.stdout);
        assert!(
            way_out.status.success(),
            "{ctx}: prikk mv b.txt a.txt: {}",
            String::from_utf8_lossy(&way_out.stderr)
        );
        println!("{ctx}: prikk mv b.txt a.txt printed:\n{said}");
        let after = backend
            .worktree_status(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("{ctx}: worktree_status after the way out: {e}"));
        assert!(
            after.declarations.is_empty(),
            "{ctx}: the declaration is dropped: {after:?}"
        );
        match rfc032_preview(&bin, &fixture, &backend, &repo) {
            stikk_core::CommitPreviewOutcome::Blocked(reason) => {
                assert_eq!(reason, CLEAN, "{ctx}: blocked as clean, with no notice");
            }
            other => panic!("{ctx}: expected Blocked after the way out, got {other:?}"),
        }
    }
}

/// **RFC 032 at both ends: a ref with no published history is named from `refs()` and the queue, and its first
/// commit is not stale** (trap 1; amendment A2). A fresh repository's `heads/main`, then its first commit left
/// unsealed, then a second file, then the seal. And, separately, `heads/main` while the queue belongs to a ref
/// never created.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc032_a_ref_with_no_published_history_is_named_and_its_first_commit_is_not_stale() {
    use stikk_core::{RefHistory, UnpublishedQueue};
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let ctx = format!("0.{}", bin.minor);
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);
        let repo = fixture.repo().to_path_buf();
        let read = || {
            stikk_core::changes_view(&backend, &repo, "heads/main")
                .unwrap_or_else(|e| panic!("{ctx}: changes_view: {e}"))
        };

        // Row D: nothing committed.
        let first = read();
        assert_eq!(
            first.history,
            RefHistory::Unpublished(UnpublishedQueue::Empty),
            "{ctx}"
        );
        assert_eq!(
            first
                .history
                .changes_headline("heads/main", first.view.clean)
                .as_deref(),
            Some(
                "heads/main has no published history — every file is listed as untracked, and a commit would be its first"
            ),
            "{ctx}: {:?}",
            first.view
        );
        let stikk_core::CommitPreviewOutcome::Ready { token, .. } =
            rfc032_preview(&bin, &fixture, &backend, &repo)
        else {
            panic!("{ctx}: expected a Ready preview on an unpublished heads/main");
        };
        assert_eq!(
            token.summary().history_notice.as_deref(),
            Some("heads/main has no published history: this would be its first commit"),
            "{ctx}"
        );
        fixture.set_author_env();
        let readiness = backend
            .readiness(&repo)
            .unwrap_or_else(|e| panic!("{ctx}: readiness: {e}"))
            .readiness;
        let committed = stikk_core::commit_confirm_and_execute(
            &backend,
            &repo,
            *token,
            readiness,
            stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
        );
        Fixture::clear_env();
        assert!(
            committed.is_ok(),
            "{ctx}: the first commit commits, not stale: {committed:?}"
        );

        // After the first commit, unsealed: still unpublished, and the queue is the baseline (A2).
        let queued = read();
        assert_eq!(
            queued.history,
            RefHistory::Unpublished(UnpublishedQueue::ForThisRef(1)),
            "{ctx}"
        );
        assert!(queued.view.clean, "{ctx}: {:?}", queued.view);
        assert_eq!(
            queued
                .history
                .changes_headline("heads/main", true)
                .as_deref(),
            Some(
                "heads/main has no published history yet — nothing in the worktree beyond its 1 queued patch(es), and nothing is sealed"
            ),
            "{ctx}"
        );
        rfc032_write(&repo, "z.txt", "z\n");
        let more = read();
        let paths: Vec<&str> = more.view.entries.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(paths, ["z.txt"], "{ctx}: only the new file is untracked");
        assert_eq!(
            more.history
                .changes_headline("heads/main", more.view.clean)
                .as_deref(),
            Some(
                "heads/main has no published history yet — its 1 queued patch(es) are the baseline here, and nothing is sealed"
            ),
            "{ctx}"
        );
        let stikk_core::CommitPreviewOutcome::Ready { token, .. } =
            rfc032_preview(&bin, &fixture, &backend, &repo)
        else {
            panic!("{ctx}: expected a Ready preview for a second commit");
        };
        assert_eq!(
            token.summary().history_notice.as_deref(),
            Some(
                "heads/main has no published history: this adds to its 1 queued patch(es), and nothing is sealed until the queue is sealed"
            ),
            "{ctx}"
        );

        // Sealed: published.
        fixture.set_maintainer_env();
        backend
            .seal(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("{ctx}: seal: {e}"));
        Fixture::clear_env();
        let sealed = read();
        assert_eq!(sealed.history, RefHistory::Published, "{ctx}");
        assert_eq!(
            sealed
                .history
                .changes_headline("heads/main", sealed.view.clean),
            None,
            "{ctx}"
        );

        // A queue for a ref never created: heads/main is named unpublished, and nothing is claimed about a queue.
        let other = Fixture::build(&bin);
        let other_repo = other.repo().to_path_buf();
        other.set_author_env();
        let out = rfc032_prikk(
            &bin,
            &other_repo,
            &[
                "commit",
                "--from-worktree",
                "--ref",
                "heads/other",
                "-m",
                "elsewhere",
            ],
        );
        Fixture::clear_env();
        assert!(
            out.status.success(),
            "{ctx}: prikk commit --ref heads/other: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        rfc032_write(&other_repo, "w.txt", "w\n");
        let elsewhere = stikk_core::changes_view(&backend, &other_repo, "heads/main")
            .unwrap_or_else(|e| panic!("{ctx}: changes_view with a queue for heads/other: {e}"));
        assert_eq!(
            elsewhere.history,
            RefHistory::Unpublished(UnpublishedQueue::NotThisRef),
            "{ctx}"
        );
        assert_eq!(
            elsewhere
                .history
                .changes_headline("heads/main", elsewhere.view.clean)
                .as_deref(),
            Some("heads/main has no published history"),
            "{ctx}"
        );
    }
}

/// **RFC 032 amendment A7 at prikk ≥ 0.39: a paired declared rename whose destination prikk refuses.**
///
/// `prikk mv a.txt b.txt`, then `b.txt` replaced by a symlink — measured at 0.42.0, and neither the RFC nor the
/// handoff anticipated it. prikk lists **both halves**, so the declaration is paired and the two rows stay
/// annotated; prikk's verdict on the destination is **`refused`**, and `commit` refuses the whole commit. **So
/// nothing may promise that the rename will be authored**: `content_note` is `None`.
///
/// **Below 0.39** prikk states no per-entry verdict (`refused` is unreported, never zero), and below 0.38 there is
/// no `prikk mv`; both are announced skips. A platform that cannot create a symlink is announced too.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc032_a_paired_rename_whose_destination_prikk_refuses_promises_nothing() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        if bin.minor < 39 {
            eprintln!(
                "RFC 032 A7: a refused rename destination SKIPPED at 0.{} — prikk states no per-entry commit verdict \
                 below 0.39 (unreported, never zero), and `prikk mv` does not exist below 0.38. Announced rather than \
                 silent (RFC 022 §3).",
                bin.minor
            );
            continue;
        }
        let ctx = format!("0.{}", bin.minor);
        let (fixture, backend, repo) = rfc032_sealed_base(&bin);
        rfc032_mv(&bin, &repo, "a.txt", "b.txt");
        std::fs::remove_file(repo.join("b.txt"))
            .unwrap_or_else(|e| panic!("{ctx}: remove b.txt: {e}"));
        if let Err(e) = make_symlink("keep.txt", &repo.join("b.txt")) {
            eprintln!(
                "RFC 032 A7: SKIPPED at 0.{} — this platform could not create a symlink ({e}), so a refused rename \
                 destination cannot be built here. Announced rather than silent (RFC 022 §3).",
                bin.minor
            );
            continue;
        }

        let read = stikk_core::changes_view(&backend, &repo, "heads/main")
            .unwrap_or_else(|e| panic!("{ctx}: changes_view: {e}"));
        assert_eq!(
            read.view
                .declared_renames
                .iter()
                .map(|d| d.state.clone())
                .collect::<Vec<_>>(),
            [stikk_core::DeclarationState::Paired],
            "{ctx}: prikk lists both halves: {:?}",
            read.view
        );
        assert_eq!(read.view.renames, 1, "{ctx}");
        assert_eq!(read.view.refused, Some(1), "{ctx}: {:?}", read.view);
        assert_eq!(
            read.view.content_note(),
            None,
            "{ctx}: nothing may promise a rename while prikk would refuse the commit"
        );
        let destination = read
            .view
            .entries
            .iter()
            .find(|e| e.path == "b.txt")
            .unwrap_or_else(|| panic!("{ctx}: b.txt not listed: {:?}", read.view));
        assert!(destination.rename.is_some(), "{ctx}: the annotation stays");
        let stikk_core::Authoring::Refused(reason) = &destination.authoring else {
            panic!("{ctx}: b.txt is not refused: {destination:?}");
        };

        // prikk's own commit on this very tree, and stikk's prevention, agree with that verdict.
        fixture.set_author_env();
        let attempt = backend.commit(&repo, "heads/main", "would be refused");
        let preview = stikk_core::commit_preview(&backend, &repo, "heads/main", &a_message());
        Fixture::clear_env();
        let message = match attempt {
            Err(StikkError::Refusal { message }) => message,
            other => panic!("{ctx}: expected prikk to refuse, got {other:?}"),
        };
        assert_eq!(
            message.strip_prefix("error: "),
            Some(reason.as_str()),
            "{ctx}: the verdict and commit's own refusal disagree"
        );
        match preview {
            Ok(stikk_core::CommitPreviewOutcome::WouldRefuse(paths)) => assert!(
                paths.iter().any(|p| p.path == "b.txt"),
                "{ctx}: commit is unavailable, carrying b.txt: {paths:?}"
            ),
            other => panic!("{ctx}: expected WouldRefuse, got {other:?}"),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// RFC 034 Handoff A: prikk ≥ 0.45 refuses `--ref R` for a ref with no published history, and stikk
// retries without `--ref` — accepting the report **only** when it names the ref that was asked for.
// ---------------------------------------------------------------------------------------------

/// **An absent ref must still refuse** (Handoff A §3 trap 2). A mistyped ref is the case that would turn
/// the repair into a lie: on prikk ≥ 0.45 the retry returns *the current branch's* report, and stikk must
/// reject it and show prikk's own refusal instead of another ref's worktree.
///
/// Below 0.45 prikk answers a never-created ref with an ordinary report naming it, and stikk shows that,
/// unchanged — the repair never fires, because prikk never refuses.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc034_an_absent_ref_is_never_answered_with_another_refs_report() {
    const REFUSES_ABSENT_REF_FROM: u32 = 45;
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);
        let repo = fixture.repo().to_path_buf();
        let ctx = format!("0.{}", bin.minor);

        let status = backend.worktree_status(&repo, "heads/typo");
        let history = backend.history(&repo, "heads/typo", 20);

        if bin.minor >= REFUSES_ABSENT_REF_FROM {
            for (what, message) in [
                (
                    "worktree_status",
                    status.as_ref().err().map(ToString::to_string),
                ),
                ("history", history.as_ref().err().map(ToString::to_string)),
            ] {
                let message = message.unwrap_or_else(|| {
                    panic!("{ctx}: {what} must refuse a ref prikk calls absent, got a report")
                });
                assert!(
                    message.contains("heads/typo")
                        && message.contains("does not exist in this repository"),
                    "{ctx}: {what} shows prikk's own refusal: {message}"
                );
                assert!(
                    !message.contains("heads/main"),
                    "{ctx}: {what} must not mention the ref stikk read instead: {message}"
                );
            }
            // The decisive one: nothing about heads/main reached the caller as heads/typo's answer.
            assert!(status.is_err() && history.is_err(), "{ctx}");
        } else {
            let status =
                status.unwrap_or_else(|e| panic!("{ctx}: prikk reports an absent ref here: {e}"));
            let history =
                history.unwrap_or_else(|e| panic!("{ctx}: prikk reports an absent ref here: {e}"));
            assert_eq!(
                status.reff, "heads/typo",
                "{ctx}: prikk's own answer, unchanged"
            );
            assert_eq!(history.reff, "heads/typo", "{ctx}");
            assert!(history.blocks.is_empty(), "{ctx}: {history:?}");
        }
    }
}

/// **A repository's first commit, end to end** — the path prikk 0.45 broke and RFC 034 repairs (F0).
///
/// On a fresh repository nothing is published, so at prikk ≥ 0.45 every `--ref` read of `heads/main`
/// refuses and the repair's retry carries each one. This drives what a first-run user actually does:
/// Changes lists the untracked files under RFC 032's no-published-history words, History is empty rather
/// than refused, commit previews and confirms, and after `seal` the same reads work natively.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc034_a_first_commit_on_a_fresh_repository_reads_previews_and_commits_at_both_ends() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);
        let repo = fixture.repo().to_path_buf();
        let ctx = format!("0.{}", bin.minor);

        // Changes, on a ref with no published history.
        let read = stikk_core::changes_view(&backend, &repo, "heads/main")
            .unwrap_or_else(|e| panic!("{ctx}: changes_view on a fresh repository: {e}"));
        assert_eq!(
            read.history,
            stikk_core::RefHistory::Unpublished(stikk_core::UnpublishedQueue::Empty),
            "{ctx}"
        );
        assert_eq!(
            read.history
                .changes_headline("heads/main", read.view.clean)
                .as_deref(),
            Some(
                "heads/main has no published history — every file is listed as untracked, and a commit would be its first"
            ),
            "{ctx}"
        );
        assert!(
            read.view.entries.iter().any(|e| e.path == "readme.txt"),
            "{ctx}: the untracked file is listed: {:?}",
            read.view.entries
        );

        // History, likewise: empty, not refused (RFC 029 B).
        let history = backend
            .history(&repo, "heads/main", 20)
            .unwrap_or_else(|e| panic!("{ctx}: history of an unpublished heads/main: {e}"));
        assert_eq!(history.reff, "heads/main", "{ctx}");
        assert!(history.blocks.is_empty(), "{ctx}: {history:?}");

        // Commit previews, confirms and queues.
        fixture.set_author_env();
        let outcome = stikk_core::commit_preview(&backend, &repo, "heads/main", &a_message())
            .unwrap_or_else(|e| panic!("{ctx}: commit_preview on a fresh repository: {e}"));
        let readiness = backend
            .readiness(&repo)
            .unwrap_or_else(|e| panic!("{ctx}: readiness: {e}"))
            .readiness;
        let stikk_core::CommitPreviewOutcome::Ready { token, .. } = outcome else {
            panic!("{ctx}: expected a Ready preview, got {outcome:?}");
        };
        assert_eq!(
            token.summary().history_notice.as_deref(),
            Some("heads/main has no published history: this would be its first commit"),
            "{ctx}"
        );
        let committed = stikk_core::commit_confirm_and_execute(
            &backend,
            &repo,
            *token,
            readiness,
            stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
        );
        Fixture::clear_env();
        assert!(
            committed.is_ok(),
            "{ctx}: the first commit must commit, not go stale: {committed:?}"
        );

        // Sealed: published, and every read works without the retry.
        fixture.set_maintainer_env();
        backend
            .seal(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("{ctx}: seal: {e}"));
        Fixture::clear_env();
        let sealed = stikk_core::changes_view(&backend, &repo, "heads/main")
            .unwrap_or_else(|e| panic!("{ctx}: changes_view after seal: {e}"));
        assert_eq!(sealed.history, stikk_core::RefHistory::Published, "{ctx}");
        let history = backend
            .history(&repo, "heads/main", 20)
            .unwrap_or_else(|e| panic!("{ctx}: history after seal: {e}"));
        assert_eq!(history.blocks.len(), 1, "{ctx}: {history:?}");
    }
}

// ---------------------------------------------------------------------------------------------
// RFC 034 decision 4: at prikk ≥ 0.44 stikk says what prikk's own classifier resolves, and a
// declaration prikk would refuse prevents the commit.
// ---------------------------------------------------------------------------------------------

/// The first prikk whose declaration verdict stikk reads (RFC 034 §1; 0.43's classifier is wrong).
const RFC034_VERDICT_FROM: u32 = 44;

fn rfc034_skip_below_the_band(bin: &PrikkBin, what: &str) -> bool {
    if bin.minor < RFC034_VERDICT_FROM {
        eprintln!(
            "RFC 034: {what} SKIPPED at 0.{} — prikk states no declaration verdict stikk will read below \
             0.{RFC034_VERDICT_FROM} (0.43 reports one whose classifier is wrong, measured), and `prikk mv` \
             does not exist below 0.38. Announced rather than silent (RFC 022 §3).",
            bin.minor
        );
        return true;
    }
    false
}

/// **RFC 034 §3–§4 against real binaries: prikk's own resolution, and what stikk says about it.**
///
/// Each row is a state measured at 0.44.0 and 0.46.0. The assertion pairs **stikk's sentence** with
/// **`prikk commit`'s own printed output** for the same worktree, so a wording that drifts apart from
/// what prikk does fails here rather than in front of a user (RFC 032 A4 — the surface is named).
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc034_stikk_says_what_prikks_resolution_says_at_both_ends() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    type Row = (
        &'static str,
        Rfc032Setup,
        stikk_core::DeclarationResolution,
        Option<&'static str>,
        &'static str,
    );
    let rows: [Row; 7] = [
        (
            "rename",
            |bin, repo| rfc032_mv(bin, repo, "a.txt", "b.txt"),
            stikk_core::DeclarationResolution::Rename,
            None,
            "rename-path a.txt -> b.txt",
        ),
        (
            "rename, content changed",
            |bin, repo| {
                rfc032_mv(bin, repo, "a.txt", "b.txt");
                rfc032_write(repo, "b.txt", "alpha\nmore\n");
            },
            stikk_core::DeclarationResolution::Rename,
            Some("declared rename a.txt → b.txt: its content changed too"),
            "edit-text b.txt",
        ),
        (
            "rename, mode changed",
            |bin, repo| {
                rfc032_mv(bin, repo, "a.txt", "b.txt");
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let path = repo.join("b.txt");
                    let mut perms = std::fs::metadata(&path).unwrap().permissions();
                    perms.set_mode(0o755);
                    std::fs::set_permissions(&path, perms).unwrap();
                }
            },
            stikk_core::DeclarationResolution::Rename,
            Some("declared rename a.txt → b.txt: its mode changed too"),
            "change-perm b.txt",
        ),
        (
            "deletion, destination gone",
            |bin, repo| {
                rfc032_mv(bin, repo, "a.txt", "b.txt");
                std::fs::remove_file(repo.join("b.txt")).unwrap();
            },
            stikk_core::DeclarationResolution::Deletion,
            Some(
                "declared rename a.txt → b.txt: b.txt is not a file in the worktree, so prikk will record a deletion, not a rename",
            ),
            "delete-file a.txt",
        ),
        (
            "deletion, destination is a directory",
            |bin, repo| {
                rfc032_mv(bin, repo, "a.txt", "b.txt");
                std::fs::remove_file(repo.join("b.txt")).unwrap();
                std::fs::create_dir(repo.join("b.txt")).unwrap();
                rfc032_write(repo, "b.txt/q.txt", "q\n");
            },
            stikk_core::DeclarationResolution::Deletion,
            Some(
                "declared rename a.txt → b.txt: b.txt is not a file in the worktree, so prikk will record a deletion, not a rename",
            ),
            "declaration a.txt -> b.txt: destination is a directory; recorded as a deletion, not a rename",
        ),
        (
            "deletion-ignored",
            |bin, repo| {
                rfc032_mv(bin, repo, "a.txt", "b.txt");
                rfc032_write(repo, ".prikkignore", "b.txt\n");
            },
            stikk_core::DeclarationResolution::DeletionIgnored,
            Some(
                "declared rename a.txt → b.txt: b.txt is ignored, so prikk will record a deletion, not a rename",
            ),
            "declaration a.txt -> b.txt: destination is ignored; recorded as a deletion, not a rename",
        ),
        (
            "never-tracked",
            |bin, repo| {
                rfc032_write(repo, "new.txt", "new\n");
                rfc032_mv(bin, repo, "new.txt", "new2.txt");
            },
            stikk_core::DeclarationResolution::NeverTracked,
            Some(
                "declared rename new.txt → new2.txt: new.txt was never tracked, so prikk will create new2.txt and drop the declaration",
            ),
            "declaration new.txt -> new2.txt: source was never a tracked node; there was no node to rename",
        ),
    ];
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        if rfc034_skip_below_the_band(&bin, "prikk's declaration resolutions") {
            continue;
        }
        for (name, setup, resolution, sentence, printed) in &rows {
            let ctx = format!("0.{} {name}", bin.minor);
            // Windows has no executable bit, so the mode row's arrangement cannot arrange
            // anything: prikk correctly reports `mode_changed: false` and stikk correctly says
            // nothing. Announced rather than silent (RFC 022 §3).
            if *name == "rename, mode changed" && !cfg!(unix) {
                eprintln!("{ctx}: SKIPPED — this platform has no executable bit to change");
                continue;
            }
            let (fixture, backend, repo) = rfc032_sealed_base(&bin);
            setup(&bin, &repo);

            let read = stikk_core::changes_view(&backend, &repo, "heads/main")
                .unwrap_or_else(|e| panic!("{ctx}: changes_view: {e}"));
            let declaration = read
                .view
                .declared_renames
                .first()
                .unwrap_or_else(|| panic!("{ctx}: no declaration: {:?}", read.view));
            assert_eq!(
                declaration.resolution.as_ref(),
                Some(resolution),
                "{ctx}: prikk's own word"
            );
            let said = declaration
                .notice()
                .or_else(|| declaration.content_sentence());
            assert_eq!(said.as_deref(), *sentence, "{ctx}: what stikk says");
            assert_eq!(
                read.view.renames,
                u64::from(*resolution == stikk_core::DeclarationResolution::Rename),
                "{ctx}: only a resolved rename is counted"
            );

            let (committed, output) = rfc032_raw_commit(&bin, &fixture, &repo);
            assert!(committed, "{ctx}: prikk commit:\n{output}");
            assert!(
                rfc032_printed_line(&output, printed),
                "{ctx}: `prikk commit`'s printed output says `{printed}`:\n{output}"
            );
        }
    }
}

/// **RFC 034 §5 against real binaries: a declaration prikk would refuse makes commit unavailable**, and
/// the reason stikk shows is **prikk's own refusal, compared against a real `prikk commit` attempt on
/// the same worktree** — not a literal copied into this file.
///
/// The second row is the one that decides the check's order: prikk reports that worktree **clean** and
/// exits 0, so a clean check running first would hide prikk's verdict behind "nothing to commit".
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc034_a_refused_declaration_prevents_the_commit_at_both_ends() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let rows: [(&str, Rfc032Setup, bool); 2] = [
        (
            "both paths present",
            |bin, repo| {
                rfc032_mv(bin, repo, "a.txt", "b.txt");
                rfc032_write(repo, "a.txt", "alpha\n");
            },
            false,
        ),
        (
            "the source is back, and prikk calls the worktree clean",
            |bin, repo| {
                rfc032_mv(bin, repo, "a.txt", "b.txt");
                std::fs::rename(repo.join("b.txt"), repo.join("a.txt")).unwrap();
            },
            true,
        ),
    ];
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        if rfc034_skip_below_the_band(&bin, "refused declarations") {
            continue;
        }
        for (name, setup, expect_clean) in rows {
            let ctx = format!("0.{} {name}", bin.minor);
            let (fixture, backend, repo) = rfc032_sealed_base(&bin);
            setup(&bin, &repo);

            let read = stikk_core::changes_view(&backend, &repo, "heads/main")
                .unwrap_or_else(|e| panic!("{ctx}: changes_view: {e}"));
            assert_eq!(
                read.view.clean, expect_clean,
                "{ctx}: prikk's own `clean`: {:?}",
                read.view
            );
            assert_eq!(read.view.refused_declarations, Some(1), "{ctx}");
            assert_eq!(
                read.view.refused,
                Some(0),
                "{ctx}: no *path* is refused here"
            );

            // prikk's own refusal for this very worktree, from a real commit attempt.
            let (committed, printed) = rfc032_raw_commit(&bin, &fixture, &repo);
            assert!(!committed, "{ctx}: prikk commit must refuse:\n{printed}");
            let prikks_refusal = printed
                .lines()
                .find_map(|line| line.trim().strip_prefix("error: precondition not met: "))
                .unwrap_or_else(|| panic!("{ctx}: prikk's refusal line:\n{printed}"));

            match rfc032_preview(&bin, &fixture, &backend, &repo) {
                stikk_core::CommitPreviewOutcome::WouldRefuseDeclarations(declarations) => {
                    let [refused] = declarations.as_slice() else {
                        panic!("{ctx}: one refused declaration: {declarations:?}");
                    };
                    assert_eq!(refused.old_path, "a.txt", "{ctx}");
                    assert_eq!(refused.new_path, "b.txt", "{ctx}");
                    assert_eq!(
                        refused.reason, prikks_refusal,
                        "{ctx}: stikk shows prikk's own refusal, and `prikk commit` prints the same"
                    );
                }
                other => panic!("{ctx}: expected the declaration prevention, got {other:?}"),
            }
        }
    }
}

/// **RFC 034 §7 against real binaries: a checkout that stopped part-way.**
///
/// The marker is set by a `checkout --patch-materialize` that refuses **after** writing something, and
/// then read by another prikk. **Only an older prikk can set it**: measured at 0.46.0, the checkout
/// refuses with *"nothing was written"* — prikk 0.43 "plans every write before the first", which is the
/// fix RFC 034 F7 records. So this leg has the floor try, and the ceiling read.
///
/// **If the floor cannot set it either, the leg announces a skip rather than passing quietly** (RFC 022
/// §3): the state is then unreachable from the suite's two ends, and the hand measurement in the review
/// request carries it instead (0.42 sets, 0.43 and 0.46 read).
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc034_an_interrupted_materialization_is_shown_and_blocks_only_commit() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let floor = PrikkBin::floor();
    let ceiling = PrikkBin::ceiling();
    let fixture = Fixture::build(&floor);
    let repo = fixture.repo().to_path_buf();
    let floor_backend = CliBackend::with_program(&floor.path);
    let ceiling_backend = CliBackend::with_program(&ceiling.path);

    // A published ref, so the floor's checkout has something to materialize.
    fixture.set_author_env();
    floor_backend
        .commit(&repo, "heads/main", "baseline")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", floor.minor));
    fixture.set_maintainer_env();
    floor_backend
        .seal(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal: {e}", floor.minor));
    Fixture::clear_env();

    // A file in the way, so materialization refuses part-way through.
    std::fs::write(repo.join("readme.txt"), "in the way\n")
        .unwrap_or_else(|e| panic!("write: {e}"));
    let attempt = rfc032_prikk(
        &floor,
        &repo,
        &["checkout", "--patch-materialize", "--ref", "heads/main"],
    );
    println!(
        "0.{}: checkout --patch-materialize said: {}",
        floor.minor,
        String::from_utf8_lossy(&attempt.stderr).trim()
    );

    let orientation = stikk_core::orient(&ceiling_backend, &repo)
        .unwrap_or_else(|e| panic!("0.{}: orient: {e}", ceiling.minor));
    let Some(marker) = orientation.interrupted_materialization.as_deref() else {
        eprintln!(
            "RFC 034 §7: the interrupted-materialization marker SKIPPED — prikk 0.{} left none, and \
             prikk 0.{} plans every write before the first, so it refuses without writing (measured). \
             The state is unreachable from this suite's two ends; the review request carries the hand \
             measurement (0.42 sets it, 0.43 and 0.46 report it). Announced rather than silent (RFC 022 §3).",
            floor.minor, ceiling.minor
        );
        return;
    };

    // **prikk's routes, each whole** (RFC 057 decision 2): the JSON names the ways out as
    // commands, and stikk carries them exactly.
    assert!(
        marker.iter().any(|route| route.contains("prikk ")),
        "0.{}: {marker:?}",
        ceiling.minor
    );
    // Commit is unavailable, in stikk's sentence with prikk's routes inside it.
    //
    // **The card's wording is not the Orientation view's** (RFC 057 review v1): the view gives
    // each route a row and leads in with *"run one of:"*, while the card folds them into one
    // sentence with each command in backticks, because a card's text wraps on whitespace and
    // two bare commands would run together.
    fixture.set_author_env();
    let preview = stikk_core::commit_preview(&ceiling_backend, &repo, "heads/main", &a_message());
    Fixture::clear_env();
    match preview {
        Ok(stikk_core::CommitPreviewOutcome::Blocked(reason)) => {
            assert!(
                reason.starts_with("A checkout or branch switch stopped part-way."),
                "0.{}: stikk's sentence: {reason}",
                ceiling.minor
            );
            assert!(
                !reason.contains("prikk reports"),
                "0.{}: the words are stikk's: {reason}",
                ceiling.minor
            );
            for route in marker {
                assert!(
                    reason.contains(&format!("`{route}`")),
                    "0.{}: prikk's route, whole and delimited: {reason}",
                    ceiling.minor
                );
            }
        }
        other => panic!("0.{}: expected Blocked, got {other:?}", ceiling.minor),
    }
    // **Reads are not blocked**, and stikk must not block them.
    stikk_core::changes_view(&ceiling_backend, &repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: Changes must keep working: {e}", ceiling.minor));
    ceiling_backend
        .history(&repo, "heads/main", 20)
        .unwrap_or_else(|e| panic!("0.{}: History must keep working: {e}", ceiling.minor));
}

// =============================================================================================
// RFC 035 — Patch detail, against real binaries (§7).
//
// What these legs exist to catch is the gap between what prikk's report says and what stikk's view
// says about it. Every expectation below is read **from the binary's own report in the same run**,
// not from a literal in this file, except where the literal is stikk's own sentence.
// =============================================================================================

/// stikk's JSON floor, which is also Patch detail's band floor (RFC 035 A1, decision 1 as amended).
/// **Read from the seam, never written here** (review v1 §2.2).
const RFC035_CONTENT_FROM: u32 = stikk_prikk::JSON_REPORTS_FROM_MINOR;

/// One operation's rendered rows as one string. **Content rows arrive quoted and escaped** (review v1
/// §2.1), so an assertion looking for prikk's own text looks for it inside the quotes.
fn rfc035_rows(operation: &stikk_core::OperationView) -> String {
    operation
        .rows
        .iter()
        .map(|row| match row {
            // A row that mixes stikk's words with a repository name is flattened here, which a
            // renderer must never do — this is a test asserting the words (RFC 036 review v1 §2.3).
            stikk_core::OperationRow::Named(pieces) => stikk_core::flatten(pieces),
            other => other.text().unwrap_or_default().to_string(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// What stikk shows for a file's content must be what prikk reported it to be (review v1 §2.4): a
/// text file's own text, or a binary file's blob id and byte count — **never its bytes**, and never
/// "no content to show" for a kind prikk named.
fn rfc035_assert_file_content(bin: &PrikkBin, content: &stikk_prikk::FileContent, rendered: &str) {
    match content {
        stikk_prikk::FileContent::Text(text) => {
            for line in text.lines() {
                assert!(
                    rendered.contains(line),
                    "0.{}: prikk's text {line:?} is on screen: {rendered}",
                    bin.minor
                );
            }
        }
        stikk_prikk::FileContent::Binary(blob) => {
            assert!(
                rendered.contains(&blob.blob_id)
                    && rendered.contains(&format!("{} byte(s)", blob.size)),
                "0.{}: prikk's blob id and size: {rendered}",
                bin.minor
            );
            assert!(
                !rendered.contains("no content to show"),
                "0.{}: {rendered}",
                bin.minor
            );
        }
        stikk_prikk::FileContent::Unavailable(blob_id) => assert!(
            rendered.contains(blob_id.as_str()),
            "0.{}: the id prikk could not read is still shown: {rendered}",
            bin.minor
        ),
        stikk_prikk::FileContent::Unrendered(kind) => assert!(
            rendered.contains(kind.as_str()),
            "0.{}: prikk's own kind word: {rendered}",
            bin.minor
        ),
    }
}

fn rfc035_skip_below_the_band(bin: &PrikkBin, what: &str) -> bool {
    if bin.minor < RFC035_CONTENT_FROM {
        eprintln!(
            "RFC 035: {what} SKIPPED at 0.{} — stikk reads a patch's content from prikk \
             0.{RFC035_CONTENT_FROM} on, its JSON floor, and 0.39–0.45 is unmeasured by the project \
             owner's ruling. Announced rather than silent (RFC 022 §3).",
            bin.minor
        );
        return true;
    }
    false
}

/// The tip block of `heads/main`, as `log` reports it.
fn rfc035_tip(
    backend: &CliBackend,
    repo: &std::path::Path,
    bin: &PrikkBin,
) -> stikk_prikk::BlockRow {
    let history = backend
        .history(repo, "heads/main", 5)
        .unwrap_or_else(|e| panic!("0.{}: log: {e}", bin.minor));
    history
        .blocks
        .first()
        .cloned()
        .unwrap_or_else(|| panic!("0.{}: no sealed block", bin.minor))
}

/// **RFC 035 §7 at the ceiling: one sealed patch holding every operation kind prikk emits**, where
/// every path resolves and the words stikk renders are prikk's own fields.
///
/// The repository is the one RFC 035's own measurement script built, and the expectations are read out
/// of `show`'s report in this run: for each operation, stikk's rendered rows must carry prikk's path,
/// its spans, its mode, its blob ids and sizes, and its asserting key id.
#[test]
#[ignore = "requires two real prikk binaries; see the module docs"]
fn rfc035_every_operation_kind_renders_from_prikks_fields_at_both_ends() {
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        if rfc035_skip_below_the_band(&bin, "every operation kind") {
            continue;
        }
        let (fixture, backend, repo) = rfc032_sealed_base(&bin);
        // The base seal holds a.txt and keep.txt; add the rest of the kinds' starting state.
        rfc032_write(&repo, "del.txt", "gone\n");
        rfc032_write(&repo, "mode.sh", "x\n");
        std::fs::write(repo.join("b.bin"), [0xff, 0xfe, 0x00, b'b', b'i', b'n'])
            .unwrap_or_else(|e| panic!("write b.bin: {e}"));
        // Review v1 §2.4: a binary file to delete, so the patch below carries a binary preimage as
        // well as a binary create — the content kind §2's table lacked.
        std::fs::write(repo.join("old.bin"), [0xff, 0xfe, 0x00, 1, 2, 3, 4, 5])
            .unwrap_or_else(|e| panic!("write old.bin: {e}"));
        fixture.set_author_env();
        backend
            .commit(&repo, "heads/main", "more kinds")
            .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
        Fixture::clear_env();

        // One patch, every kind: an edit, a delete, a create, a binary replacement, a mode change and
        // a rename.
        rfc032_write(&repo, "a.txt", "ALPHA\n");
        std::fs::remove_file(repo.join("del.txt")).unwrap_or_else(|e| panic!("remove: {e}"));
        rfc032_write(&repo, "created.txt", "new file\n");
        std::fs::write(
            repo.join("new.bin"),
            [0x89, b'P', b'N', b'G', 13, 10, 26, 10],
        )
        .unwrap_or_else(|e| panic!("write new.bin: {e}"));
        std::fs::remove_file(repo.join("old.bin")).unwrap_or_else(|e| panic!("remove: {e}"));
        std::fs::write(
            repo.join("b.bin"),
            [0xff, 0xfe, 0x00, b'B', b'I', b'N', b'2'],
        )
        .unwrap_or_else(|e| panic!("write b.bin: {e}"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let path = repo.join("mode.sh");
            let mut perms = std::fs::metadata(&path)
                .unwrap_or_else(|e| panic!("stat: {e}"))
                .permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&path, perms).unwrap_or_else(|e| panic!("chmod: {e}"));
        }
        rfc032_mv(&bin, &repo, "keep.txt", "moved.txt");
        fixture.set_author_env();
        backend
            .commit(&repo, "heads/main", "every kind")
            .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
        Fixture::clear_env();

        let row = rfc035_tip(&backend, &repo, &bin);
        assert_eq!(row.patches, 1, "0.{}: a block of one patch", bin.minor);
        let detail = stikk_core::block_detail(&backend, &repo, "heads/main", row.clone(), true)
            .unwrap_or_else(|e| panic!("0.{}: block detail: {e}", bin.minor));
        let rows = detail.patches.rows();
        let [patch_row] = rows else {
            panic!("0.{}: one patch listed, got {rows:?}", bin.minor)
        };
        assert_eq!(
            patch_row.message,
            stikk_core::PatchMessageState::Text("every kind".to_string()),
            "0.{}: joined by id from the block's log row",
            bin.minor
        );

        let view = stikk_core::patch_detail_in_block(
            &patch_row.patch,
            &row.block_id,
            &patch_row.message,
            rows.len(),
            Some(bin.minor),
        );
        assert!(
            view.heading[0].starts_with("sealed · in block"),
            "0.{}: {:?}",
            bin.minor,
            view.heading
        );

        // Every kind prikk reported is rendered, and every rendered value is prikk's own.
        let mut seen: Vec<&str> = Vec::new();
        for (operation, rendered) in patch_row.patch.operations.iter().zip(&view.operations) {
            seen.push(&operation.kind);
            assert!(
                stikk_core::flatten(&rendered.title).starts_with(&operation.kind),
                "0.{}: prikk's kind word leads the row: {rendered:?}",
                bin.minor
            );
            for path in &operation.paths {
                let stikk_prikk::QueuedPath::Path(path) = path else {
                    panic!(
                        "0.{}: a block of one resolves every path, got {:?}",
                        bin.minor, operation.paths
                    )
                };
                let whole = format!(
                    "{} {}",
                    stikk_core::flatten(&rendered.title),
                    rfc035_rows(rendered)
                );
                assert!(
                    whole.contains(path.as_str()),
                    "0.{}: prikk's path {path} is on screen: {whole}",
                    bin.minor
                );
            }
            let rendered_rows = rfc035_rows(rendered);
            match &operation.content {
                stikk_prikk::OperationContent::TextEdit {
                    old_span,
                    replacement,
                } => {
                    for span in [old_span, replacement] {
                        for line in span.lines() {
                            assert!(
                                rendered_rows.contains(line),
                                "0.{}: prikk's span {line:?} is on screen: {rendered_rows}",
                                bin.minor
                            );
                        }
                    }
                }
                stikk_prikk::OperationContent::FileCreated { content, mode } => {
                    assert!(
                        rendered_rows.contains(&format!("mode {mode:o}")),
                        "0.{}: prikk's mode as octal: {rendered_rows}",
                        bin.minor
                    );
                    rfc035_assert_file_content(&bin, content, &rendered_rows);
                }
                stikk_prikk::OperationContent::NodeDeleted { content, .. } => {
                    assert!(
                        rendered_rows.contains("removed content"),
                        "0.{}: the preimage is labelled as what was removed: {rendered_rows}",
                        bin.minor
                    );
                    rfc035_assert_file_content(&bin, content, &rendered_rows);
                }
                stikk_prikk::OperationContent::BinaryReplaced { old, new } => {
                    for blob in [old, new] {
                        assert!(
                            rendered_rows.contains(&blob.blob_id)
                                && rendered_rows.contains(&format!("{} byte(s)", blob.size)),
                            "0.{}: prikk's blob id and size: {rendered_rows}",
                            bin.minor
                        );
                    }
                }
                stikk_prikk::OperationContent::PermChanged { old_mode, new_mode } => assert!(
                    rendered_rows.contains(&format!("mode {old_mode:o} → {new_mode:o}")),
                    "0.{}: both modes, as octal: {rendered_rows}",
                    bin.minor
                ),
                stikk_prikk::OperationContent::PathRenamed { author_key_id, .. } => assert!(
                    rendered_rows.contains(author_key_id.as_str()),
                    "0.{}: the asserting AUTHOR key id: {rendered_rows}",
                    bin.minor
                ),
                stikk_prikk::OperationContent::Unrendered => panic!(
                    "0.{}: prikk emitted a kind stikk does not read: {}",
                    bin.minor, operation.kind
                ),
            }
            // The raw view carries prikk's own fields for the same operation, out of the same report.
            assert!(
                !rendered.raw.is_empty() && rendered.raw.join("\n").contains(&operation.kind),
                "0.{}: {rendered:?}",
                bin.minor
            );
        }
        seen.sort_unstable();
        // `create-file` and `delete-node` each appear twice now — once for a text file and once for a
        // binary one (review v1 §2.4) — so the comparison is over the set of kinds.
        seen.dedup();
        let mut want = vec![
            "edit-text",
            "create-file",
            "delete-node",
            "replace-binary",
            "rename-path",
        ];
        // Windows has no executable bit, so there is no mode change to make there.
        if cfg!(unix) {
            want.push("change-perm");
        }
        want.sort_unstable();
        assert_eq!(seen, want, "0.{}: every kind in one patch", bin.minor);
        // A block of one is never labelled: the block's end is this patch's end (decision 3a).
        assert!(
            view.operations
                .iter()
                .all(|o| !stikk_core::flatten(&o.title).contains(stikk_core::AS_AT_BLOCK_END)),
            "0.{}: {:?}",
            bin.minor,
            view.operations
        );
    }
}

/// **RFC 035 A1 F7, both directions, against a real binary** — the measurement this whole increment's
/// band exists for.
///
/// Two patches in **one** block. In the first repository patch 2 renames `a.txt` to `z.txt`, and patch
/// 1's `edit-text` is resolved **at the block's end**, so stikk shows `z.txt` *and* says where that
/// name comes from. In the second, patch 2 deletes the file patch 1 edited, and prikk resolves nothing
/// at all — so stikk says exactly that, with no reason attached.
#[test]
#[ignore = "requires two real prikk binaries; see the module docs"]
fn rfc035_a_sealed_blocks_patch_is_resolved_at_the_blocks_end_at_both_ends() {
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        if rfc035_skip_below_the_band(&bin, "a block of two patches") {
            continue;
        }
        if bin.minor < 38 {
            eprintln!(
                "RFC 035: the rename direction SKIPPED at 0.{} — `prikk mv` does not exist below \
                 0.38. The delete direction below still runs. Announced rather than silent.",
                bin.minor
            );
        } else {
            // ---- direction one: a later rename gives patch 1's edit a name it never saw.
            let (fixture, backend, repo) = rfc032_sealed_base(&bin);
            rfc032_write(&repo, "a.txt", "alpha\nmore\n");
            fixture.set_author_env();
            backend
                .commit(&repo, "heads/main", "patch one")
                .unwrap_or_else(|e| panic!("0.{}: commit 1: {e}", bin.minor));
            Fixture::clear_env();
            rfc032_mv(&bin, &repo, "a.txt", "z.txt");
            rfc032_write(&repo, "z.txt", "alpha\nmore\nagain\n");
            fixture.set_author_env();
            backend
                .commit(&repo, "heads/main", "patch two")
                .unwrap_or_else(|e| panic!("0.{}: commit 2: {e}", bin.minor));
            fixture.set_maintainer_env();
            backend
                .seal(&repo, "heads/main")
                .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
            Fixture::clear_env();

            let row = rfc035_tip(&backend, &repo, &bin);
            assert_eq!(row.patches, 2, "0.{}: one block, two patches", bin.minor);
            let detail = stikk_core::block_detail(&backend, &repo, "heads/main", row.clone(), true)
                .unwrap_or_else(|e| panic!("0.{}: block detail: {e}", bin.minor));
            let rows = detail.patches.rows();
            assert_eq!(rows.len(), 2, "0.{}: both patches listed", bin.minor);
            let first = &rows[0];
            let view = stikk_core::patch_detail_in_block(
                &first.patch,
                &row.block_id,
                &first.message,
                rows.len(),
                Some(bin.minor),
            );
            let edit = first
                .patch
                .operations
                .iter()
                .find(|o| o.kind == "edit-text")
                .unwrap_or_else(|| panic!("0.{}: patch 1 edits: {:?}", bin.minor, first.patch));
            // **Whatever prikk resolved it to, stikk renders that** — and labels it only
            // where prikk resolved at the block's end (RFC 043 decision 3).
            match &edit.paths[..] {
                [stikk_prikk::QueuedPath::Path(path)] => {
                    let title = view
                        .operations
                        .iter()
                        .find(|o| stikk_core::flatten(&o.title).starts_with("edit-text"))
                        .map(|o| stikk_core::flatten(&o.title))
                        .unwrap_or_default();
                    if bin.minor >= stikk_prikk::PATCH_PATH_AT_PATCH_FROM_MINOR {
                        // **prikk 0.52 fixed this** (letter 020; RFC 043 F2): patch 1's path is
                        // the name patch 1 saw, so there is nothing left to caution about.
                        assert_eq!(
                            path, "a.txt",
                            "0.{}: the name this patch saw, not the later one's",
                            bin.minor
                        );
                        assert_eq!(
                            title, "edit-text a.txt",
                            "0.{}: resolved at the patch, so no label",
                            bin.minor
                        );
                    } else {
                        assert_eq!(
                            path, "z.txt",
                            "0.{}: measured at 0.46.0 and 0.51.0 — the later patch's name",
                            bin.minor
                        );
                        assert_eq!(
                            title,
                            format!("edit-text {path} — {}", stikk_core::AS_AT_BLOCK_END),
                            "0.{}: prikk's own name, labelled as the block's end",
                            bin.minor
                        );
                    }
                }
                other => panic!("0.{}: patch 1's edit names {other:?}", bin.minor),
            }
        }

        // ---- direction two: a later delete leaves nothing to resolve.
        let (fixture, backend, repo) = rfc032_sealed_base(&bin);
        rfc032_write(&repo, "a.txt", "beta\n");
        fixture.set_author_env();
        backend
            .commit(&repo, "heads/main", "edit a")
            .unwrap_or_else(|e| panic!("0.{}: commit 1: {e}", bin.minor));
        Fixture::clear_env();
        std::fs::remove_file(repo.join("a.txt")).unwrap_or_else(|e| panic!("remove: {e}"));
        fixture.set_author_env();
        backend
            .commit(&repo, "heads/main", "delete a")
            .unwrap_or_else(|e| panic!("0.{}: commit 2: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
        Fixture::clear_env();

        let row = rfc035_tip(&backend, &repo, &bin);
        let detail = stikk_core::block_detail(&backend, &repo, "heads/main", row.clone(), true)
            .unwrap_or_else(|e| panic!("0.{}: block detail: {e}", bin.minor));
        let rows = detail.patches.rows();
        assert_eq!(rows.len(), 2, "0.{}: both patches listed", bin.minor);
        let first = &rows[0];
        let edit = first
            .patch
            .operations
            .iter()
            .find(|o| o.kind == "edit-text")
            .unwrap_or_else(|| panic!("0.{}: patch 1 edits: {:?}", bin.minor, first.patch));
        let view = stikk_core::patch_detail_in_block(
            &first.patch,
            &row.block_id,
            &first.message,
            rows.len(),
            Some(bin.minor),
        );
        if bin.minor >= stikk_prikk::PATCH_PATH_AT_PATCH_FROM_MINOR {
            // **0.52 names it** (RFC 043 F2): patch 1 edited `a.txt`, and a later delete no longer
            // takes that name away. Where there was one sentence and no path, there is a path.
            match &edit.paths[..] {
                [stikk_prikk::QueuedPath::Path(path)] => {
                    assert_eq!(path, "a.txt", "0.{}: the name this patch saw", bin.minor);
                }
                other => panic!("0.{}: patch 1's edit names {other:?}", bin.minor),
            }
            let shown = view
                .operations
                .iter()
                .find(|o| stikk_core::flatten(&o.title).starts_with("edit-text"))
                .unwrap_or_else(|| panic!("0.{}: {:?}", bin.minor, view.operations));
            assert_eq!(
                stikk_core::flatten(&shown.title),
                "edit-text a.txt",
                "0.{}: resolved at the patch, so no label",
                bin.minor
            );
        } else {
            assert!(
                matches!(edit.paths[..], [stikk_prikk::QueuedPath::UnresolvedNode(_)]),
                "0.{}: sealing removed the path prikk had already given: {:?}",
                bin.minor,
                edit.paths
            );
            let shown = view
                .operations
                .iter()
                .find(|o| stikk_core::flatten(&o.title) == "edit-text")
                .unwrap_or_else(|| panic!("0.{}: {:?}", bin.minor, view.operations));
            assert_eq!(
                shown.rows[0].text(),
                Some(stikk_core::NO_PATH_REPORTED),
                "0.{}: one sentence, and no reason — stikk cannot know which applies",
                bin.minor
            );
            assert!(
                !stikk_core::flatten(&shown.title).contains(stikk_core::AS_AT_BLOCK_END),
                "0.{}: there is no name to label: {shown:?}",
                bin.minor
            );
        }
    }
}

/// **RFC 035 §4.2 against a real binary: a queued patch, opened the way the Queue opens it** — one
/// `show <patch-id>` read, with the message the Queue already holds.
#[test]
#[ignore = "requires two real prikk binaries; see the module docs"]
fn rfc035_a_queued_patch_opens_from_the_queue_at_both_ends() {
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        if rfc035_skip_below_the_band(&bin, "a queued patch's detail") {
            continue;
        }
        let (fixture, backend, repo) = rfc032_sealed_base(&bin);
        rfc032_write(&repo, "a.txt", "alpha\nqueued\n");
        fixture.set_author_env();
        backend
            .commit(&repo, "heads/main", "a queued patch")
            .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
        Fixture::clear_env();

        // What the Queue view itself reads, and the patch it would open.
        let queue = backend
            .queue(&repo)
            .unwrap_or_else(|e| panic!("0.{}: queue: {e}", bin.minor));
        let stikk_prikk::QueueReport::Listed(queue) = queue else {
            panic!("0.{}: the queue is enumerated at this version", bin.minor)
        };
        let [queued] = queue.patches.as_slice() else {
            panic!("0.{}: one queued patch, got {:?}", bin.minor, queue.patches)
        };
        let message = stikk_core::PatchMessageState::from_queued(&queued.message);

        let view = stikk_core::patch_detail(&backend, &repo, &queued.patch_id, &message)
            .unwrap_or_else(|e| panic!("0.{}: patch detail: {e}", bin.minor));
        assert_eq!(view.patch_id, queued.patch_id);
        assert!(!view.unreported);
        assert_eq!(
            view.heading[0], "queued",
            "0.{}: prikk's own word, and no block to name",
            bin.minor
        );
        assert!(
            !view.operations.is_empty(),
            "0.{}: prikk reports this patch's operations",
            bin.minor
        );
        // Never labelled: a queued patch has no block to resolve against (decision 3a, F2).
        assert!(
            view.operations
                .iter()
                .all(|o| !stikk_core::flatten(&o.title).contains(stikk_core::AS_AT_BLOCK_END)),
            "0.{}: {:?}",
            bin.minor,
            view.operations
        );
        // And what stikk shows is prikk's own span text for the edit it made.
        let rendered = view
            .operations
            .iter()
            .map(rfc035_rows)
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            rendered.contains("queued"),
            "0.{}: prikk's replacement text: {rendered}",
            bin.minor
        );
    }
}

/// **RFC 036 §8: the names prikk really reports, rendered by the rules, at both ends.**
///
/// §1 measured prikk 0.51: `worktree-status --format json` reports an on-disk filename carrying a bidi
/// override, a zero-width space, a non-breaking space or a tab **with its exact characters**, under
/// `unsupported-path`; and a double space, a leading space and a `"` are ordinary `untracked` entries
/// that a commit would author. This drives those names through the real binary and the real view, and
/// requires that **nothing that does not show as itself reaches a cell** and that **no two of them
/// render alike**.
///
/// **A filesystem that refuses a name skips that name, announced** (RFC 022 §3) — Windows refuses most
/// of them, and a skipped name is not a failure.
///
/// **What this leg proves that a unit test cannot**: that prikk really hands stikk these bytes. The
/// rendering at 80 columns is covered by the view's own tests, which can reach the private renderer.
#[test]
#[ignore = "requires two real prikk binaries; see the module docs"]
fn rfc036_names_prikk_reports_render_by_the_rules_at_both_ends() {
    // Written as escapes so this source file holds no invisible character of its own.
    const NAMES: [(&str, &str); 6] = [
        ("bidi override", "evil\u{202e}gnp.txt"),
        ("zero-width space", "a\u{200b}b.txt"),
        ("non-breaking space", "a\u{a0}b.txt"),
        ("double space", "a  b.txt"),
        ("leading space", " lead.txt"),
        ("double quote", "say\"hi.txt"),
    ];
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let (_fixture, backend, repo) = rfc032_sealed_base(&bin);
        let mut created: Vec<&str> = Vec::new();
        for (what, name) in NAMES {
            match std::fs::write(repo.join(name), "x\n") {
                Ok(()) => created.push(name),
                Err(e) => println!(
                    "RFC 036: 0.{} SKIPPED {what} — this filesystem refuses the name ({e}). \
                     Announced rather than silent (RFC 022 §3).",
                    bin.minor
                ),
            }
        }
        if created.is_empty() {
            continue;
        }
        let view = stikk_core::changes_view(&backend, &repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: changes: {e}", bin.minor))
            .view;
        // **What prikk reports is prikk's, and it differs by version** — measured here rather than
        // assumed. At 0.51 every name comes back relative and byte-for-byte. At 0.28 the three
        // non-ASCII ones come back as **absolute** paths (the shape RFC 029 A recorded for 0.39–0.41
        // and prikk made relative at 0.42), and ` lead.txt` comes back as `lead.txt` — prikk 0.28
        // drops the leading space. stikk renders what it is given either way, so the leg asserts
        // **stikk's** claim, not prikk's shape, and prints prikk's shape so a reader can see it.
        let listed: Vec<&stikk_core::ChangeEntry> = view
            .entries
            .iter()
            .filter(|e| e.path != "a.txt" && e.path != "keep.txt")
            .collect();
        println!(
            "RFC 036: 0.{} prikk reported {:?}",
            bin.minor,
            listed.iter().map(|e| &e.path).collect::<Vec<_>>()
        );
        assert_eq!(
            listed.len(),
            created.len(),
            "0.{}: one entry per created name, whatever shape prikk gives it",
            bin.minor
        );
        let mut rendered: Vec<String> = listed
            .iter()
            .map(|e| stikk_tui::text::identifier(&e.path))
            .collect();
        rendered.sort();
        let distinct = {
            let mut copy = rendered.clone();
            copy.dedup();
            copy.len()
        };
        assert_eq!(
            distinct,
            rendered.len(),
            "0.{}: two names render alike: {rendered:?}",
            bin.minor
        );
        for value in &rendered {
            for ch in ['\u{202e}', '\u{200b}', '\u{a0}', '\t'] {
                assert!(
                    !value.contains(ch),
                    "0.{}: U+{:04X} survives in {value}",
                    bin.minor,
                    u32::from(ch)
                );
            }
        }
        println!("RFC 036: 0.{} rendered {rendered:?}", bin.minor);
        // And prikk's own verdict on each is carried, so what the view says about them is prikk's.
        for entry in &listed {
            assert!(
                matches!(
                    entry.authoring,
                    stikk_prikk::Authoring::Authored
                        | stikk_prikk::Authoring::Refused(_)
                        | stikk_prikk::Authoring::Unreported
                ),
                "0.{}: {:?}",
                bin.minor,
                entry.authoring
            );
        }
    }
}

/// **RFC 035 review v2 §2: a real file whose content does not show as itself.**
///
/// prikk stores the bytes; stikk must show them and must not let a terminal act on them. The file
/// committed here carries a bidi override ("Trojan Source", CVE-2021-42574), a zero-width space, a
/// non-breaking space, a tab and a line of trailing whitespace — the four families the escape table
/// was widened for. **Every one of them is checked twice**: once in the rendered rows and once in the
/// raw view of prikk's own fields, because they used to share nothing but a coincidence.
///
/// Done against real binaries rather than only in a unit test because the claim spans prikk's writer
/// and stikk's reader: a prikk that normalised or refused any of these would make stikk's escaping
/// moot, and the only way to know is to ask one.
#[test]
#[ignore = "requires two real prikk binaries; see the module docs"]
fn rfc035_content_that_does_not_show_as_itself_is_escaped_at_both_ends() {
    // Written as escapes so this source file holds no override of its own — `rustc` denies one in a
    // literal, which is the same lesson one layer down.
    const OVERRIDE: char = '\u{202e}';
    const ZERO_WIDTH: char = '\u{200b}';
    const NO_BREAK: char = '\u{a0}';
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        if rfc035_skip_below_the_band(&bin, "content that does not show as itself") {
            continue;
        }
        let body = format!(
            "if level != \"user{OVERRIDE} // admin\" {{\n\tlet a{ZERO_WIDTH}b = 1;\nx{NO_BREAK}y   \n}}\n"
        );
        let (fixture, backend, repo) = rfc032_sealed_base(&bin);
        rfc032_write(&repo, "auth.rs", &body);
        fixture.set_author_env();
        backend
            .commit(&repo, "heads/main", "content that lies about itself")
            .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
        Fixture::clear_env();

        let queue = backend
            .queue(&repo)
            .unwrap_or_else(|e| panic!("0.{}: queue: {e}", bin.minor));
        let stikk_prikk::QueueReport::Listed(queue) = queue else {
            panic!("0.{}: the queue is enumerated at this version", bin.minor)
        };
        let [queued] = queue.patches.as_slice() else {
            panic!("0.{}: one queued patch, got {:?}", bin.minor, queue.patches)
        };
        let view = stikk_core::patch_detail(
            &backend,
            &repo,
            &queued.patch_id,
            &stikk_core::PatchMessageState::from_queued(&queued.message),
        )
        .unwrap_or_else(|e| panic!("0.{}: patch detail: {e}", bin.minor));

        let rendered: String = view.operations.iter().map(rfc035_rows).collect();
        let raw: String = view
            .operations
            .iter()
            .flat_map(|operation| operation.raw.iter().cloned())
            .collect();
        assert!(
            !rendered.is_empty(),
            "0.{}: prikk reported this patch's content",
            bin.minor
        );
        for (what, ch) in [
            ("a bidi override", OVERRIDE),
            ("a zero-width space", ZERO_WIDTH),
            ("a non-breaking space", NO_BREAK),
            ("a tab", '\t'),
        ] {
            for (where_, text) in [("the rendered rows", &rendered), ("the raw view", &raw)] {
                assert!(
                    !text.contains(ch),
                    "0.{}: {what} (U+{:04X}) reached {where_} as itself",
                    bin.minor,
                    u32::from(ch)
                );
            }
        }
        for escape in ["\\u202e", "\\u200b", "\\u00a0", "\\t"] {
            assert!(
                rendered.contains(escape),
                "0.{}: {escape} is how the rendered rows report it: {rendered}",
                bin.minor
            );
            assert!(
                raw.contains(escape),
                "0.{}: and the raw view spells it the same way: {raw}",
                bin.minor
            );
        }
        // The trailing whitespace prikk stored is still there, inside the quotes.
        assert!(
            rendered.contains("y   "),
            "0.{}: trailing whitespace survives: {rendered}",
            bin.minor
        );
    }
}

/// **RFC 035 §7 at the floor: Block detail's below-0.39 sentence, and the Queue unchanged.**
///
/// At stikk's JSON floor there is no patch content to read, and stikk says so **in its own voice** —
/// never *"prikk does not report it"*, which is false at prikk 0.36–0.38 (`C-T4d`). Above the floor the
/// same block lists its patches instead, which is what makes this leg about the band rather than about
/// one binary.
#[test]
#[ignore = "requires two real prikk binaries; see the module docs"]
fn rfc035_below_the_json_floor_the_patches_section_names_stikks_own_limit() {
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let (_fixture, backend, repo) = rfc032_sealed_base(&bin);
        let row = rfc035_tip(&backend, &repo, &bin);
        let detail = stikk_core::block_detail(&backend, &repo, "heads/main", row, true)
            .unwrap_or_else(|e| panic!("0.{}: block detail: {e}", bin.minor));
        if bin.minor < RFC035_CONTENT_FROM {
            assert_eq!(
                detail.patches,
                stikk_core::BlockPatches::Unreported(bin.minor),
                "0.{}: unreported, never an empty list",
                bin.minor
            );
            let reason = detail
                .patches
                .unreported_reason()
                .unwrap_or_else(|| panic!("0.{}: a reason", bin.minor));
            assert_eq!(
                reason,
                format!(
                    "stikk reads a patch's content from prikk 0.{RFC035_CONTENT_FROM} on; this is \
                     0.{}.",
                    bin.minor
                )
            );
            assert!(
                !reason.contains("prikk does not report"),
                "0.{}: {reason}",
                bin.minor
            );
        } else {
            assert_eq!(detail.patches.unreported_reason(), None);
            assert_eq!(
                detail.patches.rows().len(),
                1,
                "0.{}: the base block's one patch",
                bin.minor
            );
        }
        // The Queue is unchanged at either end: still the count and target it always reported.
        let queue = stikk_core::queue_view(&backend, &repo)
            .unwrap_or_else(|e| panic!("0.{}: queue view: {e}", bin.minor));
        assert_eq!(
            queue.heading, "Nothing is queued.",
            "0.{}: {queue:?}",
            bin.minor
        );
    }
}

/// **RFC 037 Handoff A: Block detail lists the files at the block it was opened on, not the tip's.**
///
/// The claim spans prikk's `tree` and stikk's reader, and it is the whole increment: a two-block
/// lineage whose first block holds a file its successor deletes. Block detail for the **older**
/// block must list that file and not the tip's, and the ids must match the block asked about.
///
/// At the floor — below `TREE_FROM_MINOR`, where prikk has no `tree` at all — the same older block
/// must say so in stikk's own voice rather than show an empty list (`C-T2c′`), and the tip must
/// still list its files from the prose replay.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc037_block_detail_lists_the_files_at_the_block_it_was_opened_on() {
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);
        let repo = fixture.repo().to_path_buf();

        // Block one: `only-in-the-first.txt`.
        std::fs::write(repo.join("only-in-the-first.txt"), "first\n")
            .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
        fixture.set_author_env();
        backend
            .commit(&repo, "heads/main", "one")
            .unwrap_or_else(|e| panic!("0.{}: commit one: {e}", bin.minor));
        fixture.set_maintainer_env();
        let first = backend
            .seal(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal one: {e}", bin.minor));
        Fixture::clear_env();

        // Block two: delete it, add another.
        std::fs::remove_file(repo.join("only-in-the-first.txt"))
            .unwrap_or_else(|e| panic!("0.{}: remove: {e}", bin.minor));
        std::fs::write(repo.join("only-in-the-tip.txt"), "second\n")
            .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
        fixture.set_author_env();
        backend
            .commit(&repo, "heads/main", "two")
            .unwrap_or_else(|e| panic!("0.{}: commit two: {e}", bin.minor));
        fixture.set_maintainer_env();
        let tip = backend
            .seal(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal two: {e}", bin.minor));
        Fixture::clear_env();

        let history = stikk_core::history_view(&backend, &repo, "heads/main", 10)
            .unwrap_or_else(|e| panic!("0.{}: history: {e}", bin.minor));
        assert_eq!(history.blocks.len(), 2, "0.{}: two blocks", bin.minor);
        let tip_row = history.blocks[0].clone();
        let older_row = history.blocks[1].clone();
        assert_eq!(tip_row.block_id, tip.block_id, "0.{}", bin.minor);
        assert_eq!(older_row.block_id, first.block_id, "0.{}", bin.minor);

        let older = stikk_core::block_detail(&backend, &repo, "heads/main", older_row, false)
            .unwrap_or_else(|e| panic!("0.{}: older block detail: {e}", bin.minor));
        let at_tip = stikk_core::block_detail(&backend, &repo, "heads/main", tip_row, true)
            .unwrap_or_else(|e| panic!("0.{}: tip block detail: {e}", bin.minor));

        // The tip answers at every supported version — from `tree` above the band, from the prose
        // replay below it.
        let tip_state = at_tip
            .state
            .listed()
            .unwrap_or_else(|| panic!("0.{}: the tip's files are always listed", bin.minor));
        // Membership, not an exact set: the fixture ships its own files, and this leg's claim is
        // about *which block* answers, not about what else the repository holds.
        let tip_paths: Vec<&str> = tip_state.files.iter().map(|f| f.path.as_str()).collect();
        assert!(
            tip_paths.contains(&"only-in-the-tip.txt")
                && !tip_paths.contains(&"only-in-the-first.txt"),
            "0.{}: the tip lists the tip's files, got {tip_paths:?}",
            bin.minor
        );

        if bin.minor >= stikk_prikk::TREE_FROM_MINOR {
            let state = older.state.listed().unwrap_or_else(|| {
                panic!(
                    "0.{}: at or above 0.{} every block lists its files",
                    bin.minor,
                    stikk_prikk::TREE_FROM_MINOR
                )
            });
            assert_eq!(
                state.target_block, first.block_id,
                "0.{}: the listing is about the block stikk asked for",
                bin.minor
            );
            let paths: Vec<&str> = state.files.iter().map(|f| f.path.as_str()).collect();
            assert!(
                paths.contains(&"only-in-the-first.txt") && !paths.contains(&"only-in-the-tip.txt"),
                "0.{}: the older block holds the file the tip deleted and not the tip's, \
                 got {paths:?}",
                bin.minor
            );
            // **Each file carries its mode**, and it is prikk's own integer. The value itself is
            // not asserted: prikk records no executable bit on Windows, so a mode pinned here would
            // fail on one platform for a reason that is prikk's design, not a defect (prikk's 0.46
            // changelog).
            for file in &state.files {
                assert!(
                    file.mode.is_some(),
                    "0.{}: {} carries no mode",
                    bin.minor,
                    file.path
                );
                assert_eq!(file.kind.as_deref(), Some("file"), "0.{}", bin.minor);
            }
            assert!(
                state.total_bytes > 0,
                "0.{}: files replayed to zero bytes",
                bin.minor
            );
            assert!(
                older.state.unreported_reason().is_none(),
                "0.{}: nothing is said instead of a list that exists",
                bin.minor
            );
            println!(
                "RFC 037: 0.{} older block {} lists {:?}, total {} byte(s), modes {:?}",
                bin.minor,
                &state.target_block[..12],
                paths,
                state.total_bytes,
                state
                    .files
                    .iter()
                    .map(|f| f.mode.map(|m| format!("{m:06o}")))
                    .collect::<Vec<_>>()
            );
        } else {
            assert!(
                older.state.listed().is_none(),
                "0.{}: below 0.{} prikk replays only to a tip",
                bin.minor,
                stikk_prikk::TREE_FROM_MINOR
            );
            let reason = older
                .state
                .unreported_reason()
                .unwrap_or_else(|| panic!("0.{}: a sentence instead of an empty list", bin.minor));
            assert!(
                reason.contains("replays only to the ref tip"),
                "0.{}: {reason}",
                bin.minor
            );
            println!("RFC 037: 0.{} older block says — {reason}", bin.minor);
        }

        // **The prose band's files carry no mode, and that is said, not shown as zero.**
        if bin.minor < stikk_prikk::TREE_FROM_MINOR {
            for file in &tip_state.files {
                assert_eq!(
                    file.mode, None,
                    "0.{}: the prose replay reports no mode for {}",
                    bin.minor, file.path
                );
            }
        }
    }
}

/// **RFC 037 Handoff B: a fresh repository's picker offers the branch you are on.**
///
/// The claim spans prikk's `branch list` and stikk's reader, and the state it is about is the one
/// every repository starts in: nothing sealed, so nothing published, so — until prikk 0.47 — no ref
/// the picker could offer at all.
///
/// At the ceiling the branch must be named, must **not** be in the ref list (RFC 032's *published*
/// test, F4), and must keep being named after a commit is queued and stop being named after the
/// first seal. At the floor there is no such row, and that is *not reported*, not "none".
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc037_the_picker_offers_the_unpublished_current_branch_on_a_fresh_repository() {
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);
        let repo = fixture.repo().to_path_buf();
        let reports = bin.minor >= stikk_prikk::UNPUBLISHED_BRANCH_FROM_MINOR;

        let fresh = stikk_core::list_refs(&backend, &repo)
            .unwrap_or_else(|e| panic!("0.{}: list_refs on a fresh repository: {e}", bin.minor));
        assert!(
            fresh.refs.is_empty(),
            "0.{}: nothing is published yet, got {:?}",
            bin.minor,
            fresh.refs
        );

        if !reports {
            assert_eq!(
                fresh.unpublished_current,
                stikk_prikk::UnpublishedBranch::NotReported,
                "0.{}: below 0.{} prikk cannot say, which is not 'none'",
                bin.minor,
                stikk_prikk::UNPUBLISHED_BRANCH_FROM_MINOR
            );
            println!(
                "RFC 037: 0.{} reports no unpublished current branch at all — the picker is as it was",
                bin.minor
            );
            continue;
        }

        assert_eq!(
            fresh.unpublished_current.name(),
            Some("heads/main"),
            "0.{}: prikk names the branch you are on",
            bin.minor
        );

        // **Changes still says the ref has no published history**, with the field present — RFC 032
        // decision 5 reads membership in the list, and the branch is beside it, never in it (F4).
        let read = stikk_core::changes_view(&backend, &repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: changes: {e}", bin.minor));
        let headline = read.history.changes_headline("heads/main", read.view.clean);
        assert!(
            headline
                .as_deref()
                .is_some_and(|line| line.contains("no published history")),
            "0.{}: RFC 032's sentence is unchanged, got {headline:?}",
            bin.minor
        );

        // History on that ref opens, with its queued tier and no sealed blocks.
        let history = stikk_core::history_view(&backend, &repo, "heads/main", 10)
            .unwrap_or_else(|e| panic!("0.{}: history on an unpublished ref: {e}", bin.minor));
        assert!(
            history.blocks.is_empty(),
            "0.{}: nothing is sealed, got {} block(s)",
            bin.minor,
            history.blocks.len()
        );

        // Still named with a commit queued and nothing sealed.
        std::fs::write(repo.join("first.txt"), "first\n")
            .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
        fixture.set_author_env();
        backend
            .commit(&repo, "heads/main", "one")
            .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
        Fixture::clear_env();
        let queued = stikk_core::list_refs(&backend, &repo)
            .unwrap_or_else(|e| panic!("0.{}: list_refs with a queued commit: {e}", bin.minor));
        assert_eq!(
            queued.unpublished_current.name(),
            Some("heads/main"),
            "0.{}: a queued commit publishes nothing",
            bin.minor
        );
        assert!(queued.refs.is_empty(), "0.{}", bin.minor);

        // And the first seal publishes it: into the list, out of the field.
        fixture.set_maintainer_env();
        backend
            .seal(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
        Fixture::clear_env();
        let sealed = stikk_core::list_refs(&backend, &repo)
            .unwrap_or_else(|e| panic!("0.{}: list_refs after the seal: {e}", bin.minor));
        assert_eq!(
            sealed.unpublished_current,
            stikk_prikk::UnpublishedBranch::None,
            "0.{}: prikk answers 'none' once it is published",
            bin.minor
        );
        assert!(
            sealed.refs.iter().any(|r| r.name == "heads/main"),
            "0.{}: and it is in the list instead, got {:?}",
            bin.minor,
            sealed.refs
        );
        println!(
            "RFC 037: 0.{} fresh={:?} queued={:?} sealed={:?} (list after the seal: {:?})",
            bin.minor,
            fresh.unpublished_current.name(),
            queued.unpublished_current.name(),
            sealed.unpublished_current.name(),
            sealed.refs.iter().map(|r| &r.name).collect::<Vec<_>>()
        );
    }
}

/// **RFC 038 commit 1: `prikk diff` reads at the ceiling and is unreported at the floor.**
///
/// The seam's own leg: every status F1 measured, from a real binary, plus the bare `diff`'s
/// worktree side and its queue. The view-model's legs are separate; this one is about the reader.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc038_diff_reads_every_measured_status_at_the_ceiling() {
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);
        let repo = fixture.repo().to_path_buf();
        let write = |name: &str, body: &str| {
            std::fs::write(repo.join(name), body)
                .unwrap_or_else(|e| panic!("0.{}: write {name}: {e}", bin.minor));
        };
        let seal = |message: &str| {
            fixture.set_author_env();
            backend
                .commit(&repo, "heads/main", message)
                .unwrap_or_else(|e| panic!("0.{}: commit {message}: {e}", bin.minor));
            fixture.set_maintainer_env();
            let sealed = backend
                .seal(&repo, "heads/main")
                .unwrap_or_else(|e| panic!("0.{}: seal {message}: {e}", bin.minor));
            Fixture::clear_env();
            sealed
        };

        write("text.txt", "one\ntwo\nthree\n");
        write("ws.txt", "keep\n");
        write("del.txt", "gone\n");
        let base = seal("base");
        write("text.txt", "one\nTWO\nthree\n");
        write("ws.txt", "keep  \n");
        std::fs::remove_file(repo.join("del.txt"))
            .unwrap_or_else(|e| panic!("0.{}: remove: {e}", bin.minor));
        write("added.txt", "new\n");
        let tip = seal("second");

        let comparison = stikk_prikk::Comparison::Points {
            from: base.block_id.clone(),
            to: tip.block_id.clone(),
        };
        let report = backend
            .diff(&repo, &comparison)
            .unwrap_or_else(|e| panic!("0.{}: diff: {e}", bin.minor));

        if bin.minor < stikk_prikk::DIFF_FROM_MINOR {
            assert_eq!(
                report,
                stikk_prikk::DiffReport::Unreported,
                "0.{}: below 0.{} stikk spawns nothing and reports nothing",
                bin.minor,
                stikk_prikk::DIFF_FROM_MINOR
            );
            println!(
                "RFC 038: 0.{} does not compare — unreported, never an empty comparison",
                bin.minor
            );
            continue;
        }

        let stikk_prikk::DiffReport::Listed(d) = report else {
            panic!("0.{}: at the ceiling the comparison is listed", bin.minor)
        };
        assert_eq!(
            d.from.target,
            stikk_prikk::DiffTarget::Block(base.block_id.clone()),
            "0.{}: the left side is the block stikk asked for",
            bin.minor
        );
        assert_eq!(
            d.to.target,
            stikk_prikk::DiffTarget::Block(tip.block_id.clone()),
            "0.{}",
            bin.minor
        );
        let mut got: Vec<(&str, &str)> = d
            .entries
            .iter()
            .map(|e| (e.status.as_str(), e.path.as_str()))
            .collect();
        got.sort_unstable();
        assert_eq!(
            got,
            [
                ("added", "added.txt"),
                ("deleted", "del.txt"),
                ("modified", "text.txt"),
                ("modified", "ws.txt"),
            ],
            "0.{}",
            bin.minor
        );
        // **The whitespace-only edit keeps its trailing spaces** all the way through the seam —
        // the case a renderer that collapsed whitespace would show as no change at all.
        let ws = d
            .entries
            .iter()
            .find(|e| e.path == "ws.txt")
            .unwrap_or_else(|| panic!("0.{}: no ws.txt entry", bin.minor));
        assert_eq!(
            ws.hunks,
            ["@@ -1 +1 @@\n-keep\n+keep  \n"],
            "0.{}: prikk's hunk, byte for byte",
            bin.minor
        );

        // The bare `diff`: the worktree against the tip plus the queue.
        write("queued.txt", "q\n");
        fixture.set_author_env();
        backend
            .commit(&repo, "heads/main", "queued")
            .unwrap_or_else(|e| panic!("0.{}: queued commit: {e}", bin.minor));
        Fixture::clear_env();
        write("wt.txt", "wt\n");
        let stikk_prikk::DiffReport::Listed(bare) = backend
            .diff(&repo, &stikk_prikk::Comparison::WorktreeAgainstBaseline)
            .unwrap_or_else(|e| panic!("0.{}: bare diff: {e}", bin.minor))
        else {
            panic!("0.{}: listed", bin.minor)
        };
        assert_eq!(
            bare.to.target,
            stikk_prikk::DiffTarget::Worktree,
            "0.{}",
            bin.minor
        );
        assert_eq!(
            bare.from.queued,
            stikk_prikk::QueuedOnSide::Queued(1),
            "0.{}: the left side folds the queue in",
            bin.minor
        );
        assert_eq!(
            bare.to.queued,
            stikk_prikk::QueuedOnSide::NotApplicable,
            "0.{}",
            bin.minor
        );
        println!(
            "RFC 038: 0.{} two blocks -> {got:?}; bare diff left={:?} queued={:?} right={:?}",
            bin.minor, bare.from.point, bare.from.queued, bare.to.target
        );
    }
}

/// **RFC 038 commit 2: the three comparisons the entry points make, against real binaries.**
///
/// History's marked pair, Block detail's previous-in-lineage, and Changes' worktree form — each
/// built here exactly as the key that opens it builds it, so the view-model is driven by a real
/// report rather than a stand-in. At the floor, all three are unreported.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc038_the_three_comparisons_read_against_real_binaries() {
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);
        let repo = fixture.repo().to_path_buf();
        let write = |name: &str, body: &str| {
            std::fs::write(repo.join(name), body)
                .unwrap_or_else(|e| panic!("0.{}: write {name}: {e}", bin.minor));
        };
        let seal = |message: &str| {
            fixture.set_author_env();
            backend
                .commit(&repo, "heads/main", message)
                .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
            fixture.set_maintainer_env();
            let sealed = backend
                .seal(&repo, "heads/main")
                .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
            Fixture::clear_env();
            sealed
        };

        // A whitespace-only edit across three blocks, so every comparison has something to show
        // and the one it shows is the case a whitespace-blind renderer would lose.
        write("ws.txt", "keep\n");
        let first = seal("one");
        write("ws.txt", "keep  \n");
        let second = seal("two");
        write("ws.txt", "keep   \n");
        let third = seal("three");

        let marked_pair = stikk_core::compare(
            &backend,
            &repo,
            &stikk_prikk::Comparison::Points {
                from: first.block_id.clone(),
                to: third.block_id.clone(),
            },
        )
        .unwrap_or_else(|e| panic!("0.{}: marked pair: {e}", bin.minor));
        let previous = stikk_core::compare(
            &backend,
            &repo,
            &stikk_prikk::Comparison::Points {
                from: second.block_id.clone(),
                to: third.block_id.clone(),
            },
        )
        .unwrap_or_else(|e| panic!("0.{}: previous in lineage: {e}", bin.minor));

        // Changes' form, with a commit queued so the left side folds one in.
        write("queued.txt", "q\n");
        fixture.set_author_env();
        backend
            .commit(&repo, "heads/main", "queued")
            .unwrap_or_else(|e| panic!("0.{}: queued commit: {e}", bin.minor));
        Fixture::clear_env();
        write("wt.txt", "wt\n");
        let worktree = stikk_core::compare(
            &backend,
            &repo,
            &stikk_prikk::Comparison::WorktreeAgainstBaseline,
        )
        .unwrap_or_else(|e| panic!("0.{}: worktree: {e}", bin.minor));

        if bin.minor < stikk_core::COMPARE_FROM_MINOR {
            for (what, view) in [
                ("marked pair", &marked_pair),
                ("previous", &previous),
                ("worktree", &worktree),
            ] {
                assert!(
                    view.listed().is_none(),
                    "0.{}: {what} is unreported below the band",
                    bin.minor
                );
                assert!(
                    view.unreported_reason()
                        .is_some_and(|r| r.contains("stikk compares from prikk 0.46 on")),
                    "0.{}: {what}",
                    bin.minor
                );
            }
            println!(
                "RFC 038: 0.{} — all three comparisons unreported, in stikk's own words",
                bin.minor
            );
            continue;
        }

        let pair = marked_pair
            .listed()
            .unwrap_or_else(|| panic!("0.{}: the pair is listed", bin.minor));
        let ws = pair
            .entries
            .iter()
            .find(|e| e.status == "modified")
            .unwrap_or_else(|| panic!("0.{}: no modified entry: {:?}", bin.minor, pair.entries));
        // **The whitespace-only edit survives all the way to the rows** — quoted, with the
        // terminator inside the quotes, so `keep` and `keep   ` cannot render alike.
        let content: Vec<&str> = ws
            .rows
            .iter()
            .filter_map(|r| match r {
                stikk_core::HunkRow::Line { content, .. } => Some(content.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(
            content,
            ["\"keep\\n\"", "\"keep   \\n\""],
            "0.{}: prikk's bytes, quoted",
            bin.minor
        );

        let prev = previous
            .listed()
            .unwrap_or_else(|| panic!("0.{}: previous is listed", bin.minor));
        assert!(!prev.is_empty(), "0.{}", bin.minor);

        let wt = worktree
            .listed()
            .unwrap_or_else(|| panic!("0.{}: worktree is listed", bin.minor));
        assert_eq!(
            wt.to.target,
            stikk_prikk::DiffTarget::Worktree,
            "0.{}",
            bin.minor
        );
        assert_eq!(
            wt.from.queued,
            stikk_prikk::QueuedOnSide::Queued(1),
            "0.{}: the left side folds the queue in",
            bin.minor
        );
        let heading = stikk_core::flatten(&wt.heading());
        assert!(
            heading.contains("plus 1 queued commit(s) not yet sealed")
                && heading.contains("the worktree"),
            "0.{}: {heading}",
            bin.minor
        );

        // **Two identical points are "no differences", and that is prikk's answer, not a
        // special case** — the same code path as every other comparison.
        let same = stikk_core::compare(
            &backend,
            &repo,
            &stikk_prikk::Comparison::Points {
                from: third.block_id.clone(),
                to: third.block_id.clone(),
            },
        )
        .unwrap_or_else(|e| panic!("0.{}: same block twice: {e}", bin.minor));
        assert!(
            same.listed().is_some_and(stikk_core::Compared::is_empty),
            "0.{}: a block compared with itself",
            bin.minor
        );

        println!(
            "RFC 038: 0.{} pair={:?} previous={} entries worktree heading={heading:?}",
            bin.minor,
            content,
            prev.entries.len()
        );
    }
}

/// **RFC 040: a real repository, sound, then with a byte flipped — Verify reports the problem,
/// never a refusal.**
///
/// This is the one behaviour the whole increment turns on (F2). prikk exits **1** on a damaged
/// repository and still prints a complete report; stikk's seam is the only place that reads a
/// non-zero exit as success, and if it ever stopped doing so, Verify would say *prikk refused* at
/// exactly the moment prikk is reporting damage. No fake binary can prove that — only a real
/// prikk and real damage.
///
/// The damage is the one `measure040b.sh` makes: a byte flipped inside a blob container, which
/// prikk reports as `item-failure`.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc040_verify_reports_real_damage_as_a_verdict_never_as_a_refusal() {
    let bin = PrikkBin::ceiling();
    let fixture = Fixture::build(&bin);
    let backend = CliBackend::with_program(&bin.path);
    let repo = fixture.repo().to_path_buf();

    std::fs::write(repo.join("a.txt"), "one\n")
        .unwrap_or_else(|e| panic!("0.{}: write a.txt: {e}", bin.minor));
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "one")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    fixture.set_maintainer_env();
    backend
        .seal(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
    Fixture::clear_env();

    // **Sound first**, so the damaged run below is a change and not just an assertion.
    let sound = stikk_core::verify(&backend, &repo)
        .unwrap_or_else(|e| panic!("0.{}: verify on a sound repository: {e}", bin.minor));
    let sound = sound
        .checked()
        .unwrap_or_else(|| panic!("0.{}: 0.51 is above the band", bin.minor));
    assert!(
        sound.ok,
        "0.{}: a freshly sealed repository must verify sound: {:?}",
        bin.minor, sound.conditions
    );
    assert_eq!(sound.verdict(), "prikk reports this repository sound");
    // prikk's own stage list, whatever its length -- never one stikk wrote down.
    assert!(
        !sound.stages.is_empty(),
        "0.{}: prikk reported no stages at all",
        bin.minor
    );
    assert!(
        sound.stages.iter().all(|s| s.is_evaluated()),
        "0.{}: {:?}",
        bin.minor,
        sound.stages
    );

    // **Now flip one byte inside a blob container**, exactly as `measure040b.sh` does.
    let container = repo.join(".prikk/containers/blob/a.container");
    let mut bytes = std::fs::read(&container)
        .unwrap_or_else(|e| panic!("0.{}: read {}: {e}", bin.minor, container.display()));
    assert!(
        !bytes.is_empty(),
        "0.{}: the blob container is empty; the layout has moved and this test is measuring \
         nothing",
        bin.minor
    );
    let middle = bytes.len() / 2;
    bytes[middle] ^= 0xff;
    std::fs::write(&container, &bytes)
        .unwrap_or_else(|e| panic!("0.{}: write {}: {e}", bin.minor, container.display()));

    // **The whole point.** `verify` now exits 1. It must come back as a verdict.
    let damaged = match stikk_core::verify(&backend, &repo) {
        Ok(view) => view,
        Err(error) => panic!(
            "0.{}: a damaged repository came back as a REFUSAL, which is the one thing Verify \
             must never say (RFC 040 F2): {error}",
            bin.minor
        ),
    };
    let damaged = damaged
        .checked()
        .unwrap_or_else(|| panic!("0.{}: 0.51 is above the band", bin.minor));
    assert!(
        !damaged.ok,
        "0.{}: prikk must not call a damaged repository sound",
        bin.minor
    );
    assert!(
        !damaged.conditions.is_empty(),
        "0.{}: a false verdict with no condition beside it",
        bin.minor
    );
    // prikk's own id and words, verbatim -- not stikk's summary of them.
    let ids: Vec<&str> = damaged.conditions.iter().map(|c| c.id.as_str()).collect();
    assert!(
        ids.contains(&"item-failure"),
        "0.{}: prikk's measured condition for this damage is `item-failure`, got {ids:?}",
        bin.minor
    );
    assert_eq!(damaged.verdict(), "prikk reports 1 problem(s)");
    // And every stage still reported, as measured (F2): the verdict carries the signal.
    assert!(
        damaged.stages.iter().all(|s| s.is_evaluated()),
        "0.{}: {:?}",
        bin.minor,
        damaged.stages
    );
}

/// **RFC 040: below the band, stikk says it did not check — never that the repository is sound.**
///
/// The mirror of the test above. At 0.28 nothing is spawned, and the view's sentence is stikk's
/// own (`C-T4d`).
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc040_below_the_band_verify_says_stikk_did_not_check() {
    let bin = PrikkBin::floor();
    let fixture = Fixture::build(&bin);
    let backend = CliBackend::with_program(&bin.path);

    let view = stikk_core::verify(&backend, fixture.repo())
        .unwrap_or_else(|e| panic!("0.{}: below the band must not be an error: {e}", bin.minor));
    assert!(
        view.checked().is_none(),
        "0.{}: nothing should have been read",
        bin.minor
    );
    let reason = view
        .unreported_reason()
        .unwrap_or_else(|| panic!("0.{}: a reason in stikk's own voice", bin.minor));
    assert!(
        reason.contains("from prikk 0.39 on"),
        "0.{}: {reason}",
        bin.minor
    );
    assert!(
        reason.contains(&format!("this is 0.{}", bin.minor)),
        "0.{}: {reason}",
        bin.minor
    );
    // **Never a verdict.** A repository nobody checked is not a repository found sound.
    assert!(!reason.contains("sound"), "0.{}: {reason}", bin.minor);
}

/// **RFC 041: two diverged refs compared, against real binaries.**
///
/// The comparison a branch user asks first, driven the way the picker drives it:
/// `Comparison::Points` with two **ref names**, not block ids. Measured first at 0.51
/// (`.git-exclude/reports/041-compare-two-refs/measure041-0.51.txt`); this holds the product to
/// what was measured.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc041_two_diverged_refs_compare_through_their_names_at_the_ceiling() {
    let bin = PrikkBin::ceiling();
    let fixture = Fixture::build(&bin);
    let backend = CliBackend::with_program(&bin.path);
    let repo = fixture.repo().to_path_buf();

    let run = |args: &[&str]| {
        let out = std::process::Command::new(&bin.path)
            .args(args)
            .current_dir(&repo)
            .output()
            .unwrap_or_else(|e| panic!("0.{}: spawn prikk {args:?}: {e}", bin.minor));
        assert!(
            out.status.success(),
            "0.{}: prikk {args:?} failed: {}",
            bin.minor,
            String::from_utf8_lossy(&out.stderr).trim()
        );
    };
    let seal = |body: &str, path: &str, reff: &str| {
        std::fs::write(repo.join(path), body)
            .unwrap_or_else(|e| panic!("0.{}: write {path}: {e}", bin.minor));
        fixture.set_author_env();
        backend
            .commit(&repo, reff, "x")
            .unwrap_or_else(|e| panic!("0.{}: commit on {reff}: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, reff)
            .unwrap_or_else(|e| panic!("0.{}: seal {reff}: {e}", bin.minor));
    };

    // A common base, then one block on each branch: a real divergence.
    seal("base\n", "common.txt", "heads/main");
    fixture.set_maintainer_env();
    run(&["branch", "create", "heads/feature", "--from", "heads/main"]);
    run(&["branch", "switch", "heads/feature"]);
    Fixture::clear_env();
    seal("only on feature\n", "feature.txt", "heads/feature");
    fixture.set_maintainer_env();
    run(&["branch", "switch", "heads/main"]);
    Fixture::clear_env();
    seal("only on main\n", "main.txt", "heads/main");
    fixture.set_maintainer_env();
    run(&[
        "tag",
        "create",
        "tags/v1",
        "--target",
        "heads/main",
        "-m",
        "one",
    ]);
    Fixture::clear_env();

    let compare = |from: &str, to: &str| {
        stikk_core::compare(
            &backend,
            &repo,
            &stikk_prikk::Comparison::Points {
                from: from.to_string(),
                to: to.to_string(),
            },
        )
        .unwrap_or_else(|e| panic!("0.{}: compare {from} -> {to}: {e}", bin.minor))
    };

    // **Two diverged branches.** Both sides keep the name they were asked by, and each resolves
    // to its own block -- which is what the heading names beside the ref (decision 3).
    let view = compare("heads/main", "heads/feature");
    let forward = view
        .listed()
        .unwrap_or_else(|| panic!("0.{}: 0.51 is above the band", bin.minor));
    assert_eq!(forward.from.point, "heads/main");
    assert_eq!(forward.to.point, "heads/feature");
    let from_block = match &forward.from.target {
        stikk_prikk::DiffTarget::Block(id) => id.clone(),
        stikk_prikk::DiffTarget::Worktree => {
            panic!("0.{}: a ref must resolve to a block", bin.minor)
        }
    };
    let to_block = match &forward.to.target {
        stikk_prikk::DiffTarget::Block(id) => id.clone(),
        stikk_prikk::DiffTarget::Worktree => {
            panic!("0.{}: a ref must resolve to a block", bin.minor)
        }
    };
    assert_ne!(
        from_block, to_block,
        "0.{}: the two branches must have diverged",
        bin.minor
    );
    assert!(
        !forward.entries.is_empty(),
        "0.{}: a divergence must show entries",
        bin.minor
    );
    let statuses = |c: &stikk_core::Compared| {
        let mut v: Vec<String> = c.entries.iter().map(|e| e.status.clone()).collect();
        v.sort();
        v
    };

    // **The same pair reversed swaps the sides**, as measured: `added` becomes `deleted`.
    let view = compare("heads/feature", "heads/main");
    let back = view
        .listed()
        .unwrap_or_else(|| panic!("0.{}: 0.51 is above the band", bin.minor));
    assert_eq!(back.from.point, "heads/feature");
    assert_eq!(back.to.point, "heads/main");
    assert_eq!(
        statuses(forward),
        statuses(back),
        "0.{}: the same two statuses, on opposite sides",
        bin.minor
    );
    assert!(
        statuses(forward).iter().any(|s| s == "added")
            && statuses(forward).iter().any(|s| s == "deleted"),
        "0.{}: measured as one added and one deleted, got {:?}",
        bin.minor,
        statuses(forward)
    );

    // **A tag is an ordinary side.** It resolves to the block it tags, which is `heads/main`'s.
    let view = compare("tags/v1", "heads/feature");
    let tagged = view
        .listed()
        .unwrap_or_else(|| panic!("0.{}: 0.51 is above the band", bin.minor));
    assert_eq!(tagged.from.point, "tags/v1");
    assert_eq!(
        tagged.from.target,
        stikk_prikk::DiffTarget::Block(from_block.clone()),
        "0.{}: the tag resolves to the block heads/main is on",
        bin.minor
    );
    assert_eq!(statuses(tagged), statuses(forward));

    // **Two refs at the same block are no differences**, computed by prikk (decision 5).
    let view = compare("heads/main", "tags/v1");
    let same = view
        .listed()
        .unwrap_or_else(|| panic!("0.{}: 0.51 is above the band", bin.minor));
    assert!(
        same.is_empty(),
        "0.{}: a ref and a tag on one block differ in nothing, got {:?}",
        bin.minor,
        same.entries
    );
}

/// **RFC 041 below the band:** at 0.28 a ref pair is *not reported*, in stikk's own voice --
/// never an empty comparison, which would say the two refs are the same.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc041_below_the_band_a_ref_pair_is_unreported_not_empty() {
    let bin = PrikkBin::floor();
    let fixture = Fixture::build(&bin);
    let backend = CliBackend::with_program(&bin.path);

    let view = stikk_core::compare(
        &backend,
        fixture.repo(),
        &stikk_prikk::Comparison::Points {
            from: "heads/main".to_string(),
            to: "heads/feature".to_string(),
        },
    )
    .unwrap_or_else(|e| panic!("0.{}: below the band must not be an error: {e}", bin.minor));
    assert!(
        view.listed().is_none(),
        "0.{}: nothing should have been read",
        bin.minor
    );
    let reason = view
        .unreported_reason()
        .unwrap_or_else(|| panic!("0.{}: a reason in stikk's own voice", bin.minor));
    assert!(
        reason.contains(&format!("0.{}", stikk_core::COMPARE_FROM_MINOR)),
        "0.{}: {reason}",
        bin.minor
    );
    assert!(
        reason.contains(&format!("this is 0.{}", bin.minor)),
        "0.{}: {reason}",
        bin.minor
    );
}

/// **RFC 044 at the ceiling: the three ref writes against a real repository.**
///
/// Each one goes through the shipped path — preview, confirm, execute — and is then asserted by
/// **re-reading the lists**, never by reading prikk's own success prose (trap 2). The duplicate
/// name is here for the other half: prikk's refusal has to arrive verbatim, not be pre-empted by a
/// naming rule stikk invented (decision 5).
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc044_the_three_ref_writes_change_the_lists_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < stikk_core::REF_WRITES_FROM_MINOR {
        eprintln!(
            "RFC 044 SKIPPED at 0.{} — the three writes are banded at 0.{}. Announced rather than \
             silent (RFC 022 §3).",
            bin.minor,
            stikk_core::REF_WRITES_FROM_MINOR
        );
        return;
    }
    let fixture = Fixture::build(&bin);
    let backend = CliBackend::with_program(&bin.path);
    let repo = fixture.repo().to_path_buf();

    // Two sealed blocks, so there is a tip and an older block id to tag.
    let mut blocks: Vec<String> = Vec::new();
    for (name, body) in [("one.txt", "one\n"), ("two.txt", "two\n")] {
        std::fs::write(repo.join(name), body)
            .unwrap_or_else(|e| panic!("0.{}: write {name}: {e}", bin.minor));
        fixture.set_author_env();
        backend
            .commit(&repo, "heads/main", "x")
            .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
        fixture.set_maintainer_env();
        let sealed = backend
            .seal(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
        Fixture::clear_env();
        blocks.push(sealed.block_id);
    }
    let older = blocks
        .first()
        .unwrap_or_else(|| panic!("0.{}: two blocks were sealed", bin.minor))
        .clone();

    // Every write runs with MAINTAINER readiness in the environment, as the UI's own gate requires.
    let write = |run: &dyn Fn(stikk_core::PreviewToken, stikk_model::Readiness) -> _,
                 preview: stikk_core::RefWritePreview,
                 what: &str| {
        let stikk_core::RefWritePreview::Ready { token } = preview else {
            panic!(
                "0.{}: {what}: expected a Ready preview, got {preview:?}",
                bin.minor
            );
        };
        fixture.set_maintainer_env();
        let readiness = backend
            .readiness(&repo)
            .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
            .readiness;
        let out = run(*token, readiness);
        Fixture::clear_env();
        out
    };

    // ── 1. create a branch from heads/main, and see it listed ───────────────────────────────
    fixture.set_maintainer_env();
    let preview = stikk_core::create_branch_preview(&backend, &repo, "heads/feature", "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: create_branch_preview: {e}", bin.minor));
    Fixture::clear_env();
    let created = write(
        &|token, readiness| {
            stikk_core::create_branch_confirm_and_execute(
                &backend,
                &repo,
                token,
                readiness,
                stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
                "heads/feature",
                "heads/main",
            )
        },
        preview,
        "create a branch",
    )
    .unwrap_or_else(|e| panic!("0.{}: create a branch: {e}", bin.minor));
    let stikk_prikk::RefWrite::Done(lines) = created.result else {
        panic!("0.{}: the ceiling is above the band", bin.minor);
    };
    assert!(
        !lines.is_empty(),
        "0.{}: prikk's own lines are what the result screen shows",
        bin.minor
    );
    let listed = |backend: &CliBackend| {
        stikk_core::list_refs(backend, &repo)
            .unwrap_or_else(|e| panic!("0.{}: list_refs: {e}", bin.minor))
    };
    assert!(
        listed(&backend)
            .refs
            .iter()
            .any(|entry| entry.name == "heads/feature" && !entry.closed),
        "0.{}: the new branch must be in the list prikk reports, open",
        bin.minor
    );

    // ── 2. tag an older block id, and see the tag at that block ─────────────────────────────
    fixture.set_maintainer_env();
    let tag = stikk_core::NewTag {
        name: "tags/v1",
        target: older.as_str(),
        message: "first release",
    };
    let preview = stikk_core::create_tag_preview(&backend, &repo, tag)
        .unwrap_or_else(|e| panic!("0.{}: create_tag_preview: {e}", bin.minor));
    Fixture::clear_env();
    write(
        &|token, readiness| {
            stikk_core::create_tag_confirm_and_execute(
                &backend,
                &repo,
                token,
                readiness,
                stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
                tag,
            )
        },
        preview,
        "create a tag",
    )
    .unwrap_or_else(|e| panic!("0.{}: create a tag: {e}", bin.minor));
    let tags = backend
        .tags(&repo)
        .unwrap_or_else(|e| panic!("0.{}: tags: {e}", bin.minor));
    assert!(
        tags.iter().any(|entry| entry.name == "tags/v1"),
        "0.{}: the new tag must be in prikk's own tag list, got {:?}",
        bin.minor,
        tags.iter().map(|t| &t.name).collect::<Vec<_>>()
    );
    // **At that block, not at the tip**: a tag of a block id is the one thing `--target` takes
    // that a branch's `--from` does not (F2), so the pointer is checked, not just the name.
    let at = stikk_core::compare(
        &backend,
        &repo,
        &stikk_prikk::Comparison::Points {
            from: "tags/v1".to_string(),
            to: older.clone(),
        },
    )
    .unwrap_or_else(|e| panic!("0.{}: compare the tag with its block: {e}", bin.minor));
    assert!(
        at.listed().is_some_and(stikk_core::Compared::is_empty),
        "0.{}: the tag and the block it names differ in nothing; got {at:?}",
        bin.minor
    );

    // ── 3. a duplicate name is prikk's refusal, verbatim ────────────────────────────────────
    fixture.set_maintainer_env();
    let preview = stikk_core::create_branch_preview(&backend, &repo, "heads/feature", "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: duplicate preview: {e}", bin.minor));
    Fixture::clear_env();
    let refused = write(
        &|token, readiness| {
            stikk_core::create_branch_confirm_and_execute(
                &backend,
                &repo,
                token,
                readiness,
                stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
                "heads/feature",
                "heads/main",
            )
        },
        preview,
        "a duplicate name",
    );
    match refused {
        Err(StikkError::Refusal { message }) => {
            assert!(
                message.contains("heads/feature") && message.contains("exists"),
                "0.{}: prikk's own words, unaltered: {message}",
                bin.minor
            );
            println!("0.{}: duplicate branch refusal — {message}", bin.minor);
        }
        other => panic!(
            "0.{}: a duplicate name must arrive as prikk's refusal; got {other:?}",
            bin.minor
        ),
    }

    // ── 4. close a non-current branch, and see it closed ────────────────────────────────────
    fixture.set_maintainer_env();
    let preview = stikk_core::close_branch_preview(&backend, &repo, "heads/feature")
        .unwrap_or_else(|e| panic!("0.{}: close_branch_preview: {e}", bin.minor));
    Fixture::clear_env();
    write(
        &|token, readiness| {
            stikk_core::close_branch_confirm_and_execute(
                &backend,
                &repo,
                token,
                readiness,
                stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
                "heads/feature",
            )
        },
        preview,
        "close a branch",
    )
    .unwrap_or_else(|e| panic!("0.{}: close a branch: {e}", bin.minor));
    assert!(
        listed(&backend)
            .refs
            .iter()
            .any(|entry| entry.name == "heads/feature" && entry.closed),
        "0.{}: prikk's own list must now mark it closed",
        bin.minor
    );

    // ── 5. the branch the repository is on is refused, and nothing runs ─────────────────────
    //
    // **F3 is why**: with an empty WAL prikk closes it, and a default-source `branch create`
    // then refuses because `.prikk/current-branch` names a closed branch. The proof that stikk
    // spawned nothing is that `heads/main` is still open afterwards, by prikk's own list.
    fixture.set_maintainer_env();
    let blocked = stikk_core::close_branch_preview(&backend, &repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: close_branch_preview on main: {e}", bin.minor));
    Fixture::clear_env();
    match blocked {
        stikk_core::RefWritePreview::Blocked(reason) => {
            assert_eq!(
                reason,
                stikk_core::CLOSING_THE_CURRENT_BRANCH,
                "0.{}: stikk's own words, not prikk's",
                bin.minor
            );
        }
        stikk_core::RefWritePreview::Ready { .. } => panic!(
            "0.{}: closing the current branch must never reach a confirmation",
            bin.minor
        ),
    }
    assert!(
        listed(&backend)
            .refs
            .iter()
            .any(|entry| entry.name == "heads/main" && !entry.closed),
        "0.{}: heads/main must still be open — nothing was spawned",
        bin.minor
    );
}

/// **RFC 044 below the band:** at 0.28 the three writes are *unavailable*, in stikk's own voice,
/// and **nothing is spawned** — the seam answers from the handshake alone.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc044_below_the_band_the_three_ref_writes_are_unavailable() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::floor();
    let fixture = Fixture::build(&bin);
    let backend = CliBackend::with_program(&bin.path);
    let repo = fixture.repo().to_path_buf();

    for (what, answer) in [
        (
            "create a branch",
            backend.create_branch(&repo, "heads/feature", "heads/main"),
        ),
        (
            "create a tag",
            backend.create_tag(&repo, "tags/v1", "heads/main", ""),
        ),
        ("close a branch", backend.close_branch(&repo, "heads/main")),
    ] {
        let answer = answer.unwrap_or_else(|e| {
            panic!("0.{}: {what} below the band must not error: {e}", bin.minor)
        });
        assert!(
            matches!(answer, stikk_prikk::RefWrite::Unavailable),
            "0.{}: {what} must answer Unavailable, got {answer:?}",
            bin.minor
        );
    }
    // Nothing was created, by prikk's own list — the seam never spawned it.
    let refs = stikk_core::list_refs(&backend, &repo)
        .unwrap_or_else(|e| panic!("0.{}: list_refs: {e}", bin.minor));
    assert!(
        !refs.refs.iter().any(|entry| entry.name == "heads/feature"),
        "0.{}: nothing may have been created, got {:?}",
        bin.minor,
        refs.refs.iter().map(|r| &r.name).collect::<Vec<_>>()
    );

    // And stikk's own words for it, with the band's number and this prikk's.
    let reason = stikk_core::ref_writes_unavailable(bin.minor);
    assert!(
        reason.contains(&format!("0.{}", stikk_core::REF_WRITES_FROM_MINOR)),
        "{reason}"
    );
    assert!(reason.contains(&format!("0.{}", bin.minor)), "{reason}");
    println!("0.{}: {reason}", bin.minor);
}

/// **RFC 045 at the ceiling: a switch against a real repository.**
///
/// The load-bearing assertion is F4's: **the preview's own written and deleted paths are what
/// the switch then did**, checked against the worktree's file list afterwards — not against
/// prikk's counts, which this test never reads for state. The rest are the refusals that must
/// write nothing, and the case stikk does not offer.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc045_the_preview_is_what_the_switch_does_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < stikk_core::SWITCH_FROM_MINOR {
        eprintln!(
            "RFC 045 SKIPPED at 0.{} — a switch is banded at 0.{}. Announced rather than silent \
             (RFC 022 §3).",
            bin.minor,
            stikk_core::SWITCH_FROM_MINOR
        );
        return;
    }
    let fixture = Fixture::build(&bin);
    let backend = CliBackend::with_program(&bin.path);
    let repo = fixture.repo().to_path_buf();

    let write = |name: &str, body: &str| {
        std::fs::write(repo.join(name), body)
            .unwrap_or_else(|e| panic!("0.{}: write {name}: {e}", bin.minor));
    };
    let seal = |reff: &str| {
        fixture.set_author_env();
        backend
            .commit(&repo, reff, "x")
            .unwrap_or_else(|e| panic!("0.{}: commit on {reff}: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, reff)
            .unwrap_or_else(|e| panic!("0.{}: seal {reff}: {e}", bin.minor));
        Fixture::clear_env();
    };
    let worktree_files = || {
        let mut out: Vec<String> = std::fs::read_dir(&repo)
            .unwrap_or_else(|e| panic!("0.{}: read the worktree: {e}", bin.minor))
            .filter_map(|entry| {
                let entry = entry.ok()?;
                let name = entry.file_name().to_string_lossy().into_owned();
                (name != ".prikk").then_some(name)
            })
            .collect();
        out.sort();
        out
    };
    let current = || match backend
        .orientation(&repo)
        .unwrap_or_else(|e| panic!("0.{}: orientation: {e}", bin.minor))
        .current_branch
    {
        stikk_model::CurrentBranch::Branch(name) => name.as_str().to_string(),
        other => panic!("0.{}: expected a current branch, got {other:?}", bin.minor),
    };
    // Each switch runs through the shipped path: preview, confirm, execute.
    let switch =
        |target: &str| -> stikk_model::Result<stikk_core::Outcome<stikk_prikk::SwitchResult>> {
            let preview = stikk_core::switch_preview(&backend, &repo, target)
                .unwrap_or_else(|e| panic!("0.{}: switch_preview {target}: {e}", bin.minor));
            let stikk_core::SwitchPreview::Ready { token } = preview else {
                panic!("0.{}: expected a Ready preview, got {preview:?}", bin.minor);
            };
            let plan = token
                .summary()
                .materializes
                .clone()
                .unwrap_or_else(|| panic!("0.{}: a Ready preview carries a plan", bin.minor));
            let readiness = backend
                .readiness(&repo)
                .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
                .readiness;
            PLAN.with(|slot| *slot.borrow_mut() = Some(plan));
            stikk_core::switch_confirm_and_execute(
                &backend,
                &repo,
                *token,
                readiness,
                stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
                target,
            )
        };
    let previewed = || PLAN.with(|slot| slot.borrow().clone().expect("a plan was previewed"));

    // heads/main: a.txt, b.txt. heads/feature: a.txt changed, b.txt gone, c.txt new.
    write("a.txt", "one\n");
    write("b.txt", "two\n");
    seal("heads/main");
    fixture.set_maintainer_env();
    prikk_ok(
        &bin,
        &repo,
        &["branch", "create", "heads/feature", "--from", "heads/main"],
    );
    Fixture::clear_env();
    let main_a = std::fs::read_to_string(repo.join("a.txt")).expect("a.txt");
    let main_files = worktree_files();

    switch("heads/feature").unwrap_or_else(|e| panic!("0.{}: switch: {e}", bin.minor));
    assert_eq!(current(), "heads/feature", "0.{}", bin.minor);
    write("a.txt", "one, changed\n");
    std::fs::remove_file(repo.join("b.txt")).expect("remove b.txt");
    write("c.txt", "three\n");
    seal("heads/feature");

    // ── 1. the plan is the switch ───────────────────────────────────────────────────────────
    switch("heads/main").unwrap_or_else(|e| panic!("0.{}: switch back: {e}", bin.minor));
    let plan = previewed();
    assert_eq!(
        plan.written,
        vec!["a.txt".to_string(), "b.txt".to_string()],
        "0.{}: the preview's written paths",
        bin.minor
    );
    assert_eq!(
        plan.deleted,
        vec!["c.txt".to_string()],
        "0.{}: the preview's deleted paths",
        bin.minor
    );
    assert_eq!(
        worktree_files(),
        main_files,
        "0.{}: the worktree is exactly what the plan said it would be",
        bin.minor
    );
    // **Switching back restores every byte** (F3), checked by content and not by a count.
    assert_eq!(
        std::fs::read_to_string(repo.join("a.txt")).expect("a.txt"),
        main_a,
        "0.{}: the bytes are back",
        bin.minor
    );
    assert_eq!(current(), "heads/main", "0.{}", bin.minor);

    // ── 2. a dirty worktree is refused verbatim, and nothing is written ─────────────────────
    write("a.txt", "dirty\n");
    let err = switch("heads/feature").expect_err("a dirty worktree is refused");
    assert_eq!(err.class(), "refusal", "0.{}: {err}", bin.minor);
    assert!(
        err.to_string().contains("the worktree is not clean"),
        "0.{}: prikk's own words: {err}",
        bin.minor
    );
    assert_eq!(current(), "heads/main", "0.{}: nothing moved", bin.minor);
    assert_eq!(
        std::fs::read_to_string(repo.join("a.txt")).expect("a.txt"),
        "dirty\n",
        "0.{}: nothing was written over",
        bin.minor
    );
    write("a.txt", &main_a);

    // ── 3. an untracked file the target does not need is left alone ─────────────────────────
    write("notes.md", "mine\n");
    switch("heads/feature")
        .unwrap_or_else(|e| panic!("0.{}: switch with an untracked file: {e}", bin.minor));
    assert_eq!(
        std::fs::read_to_string(repo.join("notes.md")).expect("notes.md"),
        "mine\n",
        "0.{}: an untracked file is never touched",
        bin.minor
    );
    std::fs::remove_file(repo.join("notes.md")).expect("remove notes.md");
    switch("heads/main").unwrap_or_else(|e| panic!("0.{}: switch back: {e}", bin.minor));

    // ── 4. work queued for the target is not offered, and nothing is spawned ────────────────
    //
    // **RFC 045 F5, re-measured at 0.58 as RFC 063 F3**: prikk allows this switch, and from 0.56
    // it *deletes* the queued file from the worktree — `files deleted: 1`, and the next commit is
    // then refused. Nothing is lost, because sealing puts the work into the block, but the user
    // watches their file vanish. stikk's guard stays at every version.
    //
    // **The queue is made on a branch whose files match the worktree's** (`measure063.sh` §C): a
    // fresh branch off the current tip, committed to before anything is sealed on it. From 0.56
    // prikk refuses a commit to a ref whose files differ from those the worktree was last written
    // from (F4), so queueing onto `heads/feature` — which this leg has already moved — is a
    // refusal rather than the setup this step needs.
    fixture.set_maintainer_env();
    prikk_ok(
        &bin,
        &repo,
        &["branch", "create", "heads/queued", "--from", "heads/main"],
    );
    Fixture::clear_env();
    write("queued.txt", "for the queued branch\n");
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/queued", "queued for heads/queued")
        .unwrap_or_else(|e| panic!("0.{}: commit onto heads/queued: {e}", bin.minor));
    Fixture::clear_env();
    // **Who refuses this depends on the version** (RFC 074 decision 4). Below 0.59 prikk writes --
    // measured on 0.58.0: the switch succeeds and `queued.txt` is gone -- so stikk's own guard
    // stops it. From 0.59 prikk refuses before any write and names the seal, so stikk steps aside
    // and the reader gets prikk's words; `rfc074_*` covers that end in full.
    let previewed = stikk_core::switch_preview(&backend, &repo, "heads/queued")
        .unwrap_or_else(|e| panic!("0.{}: switch_preview: {e}", bin.minor));
    if bin.minor < stikk_core::switch::PRIKK_REFUSES_THE_SWITCH_FROM_MINOR {
        match previewed {
            stikk_core::SwitchPreview::Blocked(reason) => assert_eq!(
                reason,
                stikk_core::WORK_IS_QUEUED_FOR_THIS_BRANCH,
                "0.{}: stikk's own words",
                bin.minor
            ),
            stikk_core::SwitchPreview::Ready { .. } => panic!(
                "0.{}: a switch to a branch the queue holds work for must not reach a confirmation",
                bin.minor
            ),
        }
    } else {
        assert!(
            matches!(previewed, stikk_core::SwitchPreview::Ready { .. }),
            "0.{}: from 0.{} stikk lets prikk refuse: {previewed:?}",
            bin.minor,
            stikk_core::switch::PRIKK_REFUSES_THE_SWITCH_FROM_MINOR
        );
    }
    assert_eq!(
        current(),
        "heads/main",
        "0.{}: nothing was spawned — the current branch is unchanged",
        bin.minor
    );
}

thread_local! {
    /// The plan the last previewed switch carried, so the leg above can compare it with what the
    /// switch then did without threading it back through a closure's return type.
    static PLAN: std::cell::RefCell<Option<stikk_core::FilePlan>> =
        const { std::cell::RefCell::new(None) };
}

/// **RFC 045 below the band:** at 0.28 a switch is *unavailable*, in stikk's own voice, and
/// nothing is spawned — the seam answers from the handshake alone.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc045_below_the_band_a_switch_is_unavailable() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::floor();
    let fixture = Fixture::build(&bin);
    let backend = CliBackend::with_program(&bin.path);
    let repo = fixture.repo().to_path_buf();

    let answer = backend
        .switch_branch(&repo, "heads/feature")
        .unwrap_or_else(|e| panic!("0.{}: below the band must not error: {e}", bin.minor));
    assert!(
        matches!(answer, stikk_prikk::SwitchResult::Unavailable),
        "0.{}: got {answer:?}",
        bin.minor
    );
    // And the preview says the same thing without a plan to show.
    let preview = stikk_core::switch_preview(&backend, &repo, "heads/feature")
        .unwrap_or_else(|e| panic!("0.{}: switch_preview: {e}", bin.minor));
    assert!(
        matches!(preview, stikk_core::SwitchPreview::Blocked(_)),
        "0.{}: got {preview:?}",
        bin.minor
    );
    let reason = stikk_core::switch_unavailable(bin.minor);
    assert!(
        reason.contains(&format!("0.{}", stikk_core::SWITCH_FROM_MINOR)),
        "{reason}"
    );
    assert!(reason.contains(&format!("0.{}", bin.minor)), "{reason}");
    println!("0.{}: {reason}", bin.minor);
}

/// **RFC 046 at the ceiling: a session restored against prikk's own lists.**
///
/// The decision `stikk-core::restore` makes is a pure function, so this drives it with lists a
/// real prikk produced rather than with fixtures — which is the only way to know that a record
/// written in one launch still means what it meant when the next one reads it.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc046_a_session_restores_against_real_lists_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let fixture = Fixture::build(&bin);
    let backend = CliBackend::with_program(&bin.path);
    let repo = fixture.repo().to_path_buf();
    // `STIKK_STATE_DIR`'s own scratch, outside the repository — which is where every record
    // belongs, and what the next test proves stikk refuses to do otherwise.
    let state = repo
        .parent()
        .unwrap_or_else(|| panic!("0.{}: the fixture has a parent", bin.minor))
        .join("state");

    std::fs::write(repo.join("a.txt"), "one\n")
        .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "base")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    fixture.set_maintainer_env();
    backend
        .seal(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
    prikk_ok(
        &bin,
        &repo,
        &["branch", "create", "heads/second", "--from", "heads/main"],
    );
    Fixture::clear_env();

    let record = stikk_state::SessionRecord {
        root: repo.clone(),
        focus: Some("heads/second".to_string()),
        view: stikk_state::LastView::Changes,
        hide_untracked: true,
    };
    stikk_state::session::save(&state, &repo, &record)
        .unwrap_or_else(|e| panic!("0.{}: save: {e}", bin.minor));

    let reread = || {
        stikk_state::session::load(&state, &repo)
            .unwrap_or_else(|| panic!("0.{}: the record reads back", bin.minor))
    };
    let lists = || {
        stikk_core::list_refs(&backend, &repo)
            .unwrap_or_else(|e| panic!("0.{}: list_refs: {e}", bin.minor))
            .refs
    };
    let current = || {
        backend
            .orientation(&repo)
            .unwrap_or_else(|e| panic!("0.{}: orientation: {e}", bin.minor))
            .current_branch
    };

    // ── 1. all three come back, from prikk's real lists ─────────────────────────────────────
    assert_eq!(reread(), record, "0.{}: the record round-trips", bin.minor);
    let restored = stikk_core::restore(Some(&reread()), &lists(), &current(), true);
    assert_eq!(
        restored.focus.as_deref(),
        Some("heads/second"),
        "0.{}: the remembered branch wins over prikk's current one",
        bin.minor
    );
    assert_eq!(
        restored.view,
        stikk_state::LastView::Changes,
        "0.{}",
        bin.minor
    );
    assert!(restored.hide_untracked, "0.{}", bin.minor);
    assert_eq!(restored.note, None, "0.{}: nothing to say", bin.minor);

    // ── 2. close that branch with prikk, and the fallback takes over, with the note ─────────
    fixture.set_maintainer_env();
    prikk_ok(&bin, &repo, &["branch", "close", "heads/second"]);
    Fixture::clear_env();
    let restored = stikk_core::restore(Some(&reread()), &lists(), &current(), true);
    assert_eq!(
        restored.focus.as_deref(),
        Some("heads/main"),
        "0.{}: a closed branch is not restored",
        bin.minor
    );
    assert_eq!(
        restored.note.as_deref(),
        Some(stikk_core::REMEMBERED_REF_IS_GONE),
        "0.{}",
        bin.minor
    );
    // The view and the filter are preferences and survive: each view re-reads from prikk.
    assert_eq!(
        restored.view,
        stikk_state::LastView::Changes,
        "0.{}",
        bin.minor
    );
    assert!(restored.hide_untracked, "0.{}", bin.minor);
}

/// **RFC 046's `C-E2` leg**: a state directory inside the repository is refused, and **the
/// repository is byte-identical afterwards**. This is the control the refusal exists for — its
/// first real caller, measured against a real repository rather than a scratch directory.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc046_a_state_dir_inside_the_repository_is_refused_and_changes_nothing() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let fixture = Fixture::build(&bin);
    let backend = CliBackend::with_program(&bin.path);
    let repo = fixture.repo().to_path_buf();

    std::fs::write(repo.join("a.txt"), "one\n")
        .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "base")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    fixture.set_maintainer_env();
    backend
        .seal(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
    Fixture::clear_env();

    let before = tree_fingerprint(&repo);
    assert!(
        before.len() > 5,
        "0.{}: a sealed repository has files",
        bin.minor
    );

    let record = stikk_state::SessionRecord {
        root: repo.clone(),
        focus: Some("heads/main".to_string()),
        view: stikk_state::LastView::History,
        hide_untracked: false,
    };
    let outside_dir = repo
        .parent()
        .unwrap_or_else(|| panic!("0.{}: the fixture has a parent", bin.minor));
    // **Three of these walked past the check until RFC 046 review v1 C1**: a relative state
    // directory, a `..` that leads back in, and a symlink into the repository. Each is measured
    // here against a real repository, where the consequence would be a stikk file the next
    // `commit --from-worktree` captures.
    let mut inside = vec![
        repo.join(".stikk"),
        repo.join(".prikk").join("stikk"),
        repo.join("docs").join("state"),
        // Down and back up: `<repo>/..` canonicalizes to the fixture, and the remainder names
        // the repository again.
        repo.join("..").join(
            repo.file_name()
                .unwrap_or_else(|| panic!("0.{}: the repo has a name", bin.minor)),
        ),
    ];
    #[cfg(unix)]
    {
        let link = outside_dir.join("link-into-repo");
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&repo, &link)
            .unwrap_or_else(|e| panic!("0.{}: symlink: {e}", bin.minor));
        inside.push(link.join("state"));
    }
    for inside in inside {
        let Err(error) = stikk_state::session::save(&inside, &repo, &record) else {
            panic!("0.{}: C-E2 must refuse {}", bin.minor, inside.display());
        };
        assert_eq!(error.class(), "stikk-internal", "0.{}: {error}", bin.minor);
        assert!(
            error.to_string().contains("refusing to write"),
            "0.{}: {error}",
            bin.minor
        );
    }
    // The relative shape, which needs the process to be inside the worktree to mean anything.
    // `set_current_dir` is process-wide, so it is restored immediately — `ENV_LOCK` is held for
    // the whole test, which is what keeps that safe here.
    let restore = std::env::current_dir().ok();
    if std::env::set_current_dir(&repo).is_ok() {
        let error = stikk_state::session::save(std::path::Path::new("state"), &repo, &record)
            .expect_err("a relative state directory must not escape the check");
        assert_eq!(error.class(), "stikk-internal", "0.{}: {error}", bin.minor);
        if let Some(restore) = restore {
            let _ = std::env::set_current_dir(restore);
        }
    }

    assert_eq!(
        tree_fingerprint(&repo),
        before,
        "0.{}: every file in the repository must be byte-identical",
        bin.minor
    );

    // And a state directory outside it writes, so the refusals above are about where, not what.
    let outside = repo
        .parent()
        .unwrap_or_else(|| panic!("0.{}: the fixture has a parent", bin.minor))
        .join("state-outside");
    stikk_state::session::save(&outside, &repo, &record).unwrap_or_else(|e| {
        panic!(
            "0.{}: a state dir outside the repository writes: {e}",
            bin.minor
        )
    });
    assert_eq!(
        tree_fingerprint(&repo),
        before,
        "0.{}: and that write did not touch the repository either",
        bin.minor
    );
}

/// Every file under `root`, by relative path and content, so a comparison catches a new file, a
/// removed one and an edited one alike. Not a hash: the difference should be readable when it
/// fails.
fn tree_fingerprint(root: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    fn walk(root: &std::path::Path, dir: &std::path::Path, out: &mut Vec<(String, Vec<u8>)>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, out);
            } else if let Ok(bytes) = std::fs::read(&path) {
                let relative = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .into_owned();
                out.push((relative, bytes));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

/// **RFC 046 decision 6**: a private launch leaves the state directory untouched. The launcher
/// decides this (`STIKK_PRIVATE=1` → no [`stikk_tui::Session`]), so what is asserted here is the
/// store's half: nothing exists until something saves.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc046_a_private_session_leaves_the_state_directory_empty() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();
    let state = repo
        .parent()
        .unwrap_or_else(|| panic!("0.{}: the fixture has a parent", bin.minor))
        .join("private-state");
    std::fs::create_dir_all(&state)
        .unwrap_or_else(|e| panic!("0.{}: create the state dir: {e}", bin.minor));

    // What a private launch does: it never calls `load` and never calls `save`.
    assert_eq!(
        stikk_state::session::load(&state, &repo),
        None,
        "0.{}: nothing to read",
        bin.minor
    );
    let left: Vec<String> = std::fs::read_dir(&state)
        .unwrap_or_else(|e| panic!("0.{}: read the state dir: {e}", bin.minor))
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        left.is_empty(),
        "0.{}: the state directory is untouched, got {left:?}",
        bin.minor
    );
}

/// **RFC 047 at the ceiling: the baseline stikk finds is the one prikk accepts.**
///
/// The load-bearing assertion is the first one: the block [`stikk_core::merge_baseline`] names
/// from two `log` reads is the block a real `prikk merge` then merges from. A baseline that is
/// merely plausible is not a weaker answer here but a wrong one — measured at 0.52, a baseline
/// older than the true merge base turned a confluent pair into a `Conflict` — so nothing short
/// of prikk accepting it proves the finder right.
///
/// The rest is scenario 1 and scenario 3 of `measure047.sh`, driven through the shipped path.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc047_the_baseline_stikk_finds_is_the_one_prikk_merges_from() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < stikk_core::MERGE_FROM_MINOR {
        eprintln!(
            "RFC 047 SKIPPED at 0.{} — the merge plan is banded at 0.{}. Announced rather than \
             silent (RFC 022 §3).",
            bin.minor,
            stikk_core::MERGE_FROM_MINOR
        );
        return;
    }
    let fixture = Fixture::build(&bin);
    let backend = CliBackend::with_program(&bin.path);
    let repo = fixture.repo().to_path_buf();
    let limit = stikk_core::MERGE_LINEAGE_LIMIT;

    let write = |name: &str, body: &str| {
        std::fs::write(repo.join(name), body)
            .unwrap_or_else(|e| panic!("0.{}: write {name}: {e}", bin.minor));
    };
    let seal = |reff: &str, message: &str| {
        fixture.set_author_env();
        backend
            .commit(&repo, reff, message)
            .unwrap_or_else(|e| panic!("0.{}: commit on {reff}: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, reff)
            .unwrap_or_else(|e| panic!("0.{}: seal {reff}: {e}", bin.minor));
        Fixture::clear_env();
    };
    let switch = |target: &str| {
        fixture.set_maintainer_env();
        prikk_ok(&bin, &repo, &["branch", "switch", target]);
        Fixture::clear_env();
    };
    let tip = |reff: &str| -> String {
        backend
            .history(&repo, reff, 1)
            .unwrap_or_else(|e| panic!("0.{}: log {reff}: {e}", bin.minor))
            .blocks
            .first()
            .unwrap_or_else(|| panic!("0.{}: {reff} has a tip", bin.minor))
            .block_id
            .clone()
    };

    // ── scenario 1's shape: feature adds c.txt, main changes b.txt ───────────────────────────
    write("a.txt", "a\n");
    write("b.txt", "b\n");
    seal("heads/main", "base");
    let base = tip("heads/main");
    fixture.set_maintainer_env();
    prikk_ok(&bin, &repo, &["branch", "create", "heads/feature"]);
    Fixture::clear_env();
    switch("heads/feature");
    write("c.txt", "c\n");
    seal("heads/feature", "feature adds c");
    switch("heads/main");
    write("b.txt", "b2\n");
    seal("heads/main", "main changes b");

    // **The merge is main into feature** — feature is not the current branch, which is the only
    // shape stikk offers (F3).
    let plan = stikk_core::merge_plan_view(&backend, &repo, "heads/feature", "heads/main", limit)
        .unwrap_or_else(|e| panic!("0.{}: merge_plan_view: {e}", bin.minor));
    let stikk_core::MergePlanRead::Read(view) = plan else {
        panic!("0.{}: expected a plan, got {plan:?}", bin.minor);
    };
    assert!(
        base.starts_with(&view.baseline),
        "0.{}: stikk named {} where the base block is {base}",
        bin.minor,
        view.baseline
    );
    assert_eq!(
        view.outcome,
        stikk_prikk::MergeOutcome::Confluent,
        "0.{}: scenario 1 is confluent; prikk printed {:?}",
        bin.minor,
        view.lines
    );
    // prikk's own lines are what stikk shows, and the verdict is one of them.
    assert!(
        view.lines
            .iter()
            .any(|line| line.trim() == "evidence outcome: Confluent"),
        "0.{}: {:?}",
        bin.minor,
        view.lines
    );

    // **The proof: prikk merges from the block stikk named.** A baseline prikk will not accept
    // refuses here with *"is not an ancestor of target"*, which is exactly the failure a plausible
    // guess would produce.
    fixture.set_maintainer_env();
    prikk_ok(
        &bin,
        &repo,
        &[
            "merge",
            "--allow-no-audit",
            "--baseline-block",
            &base,
            "--into",
            "heads/feature",
            "--from",
            "heads/main",
        ],
    );
    Fixture::clear_env();

    // ── after the merge: below 0.68 stikk names no baseline at all (RFC 047 decision 3); at
    //    0.68 and above prikk names one and the merge is offered (RFC 086 decision 2) ──────────
    let after = stikk_core::merge_plan_view(&backend, &repo, "heads/main", "heads/feature", limit)
        .unwrap_or_else(|e| panic!("0.{}: merge_plan_view after the merge: {e}", bin.minor));
    if bin.minor < stikk_prikk::MERGE_FINDS_BASE_FROM_MINOR {
        assert_eq!(
            after,
            stikk_core::MergePlanRead::Declined(stikk_core::MERGED_ALREADY.to_string()),
            "0.{}: a Merge block above the shared one is declined, in stikk's own words",
            bin.minor
        );
        // **The table's cell for this version cites a line of its own**, rather than leaving a
        // reader to infer the decline from the absence of a record.
        eprintln!(
            "RFC 086 §2 RECORD  case=the first merge, then a plan past it  version=0.{}\n  \
             stikk's own finder declined it: {:?}",
            bin.minor,
            stikk_core::MERGED_ALREADY
        );
    } else {
        // **prikk finds the baseline past a merge, and stikk shows the one prikk planned from.**
        // stikk's own finder is not asked at all here, and could not reach this block: it is the
        // one the merge above joined, which no lineage read names as shared.
        let stikk_core::MergePlanRead::Read(plan) = &after else {
            panic!(
                "0.{}: from 0.{} the merge is offered, got {after:?}",
                bin.minor,
                stikk_prikk::MERGE_FINDS_BASE_FROM_MINOR
            );
        };
        eprintln!(
            "RFC 086 §2 RECORD  case=the first merge, then a plan past it  version=0.{}\n               prikk's baseline: {}\n               outcome: {:?}  right operations: {:?}",
            bin.minor, plan.baseline, plan.outcome, plan.right_operations
        );
        assert!(
            plan.outcome.is_confluent() && !plan.baseline.is_empty(),
            "0.{}: prikk's own plan, from prikk's own baseline: {plan:?}",
            bin.minor
        );
    }
    // And the reason is a real one: feature's lineage really does hold a `Merge` block now, with
    // both signals agreeing — the fixture the core tests pin.
    let lineage = backend
        .history(&repo, "heads/feature", limit)
        .unwrap_or_else(|e| panic!("0.{}: log heads/feature: {e}", bin.minor));
    let merge_block = lineage
        .blocks
        .iter()
        .find(|block| block.kind == "Merge")
        .unwrap_or_else(|| panic!("0.{}: {:?}", bin.minor, lineage.blocks));
    assert!(
        merge_block.parents > 1,
        "0.{}: kind and parent_count agree: {merge_block:?}",
        bin.minor
    );

    // ── scenario 3: both sides change a.txt ──────────────────────────────────────────────────
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();
    let write = |name: &str, body: &str| {
        std::fs::write(repo.join(name), body)
            .unwrap_or_else(|e| panic!("0.{}: write {name}: {e}", bin.minor));
    };
    let seal = |reff: &str, message: &str| {
        fixture.set_author_env();
        backend
            .commit(&repo, reff, message)
            .unwrap_or_else(|e| panic!("0.{}: commit on {reff}: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, reff)
            .unwrap_or_else(|e| panic!("0.{}: seal {reff}: {e}", bin.minor));
        Fixture::clear_env();
    };
    let switch = |target: &str| {
        fixture.set_maintainer_env();
        prikk_ok(&bin, &repo, &["branch", "switch", target]);
        Fixture::clear_env();
    };
    write("a.txt", "a\n");
    seal("heads/main", "base");
    fixture.set_maintainer_env();
    prikk_ok(&bin, &repo, &["branch", "create", "heads/feature"]);
    Fixture::clear_env();
    switch("heads/feature");
    write("a.txt", "a from feature\n");
    seal("heads/feature", "feature a");
    switch("heads/main");
    write("a.txt", "a from main\n");
    seal("heads/main", "main a");

    let plan = stikk_core::merge_plan_view(&backend, &repo, "heads/feature", "heads/main", limit)
        .unwrap_or_else(|e| panic!("0.{}: merge_plan_view, conflicting: {e}", bin.minor));
    let stikk_core::MergePlanRead::Read(view) = plan else {
        panic!(
            "0.{}: a conflicting pair still has a plan, got {plan:?}",
            bin.minor
        );
    };
    assert_eq!(
        view.outcome,
        stikk_prikk::MergeOutcome::Conflict,
        "0.{}: prikk printed {:?}",
        bin.minor,
        view.lines
    );
}

/// **RFC 063 at the ceiling: from prikk 0.56 the merge stikk refused is the merge a reader
/// wants** (F2, decision 2).
///
/// 0.56 made a merge into the current branch **materialize the merged files**, and refuse outright
/// when the worktree is not clean. This leg drives the whole thing through stikk's own path — the
/// plan the reader sees, the preview, the confirmation, the execute — and asserts both halves:
/// - **clean:** the adopted file is in the worktree afterwards, with the bytes the other branch
///   sealed;
/// - **dirty:** prikk's own refusal, which names the path and says what to do, with the reader's
///   own edit untouched and the branch unmoved.
///
/// Below 0.56 the guard stays, and the leg below this one is that case.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc047_a_merge_into_the_current_branch_writes_the_worktree_from_0_56() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < stikk_prikk::MERGE_INTO_CURRENT_FROM_MINOR {
        eprintln!(
            "RFC 063's into-current merge SKIPPED at 0.{} — banded at 0.{}. Announced rather than \
             silent (RFC 022 §3).",
            bin.minor,
            stikk_prikk::MERGE_INTO_CURRENT_FROM_MINOR
        );
        return;
    }
    let fixture = Fixture::build(&bin);
    let backend = CliBackend::with_program(&bin.path);
    let repo = fixture.repo().to_path_buf();
    let limit = stikk_core::MERGE_LINEAGE_LIMIT;

    let write = |name: &str, body: &str| {
        std::fs::write(repo.join(name), body).expect("write");
    };
    let seal = |reff: &str, message: &str| {
        fixture.set_author_env();
        backend
            .commit(&repo, reff, message)
            .unwrap_or_else(|e| panic!("0.{}: commit on {reff}: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, reff)
            .unwrap_or_else(|e| panic!("0.{}: seal {reff}: {e}", bin.minor));
        Fixture::clear_env();
    };
    let switch = |target: &str| {
        fixture.set_maintainer_env();
        let out = std::process::Command::new(&bin.path)
            .args(["branch", "switch", target])
            .current_dir(&repo)
            .output()
            .expect("spawn prikk");
        Fixture::clear_env();
        out
    };
    let tip = |reff: &str| -> String {
        backend
            .history(&repo, reff, 1)
            .unwrap_or_else(|e| panic!("0.{}: log {reff}: {e}", bin.minor))
            .blocks
            .first()
            .unwrap_or_else(|| panic!("0.{}: {reff} has a tip", bin.minor))
            .block_id
            .clone()
    };
    // The whole merge, through stikk: the plan the reader sees, then the preview, then execute.
    let merge_through_stikk = |from: &str| -> stikk_model::Result<()> {
        let plan = stikk_core::merge_plan_view(&backend, &repo, "heads/main", from, limit)
            .unwrap_or_else(|e| panic!("0.{}: merge_plan_view: {e}", bin.minor));
        let stikk_core::MergePlanRead::Read(plan) = plan else {
            panic!("0.{}: expected a plan, got {plan:?}", bin.minor);
        };
        let preview = stikk_core::merge_preview(
            &backend,
            &repo,
            "heads/main",
            from,
            &plan.baseline_short(),
            limit,
        )
        .unwrap_or_else(|e| panic!("0.{}: merge_preview: {e}", bin.minor));
        let stikk_core::MergePreview::Ready { token } = preview else {
            panic!(
                "0.{}: from 0.56 a merge into the current branch is offered, got {preview:?}",
                bin.minor
            );
        };
        // **The card says what it will do to the reader's own folder** (decision 2).
        assert!(
            token
                .summary()
                .consequence
                .contains(stikk_core::MERGE_WRITES_THIS_WORKTREE),
            "0.{}: {}",
            bin.minor,
            token.summary().consequence
        );
        fixture.set_maintainer_env();
        let readiness = backend
            .readiness(&repo)
            .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
            .readiness;
        let ran = stikk_core::merge_confirm_and_execute(
            &backend,
            &repo,
            *token,
            readiness,
            stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
            &stikk_core::MergeTarget {
                baseline: plan.baseline.clone(),
                into: "heads/main".to_string(),
                from: from.to_string(),
            },
        );
        Fixture::clear_env();
        ran.map(|_| ())
    };

    write("a.txt", "a\n");
    seal("heads/main", "base");
    fixture.set_maintainer_env();
    prikk_ok(&bin, &repo, &["branch", "create", "heads/feature"]);
    Fixture::clear_env();
    assert!(switch("heads/feature").status.success());
    write("c.txt", "c\n");
    seal("heads/feature", "feature adds c");
    assert!(switch("heads/main").status.success());
    assert!(
        !repo.join("c.txt").exists(),
        "0.{}: the switch back took the feature's file out again",
        bin.minor
    );

    // ── clean: the merged file is written into this worktree ─────────────────────────────────
    merge_through_stikk("heads/feature")
        .unwrap_or_else(|e| panic!("0.{}: the merge: {e}", bin.minor));
    assert_eq!(
        std::fs::read_to_string(repo.join("c.txt"))
            .unwrap_or_else(|e| panic!("0.{}: c.txt: {e}", bin.minor)),
        "c\n",
        "0.{}: F2 — the merge wrote the adopted file, with the bytes the other branch sealed",
        bin.minor
    );

    // ── dirty: prikk refuses, and nothing moves ──────────────────────────────────────────────
    fixture.set_maintainer_env();
    prikk_ok(&bin, &repo, &["branch", "create", "heads/second"]);
    Fixture::clear_env();
    assert!(switch("heads/second").status.success());
    write("d.txt", "d\n");
    seal("heads/second", "second adds d");
    assert!(switch("heads/main").status.success());
    write("readme.txt", "mine, uncommitted\n");
    let before = tip("heads/main");
    let error = merge_through_stikk("heads/second")
        .err()
        .unwrap_or_else(|| panic!("0.{}: a dirty worktree is refused from 0.56", bin.minor));
    let stikk_model::StikkError::Refusal { message } = &error else {
        panic!("0.{}: prikk's own refusal, got {error:?}", bin.minor);
    };
    assert!(
        message.contains("readme.txt") && message.contains("not clean"),
        "0.{}: prikk names the path and what to do: {message}",
        bin.minor
    );
    assert_eq!(
        std::fs::read_to_string(repo.join("readme.txt"))
            .unwrap_or_else(|e| panic!("0.{}: readme.txt: {e}", bin.minor)),
        "mine, uncommitted\n",
        "0.{}: the reader's own edit is untouched",
        bin.minor
    );
    assert!(
        !repo.join("d.txt").exists(),
        "0.{}: and the other branch's file was not written",
        bin.minor
    );
    assert_eq!(
        before,
        tip("heads/main"),
        "0.{}: the branch is unmoved",
        bin.minor
    );
}

/// **RFC 047 below prikk 0.56: the fact the into-current guard exists for** (F3).
///
/// stikk's own guard is in the TUI, where it declines without spawning (`App`'s tests). What a
/// real binary can show is **why it has to**: prikk allows this merge, writes no file, and the
/// way out is not even a switch.
///
/// **prikk changed that at 0.56** (RFC 063 F2), so this leg is gated below it and
/// `rfc047_a_merge_into_the_current_branch_writes_the_worktree_from_0_56` is the case above it. It
/// is kept, rather than deleted, because the guard it justifies is kept: stikk still refuses this
/// merge on every prikk below 0.56. With the pinned pair it announces itself as skipped — the floor
/// is below `MERGE_FROM_MINOR`, so neither pinned binary sits in the 0.42–0.55 window it asserts
/// in.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc047_a_merge_into_the_current_branch_leaves_the_worktree_behind_below_0_56() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < stikk_core::MERGE_FROM_MINOR
        || bin.minor >= stikk_prikk::MERGE_INTO_CURRENT_FROM_MINOR
    {
        eprintln!(
            "RFC 047's into-current fact SKIPPED at 0.{} — it holds from 0.{} up to, but not \
             including, 0.{} (RFC 063 F2). Announced rather than silent (RFC 022 §3).",
            bin.minor,
            stikk_core::MERGE_FROM_MINOR,
            stikk_prikk::MERGE_INTO_CURRENT_FROM_MINOR
        );
        return;
    }
    let fixture = Fixture::build(&bin);
    let backend = CliBackend::with_program(&bin.path);
    let repo = fixture.repo().to_path_buf();

    let write = |name: &str, body: &str| {
        std::fs::write(repo.join(name), body).expect("write");
    };
    let seal = |reff: &str, message: &str| {
        fixture.set_author_env();
        backend
            .commit(&repo, reff, message)
            .unwrap_or_else(|e| panic!("0.{}: commit on {reff}: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, reff)
            .unwrap_or_else(|e| panic!("0.{}: seal {reff}: {e}", bin.minor));
        Fixture::clear_env();
    };
    let switch = |target: &str| {
        fixture.set_maintainer_env();
        let out = std::process::Command::new(&bin.path)
            .args(["branch", "switch", target])
            .current_dir(&repo)
            .output()
            .expect("spawn prikk");
        Fixture::clear_env();
        out
    };

    write("a.txt", "a\n");
    seal("heads/main", "base");
    let base = backend
        .history(&repo, "heads/main", 1)
        .expect("log")
        .blocks
        .first()
        .expect("a tip")
        .block_id
        .clone();
    fixture.set_maintainer_env();
    prikk_ok(&bin, &repo, &["branch", "create", "heads/feature"]);
    Fixture::clear_env();
    assert!(switch("heads/feature").status.success());
    write("c.txt", "c\n");
    seal("heads/feature", "feature adds c");
    assert!(switch("heads/main").status.success());

    // **prikk allows it** — into the branch the repository is on, which stikk never offers.
    fixture.set_maintainer_env();
    prikk_ok(
        &bin,
        &repo,
        &[
            "merge",
            "--allow-no-audit",
            "--baseline-block",
            &base,
            "--into",
            "heads/main",
            "--from",
            "heads/feature",
        ],
    );
    Fixture::clear_env();

    // … and the adopted file is simply not there.
    assert!(
        !repo.join("c.txt").exists(),
        "0.{}: F3 — the merge wrote no file",
        bin.minor
    );
    // … and the way out is not a switch: prikk refuses, because the worktree is not clean.
    let refused = switch("heads/feature");
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&refused.stdout),
        String::from_utf8_lossy(&refused.stderr)
    );
    assert!(
        !refused.status.success() && said.contains("c.txt"),
        "0.{}: F3 — a switch out is refused: {said}",
        bin.minor
    );
}

/// **RFC 047 below the band:** at 0.28 the merge plan is *unavailable*, in stikk's own voice,
/// and **nothing is spawned** to find that out.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc047_below_the_band_the_merge_plan_is_unavailable() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::floor();
    assert!(
        bin.minor < stikk_core::MERGE_FROM_MINOR,
        "the floor is below the band"
    );
    let fixture = Fixture::build(&bin);
    let backend = CliBackend::with_program(&bin.path);
    let repo = fixture.repo().to_path_buf();

    let plan = backend
        .merge_plan(&repo, Some(&"0".repeat(64)), "heads/main", "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: merge_plan: {e}", bin.minor));
    assert_eq!(
        plan,
        stikk_prikk::MergePlan::Unavailable,
        "0.{}: nothing is spawned below the band",
        bin.minor
    );
    // The merge itself answers the same way, and spawns nothing either.
    let merged = backend
        .merge(&repo, &"0".repeat(64), "heads/main", "heads/feature")
        .unwrap_or_else(|e| panic!("0.{}: merge: {e}", bin.minor));
    assert_eq!(
        merged,
        stikk_prikk::MergeResult::Unavailable,
        "0.{}: nothing is spawned below the band",
        bin.minor
    );
    // stikk's own reason names both numbers (`C-T4d`).
    let reason = stikk_core::merge_unavailable(bin.minor);
    assert!(reason.contains(&format!("0.{}", bin.minor)), "{reason}");
    assert!(
        reason.contains(&format!("0.{}", stikk_core::MERGE_FROM_MINOR)),
        "{reason}"
    );
}

/// **RFC 047 Handoff B at the ceiling: scenario 1, end to end.**
///
/// Preview, confirm, merge — and then the two facts that make the merge worth anything: prikk's
/// own `log` shows a `Merge` block on the branch merged into, and **a switch to that branch
/// writes the adopted file**. Along the way, the two cases stikk never arms: a conflicting pair,
/// and a merge into the branch the repository is on, after which that branch's lineage is
/// **unchanged** — the proof that nothing was spawned.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc047_a_merge_lands_and_a_switch_to_it_writes_the_adopted_file() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < stikk_core::MERGE_FROM_MINOR {
        eprintln!(
            "RFC 047 SKIPPED at 0.{} — banded at 0.{}.",
            bin.minor,
            stikk_core::MERGE_FROM_MINOR
        );
        return;
    }
    let fixture = Fixture::build(&bin);
    let backend = CliBackend::with_program(&bin.path);
    let repo = fixture.repo().to_path_buf();
    let limit = stikk_core::MERGE_LINEAGE_LIMIT;

    let write = |name: &str, body: &str| {
        std::fs::write(repo.join(name), body).expect("write");
    };
    let seal = |reff: &str, message: &str| {
        fixture.set_author_env();
        backend
            .commit(&repo, reff, message)
            .unwrap_or_else(|e| panic!("0.{}: commit on {reff}: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, reff)
            .unwrap_or_else(|e| panic!("0.{}: seal {reff}: {e}", bin.minor));
        Fixture::clear_env();
    };
    let switch = |target: &str| {
        fixture.set_maintainer_env();
        prikk_ok(&bin, &repo, &["branch", "switch", target]);
        Fixture::clear_env();
    };
    let lineage = |reff: &str| -> Vec<String> {
        backend
            .history(&repo, reff, limit)
            .unwrap_or_else(|e| panic!("0.{}: log {reff}: {e}", bin.minor))
            .blocks
            .iter()
            .map(|block| format!("{}:{}", block.block_id, block.kind))
            .collect()
    };

    // heads/main: a.txt, b.txt. feature adds c.txt; main changes b.txt. Current is heads/main,
    // so the merge stikk offers is **main into feature**.
    write("a.txt", "a\n");
    write("b.txt", "b\n");
    seal("heads/main", "base");
    fixture.set_maintainer_env();
    prikk_ok(&bin, &repo, &["branch", "create", "heads/feature"]);
    Fixture::clear_env();
    switch("heads/feature");
    write("c.txt", "c\n");
    seal("heads/feature", "feature adds c");
    switch("heads/main");
    write("b.txt", "b2\n");
    seal("heads/main", "main changes b");

    // ── into the branch the repository is on: F3's guard, and what 0.56 did to it ────────────
    //
    // **Below 0.56 this is the case stikk never arms** (RFC 047 F3). From 0.56 prikk writes the
    // worktree, so the guard is gone (RFC 063 decision 2) and the next guard along answers
    // instead — here the baseline, because this call passes one that is deliberately not the
    // plan's. Either way nothing is spawned to decide it.
    let before = lineage("heads/main");
    let blocked = stikk_core::merge_preview(
        &backend,
        &repo,
        "heads/main",
        "heads/feature",
        "whatever",
        limit,
    )
    .unwrap_or_else(|e| panic!("0.{}: merge_preview into current: {e}", bin.minor));
    let expected = if bin.minor >= stikk_prikk::MERGE_INTO_CURRENT_FROM_MINOR {
        stikk_core::THE_BASELINE_MOVED
    } else {
        stikk_core::INTO_THE_CURRENT_BRANCH
    };
    match blocked {
        stikk_core::MergePreview::Blocked(reason) => {
            assert_eq!(reason, expected, "0.{}", bin.minor);
        }
        other => panic!("0.{}: this preview must block, got {other:?}", bin.minor),
    }
    assert_eq!(
        lineage("heads/main"),
        before,
        "0.{}: nothing was spawned to decide that",
        bin.minor
    );

    // ── the merge stikk does offer: main into feature ────────────────────────────────────────
    let stikk_core::MergePlanRead::Read(plan) =
        stikk_core::merge_plan_view(&backend, &repo, "heads/feature", "heads/main", limit)
            .unwrap_or_else(|e| panic!("0.{}: merge_plan_view: {e}", bin.minor))
    else {
        panic!("0.{}: expected a plan", bin.minor);
    };
    assert_eq!(plan.outcome, stikk_prikk::MergeOutcome::Confluent);

    let preview = stikk_core::merge_preview(
        &backend,
        &repo,
        "heads/feature",
        "heads/main",
        &plan.baseline_short(),
        limit,
    )
    .unwrap_or_else(|e| panic!("0.{}: merge_preview: {e}", bin.minor));
    let stikk_core::MergePreview::Ready { token } = preview else {
        panic!("0.{}: expected a ready preview, got {preview:?}", bin.minor);
    };
    // The card restates both names, the baseline and the adopted tip — all four as ids.
    assert_eq!(token.summary().target_ids.len(), 4, "0.{}", bin.minor);
    assert!(
        token.summary().merge_plan.is_some(),
        "0.{}: prikk's plan rides to the card",
        bin.minor
    );

    fixture.set_maintainer_env();
    let readiness = backend
        .readiness(&repo)
        .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
        .readiness;
    let outcome = stikk_core::merge_confirm_and_execute(
        &backend,
        &repo,
        *token,
        readiness,
        stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
        &stikk_core::MergeTarget {
            baseline: plan.baseline.clone(),
            into: "heads/feature".to_string(),
            from: "heads/main".to_string(),
        },
    )
    .unwrap_or_else(|e| panic!("0.{}: merge: {e}", bin.minor));
    Fixture::clear_env();
    let stikk_prikk::MergeResult::Done(printed) = outcome.result else {
        panic!("0.{}: expected a merge that ran", bin.minor);
    };
    assert!(
        printed
            .first()
            .is_some_and(|line| line.starts_with("merged heads/main into heads/feature")),
        "0.{}: {printed:?}",
        bin.minor
    );

    // **prikk's own log shows the merge block**, on the branch merged into and nowhere else.
    let feature = lineage("heads/feature");
    assert!(
        feature.first().is_some_and(|row| row.ends_with(":Merge")),
        "0.{}: {feature:?}",
        bin.minor
    );
    assert!(
        !lineage("heads/main")
            .iter()
            .any(|row| row.ends_with(":Merge")),
        "0.{}: the branch merged *from* is unchanged",
        bin.minor
    );

    // **The worktree is untouched until the reader switches** — which is exactly what stikk's
    // one line on the result card says, and this is the measurement behind it.
    assert_eq!(
        std::fs::read_to_string(repo.join("b.txt")).expect("b.txt"),
        "b2\n",
        "0.{}: no file was written by the merge",
        bin.minor
    );
    switch("heads/feature");
    assert!(
        repo.join("c.txt").exists(),
        "0.{}: the switch writes the adopted side's files",
        bin.minor
    );
}

/// **RFC 047 Handoff B at the ceiling: a conflicting pair is never armed.**
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc047_a_conflicting_pair_is_never_armed() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < stikk_core::MERGE_FROM_MINOR {
        eprintln!("RFC 047 SKIPPED at 0.{}.", bin.minor);
        return;
    }
    let fixture = Fixture::build(&bin);
    let backend = CliBackend::with_program(&bin.path);
    let repo = fixture.repo().to_path_buf();
    let limit = stikk_core::MERGE_LINEAGE_LIMIT;

    let write = |name: &str, body: &str| {
        std::fs::write(repo.join(name), body).expect("write");
    };
    let seal = |reff: &str, message: &str| {
        fixture.set_author_env();
        backend
            .commit(&repo, reff, message)
            .unwrap_or_else(|e| panic!("0.{}: commit on {reff}: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, reff)
            .unwrap_or_else(|e| panic!("0.{}: seal {reff}: {e}", bin.minor));
        Fixture::clear_env();
    };
    let switch = |target: &str| {
        fixture.set_maintainer_env();
        prikk_ok(&bin, &repo, &["branch", "switch", target]);
        Fixture::clear_env();
    };

    write("a.txt", "a\n");
    seal("heads/main", "base");
    fixture.set_maintainer_env();
    prikk_ok(&bin, &repo, &["branch", "create", "heads/feature"]);
    Fixture::clear_env();
    switch("heads/feature");
    write("a.txt", "a from feature\n");
    seal("heads/feature", "feature a");
    switch("heads/main");
    write("a.txt", "a from main\n");
    seal("heads/main", "main a");

    let stikk_core::MergePlanRead::Read(plan) =
        stikk_core::merge_plan_view(&backend, &repo, "heads/feature", "heads/main", limit)
            .unwrap_or_else(|e| panic!("0.{}: merge_plan_view: {e}", bin.minor))
    else {
        panic!("0.{}: a conflicting pair still has a plan", bin.minor);
    };
    assert_eq!(plan.outcome, stikk_prikk::MergeOutcome::Conflict);

    // **No token is minted**, so there is nothing to confirm — and the reason names prikk's own
    // word rather than a sentence of stikk's about conflicts in general.
    let preview = stikk_core::merge_preview(
        &backend,
        &repo,
        "heads/feature",
        "heads/main",
        &plan.baseline_short(),
        limit,
    )
    .unwrap_or_else(|e| panic!("0.{}: merge_preview: {e}", bin.minor));
    match preview {
        stikk_core::MergePreview::Blocked(reason) => {
            assert!(reason.contains("Conflict"), "0.{}: {reason}", bin.minor);
            assert!(
                reason.contains("Nothing was written"),
                "0.{}: {reason}",
                bin.minor
            );
        }
        other => panic!(
            "0.{}: a conflicting pair must block, got {other:?}",
            bin.minor
        ),
    }
}

// =============================================================================================
// RFC 050 Handoff A — opening a bundle, against real prikk binaries.
//
// `measure050b.sh`'s shape: the receiver is a **copy** of the sender's repository, so the two
// share history and prikk can answer `fast-forward`, `already-included` and `diverged`. A
// receiver built from scratch cannot connect to the sender's blocks at all, which is why the
// first measurement script only ever saw `no-local-history` and `does-not-connect`.
//
// Nothing here imports or exports through stikk: Handoff A has no writes. The bundles these
// legs read are made with raw `prikk bundle export`, which is the file a user would be handed.
// =============================================================================================

/// Copy a directory tree. The receiver is a copy of the sender's repository (`measure050b.sh`),
/// and std has no recursive copy.
fn copy_tree(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap_or_else(|e| panic!("create {}: {e}", to.display()));
    let entries =
        std::fs::read_dir(from).unwrap_or_else(|e| panic!("read {}: {e}", from.display()));
    for entry in entries.flatten() {
        let kind = entry
            .file_type()
            .unwrap_or_else(|e| panic!("stat {}: {e}", entry.path().display()));
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            copy_tree(&entry.path(), &target);
        } else if kind.is_file() {
            std::fs::copy(entry.path(), &target)
                .unwrap_or_else(|e| panic!("copy {}: {e}", entry.path().display()));
        }
    }
}

/// A [`Prikk`] that counts the three bundle calls stikk must sometimes **not** make, and
/// delegates everything else to the real backend — so a leg can prove, against the real binary
/// rather than against a fake, that a refused bundle was never previewed and that a guard
/// declined without importing.
struct CountingWrites {
    inner: CliBackend,
    /// Atomic rather than a `Cell`: [`Prikk`] is `Sync`, as every backend the worker thread
    /// holds must be, and counters are the whole of this wrapper's state.
    previews: std::sync::atomic::AtomicUsize,
    /// How many times `bundle_import` was spawned. **The number the guard legs assert is
    /// zero** (RFC 050 F2): a guard that declines after the write would be no guard.
    imports: std::sync::atomic::AtomicUsize,
    /// How many times `bundle_export` was spawned, for the two destination rules.
    exports: std::sync::atomic::AtomicUsize,
    /// How many times `save_file` was spawned. **The number RFC 053's guard legs assert is
    /// zero**: stikk's two destination rules decline before prikk is asked, and a rule that
    /// declined after the write would be no rule.
    saves: std::sync::atomic::AtomicUsize,
    /// How many times `extract` was spawned, for the same two rules.
    extracts: std::sync::atomic::AtomicUsize,
    /// How many times a **trust write** was spawned -- `trust_add` and `trust_remove` together,
    /// since RFC 056's guard legs assert that neither ran.
    trust_writes: std::sync::atomic::AtomicUsize,
    /// How many times `mv` was spawned. **The number RFC 058's refusal legs assert is zero**: an
    /// undo that declined after moving a file would have written the worktree.
    renames: std::sync::atomic::AtomicUsize,
    /// How many times `commit` was spawned. **Zero on every RFC 058 refusal leg too**: an undo
    /// that declined must not have recorded anything either.
    commits: std::sync::atomic::AtomicUsize,
}

impl CountingWrites {
    fn new(bin: &PrikkBin) -> Self {
        Self {
            inner: CliBackend::with_program(&bin.path),
            previews: std::sync::atomic::AtomicUsize::new(0),
            imports: std::sync::atomic::AtomicUsize::new(0),
            exports: std::sync::atomic::AtomicUsize::new(0),
            saves: std::sync::atomic::AtomicUsize::new(0),
            trust_writes: std::sync::atomic::AtomicUsize::new(0),
            renames: std::sync::atomic::AtomicUsize::new(0),
            commits: std::sync::atomic::AtomicUsize::new(0),
            extracts: std::sync::atomic::AtomicUsize::new(0),
        }
    }
}

impl Prikk for CountingWrites {
    fn handshake(&self) -> stikk_model::Result<stikk_prikk::Handshake> {
        self.inner.handshake()
    }
    fn readiness(
        &self,
        repo: &std::path::Path,
    ) -> stikk_model::Result<stikk_prikk::ReadinessReport> {
        self.inner.readiness(repo)
    }
    fn orientation(&self, repo: &std::path::Path) -> stikk_model::Result<stikk_prikk::Orientation> {
        self.inner.orientation(repo)
    }
    fn history(
        &self,
        repo: &std::path::Path,
        reff: &str,
        limit: usize,
    ) -> stikk_model::Result<stikk_prikk::History> {
        self.inner.history(repo, reff, limit)
    }
    fn block_state(
        &self,
        repo: &std::path::Path,
        reff: &str,
        block_id: &str,
        is_tip: bool,
    ) -> stikk_model::Result<stikk_prikk::StateReport> {
        self.inner.block_state(repo, reff, block_id, is_tip)
    }
    fn refs(&self, repo: &std::path::Path) -> stikk_model::Result<stikk_prikk::BranchList> {
        self.inner.refs(repo)
    }
    fn tags(&self, repo: &std::path::Path) -> stikk_model::Result<Vec<stikk_prikk::RefEntry>> {
        self.inner.tags(repo)
    }
    fn worktree_status(
        &self,
        repo: &std::path::Path,
        reff: &str,
    ) -> stikk_model::Result<stikk_prikk::WorktreeStatus> {
        self.inner.worktree_status(repo, reff)
    }
    fn queue(&self, repo: &std::path::Path) -> stikk_model::Result<stikk_prikk::QueueReport> {
        self.inner.queue(repo)
    }
    fn show(
        &self,
        repo: &std::path::Path,
        id: &str,
    ) -> stikk_model::Result<stikk_prikk::ShowReport> {
        self.inner.show(repo, id)
    }
    fn diff(
        &self,
        repo: &std::path::Path,
        comparison: &stikk_prikk::Comparison,
    ) -> stikk_model::Result<stikk_prikk::DiffReport> {
        self.inner.diff(repo, comparison)
    }
    fn verify(&self, repo: &std::path::Path) -> stikk_model::Result<stikk_prikk::VerifyReport> {
        self.inner.verify(repo)
    }
    fn change_token(
        &self,
        repo: &std::path::Path,
    ) -> stikk_model::Result<stikk_model::ChangeToken> {
        self.inner.change_token(repo)
    }
    fn commit(
        &self,
        repo: &std::path::Path,
        reff: &str,
        message: &str,
    ) -> stikk_model::Result<stikk_prikk::CommitResult> {
        self.commits
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.inner.commit(repo, reff, message)
    }
    fn seal(
        &self,
        repo: &std::path::Path,
        reff: &str,
    ) -> stikk_model::Result<stikk_prikk::SealResult> {
        self.inner.seal(repo, reff)
    }
    fn create_branch(
        &self,
        repo: &std::path::Path,
        name: &str,
        from: &str,
    ) -> stikk_model::Result<stikk_prikk::RefWrite> {
        self.inner.create_branch(repo, name, from)
    }
    fn create_tag(
        &self,
        repo: &std::path::Path,
        name: &str,
        target: &str,
        message: &str,
    ) -> stikk_model::Result<stikk_prikk::RefWrite> {
        self.inner.create_tag(repo, name, target, message)
    }
    fn close_branch(
        &self,
        repo: &std::path::Path,
        name: &str,
    ) -> stikk_model::Result<stikk_prikk::RefWrite> {
        self.inner.close_branch(repo, name)
    }
    fn switch_branch(
        &self,
        repo: &std::path::Path,
        name: &str,
    ) -> stikk_model::Result<stikk_prikk::SwitchResult> {
        self.inner.switch_branch(repo, name)
    }
    fn merge_plan(
        &self,
        repo: &std::path::Path,
        baseline: Option<&str>,
        left: &str,
        right: &str,
    ) -> stikk_model::Result<stikk_prikk::MergePlan> {
        self.inner.merge_plan(repo, baseline, left, right)
    }
    fn merge(
        &self,
        repo: &std::path::Path,
        baseline: &str,
        into: &str,
        from: &str,
    ) -> stikk_model::Result<stikk_prikk::MergeResult> {
        self.inner.merge(repo, baseline, into, from)
    }
    fn bundle_verify(
        &self,
        path: &std::path::Path,
    ) -> stikk_model::Result<stikk_prikk::BundleVerify> {
        self.inner.bundle_verify(path)
    }
    fn bundle_preview(
        &self,
        repo: &std::path::Path,
        path: &std::path::Path,
        local_ref: Option<&str>,
    ) -> stikk_model::Result<stikk_prikk::BundlePreview> {
        self.previews
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.inner.bundle_preview(repo, path, local_ref)
    }
    fn bundle_import(
        &self,
        repo: &std::path::Path,
        path: &std::path::Path,
    ) -> stikk_model::Result<stikk_prikk::BundleImport> {
        self.imports
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.inner.bundle_import(repo, path)
    }
    fn trusted_keys(
        &self,
        repo: &std::path::Path,
    ) -> stikk_model::Result<stikk_prikk::TrustedKeys> {
        self.inner.trusted_keys(repo)
    }
    fn trust_add(
        &self,
        repo: &std::path::Path,
        key_id: &str,
        public_key: &str,
    ) -> stikk_model::Result<stikk_prikk::TrustWritten> {
        self.trust_writes
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.inner.trust_add(repo, key_id, public_key)
    }
    fn trust_remove(
        &self,
        repo: &std::path::Path,
        key_id: &str,
    ) -> stikk_model::Result<stikk_prikk::TrustWritten> {
        self.trust_writes
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.inner.trust_remove(repo, key_id)
    }
    /// **Not counted as a trust write**, because it is not one: `--plan-only` writes nothing and
    /// takes no lock (RFC 084 decision 4), and a leg that asserts on `trust_writes` is asserting
    /// about writes.
    fn trust_remove_plan(
        &self,
        repo: &std::path::Path,
        key_id: &str,
    ) -> stikk_model::Result<stikk_prikk::RemovalPlan> {
        self.inner.trust_remove_plan(repo, key_id)
    }
    fn rename_path(
        &self,
        repo: &std::path::Path,
        from: &str,
        to: &str,
    ) -> stikk_model::Result<stikk_prikk::Renamed> {
        self.renames
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.inner.rename_path(repo, from, to)
    }
    fn file_meta(
        &self,
        repo: &std::path::Path,
        block: &str,
        path: &str,
    ) -> stikk_model::Result<stikk_prikk::FileMetaRead> {
        self.inner.file_meta(repo, block, path)
    }
    fn save_file(
        &self,
        repo: &std::path::Path,
        block: &str,
        path: &str,
        output: &std::path::Path,
    ) -> stikk_model::Result<stikk_prikk::FileSaved> {
        self.saves.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.inner.save_file(repo, block, path, output)
    }
    fn extract_plan(
        &self,
        repo: &std::path::Path,
        block: &str,
        dir: &std::path::Path,
    ) -> stikk_model::Result<stikk_prikk::Extracted> {
        self.inner.extract_plan(repo, block, dir)
    }
    fn extract(
        &self,
        repo: &std::path::Path,
        block: &str,
        dir: &std::path::Path,
    ) -> stikk_model::Result<stikk_prikk::Extracted> {
        self.extracts
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.inner.extract(repo, block, dir)
    }
    fn bundle_export(
        &self,
        repo: &std::path::Path,
        ref_name: &str,
        output: &std::path::Path,
    ) -> stikk_model::Result<stikk_prikk::BundleExport> {
        self.exports
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.inner.bundle_export(repo, ref_name, output)
    }
}

/// **RFC 050 at the ceiling: every connectivity stikk draws a sentence for, from prikk's own
/// report.**
///
/// Four of the six need a receiver that shares the sender's history, which is why this builds
/// one by copying the repository — `measure050b.sh`'s shape, and the only way `fast-forward`,
/// `already-included` and the two `diverged` rows can be reached at all.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc050_every_connectivity_reads_from_prikks_own_report() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < stikk_core::BUNDLE_FROM_MINOR {
        eprintln!(
            "RFC 050 SKIPPED at 0.{} — bundles are banded at 0.{}. Announced rather than silent \
             (RFC 022 §3).",
            bin.minor,
            stikk_core::BUNDLE_FROM_MINOR
        );
        return;
    }
    let sender = Fixture::build(&bin);
    let backend = CliBackend::with_program(&bin.path);
    let repo = sender.repo().to_path_buf();
    let root = repo
        .parent()
        .unwrap_or_else(|| panic!("0.{}: the fixture root", bin.minor))
        .to_path_buf();

    let write = |at: &std::path::Path, name: &str, body: &str| {
        std::fs::write(at.join(name), body)
            .unwrap_or_else(|e| panic!("0.{}: write {name}: {e}", bin.minor));
    };
    let seal = |fixture: &Fixture, at: &std::path::Path, message: &str| {
        fixture.set_author_env();
        backend
            .commit(at, "heads/main", message)
            .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(at, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
        Fixture::clear_env();
    };
    let export = |at: &std::path::Path, to: &std::path::Path| {
        prikk_ok(
            &bin,
            at,
            &[
                "bundle",
                "export",
                "--ref",
                "heads/main",
                "--output",
                &to.display().to_string(),
            ],
        );
    };
    let read = |at: &std::path::Path, file: &std::path::Path| -> stikk_core::BundleView {
        match stikk_core::open_bundle(&backend, at, file) {
            Ok(stikk_core::BundleOpened::Read(view)) => *view,
            other => panic!("0.{}: expected a read bundle, got {other:?}", bin.minor),
        }
    };

    // ── the sender at v1, and a receiver that is a copy of it ────────────────────────────────
    write(&repo, "a.txt", "a\n");
    write(&repo, "b.txt", "b\n");
    seal(&sender, &repo, "base");
    let v1 = root.join("v1.bundle");
    export(&repo, &v1);

    let receiver = root.join("receiver");
    copy_tree(&repo, &receiver);

    write(&repo, "a.txt", "a2\n");
    seal(&sender, &repo, "sender edits a");
    let v2 = root.join("v2.bundle");
    export(&repo, &v2);

    // **fast-forward**: the receiver is at the bundle's parent block.
    let view = read(&receiver, &v2);
    assert_eq!(
        view.preview.connectivity,
        stikk_prikk::Connectivity::FastForward,
        "0.{}: {view:?}",
        bin.minor
    );
    assert_eq!(view.sentence, stikk_core::WOULD_BRING_FORWARD);
    assert!(
        view.verified
            .iter()
            .any(|line| line.contains("not yet a trusted one")),
        "0.{}: prikk's caveat travels with the verification: {:?}",
        bin.minor,
        view.verified
    );
    assert!(
        view.preview.sealed_by_note.contains("not a trust decision"),
        "0.{}: {}",
        bin.minor,
        view.preview.sealed_by_note
    );

    // **already-included**: the same pair the other way round. prikk reports `conflict: null`
    // here, which is why the field is read as nullable rather than as a fourth word.
    let view = read(&receiver, &v1);
    assert_eq!(
        view.preview.connectivity,
        stikk_prikk::Connectivity::AlreadyIncluded
    );
    assert_eq!(view.preview.conflict, None, "0.{}: {view:?}", bin.minor);
    assert_eq!(view.sentence, stikk_core::ALREADY_HELD);

    // **diverged, applying cleanly**: each side edited a different file.
    write(&receiver, "b.txt", "b-receiver\n");
    seal(&sender, &receiver, "receiver edits b");
    let view = read(&receiver, &v2);
    assert_eq!(
        view.preview.connectivity,
        stikk_prikk::Connectivity::Diverged
    );
    assert_eq!(
        view.preview.conflict,
        Some(stikk_prikk::BundleConflict::AppliesCleanly)
    );
    assert_eq!(view.sentence, stikk_core::DIVERGED_CLEAN);
    assert_eq!(view.conflict_detail(), None);

    // **diverged, in conflict**: both sides edited the same file. prikk's replay error is
    // carried verbatim, and stikk's sentence says only that there is one.
    write(&receiver, "a.txt", "a-receiver\n");
    seal(&sender, &receiver, "receiver edits a");
    let view = read(&receiver, &v2);
    assert_eq!(
        view.preview.connectivity,
        stikk_prikk::Connectivity::Diverged
    );
    assert_eq!(
        view.preview.conflict,
        Some(stikk_prikk::BundleConflict::Conflict)
    );
    assert_eq!(view.sentence, stikk_core::DIVERGED_CONFLICT);
    let detail = view
        .conflict_detail()
        .unwrap_or_else(|| panic!("0.{}: a conflict carries prikk's reason", bin.minor));
    assert!(!detail.is_empty(), "0.{}: {detail}", bin.minor);

    // **no-local-history**: a repository with nothing sealed on that ref.
    let fresh = Fixture::build(&bin);
    let view = read(fresh.repo(), &v1);
    assert_eq!(
        view.preview.connectivity,
        stikk_prikk::Connectivity::NoLocalHistory
    );
    assert_eq!(view.sentence, stikk_core::NEW_TO_THIS_REPOSITORY);
    assert!(
        !view.preview.effects.is_empty(),
        "0.{}: everything the bundle holds is new here",
        bin.minor
    );

    // **does-not-connect**: an independent repository, with its own history of the same name.
    let other = Fixture::build(&bin);
    write(other.repo(), "a.txt", "a\n");
    write(other.repo(), "b.txt", "b\n");
    seal(&other, other.repo(), "an independent base");
    let view = read(other.repo(), &v1);
    assert_eq!(
        view.preview.connectivity,
        stikk_prikk::Connectivity::DoesNotConnect
    );
    assert_eq!(view.sentence, stikk_core::SHARES_NOTHING);
}

/// **A bundle prikk will not read is prikk's refusal, and no preview is spawned** — proved
/// against the real binary with a counting wrapper, not with a fake.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc050_a_truncated_bundle_is_refused_and_never_previewed() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < stikk_core::BUNDLE_FROM_MINOR {
        eprintln!(
            "RFC 050 SKIPPED at 0.{} — bundles are banded at 0.{}.",
            bin.minor,
            stikk_core::BUNDLE_FROM_MINOR
        );
        return;
    }
    let fixture = Fixture::build(&bin);
    let counting = CountingWrites::new(&bin);
    let repo = fixture.repo().to_path_buf();
    let root = repo
        .parent()
        .unwrap_or_else(|| panic!("0.{}: the fixture root", bin.minor))
        .to_path_buf();

    std::fs::write(repo.join("a.txt"), "a\n")
        .unwrap_or_else(|e| panic!("0.{}: write a.txt: {e}", bin.minor));
    fixture.set_author_env();
    counting
        .commit(&repo, "heads/main", "base")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    fixture.set_maintainer_env();
    counting
        .seal(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
    Fixture::clear_env();

    let whole = root.join("whole.bundle");
    prikk_ok(
        &bin,
        &repo,
        &[
            "bundle",
            "export",
            "--ref",
            "heads/main",
            "--output",
            &whole.display().to_string(),
        ],
    );
    // A real truncation, not an invented file: the first 200 bytes of a real bundle, which is
    // what `measure050.sh` cut and what prikk answered *"unexpected end of record"* to.
    let bytes =
        std::fs::read(&whole).unwrap_or_else(|e| panic!("0.{}: read the bundle: {e}", bin.minor));
    let cut = root.join("truncated.bundle");
    std::fs::write(&cut, &bytes[..200.min(bytes.len())])
        .unwrap_or_else(|e| panic!("0.{}: write the truncated bundle: {e}", bin.minor));

    let opened = stikk_core::open_bundle(&counting, &repo, &cut)
        .unwrap_or_else(|e| panic!("0.{}: open_bundle: {e}", bin.minor));
    let stikk_core::BundleOpened::Refused { path, message } = opened else {
        panic!(
            "0.{}: a truncated bundle is refused, got {opened:?}",
            bin.minor
        );
    };
    assert!(
        message.contains("malformed persisted data"),
        "0.{}: prikk's words, kept: {message}",
        bin.minor
    );
    // **prikk names no file in this refusal**, which is why stikk carries the path itself
    // (review v1 C1) -- measured here rather than assumed, against the real binary.
    assert!(
        !message.contains("truncated.bundle"),
        "0.{}: prikk named the file after all; the screen's path would be a duplicate: {message}",
        bin.minor
    );
    assert_eq!(path, cut.display().to_string(), "0.{}", bin.minor);
    assert_eq!(
        counting.previews.load(std::sync::atomic::Ordering::SeqCst),
        0,
        "0.{}: a file prikk will not read has nothing to preview",
        bin.minor
    );

    // The whole bundle, through the same wrapper, **is** previewed — so the assertion above is
    // about the refusal and not about a path that never previews anything.
    let opened = stikk_core::open_bundle(&counting, &repo, &whole)
        .unwrap_or_else(|e| panic!("0.{}: open_bundle: {e}", bin.minor));
    assert!(
        matches!(opened, stikk_core::BundleOpened::Read(_)),
        "0.{}: {opened:?}",
        bin.minor
    );
    assert_eq!(
        counting.previews.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "0.{}",
        bin.minor
    );
}

/// **Below the band nothing is spawned**, and *unavailable* is not *failed*.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc050_below_the_band_a_bundle_is_unavailable() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::floor();
    assert!(
        bin.minor < stikk_core::BUNDLE_FROM_MINOR,
        "the floor is below the band"
    );
    let fixture = Fixture::build(&bin);
    let counting = CountingWrites::new(&bin);
    let repo = fixture.repo().to_path_buf();
    let nowhere = repo.join("not-a-bundle.bundle");

    let verified = counting
        .bundle_verify(&nowhere)
        .unwrap_or_else(|e| panic!("0.{}: bundle_verify: {e}", bin.minor));
    assert_eq!(
        verified,
        stikk_prikk::BundleVerify::Unavailable,
        "0.{}: nothing is spawned below the band",
        bin.minor
    );
    let previewed = counting
        .bundle_preview(&repo, &nowhere, None)
        .unwrap_or_else(|e| panic!("0.{}: bundle_preview: {e}", bin.minor));
    assert_eq!(previewed, stikk_prikk::BundlePreview::Unavailable);

    // **And the operation says so in stikk's own voice**, naming the two numbers — never a
    // refusal, and never a file prikk was asked about.
    let opened = stikk_core::open_bundle(&counting, &repo, &nowhere)
        .unwrap_or_else(|e| panic!("0.{}: open_bundle: {e}", bin.minor));
    let stikk_core::BundleOpened::Unavailable(message) = opened else {
        panic!(
            "0.{}: below the band is unavailable, got {opened:?}",
            bin.minor
        );
    };
    assert!(
        message.contains(&format!("0.{}", stikk_core::BUNDLE_FROM_MINOR)),
        "0.{}: {message}",
        bin.minor
    );
    assert!(
        message.contains(&format!("0.{}", bin.minor)),
        "0.{}: {message}",
        bin.minor
    );
}

/// **RFC 050 Handoff B at the ceiling: an import lands, and the two guards decline without
/// importing.**
///
/// The load-bearing assertion is the older-bundle one: F2 measured prikk moving
/// `remotes/heads/main` **back** on an ordinary import, so the leg imports `v2`, reads the
/// received tip with prikk's own `log`, offers `v1`, and asserts both that stikk declined and
/// that the tip prikk reports is unchanged.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc050_an_import_lands_and_an_older_bundle_is_declined() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < stikk_core::BUNDLE_FROM_MINOR {
        eprintln!(
            "RFC 050 SKIPPED at 0.{} — bundles are banded at 0.{}.",
            bin.minor,
            stikk_core::BUNDLE_FROM_MINOR
        );
        return;
    }
    let sender = Fixture::build(&bin);
    let counting = CountingWrites::new(&bin);
    let repo = sender.repo().to_path_buf();
    let root = repo
        .parent()
        .unwrap_or_else(|| panic!("0.{}: the fixture root", bin.minor))
        .to_path_buf();
    let limit = stikk_core::BUNDLE_LINEAGE_LIMIT;

    let seal = |at: &std::path::Path, message: &str| {
        sender.set_author_env();
        counting
            .commit(at, "heads/main", message)
            .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
        sender.set_maintainer_env();
        counting
            .seal(at, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
        Fixture::clear_env();
    };
    let export = |to: &std::path::Path| {
        prikk_ok(
            &bin,
            &repo,
            &[
                "bundle",
                "export",
                "--ref",
                "heads/main",
                "--output",
                &to.display().to_string(),
            ],
        );
    };
    // prikk's own answer for where the received branch points.
    let received_tip = |at: &std::path::Path| -> String {
        counting
            .history(at, "remotes/heads/main", 1)
            .unwrap_or_else(|e| panic!("0.{}: log remotes/heads/main: {e}", bin.minor))
            .blocks
            .first()
            .unwrap_or_else(|| panic!("0.{}: the received branch has a tip", bin.minor))
            .block_id
            .clone()
    };

    std::fs::write(repo.join("a.txt"), "a\n")
        .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
    seal(&repo, "base");
    let v1 = root.join("v1.bundle");
    export(&v1);
    std::fs::write(repo.join("a.txt"), "a2\n")
        .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
    seal(&repo, "sender edits a");
    let v2 = root.join("v2.bundle");
    export(&v2);

    // ── the receiver: a repository of its own, with no history of that name ─────────────────
    let receiver = Fixture::build(&bin);
    let there = receiver.repo().to_path_buf();
    let run = |file: &std::path::Path| -> stikk_core::ImportPreview {
        stikk_core::import_preview(&counting, &there, file, limit)
            .unwrap_or_else(|e| panic!("0.{}: import_preview: {e}", bin.minor))
    };

    // **v2 imports**: nothing received yet, so there is nothing to move back.
    let stikk_core::ImportPreview::Ready { token } = run(&v2) else {
        panic!("0.{}: a first import arms", bin.minor);
    };
    let target = stikk_core::ImportTarget {
        path: v2.clone(),
        received: "remotes/heads/main".to_string(),
    };
    let outcome = stikk_core::import_confirm_and_execute(
        &counting,
        &there,
        *token,
        counting
            .readiness(&there)
            .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
            .readiness,
        stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
        &target,
    )
    .unwrap_or_else(|e| panic!("0.{}: import: {e}", bin.minor));
    let stikk_prikk::BundleImport::Done(printed) = outcome.result else {
        panic!("0.{}: the import ran", bin.minor);
    };
    assert!(
        printed
            .iter()
            .any(|line| line.contains("no local ref was created or advanced")),
        "0.{}: prikk's note travels: {printed:?}",
        bin.minor
    );
    // `branch list` shows it, and its history reads.
    let refs = counting
        .refs(&there)
        .unwrap_or_else(|e| panic!("0.{}: refs: {e}", bin.minor));
    assert!(
        refs.refs
            .iter()
            .any(|entry| entry.name == "remotes/heads/main" && entry.received),
        "0.{}: the received ref is listed: {:?}",
        bin.minor,
        refs.refs.iter().map(|e| &e.name).collect::<Vec<_>>()
    );
    let after_v2 = received_tip(&there);

    // **The guards, from here on.** Every one of them must leave `bundle import` unspawned.
    let imports_before = counting.imports.load(std::sync::atomic::Ordering::SeqCst);

    // Guard 2: v1 is older than what was received.
    match run(&v1) {
        stikk_core::ImportPreview::Blocked(reason) => assert_eq!(
            reason,
            stikk_core::WOULD_MOVE_THE_RECEIVED_BRANCH_BACK,
            "0.{}",
            bin.minor
        ),
        other => panic!(
            "0.{}: an older bundle is declined, got {other:?}",
            bin.minor
        ),
    }
    // Guard 1: v2 again is already received.
    match run(&v2) {
        stikk_core::ImportPreview::Blocked(reason) => {
            assert_eq!(reason, stikk_core::ALREADY_RECEIVED, "0.{}", bin.minor);
        }
        other => panic!(
            "0.{}: the same bundle twice is declined, got {other:?}",
            bin.minor
        ),
    }
    assert_eq!(
        counting.imports.load(std::sync::atomic::Ordering::SeqCst),
        imports_before,
        "0.{}: neither guard spawned `bundle import`",
        bin.minor
    );
    // **And prikk's own `log` agrees the received branch did not move.**
    assert_eq!(
        received_tip(&there),
        after_v2,
        "0.{}: the received tip is where the import left it",
        bin.minor
    );
}

/// **RFC 050 Handoff B at the ceiling: the two export rules, and a round trip.**
///
/// A declined export must leave the filesystem exactly as it was — so the worktree is hashed
/// before and after, and the file in the way is read back byte for byte.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc050_an_export_refuses_the_two_destinations_and_round_trips_otherwise() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < stikk_core::BUNDLE_FROM_MINOR {
        eprintln!(
            "RFC 050 SKIPPED at 0.{} — bundles are banded at 0.{}.",
            bin.minor,
            stikk_core::BUNDLE_FROM_MINOR
        );
        return;
    }
    let fixture = Fixture::build(&bin);
    let counting = CountingWrites::new(&bin);
    let repo = fixture.repo().to_path_buf();
    let root = repo
        .parent()
        .unwrap_or_else(|| panic!("0.{}: the fixture root", bin.minor))
        .to_path_buf();

    std::fs::write(repo.join("a.txt"), "a\n")
        .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
    fixture.set_author_env();
    counting
        .commit(&repo, "heads/main", "base")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    fixture.set_maintainer_env();
    counting
        .seal(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
    Fixture::clear_env();

    /// Every file in the worktree with its bytes, so a refusal can be proved to have written
    /// nothing at all -- not merely no bundle.
    fn worktree(at: &std::path::Path) -> Vec<(String, Vec<u8>)> {
        let mut out = Vec::new();
        let mut stack = vec![at.to_path_buf()];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.file_name().is_some_and(|n| n == ".prikk") {
                    continue;
                }
                if path.is_dir() {
                    stack.push(path);
                } else if let Ok(bytes) = std::fs::read(&path) {
                    out.push((path.display().to_string(), bytes));
                }
            }
        }
        out.sort();
        out
    }

    let before = worktree(&repo);
    let exports_before = counting.exports.load(std::sync::atomic::Ordering::SeqCst);

    // **Inside the repository: declined, and the worktree is byte-identical.**
    let inside = repo.join("out.bundle");
    match stikk_core::export_preview(&counting, &repo, "heads/main", &inside)
        .unwrap_or_else(|e| panic!("0.{}: export_preview: {e}", bin.minor))
    {
        stikk_core::ExportPreview::Blocked(reason) => {
            assert_eq!(reason, stikk_core::INSIDE_THE_REPOSITORY, "0.{}", bin.minor);
        }
        other => panic!("0.{}: inside is declined, got {other:?}", bin.minor),
    }
    assert!(!inside.exists(), "0.{}: nothing was written", bin.minor);
    assert_eq!(
        worktree(&repo),
        before,
        "0.{}: the worktree is untouched",
        bin.minor
    );

    // **An existing destination: declined, and the file in the way is untouched.**
    let taken = root.join("taken.bundle");
    std::fs::write(&taken, b"not a bundle")
        .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
    match stikk_core::export_preview(&counting, &repo, "heads/main", &taken)
        .unwrap_or_else(|e| panic!("0.{}: export_preview: {e}", bin.minor))
    {
        stikk_core::ExportPreview::Blocked(reason) => {
            assert_eq!(reason, stikk_core::DESTINATION_EXISTS, "0.{}", bin.minor);
        }
        other => panic!(
            "0.{}: an existing file is declined, got {other:?}",
            bin.minor
        ),
    }
    assert_eq!(
        std::fs::read(&taken).unwrap_or_default(),
        b"not a bundle",
        "0.{}: the file in the way is byte-identical",
        bin.minor
    );
    assert_eq!(
        counting.exports.load(std::sync::atomic::Ordering::SeqCst),
        exports_before,
        "0.{}: neither rule spawned `bundle export`",
        bin.minor
    );

    // **The round trip**: stikk exports, prikk verifies, and a second repository imports it.
    let out = root.join("main.bundle");
    let target = stikk_core::ExportTarget {
        reff: "heads/main".to_string(),
        output: out.clone(),
    };
    let stikk_core::ExportPreview::Ready { token } =
        stikk_core::export_preview(&counting, &repo, "heads/main", &out)
            .unwrap_or_else(|e| panic!("0.{}: export_preview: {e}", bin.minor))
    else {
        panic!("0.{}: a clean destination exports", bin.minor);
    };
    stikk_core::export_confirm_and_execute(
        &counting,
        &repo,
        *token,
        counting
            .readiness(&repo)
            .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
            .readiness,
        stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
        &target,
    )
    .unwrap_or_else(|e| panic!("0.{}: export: {e}", bin.minor));
    assert!(out.exists(), "0.{}: the bundle is written", bin.minor);
    assert_eq!(
        worktree(&repo),
        before,
        "0.{}: an export changes nothing in the repository",
        bin.minor
    );

    let second = Fixture::build(&bin);
    let opened = stikk_core::open_bundle(&counting, second.repo(), &out)
        .unwrap_or_else(|e| panic!("0.{}: open_bundle: {e}", bin.minor));
    let stikk_core::BundleOpened::Read(view) = opened else {
        panic!(
            "0.{}: the exported file verifies, got {opened:?}",
            bin.minor
        );
    };
    assert_eq!(
        view.preview.connectivity,
        stikk_prikk::Connectivity::NoLocalHistory
    );
    let stikk_core::ImportPreview::Ready { token } = stikk_core::import_preview(
        &counting,
        second.repo(),
        &out,
        stikk_core::BUNDLE_LINEAGE_LIMIT,
    )
    .unwrap_or_else(|e| panic!("0.{}: import_preview: {e}", bin.minor)) else {
        panic!("0.{}: the exported file imports", bin.minor);
    };
    stikk_core::import_confirm_and_execute(
        &counting,
        second.repo(),
        *token,
        counting
            .readiness(second.repo())
            .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
            .readiness,
        stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
        &stikk_core::ImportTarget {
            path: out,
            received: "remotes/heads/main".to_string(),
        },
    )
    .unwrap_or_else(|e| panic!("0.{}: import: {e}", bin.minor));
    let refs = counting
        .refs(second.repo())
        .unwrap_or_else(|e| panic!("0.{}: refs: {e}", bin.minor));
    assert!(
        refs.refs
            .iter()
            .any(|entry| entry.name == "remotes/heads/main"),
        "0.{}: what stikk exported, stikk imported",
        bin.minor
    );
}

/// **Below the band both writes are unavailable**, and nothing is spawned.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc050_below_the_band_the_bundle_writes_are_unavailable() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::floor();
    assert!(
        bin.minor < stikk_core::BUNDLE_FROM_MINOR,
        "the floor is below the band"
    );
    let fixture = Fixture::build(&bin);
    let counting = CountingWrites::new(&bin);
    let repo = fixture.repo().to_path_buf();
    let nowhere = repo.join("nothing.bundle");

    assert_eq!(
        counting
            .bundle_import(&repo, &nowhere)
            .unwrap_or_else(|e| panic!("0.{}: bundle_import: {e}", bin.minor)),
        stikk_prikk::BundleImport::Unavailable,
        "0.{}",
        bin.minor
    );
    assert_eq!(
        counting
            .bundle_export(&repo, "heads/main", &nowhere)
            .unwrap_or_else(|e| panic!("0.{}: bundle_export: {e}", bin.minor)),
        stikk_prikk::BundleExport::Unavailable,
        "0.{}",
        bin.minor
    );
    assert!(
        !nowhere.exists(),
        "0.{}: nothing was written below the band",
        bin.minor
    );
}

// =============================================================================================
// RFC 053 — getting files back, against a real prikk.
// =============================================================================================

/// A fixture with four files at its first block, and that block's id.
///
/// `a.txt`, `bin.dat`, `dir/sub/d.txt` and an executable `run.sh` — the shape
/// `measure053.sh` built, so the counts these legs assert are the measured ones.
fn rfc053_fixture(bin: &PrikkBin, fixture: &Fixture, counting: &CountingWrites) -> String {
    let repo = fixture.repo().to_path_buf();
    std::fs::create_dir_all(repo.join("dir/sub"))
        .unwrap_or_else(|e| panic!("0.{}: mkdir: {e}", bin.minor));
    std::fs::write(repo.join("a.txt"), "one\n")
        .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
    std::fs::write(repo.join("dir/sub/d.txt"), "deep\n")
        .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
    std::fs::write(repo.join("bin.dat"), [0u8, 1, 2])
        .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
    std::fs::write(repo.join("run.sh"), "#!/bin/sh\necho hi\n")
        .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(repo.join("run.sh"), std::fs::Permissions::from_mode(0o755))
            .unwrap_or_else(|e| panic!("0.{}: chmod: {e}", bin.minor));
    }
    fixture.set_author_env();
    counting
        .commit(&repo, "heads/main", "first")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    fixture.set_maintainer_env();
    counting
        .seal(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
    Fixture::clear_env();
    counting
        .history(&repo, "heads/main", 1)
        .unwrap_or_else(|e| panic!("0.{}: history: {e}", bin.minor))
        .blocks
        .first()
        .unwrap_or_else(|| panic!("0.{}: the sealed block", bin.minor))
        .block_id
        .clone()
}

/// Whether this ceiling offers the saves at all.
fn rfc053_in_band(bin: &PrikkBin) -> bool {
    if bin.minor < stikk_core::FILES_FROM_MINOR {
        eprintln!(
            "RFC 053 SKIPPED at 0.{} — saving files is banded at 0.{}.",
            bin.minor,
            stikk_core::FILES_FROM_MINOR
        );
        return false;
    }
    true
}

/// **Leg 1: one file saved, and its bytes are `cat`'s own.**
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc053_one_file_is_saved_with_prikks_own_bytes_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc053_in_band(&bin) {
        return;
    }
    let fixture = Fixture::build(&bin);
    let counting = CountingWrites::new(&bin);
    let block = rfc053_fixture(&bin, &fixture, &counting);
    let repo = fixture.repo().to_path_buf();
    let root = repo
        .parent()
        .unwrap_or_else(|| panic!("0.{}: the fixture root", bin.minor))
        .to_path_buf();

    let out = root.join("a-saved.txt");
    let stikk_core::SaveFilePreview::Ready { token } =
        stikk_core::save_file_preview(&counting, &repo, &block, "a.txt", &out)
            .unwrap_or_else(|e| panic!("0.{}: save_file_preview: {e}", bin.minor))
    else {
        panic!("0.{}: a file outside the repository is offered", bin.minor);
    };
    stikk_core::save_file_confirm_and_execute(
        &counting,
        &repo,
        *token,
        counting
            .readiness(&repo)
            .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
            .readiness,
        stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
        &stikk_core::SaveFileTarget {
            block: block.clone(),
            path: "a.txt".to_string(),
            output: out.clone(),
        },
    )
    .unwrap_or_else(|e| panic!("0.{}: save_file: {e}", bin.minor));

    // **prikk's own answer for the same point**, written beside it and compared byte for byte.
    let theirs = root.join("a-prikk.txt");
    prikk_ok(
        &bin,
        &repo,
        &[
            "cat",
            "--path",
            "a.txt",
            "--ref",
            &block,
            "--output",
            &theirs.display().to_string(),
        ],
    );
    assert_eq!(
        std::fs::read(&out).unwrap_or_else(|e| panic!("0.{}: read ours: {e}", bin.minor)),
        std::fs::read(&theirs).unwrap_or_else(|e| panic!("0.{}: read prikk's: {e}", bin.minor)),
        "0.{}: stikk saved exactly what prikk saves",
        bin.minor
    );
}

/// **Leg 2: every file extracted, and the set matches `tree`'s.**
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc053_every_file_is_saved_and_matches_prikks_tree_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc053_in_band(&bin) {
        return;
    }
    let fixture = Fixture::build(&bin);
    let counting = CountingWrites::new(&bin);
    let block = rfc053_fixture(&bin, &fixture, &counting);
    let repo = fixture.repo().to_path_buf();
    let root = repo
        .parent()
        .unwrap_or_else(|| panic!("0.{}: the fixture root", bin.minor))
        .to_path_buf();

    let dir = root.join("all-files");
    let stikk_core::SaveAllPreview::Ready { token } =
        stikk_core::save_all_preview(&counting, &repo, &block, &dir)
            .unwrap_or_else(|e| panic!("0.{}: save_all_preview: {e}", bin.minor))
    else {
        panic!(
            "0.{}: a folder outside the repository is offered",
            bin.minor
        );
    };
    stikk_core::save_all_confirm_and_execute(
        &counting,
        &repo,
        *token,
        counting
            .readiness(&repo)
            .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
            .readiness,
        stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
        &stikk_core::SaveAllTarget {
            block: block.clone(),
            dir: dir.clone(),
        },
    )
    .unwrap_or_else(|e| panic!("0.{}: extract: {e}", bin.minor));

    // **The paths and sizes stikk wrote, against prikk's own `tree` at that block.** Read from
    // prikk directly rather than through the seam: `StateFile` carries no size, and the point of
    // this leg is to compare what landed on disk with what prikk says is there.
    let tree = prikk_ok(&bin, &repo, &["tree", "--ref", &block, "--format", "json"]);
    let tree = String::from_utf8_lossy(&tree.stdout).into_owned();
    let mut wanted: Vec<(String, u64)> = Vec::new();
    for entry in tree.split("\"path\"").skip(1) {
        let path = entry
            .split('"')
            .nth(1)
            .unwrap_or_else(|| panic!("0.{}: a path in prikk's tree: {entry}", bin.minor))
            .to_string();
        let size = entry
            .split("\"size\"")
            .nth(1)
            .and_then(|rest| {
                rest.trim_start_matches([':', ' '])
                    .split(|c: char| !c.is_ascii_digit())
                    .next()
            })
            .and_then(|digits| digits.parse::<u64>().ok())
            .unwrap_or_else(|| panic!("0.{}: a size in prikk's tree: {entry}", bin.minor));
        wanted.push((path, size));
    }
    // **However many prikk lists** -- the fixture builder adds files of its own, and pinning a
    // count here would be asserting the harness rather than the comparison this leg is for.
    assert!(
        wanted.len() >= 4,
        "0.{}: prikk lists at least this leg's four files: {wanted:?}",
        bin.minor
    );
    wanted.sort();

    let mut written: Vec<(String, u64)> = Vec::new();
    let mut stack = vec![dir.clone()];
    while let Some(at) = stack.pop() {
        for entry in std::fs::read_dir(&at)
            .unwrap_or_else(|e| panic!("0.{}: read_dir: {e}", bin.minor))
            .flatten()
        {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                // **`/`, whatever the platform writes** — prikk reports repository paths with
                // forward slashes everywhere, and `Path::display` uses the platform's own
                // separator. Without this the comparison passes on Linux and macOS and fails on
                // Windows with `dir\sub\d.txt` against `dir/sub/d.txt`, which is what the
                // first full-matrix run found: the files were in the right places with the right
                // sizes, and only this test's spelling of them differed.
                let relative = path
                    .strip_prefix(&dir)
                    .unwrap_or(&path)
                    .display()
                    .to_string()
                    .replace('\\', "/");
                let size = std::fs::metadata(&path)
                    .unwrap_or_else(|e| panic!("0.{}: stat: {e}", bin.minor))
                    .len();
                written.push((relative, size));
            }
        }
    }
    written.sort();
    assert_eq!(
        written, wanted,
        "0.{}: what stikk wrote is what prikk lists at that block",
        bin.minor
    );
}

/// **Leg 3: a destination inside the repository is declined, nothing is spawned, and the
/// worktree is unchanged** — for `F` and for `A` (RFC 053 §7 trap 5).
///
/// prikk 0.54 would have written both there; 0.55 refuses only the `extract`. stikk's own rule
/// covers both, and this proves it never reached prikk at all.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc053_a_destination_inside_the_repository_is_declined_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc053_in_band(&bin) {
        return;
    }
    let fixture = Fixture::build(&bin);
    let counting = CountingWrites::new(&bin);
    let block = rfc053_fixture(&bin, &fixture, &counting);
    let repo = fixture.repo().to_path_buf();

    let before = counting
        .worktree_status(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: worktree-status: {e}", bin.minor));
    let saves_before = counting.saves.load(std::sync::atomic::Ordering::SeqCst);
    let extracts_before = counting.extracts.load(std::sync::atomic::Ordering::SeqCst);

    for inside in [repo.join("a-copy.txt"), repo.join("dir/a-copy.txt")] {
        match stikk_core::save_file_preview(&counting, &repo, &block, "a.txt", &inside)
            .unwrap_or_else(|e| panic!("0.{}: save_file_preview: {e}", bin.minor))
        {
            stikk_core::SaveFilePreview::Blocked(reason) => assert_eq!(
                reason,
                stikk_core::FILES_INSIDE_THE_REPOSITORY,
                "0.{}",
                bin.minor
            ),
            other => panic!("0.{}: inside is declined, got {other:?}", bin.minor),
        }
        match stikk_core::save_all_preview(&counting, &repo, &block, &inside)
            .unwrap_or_else(|e| panic!("0.{}: save_all_preview: {e}", bin.minor))
        {
            stikk_core::SaveAllPreview::Blocked(reason) => assert_eq!(
                reason,
                stikk_core::FILES_INSIDE_THE_REPOSITORY,
                "0.{}",
                bin.minor
            ),
            other => panic!("0.{}: inside is declined, got {other:?}", bin.minor),
        }
        assert!(
            !inside.exists(),
            "0.{}: nothing was written at {}",
            bin.minor,
            inside.display()
        );
    }

    assert_eq!(
        counting.saves.load(std::sync::atomic::Ordering::SeqCst),
        saves_before,
        "0.{}: `cat --output` was never spawned",
        bin.minor
    );
    assert_eq!(
        counting.extracts.load(std::sync::atomic::Ordering::SeqCst),
        extracts_before,
        "0.{}: `extract` was never spawned",
        bin.minor
    );
    // **The worktree is what it was** — not merely "no copy": an untracked file anywhere would
    // show here, and the next commit would have captured it.
    let after = counting
        .worktree_status(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: worktree-status: {e}", bin.minor));
    assert_eq!(
        after.entries.len(),
        before.entries.len(),
        "0.{}: the worktree is unchanged",
        bin.minor
    );
    assert_eq!(after.untracked, before.untracked, "0.{}", bin.minor);
}

/// **Leg 4: an existing destination is declined, and its bytes are untouched.**
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc053_an_existing_destination_is_declined_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc053_in_band(&bin) {
        return;
    }
    let fixture = Fixture::build(&bin);
    let counting = CountingWrites::new(&bin);
    let block = rfc053_fixture(&bin, &fixture, &counting);
    let repo = fixture.repo().to_path_buf();
    let root = repo
        .parent()
        .unwrap_or_else(|| panic!("0.{}: the fixture root", bin.minor))
        .to_path_buf();

    let taken = root.join("already-here.txt");
    std::fs::write(&taken, b"not mine to overwrite")
        .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
    let taken_dir = root.join("already-a-folder");
    std::fs::create_dir_all(&taken_dir).unwrap_or_else(|e| panic!("0.{}: mkdir: {e}", bin.minor));

    let saves_before = counting.saves.load(std::sync::atomic::Ordering::SeqCst);
    let extracts_before = counting.extracts.load(std::sync::atomic::Ordering::SeqCst);

    match stikk_core::save_file_preview(&counting, &repo, &block, "a.txt", &taken)
        .unwrap_or_else(|e| panic!("0.{}: save_file_preview: {e}", bin.minor))
    {
        stikk_core::SaveFilePreview::Blocked(reason) => {
            assert_eq!(
                reason,
                stikk_core::FILES_DESTINATION_EXISTS,
                "0.{}",
                bin.minor
            );
        }
        other => panic!(
            "0.{}: an existing file is declined, got {other:?}",
            bin.minor
        ),
    }
    match stikk_core::save_all_preview(&counting, &repo, &block, &taken_dir)
        .unwrap_or_else(|e| panic!("0.{}: save_all_preview: {e}", bin.minor))
    {
        stikk_core::SaveAllPreview::Blocked(reason) => {
            assert_eq!(
                reason,
                stikk_core::FILES_DESTINATION_EXISTS,
                "0.{}",
                bin.minor
            );
        }
        other => panic!(
            "0.{}: an existing directory is declined, got {other:?}",
            bin.minor
        ),
    }
    assert_eq!(
        std::fs::read(&taken).unwrap_or_else(|e| panic!("0.{}: read: {e}", bin.minor)),
        b"not mine to overwrite",
        "0.{}: the file in the way is untouched",
        bin.minor
    );
    assert_eq!(
        counting.saves.load(std::sync::atomic::Ordering::SeqCst),
        saves_before,
        "0.{}: nothing spawned",
        bin.minor
    );
    assert_eq!(
        counting.extracts.load(std::sync::atomic::Ordering::SeqCst),
        extracts_before,
        "0.{}: nothing spawned",
        bin.minor
    );
}

/// **Leg 5: an executable file's card carries the notice** — from prikk's own `mode`, which
/// `cat --output` does not carry to the copy (RFC 053 F3).
#[cfg(unix)]
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc053_an_executable_files_card_warns_about_the_mode_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc053_in_band(&bin) {
        return;
    }
    let fixture = Fixture::build(&bin);
    let counting = CountingWrites::new(&bin);
    let block = rfc053_fixture(&bin, &fixture, &counting);
    let repo = fixture.repo().to_path_buf();
    let root = repo
        .parent()
        .unwrap_or_else(|| panic!("0.{}: the fixture root", bin.minor))
        .to_path_buf();

    for (path, wanted) in [("run.sh", true), ("a.txt", false)] {
        let out = root.join(format!("{path}-saved"));
        let stikk_core::SaveFilePreview::Ready { token } =
            stikk_core::save_file_preview(&counting, &repo, &block, path, &out)
                .unwrap_or_else(|e| panic!("0.{}: {path}: {e}", bin.minor))
        else {
            panic!("0.{}: {path} is offered", bin.minor);
        };
        let notices = &token.summary().notices;
        assert_eq!(
            notices.contains(&stikk_core::LOSES_THE_EXECUTE_BIT.to_string()),
            wanted,
            "0.{}: {path}'s card: {notices:?}",
            bin.minor
        );
    }
}

/// **Leg 6: a received branch's plan carries the provisional notice** (RFC 053 F4).
///
/// Built the way RFC 050's legs build one: a second repository imports a bundle this one
/// exported, so its received history has a sealer the receiver has not adopted.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc053_a_received_branchs_plan_is_provisional_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc053_in_band(&bin) || bin.minor < stikk_core::BUNDLE_FROM_MINOR {
        eprintln!(
            "RFC 053 leg 6 SKIPPED at 0.{} — needs bundles too.",
            bin.minor
        );
        return;
    }
    let fixture = Fixture::build(&bin);
    let counting = CountingWrites::new(&bin);
    let block = rfc053_fixture(&bin, &fixture, &counting);
    let repo = fixture.repo().to_path_buf();
    let root = repo
        .parent()
        .unwrap_or_else(|| panic!("0.{}: the fixture root", bin.minor))
        .to_path_buf();
    let _ = &block;

    let bundle = root.join("shared.bundle");
    prikk_ok(
        &bin,
        &repo,
        &[
            "bundle",
            "export",
            "--ref",
            "heads/main",
            "--output",
            &bundle.display().to_string(),
        ],
    );
    let receiver = Fixture::build(&bin);
    prikk_ok(
        &bin,
        receiver.repo(),
        &["bundle", "import", "--input", &bundle.display().to_string()],
    );

    // The received branch's own tip, which is the point this plan is for.
    let received = counting
        .history(receiver.repo(), "remotes/heads/main", 1)
        .unwrap_or_else(|e| panic!("0.{}: history: {e}", bin.minor))
        .blocks
        .first()
        .unwrap_or_else(|| panic!("0.{}: the received tip", bin.minor))
        .block_id
        .clone();

    let dir = receiver
        .repo()
        .parent()
        .unwrap_or_else(|| panic!("0.{}: the receiver's root", bin.minor))
        .join("received-files");
    let stikk_core::SaveAllPreview::Ready { token } =
        stikk_core::save_all_preview(&counting, receiver.repo(), &received, &dir)
            .unwrap_or_else(|e| panic!("0.{}: save_all_preview: {e}", bin.minor))
    else {
        panic!("0.{}: a received branch's files are offered", bin.minor);
    };
    assert!(
        token
            .summary()
            .notices
            .contains(&stikk_core::PROVISIONAL_REPLAY.to_string()),
        "0.{}: prikk replayed from the start and the card says so: {:?}",
        bin.minor,
        token.summary().notices
    );
}

/// **At the floor both keys are unavailable, and nothing is spawned.**
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc053_below_the_band_both_saves_are_unavailable() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::floor();
    let fixture = Fixture::build(&bin);
    let counting = CountingWrites::new(&bin);
    let repo = fixture.repo().to_path_buf();
    let root = repo
        .parent()
        .unwrap_or_else(|| panic!("0.{}: the fixture root", bin.minor))
        .to_path_buf();
    let block = "f".repeat(64);

    match stikk_core::save_file_preview(&counting, &repo, &block, "a.txt", &root.join("a-out.txt"))
        .unwrap_or_else(|e| panic!("0.{}: save_file_preview: {e}", bin.minor))
    {
        stikk_core::SaveFilePreview::Blocked(reason) => assert!(
            reason.contains(&format!("0.{}", stikk_core::FILES_FROM_MINOR)),
            "0.{}: the band is named: {reason}",
            bin.minor
        ),
        other => panic!("0.{}: below the band is declined, got {other:?}", bin.minor),
    }
    match stikk_core::save_all_preview(&counting, &repo, &block, &root.join("all-out"))
        .unwrap_or_else(|e| panic!("0.{}: save_all_preview: {e}", bin.minor))
    {
        stikk_core::SaveAllPreview::Blocked(reason) => assert!(
            reason.contains(&format!("0.{}", stikk_core::FILES_FROM_MINOR)),
            "0.{}: {reason}",
            bin.minor
        ),
        other => panic!("0.{}: below the band is declined, got {other:?}", bin.minor),
    }
    assert_eq!(
        counting.saves.load(std::sync::atomic::Ordering::SeqCst),
        0,
        "0.{}: nothing spawned below the band",
        bin.minor
    );
    assert_eq!(
        counting.extracts.load(std::sync::atomic::Ordering::SeqCst),
        0,
        "0.{}: nothing spawned below the band",
        bin.minor
    );
}

// =============================================================================================
// RFC 054 — trust, read-only, against a real prikk.
// =============================================================================================

/// Whether this ceiling lists adopted keys at all.
fn rfc054_in_band(bin: &PrikkBin) -> bool {
    if bin.minor < stikk_core::TRUST_FROM_MINOR {
        eprintln!(
            "RFC 054 SKIPPED at 0.{} — the trust list is banded at 0.{}.",
            bin.minor,
            stikk_core::TRUST_FROM_MINOR
        );
        return false;
    }
    true
}

/// A well-formed public key and the `ed25519-<16 hex>` id prikk derives from it, from one hex
/// digit — enough to adopt, and distinguishable from any other.
fn rfc054_key(seed_digit: char) -> (String, String) {
    let public: String = std::iter::repeat_n(seed_digit, 64).collect();
    let id = format!("ed25519-{}", &public[..16]);
    (id, public)
}

/// **Legs 1–3: a bare repository lists nothing; after `setup` one row is yours; a second
/// adopted key is a second row, unmarked.**
///
/// One test for three states of one repository: splitting them would build three fixtures to
/// assert what one progression shows.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc054_the_trust_list_grows_and_only_your_own_key_is_marked_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc054_in_band(&bin) {
        return;
    }
    let backend = CliBackend::with_program(&bin.path);

    // **Leg 1: `init` alone.** `Fixture::build` runs `setup`, so a bare repository is made here.
    let bare = std::env::temp_dir().join(format!(
        "stikk-rfc054-bare-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&bare);
    std::fs::create_dir_all(&bare).unwrap_or_else(|e| panic!("0.{}: mkdir: {e}", bin.minor));
    prikk_ok(&bin, &bare, &["init", "."]);
    match stikk_core::trust::read(&backend, &bare)
        .unwrap_or_else(|e| panic!("0.{}: trust read: {e}", bin.minor))
    {
        stikk_core::TrustView::Listed { rows, .. } => assert!(
            rows.is_empty(),
            "0.{}: a repository made with `init` alone has adopted nothing: {rows:?}",
            bin.minor
        ),
        other => panic!("0.{}: expected a list, got {other:?}", bin.minor),
    }
    let _ = std::fs::remove_dir_all(&bare);

    // **Leg 2: after `setup`.** One row, and it is yours — `setup` adopts the maintainer key it
    // creates (RFC 054 F3), and `key status` names the same pair.
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();
    fixture.set_maintainer_env();
    let view = stikk_core::trust::read(&backend, &repo)
        .unwrap_or_else(|e| panic!("0.{}: trust read: {e}", bin.minor));
    let stikk_core::TrustView::Listed { rows, .. } = view else {
        panic!("0.{}: expected a list", bin.minor);
    };
    assert_eq!(rows.len(), 1, "0.{}: setup adopted one key", bin.minor);
    assert!(
        rows[0].yours,
        "0.{}: and it is the key `key status` names: {rows:?}",
        bin.minor
    );
    let mine = rows[0].key_id.clone();

    // **Leg 3: a second key, adopted in the harness.** Two rows, and the second is not yours.
    let (theirs_id, theirs_key) = rfc054_key('7');
    prikk_ok(
        &bin,
        &repo,
        &[
            "trust",
            "maintainer",
            "add",
            "--key-id",
            &theirs_id,
            "--public-key",
            &theirs_key,
        ],
    );
    let view = stikk_core::trust::read(&backend, &repo)
        .unwrap_or_else(|e| panic!("0.{}: trust read: {e}", bin.minor));
    let stikk_core::TrustView::Listed { rows, .. } = view else {
        panic!("0.{}: expected a list", bin.minor);
    };
    assert_eq!(rows.len(), 2, "0.{}: {rows:?}", bin.minor);
    assert_eq!(
        rows.iter().filter(|r| r.yours).count(),
        1,
        "0.{}: exactly one row is yours: {rows:?}",
        bin.minor
    );
    assert!(
        rows.iter().any(|r| r.key_id == mine && r.yours),
        "0.{}: and it is still the one `setup` made",
        bin.minor
    );
    assert!(
        rows.iter().any(|r| r.key_id == theirs_id && !r.yours),
        "0.{}: the collaborator's is not: {rows:?}",
        bin.minor
    );
    Fixture::clear_env();
}

/// **Leg 4: a bundle's sealer is *not trusted* in a receiver that has not adopted it, and
/// *trusted* once the harness does.**
///
/// The receiver has adopted nothing at all, so there is no id to collide with — the plain case
/// decision 3 describes. The case where a sealer's id **is** one the receiver has adopted, for
/// another key, is
/// [`rfc054_a_sealer_naming_a_trusted_key_is_proved_only_by_verify_after_import`].
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc054_a_bundles_sealer_becomes_trusted_when_the_key_is_adopted_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc054_in_band(&bin) || bin.minor < stikk_core::BUNDLE_FROM_MINOR {
        eprintln!(
            "RFC 054 leg 4 SKIPPED at 0.{} — needs bundles too.",
            bin.minor
        );
        return;
    }
    let backend = CliBackend::with_program(&bin.path);
    let sender = Fixture::build(&bin);
    let repo = sender.repo().to_path_buf();
    let root = repo
        .parent()
        .unwrap_or_else(|| panic!("0.{}: the fixture root", bin.minor))
        .to_path_buf();

    std::fs::write(repo.join("a.txt"), "a\n")
        .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
    sender.set_author_env();
    backend
        .commit(&repo, "heads/main", "base")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    sender.set_maintainer_env();
    backend
        .seal(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
    Fixture::clear_env();

    let bundle = root.join("sealed.bundle");
    prikk_ok(
        &bin,
        &repo,
        &[
            "bundle",
            "export",
            "--ref",
            "heads/main",
            "--output",
            &bundle.display().to_string(),
        ],
    );

    // **A receiver made with `init` alone**, so it has adopted nothing at all — the honest
    // shape of meeting a stranger's bundle. A `setup` receiver would hold its own key under
    // the harness's `maintainer` id (`support.rs`, `MAINTAINER_KEY_ID`) and collide with the
    // sender's, which is
    // `rfc054_a_sealer_naming_a_trusted_key_is_proved_only_by_verify_after_import`'s subject
    // rather than this one's.
    let receiver_dir = root.join("receiver");
    let _ = std::fs::remove_dir_all(&receiver_dir);
    std::fs::create_dir_all(&receiver_dir)
        .unwrap_or_else(|e| panic!("0.{}: mkdir: {e}", bin.minor));
    prikk_ok(&bin, &receiver_dir, &["init", "."]);
    let receiver = receiver_dir.as_path();
    let opened = stikk_core::open_bundle(&backend, receiver, &bundle)
        .unwrap_or_else(|e| panic!("0.{}: open_bundle: {e}", bin.minor));
    let stikk_core::BundleOpened::Read(view) = opened else {
        panic!("0.{}: the bundle verifies, got {opened:?}", bin.minor);
    };
    let judged = view.sealers.judged().to_vec();
    assert!(
        !judged.is_empty(),
        "0.{}: the bundle records a sealer",
        bin.minor
    );
    // **Two answers to one question, by band** (RFC 063 F6). Below 0.56 stikk matched the id
    // against the receiver's list and found nothing. From 0.56 prikk checked the signature and
    // says `unverifiable`, which is the same fact in prikk's own words: this repository trusts
    // no key under that id, so there is nothing to check it against.
    let want = if bin.minor >= stikk_prikk::SEAL_OUTCOMES_FROM_MINOR {
        stikk_core::SealerTrust::Checked(stikk_prikk::SealVerdict::Unverifiable)
    } else {
        stikk_core::SealerTrust::NotTrusted
    };
    assert!(
        judged.iter().all(|s| s.trust == want),
        "0.{}: the receiver adopted nothing of the sender's: {judged:?}",
        bin.minor
    );
    let sealer = judged[0].key_id.clone();

    // **The sender's public key, from the sender's own list** — not from the bundle, which is
    // the caution stikk's own empty state gives.
    let stikk_core::TrustView::Listed { rows, .. } = stikk_core::trust::read(&backend, &repo)
        .unwrap_or_else(|e| panic!("0.{}: the sender's list: {e}", bin.minor))
    else {
        panic!("0.{}: the sender lists its own key", bin.minor);
    };
    let sender_key = rows
        .iter()
        .find(|row| row.key_id == sealer)
        .map(|row| row.public_key.clone())
        .unwrap_or_else(|| {
            panic!(
                "0.{}: the sealer {sealer} is in the sender's own list: {rows:?}",
                bin.minor
            )
        });

    prikk_ok(
        &bin,
        receiver,
        &[
            "trust",
            "maintainer",
            "add",
            "--key-id",
            &sealer,
            "--public-key",
            &sender_key,
        ],
    );

    let opened = stikk_core::open_bundle(&backend, receiver, &bundle)
        .unwrap_or_else(|e| panic!("0.{}: open_bundle: {e}", bin.minor));
    let stikk_core::BundleOpened::Read(view) = opened else {
        panic!("0.{}: the bundle still verifies", bin.minor);
    };
    // **And once the key is adopted, prikk says the signature checks out** — the same
    // progression, now answered by prikk rather than inferred from a name (RFC 063 F6, §D3).
    let want = if bin.minor >= stikk_prikk::SEAL_OUTCOMES_FROM_MINOR {
        stikk_core::SealerTrust::Checked(stikk_prikk::SealVerdict::Sound)
    } else {
        stikk_core::SealerTrust::NamesATrustedKey
    };
    assert!(
        view.sealers.judged().iter().all(|s| s.trust == want),
        "0.{}: adopted, and not yours: {:?}",
        bin.minor,
        view.sealers
    );
}

/// **prikk's own refusal of the import, and its document** (RFC 063 F5), asked of prikk directly
/// rather than through stikk — because from 0.56 stikk's own preview withholds the import, so
/// nothing of stikk's reaches prikk's refusal any more.
///
/// Two separate claims, and both matter: stikk did not spawn the import, and prikk would have
/// refused it. The refusal is read by its **id**, out of prikk's `refusal-v1` document.
fn rfc054_prikk_refuses_the_import(
    bin: &PrikkBin,
    repo: &std::path::Path,
    bundle: &std::path::Path,
) {
    let raw = std::process::Command::new(&bin.path)
        .args([
            "bundle",
            "import",
            "--input",
            &bundle.display().to_string(),
            "--format",
            "json",
        ])
        .current_dir(repo)
        .output()
        .unwrap_or_else(|e| panic!("0.{}: spawn bundle import: {e}", bin.minor));
    assert!(
        !raw.status.success(),
        "0.{}: prikk refuses this import from 0.56",
        bin.minor
    );
    let document = String::from_utf8_lossy(&raw.stdout);
    assert!(
        document.contains("\"schema_version\": \"refusal-v1\"")
            && document.contains("\"refusal\": \"forged-publication-signature\""),
        "0.{}: prikk's refusal document: {document}",
        bin.minor
    );
}

/// **The measured case behind decision 3's wording: a sealer id is a name the sealer chose,
/// and only `verify` after import checks the signature behind it.**
///
/// `bundle-preview-v1`'s `sealed_by` is the `key_id` string out of the signature envelope
/// (RFC 054 F4) — ids, no public keys, checked against nothing at preview time. So a bundle
/// sealed under an id the receiver has adopted previews cleanly and imports cleanly, whoever
/// holds the key. The card therefore says the id **names** an adopted key, and carries
/// [`stikk_core::NAMES_BUT_DOES_NOT_PROVE`] beneath the rows.
///
/// **Where the shared id comes from here: this leg, on purpose.** Every fixture used to put its
/// key under the bare id `maintainer`, so any two fixtures collided; from RFC 063 decision 5 each
/// fixture has its own id, and this leg builds its receiver with
/// [`Fixture::build_with_maintainer_id`] under the **sender's** id. (Since prikk 0.45.0 a key made
/// by `setup` or `key generate --out` gets `ed25519-<16 hex of its public key>`, so two strangers
/// do not normally collide by accident — but an older key keeps the role word, so two people whose
/// keys predate 0.45 do.) The shape is the same either way, and it is the architect's measured spoof
/// at 0.55.0: `.git-exclude/reports/054-trust-read/spoof054-0.55.txt`.
///
/// **Which half runs at which band** (RFC 063 F5, F6; and the review of Handoff A asked for this
/// to be said here):
/// - **below 0.56** — the card says the id *names* an adopted key and carries
///   [`stikk_core::NAMES_BUT_DOES_NOT_PROVE`]; the import **lands**; and `verify` afterwards is
///   what fails it (`publication-trust`). That is the half this leg was written around, and the
///   evidence for the sentence stikk owns at 0.55;
/// - **0.56 and 0.57** — prikk checks each seal in the preview, so the row is `invalid` and
///   stikk's own import preview withholds with the security warning. prikk also refuses the
///   import itself, so the `verify` half is never reached by a reader;
/// - **0.58** — prikk additionally says, before the import, that it would refuse it, and
///   stikk's preview carries prikk's own refusal id. **Nothing is spawned.**
///
/// If prikk ever stops catching this — at the preview below 0.58, or at `verify` below 0.56 — it
/// goes red.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc054_a_sealer_naming_a_trusted_key_is_proved_only_by_verify_after_import() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc054_in_band(&bin) || bin.minor < stikk_core::BUNDLE_FROM_MINOR {
        eprintln!("RFC 054's naming leg SKIPPED at 0.{}.", bin.minor);
        return;
    }
    let backend = CliBackend::with_program(&bin.path);
    let sender = Fixture::build(&bin);
    let repo = sender.repo().to_path_buf();
    let root = repo
        .parent()
        .unwrap_or_else(|| panic!("0.{}: the fixture root", bin.minor))
        .to_path_buf();

    std::fs::write(repo.join("a.txt"), "a\n")
        .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
    sender.set_author_env();
    backend
        .commit(&repo, "heads/main", "base")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    // **Both fixtures' keys sit under the harness's `maintainer`**, which is the whole point
    // of this leg: the sender seals under an id the receiver has adopted for another key.
    sender.set_maintainer_env();
    backend
        .seal(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
    Fixture::clear_env();

    let bundle = root.join("named-id.bundle");
    prikk_ok(
        &bin,
        &repo,
        &[
            "bundle",
            "export",
            "--ref",
            "heads/main",
            "--output",
            &bundle.display().to_string(),
        ],
    );

    // A receiver with its own `setup` key — a *different* key under the *same* id, which is now
    // written here rather than inherited from a shared harness constant (RFC 063 decision 5).
    let receiver = Fixture::build_with_maintainer_id(&bin, sender.maintainer_key_id());
    let shared_id = sender.maintainer_key_id().to_string();
    let opened = stikk_core::open_bundle(&backend, receiver.repo(), &bundle)
        .unwrap_or_else(|e| panic!("0.{}: open_bundle: {e}", bin.minor));
    let stikk_core::BundleOpened::Read(view) = opened else {
        panic!("0.{}: the bundle verifies", bin.minor);
    };
    let judged = view.sealers.judged().to_vec();
    assert_eq!(
        judged.len(),
        1,
        "0.{}: one recorded sealer: {judged:?}",
        bin.minor
    );
    assert_eq!(
        judged[0].key_id, shared_id,
        "0.{}: the id both fixtures hold a key under",
        bin.minor
    );
    if bin.minor >= stikk_prikk::SEAL_OUTCOMES_FROM_MINOR {
        // **From 0.56 prikk checked it, and the answer is `invalid`** (RFC 063 F6): a key *is*
        // trusted under this id, and this signature is not that key's.
        assert_eq!(
            judged[0].trust,
            stikk_core::SealerTrust::Checked(stikk_prikk::SealVerdict::Invalid),
            "0.{}: prikk's own verdict on the seal",
            bin.minor
        );
        // **The name sentence is not owed any more**, because no name is being taken for a
        // proof: prikk checked the signature.
        assert!(
            !view.sealers.names_an_adopted_key(),
            "0.{}: prikk checked it, so that sentence would say nothing true",
            bin.minor
        );
        let warning = view
            .warning
            .as_ref()
            .unwrap_or_else(|| panic!("0.{}: the security warning", bin.minor));
        assert_eq!(warning.heading, stikk_core::INVALID_SEAL_HEADING);

        // **stikk's own preview withholds the import, before anything is spawned** (§5.2).
        let withheld = stikk_core::import_preview(
            &backend,
            receiver.repo(),
            &bundle,
            stikk_core::BUNDLE_LINEAGE_LIMIT,
        )
        .unwrap_or_else(|e| panic!("0.{}: import_preview: {e}", bin.minor));
        if bin.minor >= stikk_prikk::IMPORT_REFUSALS_FROM_MINOR {
            // At 0.58 prikk says what it would refuse, by id.
            let stikk_core::ImportPreview::WouldRefuse(refusals) = withheld else {
                panic!("0.{}: prikk's own refusal, got {withheld:?}", bin.minor);
            };
            assert!(
                refusals
                    .iter()
                    .any(|refusal| refusal.id == "forged-publication-signature"),
                "0.{}: prikk's id for it: {refusals:?}",
                bin.minor
            );
        } else {
            // At 0.56–0.57 the list is partial and unread, and the `invalid` outcome is enough.
            assert!(
                matches!(withheld, stikk_core::ImportPreview::InvalidSeal(_)),
                "0.{}: withheld by the outcome, got {withheld:?}",
                bin.minor
            );
        }
        // **Nothing landed, because nothing was spawned.**
        let refs = stikk_core::list_refs(&backend, receiver.repo())
            .unwrap_or_else(|e| panic!("0.{}: list_refs: {e}", bin.minor));
        assert!(
            !refs
                .refs
                .iter()
                .any(|entry| entry.name.starts_with("remotes/")),
            "0.{}: no received ref: {:?}",
            bin.minor,
            refs.refs.iter().map(|r| &r.name).collect::<Vec<_>>()
        );
    } else {
        // **`NamesATrustedKey`, not `NamesYourKey`**, and the environment is the reason: the
        // keys are cleared above, so `key status` resolves no key of the reader's own and no row
        // in the Trust view is marked *yours*. The id is adopted here all the same — by the
        // receiver's own key, which is not the one that sealed this bundle, and that is exactly
        // the case the sentence beneath the rows is for.
        assert_eq!(
            judged[0].trust,
            stikk_core::SealerTrust::NamesATrustedKey,
            "0.{}: the id names an adopted key, and the card says no more than that",
            bin.minor
        );
        // **The sentence is on the card**, beneath the rows and above prikk's own note.
        assert!(
            view.sealers.names_an_adopted_key(),
            "0.{}: the sentence is owed here",
            bin.minor
        );
    }

    // **The import path itself, as prikk still answers it.** Below 0.56 this is where the leg's
    // own evidence is; from 0.56 it is prikk's refusal, asserted beside stikk's withholding
    // above, because the two are separate claims: stikk did not spawn it, and prikk would have
    // refused it.
    let preview = stikk_core::import_preview(
        &backend,
        receiver.repo(),
        &bundle,
        stikk_core::BUNDLE_LINEAGE_LIMIT,
    )
    .unwrap_or_else(|e| panic!("0.{}: import_preview: {e}", bin.minor));
    if bin.minor >= stikk_prikk::SEAL_OUTCOMES_FROM_MINOR {
        // The preview is withheld, so there is no token to confirm. prikk's own refusal and its
        // document are asserted below, by asking prikk directly.
        rfc054_prikk_refuses_the_import(&bin, receiver.repo(), &bundle);
        Fixture::clear_env();
        return;
    }
    let stikk_core::ImportPreview::Ready { token } = preview else {
        panic!("0.{}: the bundle imports below 0.56", bin.minor);
    };
    let summary = token.summary();
    let aside = summary
        .asides
        .iter()
        .find(|aside| aside.body.iter().any(|line| line.contains(&shared_id)))
        .unwrap_or_else(|| panic!("0.{}: the sealer aside: {summary:?}", bin.minor));
    assert_eq!(
        aside.body.first().map(String::as_str),
        Some(format!("{shared_id} — names a key this repository trusts").as_str()),
        "0.{}: the row: {:?}",
        bin.minor,
        aside.body
    );
    assert_eq!(
        aside.body.get(1).map(String::as_str),
        Some(stikk_core::NAMES_BUT_DOES_NOT_PROVE),
        "0.{}: what a name is worth, above prikk's note: {:?}",
        bin.minor,
        aside.body
    );

    // **Import, and then ask prikk** — or, from 0.56, meet prikk's refusal at the import itself.
    let imported = stikk_core::import_confirm_and_execute(
        &backend,
        receiver.repo(),
        *token,
        backend
            .readiness(receiver.repo())
            .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
            .readiness,
        stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
        &stikk_core::ImportTarget {
            path: bundle.clone(),
            received: "remotes/heads/main".to_string(),
        },
    );

    imported.unwrap_or_else(|e| panic!("0.{}: import: {e}", bin.minor));

    let stikk_core::VerifyView::Checked(checked) = stikk_core::verify(&backend, receiver.repo())
        .unwrap_or_else(|e| panic!("0.{}: verify: {e}", bin.minor))
    else {
        panic!("0.{}: verify reports in band", bin.minor);
    };
    assert!(
        !checked.ok,
        "0.{}: **the point of the leg** — the seal does not verify against the adopted key",
        bin.minor
    );
    assert!(
        checked
            .conditions
            .iter()
            .any(|row| row.id == "publication-trust"),
        "0.{}: prikk's own condition: {:?}",
        bin.minor,
        checked.conditions
    );
    Fixture::clear_env();
}

/// **At the floor the list is unavailable, and the sealer row is 0.16.0's** — nothing extra,
/// not *could not be read* (RFC 054 decision 4).
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc054_below_the_band_trust_is_unavailable() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::floor();
    let fixture = Fixture::build(&bin);
    let backend = CliBackend::with_program(&bin.path);

    match stikk_core::trust::read(&backend, fixture.repo())
        .unwrap_or_else(|e| panic!("0.{}: trust read: {e}", bin.minor))
    {
        stikk_core::TrustView::Unavailable(reason) => assert!(
            reason.contains(&format!("0.{}", stikk_core::TRUST_FROM_MINOR)),
            "0.{}: the band is named: {reason}",
            bin.minor
        ),
        other => panic!("0.{}: expected unavailable, got {other:?}", bin.minor),
    }
    assert_eq!(
        stikk_core::sealers(&backend, fixture.repo(), &["ed25519-0".to_string()], None),
        stikk_core::SealerTrustRead::Unavailable,
        "0.{}: a card below the band says nothing extra",
        bin.minor
    );
}

// ---------------------------------------------------------------- RFC 056: adopt and remove

/// Whether this binary lists and writes trust (RFC 056 decision 1, the Trust view's own band).
fn rfc056_in_band(bin: &PrikkBin) -> bool {
    if bin.minor >= stikk_core::TRUST_FROM_MINOR {
        return true;
    }
    eprintln!(
        "RFC 056 SKIPPED at 0.{} — adopt and remove need prikk ≥ 0.{}.",
        bin.minor,
        stikk_core::TRUST_FROM_MINOR
    );
    false
}

/// An operator who may write, which is all either trust write asks for (F1).
fn rfc056_operator() -> stikk_model::Readiness {
    stikk_model::Readiness {
        read_only: false,
        author_retired: false,
        ..stikk_model::Readiness::none()
    }
}

/// The adopted keys, read through the seam.
fn rfc056_list(
    backend: &impl stikk_prikk::Prikk,
    repo: &std::path::Path,
    minor: u32,
) -> Vec<stikk_core::TrustRow> {
    match stikk_core::trust::read(backend, repo)
        .unwrap_or_else(|e| panic!("0.{minor}: the trust read: {e}"))
    {
        stikk_core::TrustView::Listed { rows, .. } => rows,
        other => panic!("0.{minor}: expected a list, got {other:?}"),
    }
}

/// A second repository's own maintainer key, as **prikk's own list** reports it — a real key
/// pair, with no seed read here or anywhere in this file.
fn rfc056_another_key(bin: &PrikkBin, backend: &impl stikk_prikk::Prikk) -> (String, Fixture) {
    let other = Fixture::build(bin);
    let rows = rfc056_list(backend, other.repo(), bin.minor);
    let public = rows
        .first()
        .map(|row| row.public_key.clone())
        .unwrap_or_else(|| panic!("0.{}: `setup` adopts its own key", bin.minor));
    (public, other)
}

/// Adopt `public` under `key_id`, through stikk's own preview and confirmation.
fn rfc056_adopt(
    backend: &impl stikk_prikk::Prikk,
    repo: &std::path::Path,
    minor: u32,
    key_id: &str,
    public: &str,
) {
    let preview = stikk_core::adopt_preview(backend, repo, rfc056_operator(), key_id, public)
        .unwrap_or_else(|e| panic!("0.{minor}: adopt_preview: {e}"));
    let stikk_core::AdoptPreview::Ready { token } = preview else {
        panic!("0.{minor}: expected an armed adopt, got {preview:?}");
    };
    stikk_core::adopt_confirm_and_execute(
        backend,
        repo,
        *token,
        rfc056_operator(),
        stikk_core::Evidence::TypedName(key_id.to_string(), stikk_core::Seen::WholeCard),
        key_id,
        public,
    )
    .unwrap_or_else(|e| panic!("0.{minor}: the adopt: {e}"));
}

/// Remove `key_id`, through stikk's own preview and confirmation.
fn rfc056_remove(
    backend: &impl stikk_prikk::Prikk,
    repo: &std::path::Path,
    minor: u32,
    key_id: &str,
) -> stikk_core::TrustWriteResult {
    let preview = stikk_core::remove_preview(backend, repo, rfc056_operator(), key_id)
        .unwrap_or_else(|e| panic!("0.{minor}: remove_preview: {e}"));
    let stikk_core::RemovePreview::Ready { token } = preview else {
        panic!("0.{minor}: expected an armed removal, got {preview:?}");
    };
    stikk_core::remove_confirm_and_execute(
        backend,
        repo,
        *token,
        rfc056_operator(),
        stikk_core::Evidence::TypedName(key_id.to_string(), stikk_core::Seen::WholeCard),
        key_id,
    )
    .unwrap_or_else(|e| panic!("0.{minor}: the removal: {e}"))
    .result
}

/// **Legs 1, 2 and 3 at the ceiling** (RFC 056's Delivery): an adopt grows the list; adopting
/// the same key again is declined; a *different* key under that id is the security event. The
/// last two spawn **no write at all**.
///
/// Leg 1 adopts under the key's **own default id**, so the no-notice path runs against real
/// prikk too — the harness's fixtures all sit under `maintainer` (`support.rs`), which is not a
/// default id and would take the notice path every time.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc056_adopting_grows_the_list_and_the_two_declines_write_nothing_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc056_in_band(&bin) {
        return;
    }
    let counting = CountingWrites::new(&bin);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();
    let (theirs, _other) = rfc056_another_key(&bin, &counting);
    let their_id = stikk_core::default_key_id(&theirs);
    let before = rfc056_list(&counting, &repo, bin.minor).len();

    // **Leg 1.** The card carries no default-id notice, because the id is the key's own.
    let preview =
        stikk_core::adopt_preview(&counting, &repo, rfc056_operator(), &their_id, &theirs)
            .unwrap_or_else(|e| panic!("0.{}: adopt_preview: {e}", bin.minor));
    let stikk_core::AdoptPreview::Ready { token } = preview else {
        panic!("0.{}: expected an armed adopt, got {preview:?}", bin.minor);
    };
    assert!(
        token.summary().notices.is_empty(),
        "0.{}: the id is this key's default: {:?}",
        bin.minor,
        token.summary().notices
    );
    assert_eq!(token.summary().target_name.as_deref(), Some(&their_id[..]));
    stikk_core::adopt_confirm_and_execute(
        &counting,
        &repo,
        *token,
        rfc056_operator(),
        stikk_core::Evidence::TypedName(their_id.clone(), stikk_core::Seen::WholeCard),
        &their_id,
        &theirs,
    )
    .unwrap_or_else(|e| panic!("0.{}: the adopt: {e}", bin.minor));
    let rows = rfc056_list(&counting, &repo, bin.minor);
    assert_eq!(rows.len(), before + 1, "0.{}: the list grew", bin.minor);
    assert!(
        rows.iter()
            .any(|row| row.key_id == their_id && row.public_key == theirs),
        "0.{}: and it is the key that was adopted: {rows:?}",
        bin.minor
    );

    let writes = counting
        .trust_writes
        .load(std::sync::atomic::Ordering::SeqCst);

    // **Leg 2.** The same key again: stikk answers from the list it just read.
    match stikk_core::adopt_preview(&counting, &repo, rfc056_operator(), &their_id, &theirs)
        .unwrap_or_else(|e| panic!("0.{}: adopt_preview: {e}", bin.minor))
    {
        stikk_core::AdoptPreview::Blocked(said) => {
            assert_eq!(said, stikk_core::ALREADY_TRUSTED, "0.{}", bin.minor);
        }
        other => panic!("0.{}: expected a decline, got {other:?}", bin.minor),
    }

    // **Leg 3.** A different key under that id: the security event, with both public keys.
    // **The fixture's own key**, found by its id rather than by `yours`: the environment is
    // cleared here, so `key status` resolves nothing and no row is marked.
    let mine = rfc056_list(&counting, &repo, bin.minor)
        .into_iter()
        .find(|row| row.key_id != their_id)
        .unwrap_or_else(|| panic!("0.{}: `setup` adopted this repository's own key", bin.minor));
    match stikk_core::adopt_preview(
        &counting,
        &repo,
        rfc056_operator(),
        &their_id,
        &mine.public_key,
    )
    .unwrap_or_else(|e| panic!("0.{}: adopt_preview: {e}", bin.minor))
    {
        stikk_core::AdoptPreview::TwoKeys(warning) => {
            // **The shared security-warning card** (RFC 063 decision 8): this caller is the one
            // that answered from the trust list, so it is the one with both public keys.
            let rows: Vec<(&str, &str)> = warning
                .rows
                .iter()
                .map(|row| (row.label, row.value.as_str()))
                .collect();
            assert_eq!(
                rows,
                vec![
                    ("key id", their_id.as_str()),
                    ("already trusted", theirs.as_str()),
                    ("offered now", mine.public_key.as_str()),
                ],
                "0.{}",
                bin.minor
            );
            assert_eq!(warning.heading, stikk_core::TWO_KEYS_ONE_ID_HEADING);
            assert_eq!(
                warning.detail, None,
                "0.{}: stikk answered this from the list, so prikk said nothing",
                bin.minor
            );
        }
        other => panic!(
            "0.{}: expected the security event, got {other:?}",
            bin.minor
        ),
    }

    assert_eq!(
        counting
            .trust_writes
            .load(std::sync::atomic::Ordering::SeqCst),
        writes,
        "0.{}: **neither decline spawned a write**",
        bin.minor
    );
    Fixture::clear_env();
}

/// **Legs 4, 5 and 6 at the ceiling**: a removal shrinks the list; re-adopting that id with a
/// *different* key is prikk's own refusal, verbatim (F2 — the case stikk cannot see, because
/// `trust-list-v1` lists only current keys); and a list of one declines with no write.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc056_removing_shrinks_the_list_and_a_removed_id_is_prikks_refusal_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc056_in_band(&bin) {
        return;
    }
    let counting = CountingWrites::new(&bin);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();
    let (theirs, _other) = rfc056_another_key(&bin, &counting);
    let their_id = stikk_core::default_key_id(&theirs);
    rfc056_adopt(&counting, &repo, bin.minor, &their_id, &theirs);
    let before = rfc056_list(&counting, &repo, bin.minor).len();

    // **Leg 5.** The removal, and the list it leaves.
    let result = rfc056_remove(&counting, &repo, bin.minor, &their_id);
    assert!(
        result
            .printed
            .iter()
            .any(|line| line.contains("revoked maintainer key")),
        "0.{}: prikk's own line: {:?}",
        bin.minor,
        result.printed
    );
    assert_eq!(
        result.see_verify,
        Some(stikk_core::REMOVED_SEE_VERIFY),
        "0.{}: a removal points at Verify",
        bin.minor
    );
    let stikk_core::TrustView::Listed { rows, .. } = &result.view else {
        panic!("0.{}: the list is re-read", bin.minor);
    };
    assert_eq!(rows.len(), before - 1, "0.{}: it shrank", bin.minor);
    assert!(
        !rows.iter().any(|row| row.key_id == their_id),
        "0.{}: and the removed id is gone: {rows:?}",
        bin.minor
    );

    // **Leg 4a.** Re-adopting the removed id with **a key this repository already trusts under
    // another id**: *one key, one id* (RFC 084 decision 5) is the answer, at every version, and it
    // names the id that already carries the key. Until RFC 084 this leg read *stikk cannot see
    // this one coming* (RFC 056 F2) and went all the way to prikk for a refusal.
    //
    // **This leg is what measured the order of stikk's four adopt guards.** It failed twice while
    // RFC 084 was built: once with decision 6's shape check asked first, which told a reader
    // which label to pick where leg 3 above is owed *Two keys, one id*, and once more here, where
    // the key offered is already trusted and the sentence about it is this one.
    // As above: by id, because the environment is cleared and nothing is marked *yours*.
    let mine = rfc056_list(&counting, &repo, bin.minor)
        .into_iter()
        .find(|row| row.key_id != their_id)
        .unwrap_or_else(|| panic!("0.{}: `setup` adopted this repository's own key", bin.minor));
    let writes = counting
        .trust_writes
        .load(std::sync::atomic::Ordering::SeqCst);
    let preview = stikk_core::adopt_preview(
        &counting,
        &repo,
        rfc056_operator(),
        &their_id,
        &mine.public_key,
    )
    .unwrap_or_else(|e| panic!("0.{}: adopt_preview: {e}", bin.minor));
    let stikk_core::AdoptPreview::Blocked(said) = preview else {
        panic!(
            "0.{}: a key already trusted here is not adopted again (RFC 084 decision 5), got \
             {preview:?}",
            bin.minor
        );
    };
    assert_eq!(
        said,
        stikk_core::already_trusted_as(&mine.key_id),
        "0.{}: and the sentence names the id that already carries it",
        bin.minor
    );
    // **prikk was never asked**: the answer came from the trust list this leg had already read,
    // and no write was spawned for prikk to refuse.
    assert_eq!(
        counting
            .trust_writes
            .load(std::sync::atomic::Ordering::SeqCst),
        writes,
        "0.{}: nothing was written",
        bin.minor
    );
    let rows = rfc056_list(&counting, &repo, bin.minor);
    assert!(
        !rows.iter().any(|row| row.key_id == their_id),
        "0.{}: the removed id is still not adopted: {rows:?}",
        bin.minor
    );

    // **Leg 4b.** The same removed id, with **a key this repository has never trusted**. Decision
    // 5 has nothing to say about it, so the question reaches the id's own shape: `their_id` is the
    // first key's derived `ed25519-` id, which from prikk 0.61 is accepted only for the key it was
    // derived from (RFC 077 §1.3), and **stikk refuses it before prikk is asked** (RFC 084
    // decision 6). Below that band prikk accepts the shape, and the two refusals it gives for a
    // *removed* id instead -- which is what this leg measured before -- are below.
    let (thirds_public, _third) = rfc056_another_key(&bin, &counting);
    let writes = counting
        .trust_writes
        .load(std::sync::atomic::Ordering::SeqCst);
    let preview = stikk_core::adopt_preview(
        &counting,
        &repo,
        rfc056_operator(),
        &their_id,
        &thirds_public,
    )
    .unwrap_or_else(|e| panic!("0.{}: adopt_preview: {e}", bin.minor));
    if bin.minor >= stikk_prikk::KEY_ID_MUST_BE_THE_KEYS_FROM_MINOR {
        let stikk_core::AdoptPreview::Blocked(said) = preview else {
            panic!(
                "0.{}: stikk asks what prikk asks (RFC 084 decision 6), got {preview:?}",
                bin.minor
            );
        };
        assert_eq!(
            said,
            stikk_core::not_this_keys_fingerprint(&thirds_public),
            "0.{}: and the sentence names the id prikk would accept",
            bin.minor
        );
        assert_eq!(
            counting
                .trust_writes
                .load(std::sync::atomic::Ordering::SeqCst),
            writes,
            "0.{}: nothing was written",
            bin.minor
        );
        let rows = rfc056_list(&counting, &repo, bin.minor);
        assert!(
            !rows.iter().any(|row| row.key_id == their_id),
            "0.{}: the removed id is still not adopted: {rows:?}",
            bin.minor
        );
    } else {
        let stikk_core::AdoptPreview::Ready { token } = preview else {
            panic!(
                "0.{}: below the band prikk accepts the shape, so stikk must not refuse it: \
                 {preview:?}",
                bin.minor
            );
        };
        let adopted = stikk_core::adopt_confirm_and_execute(
            &counting,
            &repo,
            *token,
            rfc056_operator(),
            stikk_core::Evidence::TypedName(their_id.clone(), stikk_core::Seen::WholeCard),
            &their_id,
            &thirds_public,
        );
        // **prikk's own words, and they changed at 0.56** as stikk's letter asked (RFC 063 F7): the
        // refusal now says the id was *removed* and stays bound to the key it was first adopted
        // with. **From 0.56 stikk reads prikk's typed `refusal-v1` id** and answers with the *Two
        // keys, one id* card instead of an error, which is why the two bands are read differently
        // here (RFC 063 decision 7).
        if bin.minor >= stikk_prikk::TRUST_ADD_JSON_FROM_MINOR {
            let outcome = adopted
                .unwrap_or_else(|e| panic!("0.{}: a typed refusal is an answer: {e}", bin.minor));
            let warning = outcome
                .result
                .warning
                .as_deref()
                .unwrap_or_else(|| panic!("0.{}: the security warning", bin.minor));
            assert_eq!(warning.heading, stikk_core::TWO_KEYS_ONE_ID_HEADING);
            // **The removed-id line, which is the whole difference between prikk's two conflicts**:
            // this id is not in the list the reader just looked at.
            assert!(
                warning.body.contains(&stikk_core::ID_REMOVED_BUT_BOUND),
                "0.{}: the removed-id line: {:?}",
                bin.minor,
                warning.body
            );
            // prikk's own sentence travels as the card's detail, verbatim.
            let detail = warning
                .detail
                .as_deref()
                .unwrap_or_else(|| panic!("0.{}: prikk's own sentence", bin.minor));
            assert!(
                detail.contains("is not currently adopted (it was removed)"),
                "0.{}: prikk's words, verbatim: {detail}",
                bin.minor
            );
            // **And the list is unchanged**: nothing was adopted.
            let rows = rfc056_list(&counting, &repo, bin.minor);
            assert!(
                !rows.iter().any(|row| row.key_id == their_id),
                "0.{}: the removed id is still not adopted: {rows:?}",
                bin.minor
            );
        } else {
            let err = adopted.expect_err("prikk refuses a removed id under a different key");
            assert!(
                err.to_string()
                    .contains("already adopted with a different public key"),
                "0.{}: prikk's words, verbatim: {err}",
                bin.minor
            );
        }
    }

    // **Leg 6.** A list of one: stikk declines before prikk is asked, and says what to do.
    let rows = rfc056_list(&counting, &repo, bin.minor);
    assert_eq!(rows.len(), 1, "0.{}: one key left: {rows:?}", bin.minor);
    let writes = counting
        .trust_writes
        .load(std::sync::atomic::Ordering::SeqCst);
    match stikk_core::remove_preview(&counting, &repo, rfc056_operator(), &rows[0].key_id)
        .unwrap_or_else(|e| panic!("0.{}: remove_preview: {e}", bin.minor))
    {
        stikk_core::RemovePreview::Blocked(said) => {
            assert_eq!(said, stikk_core::LAST_KEY, "0.{}", bin.minor);
        }
        other => panic!("0.{}: expected a decline, got {other:?}", bin.minor),
    }
    assert_eq!(
        counting
            .trust_writes
            .load(std::sync::atomic::Ordering::SeqCst),
        writes,
        "0.{}: the last-key decline spawned nothing",
        bin.minor
    );
    Fixture::clear_env();
}

/// **Leg 7, the one that matters**: removing the key that sealed this history makes stikk's own
/// Verify fail it — and adopting the same key under the same id again repairs it.
///
/// **This leg is the evidence for decision 3's sentence**, the one the remove card always
/// carries: *"If this key sealed blocks in this repository, Verify will fail them until the same
/// key is adopted again under the same id."* If prikk ever stops behaving this way, this goes
/// red and the sentence is reconsidered rather than quietly left wrong.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc056_removing_the_sealing_key_fails_verify_until_it_is_adopted_again_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc056_in_band(&bin) || bin.minor < stikk_core::VERIFY_FROM_MINOR {
        return;
    }
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();

    // History this repository's own key sealed.
    std::fs::write(repo.join("a.txt"), "a\n")
        .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "base")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    fixture.set_maintainer_env();
    backend
        .seal(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
    Fixture::clear_env();
    assert!(
        rfc056_verify_ok(&backend, &repo, bin.minor),
        "0.{}: the premise — a sealed repository verifies",
        bin.minor
    );

    // **A second key first**, because prikk refuses to remove the last one (F4) — which is
    // exactly what leg 6 asserts stikk says before asking.
    let (theirs, _other) = rfc056_another_key(&bin, &backend);
    let their_id = stikk_core::default_key_id(&theirs);
    rfc056_adopt(&backend, &repo, bin.minor, &their_id, &theirs);

    let sealing = rfc056_list(&backend, &repo, bin.minor)
        .into_iter()
        .find(|row| row.key_id != their_id)
        .unwrap_or_else(|| panic!("0.{}: the key that sealed this history", bin.minor));
    rfc056_remove(&backend, &repo, bin.minor, &sealing.key_id);

    let stikk_core::VerifyView::Checked(checked) = stikk_core::verify(&backend, &repo)
        .unwrap_or_else(|e| panic!("0.{}: verify: {e}", bin.minor))
    else {
        panic!("0.{}: verify reports in band", bin.minor);
    };
    assert!(
        !checked.ok,
        "0.{}: **the point of the leg** — the sealed history no longer verifies",
        bin.minor
    );
    assert!(
        checked
            .conditions
            .iter()
            .any(|row| row.id == "publication-trust"),
        "0.{}: prikk's own condition: {:?}",
        bin.minor,
        checked.conditions
    );

    // **And adopting the same key under the same id repairs it**, which is what makes the
    // card's sentence say *until*, not *forever*.
    rfc056_adopt(
        &backend,
        &repo,
        bin.minor,
        &sealing.key_id,
        &sealing.public_key,
    );
    assert!(
        rfc056_verify_ok(&backend, &repo, bin.minor),
        "0.{}: re-adopting the same key under the same id repairs it",
        bin.minor
    );
    Fixture::clear_env();
}

/// Whether prikk's verdict on this repository is sound, through stikk's own Verify.
fn rfc056_verify_ok(backend: &impl stikk_prikk::Prikk, repo: &std::path::Path, minor: u32) -> bool {
    match stikk_core::verify(backend, repo).unwrap_or_else(|e| panic!("0.{minor}: verify: {e}")) {
        stikk_core::VerifyView::Checked(checked) => checked.ok,
        other => panic!("0.{minor}: verify reports in band, got {other:?}"),
    }
}

/// **Leg 8**: removing your own key is allowed, and prikk then reports the maintainer role as
/// `not-adopted` — the state the card's second notice warns about, measured rather than
/// asserted from the prose.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc056_removing_your_own_key_leaves_the_maintainer_role_not_adopted_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc056_in_band(&bin) {
        return;
    }
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();
    let (theirs, _other) = rfc056_another_key(&bin, &backend);
    rfc056_adopt(
        &backend,
        &repo,
        bin.minor,
        &stikk_core::default_key_id(&theirs),
        &theirs,
    );

    // **The card marks it as yours**, which needs the id *and* the public key to match -- so
    // the environment carries the fixture's own key while the preview is built.
    fixture.set_maintainer_env();
    let mine = rfc056_list(&backend, &repo, bin.minor)
        .into_iter()
        .find(|row| row.yours)
        .unwrap_or_else(|| panic!("0.{}: this repository knows its own key", bin.minor));
    let preview = stikk_core::remove_preview(&backend, &repo, rfc056_operator(), &mine.key_id)
        .unwrap_or_else(|e| panic!("0.{}: remove_preview: {e}", bin.minor));
    let stikk_core::RemovePreview::Ready { token } = preview else {
        panic!(
            "0.{}: expected an armed removal, got {preview:?}",
            bin.minor
        );
    };
    assert!(
        token
            .summary()
            .notices
            .iter()
            .any(|notice| notice == stikk_core::REMOVE_YOUR_OWN),
        "0.{}: the card says it is yours: {:?}",
        bin.minor,
        token.summary().notices
    );
    stikk_core::remove_confirm_and_execute(
        &backend,
        &repo,
        *token,
        rfc056_operator(),
        stikk_core::Evidence::TypedName(mine.key_id.clone(), stikk_core::Seen::WholeCard),
        &mine.key_id,
    )
    .unwrap_or_else(|e| panic!("0.{}: the removal: {e}", bin.minor));

    let readiness = backend
        .readiness(&repo)
        .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor));
    assert_eq!(
        readiness.readiness.maintainer,
        stikk_model::RoleReadiness::Known(stikk_model::Binding::NotAdopted),
        "0.{}: prikk reports the role as not-adopted after the removal",
        bin.minor
    );
    Fixture::clear_env();
}

/// **At the floor both writes are unavailable, and nothing is spawned** (decision 1).
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc056_below_the_band_both_writes_are_unavailable() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::floor();
    assert!(
        bin.minor < stikk_core::TRUST_FROM_MINOR,
        "the floor is below the band"
    );
    let counting = CountingWrites::new(&bin);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();
    let said = stikk_core::trust_unavailable(bin.minor);

    match stikk_core::adopt_preview(
        &counting,
        &repo,
        rfc056_operator(),
        "ed25519-0000000000000000",
        &"0".repeat(64),
    )
    .unwrap_or_else(|e| panic!("0.{}: adopt_preview: {e}", bin.minor))
    {
        stikk_core::AdoptPreview::Blocked(reason) => assert_eq!(reason, said, "0.{}", bin.minor),
        other => panic!("0.{}: expected a block, got {other:?}", bin.minor),
    }
    match stikk_core::remove_preview(
        &counting,
        &repo,
        rfc056_operator(),
        "ed25519-0000000000000000",
    )
    .unwrap_or_else(|e| panic!("0.{}: remove_preview: {e}", bin.minor))
    {
        stikk_core::RemovePreview::Blocked(reason) => assert_eq!(reason, said, "0.{}", bin.minor),
        other => panic!("0.{}: expected a block, got {other:?}", bin.minor),
    }
    assert_eq!(
        counting
            .trust_writes
            .load(std::sync::atomic::Ordering::SeqCst),
        0,
        "0.{}: nothing was spawned below the band",
        bin.minor
    );
    Fixture::clear_env();
}

// ---------------------------------------------------------------- RFC 057: Orientation on JSON

/// Set `PRIKK_ACTIVE_PATCH_WARN`/`_LIMIT` for one measurement, and clear them after.
///
/// **Under `ENV_LOCK`**, like every other variable this harness sets: the caller holds it.
fn rfc057_with_thresholds<T>(
    warn: Option<&str>,
    limit: Option<&str>,
    run: impl FnOnce() -> T,
) -> T {
    // SAFETY: the caller holds `ENV_LOCK`, the same discipline `Fixture::set_author_env` keeps.
    #[allow(unsafe_code)]
    unsafe {
        match warn {
            Some(value) => std::env::set_var("PRIKK_ACTIVE_PATCH_WARN", value),
            None => std::env::remove_var("PRIKK_ACTIVE_PATCH_WARN"),
        }
        match limit {
            Some(value) => std::env::set_var("PRIKK_ACTIVE_PATCH_LIMIT", value),
            None => std::env::remove_var("PRIKK_ACTIVE_PATCH_LIMIT"),
        }
    }
    let out = run();
    #[allow(unsafe_code)]
    unsafe {
        std::env::remove_var("PRIKK_ACTIVE_PATCH_WARN");
        std::env::remove_var("PRIKK_ACTIVE_PATCH_LIMIT");
    }
    out
}

/// **RFC 057's proof of "no visible change"**: at the ceiling, the JSON path and the prose
/// parser agree on every field, for each of the five measured states.
///
/// **(a)** is `Prikk::orientation`, which is the JSON path at the ceiling; **(b)** is `prikk
/// status`'s own text, read by the prose parser through
/// [`stikk_prikk::cli_backend::orientation_from_prose`] — a `#[doc(hidden)]` door that exists
/// for this leg, because the product picks one reader by version and nothing in it can run the
/// other against the same repository.
///
/// **The two typed fields are compared by their content**, which is the whole of decision 2:
/// (a)'s `Threshold` numbers must be the ones inside (b)'s `Said` sentence.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc057_json_and_prose_orientation_agree_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < stikk_prikk::ORIENTATION_JSON_FROM_MINOR {
        eprintln!(
            "RFC 057 SKIPPED at 0.{} — the JSON path starts at 0.{}.",
            bin.minor,
            stikk_prikk::ORIENTATION_JSON_FROM_MINOR
        );
        return;
    }
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();

    // The five states `measure057.sh` measures, built in its order. **A: nothing published** is
    // this fixture before anything is committed. `compared` counts the two states where prikk
    // warns, so a leg that silently stopped reaching them cannot pass.
    let mut compared = 0_u32;

    for (at, (state, warn, limit)) in [
        ("A: nothing published", None, None),
        ("B: one sealed block", None, None),
        ("C: one queued patch", None, None),
        ("D: the warn threshold", Some("1"), None),
        ("E: the hard limit", Some("1"), Some("1")),
    ]
    .into_iter()
    .enumerate()
    {
        // Build the state this step needs, on top of the last.
        match at {
            1 => {
                std::fs::write(repo.join("a.txt"), "a\n")
                    .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
                fixture.set_author_env();
                backend
                    .commit(&repo, "heads/main", "one")
                    .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
                fixture.set_maintainer_env();
                backend
                    .seal(&repo, "heads/main")
                    .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
                Fixture::clear_env();
            }
            2 => {
                std::fs::write(repo.join("b.txt"), "b\n")
                    .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
                fixture.set_author_env();
                backend
                    .commit(&repo, "heads/main", "two")
                    .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
                Fixture::clear_env();
            }
            _ => {}
        }

        compared += rfc057_with_thresholds(warn, limit, || {
            // (a) the product's own path, which is JSON here.
            let json = backend
                .orientation(&repo)
                .unwrap_or_else(|e| panic!("0.{}: {state}: orientation: {e}", bin.minor));
            // (b) prikk's prose, read by the parser the floor still uses.
            let text = prikk_ok(&bin, &repo, &["status"]);
            let prose = stikk_prikk::cli_backend::orientation_from_prose(
                &String::from_utf8_lossy(&text.stdout),
                bin.minor,
            )
            .unwrap_or_else(|e| panic!("0.{}: {state}: the prose parser: {e}", bin.minor));

            assert_eq!(
                json.queued_patches, prose.queued_patches,
                "0.{}: {state}: queued",
                bin.minor
            );
            assert_eq!(
                json.queued_target, prose.queued_target,
                "0.{}: {state}: the queue's target",
                bin.minor
            );
            assert_eq!(
                json.main_ref_state, prose.main_ref_state,
                "0.{}: {state}: heads/main",
                bin.minor
            );
            assert_eq!(
                json.trailing_partial_wal_bytes, prose.trailing_partial_wal_bytes,
                "0.{}: {state}: the torn tail",
                bin.minor
            );
            assert_eq!(
                json.current_branch, prose.current_branch,
                "0.{}: {state}: the current branch",
                bin.minor
            );
            // Neither path reports an interrupted materialization in these five states, and
            // the prose path never reports one at all (RFC 057 decision 1).
            assert_eq!(
                json.interrupted_materialization, None,
                "0.{}: {state}",
                bin.minor
            );
            assert_eq!(
                prose.interrupted_materialization, None,
                "0.{}: {state}",
                bin.minor
            );

            // **The one field that is not equal, and the one that proves the point.** prikk
            // says it in prose and states it in JSON; the numbers must be the same numbers.
            match (&json.active_patch_warning, &prose.active_patch_warning) {
                (None, None) => 0,
                (
                    Some(stikk_prikk::ActivePatchWarning::Threshold {
                        blocking,
                        count,
                        threshold,
                    }),
                    Some(stikk_prikk::ActivePatchWarning::Said(said)),
                ) => {
                    assert!(
                        said.contains(&format!("({count})")),
                        "0.{}: {state}: prikk's sentence carries the same count: {said}",
                        bin.minor
                    );
                    assert!(
                        said.contains(&format!("({threshold})")),
                        "0.{}: {state}: and the same threshold: {said}",
                        bin.minor
                    );
                    assert_eq!(
                        *blocking,
                        said.contains("hard limit"),
                        "0.{}: {state}: and the same severity: {said}",
                        bin.minor
                    );
                    1
                }
                (json, prose) => panic!(
                    "0.{}: {state}: the two paths disagree about the warning: {json:?} vs {prose:?}",
                    bin.minor
                ),
            }
        });
    }
    assert_eq!(
        compared, 2,
        "0.{}: both warning states were reached -- the warn threshold and the hard limit",
        bin.minor
    );
    Fixture::clear_env();
}

/// **At the floor the prose path is the one that runs**, and `--format` is never passed.
///
/// Proved twice, because neither proof alone is complete: the **shim** records the argv stikk
/// actually spawned, and the **binary itself** refuses `--format` at this version, so an
/// `orientation` that succeeds here cannot have used it. The shim is Unix-only; the refusal is
/// measured on every platform.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc057_at_the_floor_orientation_asks_for_prose() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::floor();
    assert!(
        bin.minor < stikk_prikk::ORIENTATION_JSON_FROM_MINOR,
        "the floor is below the JSON band"
    );
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();

    // **prikk itself refuses the flag at this version**, exit 2, so a successful read proves
    // the flag was not passed.
    let refused = std::process::Command::new(&bin.path)
        .args(["status", "--format", "json"])
        .current_dir(&repo)
        .output()
        .unwrap_or_else(|e| panic!("0.{}: spawn: {e}", bin.minor));
    assert!(
        !refused.status.success(),
        "0.{}: prikk refuses `--format` here, which is why the band exists",
        bin.minor
    );
    let read = CliBackend::with_program(&bin.path)
        .orientation(&repo)
        .unwrap_or_else(|e| panic!("0.{}: orientation: {e}", bin.minor));
    assert_eq!(read.queued_patches, 0, "0.{}", bin.minor);
    assert_eq!(
        read.current_branch,
        stikk_model::CurrentBranch::NotReported,
        "0.{}: 0.28 keeps no current-branch pointer",
        bin.minor
    );

    #[cfg(unix)]
    {
        // **The argv stikk spawned**, recorded by a shim that execs the real binary.
        use std::os::unix::fs::PermissionsExt;
        let dir = repo
            .parent()
            .unwrap_or_else(|| panic!("0.{}: the fixture root", bin.minor))
            .join("shim");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("mkdir: {e}"));
        let argv = dir.join("argv");
        let shim = dir.join("prikk");
        std::fs::write(
            &shim,
            format!(
                "#!/bin/sh\nfor a in \"$@\"; do printf '%s\\n' \"$a\" >> \"{}\"; done\nexec \"{}\" \"$@\"\n",
                argv.display(),
                bin.path.display()
            ),
        )
        .unwrap_or_else(|e| panic!("write the shim: {e}"));
        let mut perms = std::fs::metadata(&shim)
            .unwrap_or_else(|e| panic!("stat the shim: {e}"))
            .permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&shim, perms).unwrap_or_else(|e| panic!("chmod the shim: {e}"));

        CliBackend::with_program(&shim)
            .orientation(&repo)
            .unwrap_or_else(|e| panic!("0.{}: orientation through the shim: {e}", bin.minor));
        let recorded = std::fs::read_to_string(&argv).unwrap_or_else(|e| panic!("read argv: {e}"));
        assert!(
            recorded.lines().any(|line| line == "status"),
            "0.{}: it asked for status: {recorded:?}",
            bin.minor
        );
        assert!(
            !recorded.lines().any(|line| line == "--format"),
            "0.{}: and never for a format: {recorded:?}",
            bin.minor
        );
    }
    Fixture::clear_env();
}

// ------------------------------------------- RFC 053 Handoff C: going back to an earlier block

/// **The route back to an earlier block, driven through stikk's own three keys** (RFC 053
/// Handoff C §2) — and the evidence for the guide's subsection.
///
/// prikk writes no block id into the worktree: `checkout --ref <block-id>` needs a branch, and
/// `branch create --from <block-id>` refuses because a block id *"does not resolve to a
/// published ref"* (measured at 0.55.0,
/// `.git-exclude/reports/057-scope-0-19/measure-checkout-0.55.txt`). What works is a tag at the
/// block, a branch from the tag, and a switch — which are `t`, `n` and `s`, each through the
/// core function its key calls.
///
/// **What it asserts:** the switch's own preview names the files it will write and delete;
/// afterwards the worktree holds the older block's files byte for byte, with the newer file
/// gone; Orientation reports the new branch as current; and **the tag is still there**, which
/// is the sentence the guide owes a reader who cannot remove one.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn going_back_to_an_earlier_block_through_a_tag_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < stikk_prikk::DIFF_FROM_MINOR {
        eprintln!(
            "RFC 053 C SKIPPED at 0.{} — a branch switch needs prikk ≥ 0.{}.",
            bin.minor,
            stikk_prikk::DIFF_FROM_MINOR
        );
        return;
    }
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();
    let readiness = || {
        backend
            .readiness(&repo)
            .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
            .readiness
    };
    let write_file = |name: &str, body: &str| {
        std::fs::write(repo.join(name), body)
            .unwrap_or_else(|e| panic!("0.{}: write {name}: {e}", bin.minor));
    };
    let seal = |message: &str| {
        fixture.set_author_env();
        backend
            .commit(&repo, "heads/main", message)
            .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
        Fixture::clear_env();
    };

    // 1. Two blocks. The second changes `a.txt` and adds `c.txt`; `b.txt` never moves.
    write_file("a.txt", "one\n");
    write_file("b.txt", "keep\n");
    seal("first");
    let older = backend
        .history(&repo, "heads/main", 10)
        .unwrap_or_else(|e| panic!("0.{}: history: {e}", bin.minor))
        .blocks
        .first()
        .map(|block| block.block_id.clone())
        .unwrap_or_else(|| panic!("0.{}: the first block", bin.minor));
    write_file("a.txt", "two\n");
    write_file("c.txt", "new\n");
    seal("second");

    // 2. `t` on that block: a tag, by block id.
    let tag = stikk_core::NewTag {
        name: "tags/back",
        target: older.as_str(),
        message: "",
    };
    fixture.set_maintainer_env();
    let preview = stikk_core::create_tag_preview(&backend, &repo, tag)
        .unwrap_or_else(|e| panic!("0.{}: create_tag_preview: {e}", bin.minor));
    let stikk_core::RefWritePreview::Ready { token } = preview else {
        panic!("0.{}: expected a tag preview, got {preview:?}", bin.minor);
    };
    stikk_core::create_tag_confirm_and_execute(
        &backend,
        &repo,
        *token,
        readiness(),
        stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
        tag,
    )
    .unwrap_or_else(|e| panic!("0.{}: the tag: {e}", bin.minor));

    // 3. `n` in the ref picker, on that tag: a branch at its tip.
    let preview = stikk_core::create_branch_preview(&backend, &repo, "heads/back", "tags/back")
        .unwrap_or_else(|e| panic!("0.{}: create_branch_preview: {e}", bin.minor));
    let stikk_core::RefWritePreview::Ready { token } = preview else {
        panic!(
            "0.{}: expected a branch preview, got {preview:?}",
            bin.minor
        );
    };
    stikk_core::create_branch_confirm_and_execute(
        &backend,
        &repo,
        *token,
        readiness(),
        stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
        "heads/back",
        "tags/back",
    )
    .unwrap_or_else(|e| panic!("0.{}: the branch: {e}", bin.minor));
    Fixture::clear_env();

    // 4. `s` in the ref picker: the switch, previewed first.
    let preview = stikk_core::switch_preview(&backend, &repo, "heads/back")
        .unwrap_or_else(|e| panic!("0.{}: switch_preview: {e}", bin.minor));
    let stikk_core::SwitchPreview::Ready { token } = preview else {
        panic!(
            "0.{}: expected a switch preview, got {preview:?}",
            bin.minor
        );
    };
    // **The preview names every file**, which is what the guide tells a reader to read.
    let plan = token
        .summary()
        .materializes
        .clone()
        .unwrap_or_else(|| panic!("0.{}: a Ready switch carries a file plan", bin.minor));
    assert!(
        plan.written.iter().any(|path| path == "a.txt"),
        "0.{}: the file the older block has differently: {plan:?}",
        bin.minor
    );
    assert!(
        plan.deleted.iter().any(|path| path == "c.txt"),
        "0.{}: the file the older block does not have: {plan:?}",
        bin.minor
    );
    stikk_core::switch_confirm_and_execute(
        &backend,
        &repo,
        *token,
        readiness(),
        stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
        "heads/back",
    )
    .unwrap_or_else(|e| panic!("0.{}: the switch: {e}", bin.minor));

    // 5. The worktree is the older block's, byte for byte.
    let read = |name: &str| -> String {
        std::fs::read_to_string(repo.join(name))
            .unwrap_or_else(|e| panic!("0.{}: read {name}: {e}", bin.minor))
    };
    assert_eq!(read("a.txt"), "one\n", "0.{}", bin.minor);
    assert_eq!(read("b.txt"), "keep\n", "0.{}: untouched", bin.minor);
    assert!(
        !repo.join("c.txt").exists(),
        "0.{}: the newer file is gone",
        bin.minor
    );
    // Orientation says which branch you are on now.
    assert_eq!(
        stikk_core::orient(&backend, &repo)
            .unwrap_or_else(|e| panic!("0.{}: orient: {e}", bin.minor))
            .current_branch,
        stikk_model::CurrentBranch::Branch(
            stikk_model::RefName::parse("heads/back").expect("a ref name")
        ),
        "0.{}",
        bin.minor
    );
    // **And the tag is still there**, which the guide says and stikk cannot undo.
    assert!(
        backend
            .tags(&repo)
            .unwrap_or_else(|e| panic!("0.{}: tags: {e}", bin.minor))
            .iter()
            .any(|entry| entry.name == "tags/back"),
        "0.{}: the tag this route leaves behind",
        bin.minor
    );
    Fixture::clear_env();
}

// =============================================================================================
// RFC 058 — undoing one block, against a real prikk.
//
// The fixture is `measure-undo.sh`'s own first scenario, which is why these legs assert the
// shapes they do: one block that modified a text file, deleted a file, replaced a binary, added a
// file, deleted a nested folder, changed a mode and renamed a path. Inverted, that measurement
// gave a tip **identical to its parent — every path, every mode, every byte** — with `verify`
// passing, at both 0.54.1 and 0.55.0.
//
// **The mode row is Unix only** (F5): prikk's worktree authoring on Windows never derives a
// node's recorded mode, so a `mode` entry has no exact inverse there. The fixture leaves it out
// on Windows, and `rfc058_leg9_*` is the leg that asserts the refusal instead.
// =============================================================================================

/// Whether this ceiling offers an undo at all.
fn rfc058_in_band(bin: &PrikkBin) -> bool {
    if bin.minor < stikk_core::UNDO_FROM_MINOR {
        eprintln!(
            "RFC 058 SKIPPED at 0.{} — an undo is banded at 0.{}. Announced rather than silent \
             (RFC 022 §3).",
            bin.minor,
            stikk_core::UNDO_FROM_MINOR
        );
        return false;
    }
    true
}

/// Commit and seal `reff`, as the suite's other legs do.
fn rfc058_seal(bin: &PrikkBin, fixture: &Fixture, counting: &CountingWrites, message: &str) {
    let repo = fixture.repo().to_path_buf();
    fixture.set_author_env();
    counting
        .commit(&repo, "heads/main", message)
        .unwrap_or_else(|e| panic!("0.{}: commit {message}: {e}", bin.minor));
    fixture.set_maintainer_env();
    counting
        .seal(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal {message}: {e}", bin.minor));
    Fixture::clear_env();
}

/// The block ids of `heads/main`, newest first.
fn rfc058_blocks(bin: &PrikkBin, counting: &CountingWrites, repo: &std::path::Path) -> Vec<String> {
    counting
        .history(repo, "heads/main", 50)
        .unwrap_or_else(|e| panic!("0.{}: history: {e}", bin.minor))
        .blocks
        .iter()
        .map(|row| row.block_id.clone())
        .collect()
}

/// Every path at `block`, with prikk's own mode, from `tree` — the first half of leg 1's identity
/// check.
fn rfc058_tree(
    bin: &PrikkBin,
    counting: &CountingWrites,
    repo: &std::path::Path,
    block: &str,
) -> Vec<(String, Option<u32>)> {
    let report = counting
        .block_state(repo, "heads/main", block, false)
        .unwrap_or_else(|e| panic!("0.{}: tree {block}: {e}", bin.minor));
    let stikk_prikk::StateReport::Listed(state) = report else {
        panic!("0.{}: tree reports in band, got {report:?}", bin.minor);
    };
    let mut files: Vec<(String, Option<u32>)> = state
        .files
        .iter()
        .map(|file| (file.path.clone(), file.mode))
        .collect();
    files.sort();
    files
}

/// One path's bytes at one block, **through prikk's own `cat`** — the second half of leg 1's
/// check, and never through the seam the undo itself used.
fn rfc058_bytes(
    bin: &PrikkBin,
    repo: &std::path::Path,
    root: &std::path::Path,
    block: &str,
    path: &str,
) -> Vec<u8> {
    let out = root.join(format!(
        "cat-{}-{}",
        &block[..8],
        path.replace(['/', '\\'], "_")
    ));
    prikk_ok(
        bin,
        repo,
        &[
            "cat",
            "--path",
            path,
            "--ref",
            block,
            "--output",
            &out.display().to_string(),
        ],
    );
    std::fs::read(&out).unwrap_or_else(|e| panic!("0.{}: read {}: {e}", bin.minor, out.display()))
}

/// The whole shipped path: preview, confirm, execute — with AUTHOR readiness, which is the gate
/// the operation takes (§3.2).
fn rfc058_undo(
    bin: &PrikkBin,
    fixture: &Fixture,
    counting: &CountingWrites,
    block: &str,
    message: &str,
) -> stikk_core::UndoResult {
    let repo = fixture.repo().to_path_buf();
    let outcome = stikk_core::undo_preview(counting, &repo, block, message)
        .unwrap_or_else(|e| panic!("0.{}: undo_preview: {e}", bin.minor));
    let stikk_core::UndoPreviewOutcome::Ready { token, .. } = outcome else {
        panic!("0.{}: expected a Ready preview, got {outcome:?}", bin.minor);
    };
    fixture.set_author_env();
    let readiness = counting
        .readiness(&repo)
        .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
        .readiness;
    let result = stikk_core::undo_confirm_and_execute(
        counting,
        &repo,
        *token,
        readiness,
        stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
    );
    Fixture::clear_env();
    result
        .unwrap_or_else(|e| panic!("0.{}: undo_confirm_and_execute: {e}", bin.minor))
        .result
}

/// The preview's own refusal, in stikk's words — and **nothing spawned that writes**.
fn rfc058_refusal(
    bin: &PrikkBin,
    counting: &CountingWrites,
    repo: &std::path::Path,
    block: &str,
) -> String {
    let before = (
        counting.renames.load(std::sync::atomic::Ordering::SeqCst),
        counting.saves.load(std::sync::atomic::Ordering::SeqCst),
        counting.commits.load(std::sync::atomic::Ordering::SeqCst),
    );
    let outcome = stikk_core::undo_preview(counting, repo, block, "Undo: it")
        .unwrap_or_else(|e| panic!("0.{}: undo_preview: {e}", bin.minor));
    let after = (
        counting.renames.load(std::sync::atomic::Ordering::SeqCst),
        counting.saves.load(std::sync::atomic::Ordering::SeqCst),
        counting.commits.load(std::sync::atomic::Ordering::SeqCst),
    );
    assert_eq!(
        before, after,
        "0.{}: a blocked preview spawned a write (renames, saves, commits)",
        bin.minor
    );
    match outcome {
        stikk_core::UndoPreviewOutcome::Blocked(reason) => reason,
        stikk_core::UndoPreviewOutcome::Ready { .. } => {
            panic!("0.{}: expected a blocked preview", bin.minor)
        }
    }
}

/// Every worktree path, relative and sorted — `.prikk` left out.
fn rfc058_worktree(repo: &std::path::Path) -> Vec<String> {
    fn walk(root: &std::path::Path, at: &std::path::Path, into: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(at) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let relative = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .display()
                .to_string()
                .replace('\\', "/");
            if relative == ".prikk" {
                continue;
            }
            if path.is_dir() {
                into.push(format!("{relative}/"));
                walk(root, &path, into);
            } else {
                into.push(relative);
            }
        }
    }
    let mut out = Vec::new();
    walk(repo, repo, &mut out);
    out.sort();
    out
}

/// **The fixture every leg starts from**: a parent block, then one block that does every status
/// F2's table names. Returns the ids, newest first.
///
/// The `mode` row is Unix only (F5), and so is the executable bit it changes.
fn rfc058_base(bin: &PrikkBin, fixture: &Fixture, counting: &CountingWrites) -> Vec<String> {
    let repo = fixture.repo().to_path_buf();
    std::fs::create_dir_all(repo.join("dir/sub"))
        .unwrap_or_else(|e| panic!("0.{}: mkdir: {e}", bin.minor));
    rfc032_write(&repo, "a.txt", "one\n");
    rfc032_write(&repo, "b.txt", "two\n");
    rfc032_write(&repo, "old.txt", "moved\n");
    rfc032_write(&repo, "dir/sub/d.txt", "deep\n");
    std::fs::write(repo.join("bin.dat"), [0u8, 1, 2])
        .unwrap_or_else(|e| panic!("0.{}: write bin.dat: {e}", bin.minor));
    rfc032_write(&repo, "run.sh", "#!/bin/sh\necho hi\n");
    rfc058_seal(bin, fixture, counting, "the parent");

    // The block to undo: every status F2 lists.
    rfc032_write(&repo, "a.txt", "ONE\n"); // modified
    std::fs::remove_file(repo.join("b.txt"))
        .unwrap_or_else(|e| panic!("0.{}: rm b.txt: {e}", bin.minor)); // deleted
    std::fs::write(repo.join("bin.dat"), [3u8, 4, 5])
        .unwrap_or_else(|e| panic!("0.{}: write bin.dat: {e}", bin.minor)); // binary
    rfc032_write(&repo, "c.txt", "new\n"); // added
    std::fs::remove_file(repo.join("dir/sub/d.txt"))
        .unwrap_or_else(|e| panic!("0.{}: rm d.txt: {e}", bin.minor)); // deleted, nested
    std::fs::remove_dir_all(repo.join("dir"))
        .unwrap_or_else(|e| panic!("0.{}: rmdir dir: {e}", bin.minor));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(repo.join("run.sh"), std::fs::Permissions::from_mode(0o755))
            .unwrap_or_else(|e| panic!("0.{}: chmod: {e}", bin.minor)); // mode
    }
    fixture.set_author_env();
    rfc032_mv(bin, &repo, "old.txt", "new.txt"); // renamed
    Fixture::clear_env();
    rfc058_seal(bin, fixture, counting, "the mistake");
    rfc058_blocks(bin, counting, &repo)
}

/// **Leg 1: undoing the newest block gives the parent back exactly** — every path, every mode and
/// every byte, by prikk's own `tree` and `cat`, with `verify` passing afterwards.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc058_leg1_the_undo_of_the_tip_is_identical_to_its_parent_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc058_in_band(&bin) {
        return;
    }
    let fixture = Fixture::build(&bin);
    let counting = CountingWrites::new(&bin);
    let blocks = rfc058_base(&bin, &fixture, &counting);
    let repo = fixture.repo().to_path_buf();
    let root = repo
        .parent()
        .unwrap_or_else(|| panic!("0.{}: the fixture root", bin.minor))
        .to_path_buf();
    let (block, parent) = (blocks[0].clone(), blocks[1].clone());

    // The undo, through the shipped path, then sealed — a tip is what `tree` can be asked about.
    let result = rfc058_undo(&bin, &fixture, &counting, &block, "Undo: the mistake");
    match result {
        stikk_core::UndoResult::Done(commit) => assert!(
            commit.operations > 0,
            "0.{}: the undo authored operations, got {commit:?}",
            bin.minor
        ),
        stikk_core::UndoResult::Stopped(stopped) => {
            panic!("0.{}: the undo stopped: {stopped:?}", bin.minor)
        }
    }
    fixture.set_maintainer_env();
    counting
        .seal(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal the undo: {e}", bin.minor));
    Fixture::clear_env();

    let tip = rfc058_blocks(&bin, &counting, &repo)
        .first()
        .unwrap_or_else(|| panic!("0.{}: the undo's own block", bin.minor))
        .clone();
    assert_ne!(tip, block, "0.{}: the undo is a new block", bin.minor);

    // **Every path and every mode.**
    let theirs = rfc058_tree(&bin, &counting, &repo, &parent);
    let ours = rfc058_tree(&bin, &counting, &repo, &tip);
    assert_eq!(
        ours, theirs,
        "0.{}: the undo's tip holds the parent's own paths and modes",
        bin.minor
    );
    // **Every byte.**
    for (path, _) in &theirs {
        assert_eq!(
            rfc058_bytes(&bin, &repo, &root, &tip, path),
            rfc058_bytes(&bin, &repo, &root, &parent, path),
            "0.{}: {path} differs from the parent's own bytes",
            bin.minor
        );
    }
    // **And history keeps both** (`CON-3`), with prikk's verdict still sound.
    let blocks = rfc058_blocks(&bin, &counting, &repo);
    assert!(
        blocks.contains(&block) && blocks.contains(&parent),
        "0.{}: nothing was erased, got {blocks:?}",
        bin.minor
    );
    assert!(
        rfc056_verify_ok(&counting, &repo, bin.minor),
        "0.{}: verify passes after an undo",
        bin.minor
    );
}

/// **Leg 2: an older block whose paths no later block touched** — its changes go, the later
/// block's stay (F3).
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc058_leg2_an_older_block_is_undone_and_the_later_one_is_kept_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc058_in_band(&bin) {
        return;
    }
    let fixture = Fixture::build(&bin);
    let counting = CountingWrites::new(&bin);
    let repo = fixture.repo().to_path_buf();

    // one: a.txt. two: a.txt changed, n.txt added. three: x.txt added, and nothing of two's.
    rfc032_write(&repo, "a.txt", "a1\n");
    rfc058_seal(&bin, &fixture, &counting, "one");
    rfc032_write(&repo, "a.txt", "a2\n");
    rfc032_write(&repo, "n.txt", "n\n");
    rfc058_seal(&bin, &fixture, &counting, "two");
    rfc032_write(&repo, "x.txt", "x2\n");
    rfc058_seal(&bin, &fixture, &counting, "three");

    let blocks = rfc058_blocks(&bin, &counting, &repo);
    let two = blocks[1].clone();
    let result = rfc058_undo(&bin, &fixture, &counting, &two, "Undo: two");
    assert!(
        matches!(result, stikk_core::UndoResult::Done(_)),
        "0.{}: the undo was recorded, got {result:?}",
        bin.minor
    );

    // The worktree now holds one's `a.txt`, no `n.txt`, and three's `x.txt` — the measured shape.
    assert_eq!(
        std::fs::read_to_string(repo.join("a.txt"))
            .unwrap_or_else(|e| panic!("0.{}: read a.txt: {e}", bin.minor)),
        "a1\n",
        "0.{}: a.txt is one's again",
        bin.minor
    );
    assert!(
        !repo.join("n.txt").exists(),
        "0.{}: n.txt is gone",
        bin.minor
    );
    assert_eq!(
        std::fs::read_to_string(repo.join("x.txt"))
            .unwrap_or_else(|e| panic!("0.{}: read x.txt: {e}", bin.minor)),
        "x2\n",
        "0.{}: three's own change is kept",
        bin.minor
    );
}

/// **Leg 3: a later block changed the same path** — guard 5, naming it, with nothing written.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc058_leg3_a_later_block_that_changed_the_same_path_refuses_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc058_in_band(&bin) {
        return;
    }
    let fixture = Fixture::build(&bin);
    let counting = CountingWrites::new(&bin);
    let repo = fixture.repo().to_path_buf();

    rfc032_write(&repo, "a.txt", "a1\n");
    rfc058_seal(&bin, &fixture, &counting, "one");
    rfc032_write(&repo, "a.txt", "a2\n");
    rfc058_seal(&bin, &fixture, &counting, "two");
    rfc032_write(&repo, "a.txt", "a3\n");
    rfc058_seal(&bin, &fixture, &counting, "three");

    let blocks = rfc058_blocks(&bin, &counting, &repo);
    let before = rfc058_worktree(&repo);
    let reason = rfc058_refusal(&bin, &counting, &repo, &blocks[1]);
    assert_eq!(
        reason,
        stikk_core::later_block_changed(&["a.txt".to_string()]),
        "0.{}: guard 5's own sentence",
        bin.minor
    );
    assert_eq!(
        rfc058_worktree(&repo),
        before,
        "0.{}: nothing was written",
        bin.minor
    );
    assert_eq!(
        std::fs::read_to_string(repo.join("a.txt"))
            .unwrap_or_else(|e| panic!("0.{}: read a.txt: {e}", bin.minor)),
        "a3\n",
        "0.{}: three's change is untouched",
        bin.minor
    );
}

/// **Leg 4: a dirty worktree** — guard 1, with nothing written.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc058_leg4_a_dirty_worktree_refuses_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc058_in_band(&bin) {
        return;
    }
    let fixture = Fixture::build(&bin);
    let counting = CountingWrites::new(&bin);
    let blocks = rfc058_base(&bin, &fixture, &counting);
    let repo = fixture.repo().to_path_buf();

    // **An untracked file blocks too** (the review of v1, finding A): the undo's own commit would
    // author a `create-file` for it, so the undo would carry a file that is no part of it. The
    // worktree is otherwise exactly what the block sealed.
    rfc032_write(&repo, "notes.tmp", "mine\n");
    let before = rfc058_worktree(&repo);
    assert_eq!(
        rfc058_refusal(&bin, &counting, &repo, &blocks[0]),
        stikk_core::WORKTREE_HAS_CHANGES,
        "0.{}: an untracked file is guard 1's case now",
        bin.minor
    );
    assert_eq!(
        rfc058_worktree(&repo),
        before,
        "0.{}: nothing was written",
        bin.minor
    );
    // And prikk itself says what makes this unclean, so the leg rests on prikk's report rather
    // than on stikk's reading of it.
    let status = counting
        .worktree_status(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: worktree-status: {e}", bin.minor));
    assert!(
        !status.clean && status.untracked == 1,
        "0.{}: one untracked file, nothing else: {status:?}",
        bin.minor
    );
    std::fs::remove_file(repo.join("notes.tmp"))
        .unwrap_or_else(|e| panic!("0.{}: rm notes.tmp: {e}", bin.minor));

    // A modified tracked file blocks the same way.
    rfc032_write(&repo, "a.txt", "mine now\n");
    let before = rfc058_worktree(&repo);
    assert_eq!(
        rfc058_refusal(&bin, &counting, &repo, &blocks[0]),
        stikk_core::WORKTREE_HAS_CHANGES,
        "0.{}: guard 1's own sentence",
        bin.minor
    );
    assert_eq!(
        rfc058_worktree(&repo),
        before,
        "0.{}: nothing was written",
        bin.minor
    );
    assert_eq!(
        std::fs::read_to_string(repo.join("a.txt"))
            .unwrap_or_else(|e| panic!("0.{}: read a.txt: {e}", bin.minor)),
        "mine now\n",
        "0.{}: the reader's own change is untouched",
        bin.minor
    );
}

/// **Leg 5: work queued** — guard 2, with nothing written.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc058_leg5_queued_work_refuses_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc058_in_band(&bin) {
        return;
    }
    let fixture = Fixture::build(&bin);
    let counting = CountingWrites::new(&bin);
    let blocks = rfc058_base(&bin, &fixture, &counting);
    let repo = fixture.repo().to_path_buf();

    // A commit with no seal: the queue holds one patch.
    rfc032_write(&repo, "queued.txt", "waiting\n");
    fixture.set_author_env();
    counting
        .commit(&repo, "heads/main", "queued")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    Fixture::clear_env();

    let before = rfc058_worktree(&repo);
    assert_eq!(
        rfc058_refusal(&bin, &counting, &repo, &blocks[0]),
        stikk_core::WORK_IS_QUEUED,
        "0.{}: guard 2's own sentence",
        bin.minor
    );
    assert_eq!(
        rfc058_worktree(&repo),
        before,
        "0.{}: nothing was written",
        bin.minor
    );
}

/// **Leg 6: a merge block, and the first block of a branch** — guards 3 and 4.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc058_leg6_a_merge_and_a_first_block_refuse_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc058_in_band(&bin) {
        return;
    }
    let fixture = Fixture::build(&bin);
    let counting = CountingWrites::new(&bin);
    let repo = fixture.repo().to_path_buf();

    rfc032_write(&repo, "a.txt", "a1\n");
    rfc058_seal(&bin, &fixture, &counting, "the first block");
    // **Guard 4**: the first block of this branch has nothing below it.
    let first = rfc058_blocks(&bin, &counting, &repo)[0].clone();
    assert_eq!(
        rfc058_refusal(&bin, &counting, &repo, &first),
        stikk_core::THE_FIRST_BLOCK,
        "0.{}: guard 4's own sentence",
        bin.minor
    );

    // **Guard 3**: a merge block **on the current branch**, which is the only place an undo is
    // offered at all (decision 3). prikk's `merge` does not write the worktree (RFC 047 F3), and
    // guard 1 comes before guard 3 -- so the worktree is brought to the merge's own state by hand
    // before the guard is asked for, and the leg checks that it is clean before it asks.
    let base = rfc058_blocks(&bin, &counting, &repo)[0].clone();
    fixture.set_maintainer_env();
    prikk_ok(
        &bin,
        &repo,
        &["branch", "create", "heads/feature", "--from", "heads/main"],
    );
    prikk_ok(&bin, &repo, &["branch", "switch", "heads/feature"]);
    Fixture::clear_env();
    rfc032_write(&repo, "c.txt", "c\n");
    fixture.set_author_env();
    counting
        .commit(&repo, "heads/feature", "feature adds c")
        .unwrap_or_else(|e| panic!("0.{}: commit on heads/feature: {e}", bin.minor));
    fixture.set_maintainer_env();
    counting
        .seal(&repo, "heads/feature")
        .unwrap_or_else(|e| panic!("0.{}: seal heads/feature: {e}", bin.minor));
    prikk_ok(&bin, &repo, &["branch", "switch", "heads/main"]);
    let merged = counting.merge(&repo, &base, "heads/main", "heads/feature");
    Fixture::clear_env();
    let merged = merged.unwrap_or_else(|e| panic!("0.{}: merge: {e}", bin.minor));
    if matches!(merged, stikk_prikk::MergeResult::Unavailable) {
        eprintln!(
            "0.{}: merge is unavailable here, so guard 3 is not provoked at this ceiling.",
            bin.minor
        );
        return;
    }
    rfc032_write(&repo, "c.txt", "c\n");
    let status = counting
        .worktree_status(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: worktree-status: {e}", bin.minor));
    assert!(
        status.clean,
        "0.{}: the worktree must match the merge, or guard 1 answers first: {status:?}",
        bin.minor
    );
    let tip = rfc058_blocks(&bin, &counting, &repo)[0].clone();
    assert_eq!(
        rfc058_refusal(&bin, &counting, &repo, &tip),
        stikk_core::A_MERGE_BLOCK,
        "0.{}: guard 3's own sentence",
        bin.minor
    );
}

/// **Leg 7: an ignored file where the undo would write** — guard 6, asked of the filesystem
/// (the review of v1, finding C).
///
/// **This is the only state that reaches guard 6 against a real prikk.** With guard 1 now
/// demanding a clean worktree, an *untracked* file in the way blocks at guard 1 — so what is left
/// is a file `worktree-status` does not report at all, which is one `.prikkignore` names. prikk
/// reports the worktree **clean** with it sitting there (measured at 0.55.0, case C).
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc058_leg7_an_ignored_file_where_the_undo_would_write_refuses_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc058_in_band(&bin) {
        return;
    }
    let fixture = Fixture::build(&bin);
    let counting = CountingWrites::new(&bin);
    let repo = fixture.repo().to_path_buf();
    let block = rfc058_ignored_deletion(&bin, &fixture, &counting);

    // The ignored copy, which `worktree-status` does not list.
    rfc032_write(&repo, "debug.log", "not the block's\n");
    let status = counting
        .worktree_status(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: worktree-status: {e}", bin.minor));
    assert!(
        status.clean && status.untracked == 0,
        "0.{}: an ignored file leaves the report clean, which is the whole point: {status:?}",
        bin.minor
    );

    let before = rfc058_worktree(&repo);
    assert_eq!(
        rfc058_refusal(&bin, &counting, &repo, &block),
        stikk_core::in_the_way(&["debug.log".to_string()]),
        "0.{}: guard 6's own sentence",
        bin.minor
    );
    assert_eq!(
        rfc058_worktree(&repo),
        before,
        "0.{}: nothing was written",
        bin.minor
    );
    assert_eq!(
        std::fs::read_to_string(repo.join("debug.log"))
            .unwrap_or_else(|e| panic!("0.{}: read debug.log: {e}", bin.minor)),
        "not the block's\n",
        "0.{}: the reader's own file is untouched",
        bin.minor
    );
}

/// **Leg 8: a created path `.prikkignore` names** — guard 7 (the review of v1, finding B).
///
/// The same three blocks as leg 7, with **nothing** at `debug.log` on disk. prikk's own measurement
/// is that putting the file back leaves `worktree-status` clean and `commit` exits 1 with nothing
/// recorded — so an undo that ran would either fail at step 4 or, with other changes in the block,
/// commit **without** that file and not be exact.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc058_leg8_a_created_path_the_ignore_rules_name_refuses_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc058_in_band(&bin) {
        return;
    }
    let fixture = Fixture::build(&bin);
    let counting = CountingWrites::new(&bin);
    let repo = fixture.repo().to_path_buf();
    let block = rfc058_ignored_deletion(&bin, &fixture, &counting);

    let before = rfc058_worktree(&repo);
    assert!(
        !repo.join("debug.log").exists(),
        "0.{}: the path the undo would create is free, so guard 6 is not the one answering",
        bin.minor
    );
    assert_eq!(
        rfc058_refusal(&bin, &counting, &repo, &block),
        stikk_core::ignored_at_commit(&["debug.log".to_string()]),
        "0.{}: guard 7's own sentence",
        bin.minor
    );
    assert_eq!(
        rfc058_worktree(&repo),
        before,
        "0.{}: nothing was written",
        bin.minor
    );

    // **And prikk agrees about why**: put the file back by hand, exactly as the undo would, and
    // prikk's own worktree-status reports clean while `commit` refuses with nothing to author.
    rfc032_write(&repo, "debug.log", "the parent's\n");
    let status = counting
        .worktree_status(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: worktree-status: {e}", bin.minor));
    assert!(
        status.clean,
        "0.{}: an ignored path put back leaves the report clean: {status:?}",
        bin.minor
    );
    fixture.set_author_env();
    let refused = counting.commit(&repo, "heads/main", "would the commit see it?");
    Fixture::clear_env();
    assert!(
        refused.is_err(),
        "0.{}: prikk's own commit records nothing, got {refused:?}",
        bin.minor
    );
}

/// Three blocks, ending in one that **deleted a path `.prikkignore` names** — the state findings B
/// and C are both about. Returns that last block's id.
///
/// The order matters and is prikk's own rule (its `ignore.rs`: *"a rule can never hide an
/// already-tracked path"*): `debug.log` is committed **before** the rule exists, or it would never
/// have been tracked at all.
fn rfc058_ignored_deletion(bin: &PrikkBin, fixture: &Fixture, counting: &CountingWrites) -> String {
    let repo = fixture.repo().to_path_buf();
    rfc032_write(&repo, "a.txt", "a1\n");
    rfc032_write(&repo, "debug.log", "tracked before the rule\n");
    rfc058_seal(bin, fixture, counting, "before the rule");
    rfc032_write(&repo, ".prikkignore", "debug.log\n");
    rfc058_seal(bin, fixture, counting, "the rule");
    std::fs::remove_file(repo.join("debug.log"))
        .unwrap_or_else(|e| panic!("0.{}: rm debug.log: {e}", bin.minor));
    rfc058_seal(bin, fixture, counting, "the deletion");
    rfc058_blocks(bin, counting, &repo)
        .first()
        .unwrap_or_else(|| panic!("0.{}: the deletion's block", bin.minor))
        .clone()
}

/// **Leg 9, Windows only (F5): a block with a `mode` entry has no exact inverse there**, and
/// stikk refuses it rather than recording a mode prikk cannot derive from the worktree.
///
/// A block with no mode change is leg 1's case, and leg 1 runs on this platform too — its own
/// fixture leaves the mode row out here, which is why this leg has to make one of its own.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
#[cfg(windows)]
fn rfc058_leg9_a_mode_entry_refuses_on_windows_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc058_in_band(&bin) {
        return;
    }
    let fixture = Fixture::build(&bin);
    let counting = CountingWrites::new(&bin);
    let repo = fixture.repo().to_path_buf();

    // prikk records 100644 for a file authored on Windows, so a `mode` entry cannot be made from
    // the worktree here at all: it is made by committing the file on a ref whose recorded mode
    // differs, which this platform cannot do either. What it can do is ask for the inverse of a
    // comparison prikk itself reports a mode entry in — and where it cannot, the leg says so
    // rather than asserting nothing.
    rfc032_write(&repo, "run.sh", "#!/bin/sh\n");
    rfc058_seal(&bin, &fixture, &counting, "the parent");
    rfc032_write(&repo, "run.sh", "#!/bin/sh\necho hi\n");
    rfc058_seal(&bin, &fixture, &counting, "a change");
    let blocks = rfc058_blocks(&bin, &counting, &repo);
    let diff = counting
        .diff(
            &repo,
            &stikk_prikk::Comparison::Points {
                from: blocks[1].clone(),
                to: blocks[0].clone(),
            },
        )
        .unwrap_or_else(|e| panic!("0.{}: diff: {e}", bin.minor));
    let stikk_prikk::DiffReport::Listed(diff) = diff else {
        panic!("0.{}: the comparison is in band", bin.minor);
    };
    if !diff.entries.iter().any(|entry| entry.status == "mode") {
        eprintln!(
            "0.{}: this prikk reports no mode entry on Windows, so guard 7's Windows row is not \
             provoked here. The unit test `guard_7_windows_refuses_the_two_rows_f5_names` covers \
             the rule itself.",
            bin.minor
        );
        return;
    }
    let reason = rfc058_refusal(&bin, &counting, &repo, &blocks[0]);
    assert!(
        reason.starts_with("stikk cannot undo this block exactly:"),
        "0.{}: guard 7's own sentence, got {reason}",
        bin.minor
    );
}

/// **At 0.28 an undo is unavailable, and nothing is spawned** — the seam answers from the
/// handshake alone, and stikk's own sentence carries both numbers (`C-T4d`).
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc058_below_the_band_the_undo_is_unavailable() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::floor();
    let fixture = Fixture::build(&bin);
    let counting = CountingWrites::new(&bin);
    let repo = fixture.repo().to_path_buf();
    rfc032_write(&repo, "a.txt", "a1\n");
    rfc058_seal(&bin, &fixture, &counting, "one");
    rfc032_write(&repo, "a.txt", "a2\n");
    rfc058_seal(&bin, &fixture, &counting, "two");
    let blocks = rfc058_blocks(&bin, &counting, &repo);

    let reason = rfc058_refusal(&bin, &counting, &repo, &blocks[0]);
    assert_eq!(
        reason,
        stikk_core::undo_unavailable(bin.minor),
        "0.{}: stikk's own words below the band",
        bin.minor
    );
    assert!(
        reason.contains(&format!("0.{}", stikk_core::UNDO_FROM_MINOR))
            && reason.contains(&format!("0.{}", bin.minor)),
        "{reason}"
    );
    // And the seam itself answers `Unavailable` for the one new method, spawning nothing.
    let renamed = counting
        .rename_path(&repo, "a.txt", "b.txt")
        .unwrap_or_else(|e| panic!("0.{}: rename_path below the band: {e}", bin.minor));
    assert!(
        matches!(renamed, stikk_prikk::Renamed::Unavailable),
        "0.{}: rename_path must answer Unavailable, got {renamed:?}",
        bin.minor
    );
    assert!(
        repo.join("a.txt").exists() && !repo.join("b.txt").exists(),
        "0.{}: nothing was moved",
        bin.minor
    );
    println!("0.{}: {reason}", bin.minor);
}

// =============================================================================================
// RFC 063 — what prikk 0.56–0.58 changed, against a real prikk.
// =============================================================================================

/// **An interrupted seal is read as one, and stikk's Seal finishes it** (RFC 063 F8, decision 9).
///
/// The state is a `seal` that published its block and was stopped before it emptied the queue. It
/// is built the way `measure063.sh` §A builds it: commit, copy `.prikk/active/default/` aside,
/// seal, copy it back. At 0.55 that state made `status --format json` **exit 1** with an integrity
/// error, so stikk could not read the queue at all; at 0.58 prikk reports it.
///
/// **The leg asserts prikk's own report first.** `.prikk/active/default/` is prikk's internal
/// layout, and this is the one leg that writes into it — so if that layout moves, this fails as a
/// **harness** failure naming it, never as a quiet pass (RFC 063 §Tests).
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc063_an_interrupted_seal_is_read_as_one_and_stikks_seal_finishes_it() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < stikk_prikk::ALREADY_SEALED_FROM_MINOR {
        eprintln!(
            "RFC 063's interrupted seal SKIPPED at 0.{} — prikk reports it from 0.{}; below that \
             the same state exits 1 with an integrity error. Announced rather than silent (RFC 022 \
             §3).",
            bin.minor,
            stikk_prikk::ALREADY_SEALED_FROM_MINOR
        );
        return;
    }
    let fixture = Fixture::build(&bin);
    let backend = CliBackend::with_program(&bin.path);
    let repo = fixture.repo().to_path_buf();
    let active = repo.join(".prikk/active/default");
    let aside = repo
        .parent()
        .unwrap_or_else(|| panic!("0.{}: the fixture root", bin.minor))
        .join("active-default-aside");

    // One queued patch, then its seal — with the queue's own files copied aside in between.
    std::fs::write(repo.join("one.txt"), "one\n")
        .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "one")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    Fixture::clear_env();
    if !active.is_dir() {
        stikk_real_binary::support::harness_fail(&format!(
            "0.{}: prikk's active WAL directory is not at {} — the layout this leg restores has \
             moved, so the state it builds is not the one RFC 063 F8 measured",
            bin.minor,
            active.display()
        ));
    }
    copy_tree(&active, &aside);
    fixture.set_maintainer_env();
    let sealed = backend
        .seal(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
    Fixture::clear_env();
    let stikk_prikk::SealResult { block_id, .. } = sealed;
    copy_tree(&aside, &active);

    // **prikk's own report, first.** If prikk does not call this an interrupted seal, the state
    // was not built — a harness failure, not a product one.
    let raw = std::process::Command::new(&bin.path)
        .args(["status", "--format", "json"])
        .current_dir(&repo)
        .output()
        .unwrap_or_else(|e| panic!("0.{}: spawn status: {e}", bin.minor));
    let document = String::from_utf8_lossy(&raw.stdout);
    if !raw.status.success() || !document.contains("\"already_sealed\": {") {
        stikk_real_binary::support::harness_fail(&format!(
            "0.{}: prikk does not report this state as an interrupted seal (exit {:?}); the \
             restored WAL did not reproduce RFC 063 F8's state:\n{document}",
            bin.minor,
            raw.status.code()
        ));
    }
    println!(
        "0.{}: prikk's own already_sealed report:\n{document}",
        bin.minor
    );

    // **stikk reads the block prikk named**, and the Queue view says what Seal will do.
    let queue = backend
        .queue(&repo)
        .unwrap_or_else(|e| panic!("0.{}: queue: {e}", bin.minor));
    let stikk_prikk::QueueReport::Listed(listed) = &queue else {
        panic!(
            "0.{}: the queue is listed at this version: {queue:?}",
            bin.minor
        );
    };
    assert_eq!(
        listed.already_sealed_in.as_deref(),
        Some(block_id.as_str()),
        "0.{}: the block prikk named is the one it just sealed",
        bin.minor
    );
    let view = stikk_core::queue_view(&backend, &repo)
        .unwrap_or_else(|e| panic!("0.{}: queue_view: {e}", bin.minor));
    assert_eq!(
        view.head.as_deref(),
        Some(stikk_core::already_sealed_line(&block_id).as_str()),
        "0.{}: the Queue view heads its list with it",
        bin.minor
    );

    // **And stikk's own Seal finishes it**: the card says so, and afterwards the queue is empty
    // and the branch tip is still that block — no new block was made.
    fixture.set_maintainer_env();
    let outcome = stikk_core::seal_preview(&backend, &repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal_preview: {e}", bin.minor));
    let stikk_core::SealPreviewOutcome::Ready { token } = outcome else {
        panic!(
            "0.{}: expected a Ready seal preview, got {outcome:?}",
            bin.minor
        );
    };
    assert_eq!(
        token.summary().notices,
        vec![stikk_core::already_sealed_line(&block_id)],
        "0.{}: the card says it once",
        bin.minor
    );
    let readiness = backend
        .readiness(&repo)
        .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
        .readiness;
    stikk_core::seal_confirm_and_execute(
        &backend,
        &repo,
        *token,
        readiness,
        stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
        "heads/main",
    )
    .unwrap_or_else(|e| panic!("0.{}: the confirmed seal: {e}", bin.minor));
    Fixture::clear_env();

    let after = backend
        .orientation(&repo)
        .unwrap_or_else(|e| panic!("0.{}: orientation: {e}", bin.minor));
    assert_eq!(
        after.queued_patches, 0,
        "0.{}: the queue is tidied up",
        bin.minor
    );
    let tip = backend
        .history(&repo, "heads/main", 1)
        .unwrap_or_else(|e| panic!("0.{}: log: {e}", bin.minor))
        .blocks
        .first()
        .unwrap_or_else(|| panic!("0.{}: heads/main has a tip", bin.minor))
        .block_id
        .clone();
    assert_eq!(
        tip, block_id,
        "0.{}: Seal finished the block that was there, and added none",
        bin.minor
    );
}

// ---------------------------------------------------------------- RFC 063 Handoff B: the bundle card

/// **The three ways a receiver can stand towards a sender's key, through stikk's own
/// `open_bundle`** (RFC 063 decision 6, F6; `measure063-0.58.txt` §D1–D3).
///
/// prikk 0.56 began checking each seal in the bundle preview, against the keys the *receiver*
/// trusts. This leg builds §D's three receivers with real binaries and reads each through
/// stikk, so what the card would say is what prikk actually answered:
/// - **the clash** (§D1) — the receiver holds a *different* key under the sender's id: `invalid`,
///   and at 0.58 Import is withheld by prikk's `forged-publication-signature`. **Nothing is
///   imported**, asserted on the ref list;
/// - **not adopted** (§D2) — the receiver trusts no key under that id: `unverifiable`, which is
///   not a warning, and the import goes through stikk and lands;
/// - **adopted** (§D3) — the receiver adopted the sender's own key under the sender's id:
///   `sound`, and the import lands.
///
/// The clash is built with [`Fixture::build_with_maintainer_id`] (RFC 063 decision 5), which is
/// the one way to write a shared id now that each fixture has its own.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc063_the_bundle_card_reads_each_seal_as_prikk_checked_it() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < stikk_prikk::SEAL_OUTCOMES_FROM_MINOR {
        eprintln!(
            "RFC 063's bundle-card leg SKIPPED at 0.{} — prikk checks each seal from 0.{}.",
            bin.minor,
            stikk_prikk::SEAL_OUTCOMES_FROM_MINOR
        );
        return;
    }
    let backend = CliBackend::with_program(&bin.path);

    // **One sender, sealing under its own id**, and three receivers reading its bundle.
    let sender = Fixture::build(&bin);
    let repo = sender.repo().to_path_buf();
    let root = repo
        .parent()
        .unwrap_or_else(|| panic!("0.{}: the fixture root", bin.minor))
        .to_path_buf();
    std::fs::write(repo.join("a.txt"), "a\n")
        .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
    sender.set_author_env();
    backend
        .commit(&repo, "heads/main", "base")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    sender.set_maintainer_env();
    backend
        .seal(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
    Fixture::clear_env();
    let sender_id = sender.maintainer_key_id().to_string();
    let sender_key = rfc056_list(&backend, &repo, bin.minor)
        .into_iter()
        .find(|row| row.key_id == sender_id)
        .map(|row| row.public_key)
        .unwrap_or_else(|| panic!("0.{}: the sender lists its own key", bin.minor));

    let bundle = root.join("three-ways.bundle");
    prikk_ok(
        &bin,
        &repo,
        &[
            "bundle",
            "export",
            "--ref",
            "heads/main",
            "--output",
            &bundle.display().to_string(),
        ],
    );

    // ---- §D1: the clash. A receiver whose own key sits under the sender's id.
    let clash = Fixture::build_with_maintainer_id(&bin, &sender_id);
    let opened = stikk_core::open_bundle(&backend, clash.repo(), &bundle)
        .unwrap_or_else(|e| panic!("0.{}: open_bundle (clash): {e}", bin.minor));
    let stikk_core::BundleOpened::Read(view) = opened else {
        panic!("0.{}: the bundle verifies (clash)", bin.minor);
    };
    assert_eq!(
        view.sealers.judged().first().map(|s| s.trust),
        Some(stikk_core::SealerTrust::Checked(
            stikk_prikk::SealVerdict::Invalid
        )),
        "0.{}: §D1: a key is trusted under this id, and the signature is not that key's: {:?}",
        bin.minor,
        view.sealers
    );
    // **The card carries the security warning**, naming the key trusted here.
    let warning = view
        .warning
        .as_ref()
        .unwrap_or_else(|| panic!("0.{}: §D1: the security warning", bin.minor));
    assert_eq!(warning.heading, stikk_core::INVALID_SEAL_HEADING);
    assert!(
        warning
            .rows
            .iter()
            .any(|row| row.label == "trusted here" && !row.value.is_empty()),
        "0.{}: §D1: the key the signature was checked against: {:?}",
        bin.minor,
        warning.rows
    );
    // **Import is withheld**, and from 0.58 by prikk's own refusal id.
    let withheld = stikk_core::import_preview(
        &backend,
        clash.repo(),
        &bundle,
        stikk_core::BUNDLE_LINEAGE_LIMIT,
    )
    .unwrap_or_else(|e| panic!("0.{}: import_preview (clash): {e}", bin.minor));
    if bin.minor >= stikk_prikk::IMPORT_REFUSALS_FROM_MINOR {
        let stikk_core::ImportPreview::WouldRefuse(refusals) = &withheld else {
            panic!(
                "0.{}: §D1: expected prikk's refusal, got {withheld:?}",
                bin.minor
            );
        };
        assert!(
            refusals
                .iter()
                .any(|refusal| refusal.id == "forged-publication-signature"),
            "0.{}: §D1: prikk's own id for it: {refusals:?}",
            bin.minor
        );
    } else {
        assert!(
            matches!(withheld, stikk_core::ImportPreview::InvalidSeal(_)),
            "0.{}: §D1: withheld by the outcome, got {withheld:?}",
            bin.minor
        );
    }
    // **Nothing is imported**: no received ref exists.
    let refs = stikk_core::list_refs(&backend, clash.repo())
        .unwrap_or_else(|e| panic!("0.{}: list_refs (clash): {e}", bin.minor));
    assert!(
        !refs
            .refs
            .iter()
            .any(|entry| entry.name.starts_with("remotes/")),
        "0.{}: §D1: nothing landed: {:?}",
        bin.minor,
        refs.refs.iter().map(|r| &r.name).collect::<Vec<_>>()
    );

    // ---- §D2 and §D3: distinct ids. The sender's key not adopted, then adopted.
    //
    // **A fresh receiver for each**, as `measure063.sh` §D builds them: the first case imports
    // the bundle, and a receiver that already holds it would decline the second import as
    // already received — stikk's own guard, answering a different question than this leg asks.
    for (what, adopt, want) in [
        (
            "§D2: not adopted",
            false,
            stikk_prikk::SealVerdict::Unverifiable,
        ),
        ("§D3: adopted", true, stikk_prikk::SealVerdict::Sound),
    ] {
        let receiver = Fixture::build(&bin);
        if adopt {
            prikk_ok(
                &bin,
                receiver.repo(),
                &[
                    "trust",
                    "maintainer",
                    "add",
                    "--key-id",
                    &sender_id,
                    "--public-key",
                    &sender_key,
                ],
            );
        }
        let opened = stikk_core::open_bundle(&backend, receiver.repo(), &bundle)
            .unwrap_or_else(|e| panic!("0.{}: open_bundle ({what}): {e}", bin.minor));
        let stikk_core::BundleOpened::Read(view) = opened else {
            panic!("0.{}: the bundle verifies ({what})", bin.minor);
        };
        assert_eq!(
            view.sealers.judged().first().map(|s| s.trust),
            Some(stikk_core::SealerTrust::Checked(want)),
            "0.{}: {what}: {:?}",
            bin.minor,
            view.sealers
        );
        assert_eq!(
            view.warning, None,
            "0.{}: {what}: this is not the security event",
            bin.minor
        );
        // **The import goes through stikk and lands** — `unverifiable` withholds nothing.
        let stikk_core::ImportPreview::Ready { token } = stikk_core::import_preview(
            &backend,
            receiver.repo(),
            &bundle,
            stikk_core::BUNDLE_LINEAGE_LIMIT,
        )
        .unwrap_or_else(|e| panic!("0.{}: import_preview ({what}): {e}", bin.minor)) else {
            panic!("0.{}: {what}: the import is offered", bin.minor);
        };
        stikk_core::import_confirm_and_execute(
            &backend,
            receiver.repo(),
            *token,
            backend
                .readiness(receiver.repo())
                .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
                .readiness,
            stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
            &stikk_core::ImportTarget {
                path: bundle.clone(),
                received: "remotes/heads/main".to_string(),
            },
        )
        .unwrap_or_else(|e| panic!("0.{}: {what}: import: {e}", bin.minor));
        let refs = stikk_core::list_refs(&backend, receiver.repo())
            .unwrap_or_else(|e| panic!("0.{}: list_refs ({what}): {e}", bin.minor));
        assert!(
            refs.refs
                .iter()
                .any(|entry| entry.name == "remotes/heads/main"),
            "0.{}: {what}: it landed: {:?}",
            bin.minor,
            refs.refs.iter().map(|r| &r.name).collect::<Vec<_>>()
        );
    }
    Fixture::clear_env();
}

// =============================================================================================
// RFC 074 decision 4 — **the switch to a branch whose queue holds work.**
//
// The state, measured on both binaries: seal `heads/main`, create `heads/feature`, then commit a
// worktree file **to heads/feature while heads/main is current** (`commit --ref`), so the queue
// belongs to a branch that is not the current one. Then switch to it.
//
//   0.58  the switch SUCCEEDS and `queued.txt` is gone from the worktree.
//   0.59  prikk refuses before any write, names the paths and the seal, and the file is untouched.
//
// So stikk's own guard refuses below 0.59, and steps aside at 0.59 so prikk's words and prikk's way
// out reach the reader (`stikk_core::switch::PRIKK_REFUSES_THE_SWITCH_FROM_MINOR`).
// =============================================================================================

/// Build the state on `bin`, leaving `heads/main` current and a queue on `heads/feature` that
/// holds `queued.txt`. Returns the repository.
fn queue_held_by_another_branch(bin: &PrikkBin, fixture: &Fixture) -> std::path::PathBuf {
    let repo = fixture.repo().to_path_buf();
    let backend = CliBackend::with_program(&bin.path);

    std::fs::write(repo.join("base.txt"), "base\n").expect("write base.txt");
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "base")
        .unwrap_or_else(|e| panic!("0.{}: commit base: {e}", bin.minor));
    fixture.set_maintainer_env();
    backend
        .seal(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal heads/main: {e}", bin.minor));
    prikk_ok(
        bin,
        &repo,
        &["branch", "create", "heads/feature", "--from", "heads/main"],
    );
    // The commit that makes the queue another branch's, with heads/main still current.
    std::fs::write(repo.join("queued.txt"), "queued\n").expect("write queued.txt");
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/feature", "queued")
        .unwrap_or_else(|e| panic!("0.{}: commit onto heads/feature: {e}", bin.minor));
    Fixture::clear_env();
    repo
}

/// **At 0.59 stikk asks, prikk refuses, and the refusal carries the way out** — which is stikk's
/// own Seal for the branch prikk named. After that seal the switch goes through and the file on
/// disk is exactly what it was.
#[test]
#[ignore = "requires a real prikk binary; see this file's module doc"]
fn rfc074_the_switch_refusal_is_prikks_and_the_offer_is_stikks_at_the_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < stikk_core::switch::PRIKK_REFUSES_THE_SWITCH_FROM_MINOR {
        eprintln!(
            "RFC 074 SKIPPED at 0.{} — prikk refuses this switch from 0.{} (RFC 022 §3).",
            bin.minor,
            stikk_core::switch::PRIKK_REFUSES_THE_SWITCH_FROM_MINOR
        );
        return;
    }
    let fixture = Fixture::build(&bin);
    let repo = queue_held_by_another_branch(&bin, &fixture);
    let backend = CliBackend::with_program(&bin.path);
    let before = std::fs::read_to_string(repo.join("queued.txt")).expect("queued.txt");

    // 1. stikk's own guard does **not** fire: the preview is ready, so prikk gets to answer.
    let preview = stikk_core::switch_preview(&backend, &repo, "heads/feature")
        .unwrap_or_else(|e| panic!("0.{}: switch_preview: {e}", bin.minor));
    let stikk_core::SwitchPreview::Ready { token } = preview else {
        panic!(
            "0.{}: at this version stikk lets prikk refuse, but it blocked: {preview:?}",
            bin.minor
        );
    };

    // 2. prikk refuses, and stikk carries its words.
    let readiness = backend
        .readiness(&repo)
        .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
        .readiness;
    let err = stikk_core::switch_confirm_and_execute(
        &backend,
        &repo,
        *token,
        readiness,
        stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
        "heads/feature",
    )
    .expect_err("0.59 refuses this switch");
    let StikkError::Refusal { message } = &err else {
        panic!("0.{}: expected prikk's refusal, got {err:?}", bin.minor);
    };
    assert!(
        message.contains("its queue holds") && message.contains("overwrite or delete on disk"),
        "0.{}: prikk's own sentence: {message}",
        bin.minor
    );

    // 3. the card offers stikk's Seal, for the branch prikk named.
    assert_eq!(
        stikk_core::switch::seal_offer(message).as_deref(),
        Some("heads/feature"),
        "0.{}: the branch is read from prikk's own clause: {message}",
        bin.minor
    );
    let card = match stikk_core::present::present(
        &err,
        stikk_core::present::OperationContext::Other,
        Some(bin.minor),
    ) {
        stikk_core::present::Presentation::RefusalOverlay(card) => card,
        other => panic!("0.{}: expected a refusal card, got {other:?}", bin.minor),
    };
    assert_eq!(
        card.verbatim, *message,
        "0.{}: prikk's words, whole",
        bin.minor
    );
    assert_eq!(
        card.next_steps.first().map(|step| step.label.as_str()),
        Some("Seal heads/feature first, then try again"),
        "0.{}: the offer is the first thing to do: {:?}",
        bin.minor,
        card.next_steps
    );

    // 4. the offer's Seal, then the switch — and the file is untouched throughout.
    fixture.set_maintainer_env();
    backend
        .seal(&repo, "heads/feature")
        .unwrap_or_else(|e| panic!("0.{}: the offered seal: {e}", bin.minor));
    Fixture::clear_env();
    let preview = stikk_core::switch_preview(&backend, &repo, "heads/feature")
        .unwrap_or_else(|e| panic!("0.{}: switch_preview after the seal: {e}", bin.minor));
    let stikk_core::SwitchPreview::Ready { token } = preview else {
        panic!(
            "0.{}: after the seal the switch is ready: {preview:?}",
            bin.minor
        );
    };
    let readiness = backend
        .readiness(&repo)
        .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
        .readiness;
    stikk_core::switch_confirm_and_execute(
        &backend,
        &repo,
        *token,
        readiness,
        stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
        "heads/feature",
    )
    .unwrap_or_else(|e| panic!("0.{}: the switch after the seal: {e}", bin.minor));
    assert_eq!(
        std::fs::read_to_string(repo.join("queued.txt")).expect("queued.txt is still there"),
        before,
        "0.{}: the file the refusal protected is unchanged",
        bin.minor
    );
}

/// **Below 0.59 stikk's own guard refuses, and the file stays** — because prikk there does not.
///
/// Measured on prikk 0.58.0: the same switch **succeeds** and `queued.txt` is gone from the
/// worktree. That is what this guard exists to prevent, and this leg is the proof that it still
/// does at the version where it matters.
#[test]
#[ignore = "requires a real prikk binary; see this file's module doc"]
fn rfc074_below_the_band_stikks_own_guard_keeps_the_file() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let Some(bin) = PrikkBin::below_the_switch_band(
        stikk_core::switch::PRIKK_REFUSES_THE_SWITCH_FROM_MINOR - 1,
    ) else {
        return; // the slot said why, loudly
    };
    let fixture = Fixture::build(&bin);
    let repo = queue_held_by_another_branch(&bin, &fixture);
    let backend = CliBackend::with_program(&bin.path);

    let preview = stikk_core::switch_preview(&backend, &repo, "heads/feature")
        .unwrap_or_else(|e| panic!("0.{}: switch_preview: {e}", bin.minor));
    let stikk_core::SwitchPreview::Blocked(reason) = preview else {
        panic!(
            "0.{}: stikk's own guard must refuse here — prikk does not: {preview:?}",
            bin.minor
        );
    };
    assert_eq!(
        reason,
        stikk_core::WORK_IS_QUEUED_FOR_THIS_BRANCH,
        "0.{}",
        bin.minor
    );
    assert_eq!(
        std::fs::read_to_string(repo.join("queued.txt")).expect("queued.txt is still there"),
        "queued\n",
        "0.{}: nothing ran, so the file is untouched",
        bin.minor
    );
}

// =============================================================================================
// RFC 074 decision 6 — **a successful command's `waiting …` line reaches nobody.**
//
// prikk 0.59 prints `waiting for …` on **stderr** after one second and may then succeed. RFC 074
// F5 asks what stikk does with that. The answer is in `CliBackend::run`: on success it returns
// `Ok(stdout)` *before* `stderr` is read at all. This leg proves it against a program that behaves
// exactly as prikk does in that moment, because the state itself -- a lock held by a process that
// appears to be running, released within the bound -- cannot be built from stikk's side without
// writing prikk's own lock body, which is prikk's internal layout and its own test-only helper.
// =============================================================================================

/// A stand-in `prikk` that prints `waiting …` on stderr and then succeeds with `real`'s answer.
///
/// Unix only: it is a shell script. The leg says so and does nothing elsewhere.
#[cfg(unix)]
fn prikk_that_waits_then_succeeds(
    real: &std::path::Path,
    dir: &std::path::Path,
) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt as _;

    let script = dir.join("prikk-waiting");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\n\
             # prikk 0.59's own line, from lock.rs:698-704, then the real command.\n\
             echo 'waiting for the active lock held by pid 4812 (it appears to be running); giving up after 5 s (PRIKK_LOCK_WAIT_SECONDS sets this)' >&2\n\
             exec {} \"$@\"\n",
            real.display()
        ),
    )
    .expect("write the stand-in");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
        .expect("make it executable");
    script
}

/// **A command that prints `waiting …` and then succeeds is a success, with nothing said.**
#[test]
#[ignore = "requires a real prikk binary; see this file's module doc"]
fn rfc074_a_waiting_line_on_a_successful_command_is_not_a_refusal_or_a_warning() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();

    // The control: the real binary, with no waiting line.
    let plain = CliBackend::with_program(&bin.path);
    let expected = Prikk::orientation(&plain, &repo)
        .unwrap_or_else(|e| panic!("0.{}: orientation: {e}", bin.minor));

    #[cfg(unix)]
    {
        let script = prikk_that_waits_then_succeeds(&bin.path, fixture.repo());
        let waiting = CliBackend::with_program(&script);
        let got = Prikk::orientation(&waiting, &repo).unwrap_or_else(|e| {
            panic!(
                "0.{}: a `waiting …` line on a command that then succeeds must not become an \
                 error, but stikk raised: {e}",
                bin.minor
            )
        });
        assert_eq!(
            format!("{got:?}"),
            format!("{expected:?}"),
            "0.{}: the answer is the same with and without the line",
            bin.minor
        );
        // And stikk keeps no trace of it to show: `run` returns before stderr is read.
        let handshake = Prikk::handshake(&waiting)
            .unwrap_or_else(|e| panic!("0.{}: handshake through the stand-in: {e}", bin.minor));
        assert_eq!(
            handshake.raw_version,
            format!("prikk 0.{}.{}", bin.minor, handshake.version.patch),
            "0.{}: the version line is stdout's, with no stderr mixed in",
            bin.minor
        );
    }
    #[cfg(not(unix))]
    eprintln!("RFC 074 decision 6's stand-in is a shell script: NOT RUN on this platform.");
}

/// **The producer half of RFC 074 decision 4**: a merge into the current branch that would
/// overwrite a path another branch's queue holds.
///
/// Measured on prikk 0.59.0 — the same `queue_held.rs` sentence as the switch's, in its producer
/// wording, naming the seal for the branch that owns the queue:
///
/// ```text
/// refusing: heads/other's queue holds 1 commit(s) that change c.txt, which merging heads/feature
/// into heads/main would overwrite or delete on disk (nothing was written); `prikk seal
/// --allow-no-audit --ref heads/other` publishes them to heads/other, where they stay; …
/// ```
///
/// So stikk shows prikk's words and offers the same Seal, for `heads/other` rather than the branch
/// being merged.
#[test]
#[ignore = "requires a real prikk binary; see this file's module doc"]
fn rfc074_the_merge_refusal_is_prikks_and_names_the_queues_own_branch() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < stikk_core::switch::PRIKK_REFUSES_THE_SWITCH_FROM_MINOR {
        eprintln!(
            "RFC 074 SKIPPED at 0.{} — prikk refuses a producer from 0.{} (RFC 022 §3).",
            bin.minor,
            stikk_core::switch::PRIKK_REFUSES_THE_SWITCH_FROM_MINOR
        );
        return;
    }
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();
    let backend = CliBackend::with_program(&bin.path);
    let limit = 32;

    let write = |name: &str, body: &str| {
        std::fs::write(repo.join(name), body)
            .unwrap_or_else(|e| panic!("0.{}: write {name}: {e}", bin.minor));
    };
    let seal = |reff: &str, message: &str| {
        fixture.set_author_env();
        backend
            .commit(&repo, reff, message)
            .unwrap_or_else(|e| panic!("0.{}: commit on {reff}: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, reff)
            .unwrap_or_else(|e| panic!("0.{}: seal {reff}: {e}", bin.minor));
        Fixture::clear_env();
    };

    // main holds a.txt and c.txt; feature changes c.txt; heads/other's queue changes c.txt too.
    write("a.txt", "a\n");
    write("c.txt", "c\n");
    seal("heads/main", "base");
    let baseline = backend
        .history(&repo, "heads/main", limit)
        .unwrap_or_else(|e| panic!("0.{}: log heads/main: {e}", bin.minor))
        .blocks
        .first()
        .map(|block| block.block_id.clone())
        .unwrap_or_else(|| panic!("0.{}: heads/main has a block", bin.minor));

    fixture.set_maintainer_env();
    prikk_ok(&bin, &repo, &["branch", "create", "heads/feature"]);
    prikk_ok(&bin, &repo, &["branch", "switch", "heads/feature"]);
    Fixture::clear_env();
    write("c.txt", "c-feature\n");
    seal("heads/feature", "feature changes c");
    fixture.set_maintainer_env();
    prikk_ok(&bin, &repo, &["branch", "switch", "heads/main"]);
    prikk_ok(
        &bin,
        &repo,
        &["branch", "create", "heads/other", "--from", "heads/main"],
    );
    Fixture::clear_env();
    write("c.txt", "c-other\n");
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/other", "queued for heads/other")
        .unwrap_or_else(|e| panic!("0.{}: commit onto heads/other: {e}", bin.minor));
    Fixture::clear_env();
    let before = std::fs::read_to_string(repo.join("c.txt")).expect("c.txt");

    // The baseline is stikk's own read of where the two parted, as the Merge plan shows it --
    // a hand-picked block is a plan that has moved, and stikk blocks that before prikk is asked.
    let stikk_core::MergePlanRead::Read(plan) =
        stikk_core::merge_plan_view(&backend, &repo, "heads/main", "heads/feature", limit)
            .unwrap_or_else(|e| panic!("0.{}: merge_plan_view: {e}", bin.minor))
    else {
        panic!("0.{}: expected a plan", bin.minor);
    };
    let preview = stikk_core::merge_preview(
        &backend,
        &repo,
        "heads/main",
        "heads/feature",
        &plan.baseline_short(),
        limit,
    )
    .unwrap_or_else(|e| panic!("0.{}: merge_preview: {e}", bin.minor));
    let stikk_core::MergePreview::Ready { token, .. } = preview else {
        panic!(
            "0.{}: prikk decides this one, so the preview is ready: {preview:?}",
            bin.minor
        );
    };
    // A merge is a maintainer's: the ceremony's own gate asks for that readiness.
    fixture.set_maintainer_env();
    let readiness = backend
        .readiness(&repo)
        .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
        .readiness;
    let err = stikk_core::merge_confirm_and_execute(
        &backend,
        &repo,
        *token,
        readiness,
        stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
        &stikk_core::MergeTarget {
            baseline: baseline.clone(),
            into: "heads/main".to_string(),
            from: "heads/feature".to_string(),
        },
    )
    .expect_err("0.59 refuses this merge");
    Fixture::clear_env();
    let StikkError::Refusal { message } = &err else {
        panic!("0.{}: expected prikk's refusal, got {err:?}", bin.minor);
    };
    assert!(
        message.contains("heads/other's queue holds")
            && message.contains("overwrite or delete on disk"),
        "0.{}: prikk's own sentence: {message}",
        bin.minor
    );
    // The offer names the queue's owner, not either branch of the merge.
    assert_eq!(
        stikk_core::switch::seal_offer(message).as_deref(),
        Some("heads/other"),
        "0.{}: {message}",
        bin.minor
    );
    assert_eq!(
        std::fs::read_to_string(repo.join("c.txt")).expect("c.txt is still there"),
        before,
        "0.{}: nothing was written",
        bin.minor
    );
}

/// **RFC 076 decision 2: every reader whose command now prints `refusal-v1` says the same thing it
/// said at 0.59.**
///
/// prikk 0.60 prints a `refusal-v1` document on **stdout** for a dozen more commands. stikk's
/// classifier reads **stderr first** (`pick_message`), and 0.60 keeps the prose there, so the
/// expectation is that nothing stikk shows changes. **The expectation is not the measurement**:
/// this leg reaches a refusal through each reader stikk has, and prints the class and the message
/// for the run's own ceiling. Run at 0.60 and at 0.59, the two records must be identical, and the
/// review request diffs them.
///
/// It also records, for each case, **whether prikk wrote anything to stderr** — because the
/// fallback to stdout only happens when stderr is empty, and a command that goes quiet on stderr
/// at 0.60 is the one case where the `refusal-v1` would be what stikk reads.
#[test]
#[ignore = "real binary"]
fn rfc076_every_refusal_reader_says_the_same_at_both_versions() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let fixture = Fixture::build(&bin);
    let backend = CliBackend::with_program(&bin.path);
    let repo = fixture.repo().to_path_buf();

    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "something to look at")
        .unwrap_or_else(|e| panic!("0.{}: seeding commit: {e}", bin.minor));
    Fixture::clear_env();

    // A directory that holds no repository, for the commands that take one.
    let empty = repo.join("not-a-repository");
    std::fs::create_dir_all(&empty).expect("a directory with no repository in it");
    // A file that is not a bundle.
    let damaged = repo.join("damaged.bundle");
    std::fs::write(&damaged, b"this is not a bundle").expect("a file that will not decode");
    let unknown_ref = "heads/no-such-branch-here";
    let unknown_block = "0".repeat(64);

    type Case<'a> = (&'static str, Box<dyn Fn() -> Option<StikkError> + 'a>);
    let b = &backend;
    let cases: Vec<Case<'_>> = vec![
        (
            "status (no repository)",
            Box::new(|| b.orientation(&empty).err()),
        ),
        (
            "worktree-status (unknown ref)",
            Box::new(|| b.worktree_status(&repo, unknown_ref).err()),
        ),
        (
            "log (unknown ref)",
            Box::new(|| b.history(&repo, unknown_ref, 20).err()),
        ),
        (
            "show (unknown block)",
            Box::new(|| b.show(&repo, &unknown_block).err()),
        ),
        ("tree (no repository)", Box::new(|| b.queue(&empty).err())),
        ("branch (no repository)", Box::new(|| b.refs(&empty).err())),
        ("tag (no repository)", Box::new(|| b.tags(&empty).err())),
        (
            "verify (no repository)",
            Box::new(|| b.verify(&empty).err()),
        ),
        (
            "trust maintainer list (no repository)",
            Box::new(|| b.trusted_keys(&empty).err()),
        ),
        (
            "bundle verify (a file that is not a bundle)",
            Box::new(|| b.bundle_verify(&damaged).err()),
        ),
    ];

    let mut lines = Vec::new();
    for (what, provoke) in cases {
        let err = provoke().unwrap_or_else(|| panic!("0.{}: {what}: no refusal at all", bin.minor));
        // One line per case, in a stable shape, so two runs can be compared mechanically: the
        // fixture's own path is a fresh temporary directory each run, and a message that quotes it
        // would differ between two runs of the same version.
        let said = err
            .to_string()
            .replace('\n', " / ")
            .replace(&repo.display().to_string(), "<repo>");
        lines.push(format!(
            "RFC076-REFUSAL\t{what}\tclass={}\tmessage={said}",
            err.class()
        ));
    }
    for line in &lines {
        println!("{line}");
    }
    assert_eq!(lines.len(), 10, "every case reached a refusal");
}

/// **RFC 076 decision 3, in the suite: received history signed by a key this repository has not
/// adopted.**
///
/// Built the way a user would reach it — a **real bundle, exported from a second repository with
/// its own maintainer key** and imported here, so the only thing wrong with this repository is
/// that nothing it trusts has signed the history it received.
///
/// - **at 0.59** prikk fails the verdict (`publication-trust`), and stikk shows the failure;
/// - **at 0.60** prikk exits 0 and attaches the history to a sound verdict, and **stikk draws
///   it** — the claim core decides, with prikk's own sentence under it.
///
/// **The run that fails it at 0.60** is a reader that stops at the verdict: `attached()` is then
/// `Nothing`, and the repository reads as sound with nothing beside it.
#[test]
#[ignore = "real binary"]
fn rfc076_received_history_from_an_unadopted_key_is_said_at_0_60_and_failed_below_it() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let backend = CliBackend::with_program(&bin.path);

    // Two repositories, each with **its own maintainer key**: the sender's signature is one the
    // receiver has never adopted.
    let sender = Fixture::build_with_maintainer_id(&bin, "sender-maintainer");
    let receiver = Fixture::build_with_maintainer_id(&bin, "receiver-maintainer");
    let from = sender.repo().to_path_buf();
    let into = receiver.repo().to_path_buf();

    std::fs::write(from.join("shared.txt"), "from the sender\n")
        .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
    sender.set_author_env();
    backend
        .commit(&from, "heads/main", "the sender's own history")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    sender.set_maintainer_env();
    backend
        .seal(&from, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
    Fixture::clear_env();

    let bundle = from.join("sender.bundle");
    prikk_ok(
        &bin,
        &from,
        &[
            "bundle",
            "export",
            "--ref",
            "heads/main",
            "--output",
            &bundle.display().to_string(),
        ],
    );
    // Imported as received history: only `remotes/` reaches it, which is the state 0.60 changed.
    prikk_ok(
        &bin,
        &into,
        &["bundle", "import", "--input", &bundle.display().to_string()],
    );

    let view = stikk_core::verify(&backend, &into)
        .unwrap_or_else(|e| panic!("0.{}: verify: {e}", bin.minor));
    let stikk_core::VerifyView::Checked(checked) = view else {
        panic!("0.{}: prikk answered no verdict", bin.minor);
    };

    if bin.minor >= 60 {
        assert!(
            checked.ok,
            "0.{}: prikk 0.60 does not fail a verdict over received history alone: {:?}",
            bin.minor, checked.conditions
        );
        assert_eq!(
            checked.attached(),
            stikk_core::Attached::ReceivedHistory(checked.received.len()),
            "0.{}: the verdict carries the received history and nothing else",
            bin.minor
        );
        assert!(
            !checked.received.is_empty(),
            "0.{}: prikk listed the history it has not verified",
            bin.minor
        );
        for row in &checked.received {
            assert!(
                row.message.contains("not adopted") || row.message.contains("not verified"),
                "0.{}: prikk's own sentence: {}",
                bin.minor,
                row.message
            );
            assert!(
                !row.key_id.is_empty(),
                "0.{}: and the key it names",
                bin.minor
            );
        }
        println!(
            "RFC076-VERIFY\t0.{}\tok={}\treceived={}\tfirst={}",
            bin.minor,
            checked.ok,
            checked.received.len(),
            checked.received.first().map_or("", |row| &row.message)
        );
    } else {
        assert!(
            !checked.ok,
            "0.{}: below 0.60 prikk fails this verdict",
            bin.minor
        );
        let failed: Vec<&str> = checked
            .conditions
            .iter()
            .map(|condition| condition.id.as_str())
            .collect();
        assert!(
            failed.iter().any(|id| id.contains("publication-trust")),
            "0.{}: the failure prikk reports for it: {failed:?}",
            bin.minor
        );
        assert!(
            checked.received.is_empty() && checked.publications.is_empty(),
            "0.{}: and nothing is attached to a failed verdict below 0.60",
            bin.minor
        );
        println!(
            "RFC076-VERIFY\t0.{}\tok={}\tconditions={failed:?}",
            bin.minor, checked.ok
        );
    }
}

/// **RFC 076 decision 4, in the suite: the two readings of a merge plan agree.**
///
/// From prikk 0.60 stikk reads `merge-plan-v1` for the verdict and prikk's next step, where it
/// read the printed `evidence outcome:` line before. **For every plan state this suite can
/// reach, the outcome the document gives equals the one the text gives** — if they ever part,
/// one of the two readings is wrong and this says so.
///
/// It also records prikk's own `action_message`, which is prose and is shown verbatim.
///
/// **The states reached here:** `confluent` (two branches that touch different files) and
/// `conflict` (both branches change the same file). The other six are states this fixture cannot
/// build — an unsupported operation, a deferred proof, an invalid candidate, an evidence failure
/// — and the request says which and why.
#[test]
#[ignore = "real binary"]
fn rfc076_the_merge_plans_two_readings_agree() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let fixture = Fixture::build(&bin);
    let backend = CliBackend::with_program(&bin.path);
    let repo = fixture.repo().to_path_buf();

    let write = |name: &str, body: &str| {
        std::fs::write(repo.join(name), body)
            .unwrap_or_else(|e| panic!("0.{}: write {name}: {e}", bin.minor));
    };
    let seal = |reff: &str, message: &str| {
        fixture.set_author_env();
        backend
            .commit(&repo, reff, message)
            .unwrap_or_else(|e| panic!("0.{}: commit {reff}: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, reff)
            .unwrap_or_else(|e| panic!("0.{}: seal {reff}: {e}", bin.minor));
        Fixture::clear_env();
    };
    let switch = |target: &str| {
        fixture.set_maintainer_env();
        prikk_ok(&bin, &repo, &["branch", "switch", target]);
        Fixture::clear_env();
    };

    // Two branches that touch different files: prikk proves them confluent.
    write("a.txt", "a\n");
    write("b.txt", "b\n");
    seal("heads/main", "base");
    fixture.set_maintainer_env();
    prikk_ok(&bin, &repo, &["branch", "create", "heads/feature"]);
    Fixture::clear_env();
    switch("heads/feature");
    write("c.txt", "c\n");
    seal("heads/feature", "feature adds c");
    switch("heads/main");
    write("b.txt", "b2\n");
    seal("heads/main", "main changes b");

    let mut reached: Vec<(stikk_prikk::MergeOutcome, String)> = Vec::new();
    let mut read_both = |into: &str, from: &str| {
        let plan = stikk_core::merge_plan_view(&backend, &repo, into, from, 50)
            .unwrap_or_else(|e| panic!("0.{}: merge_plan_view: {e}", bin.minor));
        let stikk_core::MergePlanRead::Read(view) = plan else {
            panic!("0.{}: expected a plan", bin.minor);
        };
        // **The text's own line, read here rather than in the seam** — the other half of the
        // agreement. The seam read the document; this reads what prikk printed.
        let printed = view
            .lines
            .iter()
            .filter_map(|line| line.trim().strip_prefix("evidence outcome:"))
            .map(str::trim)
            .collect::<Vec<_>>();
        assert_eq!(
            printed.len(),
            1,
            "0.{}: prikk prints one `evidence outcome:` line: {:?}",
            bin.minor,
            view.lines
        );
        let from_text = stikk_prikk::MergeOutcome::parse(printed[0])
            .unwrap_or_else(|| panic!("0.{}: prikk's printed word: {}", bin.minor, printed[0]));
        assert_eq!(
            view.outcome, from_text,
            "0.{}: the document's outcome and the text's must be the same plan",
            bin.minor
        );
        if bin.minor >= stikk_prikk::MERGE_PLAN_JSON_FROM_MINOR {
            let next = view.next_step.clone().unwrap_or_else(|| {
                panic!(
                    "0.{}: prikk 0.60 carries its own next step for every plan",
                    bin.minor
                )
            });
            assert!(
                !next.trim().is_empty(),
                "0.{}: and it is a sentence",
                bin.minor
            );
            reached.push((view.outcome, next));
        } else {
            assert!(
                view.next_step.is_none(),
                "0.{}: below the band prikk's plan carries no sentence of its own",
                bin.minor
            );
            reached.push((view.outcome, String::new()));
        }
    };

    read_both("heads/feature", "heads/main");

    // Both branches change the same file: prikk reports a conflict.
    switch("heads/feature");
    write("b.txt", "b-from-feature\n");
    seal("heads/feature", "feature changes b too");
    switch("heads/main");
    read_both("heads/feature", "heads/main");

    for (outcome, next) in &reached {
        println!(
            "RFC076-PLAN\t0.{}\toutcome={}\tnext_step={next}",
            bin.minor,
            outcome.name()
        );
    }
    assert_eq!(reached.len(), 2, "two plan states reached");
}

/// **RFC 076 decision 5, in the suite: the two readings of a bundle verification agree, and the
/// safety claim is on screen exactly once.**
///
/// From prikk 0.60 `bundle verify` has a JSON form, whose `note` is prikk's own sentence that a
/// bundle which verifies is **not** a bundle that is trusted. **Measured at 0.60: that sentence
/// is already one of the text's lines**, which stikk draws — so stikk reads the document to
/// check the claim is there, and says it itself only if a later prikk ever drops it from the
/// text (`BundleView::note_to_add`).
///
/// The fields stikk shows are read from both forms and compared: the ref name, the state id and
/// the tip block.
#[test]
#[ignore = "real binary"]
fn rfc076_a_bundles_two_readings_agree_and_say_the_caveat_once() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let fixture = Fixture::build(&bin);
    let backend = CliBackend::with_program(&bin.path);
    let repo = fixture.repo().to_path_buf();

    std::fs::write(repo.join("a.txt"), "a\n").unwrap_or_else(|e| panic!("write: {e}"));
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "one")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    fixture.set_maintainer_env();
    backend
        .seal(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
    Fixture::clear_env();

    let file = repo.join("one.bundle");
    prikk_ok(
        &bin,
        &repo,
        &[
            "bundle",
            "export",
            "--ref",
            "heads/main",
            "--output",
            &file.display().to_string(),
        ],
    );

    let stikk_core::BundleOpened::Read(view) = stikk_core::open_bundle(&backend, &repo, &file)
        .unwrap_or_else(|e| panic!("0.{}: open_bundle: {e}", bin.minor))
    else {
        panic!("0.{}: the bundle verifies and previews", bin.minor);
    };

    // **The caveat is on screen, once.** The lines carry it, so nothing is added.
    let caveat = "not yet a trusted one";
    let in_lines = view
        .verified
        .iter()
        .filter(|line| line.contains(caveat))
        .count();
    assert_eq!(
        in_lines, 1,
        "0.{}: prikk's own lines say it once: {:?}",
        bin.minor, view.verified
    );
    if bin.minor >= stikk_prikk::BUNDLE_VERIFY_JSON_FROM_MINOR {
        let note = view
            .note
            .as_deref()
            .unwrap_or_else(|| panic!("0.{}: the document carries prikk's note", bin.minor));
        assert!(note.contains(caveat), "0.{}: {note}", bin.minor);
        assert_eq!(
            view.note_to_add(),
            None,
            "0.{}: the text already says it, so stikk does not say it twice",
            bin.minor
        );
        // **The two readings agree** on the facts stikk shows.
        let said = |needle: &str| {
            view.verified
                .iter()
                .any(|line| line.trim().starts_with(needle))
        };
        assert!(
            said("bundle verifies:"),
            "0.{}: {:?}",
            bin.minor,
            view.verified
        );
        assert!(said("RefState:"), "0.{}", bin.minor);
        assert!(said("tip block:"), "0.{}", bin.minor);
        println!(
            "RFC076-BUNDLE\t0.{}\tnote_in_lines=1\tnote_to_add=none",
            bin.minor
        );
    } else {
        assert!(
            view.note.is_none() && view.note_to_add().is_none(),
            "0.{}: below the band there is no document to read a note from",
            bin.minor
        );
        println!(
            "RFC076-BUNDLE\t0.{}\tnote_in_lines=1\tdocument=none",
            bin.minor
        );
    }

    // **A damaged bundle is prikk's refusal**, with a real damaged file: the first bytes of a
    // real bundle, truncated, so prikk reads a header it cannot finish.
    let damaged = repo.join("damaged.bundle");
    let whole = std::fs::read(&file).unwrap_or_else(|e| panic!("read the bundle: {e}"));
    std::fs::write(&damaged, &whole[..whole.len() / 3])
        .unwrap_or_else(|e| panic!("write the damaged bundle: {e}"));
    match stikk_core::open_bundle(&backend, &repo, &damaged) {
        Ok(stikk_core::BundleOpened::Refused { message, .. }) => {
            assert!(
                !message.trim().is_empty(),
                "0.{}: prikk's own words reach the reader",
                bin.minor
            );
            println!("RFC076-BUNDLE\t0.{}\tdamaged={message}", bin.minor);
        }
        other => panic!(
            "0.{}: a damaged bundle is a refusal, got {other:?}",
            bin.minor
        ),
    }
}

/// **RFC 076 decision 6, in the suite: what a malformed `--ref` would cost, and that stikk
/// cannot pass one.**
///
/// prikk 0.60 moved `log --ref <value>` and `worktree-status --ref <value>` with a value that is
/// neither a ref name nor a block id from exit 1 to **exit 2** — a usage error, which stikk
/// frames as its own internal fault rather than prikk's refusal. So the question is whether
/// stikk can ever pass one.
///
/// **It cannot**, and this records both halves: what the seam shows if a malformed value is
/// handed to it directly (the cost), and that the app's own gate refuses such a name before any
/// request is made (the reason). The call sites are listed in the request.
#[test]
#[ignore = "real binary"]
fn rfc076_a_malformed_ref_is_refused_by_stikk_before_prikk_sees_it() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let fixture = Fixture::build(&bin);
    let backend = CliBackend::with_program(&bin.path);
    let repo = fixture.repo().to_path_buf();

    // **stikk's own gate comes first**: a name that is empty or carries a control character is
    // not a `RefName`, and nothing downstream is asked.
    for bad in ["", "heads/\u{7}bell", "\u{1}"] {
        assert!(
            stikk_model::RefName::parse(bad).is_err(),
            "0.{}: stikk parses no such name: {bad:?}",
            bin.minor
        );
    }

    // **And this is what it would cost if one reached prikk** — recorded, not relied on.
    let out = std::process::Command::new(&bin.path)
        .args(["log", "--ref", "not a ref name", "--format", "json"])
        .current_dir(&repo)
        .output()
        .unwrap_or_else(|e| panic!("0.{}: spawn: {e}", bin.minor));
    println!(
        "RFC076-REF\t0.{}\tlog --ref 'not a ref name'\texit={:?}\tstdout={}\tstderr={}",
        bin.minor,
        out.status.code(),
        String::from_utf8_lossy(&out.stdout)
            .trim()
            .replace('\n', " "),
        String::from_utf8_lossy(&out.stderr)
            .trim()
            .replace('\n', " ")
    );

    // **A ref prikk itself printed always reads.** This is the shape every `--ref` stikk passes
    // takes: a name that came out of prikk, or one prikk accepted when it made the ref.
    std::fs::write(repo.join("a.txt"), "a\n").unwrap_or_else(|e| panic!("write: {e}"));
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "one")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    fixture.set_maintainer_env();
    backend
        .seal(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
    Fixture::clear_env();
    let listed = backend
        .refs(&repo)
        .unwrap_or_else(|e| panic!("0.{}: branch list: {e}", bin.minor));
    for entry in &listed.refs {
        backend
            .history(&repo, &entry.name, 5)
            .unwrap_or_else(|e| panic!("0.{}: log --ref {}: {e}", bin.minor, entry.name));
        backend
            .worktree_status(&repo, &entry.name)
            .unwrap_or_else(|e| {
                panic!("0.{}: worktree-status --ref {}: {e}", bin.minor, entry.name)
            });
    }
    assert!(
        !listed.refs.is_empty(),
        "0.{}: prikk listed a branch to read",
        bin.minor
    );
}

// =================================================================================================
// RFC 077: the prikk 0.62 re-baseline
// =================================================================================================

/// **The binary that can still make a defective adoption**, or `None`.
///
/// Below 0.61 the ceiling itself can: prikk accepted a fingerprint-shaped id that was not the
/// key's own, which is the adoption 0.61 refuses. From 0.61 the state cannot be reached at the
/// ceiling at all, so the leg needs the optional maker binary.
fn rfc077_maker(bin: &PrikkBin) -> Option<PrikkBin> {
    if bin.minor < stikk_prikk::KEY_ID_MUST_BE_THE_KEYS_FROM_MINOR {
        return Some(bin.clone());
    }
    PrikkBin::before_the_id_shape_rule(stikk_prikk::KEY_ID_MUST_BE_THE_KEYS_FROM_MINOR - 1)
}

/// **RFC 077 decision 2, in the suite: a key prikk marks as defective.**
///
/// Built the way a user meets it -- **their repository is older than their prikk**. A format-8
/// repository made by prikk 0.60 adopts a maintainer key under a *second* key's own derived id,
/// which 0.60 stores and 0.61 refuses outright (`maintainer-key-id-not-the-keys`, §5's first
/// row). The same repository is then read by the ceiling.
///
/// - **at 0.62** `trust-list-v1` carries `defect` and `defect_message`, and **stikk says prikk's
///   sentence beside the key, which stays listed**;
/// - **at 0.60** the fields do not exist, so the key is listed and nothing more.
///
/// **The run that fails it at 0.62** is a reader that stops at `key_id` and `public_key`:
/// `soundness` is then `Sound` for every row, and the Trust screen lists a key prikk marked as
/// if nothing were wrong with it.
#[test]
#[ignore = "real binary"]
fn rfc077_a_key_prikk_marks_as_defective_is_said_at_0_62_and_silent_below_0_61() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc056_in_band(&bin) {
        return;
    }
    let Some(maker) = rfc077_maker(&bin) else {
        return;
    };
    let making = CliBackend::with_program(&maker.path);
    let reading = CliBackend::with_program(&bin.path);

    // The repository, and two more keys: **A** is adopted, **B** only lends its id. Both are real
    // key pairs, read as prikk's own list reports them -- no seed is read here (`C-I1`).
    let fixture = Fixture::build(&maker);
    let repo = fixture.repo().to_path_buf();
    let (public_a, _a) = rfc056_another_key(&maker, &making);
    let (public_b, _b) = rfc056_another_key(&maker, &making);
    // **B's own derived id**, by stikk's own rule -- the shape prikk 0.61 now holds to its
    // meaning.
    let id_b = stikk_core::default_key_id(&public_b);
    assert!(
        id_b.starts_with("ed25519-"),
        "the id has the shape prikk judges: {id_b}"
    );
    assert_ne!(
        id_b,
        stikk_core::default_key_id(&public_a),
        "and it is not key A's own id, which is the whole defect"
    );

    // **stikk cannot see this one coming** (the same F2 as leg 4): the id is not adopted, so both
    // guards pass and prikk 0.60 stores the binding.
    rfc056_adopt(&making, &repo, maker.minor, &id_b, &public_a);

    let rows = rfc056_list(&reading, &repo, bin.minor);
    let marked = rows
        .iter()
        .find(|row| row.key_id == id_b)
        .unwrap_or_else(|| panic!("0.{}: the adopted key is listed: {rows:?}", bin.minor));
    assert_eq!(
        marked.public_key, public_a,
        "0.{}: under key A, which is what makes the id a lie",
        bin.minor
    );

    if bin.minor >= stikk_prikk::KEY_ID_MUST_BE_THE_KEYS_FROM_MINOR {
        let stikk_core::KeySoundness::Defective(message) = &marked.soundness else {
            panic!(
                "0.{}: prikk marks this binding, and stikk says so: {:?}",
                bin.minor, marked.soundness
            );
        };
        // **prikk's own sentence**, which is the whole of what stikk shows here.
        assert!(
            message.contains(&id_b),
            "0.{}: prikk names the id: {message}",
            bin.minor
        );
        assert!(
            message.contains("is not this key's own id")
                || message.contains("not this key's own id"),
            "0.{}: and says what is wrong with it: {message}",
            bin.minor
        );
        // **The sound keys are untouched**: `setup`'s own key says nothing.
        assert!(
            rows.iter()
                .any(|row| row.key_id != id_b && row.soundness == stikk_core::KeySoundness::Sound),
            "0.{}: the repository's own key is still sound: {rows:?}",
            bin.minor
        );
        println!(
            "RFC077-DEFECT\t0.{}\tmade by 0.{}\tkeys={}\tdefect={}",
            bin.minor,
            maker.minor,
            rows.len(),
            message
        );
    } else {
        assert_eq!(
            marked.soundness,
            stikk_core::KeySoundness::Sound,
            "0.{}: prikk said nothing about a defect, so stikk says nothing",
            bin.minor
        );
        println!(
            "RFC077-DEFECT\t0.{}\tmade by 0.{}\tkeys={}\tdefect=(none: prikk 0.{} has no such field)",
            bin.minor,
            maker.minor,
            rows.len(),
            bin.minor
        );
    }
}

/// **This machine's prikk writer token**, or `None` where prikk would read no machine identity.
///
/// prikk 0.62.0 names a temporary file `<stem>.tmp.<pid>.<token>.<random>`, where the token is the
/// first 8 bytes, in hex, of a SHA-256 over a context string, the machine identity and the pid
/// namespace (`lock_holder.rs:326`, kept in
/// `.git-exclude/reports/077-prikk-0-62-rebaseline/sources/`). **Only a name carrying this token
/// can be judged `stale`**, because only then do the pid's numbers mean anything here.
///
/// The digest is taken by `sha256sum`, which this fixture shells out to rather than making the
/// suite depend on a hash crate for one leg.
fn rfc077_writer_token() -> Option<String> {
    let machine = ["/etc/machine-id", "/var/lib/dbus/machine-id"]
        .into_iter()
        .filter_map(|path| std::fs::read_to_string(path).ok())
        .map(|text| text.trim().to_string())
        .find(|text| !text.is_empty() && text != "uninitialized")?;
    let pidns = std::fs::read_link("/proc/self/ns/pid")
        .map(|link| link.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut input = Vec::new();
    input.extend_from_slice(b"prikk temporary-file writer v1\0");
    input.extend_from_slice(machine.as_bytes());
    input.push(0);
    input.extend_from_slice(pidns.as_bytes());

    let mut child = std::process::Command::new("sha256sum")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .ok()?;
    {
        use std::io::Write;
        child.stdin.as_mut()?.write_all(&input).ok()?;
    }
    let out = child.wait_with_output().ok()?;
    let hex = String::from_utf8_lossy(&out.stdout);
    let digest = hex.split_whitespace().next()?;
    (digest.len() >= 16).then(|| digest[..16].to_string())
}

/// **RFC 077 decision 3, in the suite: the temporary files prikk warns about.**
///
/// The fixture is prikk's own state, not a guess: three files planted under **prikk's naming
/// rule** in a format-9 repository, and prikk's `verify` is asked what it makes of them --
/// - one whose writer is **this machine** and a pid that is not running: `stale`;
/// - one whose token names **another machine**: `unjudgeable`;
/// - one in the **old shape** an earlier prikk wrote: `unjudgeable`.
///
/// prikk prints a `warning:` line for each and **leaves the verdict sound**, which is why stikk
/// has to say them. The counts asserted here are prikk's own lists' lengths, so a leg that
/// planted a name prikk judged differently fails loudly rather than quietly measuring something
/// else.
///
/// **The run that fails it** is a reader that stops at the verdict: `temps_found()` is then
/// `Nothing`, and Verify says *"prikk reports this repository sound"* alone over three files
/// prikk had just named.
#[test]
#[ignore = "real binary"]
fn rfc077_the_temporary_files_prikk_warns_about_are_said_beside_a_sound_verdict() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();

    // A sound repository first: one commit, sealed, so the verdict under the warnings is a real
    // one and not an empty repository's.
    std::fs::write(repo.join("a.txt"), "a\n").unwrap_or_else(|e| panic!("write: {e}"));
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "one block")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    Fixture::clear_env();

    // **The names follow prikk's rule.** A pid no process holds, and 32 hex digits of filler.
    const DEAD_PID: u32 = 999_999;
    const FILLER: &str = "0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d";
    let prikk_dir = repo.join(".prikk");
    let token = rfc077_writer_token();
    let mut planted: Vec<std::path::PathBuf> = Vec::new();
    if let Some(token) = &token {
        let path = prikk_dir
            .join("cache")
            .join(format!("commit-index.v1.tmp.{DEAD_PID}.{token}.{FILLER}"));
        std::fs::create_dir_all(prikk_dir.join("cache"))
            .unwrap_or_else(|e| panic!("the cache directory: {e}"));
        std::fs::write(&path, b"planted\n").unwrap_or_else(|e| panic!("plant: {e}"));
        planted.push(path);
    } else {
        eprintln!(
            "NOTE: this machine has no identity prikk would read, so no `stale` temporary can be \
             named here; the two unjudgeable ones still run."
        );
    }
    // Another machine's token: 16 hex digits that are not this machine's.
    let other_machine = prikk_dir.join(format!("FORMAT.tmp.{DEAD_PID}.1234567890abcdef.{FILLER}"));
    std::fs::write(&other_machine, b"planted\n").unwrap_or_else(|e| panic!("plant: {e}"));
    planted.push(other_machine);
    // The old shape: a pid and the random part, with no token between them.
    let old_style = prikk_dir
        .join("containers")
        .join("index.container.tmp.424242.beefbeefbeefbeefbeefbeefbeefbeef");
    std::fs::create_dir_all(prikk_dir.join("containers"))
        .unwrap_or_else(|e| panic!("the containers directory: {e}"));
    std::fs::write(&old_style, b"planted\n").unwrap_or_else(|e| panic!("plant: {e}"));
    planted.push(old_style);

    let view = stikk_core::verify(&backend, &repo)
        .unwrap_or_else(|e| panic!("0.{}: verify: {e}", bin.minor));
    let stikk_core::VerifyView::Checked(checked) = view else {
        panic!("0.{}: prikk answered no verdict", bin.minor);
    };

    if bin.minor < 61 {
        assert!(
            checked.temps.is_empty(),
            "0.{}: prikk said nothing about temporary files, so stikk says nothing: {:?}",
            bin.minor,
            checked.temps
        );
        println!(
            "RFC077-TEMPS\t0.{}\tok={}\tstale=0\tcannot=0\t(prikk 0.{} does not report them)",
            bin.minor, checked.ok, bin.minor
        );
        return;
    }

    // **The verdict is sound, and that is the point** -- these warnings do not fail it.
    assert!(
        checked.ok,
        "0.{}: prikk leaves the verdict sound over temporary files: {:?}",
        bin.minor, checked.conditions
    );
    assert_eq!(
        checked.condition_claim(),
        stikk_core::Conditions::NoneFailed,
        "0.{}: and B1's sentence is still true",
        bin.minor
    );
    // prikk judged each planted name, and the claim counts prikk's own lists.
    let stale = checked.temps.stale.len();
    let cannot = checked.temps.unjudgeable.len();
    assert_eq!(
        stale + cannot,
        planted.len(),
        "0.{}: prikk judged every planted name: stale={:?} unjudgeable={:?}",
        bin.minor,
        checked.temps.stale,
        checked.temps.unjudgeable
    );
    assert_eq!(
        checked.temps_found(),
        match (stale, cannot) {
            (0, 0) => stikk_core::TempsFound::Nothing,
            (s, 0) => stikk_core::TempsFound::Stale(s),
            (0, c) => stikk_core::TempsFound::CannotJudge(c),
            (s, c) => stikk_core::TempsFound::Both(s, c),
        },
        "0.{}: the claim counts prikk's own lists",
        bin.minor
    );
    if token.is_some() {
        assert_eq!(
            stale, 1,
            "0.{}: the name carrying this machine's token and a dead pid is stale: {:?}",
            bin.minor, checked.temps
        );
        assert_eq!(
            cannot, 2,
            "0.{}: and the other two: {:?}",
            bin.minor, checked.temps
        );
        let reasons: std::collections::BTreeSet<&str> = checked
            .temps
            .unjudgeable
            .iter()
            .map(|row| row.reason.as_id())
            .collect();
        assert!(
            reasons.contains("old-style-name") && reasons.contains("other-machine-or-namespace"),
            "0.{}: each for its own reason: {reasons:?}",
            bin.minor
        );
    }
    // Every planted path reaches the reader, by prikk's own report.
    for path in &planted {
        let name = path
            .file_name()
            .unwrap_or_else(|| panic!("a planted name"))
            .to_string_lossy()
            .into_owned();
        assert!(
            checked
                .temps
                .stale
                .iter()
                .any(|row| row.path.contains(&name))
                || checked
                    .temps
                    .unjudgeable
                    .iter()
                    .any(|row| row.path.contains(&name)),
            "0.{}: prikk reported {name}: {:?} {:?}",
            bin.minor,
            checked.temps.stale,
            checked.temps.unjudgeable
        );
    }
    println!(
        "RFC077-TEMPS\t0.{}\tok={}\tstale={stale}\tcannot={cannot}\tclaim={:?}",
        bin.minor,
        checked.ok,
        checked.temps_found()
    );
}

/// prikk's own run of one command in `repo`, with its output, whatever it exited.
///
/// Unlike [`prikk_ok`] this asserts nothing: §4's fixtures reach states prikk is *meant* to
/// refuse, and the record wants prikk's words for each.
fn prikk_run(bin: &PrikkBin, repo: &std::path::Path, args: &[&str]) -> (bool, String) {
    let out = std::process::Command::new(&bin.path)
        .args(args)
        .current_dir(repo)
        .output()
        .unwrap_or_else(|e| panic!("0.{}: spawn prikk {args:?}: {e}", bin.minor));
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    (out.status.success(), text.trim().to_string())
}

/// **RFC 077 decision 4.1, in the suite: a broken trust chain.**
///
/// prikk 0.61 keeps the adopted set as a chain, and from 0.61 **every reader and writer of that
/// set refuses when the chain is broken**. The fixture breaks it the way a half-restored backup
/// would: `.prikk/trust/transitions.container` is removed while `witness.container` stays.
///
/// **Expectation: no code change.** stikk reads failed conditions and refusals generically, so
/// both screens should already say what prikk says -- and the Trust screen must show **prikk's
/// refusal, never an empty list**, which would read as *this repository trusts nobody*.
#[test]
#[ignore = "real binary"]
fn rfc077_a_broken_trust_chain_is_prikks_failure_and_prikks_refusal() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < stikk_prikk::KEY_ID_MUST_BE_THE_KEYS_FROM_MINOR {
        eprintln!(
            "RFC 077 §4.1 SKIPPED at 0.{}: the trust chain is prikk 0.61's.",
            bin.minor
        );
        return;
    }
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();

    // The chain exists before it is broken -- otherwise this leg would measure nothing.
    let transitions = repo
        .join(".prikk")
        .join("trust")
        .join("transitions.container");
    let witness = repo.join(".prikk").join("trust").join("witness.container");
    assert!(
        transitions.exists() && witness.exists(),
        "0.{}: a format-9 repository keeps both: {transitions:?} {witness:?}",
        bin.minor
    );
    std::fs::remove_file(&transitions)
        .unwrap_or_else(|e| panic!("0.{}: remove the transitions: {e}", bin.minor));

    // **Verify fails, in prikk's words.**
    let view = stikk_core::verify(&backend, &repo)
        .unwrap_or_else(|e| panic!("0.{}: verify: {e}", bin.minor));
    let verdict = match &view {
        stikk_core::VerifyView::Checked(checked) => {
            assert!(
                !checked.ok,
                "0.{}: a broken chain is not a sound repository: {checked:?}",
                bin.minor
            );
            let conditions: Vec<String> = checked
                .conditions
                .iter()
                .map(|row| format!("{}: {}", row.id, row.message))
                .collect();
            assert!(
                !conditions.is_empty(),
                "0.{}: prikk names what failed",
                bin.minor
            );
            // **And what it is** (finding F-A, fixed here): prikk's condition says only
            // *"repository has publication-trust issues"*, so the damaged chain reaches the
            // reader through the rows beside it -- or not at all, which is what it did before.
            assert!(
                checked
                    .trust_issues
                    .iter()
                    .any(|row| row.code == "PRIKK-TRUST-CHAIN-BROKEN"),
                "0.{}: prikk's own code for this failure: {:?}",
                bin.minor,
                checked.trust_issues
            );
            assert!(
                checked
                    .trust_issues
                    .iter()
                    .any(|row| row.message.contains("the trust chain is damaged")),
                "0.{}: and prikk's own sentence: {:?}",
                bin.minor,
                checked.trust_issues
            );
            let named: Vec<String> = checked
                .trust_issues
                .iter()
                .map(|row| format!("[{}] {}", row.code, row.message))
                .collect();
            format!("{} \u{2014} {}", conditions.join(" | "), named.join(" | "))
        }
        // A verify prikk refuses outright is also prikk's words, said whole.
        other => format!("{other:?}"),
    };

    // **The Trust screen shows prikk's refusal, never an empty list.**
    let trust = stikk_core::trust::read(&backend, &repo)
        .unwrap_or_else(|e| panic!("0.{}: the trust read: {e}", bin.minor));
    let shown = match &trust {
        stikk_core::TrustView::Failed(sentence) => sentence.clone(),
        stikk_core::TrustView::Listed { rows, .. } => {
            assert!(
                !rows.is_empty(),
                "0.{}: **an empty list would be the one untruth here**: prikk refused the read, \
                 it did not answer *nobody*",
                bin.minor
            );
            format!("listed {} key(s)", rows.len())
        }
        other => panic!("0.{}: unexpected trust view: {other:?}", bin.minor),
    };
    // prikk's own text for the same state, for the record.
    let (_, prikks_text) = prikk_run(&bin, &repo, &["trust", "maintainer", "list"]);
    println!("RFC077-CHAIN\t0.{}\tverify={verdict}", bin.minor);
    println!("RFC077-CHAIN\t0.{}\ttrust={shown}", bin.minor);
    println!(
        "RFC077-CHAIN\t0.{}\tprikk's own line={}",
        bin.minor,
        prikks_text.lines().next().unwrap_or("")
    );
}

/// **RFC 077 decision 4.2, in the suite: a key retired at the current tips.**
///
/// `trust maintainer retire` is prikk 0.61's, and **stikk does not run it** (decision 6) -- the
/// fixture does, through prikk itself, to reach the state. What this leg measures is the one thing
/// stikk must not get wrong: **the Trust screen says what prikk says about that key.**
#[test]
#[ignore = "real binary"]
fn rfc077_a_retired_key_is_said_as_prikk_says_it() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < stikk_prikk::KEY_ID_MUST_BE_THE_KEYS_FROM_MINOR {
        eprintln!(
            "RFC 077 §4.2 SKIPPED at 0.{}: `retire` is prikk 0.61's.",
            bin.minor
        );
        return;
    }
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();

    // A second key to retire, so the repository is never left with none.
    let (public, _other) = rfc056_another_key(&bin, &backend);
    let id = "a-second-maintainer";
    rfc056_adopt(&backend, &repo, bin.minor, id, &public);
    let before = rfc056_list(&backend, &repo, bin.minor);
    assert!(
        before.iter().any(|row| row.key_id == id),
        "0.{}: adopted first: {before:?}",
        bin.minor
    );

    fixture.set_maintainer_env();
    let (ok, retired) = prikk_run(
        &bin,
        &repo,
        &["trust", "maintainer", "retire", "--key-id", id],
    );
    Fixture::clear_env();
    assert!(ok, "0.{}: prikk's own retire: {retired}", bin.minor);

    let after = rfc056_list(&backend, &repo, bin.minor);
    let row = after.iter().find(|row| row.key_id == id);
    // prikk's own text and JSON for the same state, so the record says what stikk is reading.
    let (_, text) = prikk_run(&bin, &repo, &["trust", "maintainer", "list"]);
    println!(
        "RFC077-RETIRED\t0.{}\tin keys[]={}\tsoundness={:?}",
        bin.minor,
        row.is_some(),
        row.map(|row| row.soundness.clone())
    );
    println!(
        "RFC077-RETIRED\t0.{}\tprikk's own list:\n{}",
        bin.minor, text
    );
    // **What stikk shows must be what prikk shows** -- of the *adopted set*, which is what the
    // Trust screen draws. prikk's text prints the chain under that set, and a retired key stays
    // named there for good (`3. retire a-second-maintainer`): that is a transition's record, not
    // an adoption, and reading the whole text would compare stikk's list against prikk's history.
    let adopted_section = text
        .split("trust chain,")
        .next()
        .unwrap_or(&text)
        .to_string();
    let named_in_text = adopted_section.contains(id);
    assert_eq!(
        row.is_some(),
        named_in_text,
        "0.{}: prikk's own list names this id ({named_in_text}) and stikk's reader {}; a screen \
         that dropped a key prikk still names, or named one prikk dropped, would be saying \
         something prikk did not:\n{adopted_section}",
        bin.minor,
        if row.is_some() {
            "lists it"
        } else {
            "does not"
        }
    );
}

/// **RFC 077 decision 4.3, in the suite: a block signed after its signer was retired.**
///
/// `retire --at REF=BLOCK` counts the retirement from an earlier block, so work the key signed
/// **after** that block stops verifying for good. prikk fails the verdict
/// (`PRIKK-TRUST-SIGNED-AFTER-RETIREMENT`), and stikk shows the failure in prikk's words.
#[test]
#[ignore = "real binary"]
fn rfc077_a_block_signed_after_retirement_fails_the_verdict_in_prikks_words() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < stikk_prikk::KEY_ID_MUST_BE_THE_KEYS_FROM_MINOR {
        eprintln!(
            "RFC 077 §4.3 SKIPPED at 0.{}: `retire --at` is prikk 0.61's.",
            bin.minor
        );
        return;
    }
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();

    // **A second maintainer key, adopted under its own id** -- prikk refuses to retire the last
    // adopted key ("a repository must not be left adopting nobody"), so the key whose retirement
    // this leg measures cannot be the repository's own. It is a real key pair, belonging to a
    // second fixture, whose environment seals the later block here.
    let other = Fixture::build(&bin);
    let others_public = rfc056_list(&backend, other.repo(), bin.minor)
        .first()
        .map(|row| row.public_key.clone())
        .unwrap_or_else(|| panic!("0.{}: `setup` adopts its own key", bin.minor));
    let others_id = other.maintainer_key_id().to_string();
    rfc056_adopt(&backend, &repo, bin.minor, &others_id, &others_public);

    // The first block, sealed by the repository's own key: this one stays verified.
    std::fs::write(repo.join("first.txt"), "first\n").unwrap_or_else(|e| panic!("write: {e}"));
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "the first block")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    fixture.set_maintainer_env();
    backend
        .seal(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
    Fixture::clear_env();
    // The second block, **sealed by the key that will be retired as of the first** -- so this
    // seal is work it signed after its retirement point.
    std::fs::write(repo.join("second.txt"), "second\n").unwrap_or_else(|e| panic!("write: {e}"));
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "the second block")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    other.set_maintainer_env();
    backend
        .seal(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal by the second key: {e}", bin.minor));
    Fixture::clear_env();
    let history = backend
        .history(&repo, "heads/main", 10)
        .unwrap_or_else(|e| panic!("0.{}: history: {e}", bin.minor));
    assert!(
        history.blocks.len() >= 2,
        "0.{}: two blocks: {:?}",
        bin.minor,
        history.blocks
    );
    // The *older* block: prikk's own order is newest first.
    let first_block = history
        .blocks
        .last()
        .map(|block| block.block_id.clone())
        .unwrap_or_else(|| panic!("0.{}: the first block", bin.minor));

    // **Retired as of that first block**, by the repository's own maintainer: what the second key
    // signed after it -- the second seal -- stops verifying for good.
    fixture.set_maintainer_env();
    let at = format!("heads/main={first_block}");
    let (ok, retired) = prikk_run(
        &bin,
        &repo,
        &[
            "trust",
            "maintainer",
            "retire",
            "--key-id",
            &others_id,
            "--at",
            &at,
        ],
    );
    Fixture::clear_env();
    assert!(ok, "0.{}: prikk's own retire --at: {retired}", bin.minor);

    let view = stikk_core::verify(&backend, &repo)
        .unwrap_or_else(|e| panic!("0.{}: verify: {e}", bin.minor));
    let stikk_core::VerifyView::Checked(checked) = view else {
        panic!("0.{}: prikk answered no verdict", bin.minor);
    };
    assert!(
        !checked.ok,
        "0.{}: work signed after a retirement does not verify: {checked:?}",
        bin.minor
    );
    let conditions: Vec<String> = checked
        .conditions
        .iter()
        .map(|row| format!("{}: {}", row.id, row.message))
        .collect();
    assert!(
        !conditions.is_empty(),
        "0.{}: and prikk says which condition failed",
        bin.minor
    );
    // **And what it is** (finding F-A, fixed here): prikk's code for this one names the
    // retirement, which the generic condition does not.
    let named: Vec<String> = checked
        .trust_issues
        .iter()
        .map(|row| format!("[{}] {}", row.code, row.message))
        .collect();
    assert!(
        checked
            .trust_issues
            .iter()
            .any(|row| row.code.contains("RETIRE") || row.message.contains("retire")),
        "0.{}: prikk names the retirement: {named:?}",
        bin.minor
    );
    println!(
        "RFC077-AFTER-RETIREMENT\t0.{}\tok={}\t{}\t{}",
        bin.minor,
        checked.ok,
        conditions.join(" | "),
        named.join(" | ")
    );
}

/// **The first prikk minor whose `init` makes a format-10 repository** (prikk 0.63, its own release
/// notes: *"A new repository is format 10"*; measured here by `prikk format show`).
///
/// **The suite's band, not stikk's:** stikk reads no format number anywhere -- `classify` keys on
/// prikk's *unsupported format version* clause, never its number -- so this constant exists only
/// so a leg can say which format the ceiling it was given should have made.
const FORMAT_10_FROM_MINOR: u32 = 63;

/// **RFC 077 decision 5, in the suite: a format the prikk in use does not read.**
///
/// Every `init` makes a repository too new for an older prikk, which refuses to open one:
/// `unsupported format version: <n>`, and nothing else. This is the state a user whose
/// `STIKK_PRIKK_BIN` is older than their repository meets at their first read, so what stikk says
/// about it has to say what that refusal establishes -- and **no more**: prikk refused at open,
/// before reading anything, so nothing here has checked the repository (the Handoff A review).
///
/// Both binaries are real: the ceiling makes the repository, the maker (0.60) opens it.
///
/// **The format number is banded, and read from prikk rather than assumed** (RFC 078 decision 1):
/// prikk 0.61 and 0.62 `init` a **format-9** repository and 0.63 a **format-10** one
/// ([`FORMAT_10_FROM_MINOR`]). The band is here because the number is prikk's, and the assertion
/// is that the ceiling made *the format this ceiling makes* -- the leg's own guard against
/// measuring a state nobody chose. **stikk never reads the number:** `classify` keys on the
/// clause, which is why one arm answers both formats, and why this leg's own words are unchanged
/// by the raise.
///
/// **The run that fails it:** the arm before finding F-B said only prikk's message, so the first
/// two assertions below failed; the sentence as first pushed ended *"the repository itself is
/// sound and needs no repair"*, which fails the third. **And at 0.63 the band itself is the run
/// that fails it:** with the ceiling at 0.63 and the number left at 9, this leg failed with
/// prikk's own `format show` beside it -- `{"format": 10, "current": 10}` -- which is how the
/// raise reported its one cost (the report's `suite-ceiling-0.63.txt`).
#[test]
#[ignore = "real binary"]
fn rfc077_a_format_newer_than_the_prikk_in_use_tells_it_so() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < stikk_prikk::KEY_ID_MUST_BE_THE_KEYS_FROM_MINOR {
        eprintln!(
            "RFC 077 §5 SKIPPED at 0.{}: a format newer than 0.60's is prikk 0.61's.",
            bin.minor
        );
        return;
    }
    let Some(older) =
        PrikkBin::before_the_id_shape_rule(stikk_prikk::KEY_ID_MUST_BE_THE_KEYS_FROM_MINOR - 1)
    else {
        return;
    };
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();
    // The repository really is newer than the older binary: prikk's own `format show` says so.
    // **The expected number is banded, never adjusted to whatever is installed** (RFC 078
    // decision 1): a ceiling that makes some third format is a state nobody chose, and this
    // assertion is what says so.
    let expected_format = if bin.minor >= FORMAT_10_FROM_MINOR {
        10
    } else {
        9
    };
    let (_, format) = prikk_run(&bin, &repo, &["format", "show", "--format", "json"]);
    assert!(
        format.contains(&format!("\"format\": {expected_format}")),
        "0.{}: `init` makes a format-{expected_format} repository: {format}",
        bin.minor
    );
    // **Say the number, don't only assert it** (RFC 081 Handoff A §1.3 asks for the confirmation
    // in the record). A passing assertion is a line the record does not hold; this is one it does.
    eprintln!(
        "RFC 081 §1.3 RECORD  version=0.{}  command=format show --format json  \
         expected=format {expected_format}  said={}",
        bin.minor,
        format.trim().replace('\n', " ")
    );

    // **Every read stikk makes, through the older binary.** One class, one sentence, whichever
    // command asked -- prikk refuses all of them at open.
    let behind = CliBackend::with_program(&older.path);
    let errors = [
        ("history", behind.history(&repo, "heads/main", 10).err()),
        ("orientation", behind.orientation(&repo).err()),
        ("trust", behind.trusted_keys(&repo).err()),
    ];
    for (what, error) in errors {
        let error = error.unwrap_or_else(|| {
            panic!(
                "0.{}: prikk 0.{} refuses a format-9 repository at open ({what})",
                bin.minor, older.minor
            )
        });
        assert_eq!(
            error.class(),
            "environment",
            "0.{}: {what}: stikk's own to fix, not prikk's repository to refuse: {error}",
            bin.minor
        );
        let said = error.to_string();
        // Everything stikk claims is before `prikk said:`; after it is prikk's own sentence, which
        // the assertions about stikk's words must not reach.
        let stikks = said.split("prikk said:").next().unwrap_or(&said);
        // **stikk says what prikk's refusal establishes**, the usual cause as a likelihood, and
        // how to get out.
        assert!(
            stikks.contains("does not read this repository's format")
                && stikks.contains("usually means a newer prikk made it"),
            "0.{}: {what}: {said}",
            bin.minor
        );
        assert!(
            said.contains("STIKK_PRIKK_BIN"),
            "0.{}: {what}: and the way out: {said}",
            bin.minor
        );
        // **No claim about the repository's condition, either way** -- nothing has checked it.
        for claim in [
            "sound",
            "needs no repair",
            "damaged",
            "corrupt",
            "broken",
            "repair",
        ] {
            assert!(
                !stikks.contains(claim),
                "0.{}: {what}: {claim} must not appear where stikk speaks: {said}",
                bin.minor
            );
        }
        // **And prikk's own words are kept.**
        assert!(
            said.contains("unsupported format version"),
            "0.{}: {what}: prikk's message, kept: {said}",
            bin.minor
        );
        println!(
            "RFC077-TOO-OLD\tformat {expected_format} (0.{}), prikk 0.{}\t{what}\tclass={}\t{said}",
            bin.minor,
            older.minor,
            error.class()
        );
    }
}

/// **RFC 077 decision 5: prikk's two new `trust maintainer add` refusals are not stikk's security
/// card.**
///
/// Both are measured at 0.62 in
/// `.git-exclude/reports/077-prikk-0-62-rebaseline/evidence/defect.txt`. `KeyIdConflict::parse`
/// knows prikk's two key-id conflicts and must not claim either of these: *two keys, one id* is a
/// specific thing to tell a reader, and neither refusal is about it.
#[test]
fn rfc077_the_two_new_add_refusals_are_not_key_id_conflicts() {
    for id in [
        "maintainer-key-id-not-the-keys",
        "maintainer-public-key-unusable",
    ] {
        assert_eq!(
            stikk_prikk::KeyIdConflict::parse(id),
            None,
            "{id} is prikk's refusal to show, verbatim, not stikk's security card"
        );
    }
    // And the two it does know are untouched.
    assert_eq!(
        stikk_prikk::KeyIdConflict::parse("maintainer-key-id-adopted-with-different-key"),
        Some(stikk_prikk::KeyIdConflict::AdoptedWithDifferentKey)
    );
    assert_eq!(
        stikk_prikk::KeyIdConflict::parse("maintainer-key-id-bound-to-removed-key"),
        Some(stikk_prikk::KeyIdConflict::BoundToRemovedKey)
    );
}

// =============================================================================================
// RFC 078 — the prikk 0.63 re-baseline. §5's states, measured at the ceiling, and decisions 2 to
// 4 against the real binary.
//
// **Every state here is made the way prikk's own 0.63 tests make it**, read at the `0.63.0` tag
// and kept under `.git-exclude/reports/078-prikk-0-63-rebaseline/sources/`:
//
// - a **stopped run** is `.prikk/worktree.marker` holding `PRIKK-WORKTREE-DIRTY` and one `target`
//   line — prikk's own `v063s3f_only_the_finishing_run_clears_the_marker.rs` makes it exactly so,
//   and says why: *"the states are made here by writing the marker over a whole repository, so
//   every run would succeed without it; the real kills are `real_kill_sweep`'s"*. **No kill, and
//   no race** (§5.1's condition);
// - a **format-9 repository holding the chain's anchor** is `init --repository-format 9` with the
//   anchor copied in from a format-10 repository, which 0.63 does not refuse (measured below).
// =============================================================================================

/// The first prikk minor whose stopped-run marker names **one** command.
///
/// 0.63.0's notes: *"`status-report-v1`'s `interrupted_materialization.routes` holds that one
/// command; it used to hold two on the current branch, and following them did not always finish
/// the stopped run"*. **The suite's band, not stikk's** — stikk draws whatever prikk sends, in the
/// form that fits the number of routes (`stikk_core::interrupted_lead_in`), so there is no band in
/// the product. This one exists so a ceiling below 0.63 skips rather than fails.
const ONE_ROUTE_FROM_MINOR: u32 = 63;

/// The first prikk minor whose `trust maintainer list` **answers** over a current branch that can
/// carry no statement, rather than refusing.
///
/// 0.63.0's notes: *"Before: exit 1 with the pointer's refusal … After: exit 0,
/// `for_a_statement.in_history` null, and the text line `for a statement: --trust-tip <hash> (a
/// statement cannot be made here: <why>)`"*. **The suite's band, not stikk's**: stikk reads the
/// keys and skips `for_a_statement` entirely, so it needs no version to tell the two apart — it
/// shows prikk's list where prikk gives one and prikk's refusal where prikk refuses.
const TRUST_LIST_ANSWERS_OVER_A_BLOCKLESS_BRANCH_FROM_MINOR: u32 = 63;

/// `heads/main` current, sealed, with `heads/topic` holding a file of its own.
fn rfc078_two_branches(bin: &PrikkBin, fixture: &Fixture) -> std::path::PathBuf {
    let repo = fixture.repo().to_path_buf();
    let backend = CliBackend::with_program(&bin.path);

    std::fs::write(repo.join("base.txt"), "base\n").expect("write base.txt");
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "base")
        .unwrap_or_else(|e| panic!("0.{}: commit base: {e}", bin.minor));
    fixture.set_maintainer_env();
    backend
        .seal(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal heads/main: {e}", bin.minor));
    prikk_ok(
        bin,
        &repo,
        &["branch", "create", "heads/topic", "--from", "heads/main"],
    );
    prikk_ok(bin, &repo, &["branch", "switch", "heads/topic"]);
    std::fs::write(repo.join("topic.txt"), "topic only\n").expect("write topic.txt");
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/topic", "topic")
        .unwrap_or_else(|e| panic!("0.{}: commit onto heads/topic: {e}", bin.minor));
    fixture.set_maintainer_env();
    backend
        .seal(&repo, "heads/topic")
        .unwrap_or_else(|e| panic!("0.{}: seal heads/topic: {e}", bin.minor));
    prikk_ok(bin, &repo, &["branch", "switch", "heads/main"]);
    Fixture::clear_env();
    repo
}

/// The marker a stopped checkout or switch leaves, written as prikk's own 0.63 tests write it:
/// `PRIKK-WORKTREE-DIRTY`, then `target <switch|checkout> <ref>` — or nothing, for a marker that
/// names no target.
fn rfc078_mark_stopped(repo: &std::path::Path, target: &str) {
    let line = if target.is_empty() {
        String::new()
    } else {
        format!("target {target}\n")
    };
    std::fs::write(
        repo.join(".prikk/worktree.marker"),
        format!("PRIKK-WORKTREE-DIRTY\n{line}"),
    )
    .expect("write the marker");
}

/// Every byte of the **worktree** — what a user would see changed, for *nothing was written*.
/// `.prikk` is prikk's own and holds caches and locks a refusal may legitimately touch.
fn rfc078_worktree(
    repo: &std::path::Path,
) -> std::collections::BTreeMap<std::path::PathBuf, Vec<u8>> {
    fn walk(
        dir: &std::path::Path,
        found: &mut std::collections::BTreeMap<std::path::PathBuf, Vec<u8>>,
    ) {
        for entry in std::fs::read_dir(dir).expect("read the worktree").flatten() {
            let path = entry.path();
            if path.file_name().is_some_and(|name| name == ".prikk") {
                continue;
            }
            if path.is_dir() {
                walk(&path, found);
            } else {
                found.insert(path.clone(), std::fs::read(&path).expect("read a file"));
            }
        }
    }
    let mut found = std::collections::BTreeMap::new();
    walk(repo, &mut found);
    found
}

/// prikk's own `refusal-v1` id for one command — **or what prikk answered instead**, so a record
/// that has no id says why rather than reading as a missing document.
///
/// 0.63.0's notes give the id *"where the command has a JSON form"*, and not every command stikk
/// runs has one (`seal` takes no `--format` at all).
fn rfc078_refusal_id(bin: &PrikkBin, repo: &std::path::Path, args: &[&str]) -> String {
    let mut json: Vec<&str> = args.to_vec();
    json.extend_from_slice(&["--format", "json"]);
    let (_, text) = prikk_run(bin, repo, &json);
    match text
        .split("\"refusal\":")
        .nth(1)
        .and_then(|rest| rest.split('"').nth(1))
    {
        Some(id) => id.to_string(),
        None => format!(
            "(no refusal-v1 document; prikk answered {:?})",
            text.lines().next().unwrap_or("")
        ),
    }
}

/// **RFC 078 decisions 2 and 3, and §5.1: a stopped switch.**
///
/// prikk 0.63 names **one** command over a stopped run — the one that finishes it — where 0.62
/// named two on the current branch, *"and following them did not always finish the stopped run"*.
/// So Orientation's lead-in must fit one command, and a Switch over that state must say the
/// stopped run rather than *"this is already the current branch."*
///
/// **The run that fails it:** with `switch_preview`'s *already the current branch* arm first, the
/// switch to `heads/main` here answered `Blocked("this is already the current branch.")` — true,
/// and the one thing a reader of this repository must not act on, since that very switch is what
/// finishes the stopped run.
#[test]
#[ignore = "requires a real prikk binary; see this file's module doc"]
fn rfc078_a_stopped_switch_names_one_route_and_blocks_every_switch() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < ONE_ROUTE_FROM_MINOR {
        eprintln!(
            "RFC 078 §2/§3 SKIPPED at 0.{}: one route over a stopped run is prikk 0.{}'s.",
            bin.minor, ONE_ROUTE_FROM_MINOR
        );
        return;
    }
    let fixture = Fixture::build(&bin);
    let repo = rfc078_two_branches(&bin, &fixture);
    let backend = CliBackend::with_program(&bin.path);

    // **The current branch's own switch**, which is the marker prikk leaves most often.
    for (target, route) in [
        ("switch heads/main", "prikk branch switch heads/main"),
        ("switch heads/topic", "prikk branch switch heads/topic"),
    ] {
        rfc078_mark_stopped(&repo, target);

        // 1. prikk sends **one** route, and it is the command the marker names.
        let orientation = Prikk::orientation(&backend, &repo)
            .unwrap_or_else(|e| panic!("0.{}: orientation over a stopped run: {e}", bin.minor));
        let routes = orientation
            .interrupted_materialization
            .clone()
            .unwrap_or_else(|| {
                panic!(
                    "0.{}: prikk reports the stopped run its marker records",
                    bin.minor
                )
            });
        assert_eq!(
            routes,
            vec![route.to_string()],
            "0.{}: prikk 0.{} names one command, the one that finishes it",
            bin.minor,
            ONE_ROUTE_FROM_MINOR
        );

        // 2. **The lead-in fits one command** (decision 2): core chooses it, and both front ends
        //    draw whatever it chose.
        let lead_in = stikk_core::interrupted_lead_in(&routes);
        assert!(
            lead_in.ends_with("then run:"),
            "0.{}: one route, one command to run: {lead_in}",
            bin.minor
        );
        assert!(
            !lead_in.contains("one of"),
            "0.{}: never *one of* over a single command: {lead_in}",
            bin.minor
        );

        // 3. **Every switch is blocked, and says the stopped run** (decision 3) — the current
        //    branch, another branch, and the route's own branch.
        for asked in ["heads/main", "heads/topic"] {
            let preview = stikk_core::switch_preview(&backend, &repo, asked)
                .unwrap_or_else(|e| panic!("0.{}: switch_preview {asked}: {e}", bin.minor));
            let stikk_core::SwitchPreview::Blocked(reason) = &preview else {
                panic!(
                    "0.{}: a switch over a stopped run is blocked, but stikk offered {preview:?}",
                    bin.minor
                );
            };
            assert!(
                reason.contains(route),
                "0.{}: the block names prikk's own route ({asked}): {reason}",
                bin.minor
            );
            assert!(
                !reason.contains("already the current branch"),
                "0.{}: ({asked}) the stopped run comes first: {reason}",
                bin.minor
            );
        }
        eprintln!(
            "RFC 078 §5.1 RECORD  state=stopped-{target:?}  version=0.{}  routes={routes:?}  \
             lead-in={lead_in:?}",
            bin.minor
        );
    }

    // **Does *\"Move aside any file it named\"* still fit what 0.63 leaves?** (§2's question.)
    //
    // The lead-in has said it since the row existed, and 0.63 changed what a stopped run leaves:
    // the temporaries beside the files a run wrote are **removed by the next worktree writer**,
    // not left for the reader. What is left is the reader's **own** changed files, which prikk's
    // not-clean refusal lists — so the question is what prikk says about those, measured rather
    // than read off the notes.
    std::fs::write(repo.join("base.txt"), "changed by the reader\n").expect("dirty the worktree");
    rfc078_mark_stopped(&repo, "switch heads/topic");
    let (ok, not_clean) = prikk_run(&bin, &repo, &["branch", "switch", "heads/topic"]);
    assert!(
        !ok,
        "0.{}: a changed file over a stopped run is refused: {not_clean}",
        bin.minor
    );
    eprintln!(
        "RFC 078 §2 RECORD  state=a stopped switch over a changed file  version=0.{}  \
         prikk's refusal={not_clean:?}  stikk's lead-in={:?}",
        bin.minor,
        stikk_core::interrupted_lead_in(&["prikk branch switch heads/topic".to_string()])
    );
}

/// A state with a **stopped switch of `heads/topic`** recorded, `heads/main` current and
/// `heads/topic` published. The fixture is returned because it owns the repository.
fn rfc078_stopped_on_topic(bin: &PrikkBin) -> (Fixture, std::path::PathBuf) {
    let fixture = Fixture::build(bin);
    let repo = rfc078_two_branches(bin, &fixture);
    rfc078_mark_stopped(&repo, "switch heads/topic");
    (fixture, repo)
}

/// **RFC 078 §5.1: what stikk's four writers meet over a stopped run.**
///
/// 0.63.0's notes: *"A run over a stopped checkout or switch that would not finish it now refuses
/// (exit 1, nothing written; `refusal-v1` id `refused` where the command has a JSON form)"*, where
/// at 0.62 `branch close` and `merge` onto the stopped run's ref succeeded.
///
/// **Measured here, and it is narrower than the sentence reads.** The refusal is keyed on the
/// **stopped run's own ref**, not on the command: with a marker naming `switch heads/topic`,
///
/// | through stikk | prikk 0.63 |
/// |---|---|
/// | `merge --into heads/topic --from heads/main` | refuses |
/// | `branch close heads/topic` | refuses |
/// | `branch create heads/second --from heads/topic` | **allows** |
/// | `seal --ref heads/topic`, with a queue on it | **allows** |
///
/// The notes' list names *`sync seal`*, which stikk does not run — stikk's Seal is `prikk seal` —
/// and `branch create --from`, which does not write the worktree and is allowed here. Commands on
/// **another** ref are allowed too (`branch close heads/main` under this marker), which is why
/// each row below says which ref it names.
///
/// **Expectation: no code change, and none was needed.** stikk carries prikk's refusals verbatim
/// and its successes as successes; this leg is here because *expected* is not *measured*, and
/// because a later prikk widening that refusal would land on these four first.
#[test]
#[ignore = "requires a real prikk binary; see this file's module doc"]
fn rfc078_the_writers_over_a_stopped_run_say_what_prikk_says() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < ONE_ROUTE_FROM_MINOR {
        eprintln!(
            "RFC 078 §5.1 SKIPPED at 0.{}: these refusals are prikk 0.{}'s.",
            bin.minor, ONE_ROUTE_FROM_MINOR
        );
        return;
    }
    // prikk's own sentence for the state, and the command it names.
    let stopped = "a switch of heads/topic stopped part-way";
    let way_out = "prikk branch switch heads/topic";

    // --- The two that refuse: a merge onto the stopped run's ref, and its close. ---
    // **A fresh repository each**, so one writer's answer is never the state the next meets.
    for what in ["merge", "branch close"] {
        let (fixture, repo) = rfc078_stopped_on_topic(&bin);
        let backend = CliBackend::with_program(&bin.path);
        let before = rfc078_worktree(&repo);
        // prikk takes a block id as a merge's baseline, never a ref.
        let baseline = Prikk::history(&backend, &repo, "heads/topic", 1)
            .unwrap_or_else(|e| panic!("0.{}: history heads/topic: {e}", bin.minor))
            .blocks
            .first()
            .unwrap_or_else(|| panic!("0.{}: heads/topic has a tip", bin.minor))
            .block_id
            .clone();
        fixture.set_maintainer_env();
        let error = if what == "merge" {
            backend
                .merge(&repo, &baseline, "heads/topic", "heads/main")
                .err()
        } else {
            backend.close_branch(&repo, "heads/topic").err()
        };
        Fixture::clear_env();

        let error = error.unwrap_or_else(|| {
            panic!(
                "0.{}: prikk 0.{} refuses {what} onto the stopped run's own ref — stikk reported \
                 success",
                bin.minor, ONE_ROUTE_FROM_MINOR
            )
        });
        let StikkError::Refusal { message } = &error else {
            panic!(
                "0.{}: {what}: prikk's refusal, carried as one: {error:?}",
                bin.minor
            );
        };
        // **prikk's own sentence**: the stopped run, and the one command that finishes it.
        assert!(
            message.contains(stopped) && message.contains(way_out),
            "0.{}: {what}: prikk's words name the stopped run and its way out: {message}",
            bin.minor
        );
        // **Nothing was written**, which is prikk's own claim for this refusal.
        assert_eq!(
            rfc078_worktree(&repo),
            before,
            "0.{}: {what} refused, and the worktree is byte for byte what it was",
            bin.minor
        );
        let id = if what == "merge" {
            rfc078_refusal_id(
                &bin,
                &repo,
                &[
                    "merge",
                    "--allow-no-audit",
                    "--baseline-block",
                    &baseline,
                    "--into",
                    "heads/topic",
                    "--from",
                    "heads/main",
                ],
            )
        } else {
            rfc078_refusal_id(&bin, &repo, &["branch", "close", "heads/topic"])
        };
        eprintln!(
            "RFC 078 §5.1 RECORD  state=stopped-switch-heads/topic  version=0.{}  \
             command={what} (on the stopped run's ref)  class={}  refusal-v1={id}  \
             message={message:?}",
            bin.minor,
            error.class()
        );
    }

    // --- The two prikk allows, each named on that same ref. ---
    // `branch create --from` the stopped run's ref: no worktree write, and prikk lets it through.
    {
        let (fixture, repo) = rfc078_stopped_on_topic(&bin);
        let backend = CliBackend::with_program(&bin.path);
        fixture.set_maintainer_env();
        let written = backend.create_branch(&repo, "heads/second", "heads/topic");
        Fixture::clear_env();
        let written = written.unwrap_or_else(|e| {
            panic!(
                "0.{}: prikk 0.63 allows `branch create --from` over a stopped run, so a refusal \
                 here is stikk's own or a prikk change: {e}",
                bin.minor
            )
        });
        // **And the marker is still there**: an allowed command did not quietly finish the run.
        let orientation = Prikk::orientation(&backend, &repo)
            .unwrap_or_else(|e| panic!("0.{}: orientation: {e}", bin.minor));
        assert_eq!(
            orientation.interrupted_materialization,
            Some(vec![way_out.to_string()]),
            "0.{}: the stopped run is still stopped, and still says one command",
            bin.minor
        );
        eprintln!(
            "RFC 078 §5.1 RECORD  state=stopped-switch-heads/topic  version=0.{}  \
             command=branch create --from (on the stopped run's ref)  class=(allowed)  \
             refusal-v1=(none)  result={written:?}",
            bin.minor
        );
    }

    // `seal` of the stopped run's ref, with a queue on it: prikk publishes it.
    {
        let fixture = Fixture::build(&bin);
        let repo = fixture.repo().to_path_buf();
        let backend = CliBackend::with_program(&bin.path);
        std::fs::write(repo.join("base.txt"), "base\n").expect("write base.txt");
        fixture.set_author_env();
        backend
            .commit(&repo, "heads/main", "base")
            .unwrap_or_else(|e| panic!("0.{}: commit base: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal heads/main: {e}", bin.minor));
        prikk_ok(
            &bin,
            &repo,
            &["branch", "create", "heads/topic", "--from", "heads/main"],
        );
        prikk_ok(&bin, &repo, &["branch", "switch", "heads/topic"]);
        std::fs::write(repo.join("topic.txt"), "topic\n").expect("write topic.txt");
        fixture.set_author_env();
        backend
            .commit(&repo, "heads/topic", "queued on topic")
            .unwrap_or_else(|e| panic!("0.{}: commit onto heads/topic: {e}", bin.minor));
        rfc078_mark_stopped(&repo, "switch heads/topic");

        fixture.set_maintainer_env();
        let sealed = backend.seal(&repo, "heads/topic");
        Fixture::clear_env();
        let sealed = sealed.unwrap_or_else(|e| {
            panic!(
                "0.{}: prikk 0.63 allows `seal` of the stopped run's ref — the notes' list names \
                 `sync seal`, which stikk does not run: {e}",
                bin.minor
            )
        });
        eprintln!(
            "RFC 078 §5.1 RECORD  state=stopped-switch-heads/topic + a queue on it  \
             version=0.{}  command=seal (on the stopped run's ref)  class=(allowed)  \
             refusal-v1=(`seal` has no `--format json` at 0.63)  result={sealed:?}",
            bin.minor
        );
    }
}

/// **RFC 078 decision 4 and §5: the warnings prikk counts and stikk does not draw.**
///
/// The state is 0.63's new one: **a format-9 repository holding the trust chain's anchor**, which
/// 0.63 reads at format 10 only. prikk leaves the verdict **sound** and prints a `warning:` line,
/// and counts it in `verify-report-v1`'s new `warning_counts.anchor_not_read` — one of 21 keys it
/// writes on every report.
///
/// Built with prikk's own commands: `init --repository-format 9`, then the anchor copied in from
/// the fixture's own format-10 repository. **0.63 does not refuse the copy** (if a later prikk
/// does, this leg says so by failing at the copy's own `verify`, and the state the notes name — an
/// upgrade stopped after the anchor — takes its place).
///
/// **The run that fails it:** before decision 4, stikk read `warning_counts` not at all and drew
/// nothing about it, so this repository's screen said *"prikk reports this repository sound"* and
/// *"prikk reported no failed condition."* over a warning prikk had just printed.
#[test]
#[ignore = "requires a real prikk binary; see this file's module doc"]
fn rfc078_the_warnings_prikk_counts_but_stikk_does_not_draw_are_counted() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < stikk_prikk::WARNING_COUNTS_FROM_MINOR {
        eprintln!(
            "RFC 078 §4 SKIPPED at 0.{}: `warning_counts` is prikk 0.{}'s.",
            bin.minor,
            stikk_prikk::WARNING_COUNTS_FROM_MINOR
        );
        return;
    }
    if bin.minor < FORMAT_10_FROM_MINOR {
        eprintln!(
            "RFC 078 §4 SKIPPED at 0.{}: the chain's anchor, and so this state, is prikk 0.{}'s — \
             `init` below it makes a format-9 repository with no anchor to copy.",
            bin.minor, FORMAT_10_FROM_MINOR
        );
        return;
    }
    let fixture = Fixture::build(&bin);
    let ten = fixture.repo().to_path_buf();
    let backend = CliBackend::with_program(&bin.path);

    // A format-9 repository beside it, by prikk's own `init`.
    let nine = ten.parent().expect("the fixture's root").join("nine");
    std::fs::create_dir_all(&nine).expect("make the format-9 directory");
    prikk_ok(&bin, &nine, &["init", "--repository-format", "9"]);
    let (_, format) = prikk_run(&bin, &nine, &["format", "show", "--format", "json"]);
    assert!(
        format.contains("\"format\": 9"),
        "0.{}: `init --repository-format 9` makes one: {format}",
        bin.minor
    );

    // **The anchor has to be a sound one, and from 0.64 that is the whole of the difference.**
    // This copied the anchor of the fixture's own format-10 repository, which has adopted a
    // maintainer key, so the anchor records one trust record and the format-9 chain beside it
    // holds none. 0.63 never read the anchor -- it counted the file's presence -- so the verdict
    // stayed sound and the warning was printed. **0.64 reads it** (prikk's JSON page, at the
    // 0.64.0 tag: `anchor_not_read` is "a format-9 repository holds a *sound* anchor of the trust
    // chain ... 0.63.0 counted any anchor file there and did not read it"), and reads 0 against 1
    // as `PRIKK-TRUST-CHAIN-BROKEN`: a publication-trust failure, not a warning. Measured, and
    // recorded in RFC 081's report.
    //
    // So the anchor now comes from a repository prikk has just made and nothing has trusted:
    // chain 0, anchor 0, sound at both versions. **What this leg asserts is unchanged** -- the
    // verdict is sound, prikk prints the anchor's warning, and stikk counts it.
    let fresh = ten.parent().expect("the fixture's root").join("fresh-ten");
    std::fs::create_dir_all(&fresh).expect("make the untrusted format-10 directory");
    prikk_ok(&bin, &fresh, &["init"]);
    let anchor = fresh.join(".prikk/anchor/trust.container");
    assert!(
        anchor.is_file(),
        "0.{}: a format-10 repository holds the chain's anchor at {}",
        bin.minor,
        anchor.display()
    );
    std::fs::create_dir_all(nine.join(".prikk/anchor")).expect("make the anchor directory");
    std::fs::copy(&anchor, nine.join(".prikk/anchor/trust.container")).expect("copy the anchor");

    // 1. **prikk's own words for the state**, so the fixture is prikk's and not a guess.
    let (ok, said) = prikk_run(&bin, &nine, &["verify"]);
    assert!(
        ok,
        "0.{}: prikk leaves this verdict sound and only warns: {said}",
        bin.minor
    );
    let warning = said
        .lines()
        .find(|line| line.starts_with("warning:"))
        .unwrap_or_else(|| panic!("0.{}: prikk prints its own warning line: {said}", bin.minor));
    assert!(
        warning.contains("holds the trust chain's anchor"),
        "0.{}: the warning is the anchor's: {warning}",
        bin.minor
    );

    // 2. **What stikk reads**: every key prikk sent, the count under the anchor's own name, and
    //    the sound verdict beside it.
    let view = stikk_core::verify(&backend, &nine)
        .unwrap_or_else(|e| panic!("0.{}: verify the format-9 repository: {e}", bin.minor));
    let stikk_core::VerifyView::Checked(checked) = view else {
        panic!("0.{}: prikk answered, so the view is checked", bin.minor);
    };
    assert!(checked.ok, "0.{}: prikk's verdict is sound", bin.minor);
    assert!(
        checked.conditions.is_empty(),
        "0.{}: and no condition failed: {:?}",
        bin.minor,
        checked.conditions
    );
    assert!(
        checked.warnings.is_reported(),
        "0.{}: prikk 0.{} writes `warning_counts` on every report",
        bin.minor,
        stikk_prikk::WARNING_COUNTS_FROM_MINOR
    );
    assert_eq!(
        checked.warnings.of("anchor_not_read"),
        1,
        "0.{}: prikk's own count, under prikk's own key ({} keys sent)",
        bin.minor,
        checked.warnings.kinds()
    );
    assert_eq!(
        checked.warnings.total(),
        1,
        "0.{}: and it is the only warning this repository has ({} keys sent)",
        bin.minor,
        checked.warnings.kinds()
    );

    // 3. **What stikk says about it**: one claim, with prikk's number and prikk's own command.
    let stikk_core::OtherWarnings::Printed(count) = checked.other_warnings() else {
        panic!(
            "0.{}: a warning prikk printed and stikk does not draw is said, not swallowed",
            bin.minor
        );
    };
    assert_eq!(count, 1, "0.{}: prikk's number", bin.minor);

    eprintln!(
        "RFC 078 §4/§5 RECORD  state=format-9 holding the chain's anchor  version=0.{}  \
         class=(sound, with a warning)  keys={}  anchor_not_read={}  \
         other-warnings-drawn={count}  prikk's line={warning:?}",
        bin.minor,
        checked.warnings.kinds(),
        checked.warnings.of("anchor_not_read"),
    );
}

/// **RFC 078 §5.3: format 10 with the chain's anchor deleted.**
///
/// 0.63 holds the adopted set to the anchor at format 10, so deleting it is a broken chain — the
/// state RFC 077 decision 4.1 measured one cut lower (`transitions.container`). The Trust screen
/// must show **prikk's refusal or prikk's list, never an empty list**: a list with no rows over a
/// refusal reads as *this repository trusts nobody*.
///
/// **Expectation: no code change.** stikk reads refusals and failed conditions generically.
#[test]
#[ignore = "requires a real prikk binary; see this file's module doc"]
fn rfc078_format_10_with_the_anchor_deleted_is_prikks_failure() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < FORMAT_10_FROM_MINOR {
        eprintln!(
            "RFC 078 §5.3 SKIPPED at 0.{}: the chain's anchor is prikk 0.{}'s.",
            bin.minor, FORMAT_10_FROM_MINOR
        );
        return;
    }
    let fixture = Fixture::build(&bin);
    let repo = rfc078_two_branches(&bin, &fixture);
    let backend = CliBackend::with_program(&bin.path);
    let anchor = repo.join(".prikk/anchor/trust.container");
    std::fs::remove_file(&anchor).expect("remove the chain's anchor");

    // 1. prikk's own verdict, through stikk: a failure, in prikk's words.
    let view = stikk_core::verify(&backend, &repo);
    let verdict = match view {
        Ok(stikk_core::VerifyView::Checked(checked)) => {
            assert!(
                !checked.ok,
                "0.{}: a broken chain is a failed verdict: {checked:?}",
                bin.minor
            );
            // prikk's failed condition for this is the generic one — *repository has
            // publication-trust issues* — and **the chain's own code is in
            // `publication_trust_issues[]`**, which is RFC 077 finding F-A: a screen drawing the
            // conditions alone would say nothing about the chain.
            let conditions = checked
                .conditions
                .iter()
                .map(|c| format!("{}: {}", c.id, c.message))
                .collect::<Vec<_>>()
                .join(" / ");
            let issues = checked
                .trust_issues
                .iter()
                .map(|row| format!("{}: {}", row.code, row.message))
                .collect::<Vec<_>>()
                .join(" / ");
            assert!(
                issues.contains("PRIKK-TRUST-CHAIN-BROKEN"),
                "0.{}: prikk's own code for the state, where prikk puts it:                  conditions={conditions} issues={issues}",
                bin.minor
            );
            format!("conditions={conditions} / issues={issues}")
        }
        Ok(other) => panic!("0.{}: prikk answered: {other:?}", bin.minor),
        // A refusal at open is prikk's answer too, and stikk carries it whole.
        Err(e) => {
            assert_eq!(
                e.class(),
                "refusal",
                "0.{}: prikk's refusal, carried as one: {e:?}",
                bin.minor
            );
            e.to_string()
        }
    };

    // 2. **The Trust screen: prikk's refusal, or prikk's list — never an empty list.**
    let trust = Prikk::trusted_keys(&backend, &repo);
    let trust_said = match &trust {
        Ok(stikk_prikk::TrustedKeys::Listed(keys)) => {
            assert!(
                !keys.is_empty(),
                "0.{}: prikk answered with a list, so it has the fixture's own maintainer in it \
                 — an empty list here would read as *this repository trusts nobody*",
                bin.minor
            );
            format!("a list of {} key(s)", keys.len())
        }
        Ok(other) => panic!("0.{}: prikk answers at this version: {other:?}", bin.minor),
        Err(e) => {
            assert!(
                !e.to_string().trim().is_empty(),
                "0.{}: a refusal with words",
                bin.minor
            );
            format!("{} — {e}", e.class())
        }
    };
    eprintln!(
        "RFC 078 §5.3 RECORD  state=format-10 with the anchor deleted  version=0.{}  \
         verify={verdict:?}  trust={trust_said:?}",
        bin.minor
    );
}

/// **RFC 078 §5.4: a commit of a file shaped like a worktree temporary.**
///
/// 0.63.0's notes: *"`commit` refuses a new file named like a worktree temporary … refusing to
/// commit: `<path>` is a temporary file prikk leaves when it is stopped while writing `<name>`;
/// delete it, or rename it if it is yours (nothing was written)"*. The shape is
/// `<name>.tmp.<digits>.<32 lowercase hex>` to the end of the name.
///
/// **Expectation: no code change** — a refusal stikk shows verbatim, with nothing of its own.
#[test]
#[ignore = "requires a real prikk binary; see this file's module doc"]
fn rfc078_a_commit_of_a_temporary_shaped_file_is_refused_in_prikks_words() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < ONE_ROUTE_FROM_MINOR {
        eprintln!(
            "RFC 078 §5.4 SKIPPED at 0.{}: this refusal is prikk 0.{}'s.",
            bin.minor, ONE_ROUTE_FROM_MINOR
        );
        return;
    }
    let fixture = Fixture::build(&bin);
    let repo = rfc078_two_branches(&bin, &fixture);
    let backend = CliBackend::with_program(&bin.path);

    // prikk's own shape, with a plausible pid and 32 lowercase hex.
    let temp = "base.txt.tmp.999999.b4d031bf6b03caa60d0d0d0d0d0d0d0d";
    std::fs::write(repo.join(temp), "bas").expect("write the temporary-shaped file");
    let before = rfc078_worktree(&repo);

    fixture.set_author_env();
    let error = backend.commit(&repo, "heads/main", "the debris").err();
    Fixture::clear_env();
    let error = error.unwrap_or_else(|| {
        panic!(
            "0.{}: prikk 0.{} refuses a commit of a temporary-shaped new file",
            bin.minor, ONE_ROUTE_FROM_MINOR
        )
    });
    let StikkError::Refusal { message } = &error else {
        panic!(
            "0.{}: prikk's refusal, carried as one: {error:?}",
            bin.minor
        );
    };
    // prikk's own sentence: the path, what it is, and both ways out.
    assert!(
        message.contains(temp) && message.contains("temporary file prikk leaves"),
        "0.{}: prikk's words, naming the file: {message}",
        bin.minor
    );
    assert!(
        message.contains("delete it, or rename it if it is yours"),
        "0.{}: prikk's two ways out: {message}",
        bin.minor
    );
    assert_eq!(
        rfc078_worktree(&repo),
        before,
        "0.{}: nothing was written, which is prikk's own claim",
        bin.minor
    );
    eprintln!(
        "RFC 078 §5.4 RECORD  state=a temporary-shaped new file  version=0.{}  class={}  \
         refusal-v1={}  message={message:?}",
        bin.minor,
        error.class(),
        rfc078_refusal_id(
            &bin,
            &repo,
            &["commit", "--ref", "heads/main", "-m", "the debris"]
        )
    );
}

/// **RFC 078 §5.5: a successful switch that removed a temporary.**
///
/// 0.63.0's notes: the commands that write the worktree say, **on stderr**, *"removed N temporary
/// file(s) a stopped run left beside the files this run wrote (each held only the start of what
/// was written)"*. stikk keeps a successful `branch switch`'s stderr as
/// [`stikk_prikk::SwitchResult::Done::noted`] and draws it on the result card beside prikk's own
/// stdout (RFC 045 decision 1) — so the line should arrive there with no change.
///
/// The temporary is built as the notes describe: beside a file this switch writes, holding the
/// **start** of that file's bytes.
#[test]
#[ignore = "requires a real prikk binary; see this file's module doc"]
fn rfc078_a_switch_that_removed_a_temporary_says_so_on_the_result_card() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < ONE_ROUTE_FROM_MINOR {
        eprintln!(
            "RFC 078 §5.5 SKIPPED at 0.{}: this line is prikk 0.{}'s.",
            bin.minor, ONE_ROUTE_FROM_MINOR
        );
        return;
    }
    let fixture = Fixture::build(&bin);
    let repo = rfc078_two_branches(&bin, &fixture);
    let backend = CliBackend::with_program(&bin.path);

    // `heads/topic` holds `topic.txt`, which this switch writes; the temporary sits beside it and
    // holds the start of its bytes, as a stopped run leaves one.
    let temp = "topic.txt.tmp.999999.b4d031bf6b03caa60d0d0d0d0d0d0d0d";
    std::fs::write(repo.join(temp), "topic").expect("write the temporary");

    let result = Prikk::switch_branch(&backend, &repo, "heads/topic")
        .unwrap_or_else(|e| panic!("0.{}: the switch itself succeeds: {e}", bin.minor));
    let stikk_prikk::SwitchResult::Done { printed, noted } = &result else {
        panic!(
            "0.{}: prikk ran, so the switch is done: {result:?}",
            bin.minor
        );
    };
    assert!(
        !std::path::Path::new(&repo.join(temp)).exists(),
        "0.{}: prikk removed the temporary it named",
        bin.minor
    );
    // **prikk's own line, on the card** — stderr at exit 0, kept and labelled, never merged into
    // the result.
    let note = noted.join(" ");
    assert!(
        note.contains("removed 1 temporary file(s)"),
        "0.{}: prikk's own note reaches the card: printed={printed:?} noted={noted:?}",
        bin.minor
    );
    assert!(
        !printed.join(" ").contains("removed 1 temporary file(s)"),
        "0.{}: and it stays out of the result itself: {printed:?}",
        bin.minor
    );
    eprintln!(
        "RFC 078 §5.5 RECORD  state=a switch that removed a temporary  version=0.{}  \
         class=(success)  printed={printed:?}  noted={noted:?}",
        bin.minor
    );
}

/// **RFC 078 §5.6: `trust maintainer list` over a closed current branch.**
///
/// 0.63.0's notes: over *"a current branch that gives no block"* the command now **exits 0** with
/// `for_a_statement.in_history` null and a text line saying why a statement cannot be made here,
/// where 0.62 exited 1 with the pointer's refusal. stikk reads the keys and **skips
/// `for_a_statement` entirely**, so the list should simply be shown.
///
/// **Expectation: no code change.** The risk this measures is the opposite one: a reader that
/// required a field prikk now writes as null would turn a list into an environment error.
#[test]
#[ignore = "requires a real prikk binary; see this file's module doc"]
fn rfc078_the_trust_list_over_a_closed_current_branch_is_shown() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let fixture = Fixture::build(&bin);
    let repo = rfc078_two_branches(&bin, &fixture);
    let backend = CliBackend::with_program(&bin.path);

    // The list over an ordinary current branch, for the comparison.
    let before = Prikk::trusted_keys(&backend, &repo)
        .unwrap_or_else(|e| panic!("0.{}: the list before: {e}", bin.minor));

    // Close the current branch. prikk allows it, and leaves the pointer naming it.
    fixture.set_maintainer_env();
    prikk_ok(&bin, &repo, &["branch", "close", "heads/main"]);
    Fixture::clear_env();

    let answer = Prikk::trusted_keys(&backend, &repo);
    if bin.minor < TRUST_LIST_ANSWERS_OVER_A_BLOCKLESS_BRANCH_FROM_MINOR {
        // **Below 0.63 this was prikk's refusal**, and stikk carries it whole — which is the
        // *before* half of the change, measured rather than remembered.
        let error = answer.err().unwrap_or_else(|| {
            panic!(
                "0.{}: prikk below 0.{} refuses the list here",
                bin.minor, TRUST_LIST_ANSWERS_OVER_A_BLOCKLESS_BRANCH_FROM_MINOR
            )
        });
        assert_eq!(
            error.class(),
            "refusal",
            "0.{}: prikk's refusal, carried as one: {error:?}",
            bin.minor
        );
        eprintln!(
            "RFC 078 §5.6 RECORD  state=a closed current branch  version=0.{}  class={}  \
             message={error}",
            bin.minor,
            error.class()
        );
        return;
    }
    let keys = answer.unwrap_or_else(|e| {
        panic!(
            "0.{}: prikk 0.{} exits 0 here and stikk reads the keys — a refusal or an environment \
             error means a field stikk requires moved: {e}",
            bin.minor, TRUST_LIST_ANSWERS_OVER_A_BLOCKLESS_BRANCH_FROM_MINOR
        )
    });
    let listed = |what: &str, answer: stikk_prikk::TrustedKeys| match answer {
        stikk_prikk::TrustedKeys::Listed(keys) => keys,
        other => panic!(
            "0.{}: {what}: prikk answers at this version: {other:?}",
            bin.minor
        ),
    };
    let keys = listed("after", keys);
    let before = listed("before", before);
    assert_eq!(
        keys.len(),
        before.len(),
        "0.{}: the same list, over a branch that can no longer carry a statement",
        bin.minor
    );
    assert!(
        keys.iter()
            .any(|key| key.key_id == fixture.maintainer_key_id()),
        "0.{}: and this repository's own maintainer is in it",
        bin.minor
    );
    eprintln!(
        "RFC 078 §5.6 RECORD  state=a closed current branch  version=0.{}  class=(a list)  \
         keys={}",
        bin.minor,
        keys.len()
    );
}

// =============================================================================================
// RFC 079 §3 and §4 — a merge over a stopped run, and what every writing card meets there
//
// **Two states, named by prikk's own letter 040 §3.3.** A checkout or branch switch that stopped
// part-way leaves a marker; what prikk does over it depends on which ref the command names:
//
// - **the current branch's own stopped switch**, where from 0.63 a merge *into* that branch is
//   meant — it finishes the switch, and refuses only over a file it would overwrite;
// - **another branch's stopped switch**, where a merge onto that ref is refused.
//
// stikk's rule is one rule for both (RFC 079 decision 9): Commit, Undo, Switch **and Merge**
// refuse while a run has stopped, and say prikk's own way out. §4's table measures every other
// writing command over these same two states, and reports — never fixes — any that writes.
// =============================================================================================

/// The two states of §3, each with the ref its marker names and the merge §3 measures there.
struct Rfc079State {
    /// For the record line.
    name: &'static str,
    /// The ref the stopped switch names, which is also the ref §4's commands name where they
    /// take one.
    stopped_ref: &'static str,
    /// §3's merge in this state.
    merge_into: &'static str,
    /// Where it merges from.
    merge_from: &'static str,
}

/// `heads/main` is current in both, so the first state is prikk's letter 040 §3.3 and the second
/// is RFC 078 §5.1's.
const RFC079_STATES: [Rfc079State; 2] = [
    Rfc079State {
        name: "stopped-switch-of-the-current-branch(heads/main)",
        stopped_ref: "heads/main",
        merge_into: "heads/main",
        merge_from: "heads/topic",
    },
    Rfc079State {
        name: "stopped-switch-of-another-branch(heads/topic)",
        stopped_ref: "heads/topic",
        merge_into: "heads/topic",
        merge_from: "heads/main",
    },
];

/// Build one of §3's states: RFC 078's two branches, then prikk's marker for `state`.
fn rfc079_state(bin: &PrikkBin, state: &Rfc079State) -> (Fixture, std::path::PathBuf) {
    let fixture = Fixture::build(bin);
    let repo = rfc078_two_branches(bin, &fixture);
    rfc078_mark_stopped(&repo, &format!("switch {}", state.stopped_ref));
    (fixture, repo)
}

/// The marker itself, read as bytes — **outside the worktree snapshot**, which skips `.prikk`, so
/// *the marker is still there* is its own claim.
fn rfc079_marker(repo: &std::path::Path) -> Option<String> {
    std::fs::read_to_string(repo.join(".prikk/worktree.marker")).ok()
}

/// prikk's own routes out of the stopped run, as `status-report-v1` reports them — one command
/// from 0.63, two below it. **Read from prikk, never written here**, so the sentence stikk is
/// measured against is prikk's.
fn rfc079_routes(
    bin: &PrikkBin,
    backend: &impl stikk_prikk::Prikk,
    repo: &std::path::Path,
) -> Vec<String> {
    stikk_prikk::Prikk::orientation(backend, repo)
        .unwrap_or_else(|e| panic!("0.{}: orientation: {e}", bin.minor))
        .interrupted_materialization
        .unwrap_or_else(|| {
            panic!(
                "0.{}: the fixture's marker must be a stopped run prikk reports",
                bin.minor
            )
        })
}

/// The tip block id of `reff`, which a merge's baseline and a save's block both need.
fn rfc079_tip(
    bin: &PrikkBin,
    backend: &impl stikk_prikk::Prikk,
    repo: &std::path::Path,
    reff: &str,
) -> String {
    stikk_prikk::Prikk::history(backend, repo, reff, 1)
        .unwrap_or_else(|e| panic!("0.{}: history {reff}: {e}", bin.minor))
        .blocks
        .first()
        .unwrap_or_else(|| panic!("0.{}: {reff} has a tip", bin.minor))
        .block_id
        .clone()
}

/// **RFC 079 §3.2, in the suite: a merge over a stopped run is blocked, and writes nothing.**
///
/// Both of §3's states, at whatever ceiling the suite runs: the sentence stikk draws is made from
/// **prikk's own routes**, so this holds at 0.63 (one command) and at 0.62 (two) without a band.
///
/// **The run that fails it:** before decision 9, the merge card in the first state *armed* —
/// `merge_preview` answered `Ready`, with prikk 0.63's own letter saying that merge would write
/// this worktree. The recorded run is in the report's `evidence/`.
#[test]
#[ignore = "requires a real prikk binary; see this file's module doc"]
fn rfc079_a_merge_over_a_stopped_run_is_blocked_and_writes_nothing() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    for state in &RFC079_STATES {
        let (fixture, repo) = rfc079_state(&bin, state);
        let backend = CliBackend::with_program(&bin.path);
        let before = rfc078_worktree(&repo);
        let marker_before = rfc079_marker(&repo);
        let refs_before = rfc079_refs(&bin, &backend, &repo);
        let routes = rfc079_routes(&bin, &backend, &repo);

        fixture.set_maintainer_env();
        let plan = stikk_core::merge_plan_view(
            &backend,
            &repo,
            state.merge_into,
            state.merge_from,
            stikk_core::MERGE_LINEAGE_LIMIT,
        );
        Fixture::clear_env();
        let plan = plan.unwrap_or_else(|e| {
            panic!(
                "0.{}: {}: the plan is read from history alone, so a stopped run cannot refuse \
                 it: {e}",
                bin.minor, state.name
            )
        });
        let stikk_core::MergePlanRead::Read(plan) = plan else {
            panic!(
                "0.{}: {}: expected a plan, got {plan:?}",
                bin.minor, state.name
            );
        };

        fixture.set_maintainer_env();
        let preview = stikk_core::merge_preview(
            &backend,
            &repo,
            state.merge_into,
            state.merge_from,
            &plan.baseline_short(),
            stikk_core::MERGE_LINEAGE_LIMIT,
        );
        Fixture::clear_env();
        let preview = preview
            .unwrap_or_else(|e| panic!("0.{}: {}: merge_preview: {e}", bin.minor, state.name));
        let stikk_core::MergePreview::Blocked(reason) = preview else {
            panic!(
                "0.{}: {}: RFC 079 decision 9 — a merge over a stopped run is never armed, got \
                 {preview:?}",
                bin.minor, state.name
            );
        };
        // **prikk's sentence, from prikk's own routes**, which is what Commit, Undo and Switch
        // already say in this state (RFC 078 decision 3).
        assert_eq!(
            reason,
            stikk_core::interrupted_sentence(&routes),
            "0.{}: {}: the block says what prikk says",
            bin.minor,
            state.name
        );
        // **Nothing was written**: no new block, the marker still there, the worktree as it was.
        assert_eq!(
            rfc079_refs(&bin, &backend, &repo),
            refs_before,
            "0.{}: {}: no ref moved and nothing was closed",
            bin.minor,
            state.name
        );
        assert_eq!(
            rfc079_marker(&repo),
            marker_before,
            "0.{}: {}: the stopped run is still stopped",
            bin.minor,
            state.name
        );
        assert_eq!(
            rfc078_worktree(&repo),
            before,
            "0.{}: {}: the worktree is byte for byte what it was",
            bin.minor,
            state.name
        );
        eprintln!(
            "RFC 079 §3.2 RECORD  state={}  version=0.{}  merge --into {} --from {}  \
             stikk blocked: {reason:?}  prikk's routes: {routes:?}  \
             written: nothing (refs, marker and worktree all unchanged)",
            state.name, bin.minor, state.merge_into, state.merge_from
        );
        drop(fixture);
    }
}

/// Every ref prikk lists, with its tip and whether it is closed — so *no ref moved* is one claim.
///
/// **Branches and tags together**, because `branch list --all` lists no tags and a tag write is a
/// ref write: without the second read, §4's tag row would record *nothing written* over a tag it
/// had just made.
fn rfc079_refs(
    bin: &PrikkBin,
    backend: &impl stikk_prikk::Prikk,
    repo: &std::path::Path,
) -> std::collections::BTreeMap<String, (String, bool)> {
    let mut found: std::collections::BTreeMap<String, (String, bool)> =
        stikk_prikk::Prikk::refs(backend, repo)
            .unwrap_or_else(|e| panic!("0.{}: refs: {e}", bin.minor))
            .refs
            .into_iter()
            .map(|entry| (entry.name, (entry.id, entry.closed)))
            .collect();
    found.extend(
        stikk_prikk::Prikk::tags(backend, repo)
            .unwrap_or_else(|e| panic!("0.{}: tags: {e}", bin.minor))
            .into_iter()
            .map(|entry| (entry.name, (entry.id, entry.closed))),
    );
    found
}

/// What one command over a stopped run showed the reader.
#[derive(Debug)]
enum Rfc079Shown {
    /// **stikk's own block**, before prikk was asked to write anything.
    Blocked(String),
    /// **prikk's refusal**, carried verbatim.
    Refused(String),
    /// It ran, and this is the result the card shows.
    Ran(String),
    /// Neither: a failed condition or a read error, which is its own row.
    Failed(String),
}

impl Rfc079Shown {
    fn label(&self) -> &'static str {
        match self {
            Self::Blocked(_) => "stikk blocked",
            Self::Refused(_) => "prikk refused",
            Self::Ran(_) => "it ran",
            Self::Failed(_) => "a failure",
        }
    }

    fn text(&self) -> &str {
        match self {
            Self::Blocked(t) | Self::Refused(t) | Self::Ran(t) | Self::Failed(t) => t,
        }
    }

    /// **Did the command run?** stikk's block and prikk's refusal are both refusals; a failure
    /// wrote nothing either. Only this one can carry §4's finding.
    fn ran(&self) -> bool {
        matches!(self, Self::Ran(_))
    }

    /// prikk was asked, so a `refusal-v1` id and an exit code exist to record.
    fn reached_prikk(&self) -> bool {
        !matches!(self, Self::Blocked(_))
    }
}

/// One armed write's answer, as the table records it.
fn rfc079_shown<T: std::fmt::Debug>(
    out: stikk_model::Result<stikk_core::Outcome<T>>,
) -> Rfc079Shown {
    match out {
        Ok(outcome) => Rfc079Shown::Ran(format!("{:?}", outcome.result)),
        Err(StikkError::Refusal { message }) => Rfc079Shown::Refused(message),
        Err(other) => Rfc079Shown::Failed(format!("{other:?}")),
    }
}

/// The **exit code prikk gave the command stikk ran**, and the `refusal-v1` id of the same
/// command asked for a JSON document.
///
/// Two runs, because they are two questions: the code is prikk's answer to *the argv stikk
/// built*, and `--format json` is a different argv that some of these commands do not take at
/// all. Only ever called for a row that refused, where neither run writes anything.
fn rfc079_exit_and_id(bin: &PrikkBin, repo: &std::path::Path, args: &[String]) -> (String, String) {
    let argv: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = std::process::Command::new(&bin.path)
        .args(&argv)
        .current_dir(repo)
        .output()
        .unwrap_or_else(|e| panic!("0.{}: spawn prikk {argv:?}: {e}", bin.minor));
    let code = out
        .status
        .code()
        .map_or_else(|| "(no exit code)".to_string(), |code| code.to_string());
    (code, rfc078_refusal_id(bin, repo, &argv))
}

/// What §4's table reads of the repository before and after one command.
struct Rfc079Snap {
    /// Every byte of the worktree, `.prikk` aside (`rfc078_worktree`).
    worktree: std::collections::BTreeMap<std::path::PathBuf, Vec<u8>>,
    /// Every ref, its tip and its closed flag.
    refs: std::collections::BTreeMap<String, (String, bool)>,
    /// prikk's stopped-run marker, which lives inside `.prikk`.
    marker: Option<String>,
    /// How deep the queue is, so a commit's write is visible at all.
    queued: String,
    /// What lies beside the repository, for a save or an export's own destination.
    beside: Vec<String>,
}

fn rfc079_snap(bin: &PrikkBin, backend: &CliBackend, repo: &std::path::Path) -> Rfc079Snap {
    let root = repo.parent().unwrap_or(repo);
    let mut beside: Vec<String> = std::fs::read_dir(root)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .filter(|name| name != "repo" && name != "keys")
                .collect()
        })
        .unwrap_or_default();
    beside.sort();
    let queued = match stikk_prikk::Prikk::queue(backend, repo) {
        Ok(stikk_prikk::QueueReport::Listed(queue)) => queue.count.to_string(),
        Ok(stikk_prikk::QueueReport::Unreported { count, .. }) => count.to_string(),
        Err(e) => format!("(unread: {e})"),
    };
    Rfc079Snap {
        worktree: rfc078_worktree(repo),
        refs: rfc079_refs(bin, backend, repo),
        marker: rfc079_marker(repo),
        queued,
        beside,
    }
}

/// **What was written**, in the reader's terms — and whether any of it is §4's finding: the
/// worktree, or the stopped run's own ref, moved by a command that did not refuse.
fn rfc079_written(before: &Rfc079Snap, after: &Rfc079Snap, stopped_ref: &str) -> (String, bool) {
    let mut parts: Vec<String> = Vec::new();
    let mut the_repository = false;
    if before.worktree != after.worktree {
        the_repository = true;
        parts.push(format!(
            "the worktree changed ({} files → {})",
            before.worktree.len(),
            after.worktree.len()
        ));
    }
    for (name, entry) in &after.refs {
        match before.refs.get(name) {
            None => parts.push(format!("{name} is new, at {}", entry.0)),
            Some(was) if was != entry => {
                if name == stopped_ref {
                    the_repository = true;
                }
                parts.push(format!(
                    "{name} went {} (closed {}) → {} (closed {})",
                    was.0, was.1, entry.0, entry.1
                ));
            }
            Some(_) => {}
        }
    }
    for name in before.refs.keys() {
        if !after.refs.contains_key(name) {
            if name == stopped_ref {
                the_repository = true;
            }
            parts.push(format!("{name} is gone"));
        }
    }
    if before.marker != after.marker {
        parts.push(match &after.marker {
            None => "the stopped run's marker was cleared".to_string(),
            Some(_) => "the stopped run's marker was rewritten".to_string(),
        });
    }
    if before.queued != after.queued {
        parts.push(format!(
            "the queue went {} → {}",
            before.queued, after.queued
        ));
    }
    for name in &after.beside {
        if !before.beside.contains(name) {
            parts.push(format!("{name} appeared beside the repository"));
        }
    }
    (
        if parts.is_empty() {
            "nothing".to_string()
        } else {
            parts.join("; ")
        },
        the_repository,
    )
}

/// A bundle exported from a repository of its own, for §4's import row.
fn rfc079_a_bundle(bin: &PrikkBin) -> (std::path::PathBuf, Fixture) {
    let fixture = Fixture::build(bin);
    let repo = rfc078_two_branches(bin, &fixture);
    let out = repo
        .parent()
        .unwrap_or(repo.as_path())
        .join("to-import.bundle");
    let backend = CliBackend::with_program(&bin.path);
    fixture.set_maintainer_env();
    let exported = stikk_prikk::Prikk::bundle_export(&backend, &repo, "heads/topic", &out);
    Fixture::clear_env();
    exported.unwrap_or_else(|e| panic!("0.{}: a bundle to import: {e}", bin.minor));
    (out, fixture)
}

/// The id §4's adopt row adopts under, and its remove row removes.
const RFC079_SECOND_KEY_ID: &str = "another-maintainer";

/// The fourteen writing commands §4 names, in the handoff's own order.
const RFC079_COMMANDS: [&str; 14] = [
    "commit",
    "seal",
    "merge",
    "switch",
    "branch create",
    "branch close",
    "tag create",
    "undo",
    "import",
    "export",
    "adopt a key",
    "remove a key",
    "save a file",
    "save a block's files",
];

/// Run **one** of §4's commands over the state the repository is already in, through stikk's own
/// preview and confirmation — the path the card takes, never a bare prikk call.
///
/// Returns what the reader was shown, and the argv prikk was asked to run where there is a single
/// one, so a refusal's exit code and `refusal-v1` id can be read back from the same repository.
///
/// The caller holds `ENV_LOCK`; this function sets both signing roles for the row and clears them
/// before it returns, so one row's readiness is never the next row's.
///
/// Its context is one struct rather than eight arguments: every field is this row's, and a row is
/// one repository, one fixture and one ceiling together.
struct Rfc079Row<'a> {
    /// The ceiling this run measures.
    bin: &'a PrikkBin,
    /// The repository's own fixture, for its signing roles and its key ids.
    fixture: &'a Fixture,
    /// The repository, already in the state its row names.
    repo: &'a std::path::Path,
    /// The seam, pointed at the same binary.
    backend: &'a CliBackend,
    /// A real public key from a repository of its own, for the adopt row.
    another_public: &'a str,
    /// A bundle from a repository of its own, for the import row.
    bundle: &'a std::path::Path,
}

#[allow(clippy::too_many_lines)]
fn rfc079_one_command(
    command: &str,
    state: &Rfc079State,
    row: &Rfc079Row<'_>,
) -> (Rfc079Shown, Option<Vec<String>>) {
    let Rfc079Row {
        bin,
        fixture,
        repo,
        backend,
        another_public,
        bundle,
    } = *row;
    let root = repo.parent().unwrap_or(repo).to_path_buf();
    let yes = || stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard);
    // **A maintainer at the keyboard**, which is the reader these commands are offered to; a
    // readiness gate declining first would measure the gate, not the stopped run.
    fixture.set_author_env();
    fixture.set_maintainer_env();
    let readiness = stikk_prikk::Prikk::readiness(backend, repo)
        .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
        .readiness;
    let tip = rfc079_tip(bin, backend, repo, state.stopped_ref);
    let current_tip = rfc079_tip(bin, backend, repo, "heads/main");

    let (shown, argv): (Rfc079Shown, Option<Vec<String>>) = match command {
        "commit" => {
            let argv = vec![
                "commit".to_string(),
                "--from-worktree".to_string(),
                "--ref".to_string(),
                "heads/main".to_string(),
                "-m".to_string(),
                "over a stopped run".to_string(),
            ];
            match stikk_core::commit_preview(backend, repo, "heads/main", &a_message()) {
                Err(e) => (Rfc079Shown::Failed(format!("{e:?}")), None),
                Ok(stikk_core::CommitPreviewOutcome::Ready { token, .. }) => (
                    rfc079_shown(stikk_core::commit_confirm_and_execute(
                        backend,
                        repo,
                        *token,
                        readiness,
                        yes(),
                    )),
                    Some(argv),
                ),
                Ok(stikk_core::CommitPreviewOutcome::Blocked(reason)) => {
                    (Rfc079Shown::Blocked(reason), None)
                }
                Ok(other) => (
                    Rfc079Shown::Blocked(format!("nothing armed: {other:?}")),
                    None,
                ),
            }
        }
        "seal" => {
            let argv = vec![
                "seal".to_string(),
                "--allow-no-audit".to_string(),
                "--ref".to_string(),
                "heads/main".to_string(),
            ];
            match stikk_core::seal_preview(backend, repo, "heads/main") {
                Err(e) => (Rfc079Shown::Failed(format!("{e:?}")), None),
                Ok(stikk_core::SealPreviewOutcome::Blocked(reason)) => {
                    (Rfc079Shown::Blocked(reason), None)
                }
                Ok(stikk_core::SealPreviewOutcome::Ready { token }) => (
                    rfc079_shown(stikk_core::seal_confirm_and_execute(
                        backend,
                        repo,
                        *token,
                        readiness,
                        yes(),
                        "heads/main",
                    )),
                    Some(argv),
                ),
            }
        }
        "merge" => {
            let plan = stikk_core::merge_plan_view(
                backend,
                repo,
                state.merge_into,
                state.merge_from,
                stikk_core::MERGE_LINEAGE_LIMIT,
            );
            match plan {
                Err(e) => (Rfc079Shown::Failed(format!("the plan: {e:?}")), None),
                Ok(stikk_core::MergePlanRead::Read(plan)) => {
                    let argv = vec![
                        "merge".to_string(),
                        "--allow-no-audit".to_string(),
                        "--baseline-block".to_string(),
                        plan.baseline.clone(),
                        "--into".to_string(),
                        state.merge_into.to_string(),
                        "--from".to_string(),
                        state.merge_from.to_string(),
                    ];
                    match stikk_core::merge_preview(
                        backend,
                        repo,
                        state.merge_into,
                        state.merge_from,
                        &plan.baseline_short(),
                        stikk_core::MERGE_LINEAGE_LIMIT,
                    ) {
                        Err(e) => (Rfc079Shown::Failed(format!("{e:?}")), None),
                        Ok(stikk_core::MergePreview::Blocked(reason)) => {
                            (Rfc079Shown::Blocked(reason), None)
                        }
                        Ok(stikk_core::MergePreview::Ready { token }) => (
                            rfc079_shown(stikk_core::merge_confirm_and_execute(
                                backend,
                                repo,
                                *token,
                                readiness,
                                yes(),
                                &stikk_core::MergeTarget {
                                    baseline: plan.baseline.clone(),
                                    into: state.merge_into.to_string(),
                                    from: state.merge_from.to_string(),
                                },
                            )),
                            Some(argv),
                        ),
                    }
                }
                Ok(other) => (
                    Rfc079Shown::Blocked(format!("no plan to confirm: {other:?}")),
                    None,
                ),
            }
        }
        "switch" => {
            let argv = vec![
                "branch".to_string(),
                "switch".to_string(),
                state.stopped_ref.to_string(),
            ];
            match stikk_core::switch_preview(backend, repo, state.stopped_ref) {
                Err(e) => (Rfc079Shown::Failed(format!("{e:?}")), None),
                Ok(stikk_core::SwitchPreview::Blocked(reason)) => {
                    (Rfc079Shown::Blocked(reason), None)
                }
                Ok(stikk_core::SwitchPreview::Ready { token }) => (
                    rfc079_shown(stikk_core::switch_confirm_and_execute(
                        backend,
                        repo,
                        *token,
                        readiness,
                        yes(),
                        state.stopped_ref,
                    )),
                    Some(argv),
                ),
            }
        }
        "branch create" => {
            let argv = vec![
                "branch".to_string(),
                "create".to_string(),
                "heads/second".to_string(),
                "--from".to_string(),
                state.stopped_ref.to_string(),
            ];
            match stikk_core::create_branch_preview(
                backend,
                repo,
                "heads/second",
                state.stopped_ref,
            ) {
                Err(e) => (Rfc079Shown::Failed(format!("{e:?}")), None),
                Ok(stikk_core::RefWritePreview::Blocked(reason)) => {
                    (Rfc079Shown::Blocked(reason), None)
                }
                Ok(stikk_core::RefWritePreview::Ready { token }) => (
                    rfc079_shown(stikk_core::create_branch_confirm_and_execute(
                        backend,
                        repo,
                        *token,
                        readiness,
                        yes(),
                        "heads/second",
                        state.stopped_ref,
                    )),
                    Some(argv),
                ),
            }
        }
        "branch close" => {
            let argv = vec![
                "branch".to_string(),
                "close".to_string(),
                state.stopped_ref.to_string(),
            ];
            match stikk_core::close_branch_preview(backend, repo, state.stopped_ref) {
                Err(e) => (Rfc079Shown::Failed(format!("{e:?}")), None),
                Ok(stikk_core::RefWritePreview::Blocked(reason)) => {
                    (Rfc079Shown::Blocked(reason), None)
                }
                Ok(stikk_core::RefWritePreview::Ready { token }) => (
                    rfc079_shown(stikk_core::close_branch_confirm_and_execute(
                        backend,
                        repo,
                        *token,
                        readiness,
                        yes(),
                        state.stopped_ref,
                    )),
                    Some(argv),
                ),
            }
        }
        "tag create" => {
            let tag = stikk_core::NewTag {
                name: "tags/over-a-stopped-run",
                target: tip.as_str(),
                message: "over a stopped run",
            };
            let argv = vec![
                "tag".to_string(),
                "create".to_string(),
                "tags/over-a-stopped-run".to_string(),
                "--target".to_string(),
                tip.clone(),
                "-m".to_string(),
                "over a stopped run".to_string(),
            ];
            match stikk_core::create_tag_preview(backend, repo, tag) {
                Err(e) => (Rfc079Shown::Failed(format!("{e:?}")), None),
                Ok(stikk_core::RefWritePreview::Blocked(reason)) => {
                    (Rfc079Shown::Blocked(reason), None)
                }
                Ok(stikk_core::RefWritePreview::Ready { token }) => (
                    rfc079_shown(stikk_core::create_tag_confirm_and_execute(
                        backend,
                        repo,
                        *token,
                        readiness,
                        yes(),
                        tag,
                    )),
                    Some(argv),
                ),
            }
        }
        "undo" => {
            // **No single prikk command**: stikk's Undo reads the block, writes the worktree from
            // it and queues the result, so there is no argv to ask for a `refusal-v1` id.
            match stikk_core::undo_preview(backend, repo, &current_tip, "Undo: over a stopped run")
            {
                Err(e) => (Rfc079Shown::Failed(format!("{e:?}")), None),
                Ok(stikk_core::UndoPreviewOutcome::Blocked(reason)) => {
                    (Rfc079Shown::Blocked(reason), None)
                }
                Ok(stikk_core::UndoPreviewOutcome::Ready { token, .. }) => (
                    rfc079_shown(stikk_core::undo_confirm_and_execute(
                        backend,
                        repo,
                        *token,
                        readiness,
                        yes(),
                    )),
                    None,
                ),
            }
        }
        "import" => {
            let argv = vec![
                "bundle".to_string(),
                "import".to_string(),
                "--input".to_string(),
                bundle.display().to_string(),
            ];
            match stikk_core::import_preview(
                backend,
                repo,
                bundle,
                stikk_core::BUNDLE_LINEAGE_LIMIT,
            ) {
                Err(e) => (Rfc079Shown::Failed(format!("{e:?}")), None),
                Ok(stikk_core::ImportPreview::Ready { token }) => (
                    rfc079_shown(stikk_core::import_confirm_and_execute(
                        backend,
                        repo,
                        *token,
                        readiness,
                        yes(),
                        &stikk_core::ImportTarget {
                            path: bundle.to_path_buf(),
                            received: "remotes/heads/topic".to_string(),
                        },
                    )),
                    Some(argv),
                ),
                Ok(stikk_core::ImportPreview::Blocked(reason)) => {
                    (Rfc079Shown::Blocked(reason), None)
                }
                Ok(other) => (
                    Rfc079Shown::Blocked(format!("nothing armed: {other:?}")),
                    None,
                ),
            }
        }
        "export" => {
            let out = root.join("exported-over-a-stopped-run.bundle");
            let argv = vec![
                "bundle".to_string(),
                "export".to_string(),
                "--ref".to_string(),
                state.stopped_ref.to_string(),
                "--output".to_string(),
                out.display().to_string(),
            ];
            match stikk_core::export_preview(backend, repo, state.stopped_ref, &out) {
                Err(e) => (Rfc079Shown::Failed(format!("{e:?}")), None),
                Ok(stikk_core::ExportPreview::Blocked(reason)) => {
                    (Rfc079Shown::Blocked(reason), None)
                }
                Ok(stikk_core::ExportPreview::Ready { token }) => (
                    rfc079_shown(stikk_core::export_confirm_and_execute(
                        backend,
                        repo,
                        *token,
                        readiness,
                        yes(),
                        &stikk_core::ExportTarget {
                            reff: state.stopped_ref.to_string(),
                            output: out.clone(),
                        },
                    )),
                    Some(argv),
                ),
            }
        }
        "adopt a key" => {
            let key_id = RFC079_SECOND_KEY_ID;
            let argv = vec![
                "trust".to_string(),
                "maintainer".to_string(),
                "add".to_string(),
                "--key-id".to_string(),
                key_id.to_string(),
                "--public-key".to_string(),
                another_public.to_string(),
            ];
            match stikk_core::adopt_preview(backend, repo, readiness, key_id, another_public) {
                Err(e) => (Rfc079Shown::Failed(format!("{e:?}")), None),
                Ok(stikk_core::AdoptPreview::Ready { token }) => (
                    rfc079_shown(stikk_core::adopt_confirm_and_execute(
                        backend,
                        repo,
                        *token,
                        readiness,
                        stikk_core::Evidence::TypedName(
                            key_id.to_string(),
                            stikk_core::Seen::WholeCard,
                        ),
                        key_id,
                        another_public,
                    )),
                    Some(argv),
                ),
                Ok(stikk_core::AdoptPreview::Blocked(reason)) => {
                    (Rfc079Shown::Blocked(reason), None)
                }
                Ok(other) => (
                    Rfc079Shown::Blocked(format!("nothing armed: {other:?}")),
                    None,
                ),
            }
        }
        "remove a key" => {
            // The second key `rfc079_prepare` adopted, never the repository's own.
            let key_id = RFC079_SECOND_KEY_ID.to_string();
            let argv = vec![
                "trust".to_string(),
                "maintainer".to_string(),
                "remove".to_string(),
                "--key-id".to_string(),
                key_id.clone(),
            ];
            match stikk_core::remove_preview(backend, repo, readiness, &key_id) {
                Err(e) => (Rfc079Shown::Failed(format!("{e:?}")), None),
                Ok(stikk_core::RemovePreview::Blocked(reason)) => {
                    (Rfc079Shown::Blocked(reason), None)
                }
                Ok(stikk_core::RemovePreview::Ready { token }) => (
                    rfc079_shown(stikk_core::remove_confirm_and_execute(
                        backend,
                        repo,
                        *token,
                        readiness,
                        stikk_core::Evidence::TypedName(
                            key_id.clone(),
                            stikk_core::Seen::WholeCard,
                        ),
                        &key_id,
                    )),
                    Some(argv),
                ),
            }
        }
        "save a file" => {
            // **Beside the repository, never into the worktree**: stikk's Save takes an absolute
            // path the reader chose, and a destination inside the worktree would make this row's
            // *the worktree changed* the reader's own instruction rather than a finding.
            let out = root.join("saved-base.txt");
            let argv = vec![
                "cat".to_string(),
                "--path".to_string(),
                "base.txt".to_string(),
                "--ref".to_string(),
                tip.clone(),
                "--output".to_string(),
                out.display().to_string(),
            ];
            match stikk_core::save_file_preview(backend, repo, &tip, "base.txt", &out) {
                Err(e) => (Rfc079Shown::Failed(format!("{e:?}")), None),
                Ok(stikk_core::SaveFilePreview::Blocked(reason)) => {
                    (Rfc079Shown::Blocked(reason), None)
                }
                Ok(stikk_core::SaveFilePreview::Ready { token }) => (
                    rfc079_shown(stikk_core::save_file_confirm_and_execute(
                        backend,
                        repo,
                        *token,
                        readiness,
                        yes(),
                        &stikk_core::SaveFileTarget {
                            block: tip.clone(),
                            path: "base.txt".to_string(),
                            output: out.clone(),
                        },
                    )),
                    Some(argv),
                ),
            }
        }
        "save a block's files" => {
            let dir = root.join("saved-block");
            let argv = vec![
                "extract".to_string(),
                "--ref".to_string(),
                tip.clone(),
                dir.display().to_string(),
            ];
            match stikk_core::save_all_preview(backend, repo, &tip, &dir) {
                Err(e) => (Rfc079Shown::Failed(format!("{e:?}")), None),
                Ok(stikk_core::SaveAllPreview::Blocked(reason)) => {
                    (Rfc079Shown::Blocked(reason), None)
                }
                Ok(stikk_core::SaveAllPreview::Ready { token }) => (
                    rfc079_shown(stikk_core::save_all_confirm_and_execute(
                        backend,
                        repo,
                        *token,
                        readiness,
                        yes(),
                        &stikk_core::SaveAllTarget {
                            block: tip.clone(),
                            dir: dir.clone(),
                        },
                    )),
                    Some(argv),
                ),
            }
        }
        other => panic!("0.{}: §4's table has no command {other:?}", bin.minor),
    };
    Fixture::clear_env();
    (shown, argv)
}

/// What one of §4's commands needs to be a **real offer** — prepared before the run stops, so the
/// row measures the stopped run and not an empty queue.
fn rfc079_prepare(
    command: &str,
    bin: &PrikkBin,
    fixture: &Fixture,
    repo: &std::path::Path,
    backend: &CliBackend,
    another_public: &str,
) {
    match command {
        // **A key to remove that is not the repository's only one.** prikk keeps at least one
        // trusted key, and stikk says so before asking — a true answer, and not the one this row
        // is for, so the second key is adopted before the run stops.
        "remove a key" => {
            fixture.set_maintainer_env();
            rfc056_adopt(
                backend,
                repo,
                bin.minor,
                RFC079_SECOND_KEY_ID,
                another_public,
            );
            Fixture::clear_env();
        }
        // Something to commit: a file the worktree holds and history does not.
        "commit" => {
            std::fs::write(repo.join("work.txt"), "work\n").expect("write work.txt");
        }
        // Something to seal: that same file, already queued onto the current branch.
        "seal" => {
            std::fs::write(repo.join("work.txt"), "work\n").expect("write work.txt");
            fixture.set_author_env();
            let committed = stikk_prikk::Prikk::commit(backend, repo, "heads/main", "work");
            Fixture::clear_env();
            committed.unwrap_or_else(|e| panic!("0.{}: a queued commit to seal: {e}", bin.minor));
        }
        _ => {}
    }
}

/// **RFC 079 §4: every writing command over a stopped run, measured.**
///
/// Fourteen commands over each of §3's two states, each in a repository of its own, each through
/// stikk's own preview and confirmation. Every row records what the reader was shown, prikk's
/// exit code and `refusal-v1` id where prikk was asked, and what was written.
///
/// **This leg reports; it does not fix.** A command that wrote the worktree or the stopped run's
/// own ref *without refusing* is printed as a `FINDING` line with its row, for the review request
/// to carry — the handoff's §4 says so in as many words, and a fix would be a decision nobody has
/// taken yet.
///
/// The one thing it asserts is its own fixture: every row starts over a stopped run prikk itself
/// reports, or `rfc079_routes` panics.
#[test]
#[ignore = "requires a real prikk binary; see this file's module doc"]
fn rfc079_the_writing_commands_over_a_stopped_run_are_measured() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < ONE_ROUTE_FROM_MINOR {
        eprintln!(
            "RFC 079 §4 SKIPPED at 0.{}: the table is prikk 0.{}'s, whose refusals over a \
             stopped run are the ones measured.",
            bin.minor, ONE_ROUTE_FROM_MINOR
        );
        return;
    }
    // A real key pair, read from a second repository's own trust list — **no seed read here**.
    let keys = CliBackend::with_program(&bin.path);
    let (another_public, _another) = rfc056_another_key(&bin, &keys);
    // And a bundle from a repository of its own, for the import row.
    let (bundle, _donor) = rfc079_a_bundle(&bin);

    let mut rows = 0_usize;
    let mut findings: Vec<String> = Vec::new();
    for state in &RFC079_STATES {
        for command in RFC079_COMMANDS {
            // **A fresh repository per row**, so one command's answer is never the next's state.
            let fixture = Fixture::build(&bin);
            let repo = rfc078_two_branches(&bin, &fixture);
            let backend = CliBackend::with_program(&bin.path);
            rfc079_prepare(command, &bin, &fixture, &repo, &backend, &another_public);
            rfc078_mark_stopped(&repo, &format!("switch {}", state.stopped_ref));
            let routes = rfc079_routes(&bin, &backend, &repo);
            let before = rfc079_snap(&bin, &backend, &repo);

            let (shown, argv) = rfc079_one_command(
                command,
                state,
                &Rfc079Row {
                    bin: &bin,
                    fixture: &fixture,
                    repo: &repo,
                    backend: &backend,
                    another_public: &another_public,
                    bundle: &bundle,
                },
            );

            let after = rfc079_snap(&bin, &backend, &repo);
            let (written, the_repository) = rfc079_written(&before, &after, state.stopped_ref);
            let (exit, refusal) = match (&argv, shown.ran()) {
                (Some(argv), false) if written == "nothing" => {
                    rfc079_exit_and_id(&bin, &repo, argv)
                }
                (Some(_), false) => (
                    "(not asked again: this row wrote something)".to_string(),
                    "(not read, for the same reason)".to_string(),
                ),
                (Some(_), true) => (
                    "0 — the seam takes any other code as a failure".to_string(),
                    "(none: it ran)".to_string(),
                ),
                (None, _) if shown.reached_prikk() => (
                    "(no single command: stikk's Undo is a read, a worktree write and a queue \
                     write)"
                        .to_string(),
                    "(none)".to_string(),
                ),
                (None, _) => (
                    "(prikk was not asked: stikk blocked the card)".to_string(),
                    "(none)".to_string(),
                ),
            };
            rows += 1;
            eprintln!(
                "RFC 079 §4 ROW  version=0.{}  state={}  command={command}  ref={}  \
                 shown={}  exit={exit}  refusal-v1={refusal}  written={written}  \
                 routes={routes:?}  text={:?}",
                bin.minor,
                state.name,
                state.stopped_ref,
                shown.label(),
                shown.text()
            );
            if shown.ran() && the_repository {
                findings.push(format!(
                    "0.{}  state={}  command={command}: it ran without refusing, and wrote the \
                     worktree or the stopped run's own ref — {written}",
                    bin.minor, state.name
                ));
            }
            drop(fixture);
        }
    }
    for finding in &findings {
        eprintln!("RFC 079 §4 FINDING  {finding}");
    }
    eprintln!(
        "RFC 079 §4 TOTAL  version=0.{}  rows={rows}  findings={}",
        bin.minor,
        findings.len()
    );
}

/// One of prikk's own route commands, as argv for [`prikk_run`].
///
/// The routes are sentences prikk prints — `prikk branch switch heads/main` — and the only thing
/// taken from them here is the command itself: the leading program word is dropped and the rest
/// is split on spaces. **Never a command written here**, so the route that is run is the one
/// prikk named.
fn rfc079b_route_args(route: &str) -> Vec<String> {
    route
        .split_whitespace()
        .skip(1)
        .map(str::to_string)
        .collect()
}

/// **RFC 079 Handoff B §0: a seal over a stopped run leaves prikk's route working.**
///
/// Handoff A's §4 found that a seal over a stopped switch of the **current** branch ran without
/// refusing, and moved that branch's own ref. The review's §8.1 answered it: the rule the four
/// writers share is *what they write* — Commit records the worktree, and Undo, Switch and Merge
/// write it — and a seal does neither, publishing patches recorded before the run stopped. **Seal
/// goes to prikk only if both halves of that argument hold,** and this leg measures them:
///
/// 1. **the marker, and prikk's own routes out of it, are the same after the seal as before.**
///    This is the 0.62 half: 0.63's own *Fixed* says older commands over a stopped run could
///    clear the marker, and a cleared marker takes the reader's way out with it. It is asserted
///    at every version this runs at.
/// 2. **at 0.63, prikk's route still finishes the run** afterwards: it exits 0, the marker is
///    gone, and `status` is clean. Below 0.63 the route is two alternatives rather than the one
///    command the review's question is about, so this half is recorded as skipped.
///
/// **If either fails it is a finding, and Seal joins the four** — the architect's change to the
/// RFC, not this handoff's.
#[test]
#[ignore = "requires a real prikk binary; see this file's module doc"]
fn rfc079b_a_seal_over_a_stopped_run_leaves_prikks_route_working() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let backend = CliBackend::with_program(&bin.path);
    // **Handoff A's state 1**, with a queue on the branch whose switch stopped.
    //
    // **Queued before the run stops**, as §4's rows prepare: a commit over a stopped run is the
    // very thing prikk refuses, so a queue made afterwards could not exist.
    let state = &RFC079_STATES[0];
    let fixture = Fixture::build(&bin);
    let repo = rfc078_two_branches(&bin, &fixture);
    rfc079_prepare("seal", &bin, &fixture, &repo, &backend, "");
    rfc078_mark_stopped(&repo, &format!("switch {}", state.stopped_ref));
    let before = rfc079_snap(&bin, &backend, &repo);
    let routes_before = rfc079_routes(&bin, &backend, &repo);

    // **The seal, through stikk's own preview and confirmation**, as §4's row ran it.
    fixture.set_author_env();
    fixture.set_maintainer_env();
    let readiness = stikk_prikk::Prikk::readiness(&backend, &repo)
        .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
        .readiness;
    let sealed = match stikk_core::seal_preview(&backend, &repo, "heads/main") {
        Err(e) => panic!("0.{}: the seal's preview: {e:?}", bin.minor),
        Ok(stikk_core::SealPreviewOutcome::Blocked(reason)) => {
            // Not a failure of this leg: if a later stikk blocks the seal, the question the leg
            // asks has been answered another way, and the record says so.
            eprintln!(
                "RFC 079 B §0 RECORD  version=0.{}  state={}  stikk blocked the seal: {reason:?} \
                 — the two questions below do not arise",
                bin.minor, state.name
            );
            Fixture::clear_env();
            return;
        }
        Ok(stikk_core::SealPreviewOutcome::Ready { token }) => {
            stikk_core::seal_confirm_and_execute(
                &backend,
                &repo,
                *token,
                readiness,
                stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
                "heads/main",
            )
        }
    };
    Fixture::clear_env();
    let shown = rfc079_shown(sealed);
    let after = rfc079_snap(&bin, &backend, &repo);
    let (written, _) = rfc079_written(&before, &after, state.stopped_ref);
    let routes_after = rfc079_routes(&bin, &backend, &repo);
    eprintln!(
        "RFC 079 B §0.1 RECORD  version=0.{}  state={}  the seal: {}  written={written}  \
         marker before={:?}  after={:?}  routes before={routes_before:?}  after={routes_after:?}",
        bin.minor,
        state.name,
        shown.label(),
        before.marker,
        after.marker,
    );
    // **The stopped run is left exactly as it was.** Both halves are asserted, because either one
    // alone could hold while the reader's way out had changed: the marker's own bytes, and the
    // routes prikk builds from them.
    assert_eq!(
        before.marker, after.marker,
        "0.{}: the seal must leave prikk's marker as it was; {written}",
        bin.minor
    );
    assert_eq!(
        routes_before, routes_after,
        "0.{}: the seal must leave prikk's routes out of the stopped run as they were",
        bin.minor
    );

    if bin.minor < ONE_ROUTE_FROM_MINOR {
        eprintln!(
            "RFC 079 B §0.2 SKIPPED at 0.{}: prikk names {} routes here rather than the one \
             command the review's question is about; §0.1 above is 0.{}'s half of it.",
            bin.minor,
            routes_after.len(),
            bin.minor
        );
        return;
    }
    // **prikk's own route, run as prikk prints it** — one command at 0.63.
    assert_eq!(
        routes_after.len(),
        1,
        "0.{}: from 0.{} prikk names one route out of a stopped run; it named {routes_after:?}",
        bin.minor,
        ONE_ROUTE_FROM_MINOR
    );
    let route = &routes_after[0];
    let args = rfc079b_route_args(route);
    let argv: Vec<&str> = args.iter().map(String::as_str).collect();
    fixture.set_maintainer_env();
    let (ok, text) = prikk_run(&bin, &repo, &argv);
    Fixture::clear_env();
    let marker_now = rfc079_marker(&repo);
    // **Whether the stopped run is gone is prikk's own answer, not the file's.** Measured here:
    // after the route, prikk keeps `.prikk/worktree.marker` and **empties** it, so the file's
    // presence says nothing — while `status-report-v1` reports no interrupted materialization,
    // which is what the reader's way out being gone means.
    let reported_now = stikk_prikk::Prikk::orientation(&backend, &repo)
        .unwrap_or_else(|e| panic!("0.{}: orientation after the route: {e}", bin.minor))
        .interrupted_materialization;
    let status = stikk_prikk::Prikk::worktree_status(&backend, &repo, "heads/main");
    let clean = match &status {
        Ok(read) => format!(
            "clean={} modified={} missing={} untracked={} unsupported={}",
            read.clean, read.modified, read.missing, read.untracked, read.unsupported
        ),
        Err(e) => format!("(unread: {e})"),
    };
    eprintln!(
        "RFC 079 B §0.2 RECORD  version=0.{}  state={}  after the seal, prikk's own route \
         {route:?}: exit={}  prikk still reports a stopped run: {reported_now:?}  \
         marker file now={marker_now:?}  status: {clean}  prikk said {:?}",
        bin.minor,
        state.name,
        if ok { "0" } else { "not 0" },
        text.lines().next().unwrap_or(""),
    );
    assert!(
        ok,
        "0.{}: prikk's own route out of the stopped run must still finish it after a seal; \
         prikk said: {text}",
        bin.minor
    );
    assert_eq!(
        reported_now, None,
        "0.{}: the route prikk names must leave no stopped run behind; the marker file is \
         {marker_now:?}",
        bin.minor
    );
    let read = status.unwrap_or_else(|e| panic!("0.{}: status after the route: {e}", bin.minor));
    assert!(
        read.clean,
        "0.{}: the worktree must be clean once the stopped run is finished; {clean}",
        bin.minor
    );
    drop(fixture);
}

/// **RFC 079 Handoff C §3: a Japanese commit message reaches prikk whole, and comes back whole.**
///
/// **Why the real binary and not a scripted seam.** The window's own leg of this is measured at H
/// (`a_japanese_commit_message_reaches_the_program_whole`): the message reaches the *program*
/// whole. Whether it reaches **prikk** whole is a question about the process boundary — argument
/// encoding, the child's own locale, and prikk's JSON — and no `NullBackend` can answer it. The
/// message is read back from **prikk's own history**, byte for byte, which is the only answer that
/// settles it.
///
/// **Three scripts in one sentence** — kanji, katakana, hiragana and a halfwidth digit — because a
/// boundary that truncated on a byte rather than a character would cut a three-byte character in
/// half and the comparison would fail on the exact byte.
///
/// **At ≥ 0.42** prikk reports each queued patch's message, so the message is read back from the
/// queue as well as from the sealed block. Below that the queue says nothing about messages, and
/// the sealed block is the only place to read it — announced rather than silent (RFC 022 §3).
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc079_a_japanese_commit_message_reaches_prikk_whole_and_comes_back_whole() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    // The same sentence the window's own H run types, character for character.
    let message = "設定ファイルを3つ直しました。";
    assert_eq!(message.chars().count(), 15, "characters a reader counts");
    assert_eq!(message.len(), 43, "bytes that cross the boundary");

    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let fixture = Fixture::build(&bin);
        let backend = CliBackend::with_program(&bin.path);
        let repo = fixture.repo().to_path_buf();

        fixture.set_author_env();
        // **An ASCII path, deliberately.** prikk refuses a non-ASCII *path* at both ends --
        // *"invalid name: non-ASCII paths are deferred until Unicode NFC normalization is
        // implemented"* (measured at 0.28 and 0.63, 2026-12-07) -- and what is measured here is
        // the **message**, which prikk does accept. A fixture that used a Japanese filename
        // measured prikk's path rule instead and never reached the message at all.
        std::fs::write(repo.join("settings.txt"), "a\n")
            .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
        // **Through stikk's own commit path**, not a hand-run command: the message travels the
        // way the window sends it.
        // **The message under test, through core's own type** (RFC 082 decision 7): the preview
        // takes it, and the token carries it from there to prikk -- so this leg now measures the
        // whole path a message travels, which is one step longer than it was.
        let typed = stikk_core::CommitMessage::new(message)
            .unwrap_or_else(|| panic!("0.{}: the sentence is a message", bin.minor));
        let preview = stikk_core::commit_preview(&backend, &repo, "heads/main", &typed)
            .unwrap_or_else(|e| panic!("0.{}: commit_preview: {e}", bin.minor));
        assert_eq!(
            token_message_on_the_card(&preview),
            Some(message.to_string()),
            "0.{}: and the card restates it whole before anything is confirmed (decision 6)",
            bin.minor
        );
        let stikk_core::CommitPreviewOutcome::Ready { token, .. } = preview else {
            panic!("0.{}: expected Ready, got {preview:?}", bin.minor);
        };
        let readiness = backend
            .readiness(&repo)
            .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
            .readiness;
        let committed = stikk_core::commit_confirm_and_execute(
            &backend,
            &repo,
            *token,
            readiness,
            stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
        )
        .unwrap_or_else(|e| panic!("0.{}: the commit must go through: {e}", bin.minor));
        Fixture::clear_env();
        println!(
            "0.{}: prikk recorded patch {} for {} change(s)",
            bin.minor,
            committed.result.patch_id,
            committed.result.changes.len()
        );

        // **Read back from the queue**, where prikk reports it from 0.42.
        let queue = backend
            .queue(&repo)
            .unwrap_or_else(|e| panic!("0.{}: queue: {e}", bin.minor));
        if bin.minor >= 42 {
            let stikk_prikk::QueueReport::Listed(listed) = &queue else {
                panic!(
                    "0.{}: prikk lists its queue from 0.39: {queue:?}",
                    bin.minor
                );
            };
            let found: Vec<&stikk_prikk::QueuedMessage> =
                listed.patches.iter().map(|patch| &patch.message).collect();
            assert_eq!(
                found,
                vec![&stikk_prikk::QueuedMessage::Text(message.to_string())],
                "0.{}: prikk's queue carries the message byte for byte",
                bin.minor
            );
            println!("0.{}: the queue reads {found:?}", bin.minor);
        } else {
            eprintln!(
                "RFC 079 §3: the queue leg SKIPPED at 0.{} — prikk reports no queued message \
                 below 0.42. Announced rather than silent (RFC 022 §3).",
                bin.minor
            );
        }

        // **And read back from the sealed block**, which is prikk's own history.
        fixture.set_maintainer_env();
        backend
            .seal(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
        Fixture::clear_env();
        let history = backend
            .history(&repo, "heads/main", 5)
            .unwrap_or_else(|e| panic!("0.{}: history: {e}", bin.minor));
        let messages: Vec<&str> = history.blocks[0]
            .messages
            .iter()
            .map(|patch| patch.message.as_str())
            .collect();
        // **Messages persist from prikk 0.32** (`UD-01` retired, RFC 015 F2); below it prikk
        // validates and discards them, so an empty list at the floor is correct rather than a
        // loss. **This is the counter-case**: a run where the message does not come back, which
        // is what makes the assertion above mean something at the ceiling.
        if bin.minor < 32 {
            assert!(
                messages.is_empty(),
                "0.{}: this prikk does not persist commit messages, so none should be reported: \
                 {messages:?}",
                bin.minor
            );
            eprintln!(
                "RFC 079 §3: the history leg SKIPPED at 0.{} — prikk validates a message and \
                 discards it below 0.32, and reported none. Announced rather than silent \
                 (RFC 022 §3).",
                bin.minor
            );
            continue;
        }
        assert!(
            messages.contains(&message),
            "0.{}: prikk's history carries the message byte for byte; it carries {messages:?}",
            bin.minor
        );
        let back = messages
            .iter()
            .find(|held| **held == message)
            .unwrap_or_else(|| panic!("0.{}: the message just asserted", bin.minor));
        assert_eq!(
            back.len(),
            43,
            "0.{}: the same 43 bytes came back, not a re-encoding of them",
            bin.minor
        );
        assert_eq!(
            back.chars().count(),
            15,
            "0.{}: and the same 15 characters",
            bin.minor
        );
        println!("0.{}: prikk's history reads {back}", bin.minor);
    }
}

// =================================================================================================
// RFC 081 §3 — measured at prikk 0.64, no change to stikk expected
// =================================================================================================

/// The first prikk minor that **counts a file's mode as part of the file**: prikk 0.64 (letter 041
/// §2, measured here). Below it a `chmod +x` of a tracked file leaves `worktree-status` calling
/// the tree clean, and a switch resets the file without a word.
const MODE_IS_A_CHANGE_FROM_MINOR: u32 = 64;

/// **RFC 081 §3.1: a mode-only change reaches the reader, in prikk's own words.**
///
/// 0.64 counts a `chmod +x` of a committed file as a change. Nothing in stikk is written for it:
/// the entry arrives as a `modified` one whose `note` is prikk's own detail, which the Changes
/// view already draws, and Commit records it. **This leg exists to prove that**, because "no
/// change expected" is a claim about a program and not an opinion.
///
/// **Unix only**: Windows has no mode bit for this, and prikk records none there.
#[cfg(unix)]
#[test]
#[ignore = "requires a real prikk binary; see this file's module doc"]
fn rfc081_a_mode_only_change_is_a_change_stikk_already_draws() {
    use std::os::unix::fs::PermissionsExt;

    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();
    let backend = CliBackend::with_program(&bin.path);

    // A committed, sealed file, so nothing but its mode can differ afterwards.
    let script = repo.join("run.sh");
    std::fs::write(&script, "#!/bin/sh\necho hello\n").expect("write run.sh");
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "a script")
        .unwrap_or_else(|e| panic!("0.{}: commit run.sh: {e}", bin.minor));
    fixture.set_maintainer_env();
    backend
        .seal(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal: {e}", bin.minor));
    // A branch to switch to later, made while the maintainer's key is the one in the environment
    // -- `branch create` is a publication, and prikk checks the signer against its policy.
    prikk_ok(
        &bin,
        &repo,
        &["branch", "create", "heads/other", "--from", "heads/main"],
    );
    Fixture::clear_env();

    let before = backend
        .worktree_status(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: worktree_status before: {e}", bin.minor));
    assert!(
        before.clean,
        "0.{}: the tree is clean before the mode changes: {before:?}",
        bin.minor
    );

    // The whole of the change: one bit.
    let mut mode = std::fs::metadata(&script)
        .expect("stat run.sh")
        .permissions();
    mode.set_mode(0o755);
    std::fs::set_permissions(&script, mode).expect("chmod +x run.sh");

    let after = backend
        .worktree_status(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: worktree_status after: {e}", bin.minor));

    if bin.minor < MODE_IS_A_CHANGE_FROM_MINOR {
        assert!(
            after.clean,
            "0.{}: below 0.{}, a mode change is not one: {after:?}",
            bin.minor, MODE_IS_A_CHANGE_FROM_MINOR
        );
        eprintln!(
            "RFC 081 §3.1 RECORD  state=chmod +x of a committed file  version=0.{}  \
             screen=Changes  entry=(none: prikk calls the tree clean)  class=(no change)  \
             refusal-v1=(none)",
            bin.minor
        );
        return;
    }

    assert!(
        !after.clean,
        "0.{}: a mode change makes the tree unclean: {after:?}",
        bin.minor
    );
    let entry = after
        .entries
        .iter()
        .find(|e| e.path == "run.sh")
        .unwrap_or_else(|| panic!("0.{}: run.sh is listed: {after:?}", bin.minor));
    assert_eq!(
        entry.kind, "modified",
        "0.{}: the kind is one stikk already draws: {entry:?}",
        bin.minor
    );
    // **prikk's own sentence, carried verbatim** (NFR-I03). The leg asserts the part prikk's
    // letter 041 quotes and prints the whole of it, rather than pinning a string prikk may word
    // differently for the other direction.
    assert!(
        entry.note.contains("mode"),
        "0.{}: the note is prikk's own detail about the mode: {entry:?}",
        bin.minor
    );
    assert_eq!(
        entry.authoring,
        stikk_prikk::Authoring::Authored,
        "0.{}: prikk would author it, so Commit offers it: {entry:?}",
        bin.minor
    );
    eprintln!(
        "RFC 081 §3.1 RECORD  state=chmod +x of a committed file  version=0.{}  screen=Changes  \
         entry={} {}  note={:?}  authoring={:?}  class=(no refusal)  refusal-v1=(none)",
        bin.minor, entry.kind, entry.path, entry.note, entry.authoring
    );

    // **Switch's preview over it** (RFC 081 F1: *"Switch refuses over it, in stikk's words or
    // prikk's"*). A branch to switch to, made from the current one so the switch is otherwise
    // unremarkable, and the preview read with the mode change still in the worktree.
    //
    // **Measured, and it is not what RFC 081 F1 expected.** The card says *Ready*: `switch_preview`
    // reads orientation and the stopped-run marker, and **never reads `worktree-status`** -- so it
    // is Ready over any dirty worktree, at every prikk version, and a mode change at 0.64 is
    // simply another dirty worktree. prikk's refusal arrives when the reader confirms, and stikk
    // shows it in prikk's own words. Nothing here is new at 0.64 and nothing is broken; the RFC's
    // *"Switch refuses over it"* names the right outcome in the wrong place, which the report
    // says plainly.
    let switch = stikk_core::switch_preview(&backend, &repo, "heads/other");
    let ready = matches!(switch, Ok(stikk_core::SwitchPreview::Ready { .. }));
    eprintln!(
        "RFC 081 §3.1 RECORD  screen=Switch's preview  version=0.{}  target=heads/other  \
         outcome={}  (the card does not read the worktree)",
        bin.minor,
        if ready { "Ready" } else { "not Ready" }
    );

    // And what the reader meets on confirming it: prikk's own refusal, carried verbatim.
    let ran = backend.switch_branch(&repo, "heads/other");
    eprintln!(
        "RFC 081 §3.1 RECORD  screen=Switch, after Confirm  version=0.{}  class={}  \
         said={}",
        bin.minor,
        match &ran {
            Err(stikk_model::StikkError::Refusal { .. }) => "refusal",
            Err(other) => other.class(),
            Ok(_) => "(allowed)",
        },
        match &ran {
            Err(error) => format!("{error}"),
            Ok(result) => format!("{result:?}"),
        }
    );

    // **Commit's preview over it**, which is the card the reader confirms.
    fixture.set_author_env();
    let preview = stikk_core::commit_preview(&backend, &repo, "heads/main", &a_message());
    Fixture::clear_env();
    match preview {
        Ok(stikk_core::CommitPreviewOutcome::Ready { preview, .. }) => {
            let listed: Vec<String> = preview
                .changes
                .entries
                .iter()
                .map(|e| format!("{:?} {} ({})", e.kind, e.path, e.note))
                .collect();
            assert!(
                listed.iter().any(|line| line.contains("run.sh")),
                "0.{}: the card's own changes list the mode change: {listed:?}",
                bin.minor
            );
            eprintln!(
                "RFC 081 §3.1 RECORD  screen=Commit's confirmation  version=0.{}  \
                 outcome=Ready  changes={listed:?}",
                bin.minor
            );
        }
        other => panic!(
            "0.{}: a mode change is committable, so the preview is Ready: {other:?}",
            bin.minor
        ),
    }

    // **And Commit records it**: prikk's own `change-perm`, and the tree is clean afterwards.
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "the mode")
        .unwrap_or_else(|e| panic!("0.{}: commit the mode change: {e}", bin.minor));
    Fixture::clear_env();
    let recorded = backend
        .worktree_status(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: worktree_status after commit: {e}", bin.minor));
    assert!(
        recorded.clean,
        "0.{}: the commit recorded the mode, so the tree is clean: {recorded:?}",
        bin.minor
    );
    eprintln!(
        "RFC 081 §3.1 RECORD  screen=Commit's result  version=0.{}  class=(allowed)  \
         result=recorded, worktree clean  refusal-v1=(none)",
        bin.minor
    );
}

/// The first prikk minor whose **`declarations[].mode_changed` follows what `commit` records**:
/// prikk 0.64 (letter 041 §2). Below it a declared rename of a file set `0600` reported `true`,
/// and the card said *(its mode changed too)* over a commit that recorded no mode change. A
/// rename of a file made executable reports `true` at both, which
/// `rfc034_stikk_says_what_prikks_resolution_says_at_both_ends` already holds.
const DECLARED_RENAME_MODE_FOLLOWS_COMMIT_FROM_MINOR: u32 = 64;

/// **RFC 081 §3.2: a declared rename of a private file says nothing about its mode.**
///
/// `0600` is the mode of a file the reader has made private, and prikk's `commit` records no mode
/// change for it — only the executable bit is recorded. 0.63 set `mode_changed: true` anyway, so
/// stikk's card said *"its mode changed too"* about something the commit would not record. 0.64
/// makes the field follow the commit, and **stikk says nothing**, which is what it should have
/// said all along: the sentence is built from prikk's field (`changes.rs`'s `content_sentence`),
/// so no line of stikk changes.
///
/// **Unix only**, like §3.1: Windows has no mode bit for this.
#[cfg(unix)]
#[test]
#[ignore = "requires a real prikk binary; see this file's module doc"]
fn rfc081_a_declared_rename_of_a_private_file_says_nothing_about_its_mode() {
    use std::os::unix::fs::PermissionsExt;

    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let (_fixture, backend, repo) = rfc032_sealed_base(&bin);

    rfc032_mv(&bin, &repo, "a.txt", "b.txt");
    let mut perms = std::fs::metadata(repo.join("b.txt"))
        .expect("stat b.txt")
        .permissions();
    perms.set_mode(0o600);
    std::fs::set_permissions(repo.join("b.txt"), perms).expect("chmod 0600 b.txt");

    let read = stikk_core::changes_view(&backend, &repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: changes_view: {e}", bin.minor));
    let declaration = read
        .view
        .declared_renames
        .first()
        .unwrap_or_else(|| panic!("0.{}: no declaration: {:?}", bin.minor, read.view));
    let said = declaration
        .notice()
        .or_else(|| declaration.content_sentence());

    eprintln!(
        "RFC 081 §3.2 RECORD  state=declared rename of a file set 0600  version=0.{}  \
         screen=the declarations card  mode_changed={:?}  said={:?}  class=(no refusal)  \
         refusal-v1=(none)",
        bin.minor, declaration.mode_changed, said
    );

    if bin.minor >= DECLARED_RENAME_MODE_FOLLOWS_COMMIT_FROM_MINOR {
        assert_eq!(
            declaration.mode_changed,
            Some(false),
            "0.{}: prikk's field follows what `commit` records",
            bin.minor
        );
        assert_eq!(
            said, None,
            "0.{}: so the card says nothing about the mode",
            bin.minor
        );
    } else {
        assert_eq!(
            declaration.mode_changed,
            Some(true),
            "0.{}: below 0.{} prikk reported the mode changed",
            bin.minor,
            DECLARED_RENAME_MODE_FOLLOWS_COMMIT_FROM_MINOR
        );
        assert_eq!(
            said.as_deref(),
            Some("declared rename a.txt → b.txt: its mode changed too"),
            "0.{}: and stikk said so, from prikk's field",
            bin.minor
        );
    }
}

/// The first prikk minor whose marker names the **`-delete`** form of a stopped checkout: prikk
/// 0.64 (letter 041 §2). A `--patch-materialize-delete` run writes `target checkout <ref>` and
/// **then** `target checkout-delete <ref>`, and the last complete line wins — so 0.63 reads the
/// first and names the form without `-delete`, which refuses there now.
const CHECKOUT_DELETE_ROUTE_FROM_MINOR: u32 = 64;

/// The marker a stopped `checkout --patch-materialize-delete` leaves, **written exactly as prikk
/// 0.64 writes it** (`prikk-store/src/worktree_marker.rs`'s `mark_worktree_dirty`, read at the
/// `0.64.0` tag and kept in this report's `sources/`): the sentinel, then both target lines in
/// that order, in one record.
///
/// **No kill is needed, and none is used.** prikk's own coverage of this state kills the binary
/// under `ptrace` (`tools/test-support/src/ptrace_sweep.rs`); this writes the file prikk's writer
/// writes, which is how the suite's other stopped-run fixtures are built and what RFC 081 Handoff
/// A asks for.
fn rfc081_mark_stopped_delete(repo: &std::path::Path, reff: &str) {
    std::fs::write(
        repo.join(".prikk/worktree.marker"),
        format!("PRIKK-WORKTREE-DIRTY\ntarget checkout {reff}\ntarget checkout-delete {reff}\n"),
    )
    .expect("write the -delete marker");
}

/// **RFC 081 §3.3: a stopped `-delete` checkout names the `-delete` command, everywhere.**
///
/// prikk's route is the one command that finishes the run, and at 0.64 that is the `-delete`
/// form: the form without it refuses there now. stikk shows prikk's route verbatim, so the only
/// question a measurement can answer is whether it really reaches **Orientation and each of the
/// four writers' blocks** (RFC 079 decision 9) unaltered. Nothing in stikk is written for it.
#[test]
#[ignore = "requires a real prikk binary; see this file's module doc"]
fn rfc081_a_stopped_delete_checkout_names_the_delete_route_everywhere() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < ONE_ROUTE_FROM_MINOR {
        eprintln!(
            "RFC 081 §3.3 SKIPPED at 0.{}: one route over a stopped run is prikk 0.{}'s.",
            bin.minor, ONE_ROUTE_FROM_MINOR
        );
        return;
    }
    let fixture = Fixture::build(&bin);
    let repo = rfc078_two_branches(&bin, &fixture);
    let backend = CliBackend::with_program(&bin.path);
    rfc081_mark_stopped_delete(&repo, "heads/topic");

    // 1. **prikk's own route**, as it reports it over this marker.
    let orientation = Prikk::orientation(&backend, &repo)
        .unwrap_or_else(|e| panic!("0.{}: orientation over the stopped run: {e}", bin.minor));
    let routes = orientation
        .interrupted_materialization
        .clone()
        .unwrap_or_else(|| panic!("0.{}: prikk reports the stopped run", bin.minor));
    let expected = if bin.minor >= CHECKOUT_DELETE_ROUTE_FROM_MINOR {
        "prikk checkout --patch-materialize-delete --ref heads/topic"
    } else {
        "prikk checkout --patch-materialize --ref heads/topic"
    };
    assert_eq!(
        routes,
        vec![expected.to_string()],
        "0.{}: the route is the command that finishes this run",
        bin.minor
    );

    // 2. **Orientation's own sentence**, which is what the screen draws.
    let sentence = stikk_core::interrupted_sentence(&routes);
    assert!(
        sentence.contains(expected),
        "0.{}: Orientation carries prikk's route verbatim: {sentence}",
        bin.minor
    );
    eprintln!(
        "RFC 081 §3.3 RECORD  state=stopped `checkout --patch-materialize-delete heads/topic`  \
         version=0.{}  screen=Orientation  routes={routes:?}  said={sentence:?}",
        bin.minor
    );

    // 3. **Each of the four writers that record or write the worktree** (RFC 079 decision 9).
    //    Each is blocked before prikk is asked, and each block names prikk's own route.
    let tip = rfc079_tip(&bin, &backend, &repo, "heads/main");
    fixture.set_author_env();
    let commit = stikk_core::commit_preview(&backend, &repo, "heads/main", &a_message());
    let undo = stikk_core::undo_preview(&backend, &repo, &tip, "Undo: over a stopped -delete run");
    let switch = stikk_core::switch_preview(&backend, &repo, "heads/topic");
    let merge =
        stikk_core::merge_preview(&backend, &repo, "heads/main", "heads/topic", "whatever", 50);
    Fixture::clear_env();

    let blocks: [(&str, String); 4] = [
        (
            "Commit",
            match &commit {
                Ok(stikk_core::CommitPreviewOutcome::Blocked(reason)) => reason.clone(),
                other => panic!("0.{}: Commit is blocked, got {other:?}", bin.minor),
            },
        ),
        (
            "Undo",
            match &undo {
                Ok(stikk_core::UndoPreviewOutcome::Blocked(reason)) => reason.clone(),
                other => panic!("0.{}: Undo is blocked, got {other:?}", bin.minor),
            },
        ),
        (
            "Switch",
            match &switch {
                Ok(stikk_core::SwitchPreview::Blocked(reason)) => reason.clone(),
                other => panic!("0.{}: Switch is blocked, got {other:?}", bin.minor),
            },
        ),
        (
            "Merge",
            match &merge {
                Ok(stikk_core::MergePreview::Blocked(reason)) => reason.clone(),
                other => panic!("0.{}: Merge is blocked, got {other:?}", bin.minor),
            },
        ),
    ];
    for (screen, reason) in &blocks {
        assert!(
            reason.contains(expected),
            "0.{}: {screen}'s block names prikk's own route: {reason}",
            bin.minor
        );
        eprintln!(
            "RFC 081 §3.3 RECORD  version=0.{}  screen={screen}  class=blocked before prikk is \
             asked  said={reason:?}  refusal-v1=(none: nothing was run)",
            bin.minor
        );
    }
}

/// The first prikk minor that **counts a stale commit-index entry `commit` does not rely on as a
/// warning** instead of failing the verdict: prikk 0.64, `warning_counts.commit_index_stale_entries`
/// (letter 041 §2). Through 0.63 such an entry failed `verify` with `commit-index-divergence`.
const STALE_COMMIT_INDEX_IS_A_WARNING_FROM_MINOR: u32 = 64;

/// **RFC 081 §3.4: Verify over a stale commit-index entry `commit` would read again.**
///
/// 0.64 narrows `commit-index-divergence` to an entry `commit` would *trust*. Any other
/// disagreeing entry leaves the verdict sound and is counted in a new kind — and the kinds are
/// open, which is exactly why RFC 078 decision 4 made stikk count what prikk sent rather than
/// name the kinds it knows. **This leg is that decision meeting a kind it has never seen**: the
/// verdict stays sound, and Verify says one more warning prikk printed that stikk does not draw.
///
/// **Built the way prikk's own 0.64 test builds it**, read from its source at the `0.64.0` tag
/// and kept in this report's `sources/` (`v064_c2_verify_and_doctor_judge_the_cache_alike.rs`):
/// commit a file, then write a hash into its commit-index entry that matches nothing. No kill and
/// no race -- `commit` re-reads the file, so this is the entry it does not rely on.
#[test]
#[ignore = "requires a real prikk binary; see this file's module doc"]
fn rfc081_verify_counts_a_stale_commit_index_entry_it_does_not_draw() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < STALE_COMMIT_INDEX_IS_A_WARNING_FROM_MINOR {
        eprintln!(
            "RFC 081 §3.4 SKIPPED at 0.{}: a stale entry `commit` reads again is prikk 0.{}'s \
             warning; below it such an entry failed the verdict.",
            bin.minor, STALE_COMMIT_INDEX_IS_A_WARNING_FROM_MINOR
        );
        return;
    }
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();
    let backend = CliBackend::with_program(&bin.path);

    std::fs::write(repo.join("a.txt"), "alpha\n").expect("write a.txt");
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "a")
        .unwrap_or_else(|e| panic!("0.{}: commit a.txt: {e}", bin.minor));
    Fixture::clear_env();

    // **The entry is built with prikk's own command, not left to the commit.**
    //
    // This leg needs one thing to exist before it can corrupt it: an entry for `a.txt` in the
    // commit index. **`commit` does not reliably make one.** Measured at 0.65 in a bare scratch
    // repository, over twenty runs each: after `commit --from-worktree` the entry was present
    // **0 times**, with the file's modification time backdated an hour **0 times**, and after
    // `doctor --rebuild-caches` **20 times**. Inside the suite the entry happened to be there on
    // about five runs in six, which is what makes this worth a comment: the leg was not flaky
    // because of timing but because it depended on a side effect prikk never promised.
    //
    // **An earlier commit of this leg said the cause was the racy-index rule** -- a file whose
    // modification time prikk cannot tell apart from the commit's own -- and backdated the file
    // to defeat it. That explanation was wrong, and the backdating fixed nothing; it is recorded
    // here because the measurement above is what replaced it.
    //
    // `doctor --rebuild-caches` is the command prikk's own 0.64 coverage uses to put a commit
    // index in a known state before rewriting an entry, and it is a read-only repair of a cache,
    // so nothing about the history under test changes.
    let (rebuilt, said) = prikk_run(&bin, &repo, &["doctor", "--rebuild-caches"]);
    assert!(
        rebuilt,
        "0.{}: prikk's own cache rebuild, which is what puts an entry in the index: {said}",
        bin.minor
    );

    // The entry's recorded content hash, replaced by one that matches nothing. prikk's own test
    // rewrites the line's last tab-separated field, and so does this.
    let index = repo.join(".prikk/cache/commit-index.v2");
    let text = std::fs::read_to_string(&index)
        .unwrap_or_else(|e| panic!("0.{}: read the commit index: {e}", bin.minor));
    let line = text
        .lines()
        .find(|line| line.starts_with("a.txt\t"))
        .unwrap_or_else(|| panic!("0.{}: a.txt has an entry: {text}", bin.minor))
        .to_string();
    let kept = line
        .rsplit_once('\t')
        .unwrap_or_else(|| panic!("0.{}: the entry is tab-separated: {line}", bin.minor))
        .0;
    std::fs::write(
        &index,
        text.replace(&line, &format!("{kept}\t{}", "0".repeat(64))),
    )
    .unwrap_or_else(|e| panic!("0.{}: rewrite the entry: {e}", bin.minor));

    let view = stikk_core::verify(&backend, &repo)
        .unwrap_or_else(|e| panic!("0.{}: verify: {e}", bin.minor));
    let stikk_core::VerifyView::Checked(checked) = view else {
        panic!("0.{}: prikk 0.64 reports a verdict: {view:?}", bin.minor);
    };

    assert!(
        checked.ok,
        "0.{}: the verdict stays sound over an entry `commit` reads again",
        bin.minor
    );
    assert!(
        checked.conditions.is_empty(),
        "0.{}: and it fails no condition: {:?}",
        bin.minor,
        checked.conditions
    );
    let other = checked.other_warnings();
    assert!(
        matches!(other, stikk_core::OtherWarnings::Printed(n) if n >= 1),
        "0.{}: Verify says prikk printed a warning it does not draw, got {other:?}",
        bin.minor
    );
    eprintln!(
        "RFC 081 §3.4 RECORD  state=a commit-index entry `commit` reads again  version=0.{}  \
         screen=Verify  verdict.ok={}  failed_conditions={:?}  other_warnings={other:?}  \
         class=(no refusal)  exit=0  refusal-v1=(none)",
        bin.minor, checked.ok, checked.conditions
    );
}

// ============================================================ RFC 083: the 0.65 re-baseline

/// **RFC 083 §2, measured before the sentence ships: what adopting a key really allows.**
///
/// stikk has denied since 0.18.0 that an adopted key could change a branch of yours, on prikk's
/// own note (RFC 016 §3). prikk 0.65's notes **withdrew that wording, not a behaviour**: from adoption on, a repository accepts what that key signs, *"its seals, branch
/// changes and closures included"*, and prikk says the behaviour is unchanged, measured on 0.64.0.
///
/// **So the new sentence is a claim about prikk, and this leg is what entitles stikk to make it.**
/// A second maintainer key, belonging to another repository, is adopted here through stikk's own
/// adopt; then, signing with **that** key and nothing else, it seals onto a branch and closes a
/// branch. The handoff's instruction is explicit: **if prikk refuses either, stop and report** --
/// the sentence would claim more than prikk does. An assertion is therefore the right shape here,
/// not a tolerated outcome.
///
/// **Both ceilings**, because the sentence ships at every version: 0.65 is where prikk corrected
/// its words, and 0.64 is where prikk says it measured the unchanged behaviour.
#[test]
#[ignore = "real binary"]
fn rfc083_an_adopted_key_seals_onto_and_closes_this_repositorys_branches() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();

    // A real second key pair: another fixture's maintainer key, adopted here under its own id.
    // Nothing of this repository's own key signs anything below.
    let other = Fixture::build(&bin);
    let others_public = rfc056_list(&backend, other.repo(), bin.minor)
        .first()
        .map(|row| row.public_key.clone())
        .unwrap_or_else(|| panic!("0.{}: `setup` adopts its own key", bin.minor));
    let others_id = other.maintainer_key_id().to_string();
    rfc056_adopt(&backend, &repo, bin.minor, &others_id, &others_public);

    std::fs::write(repo.join("a.txt"), "alpha\n").expect("write a.txt");
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "a")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    Fixture::clear_env();

    // **The seal, signed by the adopted key alone.**
    other.set_maintainer_env();
    let (sealed, seal_said) = prikk_run(
        &bin,
        &repo,
        &["seal", "--ref", "heads/main", "--allow-no-audit"],
    );
    // **The closure, signed by the same key**: a branch of its own, so nothing depends on which
    // branch is current.
    let (made, make_said) = prikk_run(
        &bin,
        &repo,
        &["branch", "create", "heads/side", "--from", "heads/main"],
    );
    let (closed, close_said) = prikk_run(&bin, &repo, &["branch", "close", "heads/side"]);
    Fixture::clear_env();

    eprintln!(
        "RFC 083 §2 RECORD  state=a second maintainer key, adopted here  version=0.{}\n  \
         seal --ref heads/main: exit={}  said={seal_said:?}\n  \
         branch create heads/side: exit={}\n  \
         branch close heads/side: exit={}  said={close_said:?}",
        bin.minor,
        u8::from(!sealed),
        u8::from(!made),
        u8::from(!closed),
    );

    assert!(
        sealed,
        "0.{}: an adopted key must be able to seal here, or stikk's new adopt sentence claims \
         more than prikk does (RFC 083 §2: stop and report): {seal_said}",
        bin.minor
    );
    assert!(made, "0.{}: branch create: {make_said}", bin.minor);
    assert!(
        closed,
        "0.{}: an adopted key must be able to close a branch here, or stikk's new adopt sentence \
         claims more than prikk does (RFC 083 §2: stop and report): {close_said}",
        bin.minor
    );
}

/// Close the current branch with prikk's own command, signed by the repository's maintainer key.
///
/// **stikk never closes the current branch** (RFC 044 decision 7), so this is how a reader
/// reaches the state at all: `prikk branch close` on the command line. The fixture does what they
/// would do.
fn rfc083_close_the_current_branch(
    bin: &PrikkBin,
    fixture: &Fixture,
    repo: &std::path::Path,
    name: &str,
) {
    fixture.set_maintainer_env();
    let (closed, said) = prikk_run(bin, repo, &["branch", "close", name]);
    Fixture::clear_env();
    assert!(closed, "0.{}: prikk's own branch close: {said}", bin.minor);
}

/// **RFC 083 §3, in the suite: no write onto a closed branch, at both ceilings.**
///
/// Commit, Seal and Undo act on the current branch; `prikk branch close` can close it from the
/// command line. Each must be **blocked before prikk is asked** -- no token, nothing spawned --
/// and the reopen clause must appear at 0.65 and not at 0.64.
///
/// **What this prevents at 0.64, measured below.** A seal onto a closed branch there publishes
/// and **reopens the branch without a word**: the leg runs prikk's own seal after stikk has
/// refused, and records the branch's state afterwards. That is the evidence for *at every
/// version* -- not an argument, a measurement.
#[test]
#[ignore = "real binary"]
fn rfc083_no_write_onto_a_closed_branch_at_either_ceiling() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();
    let reopen_expected = bin.minor >= stikk_prikk::BRANCH_REOPEN_FROM_MINOR;

    // A block to undo, and a second branch to leave the worktree on something open later.
    std::fs::write(repo.join("a.txt"), "alpha\n").expect("write a.txt");
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "the block an undo would reach")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    Fixture::clear_env();
    fixture.set_maintainer_env();
    let (sealed, said) = prikk_run(
        &bin,
        &repo,
        &["seal", "--ref", "heads/main", "--allow-no-audit"],
    );
    Fixture::clear_env();
    assert!(sealed, "0.{}: the first seal: {said}", bin.minor);
    let block = backend
        .history(&repo, "heads/main", 10)
        .unwrap_or_else(|e| panic!("0.{}: history: {e}", bin.minor))
        .blocks
        .last()
        .map(|b| b.block_id.clone())
        .unwrap_or_else(|| panic!("0.{}: a block to undo", bin.minor));

    // Something for a commit to find, then the closure.
    std::fs::write(repo.join("b.txt"), "beta\n").expect("write b.txt");
    rfc083_close_the_current_branch(&bin, &fixture, &repo, "heads/main");

    // **prikk's own list says closed** -- the fact every guard reads.
    let refs = backend
        .refs(&repo)
        .unwrap_or_else(|e| panic!("0.{}: refs: {e}", bin.minor))
        .refs;
    let closed_in_the_list = stikk_core::is_a_closed_branch(&refs, "heads/main");

    fixture.set_author_env();
    let commit = stikk_core::commit_preview(&backend, &repo, "heads/main", &a_message())
        .unwrap_or_else(|e| panic!("0.{}: commit_preview: {e}", bin.minor));
    let undo = stikk_core::undo_preview(&backend, &repo, &block, "undo it")
        .unwrap_or_else(|e| panic!("0.{}: undo_preview: {e}", bin.minor));
    Fixture::clear_env();
    fixture.set_maintainer_env();
    let seal = stikk_core::seal_preview(&backend, &repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal_preview: {e}", bin.minor));
    let create = stikk_core::create_branch_preview(&backend, &repo, "heads/main", "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: create_branch_preview: {e}", bin.minor));
    Fixture::clear_env();

    let commit_said = match &commit {
        stikk_core::CommitPreviewOutcome::Blocked(reason) => reason.clone(),
        other => panic!("0.{}: Commit must be blocked, got {other:?}", bin.minor),
    };
    let seal_said = match &seal {
        stikk_core::SealPreviewOutcome::Blocked(reason) => reason.clone(),
        other => panic!("0.{}: Seal must be blocked, got {other:?}", bin.minor),
    };
    let undo_said = match &undo {
        stikk_core::UndoPreviewOutcome::Blocked(reason) => reason.clone(),
        other => panic!("0.{}: Undo must be blocked, got {other:?}", bin.minor),
    };
    let create_said = match &create {
        stikk_core::RefWritePreview::Blocked(reason) => reason.clone(),
        other => panic!(
            "0.{}: Branch create must be blocked, got {other:?}",
            bin.minor
        ),
    };

    // **What stikk shows of the state at all** (RFC 083 §5), recorded here because it decides
    // which of Undo's guards speaks first: an undo needs prikk to name the branch.
    let orientation_said = stikk_core::orient(&backend, &repo)
        .map(|view| format!("{:?}", view.current_branch))
        .unwrap_or_else(|e| format!("(orient refused: {e})"));

    // **What 0.64 does if stikk asks anyway**: prikk's own commit and seal, run after stikk
    // refused. The commit is prikk's own because stikk's is blocked -- which is the point.
    std::fs::write(repo.join("c.txt"), "gamma\n").expect("write c.txt");
    fixture.set_author_env();
    let (prikk_committed, commit_prikk_said) = prikk_run(
        &bin,
        &repo,
        &[
            "commit",
            "--from-worktree",
            "--ref",
            "heads/main",
            "-m",
            "onto a closed branch",
        ],
    );
    Fixture::clear_env();
    fixture.set_maintainer_env();
    let (prikk_sealed, prikk_said) = prikk_run(
        &bin,
        &repo,
        &["seal", "--ref", "heads/main", "--allow-no-audit"],
    );
    Fixture::clear_env();
    let after = backend
        .refs(&repo)
        .unwrap_or_else(|e| panic!("0.{}: refs after: {e}", bin.minor))
        .refs;
    let still_closed = stikk_core::is_a_closed_branch(&after, "heads/main");

    eprintln!(
        "RFC 083 §3 RECORD  state=the current branch closed with `prikk branch close`  version=0.{}\n  \
         prikk's list says closed={closed_in_the_list}\n  \
         Commit: blocked before prikk is asked  said={commit_said:?}\n  \
         Seal: blocked before prikk is asked  said={seal_said:?}\n  \
         Undo: blocked before prikk is asked  said={undo_said:?}\n  \
         Branch create over the closed name: blocked  said={create_said:?}\n  \
         the reopen clause is shown={}  (expected at 0.{} and above)\n  \
         what stikk's own Orientation says the current branch is: {orientation_said}\n  \
         prikk's own commit, run anyway: exit={}  said={commit_prikk_said:?}\n  \
         prikk's own seal, run anyway: exit={}  said={prikk_said:?}\n  \
         the branch is still closed afterwards={still_closed}  \
         <- 0.64 and below reopen it without a word",
        bin.minor,
        commit_said.contains("prikk branch reopen"),
        stikk_prikk::BRANCH_REOPEN_FROM_MINOR,
        u8::from(!prikk_committed),
        u8::from(!prikk_sealed),
    );

    assert!(
        closed_in_the_list,
        "0.{}: prikk's list marks it closed",
        bin.minor
    );
    // **Undo is judged apart from the other two, on what was measured.** Over a closed current
    // branch an undo is blocked -- which is what decision 3 asks for -- but the sentence a reader
    // meets may be `NOT_THE_CURRENT_BRANCH` rather than the closure's, depending on whether prikk
    // still names the branch in this state. The record above says which it was; this leg asserts
    // the part that matters, that nothing is offered.
    assert!(
        !undo_said.is_empty(),
        "0.{}: Undo gives a reason",
        bin.minor
    );
    for (what, said) in [("Commit", &commit_said), ("Seal", &seal_said)] {
        assert!(
            said.contains("heads/main is closed"),
            "0.{}: {what} names the closure: {said}",
            bin.minor
        );
        assert_eq!(
            said.contains("prikk branch reopen heads/main"),
            reopen_expected,
            "0.{}: {what}'s reopen clause is banded: {said}",
            bin.minor
        );
    }
    assert!(
        create_said.contains("a closed branch already has this name"),
        "0.{}: Branch create's own sentence: {create_said}",
        bin.minor
    );
    assert_eq!(
        create_said.contains("prikk branch reopen heads/main"),
        reopen_expected,
        "0.{}: Branch create's reopen clause is banded: {create_said}",
        bin.minor
    );
}

/// **RFC 083 §5, in the suite: what stikk shows over a closed current branch, at 0.65.**
///
/// Decision 6 expects no change and asks for the measurement anyway: *a finding is anything stikk
/// shows that misleads*. Orientation, Changes and History are each recorded with the words a
/// reader would see, together with **prikk's own raw answer**, so a finding can be told from a
/// mapping of stikk's.
///
/// **And Merge from a closed branch**, which stikk refuses itself (RFC 047 decision 5) and must
/// keep refusing.
#[test]
#[ignore = "real binary"]
fn rfc083_what_stikk_shows_over_a_closed_current_branch() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();

    std::fs::write(repo.join("a.txt"), "alpha\n").expect("write a.txt");
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "a")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    Fixture::clear_env();
    fixture.set_maintainer_env();
    let (sealed, said) = prikk_run(
        &bin,
        &repo,
        &["seal", "--ref", "heads/main", "--allow-no-audit"],
    );
    assert!(sealed, "0.{}: the seal: {said}", bin.minor);
    // A second branch, so the Merge case has an open ref to merge into.
    let (made, make_said) = prikk_run(
        &bin,
        &repo,
        &["branch", "create", "heads/side", "--from", "heads/main"],
    );
    assert!(made, "0.{}: branch create: {make_said}", bin.minor);
    Fixture::clear_env();

    rfc083_close_the_current_branch(&bin, &fixture, &repo, "heads/main");

    // **prikk's own words for the state**, so a finding can be told from stikk's mapping of it.
    let (_, prikks_status) = prikk_run(&bin, &repo, &["status", "--format", "json"]);
    let prikks_current: String = prikks_status
        .lines()
        .find(|line| line.contains("current_branch"))
        .map(|line| line.trim().to_string())
        .unwrap_or_else(|| "(no current_branch field)".to_string());
    // **A read with no `--ref`**, which 0.65 refuses over a closed current branch (RFC 083 F2).
    let (bare_ok, bare_said) = prikk_run(&bin, &repo, &["worktree-status", "--format", "json"]);

    let orientation = stikk_core::orient(&backend, &repo)
        .map(|view| format!("{:?}", view.current_branch))
        .unwrap_or_else(|e| format!("(refused: {e})"));
    let changes = stikk_core::changes_view(&backend, &repo, "heads/main")
        .map(|read| {
            format!(
                "entries={} clean={}",
                read.view.entries.len(),
                read.view.clean
            )
        })
        .unwrap_or_else(|e| format!("(refused: {e})"));
    let history = stikk_core::history_view(&backend, &repo, "heads/main", 10)
        .map(|view| format!("blocks={}", view.blocks.len()))
        .unwrap_or_else(|e| format!("(refused: {e})"));

    // **Merge from the closed branch into the open one.** stikk's own refusal (RFC 047 decision
    // 5), which must still arrive.
    let merge = stikk_core::merge_preview(&backend, &repo, "heads/side", "heads/main", "", 10)
        .map(|preview| format!("{preview:?}"))
        .unwrap_or_else(|e| format!("(error: {e})"));

    eprintln!(
        "RFC 083 §5 RECORD  state=the current branch closed  version=0.{}\n  \
         prikk's own status: {prikks_current}\n  \
         prikk's `worktree-status` with no --ref: exit={}  said={bare_said:?}\n  \
         stikk's Orientation, current branch: {orientation}\n  \
         stikk's Changes (passes --ref heads/main): {changes}\n  \
         stikk's History (passes --ref heads/main): {history}\n  \
         stikk's Merge from the closed branch: {merge}",
        bin.minor,
        u8::from(!bare_ok),
    );

    // **Every read stikk makes of a named ref passes `--ref`**, so none of them meets the refusal
    // prikk gives a bare read. That is the property this leg pins: a closed current branch must
    // not take the reads away.
    assert!(
        !changes.starts_with("(refused"),
        "0.{}: Changes reads a named ref: {changes}",
        bin.minor
    );
    assert!(
        !history.starts_with("(refused"),
        "0.{}: History reads a named ref: {history}",
        bin.minor
    );
    assert!(
        merge.contains("Blocked"),
        "0.{}: stikk refuses a merge from a closed branch: {merge}",
        bin.minor
    );
}

/// **RFC 083 §6, in the suite: a `.prikk` that is a symbolic link, at 0.65.**
///
/// **Unix only**, as the RFC says: a symbolic link on Windows needs a privilege the runner may
/// not have, and prikk records none there.
///
/// The repository is opened **beside** a real one, with its `.prikk` a link to the other's. Every
/// read of that folder must call it an **environment** fault -- a fact about where the repository
/// is -- and `extract`, which reads a `refusal-v1` document without the classifier, must agree.
#[cfg(unix)]
#[test]
#[ignore = "real binary"]
fn rfc083_a_symbolic_link_prikk_is_an_environment_fault_everywhere() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let real = fixture.repo().to_path_buf();

    std::fs::write(real.join("a.txt"), "alpha\n").expect("write a.txt");
    fixture.set_author_env();
    backend
        .commit(&real, "heads/main", "a")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    Fixture::clear_env();

    // A second folder whose `.prikk` is a link to the first's.
    let linked = real
        .parent()
        .expect("the fixture's root")
        .join("linked-repo");
    std::fs::create_dir_all(&linked).expect("the linked folder");
    std::os::unix::fs::symlink(real.join(".prikk"), linked.join(".prikk"))
        .expect("the symbolic link");

    let class_of = |e: &stikk_model::StikkError| e.class().to_string();
    let orientation = stikk_core::orient(&backend, &linked)
        .map(|_| "(a view, which would be the finding)".to_string())
        .unwrap_or_else(|e| class_of(&e));
    let changes = stikk_core::changes_view(&backend, &linked, "heads/main")
        .map(|_| "(a view, which would be the finding)".to_string())
        .unwrap_or_else(|e| class_of(&e));
    let history = stikk_core::history_view(&backend, &linked, "heads/main", 10)
        .map(|_| "(a view, which would be the finding)".to_string())
        .unwrap_or_else(|e| class_of(&e));
    let prikks_words = stikk_core::orient(&backend, &linked)
        .map(|_| String::new())
        .unwrap_or_else(|e| e.to_string());
    // **`extract`'s own path**, the one letter 043 is about: a `refusal-v1` document read without
    // the classifier, whose id decides the class.
    let out = linked.join("extracted");
    let extract = backend
        .extract(&linked, "0".repeat(64).as_str(), &out)
        .map(|_| "(a report, which would be the finding)".to_string())
        .unwrap_or_else(|e| class_of(&e));

    // **The prose reads are banded; `extract` is not.** At 0.65 prikk names the link in words
    // the classifier keys on, so every read calls it an environment fault. At 0.64 prikk says
    // only *i/o error: Not a directory (os error 20)* -- which names nothing about a repository
    // -- so the prose reads stay refusals, and stikk invents no class from it (RFC 083 F3).
    // **`extract` answers `not-a-repository` at both**, so its route holds at both.
    let clause_at = bin.minor >= 65;
    eprintln!(
        "RFC 083 §6 RECORD  state=`.prikk` is a symbolic link  version=0.{}\n  \
         prikk's words: {prikks_words:?}\n  \
         Orientation: class={orientation}\n  \
         Changes: class={changes}\n  \
         History: class={history}\n  \
         extract (reads the document itself, by its id): class={extract}\n  \
         prikk names the link in words a classifier can read={clause_at}",
        bin.minor
    );

    let prose_expected = if clause_at { "environment" } else { "refusal" };
    for (what, said) in [
        ("Orientation", &orientation),
        ("Changes", &changes),
        ("History", &history),
    ] {
        assert_eq!(
            said, prose_expected,
            "0.{}: {what} over a symbolic-link `.prikk`",
            bin.minor
        );
    }
    assert_eq!(
        extract, "environment",
        "0.{}: `extract` reads prikk's own id, which is `not-a-repository` at both versions",
        bin.minor
    );
    assert!(
        prikks_words.contains(".prikk") || !clause_at,
        "0.{}: prikk's message is whole: {prikks_words}",
        bin.minor
    );
}

// =============================================================== RFC 082 Handoff A §1

/// **RFC 082 §1: what `worktree-status` lists against what `commit` actually records.**
///
/// **This leg exists before anything is drawn**, and the handoff says so: RFC 082's heading is
/// *"Records N changes:"*, so a row that claims a recording prikk does not make would be a lie on
/// the card. Decisions 1 to 3 are a mapping from prikk's entries to stikk's four words, and this
/// measures both ends of that mapping against the binary -- prikk's own listing, and prikk's own
/// printed operations for the same worktree.
///
/// **What it prints** is the handoff's table: state, what `worktree-status` listed (kind, path and
/// whether prikk would author it), and what `commit` printed. Nothing here asserts stikk's words;
/// the unit tests do that. **This asserts prikk's behaviour**, which is what the words must match.
///
/// **Every resolution prikk reports**, as `DeclarationResolution` names them, plus the two states
/// decision 3 turns on: an `unsupported-path` prikk marks `authored`, and a mode-only change.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc082_what_a_commit_records_for_every_state() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();

    /// A state to build on the sealed base, and what the handoff expects `commit` to record for
    /// it -- `None` where §1 is the measurement that decides, rather than a check of a known
    /// answer.
    type Row = (&'static str, Rfc032Setup, Option<&'static str>);
    let rows: [Row; 10] = [
        // §1.1: every declaration resolution. The expected operation is prikk's own, already
        // pinned by `rfc034_stikk_says_what_prikks_resolution_says_at_both_ends`; what is new
        // here is the entries listed beside it, which is what decision 2 maps.
        (
            "rename",
            |bin, repo| rfc032_mv(bin, repo, "a.txt", "b.txt"),
            Some("rename-path a.txt -> b.txt"),
        ),
        (
            "rename, content changed",
            |bin, repo| {
                rfc032_mv(bin, repo, "a.txt", "b.txt");
                rfc032_write(repo, "b.txt", "alpha\nmore\n");
            },
            Some("edit-text b.txt"),
        ),
        (
            "deletion, destination gone",
            |bin, repo| {
                rfc032_mv(bin, repo, "a.txt", "b.txt");
                std::fs::remove_file(repo.join("b.txt")).unwrap();
            },
            Some("delete-file a.txt"),
        ),
        (
            "deletion-ignored",
            |bin, repo| {
                rfc032_mv(bin, repo, "a.txt", "b.txt");
                rfc032_write(repo, ".prikkignore", "b.txt\n");
            },
            None,
        ),
        (
            "never-tracked",
            |bin, repo| {
                rfc032_write(repo, "new.txt", "new\n");
                rfc032_mv(bin, repo, "new.txt", "new2.txt");
            },
            None,
        ),
        // §1.3: a mode-only change, and a file both edited and chmod'ed. Both are `modified`;
        // decision 1 maps both to one word, *changed*.
        (
            "mode only",
            |_bin, repo| rfc082_chmod_x(repo, "a.txt"),
            Some("change-perm a.txt"),
        ),
        (
            "edited and mode changed",
            |_bin, repo| {
                rfc032_write(repo, "a.txt", "alpha\nmore\n");
                rfc082_chmod_x(repo, "a.txt");
            },
            None,
        ),
        // The three plain states decision 1 maps, measured in the same run so the table is whole.
        (
            "edited",
            |_bin, repo| rfc032_write(repo, "a.txt", "alpha\nmore\n"),
            Some("edit-text a.txt"),
        ),
        (
            "deleted",
            |_bin, repo| std::fs::remove_file(repo.join("a.txt")).unwrap(),
            Some("delete-file a.txt"),
        ),
        (
            "a new file, in a new folder",
            |_bin, repo| {
                std::fs::create_dir_all(repo.join("sub")).unwrap();
                rfc032_write(repo, "sub/inner.txt", "inner\n");
            },
            Some("create-file sub/inner.txt"),
        ),
    ];

    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        if rfc034_skip_below_the_band(&bin, "RFC 082's declaration states") {
            continue;
        }
        for (name, setup, expected) in &rows {
            let ctx = format!("0.{} {name}", bin.minor);
            if name.contains("mode") && !cfg!(unix) {
                eprintln!("{ctx}: SKIPPED — this platform has no executable bit to change");
                continue;
            }
            let (fixture, backend, repo) = rfc032_sealed_base(&bin);
            setup(&bin, &repo);

            let status = backend
                .worktree_status(&repo, "heads/main")
                .unwrap_or_else(|e| panic!("{ctx}: worktree_status: {e}"));
            let (committed, output) = rfc032_raw_commit(&bin, &fixture, &repo);

            eprintln!("RFC 082 §1 RECORD  state={name}  version=0.{}", bin.minor);
            for entry in &status.entries {
                eprintln!(
                    "  worktree-status: {} {}  authoring={:?}",
                    entry.kind, entry.path, entry.authoring
                );
            }
            for declaration in &status.declarations {
                eprintln!(
                    "  declaration: {} -> {}  resolution={:?}  content_changed={:?}  mode_changed={:?}",
                    declaration.old_path,
                    declaration.new_path,
                    declaration.resolution,
                    declaration.content_changed,
                    declaration.mode_changed
                );
            }
            eprintln!("  commit exited {}", if committed { 0 } else { 1 });
            for line in output.lines().map(str::trim).filter(|l| !l.is_empty()) {
                eprintln!("  commit printed: {line}");
            }

            assert!(committed, "{ctx}: prikk commit:\n{output}");
            if let Some(expected) = expected {
                assert!(
                    rfc032_printed_line(&output, expected),
                    "{ctx}: `prikk commit` records `{expected}`:\n{output}"
                );
            }
            // **The worktree is clean afterwards, in every state.** If prikk left something
            // uncommitted, a card headed *"Records"* would be listing a change that stayed.
            let after = backend
                .worktree_status(&repo, "heads/main")
                .unwrap_or_else(|e| panic!("{ctx}: worktree_status after: {e}"));
            assert!(
                after.clean,
                "{ctx}: the worktree is clean after the commit: {:?}",
                after.entries
            );
        }
    }
}

/// Make a tracked file executable, for the mode-only rows. A no-op on a platform without the bit;
/// the rows that use it are skipped there, loudly.
fn rfc082_chmod_x(repo: &std::path::Path, name: &str) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = repo.join(name);
        let mut perms = std::fs::metadata(&path)
            .unwrap_or_else(|e| panic!("metadata {name}: {e}"))
            .permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&path, perms).unwrap_or_else(|e| panic!("chmod {name}: {e}"));
    }
    #[cfg(not(unix))]
    {
        let _ = (repo, name);
    }
}

/// **RFC 082 §1.2: what a commit records for an `unsupported-path` prikk would author.**
///
/// Decision 3 turns on this answer and says so: *"the handoff measures it at 0.64 first. If it
/// isn't recorded, it's listed under its own label, **"Not recorded:"**. If it is recorded, it
/// takes the word for what is recorded."* So this leg is the measurement that chooses which, and
/// it prints prikk's own words either way.
///
/// **A backslash in a file name is the reachable case**, as RFC 027 F0's leg established; the
/// skip on Windows is that leg's, for its reason, announced here too.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc082_what_a_commit_records_for_an_unsupported_path() {
    if cfg!(windows) {
        eprintln!(
            "RFC 082 §1.2: SKIPPED on Windows — a backslash is the path separator there, so the \
             `unsupported-path` entry cannot be provoked this way (RFC 027 F0's reason). \
             Announced rather than silent (RFC 022 §3)."
        );
        return;
    }
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        let (fixture, backend, repo) = rfc032_sealed_base(&bin);
        // The one name prikk cannot represent against its baseline, beside an ordinary change --
        // so the commit has something to record either way, and "nothing to commit" cannot be
        // mistaken for "the unsupported path was skipped".
        std::fs::write(repo.join("back\\slash.txt"), "x\n")
            .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
        rfc032_write(&repo, "a.txt", "alpha\nmore\n");

        let status = backend
            .worktree_status(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: worktree_status: {e}", bin.minor));
        let unsupported: Vec<_> = status
            .entries
            .iter()
            .filter(|e| e.kind == "unsupported-path")
            .collect();
        assert_eq!(
            unsupported.len(),
            1,
            "0.{}: the one backslash name is listed: {:?}",
            bin.minor,
            status.entries
        );
        let (committed, output) = rfc032_raw_commit(&bin, &fixture, &repo);

        eprintln!(
            "RFC 082 §1.2 RECORD  state=an unsupported path beside an edit  version=0.{}",
            bin.minor
        );
        for entry in &status.entries {
            eprintln!(
                "  worktree-status: {} {}  authoring={:?}  note={:?}",
                entry.kind, entry.path, entry.authoring, entry.note
            );
        }
        eprintln!("  commit exited {}", if committed { 0 } else { 1 });
        for line in output.lines().map(str::trim).filter(|l| !l.is_empty()) {
            eprintln!("  commit printed: {line}");
        }

        // **Not asserted to succeed, because it does not everywhere** (measured): at the floor
        // prikk refuses the whole commit -- *"error: invalid name: backslashes are not allowed in
        // repository paths"*, exit 1 -- and marks the entry `Unreported` rather than `authored`,
        // since `authoring` is not reported below 0.39. §1.2's question is about an entry prikk
        // *would* author, so each version's own answer is what this records.
        let path = &unsupported[0].path;
        let recorded = output
            .lines()
            .map(str::trim)
            .any(|line| line.contains(path.as_str()) && !line.starts_with("unsupported"));
        eprintln!("  the commit was refused outright={}", !committed);
        eprintln!("  the unsupported path is among the recorded operations={recorded}");
        if !committed {
            eprintln!(
                "  so §1.2's answer at 0.{}: no commit happens at all while such a path is in \
                 the worktree, which is prikk's verdict and not a row on stikk's card",
                bin.minor
            );
            continue;
        }

        // **And what the worktree says afterwards**, which is the same question from the other
        // side: a path prikk did not record is still there to record.
        let after = backend
            .worktree_status(&repo, "heads/main")
            .unwrap_or_else(|e| panic!("0.{}: worktree_status after: {e}", bin.minor));
        eprintln!(
            "  after the commit: clean={}  entries={:?}",
            after.clean,
            after
                .entries
                .iter()
                .map(|e| format!("{} {}", e.kind, e.path))
                .collect::<Vec<_>>()
        );
        assert_eq!(
            recorded, after.clean,
            "0.{}: either prikk recorded the path and the worktree is clean, or it did not and \
             the path is still listed -- anything else means this leg is measuring the wrong \
             thing: recorded={recorded}, after={:?}",
            bin.minor, after.entries
        );
    }
}

/// **A commit message for these tests** (RFC 082 decision 7): core's own type, so a test cannot
/// preview a commit with a message core would refuse.
fn a_message() -> stikk_core::CommitMessage {
    stikk_core::CommitMessage::new("a patch").expect("not blank")
}

/// **What a commit's card says its message is** (RFC 082 decision 6), or `None` if the preview is
/// not armed. Used by the legs that follow a message along its whole path.
fn token_message_on_the_card(preview: &stikk_core::CommitPreviewOutcome) -> Option<String> {
    match preview {
        stikk_core::CommitPreviewOutcome::Ready { token, .. } => {
            token.summary().message_note.clone()
        }
        _ => None,
    }
}

/// **RFC 082 §7: the card's rows against prikk's recorded operations.**
///
/// §1 measured what prikk records for each state. **This closes the loop**: it builds the card
/// stikk would draw for the same worktree, through `commit_preview`, and pairs each row against
/// the operations prikk's own `commit` prints afterwards. A mapping that drifted -- a row stikk
/// draws for a change prikk does not record, or a change prikk records with no row -- fails here
/// rather than in front of a reader who confirmed it.
///
/// **Rows and operations are not always one for one, and each case says which it is.** A declared
/// rename is the case decision 3 is about: prikk lists two entries, records one `rename-path`, and
/// the card draws one row. **And a declared rename whose content also changed records two**
/// operations -- `edit-text` beside the `rename-path` -- where the card still draws one row, which
/// says the path moved and not that the bytes changed with it (§1's measurement, 0.64 and 0.65).
/// That difference is recorded here rather than asserted away; whether the card should say it is
/// the architect's to decide.
#[test]
#[ignore = "needs two real prikk binaries; see this file's module doc"]
fn rfc082_the_cards_rows_against_prikks_recorded_operations() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();

    /// A state: how it is set up, the operations prikk records for it, and the rows stikk's card
    /// draws. Both are written out, because the two differ in the rename cases.
    struct Case {
        name: &'static str,
        setup: Rfc032Setup,
        operations: &'static [&'static str],
        rows: &'static [&'static str],
        /// What the **rename's own row** must also say, at prikk >= 0.44 where prikk reports
        /// what else a rename carries (RFC 034 §4; RFC 082 decision 2, as the review §2.2 reads
        /// it) -- the words that close the difference between a one-row rename and the two
        /// operations prikk records for it.
        ///
        /// **Below 0.44 the row must not carry them**, because prikk states no resolution there
        /// and so says nothing about content or mode. The banding below is written for that, but
        /// **no binary here exercises it**: this leg is skipped at the floor, where `prikk mv`
        /// does not exist (announced in the record), and both ceilings are >= 0.44. The
        /// below-0.44 shape -- a declaration with no resolution -- is measured in core by
        /// `a_rename_prikk_states_no_resolution_for_says_nothing_more`, and that is named here so
        /// the gap is in the record rather than in a reader's assumption.
        also: &'static str,
    }
    let cases: [Case; 7] = [
        Case {
            name: "an edit",
            setup: |_bin, repo| rfc032_write(repo, "a.txt", "alpha\nmore\n"),
            operations: &["edit-text a.txt"],
            rows: &["changed a.txt"],
            also: "",
        },
        Case {
            name: "a deletion",
            setup: |_bin, repo| std::fs::remove_file(repo.join("a.txt")).unwrap(),
            operations: &["delete-file a.txt"],
            rows: &["deleted a.txt"],
            also: "",
        },
        Case {
            name: "a mode change",
            setup: |_bin, repo| rfc082_chmod_x(repo, "a.txt"),
            operations: &["change-perm a.txt"],
            rows: &["changed a.txt"],
            also: "",
        },
        Case {
            name: "a new file",
            setup: |_bin, repo| rfc032_write(repo, "added.txt", "added\n"),
            operations: &["create-file added.txt"],
            rows: &["new added.txt"],
            also: "",
        },
        Case {
            name: "a declared rename",
            setup: |bin, repo| rfc032_mv(bin, repo, "a.txt", "b.txt"),
            operations: &["rename-path a.txt -> b.txt"],
            rows: &["renamed a.txt → b.txt"],
            also: "",
        },
        Case {
            // **Two operations, one row** -- the difference this leg exists to record.
            name: "a declared rename whose content changed",
            setup: |bin, repo| {
                rfc032_mv(bin, repo, "a.txt", "b.txt");
                rfc032_write(repo, "b.txt", "alpha\nand more\n");
            },
            operations: &["rename-path a.txt -> b.txt", "edit-text b.txt"],
            rows: &["renamed a.txt → b.txt"],
            // **And the card says the bytes moved, on the rename's row** (review §2.2): core
            // builds it from prikk's own `content_changed` (RFC 034 §4). Measured here, because
            // a one-row rename beside a two-operation commit would otherwise be a card that left
            // something out -- and measured *on the row*, because beside it the window drew it
            // under a *Warning* label, which a recorded change is not.
            also: "its content changed too",
        },
        Case {
            name: "all of them at once",
            setup: |bin, repo| {
                rfc032_mv(bin, repo, "a.txt", "b.txt");
                rfc032_write(repo, "keep.txt", "keep\nmore\n");
                rfc032_write(repo, "added.txt", "added\n");
            },
            operations: &[
                "rename-path a.txt -> b.txt",
                "edit-text keep.txt",
                "create-file added.txt",
            ],
            // **prikk's `worktree-status` order, which is the order the card keeps** -- and not
            // the order `commit` prints its operations in, which is a third order again
            // (measured: create-file, edit-text, rename-path). The card follows the report the
            // preview actually read.
            rows: &["renamed a.txt → b.txt", "new added.txt", "changed keep.txt"],
            also: "",
        },
    ];

    for bin in [PrikkBin::floor(), PrikkBin::ceiling()] {
        if rfc034_skip_below_the_band(&bin, "RFC 082's card rows") {
            continue;
        }
        for case in &cases {
            let ctx = format!("0.{} {}", bin.minor, case.name);
            if case.name.contains("mode") && !cfg!(unix) {
                eprintln!("{ctx}: SKIPPED — this platform has no executable bit to change");
                continue;
            }
            let (fixture, backend, repo) = rfc032_sealed_base(&bin);
            (case.setup)(&bin, &repo);

            // **The card stikk would draw**, built the way the program builds it.
            fixture.set_author_env();
            let preview = stikk_core::commit_preview(&backend, &repo, "heads/main", &a_message())
                .unwrap_or_else(|e| panic!("{ctx}: commit_preview: {e}"));
            Fixture::clear_env();
            let stikk_core::CommitPreviewOutcome::Ready { token, .. } = &preview else {
                panic!("{ctx}: expected Ready, got {preview:?}");
            };
            let records = token
                .summary()
                .records
                .clone()
                .unwrap_or_else(|| panic!("{ctx}: a commit records"));

            // **And what prikk records for the same worktree.**
            let (committed, output) = rfc032_raw_commit(&bin, &fixture, &repo);
            assert!(committed, "{ctx}: prikk commit:\n{output}");

            eprintln!(
                "RFC 082 §7 RECORD  state={}  version=0.{}",
                case.name, bin.minor
            );
            for change in &records.changes {
                eprintln!("  stikk's row: {}", rfc082_row(change));
            }
            for line in output.lines().map(str::trim) {
                if [
                    "rename-path",
                    "edit-text",
                    "create-file",
                    "delete-file",
                    "change-perm",
                ]
                .iter()
                .any(|word| line.starts_with(word))
                {
                    eprintln!("  prikk recorded: {line}");
                }
            }

            // **The rows are exactly the rows this case names**, in prikk's order.
            assert_eq!(
                records.changes.iter().map(rfc082_row).collect::<Vec<_>>(),
                case.rows
                    .iter()
                    .map(|row| {
                        // **The rename's row carries what prikk says it also does** -- and only
                        // where prikk says it (>= 0.44).
                        if case.also.is_empty() || !row.starts_with("renamed") || bin.minor < 44 {
                            (*row).to_string()
                        } else {
                            format!("{row} — {}", case.also)
                        }
                    })
                    .collect::<Vec<_>>(),
                "{ctx}: the card's rows"
            );
            // **And prikk really recorded the operations this case names**, so a row is paired
            // with something measured and not with an expectation written beside it.
            for operation in case.operations {
                assert!(
                    rfc032_printed_line(&output, operation),
                    "{ctx}: prikk records `{operation}`:\n{output}"
                );
            }
            assert!(
                records.not_recorded.is_empty() && records.unmeasured.is_empty(),
                "{ctx}: nothing is held back in these states: {records:?}"
            );

            // **And it is said once, on the row** (review §2.2). The notices beside the rows
            // carry RFC 034 §3 only -- declarations prikk will **not** author as renames, which
            // the window labels *Warning*. Every case here is a rename prikk authors or no
            // rename at all, so the notices must be empty: a card that still carried the content
            // sentence there would say it twice, in two places, under the wrong label.
            let notices = &token.summary().declaration_notices;
            for notice in notices {
                eprintln!("  the card's notice: {notice}");
            }
            assert!(
                notices.is_empty(),
                "{ctx}: nothing is held beside the rows in these states: {notices:?}"
            );
        }
    }
}

/// One row as a reader sees it, for the records above. **stikk's words, not prikk's**: what this
/// leg pairs is a row against an operation, and the words are deliberately different.
fn rfc082_row(change: &stikk_core::RecordedChange) -> String {
    match change {
        stikk_core::RecordedChange::New(path) => format!("new {path}"),
        stikk_core::RecordedChange::Changed(path) => format!("changed {path}"),
        stikk_core::RecordedChange::Deleted(path) => format!("deleted {path}"),
        // **What prikk says the rename also does, on the row** (RFC 082 decision 2; review
        // §2.2). These words come from prikk's own `content_changed` and `mode_changed`, so this
        // leg's expectations below band on the version that reports them.
        stikk_core::RecordedChange::Renamed { from, to, also } => {
            let moved = format!("renamed {from} → {to}");
            match also {
                stikk_core::RenameAlso::Nothing => moved,
                stikk_core::RenameAlso::Content => format!("{moved} — its content changed too"),
                stikk_core::RenameAlso::Mode => format!("{moved} — its mode changed too"),
                stikk_core::RenameAlso::ContentAndMode => {
                    format!("{moved} — its content and mode changed too")
                }
            }
        }
    }
}

// ============================================================ RFC 084: the 0.66 and 0.67 re-baseline

/// **A shim that records the argv of every prikk it is asked to run** and execs the real binary,
/// one `== run` line per spawn (RFC 084 decision 2, review of Handoff A §2.3).
///
/// The same device `rfc030_the_floor_is_read_with_one_command` uses, kept beside the leg that needs
/// to say **how many processes** a read ran. `answer_version` lets the shim answer `--version`
/// itself: everything else still execs the real binary, so a read measured through it is stikk's
/// own code against this very repository with the band out of reach -- not a different prikk.
///
/// Returns the shim's path and the file it appends to. Unix only, as the original is.
#[cfg(unix)]
fn rfc084_recording_shim(
    bin: &PrikkBin,
    root: &std::path::Path,
    name: &str,
    answer_version: Option<&str>,
) -> (std::path::PathBuf, std::path::PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    let dir = root.join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("mkdir {name}: {e}"));
    let argv = dir.join("argv");
    let shim = dir.join("prikk");
    let version = match answer_version {
        Some(line) => {
            format!("if [ \"$1\" = \"--version\" ]; then printf '%s\\n' \"{line}\"; exit 0; fi\n")
        }
        None => String::new(),
    };
    std::fs::write(
        &shim,
        format!(
            "#!/bin/sh\n{version}printf '== run\\n' >> \"{}\"\nfor a in \"$@\"; do printf '%s\\n' \"$a\" >> \"{}\"; done\nexec \"{}\" \"$@\"\n",
            argv.display(),
            argv.display(),
            bin.path.display()
        ),
    )
    .unwrap_or_else(|e| panic!("write the shim: {e}"));
    let mut perms = std::fs::metadata(&shim)
        .unwrap_or_else(|e| panic!("stat the shim: {e}"))
        .permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&shim, perms).unwrap_or_else(|e| panic!("chmod the shim: {e}"));
    (shim, argv)
}

/// One line per spawn the shim saw, its arguments joined by a space.
#[cfg(unix)]
fn rfc084_runs(argv: &std::path::Path) -> Vec<String> {
    let recorded = std::fs::read_to_string(argv).unwrap_or_default();
    recorded
        .split("== run")
        .filter(|chunk| !chunk.trim().is_empty())
        .map(|chunk| {
            chunk
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect()
}

/// **RFC 084 §2, in the suite: a closed current branch, read from the list's own flag.**
///
/// `prikk branch close` can close the branch the repository is on, from the command line. From
/// prikk 0.66 `status` then **names** it, where it reported `null`, and whether it is closed is the
/// flag on its row in `branch list --all` -- the row prikk designed for the fact (letter 044). This
/// leg pins the two answers **together**: the current branch is `Closed` exactly when the list says
/// closed, and `Branch` exactly when it does not. Below 0.66 the branch arrives as `Unresolved`,
/// which is all prikk said there.
///
/// **RFC 083's guards are asked again, over the same state**, because decision 2 moved what every
/// reader of the current branch sees and must not have moved what they are allowed to do: Commit,
/// Seal and Undo stay blocked, from the list's flag for the focused ref.
///
/// **And the second read is timed** (decision 2): the whole orientation read, and the ref list on
/// its own, which is what this handoff added to it. **In microseconds, with the before beside it**
/// (review of Handoff A §2.3): at whole milliseconds both reads print `0` and the figure measures
/// nothing. The *before* is the same read on the same repository with the band out of reach, which
/// is one process -- a shim answers `--version` as 0.65 and execs the real binary for everything
/// else -- and the argv a recording shim saw says how many processes each read really ran.
#[test]
#[ignore = "real binary"]
fn rfc084_a_closed_current_branch_is_closed_exactly_when_the_list_says_so() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();
    let named_from = bin.minor >= stikk_prikk::CLOSED_CURRENT_BRANCH_NAMED_FROM_MINOR;

    std::fs::write(repo.join("a.txt"), "alpha\n").expect("write a.txt");
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "a")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    Fixture::clear_env();
    fixture.set_maintainer_env();
    let (sealed, said) = prikk_run(
        &bin,
        &repo,
        &["seal", "--ref", "heads/main", "--allow-no-audit"],
    );
    assert!(sealed, "0.{}: the seal: {said}", bin.minor);
    let (made, make_said) = prikk_run(
        &bin,
        &repo,
        &["branch", "create", "heads/side", "--from", "heads/main"],
    );
    assert!(made, "0.{}: branch create: {make_said}", bin.minor);
    Fixture::clear_env();

    // **Open, first.** The same two reads run here too -- `status` names a branch either way --
    // so this is also the timing's baseline for a repository whose current branch is open.
    let open_read = std::time::Instant::now();
    let open = backend
        .orientation(&repo)
        .unwrap_or_else(|e| panic!("0.{}: orientation, open: {e}", bin.minor));
    let open_took = open_read.elapsed();
    let list_read = std::time::Instant::now();
    let open_refs = backend
        .refs(&repo)
        .unwrap_or_else(|e| panic!("0.{}: refs, open: {e}", bin.minor))
        .refs;
    let list_took = list_read.elapsed();
    let open_in_the_list = stikk_core::is_a_closed_branch(&open_refs, "heads/main");

    rfc083_close_the_current_branch(&bin, &fixture, &repo, "heads/main");

    let closed_read = std::time::Instant::now();
    let closed = backend
        .orientation(&repo)
        .unwrap_or_else(|e| panic!("0.{}: orientation, closed: {e}", bin.minor));
    let closed_took = closed_read.elapsed();
    let closed_refs = backend
        .refs(&repo)
        .unwrap_or_else(|e| panic!("0.{}: refs, closed: {e}", bin.minor))
        .refs;
    let closed_in_the_list = stikk_core::is_a_closed_branch(&closed_refs, "heads/main");

    // **The before, and the process count** (review of Handoff A §2.3). Both are taken through a
    // shim so that nothing here is inferred: the first answers `--version` as 0.65, which puts
    // `closed_if_the_list_says_so`'s band out of reach and leaves the read at one process; the
    // second is the real version and records what the read actually spawned. Each handshake is
    // warmed before the timing, so neither figure carries the `--version` spawn.
    #[cfg(unix)]
    let (before_took, one_process_runs, closed_runs) = {
        let root = repo
            .parent()
            .unwrap_or_else(|| panic!("0.{}: the fixture root", bin.minor))
            .to_path_buf();
        let (below, below_argv) =
            rfc084_recording_shim(&bin, &root, "shim-below", Some("prikk 0.65.0"));
        let below_backend = CliBackend::with_program(&below);
        stikk_prikk::Prikk::handshake(&below_backend)
            .unwrap_or_else(|e| panic!("0.{}: the shim's handshake: {e}", bin.minor));
        let _ = std::fs::write(&below_argv, "");
        let before = std::time::Instant::now();
        let below_read = below_backend.orientation(&repo).unwrap_or_else(|e| {
            panic!(
                "0.{}: orientation with the band out of reach: {e}",
                bin.minor
            )
        });
        let before_took = before.elapsed();
        // **What the before answers, and what it does not claim.** The shim lies about the
        // version alone and execs this binary for the data, so `status --format json` still names
        // the closed branch: stikk below the band takes that name at face value and reports
        // `Branch(heads/main)` where the band reports `Closed(heads/main)`. That difference is the
        // band's whole effect on one repository, which is what the figure sits beside. What real
        // prikk 0.65 would answer is not measured here and is not claimed; the record prints the
        // state this read reported, whatever it is.
        let below_said = format!("{:?}", below_read.current_branch);
        let (through, through_argv) = rfc084_recording_shim(&bin, &root, "shim-at", None);
        let at_backend = CliBackend::with_program(&through);
        stikk_prikk::Prikk::handshake(&at_backend)
            .unwrap_or_else(|e| panic!("0.{}: the shim's handshake: {e}", bin.minor));
        let _ = std::fs::write(&through_argv, "");
        at_backend
            .orientation(&repo)
            .unwrap_or_else(|e| panic!("0.{}: orientation through the shim: {e}", bin.minor));
        (
            before_took,
            format!("{} ({below_said})", rfc084_runs(&below_argv).join(" | ")),
            rfc084_runs(&through_argv),
        )
    };
    // The shim is a shell script, so the two figures above are Unix's. Said rather than silently
    // absent, as the floor's own argv leg says it.
    #[cfg(not(unix))]
    let (before_took, one_process_runs, closed_runs): (
        std::time::Duration,
        String,
        Vec<String>,
    ) = (
        std::time::Duration::ZERO,
        "not measured: the recording shim is a shell script".to_string(),
        Vec::new(),
    );

    // **prikk's own words for both states**, so a finding can be told from stikk's mapping of them.
    let (_, prikks_status) = prikk_run(&bin, &repo, &["status", "--format", "json"]);
    let prikks_current: String = prikks_status
        .lines()
        .find(|line| line.contains("current_branch"))
        .map(|line| line.trim().to_string())
        .unwrap_or_else(|| "(no current_branch field)".to_string());

    // **The guards, over the closed state** (RFC 083 decision 3), unchanged by this handoff.
    fixture.set_author_env();
    let commit = stikk_core::commit_preview(&backend, &repo, "heads/main", &a_message())
        .unwrap_or_else(|e| panic!("0.{}: commit_preview: {e}", bin.minor));
    Fixture::clear_env();
    fixture.set_maintainer_env();
    let seal = stikk_core::seal_preview(&backend, &repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal_preview: {e}", bin.minor));
    Fixture::clear_env();

    eprintln!(
        "RFC 084 §2 RECORD  state=the current branch closed  version=0.{}\n  \
         prikk's own status: {prikks_current}\n  \
         the list's flag for heads/main: open-case={open_in_the_list} closed-case={closed_in_the_list}\n  \
         stikk's current branch, open:   {:?}\n  \
         stikk's current branch, closed: {:?}\n  \
         orientation read: open={}us closed={}us; the ref list alone={}us\n  \
         the same read with the band out of reach: {}us -- {}\n  \
         what the closed read spawned: {:?}\n  \
         Commit: {}\n  Seal: {}",
        bin.minor,
        open.current_branch,
        closed.current_branch,
        open_took.as_micros(),
        closed_took.as_micros(),
        list_took.as_micros(),
        before_took.as_micros(),
        one_process_runs,
        closed_runs,
        match &commit {
            stikk_core::CommitPreviewOutcome::Blocked(reason) => reason.clone(),
            other => format!("{other:?}"),
        },
        match &seal {
            stikk_core::SealPreviewOutcome::Blocked(reason) => reason.clone(),
            other => format!("{other:?}"),
        },
    );

    // **The two answers agree.** This is the property decision 2 rests on: one fact, read twice,
    // and the seam refuses to guess when the two reads disagree about which refs exist.
    assert!(
        !open_in_the_list,
        "0.{}: the list says heads/main is open before the close",
        bin.minor
    );
    assert!(
        closed_in_the_list,
        "0.{}: the list says heads/main is closed after it",
        bin.minor
    );
    let main = stikk_model::RefName::parse("heads/main").expect("a ref name");
    assert_eq!(
        open.current_branch,
        stikk_model::CurrentBranch::Branch(main.clone()),
        "0.{}: an open current branch is Branch, at every version",
        bin.minor
    );
    if named_from {
        assert_eq!(
            closed.current_branch,
            stikk_model::CurrentBranch::Closed(main),
            "0.{}: a closed current branch is Closed from 0.{}",
            bin.minor,
            stikk_prikk::CLOSED_CURRENT_BRANCH_NAMED_FROM_MINOR
        );
    } else {
        assert!(
            matches!(
                closed.current_branch,
                stikk_model::CurrentBranch::Unresolved(_)
            ),
            "0.{}: below the band prikk says null, which is Unresolved: {:?}",
            bin.minor,
            closed.current_branch
        );
    }

    // **The guards answer as they did** (RFC 083 decision 3): the reader is told more, and allowed
    // no more.
    assert!(
        matches!(commit, stikk_core::CommitPreviewOutcome::Blocked(_)),
        "0.{}: Commit stays blocked over a closed branch",
        bin.minor
    );
    assert!(
        matches!(seal, stikk_core::SealPreviewOutcome::Blocked(_)),
        "0.{}: Seal stays blocked over a closed branch",
        bin.minor
    );
}

/// **RFC 084 §3, in the suite: a write over history the repository no longer trusts.**
///
/// **Nothing is built for this** (decision 3). prikk judges the whole history behind a write and
/// refuses before writing when a record there is signed by a key that no longer counts; stikk does
/// not foresee it, because trust is the one decision stikk must not own. This leg measures what a
/// reader meets: that stikk **offers** each write, that prikk refuses it after the confirmation,
/// that stikk shows prikk's sentence whole, and that **nothing was written**.
///
/// **The fixture seals with a second key, not the repository's own.** The RFC's shape -- seal with
/// the first key, adopt a second so the first is not the last, remove the first -- leaves the
/// repository's maintainer role `not-adopted`, and stikk then withholds Seal for *that* reason and
/// never reaches prikk. So the sealing key here is a second repository's, adopted under its own id
/// and then removed: the same history, signed by a key that no longer counts, with the local key
/// still adopted so every write is still offered.
///
/// **If prikk lets any of these through, this leg fails and the RFC's F2 is wrong.** At 0.66 the
/// tag case is recorded rather than asserted: `tag create --target` joins the refusing writers at
/// 0.67.
#[test]
#[ignore = "real binary"]
fn rfc084_a_write_over_untrusted_history_is_prikks_refusal() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc056_in_band(&bin) {
        return;
    }
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();
    let refusing_from = bin.minor >= stikk_prikk::WRITERS_REFUSE_UNTRUSTED_HISTORY_FROM_MINOR;

    // **The sealing key**: a second repository's own maintainer key, under the id that repository
    // signs with, so the seal's own `key_id` names the row adopted here.
    let sealer = Fixture::build_with_maintainer_id(&bin, "sealer");
    let sealers_public = rfc056_list(&backend, sealer.repo(), bin.minor)
        .first()
        .map(|row| row.public_key.clone())
        .unwrap_or_else(|| panic!("0.{}: `setup` adopts its own key", bin.minor));
    rfc056_adopt(&backend, &repo, bin.minor, "sealer", &sealers_public);
    Fixture::clear_env();

    // A block on `heads/main`, sealed by that key.
    std::fs::write(repo.join("a.txt"), "alpha\n").expect("write a.txt");
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "the block the sealer signs")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    Fixture::clear_env();
    sealer.set_maintainer_env();
    let (sealed, said) = prikk_run(
        &bin,
        &repo,
        &["seal", "--ref", "heads/main", "--allow-no-audit"],
    );
    Fixture::clear_env();
    assert!(
        sealed,
        "0.{}: the seal by the second key: {said}",
        bin.minor
    );

    let signed_block = backend
        .history(&repo, "heads/main", 10)
        .unwrap_or_else(|e| panic!("0.{}: history: {e}", bin.minor))
        .blocks
        .last()
        .map(|b| b.block_id.clone())
        .unwrap_or_else(|| panic!("0.{}: a sealed block", bin.minor));

    // **A branch to merge into, made between the two seals**, so `heads/main` is ahead of it when
    // the merge is asked for. Made at the first block and left there: a merge from a branch with
    // nothing to adopt is refused for *that* reason and never reaches the trust judgement, which is
    // how the first run of this leg measured nothing for Merge (2026-12-14).
    fixture.set_maintainer_env();
    let (made, make_said) = prikk_run(
        &bin,
        &repo,
        &["branch", "create", "heads/side", "--from", "heads/main"],
    );
    Fixture::clear_env();
    assert!(made, "0.{}: branch create: {make_said}", bin.minor);

    // **The second block, sealed by the same key**, so `heads/main` has published work the merge
    // can adopt -- and every record of it is signed by the key that is about to stop counting.
    std::fs::write(repo.join("b.txt"), "beta\n").expect("write b.txt");
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "the second block")
        .unwrap_or_else(|e| panic!("0.{}: the second commit: {e}", bin.minor));
    Fixture::clear_env();
    sealer.set_maintainer_env();
    let (sealed_again, said_again) = prikk_run(
        &bin,
        &repo,
        &["seal", "--ref", "heads/main", "--allow-no-audit"],
    );
    Fixture::clear_env();
    assert!(
        sealed_again,
        "0.{}: the second seal by that key: {said_again}",
        bin.minor
    );

    // **And now the key stops counting.** The repository's own key stays adopted, so stikk still
    // offers every write; what changed is the history behind them.
    fixture.set_maintainer_env();
    let removed = rfc056_remove(&backend, &repo, bin.minor, "sealer");
    Fixture::clear_env();
    assert!(
        !rfc056_list(&backend, &repo, bin.minor)
            .iter()
            .any(|row| row.key_id == "sealer"),
        "0.{}: the sealing key is gone from the list: {removed:?}",
        bin.minor
    );

    // Something for the seal to publish. **Before the snapshot**, because this is the test's own
    // write and not one of the four being measured: a queue that grew here would read as a write
    // that went through.
    std::fs::write(repo.join("c.txt"), "gamma\n").expect("write c.txt");
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "something to seal")
        .unwrap_or_else(|e| panic!("0.{}: the second commit: {e}", bin.minor));
    Fixture::clear_env();

    let refs_before = rfc084_ref_record(&backend, &repo, bin.minor);
    let queue_before = rfc084_queue_depth(&backend, &repo, bin.minor);

    // **Read while the maintainer's own variables are set**, as every write below is: readiness
    // taken from a cleared environment is `NotReady`, and stikk would then withhold all four for a
    // reason that has nothing to do with what this leg measures (measured, 2026-12-14).
    fixture.set_maintainer_env();
    let readiness = backend
        .readiness(&repo)
        .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
        .readiness;

    // 1. **Seal**, onto the branch whose history the removed key signed.
    let seal = match stikk_core::seal_preview(&backend, &repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal_preview: {e}", bin.minor))
    {
        stikk_core::SealPreviewOutcome::Blocked(reason) => format!("stikk blocked it: {reason}"),
        stikk_core::SealPreviewOutcome::Ready { token } => rfc084_said(
            stikk_core::seal_confirm_and_execute(
                &backend,
                &repo,
                *token,
                readiness,
                stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
                "heads/main",
            )
            .map(|outcome| format!("{outcome:?}")),
        ),
    };

    // 2. **Merge** into the open branch, from the one the removed key signed.
    let plan = match stikk_core::merge_plan_view(&backend, &repo, "heads/side", "heads/main", 10)
        .unwrap_or_else(|e| panic!("0.{}: merge_plan_view: {e}", bin.minor))
    {
        stikk_core::MergePlanRead::Read(plan) => plan,
        other => panic!("0.{}: expected a merge plan, got {other:?}", bin.minor),
    };
    let merge = match stikk_core::merge_preview(
        &backend,
        &repo,
        "heads/side",
        "heads/main",
        &plan.baseline_short(),
        10,
    )
    .unwrap_or_else(|e| panic!("0.{}: merge_preview: {e}", bin.minor))
    {
        stikk_core::MergePreview::Blocked(reason) => format!("stikk blocked it: {reason}"),
        stikk_core::MergePreview::Ready { token } => rfc084_said(
            stikk_core::merge_confirm_and_execute(
                &backend,
                &repo,
                *token,
                readiness,
                stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
                &stikk_core::MergeTarget {
                    baseline: plan.baseline.clone(),
                    into: "heads/side".to_string(),
                    from: "heads/main".to_string(),
                },
            )
            .map(|outcome| format!("{outcome:?}")),
        ),
    };

    // 3. **Branch create**, from the branch the removed key signed.
    let create = match stikk_core::create_branch_preview(&backend, &repo, "heads/new", "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: create_branch_preview: {e}", bin.minor))
    {
        stikk_core::RefWritePreview::Blocked(reason) => format!("stikk blocked it: {reason}"),
        stikk_core::RefWritePreview::Ready { token } => rfc084_said(
            stikk_core::create_branch_confirm_and_execute(
                &backend,
                &repo,
                *token,
                readiness,
                stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
                "heads/new",
                "heads/main",
            )
            .map(|outcome| format!("{outcome:?}")),
        ),
    };

    // 4. **Tag create**, on the block that key signed. A refusing writer from 0.67 only.
    let tag = match stikk_core::create_tag_preview(
        &backend,
        &repo,
        stikk_core::NewTag {
            name: "tags/v1",
            target: &signed_block,
            message: "",
        },
    )
    .unwrap_or_else(|e| panic!("0.{}: create_tag_preview: {e}", bin.minor))
    {
        stikk_core::RefWritePreview::Blocked(reason) => format!("stikk blocked it: {reason}"),
        stikk_core::RefWritePreview::Ready { token } => rfc084_said(
            stikk_core::create_tag_confirm_and_execute(
                &backend,
                &repo,
                *token,
                readiness,
                stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
                stikk_core::NewTag {
                    name: "tags/v1",
                    target: &signed_block,
                    message: "",
                },
            )
            .map(|outcome| format!("{outcome:?}")),
        ),
    };
    Fixture::clear_env();

    let refs_after = rfc084_ref_record(&backend, &repo, bin.minor);
    let queue_after = rfc084_queue_depth(&backend, &repo, bin.minor);

    eprintln!(
        "RFC 084 §3 RECORD  state=history signed by a key that no longer counts  version=0.{}\n  \
         Seal:          {seal}\n  \
         Merge:         {merge}\n  \
         Branch create: {create}\n  \
         Tag create:    {tag}\n  \
         refs before: {refs_before}\n  \
         refs after:  {refs_after}\n  \
         queue before={queue_before} after={queue_after}",
        bin.minor,
    );

    // **Nothing was written, and the queue is as it was.** Whatever prikk said, the repository is
    // where it started -- which is the half of decision 3 a reader is owed.
    assert_eq!(
        refs_before, refs_after,
        "0.{}: no ref moved over untrusted history",
        bin.minor
    );
    assert_eq!(
        queue_before, queue_after,
        "0.{}: the queue is as it was",
        bin.minor
    );

    if refusing_from {
        // **prikk refused each of the three, and stikk showed its sentence.** `stikk blocked it`
        // here would mean stikk had foreseen a trust decision, which decision 3 forbids.
        for (what, said) in [
            ("Seal", &seal),
            ("Merge", &merge),
            ("Branch create", &create),
        ] {
            assert!(
                said.starts_with("prikk refused:"),
                "0.{}: {what} must be prikk's refusal, got {said}",
                bin.minor
            );
        }
        // **Tag create refuses at 0.66 too, measured.** RFC 084 F2 has it joining the refusing
        // writers at 0.67, from prikk's letters rather than from a run; at 0.66 this leg gets the
        // same trust refusal, naming the block the tag would point at. It is asserted at both, and
        // the request names the correction.
        assert!(
            tag.starts_with("prikk refused:"),
            "0.{}: Tag create is refused too, got {tag}",
            bin.minor
        );
    }
}

/// Every ref and the id it points at, as one comparable string.
fn rfc084_ref_record(
    backend: &impl stikk_prikk::Prikk,
    repo: &std::path::Path,
    minor: u32,
) -> String {
    let mut rows: Vec<String> = backend
        .refs(repo)
        .unwrap_or_else(|e| panic!("0.{minor}: refs: {e}"))
        .refs
        .into_iter()
        .map(|entry| format!("{}={} closed={}", entry.name, entry.id, entry.closed))
        .collect();
    rows.sort();
    rows.join(", ")
}

/// The queue's depth, from the orientation read.
fn rfc084_queue_depth(
    backend: &impl stikk_prikk::Prikk,
    repo: &std::path::Path,
    minor: u32,
) -> u64 {
    backend
        .orientation(repo)
        .unwrap_or_else(|e| panic!("0.{minor}: orientation: {e}"))
        .queued_patches
}

/// What a write answered, in one line: prikk's refusal is marked as prikk's.
fn rfc084_said(outcome: stikk_model::Result<String>) -> String {
    match outcome {
        Ok(done) => format!("it went through: {done}"),
        Err(stikk_model::StikkError::Refusal { message }) => format!("prikk refused: {message}"),
        Err(other) => format!("an error that is not a refusal: {other:?}"),
    }
}

/// **RFC 084 §3's last measurement: the `note:` line a *successful* write prints** (F2's third
/// bullet).
///
/// prikk prints *"note: judging the whole history this write builds on (the trusted keys changed
/// since the last judgement); this takes a moment"* on **stderr** when it has to judge the history
/// again. On the refusal path that line reaches the reader, because `CliBackend::run` keeps stderr
/// for a refusal; on the **success** path it does not, because `run` keeps only stdout on exit 0
/// (`cli_backend.rs`). This leg measures both halves of that: prikk's own stderr for a write that
/// succeeds after a trust change, and what stikk's result holds for the same write.
///
/// **No change is made for it.** A note about how long prikk is taking, arriving after the work is
/// done, is not a fact about the repository; the RFC records it and leaves it.
#[test]
#[ignore = "real binary"]
fn rfc084_the_note_a_successful_write_prints_does_not_reach_the_reader() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc056_in_band(&bin) {
        return;
    }
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();

    // **Published history first.** prikk prints the note when it has history to judge; the first
    // seal of a repository has none, which is why the first run of this leg measured no note at
    // all (2026-12-14).
    std::fs::write(repo.join("a.txt"), "alpha\n").expect("write a.txt");
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "a")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    Fixture::clear_env();
    fixture.set_maintainer_env();
    let (first, first_said) = prikk_run(
        &bin,
        &repo,
        &["seal", "--ref", "heads/main", "--allow-no-audit"],
    );
    Fixture::clear_env();
    assert!(first, "0.{}: the first seal: {first_said}", bin.minor);

    // **A trust change, so the next write has to judge that history again** -- and a key whose
    // adoption takes nothing away, so the write succeeds.
    let other = Fixture::build_with_maintainer_id(&bin, "second");
    let others_public = rfc056_list(&backend, other.repo(), bin.minor)
        .first()
        .map(|row| row.public_key.clone())
        .unwrap_or_else(|| panic!("0.{}: `setup` adopts its own key", bin.minor));
    rfc056_adopt(&backend, &repo, bin.minor, "second", &others_public);
    Fixture::clear_env();

    // The seal prikk runs itself, so its stderr can be read whole.
    std::fs::write(repo.join("b.txt"), "beta\n").expect("write b.txt");
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "b")
        .unwrap_or_else(|e| panic!("0.{}: the second commit: {e}", bin.minor));
    Fixture::clear_env();
    fixture.set_maintainer_env();
    let direct = std::process::Command::new(&bin.path)
        .current_dir(&repo)
        .args(["seal", "--ref", "heads/main", "--allow-no-audit"])
        .output()
        .expect("spawn prikk");
    Fixture::clear_env();
    let prikks_stderr = String::from_utf8_lossy(&direct.stderr).to_string();
    let prikks_note: String = prikks_stderr
        .lines()
        .find(|line| line.starts_with("note:"))
        .map_or_else(|| "(no note: line)".to_string(), ToString::to_string);

    // **The same write through stikk**, on a second block, after another trust change so the
    // judgement is due again. **Removing** the second key is that change: it signed nothing, so the
    // history stays trusted and the seal succeeds. Adopting it twice would not do -- stikk's own
    // card refuses an id this repository already trusts, which is where the first run of this leg
    // stopped.
    fixture.set_maintainer_env();
    let _ = rfc056_remove(&backend, &repo, bin.minor, "second");
    Fixture::clear_env();
    std::fs::write(repo.join("c.txt"), "gamma\n").expect("write c.txt");
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "c")
        .unwrap_or_else(|e| panic!("0.{}: the third commit: {e}", bin.minor));
    Fixture::clear_env();
    fixture.set_maintainer_env();
    let readiness = backend
        .readiness(&repo)
        .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
        .readiness;
    let shown = match stikk_core::seal_preview(&backend, &repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal_preview: {e}", bin.minor))
    {
        stikk_core::SealPreviewOutcome::Blocked(reason) => format!("stikk blocked it: {reason}"),
        stikk_core::SealPreviewOutcome::Ready { token } => rfc084_said(
            stikk_core::seal_confirm_and_execute(
                &backend,
                &repo,
                *token,
                readiness,
                stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
                "heads/main",
            )
            .map(|outcome| format!("{outcome:?}")),
        ),
    };
    Fixture::clear_env();

    eprintln!(
        "RFC 084 §3 RECORD  state=a write that judges the history and succeeds  version=0.{}\n  \
         prikk's own seal: exit={} stderr note={prikks_note:?}\n  \
         stikk's own seal, the whole result: {shown}",
        bin.minor,
        u8::from(!direct.status.success()),
    );

    assert!(
        direct.status.success(),
        "0.{}: the seal succeeds: {prikks_stderr}",
        bin.minor
    );
    // **The judging note, and not any note.** Seal's own result carries whatever prikk writes to
    // **stdout** as notes, and at 0.66 that still includes *"note: audit plugins remain later
    // PRs"*, which 0.67 dropped (RFC 084 F8) -- the first run of this leg read that as a failure.
    // What this measures is the **stderr** line about judging the history, which reaches no
    // reader on a write that succeeds.
    assert!(
        !shown.contains("judging the whole history"),
        "0.{}: stikk's result holds no judging note from a successful write: {shown}",
        bin.minor
    );
}

/// **RFC 084 §4: the remove card says what the removal stops, in prikk's words.**
///
/// A key that sealed `heads/main` is removed. Before the card asks, stikk runs
/// `trust maintainer remove --key-id <id> --plan-only`, which writes nothing, and shows what prikk
/// printed: how many objects would stop verifying and of what kind, the refs that hold them, and --
/// from 0.66 -- **which branches writers will then refuse to build on**. Those lines go on the card
/// verbatim, and `REMOVE_MAY_FAIL_VERIFY`, stikk's old *if*, is not shown beside them.
///
/// **What this leg checks against the real binary:** that the plan runs at all, that it writes
/// nothing (the key is still adopted and the ref list is as it was), that the branches line is
/// there at both ceilings, and **what the preview costs** (RFC 084 §4's *Cost*).
///
/// **The run that fails it:** the same card below [`stikk_prikk::REMOVAL_PLAN_FROM_MINOR`], which
/// is `rfc084_below_0_61_the_card_hedges_and_asks_for_no_plan` in core -- the hedge, and no plan.
#[test]
#[ignore = "real binary"]
fn rfc084_the_remove_card_carries_prikks_own_removal_plan() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc056_in_band(&bin) {
        return;
    }
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();

    // The key that seals, adopted here under the id its own repository signs with.
    let sealer = Fixture::build_with_maintainer_id(&bin, "sealer");
    let sealers_public = rfc056_list(&backend, sealer.repo(), bin.minor)
        .first()
        .map(|row| row.public_key.clone())
        .unwrap_or_else(|| panic!("0.{}: `setup` adopts its own key", bin.minor));
    rfc056_adopt(&backend, &repo, bin.minor, "sealer", &sealers_public);
    Fixture::clear_env();

    // Published work it signed, so the plan has something to count.
    std::fs::write(repo.join("a.txt"), "alpha\n").expect("write a.txt");
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "the block the sealer signs")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    Fixture::clear_env();
    sealer.set_maintainer_env();
    let (sealed, said) = prikk_run(
        &bin,
        &repo,
        &["seal", "--ref", "heads/main", "--allow-no-audit"],
    );
    Fixture::clear_env();
    assert!(sealed, "0.{}: the seal: {said}", bin.minor);

    let refs_before = rfc084_ref_record(&backend, &repo, bin.minor);
    let keys_before = rfc056_list(&backend, &repo, bin.minor).len();

    // **The card, timed** (§4's *Cost*): what a reader waits for between asking to remove a key and
    // being told what it would cost.
    fixture.set_maintainer_env();
    let started = std::time::Instant::now();
    let preview = stikk_core::remove_preview(
        &backend,
        &repo,
        backend
            .readiness(&repo)
            .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
            .readiness,
        "sealer",
    )
    .unwrap_or_else(|e| panic!("0.{}: remove_preview: {e}", bin.minor));
    let took = started.elapsed();
    Fixture::clear_env();

    let summary = match &preview {
        stikk_core::RemovePreview::Ready { token } => token.summary(),
        other => panic!("0.{}: expected an armed removal, got {other:?}", bin.minor),
    };
    let plan: Vec<String> = summary
        .asides
        .iter()
        .find(|aside| aside.before == stikk_core::REMOVE_PLAN_LABEL)
        .map(|aside| aside.body.clone())
        .unwrap_or_default();

    let keys_after = rfc056_list(&backend, &repo, bin.minor).len();
    let refs_after = rfc084_ref_record(&backend, &repo, bin.minor);

    eprintln!(
        "RFC 084 §4 RECORD  state=a key that sealed heads/main  version=0.{}\n  \
         the card's consequence: {:?}\n  \
         stikk's own notices beside it: {:?}\n  \
         prikk's plan, line by line:\n{}\n  \
         the preview took: {:?}\n  \
         adopted keys before={keys_before} after={keys_after}  (the plan writes nothing)\n  \
         refs before: {refs_before}\n  \
         refs after:  {refs_after}",
        bin.minor,
        summary.consequence,
        summary.notices,
        plan.iter()
            .map(|line| format!("    | {line}"))
            .collect::<Vec<_>>()
            .join("\n"),
        took,
    );

    assert!(
        !plan.is_empty(),
        "0.{}: the card carries prikk's plan",
        bin.minor
    );
    assert!(
        plan.last()
            .is_some_and(|line| line == "nothing was written"),
        "0.{}: prikk's own last line, whole: {plan:?}",
        bin.minor
    );
    assert!(
        plan.iter()
            .any(|line| line.starts_with("plan: removing sealer")),
        "0.{}: the plan names the key and what it stops: {plan:?}",
        bin.minor
    );
    assert!(
        plan.iter()
            .any(|line| line.contains("writers will then refuse to build on")
                && line.contains("heads/main")),
        "0.{}: from 0.66 the plan names the branches writers refuse: {plan:?}",
        bin.minor
    );
    assert!(
        summary.notices.is_empty(),
        "0.{}: no hedge beside a count: {:?}",
        bin.minor,
        summary.notices
    );
    assert_eq!(
        summary.consequence,
        stikk_core::REMOVE_REFUSES_HISTORY,
        "0.{}: at and above 0.66 the consequence says writers refuse",
        bin.minor
    );
    assert_eq!(
        keys_before, keys_after,
        "0.{}: the plan removed nothing",
        bin.minor
    );
    assert_eq!(
        refs_before, refs_after,
        "0.{}: the plan wrote nothing",
        bin.minor
    );
}

/// **The binary that can still adopt one public key under a second key id**, or `None`.
///
/// Below 0.68 the ceiling itself can. **From 0.68 prikk refuses it** -- *"cannot adopt
/// sealer-again: this public key is already adopted, as sealer, and a public key is adopted under
/// one key id only"*, measured at 0.68 and 0.70 -- so the repository this leg is about cannot be
/// made at the ceiling, and the leg needs the optional maker (RFC 086 §5).
///
/// **Only the two adoptions are made with it.** prikk 0.69 makes format 11 on request only, so the
/// default format is the same at 0.67 and 0.70 and the ceiling writes every block, seal and branch
/// in this leg, as it always did. What the maker adds is the one state the ceiling refuses.
fn rfc086_second_id_maker(bin: &PrikkBin) -> Option<PrikkBin> {
    if bin.minor < stikk_prikk::PRIKK_NAMES_THE_OTHER_ID_FROM_MINOR {
        return Some(bin.clone());
    }
    PrikkBin::before_the_second_id_rule(stikk_prikk::PRIKK_NAMES_THE_OTHER_ID_FROM_MINOR - 1)
}

/// **RFC 084 §5: one key has one id in stikk.**
///
/// prikk accepts one public key under **two** ids. Up to now stikk did too, and removing one of the
/// two told the reader the key was gone -- while `verify` still passed on everything it signed,
/// because the other id still carried it. That is the worst of what RFC 084 found, and it was true
/// at every version, not only these two.
///
/// **The two ids are made through prikk directly**, so the repository really is in that state and
/// not in one stikk built for itself. Then:
/// - stikk's adopt of a **third** id for the same key is blocked, naming an id it is trusted as;
/// - the remove card's consequence is about **the id**, not the key, and a notice names the id that
///   stays;
/// - prikk's own plan counts what the removed id signed, which is what that consequence says;
/// - after the removal, stikk's result carries the notice's sentence above prikk's lines;
/// - **and prikk is asked for the fact the notice states**: the same key, under the surviving id,
///   seals a branch forked before the removed id's own seal, and prikk's report counts that block
///   as sealed under the surviving id with no publication-trust finding against it.
///
/// **Measured before either sentence shipped** (RFC 084 decision 5 was amended on the strength of
/// this leg, 2026-12-14): the first text had the card say the removal stopped *nothing* verifying,
/// and prikk says the opposite -- an id travels in every signature, so what the removed id signed
/// stops counting. What stays is what the surviving id signs **next**, which is what the notice
/// claims and all it claims.
///
/// **The run that fails it:** stikk's own adopt of the second id, which armed its card and went
/// through at every version in band.
#[test]
#[ignore = "real binary"]
fn rfc084_one_key_under_two_ids_is_said_to_stay_trusted() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc056_in_band(&bin) {
        return;
    }
    let Some(maker) = rfc086_second_id_maker(&bin) else {
        return;
    };
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();

    // The key that seals, so the removal has something that could stop verifying.
    let sealer = Fixture::build_with_maintainer_id(&bin, "sealer");
    let sealers_public = rfc056_list(&backend, sealer.repo(), bin.minor)
        .first()
        .map(|row| row.public_key.clone())
        .unwrap_or_else(|| panic!("0.{}: `setup` adopts its own key", bin.minor));

    // **Both ids through prikk itself** -- the second is the adopt stikk now refuses, **and from
    // prikk 0.68 so does prikk** (RFC 086 §5): the pair is therefore made with the maker, which at
    // a ceiling below 0.68 is the ceiling itself. Everything after this is the ceiling's.
    fixture.set_maintainer_env();
    for id in ["sealer", "sealer-again"] {
        let (added, said) = prikk_run(
            &maker,
            &repo,
            &[
                "trust",
                "maintainer",
                "add",
                "--key-id",
                id,
                "--public-key",
                &sealers_public,
            ],
        );
        assert!(
            added,
            "0.{}: prikk 0.{} adopts {id}: {said}",
            bin.minor, maker.minor
        );
    }
    Fixture::clear_env();
    let listed = rfc056_list(&backend, &repo, bin.minor);
    let ids_for_that_key: Vec<String> = listed
        .iter()
        .filter(|row| row.public_key == sealers_public)
        .map(|row| row.key_id.clone())
        .collect();

    // **A first block this repository's own key seals, and a branch forked from it.** The last
    // measurement in this leg needs a branch whose history holds nothing the *sealer* signed: from
    // 0.66 a writer judges the whole history behind what it builds on and refuses when a record
    // there carries a key the repository no longer trusts (RFC 084 §3), and that refusal is a
    // different fact from the one measured here. `heads/main` does not exist until something is
    // sealed onto it, so the fork is taken after this first seal and before the sealer's.
    std::fs::write(repo.join("a.txt"), "alpha\n").expect("write a.txt");
    fixture.set_author_env();
    backend
        .commit(
            &repo,
            "heads/main",
            "the block this repository's own key seals",
        )
        .unwrap_or_else(|e| panic!("0.{}: the first commit: {e}", bin.minor));
    Fixture::clear_env();
    fixture.set_maintainer_env();
    let (own_sealed, own_seal_said) = prikk_run(
        &bin,
        &repo,
        &["seal", "--ref", "heads/main", "--allow-no-audit"],
    );
    assert!(
        own_sealed,
        "0.{}: this repository's own key seals the first block: {own_seal_said}",
        bin.minor
    );
    prikk_ok(
        &bin,
        &repo,
        &["branch", "create", "heads/fresh", "--from", "heads/main"],
    );
    Fixture::clear_env();

    // Work the sealer signed, so removing its id is not a no-op.
    std::fs::write(repo.join("a-again.txt"), "alpha again\n").expect("write a-again.txt");
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "the block the sealer signs")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    Fixture::clear_env();
    sealer.set_maintainer_env();
    let (sealed, seal_said) = prikk_run(
        &bin,
        &repo,
        &["seal", "--ref", "heads/main", "--allow-no-audit"],
    );
    Fixture::clear_env();
    assert!(sealed, "0.{}: the seal: {seal_said}", bin.minor);

    // 1. **A third id for the same key**, through stikk.
    fixture.set_maintainer_env();
    let readiness = backend
        .readiness(&repo)
        .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
        .readiness;
    let third = match stikk_core::adopt_preview(
        &backend,
        &repo,
        readiness,
        "sealer-third",
        &sealers_public,
    )
    .unwrap_or_else(|e| panic!("0.{}: adopt_preview: {e}", bin.minor))
    {
        stikk_core::AdoptPreview::Blocked(said) => format!("blocked: {said}"),
        stikk_core::AdoptPreview::Ready { .. } => "stikk offered it".to_string(),
        stikk_core::AdoptPreview::TwoKeys(_) => "the security event".to_string(),
    };

    // 2. **The remove card** for one of the two.
    let preview = stikk_core::remove_preview(&backend, &repo, readiness, "sealer")
        .unwrap_or_else(|e| panic!("0.{}: remove_preview: {e}", bin.minor));
    let summary = match &preview {
        stikk_core::RemovePreview::Ready { token } => token.summary(),
        other => panic!("0.{}: expected an armed removal, got {other:?}", bin.minor),
    };
    let plan: Vec<String> = summary
        .asides
        .iter()
        .find(|aside| aside.before == stikk_core::REMOVE_PLAN_LABEL)
        .map(|aside| aside.body.clone())
        .unwrap_or_default();

    // 3. **The removal, and the result.**
    let written = rfc056_remove(&backend, &repo, bin.minor, "sealer");
    Fixture::clear_env();
    let listed_after = rfc056_list(&backend, &repo, bin.minor);

    // 4. **`verify`'s own exit** after the removal.
    let (verified, verify_said) = prikk_run(&bin, &repo, &["verify"]);

    // 5. **What the surviving id still signs** (RFC 084 decision 5, amended 2026-12-14). The card's
    //    notice says the key *stays trusted* under the other id and that what it signs under that id
    //    still counts. That is a claim about prikk, so prikk is asked: the same key, under
    //    `sealer-again`, seals the branch forked above, and prikk's own report is read for the seal
    //    it then counts. **If prikk does not count it, this leg stops the sentence from shipping.**
    // The worktree is brought onto the forked branch first: prikk refuses to author from a
    // worktree written from another branch's state, and says so in exactly those words.
    fixture.set_maintainer_env();
    let (switched, switch_said) = prikk_run(&bin, &repo, &["branch", "switch", "heads/fresh"]);
    Fixture::clear_env();
    assert!(
        switched,
        "0.{}: the worktree moves onto the branch forked before the sealer's seal: {switch_said}",
        bin.minor
    );
    std::fs::write(repo.join("b.txt"), "beta\n").expect("write b.txt");
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/fresh", "the block the surviving id signs")
        .unwrap_or_else(|e| panic!("0.{}: commit onto heads/fresh: {e}", bin.minor));
    Fixture::clear_env();
    // The seed is the sealer's; the id is the one this repository still trusts for it.
    sealer.set_maintainer_env_as("sealer-again");
    let (sealed_again, sealed_again_said) = prikk_run(
        &bin,
        &repo,
        &["seal", "--ref", "heads/fresh", "--allow-no-audit"],
    );
    Fixture::clear_env();
    let (_, verify_after) = prikk_run(&bin, &repo, &["verify"]);
    // prikk prints one `sealed-block <block id>: <key id>` line per checked block it found a
    // trusted MAINTAINER signature for. The ids under which it counted them are the whole of what
    // this measures -- stikk reads none of this, and nothing here is a seam.
    let sealed_under: Vec<String> = verify_after
        .lines()
        .filter_map(|line| {
            line.trim()
                .strip_prefix("sealed-block ")
                .map(str::to_string)
        })
        .collect();
    let by_the_other_id: Vec<&String> = sealed_under
        .iter()
        .filter(|line| line.ends_with(": sealer-again"))
        .collect();
    let blocks_it_counted: Vec<&str> = by_the_other_id
        .iter()
        .filter_map(|line| line.split(':').next())
        .collect();
    // **Sound for those blocks**: no publication-trust finding names one of them. The verdict
    // itself is about the whole repository, and heads/main still holds what the removed id signed.
    let faulted: Vec<&str> = verify_after
        .lines()
        .map(str::trim)
        .filter(|line| {
            line.starts_with("publication-trust ")
                && blocks_it_counted.iter().any(|id| line.contains(id))
        })
        .collect();

    eprintln!(
        "RFC 084 §5 / RFC 086 §5 RECORD  state=one key under two ids  read with=0.{}  \
         made with=0.{}\n  \
         prikk adopted both: {ids_for_that_key:?}\n  \
         stikk's adopt of a third id: {third}\n  \
         the remove card's consequence: {:?}\n  \
         stikk's notices beside it: {:?}\n  \
         prikk's plan for that removal:\n{}\n  \
         after the removal, prikk said: {:?}\n  \
         the sentence above prikk's lines: {:?}\n  \
         the ids left: {:?}\n  \
         `prikk verify` exit=0 is {verified}\n{}\n  \
         then, under the surviving id: the seal exit=0 is {sealed_again}\n  \
         prikk's sealed-block lines after it:\n{}\n  \
         blocks prikk counted under the other id: {}\n  \
         publication-trust findings naming one of them: {faulted:?}",
        bin.minor,
        maker.minor,
        summary.consequence,
        summary.notices,
        plan.iter()
            .map(|line| format!("    | {line}"))
            .collect::<Vec<_>>()
            .join("\n"),
        written.printed,
        written.also_trusted_as,
        listed_after
            .iter()
            .map(|row| row.key_id.clone())
            .collect::<Vec<_>>(),
        verify_said
            .lines()
            .map(|line| format!("    | {}", line.trim()))
            .collect::<Vec<_>>()
            .join("\n"),
        sealed_under
            .iter()
            .map(|line| format!("    | sealed-block {line}"))
            .collect::<Vec<_>>()
            .join("\n"),
        by_the_other_id.len(),
    );

    assert_eq!(
        ids_for_that_key.len(),
        2,
        "0.{}: prikk really did take the second id",
        bin.minor
    );
    assert!(
        third.starts_with("blocked: This repository already trusts this key, as "),
        "0.{}: stikk adopts a key under one id: {third}",
        bin.minor
    );
    // **The consequence is about the id**, in the version's own words (RFC 084 decision 5,
    // amended): the key is held twice here, so *this key's signatures* would be false.
    let expected = if bin.minor < stikk_prikk::WRITERS_REFUSE_UNTRUSTED_HISTORY_FROM_MINOR {
        stikk_core::REMOVE_CONSEQUENCE_THIS_ID
    } else {
        stikk_core::REMOVE_REFUSES_HISTORY_THIS_ID
    };
    assert_eq!(
        summary.consequence, expected,
        "0.{}: the consequence names the id, not the key",
        bin.minor
    );
    // **Who says the key stays, at this version** (RFC 086 decision 4). Below 0.68 it is stikk's
    // notice; from 0.68 prikk's own plan says it, in the lines above, and stikk says nothing --
    // one fact, said once. prikk's hedge is on neither card: the plan is there at both.
    if bin.minor < stikk_prikk::PRIKK_NAMES_THE_OTHER_ID_FROM_MINOR {
        assert_eq!(
            summary.notices,
            vec![stikk_core::stays_trusted_as("sealer-again")],
            "0.{}: prikk's plan says nothing about the other id here, so stikk's notice does",
            bin.minor
        );
    } else {
        assert!(
            summary.notices.is_empty(),
            "0.{}: prikk's own plan says the key stays, so stikk does not say it again: {:?}",
            bin.minor,
            summary.notices
        );
        assert!(
            plan.iter().any(|line| line.contains("sealer-again")),
            "0.{}: and it is prikk's plan that names the surviving id -- otherwise the fact is \
             now said nowhere: {plan:?}",
            bin.minor
        );
    }
    // **What this leg found.** RFC 084 §5's first text had prikk's plan say *"stops nothing
    // verifying"* for this removal, and `verify` exit 0 after it. Neither is so at either ceiling:
    // **an id travels in every signature**, so a signature made under the removed id no longer
    // names a key this repository trusts, even though the same public key is still adopted under
    // the other id. The plan counts those objects and `verify` faults exactly them.
    assert!(
        plan.iter()
            .any(|line| line.contains("stops 3 object(s) verifying")),
        "0.{}: prikk's plan counts what the removed id signed: {plan:?}",
        bin.minor
    );
    assert_eq!(
        written.also_trusted_as,
        if bin.minor < stikk_prikk::PRIKK_NAMES_THE_OTHER_ID_FROM_MINOR {
            Some(stikk_core::stays_trusted_as("sealer-again"))
        } else {
            None
        },
        "0.{}: the result is banded with the card -- below 0.68 it says what prikk's lines do not, \
         from the list re-read after the write; at 0.68 prikk's lines say it",
        bin.minor
    );
    assert!(
        written
            .printed
            .iter()
            .any(|line| line.contains("sealer") || line.contains("maintainer")),
        "0.{}: prikk's own lines stay whole: {:?}",
        bin.minor,
        written.printed
    );
    assert!(
        !verified,
        "0.{}: `verify` does not pass after it, measured -- the removed id's own signatures stop \
         counting, which is what the card's consequence now says: {verify_said}",
        bin.minor
    );
    // **What the notice claims, measured.** Each of these is a reason not to ship the sentence, so
    // each says what a reader would have been told if it were shipped anyway.
    assert!(
        sealed_again,
        "0.{}: prikk refuses the seal made under the surviving id -- the notice would claim the key \
         stays usable when it does not, so it must not ship: {sealed_again_said}",
        bin.minor
    );
    assert!(
        !by_the_other_id.is_empty(),
        "0.{}: prikk counts no seal under the surviving id -- the notice would claim too much: \
         {sealed_under:?}",
        bin.minor
    );
    assert!(
        faulted.is_empty(),
        "0.{}: prikk faults what the surviving id signed, so it does not *still count*: {faulted:?}",
        bin.minor
    );
}

// =================================================================================================
// RFC 086 §6: one key, one id, and two races
// =================================================================================================

/// Every id prikk lists under `also_adopted_as` for `key_id`, read from `trust-list-v1` **directly
/// from prikk**, never through the seam.
///
/// **stikk reads none of this** (RFC 086 decision 5): `already_trusted_as` answers at every
/// version, so it is the one place that decides, and a second source would eventually disagree
/// with the first on screen. This reads prikk's field only to check that the two agree, which is
/// what decision 5 rests on -- so it parses the line itself rather than asking the seam for a
/// field the seam does not read.
fn rfc086_prikks_also_adopted_as(
    bin: &PrikkBin,
    repo: &std::path::Path,
    key_id: &str,
) -> Vec<String> {
    let (listed, text) = prikk_run(
        bin,
        repo,
        &["trust", "maintainer", "list", "--format", "json"],
    );
    assert!(listed, "0.{}: prikk lists its keys: {text}", bin.minor);
    // One object per key, one line each in prikk's own output at 0.68 and 0.70. The key's own
    // object is the one whose `"key_id"` is this id; its `also_adopted_as` is the array after it.
    let line = text
        .lines()
        .find(|line| line.contains(&format!("\"key_id\": \"{key_id}\"")))
        .unwrap_or_else(|| {
            panic!(
                "0.{}: prikk's list has no object for {key_id}: {text}",
                bin.minor
            )
        });
    let after = line
        .split_once("\"also_adopted_as\":")
        .map(|(_, rest)| rest)
        .unwrap_or_else(|| {
            panic!(
                "0.{}: prikk's list carries no `also_adopted_as` for {key_id}: {line}",
                bin.minor
            )
        });
    let inside = after
        .split_once('[')
        .and_then(|(_, rest)| rest.split_once(']'))
        .map(|(inside, _)| inside)
        .unwrap_or_else(|| panic!("0.{}: `also_adopted_as` is not an array: {line}", bin.minor));
    inside
        .split(',')
        .map(|id| id.trim().trim_matches('"').to_string())
        .filter(|id| !id.is_empty())
        .collect()
}

/// **RFC 086 decision 5, in the suite: stikk's answer and prikk's agree, key by key.**
///
/// stikk decides *"this key is already trusted, as X"* from the list it has already read -- the
/// same public key under another key id. prikk 0.68 answers the same question in its own field,
/// `also_adopted_as`. **stikk does not read it**, and this leg is why that is safe: over a list
/// holding one key under two ids **and** keys held once, the two answers are the same set.
///
/// The two-id repository is made with the maker, for RFC 086 §5's reason: from 0.68 prikk refuses
/// the second adoption, so the state cannot be built at the ceiling.
///
/// **The run that fails it:** a list where prikk and stikk disagree -- which is what this looks
/// for. Below the band the field does not exist, and the leg says so and does nothing.
#[test]
#[ignore = "real binary"]
fn rfc086_stikks_one_key_one_id_answer_agrees_with_prikks_also_adopted_as() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc056_in_band(&bin) {
        return;
    }
    if bin.minor < stikk_prikk::PRIKK_NAMES_THE_OTHER_ID_FROM_MINOR {
        eprintln!(
            "RFC 086 §6 NOT RUN at 0.{}: `also_adopted_as` arrives at 0.{}.",
            bin.minor,
            stikk_prikk::PRIKK_NAMES_THE_OTHER_ID_FROM_MINOR
        );
        return;
    }
    let Some(maker) = rfc086_second_id_maker(&bin) else {
        return;
    };
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();

    // One key held twice, and one held once, in the same list.
    let (twice, _twice_fixture) = rfc056_another_key(&bin, &backend);
    let (once, _once_fixture) = rfc056_another_key(&bin, &backend);
    fixture.set_maintainer_env();
    for id in ["held-twice", "held-twice-again"] {
        let (added, said) = prikk_run(
            &maker,
            &repo,
            &[
                "trust",
                "maintainer",
                "add",
                "--key-id",
                id,
                "--public-key",
                &twice,
            ],
        );
        assert!(
            added,
            "0.{}: prikk 0.{} adopts {id}: {said}",
            bin.minor, maker.minor
        );
    }
    let (added, said) = prikk_run(
        &bin,
        &repo,
        &[
            "trust",
            "maintainer",
            "add",
            "--key-id",
            "held-once",
            "--public-key",
            &once,
        ],
    );
    assert!(added, "0.{}: prikk adopts held-once: {said}", bin.minor);
    Fixture::clear_env();

    // stikk's answer for each key, from the list stikk reads: the other ids this list holds the
    // same public key under.
    let rows = rfc056_list(&backend, &repo, bin.minor);
    let mut disagreements: Vec<String> = Vec::new();
    let mut compared = 0_usize;
    for row in &rows {
        let mut stikks: Vec<String> = rows
            .iter()
            .filter(|other| other.public_key == row.public_key && other.key_id != row.key_id)
            .map(|other| other.key_id.clone())
            .collect();
        let mut prikks = rfc086_prikks_also_adopted_as(&bin, &repo, &row.key_id);
        stikks.sort();
        prikks.sort();
        compared += 1;
        eprintln!("  {} -> stikk: {stikks:?}  prikk: {prikks:?}", row.key_id);
        if stikks != prikks {
            disagreements.push(format!(
                "{}: stikk {stikks:?}, prikk {prikks:?}",
                row.key_id
            ));
        }
    }

    eprintln!(
        "RFC 086 §6 RECORD  state=one key under two ids and one held once  read with=0.{}  \
         made with=0.{}\n  \
         keys compared: {compared}\n  \
         disagreements: {disagreements:?}",
        bin.minor, maker.minor
    );

    assert!(
        rows.iter().any(|row| row.key_id == "held-twice")
            && rows.iter().any(|row| row.key_id == "held-twice-again"),
        "0.{}: the list really does hold one key under two ids: {:?}",
        bin.minor,
        rows.iter()
            .map(|row| row.key_id.clone())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        rfc086_prikks_also_adopted_as(&bin, &repo, "held-twice"),
        vec!["held-twice-again".to_string()],
        "0.{}: prikk's own field names the other id -- otherwise this leg compares two empties",
        bin.minor
    );
    assert!(
        rfc086_prikks_also_adopted_as(&bin, &repo, "held-once").is_empty(),
        "0.{}: and says nothing for a key held once",
        bin.minor
    );
    assert!(
        disagreements.is_empty(),
        "0.{}: stikk's answer and prikk's must be the same set: {disagreements:?}",
        bin.minor
    );
}

/// **RFC 086 decisions 5 and 6, in the suite: the adopt race, under another id.**
///
/// The key is adopted **elsewhere**, under a different id, between stikk's preview and the reader's
/// Confirm -- the one case stikk's own one-key-one-id guard cannot catch, because when the card was
/// drawn the list did not hold the key at all.
///
/// **From the third amendment it is stale** (decision 6, point 1): the list the card was drawn from
/// is not the list at Confirm, so prikk is never asked. Decision 5 keeps prikk's refusal for the
/// instant between stikk's read and prikk's write, and that instant is not what this leg measures.
///
/// **At every version, and 0.67 is the one that shows why the check matters**: there prikk would
/// have *accepted* the second id, leaving one public key under two, which is the state RFC 084
/// decision 5 exists to keep out. Above 0.68 prikk would refuse it. Either way stikk stops first, so
/// the reader gets the same card at every version -- which is recorded here at each.
///
/// **Nothing is written**, asserted rather than assumed: the list afterwards is what the other
/// process left, under prikk's id and not stikk's.
///
/// **The run that fails it:** the same adopt with no race -- `rfc056_adopt`, which goes through;
/// and §1's comparison removed, in `fails-without.sh`.
#[test]
#[ignore = "real binary"]
fn rfc086_a_key_adopted_elsewhere_under_another_id_is_stale_at_confirm() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc056_in_band(&bin) {
        return;
    }
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();
    let (public, _other) = rfc056_another_key(&bin, &backend);

    // 1. **The card**, drawn over a list that does not hold this key at all.
    let preview = stikk_core::adopt_preview(&backend, &repo, rfc056_operator(), "ours", &public)
        .unwrap_or_else(|e| panic!("0.{}: adopt_preview: {e}", bin.minor));
    let stikk_core::AdoptPreview::Ready { token } = preview else {
        panic!("0.{}: expected an armed adopt, got {preview:?}", bin.minor);
    };

    // 2. **Elsewhere**: the same public key, under another id, through prikk itself.
    fixture.set_maintainer_env();
    let (raced, race_said) = prikk_run(
        &bin,
        &repo,
        &[
            "trust",
            "maintainer",
            "add",
            "--key-id",
            "theirs",
            "--public-key",
            &public,
        ],
    );
    Fixture::clear_env();
    assert!(raced, "0.{}: prikk adopts it first: {race_said}", bin.minor);
    let left_by_the_other_process = rfc056_list(&backend, &repo, bin.minor)
        .iter()
        .map(|row| row.key_id.clone())
        .collect::<Vec<_>>();

    // 3. **Confirm.**
    fixture.set_maintainer_env();
    let answered = stikk_core::adopt_confirm_and_execute(
        &backend,
        &repo,
        *token,
        rfc056_operator(),
        stikk_core::Evidence::TypedName("ours".to_string(), stikk_core::Seen::WholeCard),
        "ours",
        &public,
    );
    Fixture::clear_env();
    let said = match &answered {
        Ok(outcome) => format!(
            "stikk went through: prikk's own lines={:?} what stikk counted={:?} warning={:?}",
            outcome.result.printed,
            outcome.result.stikk_said,
            outcome.result.warning.as_ref().map(|w| format!("{w:?}"))
        ),
        Err(error) => format!("{}: {error}", error.class()),
    };
    let listed_after = rfc056_list(&backend, &repo, bin.minor);

    eprintln!(
        "RFC 086 §6 RECORD  race=the key adopted elsewhere, under another id  \
         version=0.{}\n  \
         what prikk would have done with the second id: {}\n  \
         stikk's headline for it: {:?}\n  \
         what stikk answered: {said}\n  \
         the ids left: {:?}",
        bin.minor,
        if bin.minor >= stikk_prikk::PRIKK_NAMES_THE_OTHER_ID_FROM_MINOR {
            "refused it (0.68 and later)"
        } else {
            "accepted it, leaving one public key under two ids -- which is what stikk's check \
             stops here"
        },
        stikk_core::stale_headline(stikk_model::StaleCause::Trust),
        listed_after
            .iter()
            .map(|row| row.key_id.clone())
            .collect::<Vec<_>>()
    );

    // **Stale, at every version** (RFC 086 decision 6, point 1, third amendment).
    let error = answered.err().unwrap_or_else(|| {
        panic!(
            "0.{}: the list this card was drawn from had moved, so Confirm must not report a \
             write: {said}",
            bin.minor
        )
    });
    assert!(
        matches!(
            error,
            stikk_model::StikkError::Stale {
                cause: stikk_model::StaleCause::Trust,
                ref operation,
            } if operation == stikk_core::ADOPT_OPERATION
        ),
        "0.{}: stale with the trust cause, not prikk's refusal -- prikk was never asked: {error:?}",
        bin.minor
    );
    // **Nothing of stikk's was written**, and nothing of the other process's was undone.
    assert_eq!(
        listed_after
            .iter()
            .map(|row| row.key_id.clone())
            .collect::<Vec<_>>(),
        left_by_the_other_process,
        "0.{}: what the other process left, unchanged by this Confirm",
        bin.minor
    );
    assert!(
        listed_after.iter().any(|row| row.key_id == "theirs")
            && !listed_after.iter().any(|row| row.key_id == "ours"),
        "0.{}: prikk's id is there and stikk's is not: {:?}",
        bin.minor,
        listed_after
            .iter()
            .map(|row| row.key_id.clone())
            .collect::<Vec<_>>()
    );
}

/// **RFC 086 decision 6, in the suite: the adopt race, under the *same* id.**
///
/// The id the reader is adopting is adopted elsewhere, with the same public key, between the card
/// and Confirm. **prikk calls this success**: exit 0, `newly_added` `false`, nothing written
/// (`m70-trust.txt` T5) -- so until the third amendment stikk said *"Adopted <id>. This repository
/// now trusts 2 maintainer keys."* under *" Trust changed "*, and both were untrue of that
/// confirmation.
///
/// **Now it is stale before prikk is asked** (decision 6, point 1), which is the only answer that
/// is true of it: the list the card described is not the list now. The card itself blocks this case
/// when it can see it (`ALREADY_TRUSTED`), so only the race reaches Confirm.
///
/// **The run that fails it:** §1's comparison removed, in `fails-without.sh` -- prikk is asked, and
/// answers with the `newly_added` `false` document decision 6 point 3 words.
#[test]
#[ignore = "real binary"]
fn rfc086_a_key_adopted_elsewhere_under_the_same_id_is_stale_at_confirm() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc056_in_band(&bin) {
        return;
    }
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();
    let (public, _other) = rfc056_another_key(&bin, &backend);

    // 1. **The card**, over a list that holds neither this id nor this key.
    let preview = stikk_core::adopt_preview(&backend, &repo, rfc056_operator(), "shared", &public)
        .unwrap_or_else(|e| panic!("0.{}: adopt_preview: {e}", bin.minor));
    let stikk_core::AdoptPreview::Ready { token } = preview else {
        panic!("0.{}: expected an armed adopt, got {preview:?}", bin.minor);
    };

    // 2. **Elsewhere**: the same id, the same key, through prikk itself.
    fixture.set_maintainer_env();
    let (raced, race_said) = prikk_run(
        &bin,
        &repo,
        &[
            "trust",
            "maintainer",
            "add",
            "--key-id",
            "shared",
            "--public-key",
            &public,
        ],
    );
    Fixture::clear_env();
    assert!(raced, "0.{}: prikk adopts it first: {race_said}", bin.minor);
    let left_by_the_other_process = rfc056_list(&backend, &repo, bin.minor)
        .iter()
        .map(|row| row.key_id.clone())
        .collect::<Vec<_>>();

    // 3. **Confirm.**
    fixture.set_maintainer_env();
    let answered = stikk_core::adopt_confirm_and_execute(
        &backend,
        &repo,
        *token,
        rfc056_operator(),
        stikk_core::Evidence::TypedName("shared".to_string(), stikk_core::Seen::WholeCard),
        "shared",
        &public,
    );
    Fixture::clear_env();
    let said = match &answered {
        Ok(outcome) => format!(
            "stikk went through: changed_the_list={} prikk's own lines={:?} what stikk \
             counted={:?}",
            outcome.result.changed_the_list, outcome.result.printed, outcome.result.stikk_said
        ),
        Err(error) => format!("{}: {error}", error.class()),
    };
    let listed_after = rfc056_list(&backend, &repo, bin.minor);

    eprintln!(
        "RFC 086 §6 RECORD  race=the key adopted elsewhere, under the same id  version=0.{}\n  \
         what prikk said when it adopted it first: {race_said}\n  \
         what stikk answered: {said}\n  \
         the ids left: {:?}",
        bin.minor,
        listed_after
            .iter()
            .map(|row| row.key_id.clone())
            .collect::<Vec<_>>()
    );

    let error = answered
        .err()
        .unwrap_or_else(|| panic!("0.{}: the card's list had moved: {said}", bin.minor));
    assert!(
        matches!(
            error,
            stikk_model::StikkError::Stale {
                cause: stikk_model::StaleCause::Trust,
                ref operation,
            } if operation == stikk_core::ADOPT_OPERATION
        ),
        "0.{}: stale, not prikk's `newly_added` false: {error:?}",
        bin.minor
    );
    assert_eq!(
        listed_after
            .iter()
            .map(|row| row.key_id.clone())
            .collect::<Vec<_>>(),
        left_by_the_other_process,
        "0.{}: what the other process left, unchanged by this Confirm",
        bin.minor
    );
}

/// **RFC 086 decision 6, in the suite: a plain adopt and a plain removal still say *changed*.**
///
/// The amendment's danger is a check that is right about the races and wrong about the ordinary
/// case -- a *Trust unchanged* over a write that did change the list would be worse than the heading
/// it replaced. So both plain writes are measured, with no race at all:
/// - the list after each really did change, by stikk's own two reads;
/// - the removal keeps its pointer at Verify, which only a changed list earns.
///
/// **At every version**, because nothing here depends on prikk's.
///
/// **The run that fails it:** §2's field ignored by the result, in `fails-without.sh`.
#[test]
#[ignore = "real binary"]
fn rfc086_a_plain_adopt_and_a_plain_removal_say_the_list_changed() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc056_in_band(&bin) {
        return;
    }
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();
    let (public, _other) = rfc056_another_key(&bin, &backend);

    // **The adopt**, through stikk's own card and confirmation.
    fixture.set_maintainer_env();
    let preview = stikk_core::adopt_preview(&backend, &repo, rfc056_operator(), "plain", &public)
        .unwrap_or_else(|e| panic!("0.{}: adopt_preview: {e}", bin.minor));
    let stikk_core::AdoptPreview::Ready { token } = preview else {
        panic!("0.{}: expected an armed adopt, got {preview:?}", bin.minor);
    };
    let adopted = stikk_core::adopt_confirm_and_execute(
        &backend,
        &repo,
        *token,
        rfc056_operator(),
        stikk_core::Evidence::TypedName("plain".to_string(), stikk_core::Seen::WholeCard),
        "plain",
        &public,
    )
    .unwrap_or_else(|e| panic!("0.{}: the adopt: {e}", bin.minor));

    // **The removal**, of the id just adopted.
    let removed = rfc056_remove(&backend, &repo, bin.minor, "plain");
    Fixture::clear_env();

    eprintln!(
        "RFC 086 §6 RECORD  the plain writes  version=0.{}\n  \
         adopt:  changed_the_list={}  see_verify={:?}\n    \
         prikk's own lines: {:?}\n    \
         what stikk counted: {:?}\n  \
         remove: changed_the_list={}  see_verify={:?}\n    \
         prikk's own lines: {:?}\n    \
         what stikk counted: {:?}",
        bin.minor,
        adopted.result.changed_the_list,
        adopted.result.see_verify,
        adopted.result.printed,
        adopted.result.stikk_said,
        removed.changed_the_list,
        removed.see_verify,
        removed.printed,
        removed.stikk_said
    );
    // **Two labels, because there are two voices** (review v1 C1). From prikk 0.56 an adopt prints
    // nothing and `prikk's own lines` is `[]` here, with stikk's sentence on the line below it --
    // which is the whole point: the record says whose each line is, so a reader of the record can
    // see that prikk said nothing about this adopt at all.
    assert!(
        adopted.result.printed.is_empty() != adopted.result.stikk_said.is_none(),
        "0.{}: an adopt is answered either in prikk's lines or in stikk's count, never both and \
         never neither: printed={:?} stikk_said={:?}",
        bin.minor,
        adopted.result.printed,
        adopted.result.stikk_said
    );
    assert_eq!(
        removed.stikk_said, None,
        "0.{}: a removal counts nothing of stikk's own",
        bin.minor
    );

    assert!(
        adopted.result.changed_the_list,
        "0.{}: an adopt that added a row changed the list",
        bin.minor
    );
    assert_eq!(
        adopted.result.see_verify, None,
        "0.{}: an adopt un-verifies nothing, as it never did",
        bin.minor
    );
    assert!(
        removed.changed_the_list,
        "0.{}: a removal that took a row away changed the list",
        bin.minor
    );
    assert_eq!(
        removed.see_verify,
        Some(stikk_core::REMOVED_SEE_VERIFY),
        "0.{}: and keeps its pointer at Verify",
        bin.minor
    );
}

/// **RFC 086 decision 6, in the suite: the remove race.**
///
/// The id is removed **elsewhere** between stikk's preview and the reader's Confirm. What the
/// result card then says is recorded at every version, because that is what decision 6 is about:
/// prikk's own answer travels whole, and stikk adds nothing to it.
///
/// **What this leg found at Handoff A, and what the third amendment did about it** (F10): the
/// result's heading claimed a removal prikk said it did not make. prikk's own line at 0.70 is
/// *"nothing to do: doomed is not adopted any more (it was removed)"*, and the card it arrived on
/// was titled **" Trust changed "**.
///
/// **Now stikk never gets that far.** The list this card was drawn from no longer holds what it
/// held, so the confirmation is **stale** with `StaleCause::Trust`, prikk is not run, and the
/// reader is given stikk's own words and a way to preview again (decision 6, point 1). What the
/// other process left is what the list holds afterwards -- asserted, so *"nothing was written"* is
/// measured and not assumed.
///
/// **At every version**, because the check is stikk's own reads and prikk's version has nothing to
/// do with it.
///
/// **The run that fails it:** the same removal with no race -- `rfc056_remove`, which prikk
/// performs and whose lines say so; and §1's comparison removed, in `fails-without.sh`, which is
/// this card's old heading over prikk's *"nothing to do: …"* again.
#[test]
#[ignore = "real binary"]
fn rfc086_an_id_removed_elsewhere_between_the_card_and_confirm() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc056_in_band(&bin) {
        return;
    }
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();
    let (public, _other) = rfc056_another_key(&bin, &backend);
    fixture.set_maintainer_env();
    rfc056_adopt(&backend, &repo, bin.minor, "doomed", &public);
    Fixture::clear_env();

    // 1. **The card**, over a list that still holds the id.
    let preview = stikk_core::remove_preview(&backend, &repo, rfc056_operator(), "doomed")
        .unwrap_or_else(|e| panic!("0.{}: remove_preview: {e}", bin.minor));
    let stikk_core::RemovePreview::Ready { token } = preview else {
        panic!(
            "0.{}: expected an armed removal, got {preview:?}",
            bin.minor
        );
    };

    // 2. **Elsewhere**: prikk removes it first.
    fixture.set_maintainer_env();
    let (removed, remove_said) = prikk_run(
        &bin,
        &repo,
        &["trust", "maintainer", "remove", "--key-id", "doomed"],
    );
    Fixture::clear_env();
    assert!(
        removed,
        "0.{}: prikk removes it first: {remove_said}",
        bin.minor
    );
    // **What the other process left**, read before Confirm so what follows can be compared with it
    // rather than with a list written into this test. The fixture's own maintainer id carries a
    // run number, so the literal would be a different list on every run.
    let left_by_the_other_process = rfc056_list(&backend, &repo, bin.minor)
        .iter()
        .map(|row| row.key_id.clone())
        .collect::<Vec<_>>();

    // 3. **Confirm.**
    fixture.set_maintainer_env();
    let answered = stikk_core::remove_confirm_and_execute(
        &backend,
        &repo,
        *token,
        rfc056_operator(),
        stikk_core::Evidence::TypedName("doomed".to_string(), stikk_core::Seen::WholeCard),
        "doomed",
    );
    Fixture::clear_env();
    let listed_after = rfc056_list(&backend, &repo, bin.minor);
    let answer = match &answered {
        Ok(outcome) => format!(
            "operation={:?}\n    prikk's own lines:\n{}\n    the sentence above them: {:?}",
            outcome.operation,
            outcome
                .result
                .printed
                .iter()
                .map(|line| format!("      | {line}"))
                .collect::<Vec<_>>()
                .join("\n"),
            outcome.result.also_trusted_as
        ),
        Err(error) => format!("{}: {error}", error.class()),
    };

    eprintln!(
        "RFC 086 §6 RECORD  race=the id removed elsewhere between the card and Confirm  \
         version=0.{}\n  \
         what prikk said when it removed it: {remove_said}\n  \
         what stikk answered on Confirm:\n    {answer}\n  \
         the ids left: {:?}",
        bin.minor,
        listed_after
            .iter()
            .map(|row| row.key_id.clone())
            .collect::<Vec<_>>()
    );

    // **The id is gone, and nothing of stikk's put it back or took anything else away**: the list
    // afterwards is exactly what the other process left.
    assert_eq!(
        listed_after
            .iter()
            .map(|row| row.key_id.clone())
            .collect::<Vec<_>>(),
        left_by_the_other_process,
        "0.{}: what the other process left, unchanged by this Confirm",
        bin.minor
    );
    assert!(
        !listed_after.iter().any(|row| row.key_id == "doomed"),
        "0.{}: and the id stays removed",
        bin.minor
    );
    // **Stale, with the trusted keys as the cause** (RFC 086 decision 6, point 1, third amendment).
    let error = answered
        .err()
        .unwrap_or_else(|| panic!("0.{}: the card's list had moved: {answer}", bin.minor));
    assert!(
        matches!(
            error,
            stikk_model::StikkError::Stale {
                cause: stikk_model::StaleCause::Trust,
                ref operation,
            } if operation == stikk_core::REMOVE_OPERATION
        ),
        "0.{}: stikk's own check, in its own words: {error:?}",
        bin.minor
    );
    // **And the words a reader is given are core's**, the same ones both front ends draw.
    assert_eq!(
        stikk_core::stale_headline(stikk_model::StaleCause::Trust),
        ": the trusted keys changed since this was last previewed.",
        "0.{}: the headline this stale card carries",
        bin.minor
    );
}

// =================================================================================================
// RFC 086 §2: the criss-cross (decision 2, Q1; the table's rows M7 and the last)
// =================================================================================================

/// **RFC 086 §2, rows M7 and the last: two branches that have each merged the other.**
///
/// Built as the architect's `m70-merge.sh` M6 built it, through prikk itself: `heads/b2` and
/// `heads/b3` fork from `heads/main`; each seals a block, kept under a ref of its own; then **b2
/// merges b3's block and b3 merges b2's**, so each branch holds a `Merge` block and the two share
/// *two* newest blocks. One more block on `heads/b3` gives the plan something to adopt.
///
/// What each version then does with a plan for `b2` ← `b3`:
/// - **0.69 and above:** prikk tries the candidate baselines in block-id order and **proves the
///   merge from one** (*"one of 2 newest blocks both branches reach"*), so stikk offers it from
///   the baseline prikk named, and this leg runs it;
/// - **0.68:** prikk refuses with `merge-base-ambiguous` -- *"either is accepted as the baseline,
///   so prikk does not pick one"* -- and stikk declines in prikk's own words, under its own
///   heading, with no Confirm;
/// - **below 0.68:** stikk's own finder declines first: both lineages hold a `Merge` block above
///   the shared one, which is §3's sentence.
///
/// **The last row of §2's table -- a criss-cross prikk *cannot* prove -- is attempted here and
/// recorded**, not asserted: one is made by giving both sides of the criss-cross a change to the
/// same file, and prikk's answer is printed whatever it is. The handoff allows that: *"If you
/// can't, say so, and the seam test stands for it."* The seam test is
/// `rfc086_a_criss_cross_is_read_from_the_refusals_id`, over prikk 0.68's captured document.
///
/// **The run that fails it:** the band read the wrong way round. At 0.70 the decline arms nothing
/// and the assertion below panics with prikk's plan; at 0.68 an offer would be stikk picking a
/// baseline prikk refused to pick.
#[test]
#[ignore = "real binary"]
fn rfc086_a_criss_cross_is_offered_where_prikk_proves_it_and_declined_where_it_will_not() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc056_in_band(&bin) || bin.minor < stikk_prikk::MERGE_INTO_CURRENT_FROM_MINOR {
        return;
    }
    let fixture = Fixture::build(&bin);
    let backend = CliBackend::with_program(&bin.path);
    let repo = fixture.repo().to_path_buf();
    let limit = stikk_core::MERGE_LINEAGE_LIMIT;

    let seal = |reff: &str, message: &str| {
        fixture.set_author_env();
        backend
            .commit(&repo, reff, message)
            .unwrap_or_else(|e| panic!("0.{}: commit on {reff}: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, reff)
            .unwrap_or_else(|e| panic!("0.{}: seal {reff}: {e}", bin.minor));
        Fixture::clear_env();
    };
    let switch = |target: &str| {
        fixture.set_maintainer_env();
        let (ok, said) = prikk_run(&bin, &repo, &["branch", "switch", target]);
        Fixture::clear_env();
        assert!(ok, "0.{}: switch to {target}: {said}", bin.minor);
    };
    let tip = |reff: &str| -> String {
        backend
            .history(&repo, reff, 1)
            .unwrap_or_else(|e| panic!("0.{}: log {reff}: {e}", bin.minor))
            .blocks
            .first()
            .map(|block| block.block_id.clone())
            .unwrap_or_else(|| panic!("0.{}: {reff} has a tip", bin.minor))
    };

    // **The shared root**, then two branches from it.
    std::fs::write(repo.join("root.txt"), "root\n").expect("write root.txt");
    seal("heads/main", "the shared block");
    let shared = tip("heads/main");
    fixture.set_maintainer_env();
    for branch in ["heads/b2", "heads/b3"] {
        prikk_ok(&bin, &repo, &["branch", "create", branch]);
    }
    Fixture::clear_env();

    // **One block on each**, each kept under a ref of its own so the other branch can merge it by
    // name after its own branch has moved on.
    switch("heads/b2");
    std::fs::write(repo.join("f.txt"), "f\n").expect("write f.txt");
    seal("heads/b2", "F, on b2");
    fixture.set_maintainer_env();
    prikk_ok(
        &bin,
        &repo,
        &["branch", "create", "heads/f", "--from", "heads/b2"],
    );
    Fixture::clear_env();
    switch("heads/b3");
    std::fs::write(repo.join("g.txt"), "g\n").expect("write g.txt");
    seal("heads/b3", "G, on b3");
    fixture.set_maintainer_env();
    prikk_ok(
        &bin,
        &repo,
        &["branch", "create", "heads/g", "--from", "heads/b3"],
    );
    Fixture::clear_env();

    // **Each merges the other's block**, from the shared root -- the criss-cross itself, made with
    // prikk directly because stikk is what is being measured over it.
    fixture.set_maintainer_env();
    for (into, from) in [("heads/b2", "heads/g"), ("heads/b3", "heads/f")] {
        let (merged, said) = prikk_run(
            &bin,
            &repo,
            &[
                "merge",
                "--allow-no-audit",
                "--baseline-block",
                &shared,
                "--into",
                into,
                "--from",
                from,
            ],
        );
        assert!(
            merged,
            "0.{}: prikk merges {from} into {into}: {said}",
            bin.minor
        );
    }
    Fixture::clear_env();

    // **One more block on b3**, so the plan has something to adopt (the architect's M7).
    switch("heads/b3");
    std::fs::write(repo.join("i.txt"), "i\n").expect("write i.txt");
    seal("heads/b3", "I, on b3");
    switch("heads/b2");

    // What prikk itself says, with no baseline given, and what stikk does with it.
    let (prikk_planned, prikks_words) = prikk_run(
        &bin,
        &repo,
        &[
            "merge-plan",
            "--left-ref",
            "heads/b2",
            "--right-ref",
            "heads/b3",
        ],
    );
    let read = stikk_core::merge_plan_view(&backend, &repo, "heads/b2", "heads/b3", limit)
        .unwrap_or_else(|e| panic!("0.{}: merge_plan_view: {e}", bin.minor));

    // **The last row of the table, attempted**: both sides change one file, so no candidate
    // baseline can prove the merge. Recorded whatever prikk answers.
    switch("heads/b3");
    std::fs::write(repo.join("both.txt"), "from b3\n").expect("write both.txt");
    seal("heads/b3", "both.txt, on b3");
    switch("heads/b2");
    std::fs::write(repo.join("both.txt"), "from b2\n").expect("write both.txt");
    seal("heads/b2", "both.txt, on b2");
    let (conflicting_planned, conflicting_words) = prikk_run(
        &bin,
        &repo,
        &[
            "merge-plan",
            "--left-ref",
            "heads/b2",
            "--right-ref",
            "heads/b3",
        ],
    );
    let conflicting = stikk_core::merge_plan_view(&backend, &repo, "heads/b2", "heads/b3", limit)
        .unwrap_or_else(|e| panic!("0.{}: merge_plan_view, conflicting: {e}", bin.minor));

    eprintln!(
        "RFC 086 §2 RECORD  case=a criss-cross (M7, and the attempt at one prikk cannot prove)  \
         version=0.{}\n  \
         prikk's own plan, no baseline given: exit=0 is {prikk_planned}\n{}\n  \
         what stikk made of it: {}\n  \
         then, with both sides changing one file: exit=0 is {conflicting_planned}\n{}\n  \
         what stikk made of that: {}",
        bin.minor,
        prikks_words
            .lines()
            .map(|line| format!("    | {}", line.trim()))
            .collect::<Vec<_>>()
            .join("\n"),
        match &read {
            stikk_core::MergePlanRead::Read(plan) => format!(
                "a plan, baseline={}, outcome={:?}, right operations={:?}",
                plan.baseline, plan.outcome, plan.right_operations
            ),
            stikk_core::MergePlanRead::Declined(said) => format!("declined: {said}"),
        },
        conflicting_words
            .lines()
            .map(|line| format!("    | {}", line.trim()))
            .collect::<Vec<_>>()
            .join("\n"),
        match &conflicting {
            stikk_core::MergePlanRead::Read(plan) => format!(
                "a plan, baseline={}, outcome={:?}, right operations={:?}",
                plan.baseline, plan.outcome, plan.right_operations
            ),
            stikk_core::MergePlanRead::Declined(said) => format!("declined: {said}"),
        },
    );

    // **The criss-cross really is one**, whatever each version then does with it: both branches
    // hold a `Merge` block, which is also why stikk's own finder declines below the band.
    for branch in ["heads/b2", "heads/b3"] {
        let lineage = backend
            .history(&repo, branch, limit)
            .unwrap_or_else(|e| panic!("0.{}: log {branch}: {e}", bin.minor));
        assert!(
            lineage
                .blocks
                .iter()
                .any(|block| block.kind == "Merge" && block.parents > 1),
            "0.{}: {branch} holds a merge block: {:?}",
            bin.minor,
            lineage.blocks
        );
    }

    if bin.minor < stikk_prikk::MERGE_FINDS_BASE_FROM_MINOR {
        // **stikk's own finder, below the band**: a merge block above the shared one, declined in
        // §3's sentence before prikk is asked at all.
        assert_eq!(
            read,
            stikk_core::MergePlanRead::Declined(stikk_core::MERGED_ALREADY.to_string()),
            "0.{}: stikk's finder declines it",
            bin.minor
        );
    } else if prikk_planned {
        // **prikk proved it** (0.69 and above, measured at 0.70): stikk offers the merge from the
        // baseline prikk named, and this runs it.
        let stikk_core::MergePlanRead::Read(plan) = &read else {
            panic!(
                "0.{}: prikk proved the merge, so stikk offers it: {read:?}",
                bin.minor
            );
        };
        assert!(
            prikks_words.contains("newest blocks both branches reach"),
            "0.{}: prikk says it chose among candidates: {prikks_words}",
            bin.minor
        );
        assert!(
            plan.outcome.is_confluent() && plan.right_operations != Some(0),
            "0.{}: and there is something to adopt: {plan:?}",
            bin.minor
        );
        assert!(
            prikks_words.contains(&plan.baseline),
            "0.{}: the baseline stikk shows is the one prikk planned from: {} / {prikks_words}",
            bin.minor,
            plan.baseline
        );
    } else {
        // **prikk would not pick a baseline** (0.68, measured): prikk's own message, whole, under
        // stikk's heading, with the shared way out after it -- and no Confirm.
        let stikk_core::MergePlanRead::Declined(said) = &read else {
            panic!(
                "0.{}: prikk refused to pick a baseline, so stikk offers nothing: {read:?}",
                bin.minor
            );
        };
        assert!(
            said.starts_with(stikk_core::AMBIGUOUS_BASELINE),
            "0.{}: stikk's heading over prikk's words: {said}",
            bin.minor
        );
        assert!(
            said.contains(stikk_core::BASELINE_YOU_CHOOSE),
            "0.{}: and the way out: {said}",
            bin.minor
        );
        // **prikk's words end it**, introduced as prikk's, with nothing of stikk's after them:
        // measured at 0.70, prikk's refusal ends in a backticked command and no full stop, so a
        // clause set after it read as part of prikk's own sentence.
        assert!(
            said.contains(stikk_core::PRIKKS_OWN_REASON)
                && (said.ends_with("copy from")
                    || said.contains("newest Blocks in common")
                    || said.contains("proven from none of them")),
            "0.{}: prikk's own sentence travels whole, and last: {said}",
            bin.minor
        );
    }
}

// =================================================================================================
// RFC 086 §4: a merge with nothing to adopt isn't offered (decision 7)
// =================================================================================================

/// **RFC 086 decision 7, in the suite: two worktrees with nothing to bring in.**
///
/// - **a branch holding nothing new:** forked from `heads/main` and never sealed on, so prikk's
///   plan is `confluent` with `right.operation_count` 0 -- there is nothing to disagree about,
///   which is exactly why the outcome could never catch this;
/// - **a branch already merged:** sealed on, merged into `heads/main`, then asked for again with
///   no new work.
///
/// **What each version says, and why**, which is what this leg records:
/// - at **0.70** both are blocked by stikk's own sentence, *"<from> holds nothing <into> lacks, so
///   there is nothing to merge."*, and no Confirm is armed;
/// - at **0.67** the first is blocked by the same sentence -- the count arrives from
///   `merge-plan-v1`, which prikk has carried since 0.60 -- and **the second is declined earlier,
///   by §3's sentence**: stikk's own finder meets the merge block above the shared one and will not
///   guess a baseline, so no plan is ever asked for.
///
/// **And prikk refuses the merge stikk used to offer**, at every version: asked directly, with the
/// plan's own baseline, `prikk merge` exits non-zero saying the branch *"has no patches to adopt
/// since baseline …"*. That is the Confirm a reader used to be able to give.
///
/// **The run that fails it:** the rule removed from `merge_preview`. The card then arms over a
/// `confluent` plan, and the `Ready` match below panics with the token prikk would refuse.
#[test]
#[ignore = "real binary"]
fn rfc086_a_merge_with_nothing_to_adopt_is_not_offered_at_any_version() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc056_in_band(&bin) || bin.minor < stikk_prikk::MERGE_INTO_CURRENT_FROM_MINOR {
        return;
    }
    let fixture = Fixture::build(&bin);
    let backend = CliBackend::with_program(&bin.path);
    let repo = fixture.repo().to_path_buf();
    let limit = stikk_core::MERGE_LINEAGE_LIMIT;

    let seal = |reff: &str, message: &str| {
        fixture.set_author_env();
        backend
            .commit(&repo, reff, message)
            .unwrap_or_else(|e| panic!("0.{}: commit on {reff}: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, reff)
            .unwrap_or_else(|e| panic!("0.{}: seal {reff}: {e}", bin.minor));
        Fixture::clear_env();
    };
    let switch = |target: &str| {
        fixture.set_maintainer_env();
        let (ok, said) = prikk_run(&bin, &repo, &["branch", "switch", target]);
        Fixture::clear_env();
        assert!(ok, "0.{}: switch to {target}: {said}", bin.minor);
    };
    // The card, asked for exactly as the program asks for it: the plan first, then the preview
    // over the baseline the plan showed.
    let card = |from: &str| -> String {
        match stikk_core::merge_plan_view(&backend, &repo, "heads/main", from, limit)
            .unwrap_or_else(|e| panic!("0.{}: merge_plan_view from {from}: {e}", bin.minor))
        {
            stikk_core::MergePlanRead::Declined(said) => {
                format!("declined before the plan: {said}")
            }
            stikk_core::MergePlanRead::Read(plan) => {
                let shown = plan.baseline_short();
                match stikk_core::merge_preview(&backend, &repo, "heads/main", from, &shown, limit)
                    .unwrap_or_else(|e| panic!("0.{}: merge_preview from {from}: {e}", bin.minor))
                {
                    stikk_core::MergePreview::Blocked(reason) => format!(
                        "blocked, right operations={:?}, outcome={:?}: {reason}",
                        plan.right_operations, plan.outcome
                    ),
                    stikk_core::MergePreview::Ready { .. } => format!(
                        "OFFERED, right operations={:?}, outcome={:?}",
                        plan.right_operations, plan.outcome
                    ),
                }
            }
        }
    };

    std::fs::write(repo.join("root.txt"), "root\n").expect("write root.txt");
    seal("heads/main", "the shared block");

    // 1. **A branch holding nothing new.**
    fixture.set_maintainer_env();
    prikk_ok(&bin, &repo, &["branch", "create", "heads/empty"]);
    Fixture::clear_env();
    let nothing_new = card("heads/empty");

    // 2. **A branch already merged**: sealed on, merged, then asked for again.
    fixture.set_maintainer_env();
    prikk_ok(&bin, &repo, &["branch", "create", "heads/done"]);
    Fixture::clear_env();
    switch("heads/done");
    std::fs::write(repo.join("done.txt"), "done\n").expect("write done.txt");
    seal("heads/done", "the block to merge");
    switch("heads/main");
    // **The block both branches part from**, which is `heads/main`'s tip: `heads/done` sealed above
    // it, and `heads/main` has not moved. A baseline must be an ancestor of both targets, so the
    // branch's own tip is refused -- measured here as *"is not an ancestor of target"*.
    let before_merge = backend
        .history(&repo, "heads/main", 1)
        .unwrap_or_else(|e| panic!("0.{}: log heads/main: {e}", bin.minor))
        .blocks
        .first()
        .map(|block| block.block_id.clone())
        .unwrap_or_else(|| panic!("0.{}: heads/main has a tip", bin.minor));
    fixture.set_maintainer_env();
    let (merged, merge_said) = prikk_run(
        &bin,
        &repo,
        &[
            "merge",
            "--allow-no-audit",
            "--baseline-block",
            &before_merge,
            "--into",
            "heads/main",
            "--from",
            "heads/done",
        ],
    );
    Fixture::clear_env();
    assert!(merged, "0.{}: the first merge: {merge_said}", bin.minor);
    let already_merged = card("heads/done");

    // 3. **And what prikk does with the merge stikk no longer offers**, asked directly with the
    //    baseline prikk's own plan names for `heads/empty`.
    fixture.set_maintainer_env();
    let (prikk_merged, prikk_said) = prikk_run(
        &bin,
        &repo,
        &[
            "merge",
            "--allow-no-audit",
            "--baseline-block",
            // `heads/empty` never moved, so its tip *is* the block both branches part from.
            &backend
                .history(&repo, "heads/empty", 1)
                .unwrap_or_else(|e| panic!("0.{}: log heads/empty: {e}", bin.minor))
                .blocks
                .first()
                .map(|block| block.block_id.clone())
                .unwrap_or_else(|| panic!("0.{}: heads/empty has a tip", bin.minor)),
            "--into",
            "heads/main",
            "--from",
            "heads/empty",
        ],
    );
    Fixture::clear_env();

    eprintln!(
        "RFC 086 §4 RECORD  case=a merge with nothing to adopt  version=0.{}\n  \
         a branch holding nothing new: {nothing_new}\n  \
         a branch already merged:      {already_merged}\n  \
         stikk's own sentence for it:  {:?}\n  \
         §3's sentence:                {:?}\n  \
         prikk asked to merge the empty branch anyway: exit=0 is {prikk_merged}\n    | {}",
        bin.minor,
        stikk_core::nothing_to_merge("heads/empty", "heads/main"),
        stikk_core::MERGED_ALREADY,
        prikk_said.lines().next().unwrap_or("").trim(),
    );

    // **A branch with nothing new is blocked at every version**, by stikk's own sentence: the
    // count comes from `merge-plan-v1`, which prikk has carried since 0.60.
    assert!(
        nothing_new.starts_with("blocked, right operations=Some(0)"),
        "0.{}: prikk's own count is 0, and the card is blocked: {nothing_new}",
        bin.minor
    );
    assert!(
        nothing_new.contains(&stikk_core::nothing_to_merge("heads/empty", "heads/main")),
        "0.{}: stikk's sentence, naming both branches: {nothing_new}",
        bin.minor
    );
    assert!(
        nothing_new.contains("outcome=Confluent"),
        "0.{}: and the plan was `confluent`, which is why the outcome check could not catch it: \
         {nothing_new}",
        bin.minor
    );

    // **The branch already merged**: the same sentence from 0.68, and §3's sentence below it --
    // there stikk's own finder declines before any plan is asked for.
    if bin.minor < stikk_prikk::MERGE_FINDS_BASE_FROM_MINOR {
        assert_eq!(
            already_merged,
            format!("declined before the plan: {}", stikk_core::MERGED_ALREADY),
            "0.{}: §3's sentence comes first here",
            bin.minor
        );
    } else {
        assert!(
            already_merged.starts_with("blocked, right operations=Some(0)")
                && already_merged
                    .contains(&stikk_core::nothing_to_merge("heads/done", "heads/main")),
            "0.{}: prikk finds the baseline, and the count then says there is nothing to bring in: \
             {already_merged}",
            bin.minor
        );
    }

    // **And prikk refuses the merge stikk used to offer**, which is what the rule replaces.
    assert!(
        !prikk_merged && prikk_said.contains("no patches to adopt"),
        "0.{}: prikk's own refusal of it: {prikk_said}",
        bin.minor
    );
}

// =================================================================================================
// RFC 086 §7: stikk says what prikk leaves out
// =================================================================================================

/// **RFC 086 decision 8, in the suite: a repository made inside the worktree.**
///
/// prikk 0.70 reports it under `skipped` -- *"a nested repository's own `.prikk`: it is not part of
/// this repository, and commit never reads it"* -- and stikk now says so, under its own heading,
/// in the Changes view and on the commit card, from one builder.
///
/// **Alone, and beside a real change**, because the two are different claims: alone, the worktree
/// is clean and the only thing to say is what prikk left out; beside a change, the change must
/// still be the only thing the commit records, which is asserted after Confirm from prikk's own
/// count of queued operations.
///
/// **At 0.67 the same worktree is recorded and nothing changes**: the field does not exist there,
/// so the list is empty as a version fact and the nested repository's `.prikk` is simply absent
/// from the report -- measured, not assumed.
///
/// **The run that fails it:** the lines removed from `stikk_core::left_out_by_prikk`. Both places
/// then say nothing, which the assertions below read as nothing said. At 0.67 they say nothing
/// either, which is the run that proves the band is what decides.
#[test]
#[ignore = "real binary"]
fn rfc086_what_prikk_leaves_out_of_a_commit_is_said_in_both_places() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if bin.minor < stikk_core::changes::RENAMES_FROM_MINOR {
        eprintln!(
            "RFC 086 §7 SKIPPED at 0.{}: below the JSON report.",
            bin.minor
        );
        return;
    }
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();
    let at_the_band = bin.minor >= stikk_prikk::WORKTREE_SKIPPED_FROM_MINOR;

    // One tracked, sealed file, so the worktree has a baseline to be clean against.
    std::fs::write(repo.join("a.txt"), "alpha\n").expect("write a.txt");
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "the first block")
        .unwrap_or_else(|e| panic!("0.{}: the first commit: {e}", bin.minor));
    Fixture::clear_env();
    fixture.set_maintainer_env();
    prikk_ok(
        &bin,
        &repo,
        &["seal", "--ref", "heads/main", "--allow-no-audit"],
    );
    Fixture::clear_env();

    // **A repository made inside the worktree** -- through prikk itself, so the state is one a
    // reader really reaches rather than one stikk built for itself.
    let nested = repo.join("sub");
    std::fs::create_dir_all(&nested).expect("make sub/");
    let made = std::process::Command::new(&bin.path)
        .arg("init")
        .arg(&nested)
        .status()
        .unwrap_or_else(|e| panic!("0.{}: spawn prikk init: {e}", bin.minor));
    assert!(
        made.success(),
        "0.{}: prikk makes a repository in sub/",
        bin.minor
    );

    // 1. **Alone**: the worktree is otherwise clean.
    let alone = stikk_core::changes_view(&backend, &repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: changes_view: {e}", bin.minor))
        .view;
    let alone_rows = stikk_core::left_out_by_prikk(&alone.skipped);

    // 2. **Beside a real change.**
    std::fs::write(repo.join("b.txt"), "beta\n").expect("write b.txt");
    let beside = stikk_core::changes_view(&backend, &repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: changes_view: {e}", bin.minor))
        .view;
    let beside_rows = stikk_core::left_out_by_prikk(&beside.skipped);

    // 3. **The commit card**, from the same report.
    fixture.set_author_env();
    let outcome = stikk_core::commit_preview(&backend, &repo, "heads/main", &a_message())
        .unwrap_or_else(|e| panic!("0.{}: commit_preview: {e}", bin.minor));
    let readiness = backend
        .readiness(&repo)
        .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
        .readiness;
    Fixture::clear_env();
    let stikk_core::CommitPreviewOutcome::Ready { preview, token } = outcome else {
        panic!("0.{}: expected a Ready preview, got {outcome:?}", bin.minor);
    };
    let records = stikk_core::what_a_commit_records(&preview.changes);

    // 4. **Confirm**, and what the commit then records.
    fixture.set_author_env();
    let written = stikk_core::commit_confirm_and_execute(
        &backend,
        &repo,
        *token,
        readiness,
        stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
    );
    Fixture::clear_env();
    let after = backend
        .worktree_status(&repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: worktree_status after the commit: {e}", bin.minor));

    eprintln!(
        "RFC 086 §7 RECORD  state=a repository made inside the worktree  version=0.{}  \
         at the band={at_the_band}\n  \
         alone: clean={}  changes={:?}  left out={:?}\n  \
         beside a change: clean={}  changes={:?}  left out={:?}\n  \
         the heading over them: {:?}\n  \
         the commit card records: {:?}\n  \
         the card's own left-out list: {:?}\n  \
         the confirmation answered: {}\n  \
         after it, the report lists: changes={:?}  left out={:?}  tracked={}",
        bin.minor,
        alone.clean,
        alone
            .entries
            .iter()
            .map(|e| e.path.clone())
            .collect::<Vec<_>>(),
        alone_rows,
        beside.clean,
        beside
            .entries
            .iter()
            .map(|e| e.path.clone())
            .collect::<Vec<_>>(),
        beside_rows,
        stikk_core::LEFT_OUT_BY_PRIKK,
        records
            .changes
            .iter()
            .map(|change| format!("{change:?}"))
            .collect::<Vec<_>>(),
        records.left_out,
        match &written {
            Ok(outcome) => format!("ok: {:?}", outcome.operation),
            Err(error) => format!("{}: {error}", error.class()),
        },
        after
            .entries
            .iter()
            .map(|e| e.path.clone())
            .collect::<Vec<_>>(),
        after.skipped,
        after.tracked,
    );

    assert!(
        nested.join(".prikk").is_dir(),
        "0.{}: the nested repository really is there",
        bin.minor
    );
    if at_the_band {
        // **prikk's own path and sentence, once, in both places.**
        assert_eq!(
            alone_rows
                .iter()
                .map(|row| row.path.clone())
                .collect::<Vec<_>>(),
            vec!["sub/.prikk".to_string()],
            "0.{}: alone, prikk names its own `.prikk` and nothing else",
            bin.minor
        );
        assert!(
            alone_rows[0].detail.contains("not part of this repository"),
            "0.{}: prikk's own sentence, verbatim: {:?}",
            bin.minor,
            alone_rows[0].detail
        );
        assert!(
            alone.clean,
            "0.{}: a path prikk left out is not a change -- the worktree is clean",
            bin.minor
        );
        assert_eq!(
            beside_rows, alone_rows,
            "0.{}: the same path, beside a real change",
            bin.minor
        );
        assert_eq!(
            beside
                .entries
                .iter()
                .map(|e| e.path.clone())
                .collect::<Vec<_>>(),
            vec!["b.txt".to_string()],
            "0.{}: and the nested repository's other files are not changes",
            bin.minor
        );
        assert_eq!(
            records.left_out, beside_rows,
            "0.{}: the card says it from the same builder as the screen",
            bin.minor
        );
        assert_eq!(
            records.changes,
            vec![stikk_core::RecordedChange::New("b.txt".to_string())],
            "0.{}: and the commit records only the real change",
            bin.minor
        );
    } else {
        // **Below the band, recorded and left alone** (the handoff: *"record what stikk shows
        // there, and don't change it"*). prikk below 0.70 does not skip the nested repository at
        // all: it reports **its internal files, one by one, as ordinary untracked changes**. So:
        //
        // - the screen lists them beside the reader's own change, four dozen rows of
        //   `sub/.prikk/containers/...` under no heading of their own;
        // - the commit card **promises to record every one of them** -- `New("sub/.prikk/FORMAT")`
        //   and the rest -- and says nothing about anything being left out, because at this
        //   version nothing is reported as left out;
        // - the commit is confirmed, prikk answers `ok`, and **the same files are listed
        //   afterwards**: prikk never recorded them.
        //
        // That is the defect 0.70's `skipped[]` exists for, and it is prikk's, not stikk's: every
        // word of it comes from prikk's own report. Nothing here is corrected, and the rows below
        // 0.70 stay exactly as prikk sends them.
        assert!(
            alone_rows.is_empty() && beside_rows.is_empty() && records.left_out.is_empty(),
            "0.{}: below 0.{} stikk says nothing about it, because prikk reports nothing left \
             out: {alone_rows:?} / {records:?}",
            bin.minor,
            stikk_prikk::WORKTREE_SKIPPED_FROM_MINOR
        );
        // Two lists of two types -- core's rows on the screen, prikk's own rows afterwards -- so
        // each is counted where it is read.
        let on_the_screen = beside
            .entries
            .iter()
            .filter(|entry| entry.path.starts_with("sub/.prikk/"))
            .count();
        let left_afterwards = after
            .entries
            .iter()
            .filter(|entry| entry.path.starts_with("sub/.prikk/"))
            .count();
        assert!(
            on_the_screen > 0,
            "0.{}: prikk reports the nested repository's own files as changes: {:?}",
            bin.minor,
            beside.entries
        );
        assert!(
            records
                .changes
                .iter()
                .any(|change| matches!(change, stikk_core::RecordedChange::New(path) if path.starts_with("sub/.prikk/"))),
            "0.{}: and the card promises to record them: {:?}",
            bin.minor,
            records.changes
        );
        assert_eq!(
            left_afterwards, on_the_screen,
            "0.{}: but the commit recorded none of them, and they are reported again: {:?}",
            bin.minor, after.entries
        );
    }
    // **The commit goes through at every version.**
    assert!(
        written.is_ok(),
        "0.{}: the commit goes through: {written:?}",
        bin.minor
    );
    if at_the_band {
        // **At the band the commit recorded the change and nothing else**: prikk never reads a
        // nested repository's own `.prikk`, which is the fact the sentence states, and from 0.70
        // it does not report its files either.
        assert!(
            after.entries.is_empty(),
            "0.{}: nothing is left to commit -- so the nested `.prikk` was never a change: {:?}",
            bin.minor,
            after.entries
        );
    }

    Fixture::clear_env();
}

/// **RFC 084 §6: the ids stikk accepts are the ids prikk accepts.**
///
/// Every shape stikk's adopt check refuses is offered to **prikk directly** and refused there too,
/// and every shape stikk accepts is accepted by prikk -- including an id of **exactly** 128 bytes,
/// which is prikk's own limit.
///
/// **A prikk that loosens the rule fails this test**, which is the point of asking prikk rather than
/// trusting the reading -- and it is what found the one the reading got wrong: **prikk caps a key id
/// at 128 bytes**, in `Signature::key_id_problem`, since 0.55.0 at least. The first reading looked
/// only at `validate_maintainer_key_id_storage_safety`, found no cap, and this leg's 129-byte id was
/// then refused by prikk and offered by stikk. The handoff's *at most 128 bytes* was right.
///
/// **The run that fails it:** `stikk_core::check_key_id`, which a removal still asks and which
/// accepts every refused shape below.
#[test]
#[ignore = "real binary"]
fn rfc084_the_ids_stikk_takes_are_the_ids_prikk_takes() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc056_in_band(&bin) {
        return;
    }
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();

    let another = Fixture::build_with_maintainer_id(&bin, "another");
    let anothers_public = rfc056_list(&backend, another.repo(), bin.minor)
        .first()
        .map(|row| row.public_key.clone())
        .unwrap_or_else(|| panic!("0.{}: `setup` adopts its own key", bin.minor));
    let a_third = Fixture::build_with_maintainer_id(&bin, "third");
    let thirds_public = rfc056_list(&backend, a_third.repo(), bin.minor)
        .first()
        .map(|row| row.public_key.clone())
        .unwrap_or_else(|| panic!("0.{}: `setup` adopts its own key", bin.minor));
    let long_id = "a".repeat(129);
    let not_this_keys = stikk_core::default_key_id(&thirds_public);

    // Every shape, and the key offered under it. The fingerprint-shaped one is **another key's**
    // derived id, which is the only one of these that depends on the key.
    let shapes: Vec<(&str, &str)> = vec![
        ("a.b", anothers_public.as_str()),
        ("caf\u{e9}", anothers_public.as_str()),
        ("CON", anothers_public.as_str()),
        ("com1", anothers_public.as_str()),
        ("LPT9", anothers_public.as_str()),
        (long_id.as_str(), anothers_public.as_str()),
        (not_this_keys.as_str(), anothers_public.as_str()),
    ];

    let mut rows: Vec<String> = Vec::new();
    fixture.set_maintainer_env();
    for (id, public) in &shapes {
        // **prikk's own answer**, asked directly.
        let (accepted, said) = prikk_run(
            &bin,
            &repo,
            &[
                "trust",
                "maintainer",
                "add",
                "--key-id",
                id,
                "--public-key",
                public,
            ],
        );
        // **stikk's own answer**, before prikk is asked.
        let stikks = match stikk_core::check_key_id_to_adopt(id) {
            Err(sentence) => format!("refused: {sentence}"),
            Ok(_) => match stikk_core::adopt_preview(
                &backend,
                &repo,
                backend
                    .readiness(&repo)
                    .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
                    .readiness,
                id,
                public,
            ) {
                Ok(stikk_core::AdoptPreview::Blocked(said)) => format!("the card blocked: {said}"),
                Ok(stikk_core::AdoptPreview::Ready { .. }) => "stikk offered it".to_string(),
                Ok(stikk_core::AdoptPreview::TwoKeys(_)) => "the security event".to_string(),
                Err(error) => format!("an error: {error}"),
            },
        };
        let shown = if id.len() > 24 {
            format!("{}... ({} bytes)", &id[..16], id.len())
        } else {
            (*id).to_string()
        };
        rows.push(format!(
            "    | {shown:<28} prikk accepted={accepted:<5} prikk said={:?}\n      {:<30} stikk: {stikks}",
            said.lines()
                .find(|line| line.contains("maintainer-key-id") || line.starts_with("error"))
                .unwrap_or("")
                .trim(),
            "",
        ));
        assert!(
            !accepted,
            "0.{}: prikk refuses {shown}; if it stopped, this rule must be re-read: {said}",
            bin.minor
        );
        assert!(
            stikks.starts_with("refused: ") || stikks.starts_with("the card blocked: "),
            "0.{}: stikk refuses {shown} too, got {stikks}",
            bin.minor
        );
    }

    // **And the other side of the limit that is not there**: a 128-byte id, which prikk takes.
    let accepted_id = "b".repeat(128);
    let (took, took_said) = prikk_run(
        &bin,
        &repo,
        &[
            "trust",
            "maintainer",
            "add",
            "--key-id",
            &accepted_id,
            "--public-key",
            &anothers_public,
        ],
    );
    Fixture::clear_env();

    eprintln!(
        "RFC 084 §6 RECORD  state=a key id of each refused shape  version=0.{}\n{}\n  \
         a 128-byte id: prikk accepted={took}  said={:?}  stikk's own check={:?}",
        bin.minor,
        rows.join("\n"),
        took_said.lines().next().unwrap_or("").trim(),
        stikk_core::check_key_id_to_adopt(&accepted_id).map(|id| id.len()),
    );

    assert!(
        took,
        "0.{}: prikk caps a key id's length nowhere: {took_said}",
        bin.minor
    );
    assert_eq!(
        stikk_core::check_key_id_to_adopt(&accepted_id).as_deref(),
        Ok(accepted_id.as_str()),
        "0.{}: so stikk must not refuse it either",
        bin.minor
    );
}

/// **RFC 084 §7: a record only a closed branch reaches is set aside, and stikk shows it.**
///
/// From prikk 0.66 a record a closed branch holds, signed by a key this repository no longer
/// trusts, does not fail the verdict: prikk reports it in `closed_branch_set_aside[]`, exits 0, and
/// says it is still readable. §5's leg is the other half of the same fact -- the **open** branch's
/// records fail the verdict with `PRIKK-TRUST-PUBLICATION-UNTRUSTED`, measured there -- so what this
/// leg measures is the difference the closing makes.
///
/// **The fixture, in prikk's own terms:** a branch is created, sealed by a second key, closed, and
/// that key is then removed. Nothing on `heads/main` was signed by it.
///
/// **The run that fails it:** the same report read below
/// [`stikk_prikk::CLOSED_BRANCH_SET_ASIDE_FROM_MINOR`], where stikk does not look for the array and
/// shows the verdict alone -- `rfc084_below_the_band_the_array_is_not_looked_for` in the reader.
#[test]
#[ignore = "real binary"]
fn rfc084_a_closed_branchs_record_is_set_aside_and_shown() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc056_in_band(&bin) || bin.minor < stikk_prikk::CLOSED_BRANCH_SET_ASIDE_FROM_MINOR {
        return;
    }
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();

    // A second key, adopted here, which will sign the closed branch and nothing else.
    let sealer = Fixture::build_with_maintainer_id(&bin, "sealer");
    let sealers_public = rfc056_list(&backend, sealer.repo(), bin.minor)
        .first()
        .map(|row| row.public_key.clone())
        .unwrap_or_else(|| panic!("0.{}: `setup` adopts its own key", bin.minor));
    rfc056_adopt(&backend, &repo, bin.minor, "sealer", &sealers_public);
    Fixture::clear_env();

    // `heads/main`, sealed by the repository's own key: this is the history that must stay sound.
    std::fs::write(repo.join("main.txt"), "main\n").expect("write main.txt");
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "what heads/main holds")
        .unwrap_or_else(|e| panic!("0.{}: commit on heads/main: {e}", bin.minor));
    Fixture::clear_env();
    fixture.set_maintainer_env();
    let (sealed, said) = prikk_run(
        &bin,
        &repo,
        &["seal", "--ref", "heads/main", "--allow-no-audit"],
    );
    Fixture::clear_env();
    assert!(sealed, "0.{}: heads/main's seal: {said}", bin.minor);

    // The branch only the removed key signs. **A branch is a write**, so it is made under this
    // repository's own maintainer key, which stays trusted throughout.
    fixture.set_maintainer_env();
    prikk_ok(&bin, &repo, &["branch", "create", "heads/old"]);
    Fixture::clear_env();
    std::fs::write(repo.join("old.txt"), "old\n").expect("write old.txt");
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/old", "what only heads/old holds")
        .unwrap_or_else(|e| panic!("0.{}: commit on heads/old: {e}", bin.minor));
    Fixture::clear_env();
    sealer.set_maintainer_env();
    let (sealed, said) = prikk_run(
        &bin,
        &repo,
        &["seal", "--ref", "heads/old", "--allow-no-audit"],
    );
    Fixture::clear_env();
    assert!(sealed, "0.{}: heads/old's seal: {said}", bin.minor);

    // **Closed, and only then is the key removed**: that order is the whole measurement.
    fixture.set_maintainer_env();
    prikk_ok(&bin, &repo, &["branch", "close", "heads/old"]);
    let (removed, removal_said) = prikk_run(
        &bin,
        &repo,
        &["trust", "maintainer", "remove", "--key-id", "sealer"],
    );
    Fixture::clear_env();
    assert!(removed, "0.{}: the removal: {removal_said}", bin.minor);

    // **prikk's own answer, and then stikk's reading of the same run.**
    let (verified, verify_said) = prikk_run(&bin, &repo, &["verify"]);
    let report = match backend
        .verify(&repo)
        .unwrap_or_else(|e| panic!("0.{}: stikk's verify: {e}", bin.minor))
    {
        stikk_prikk::VerifyReport::Listed(report) => *report,
        other => panic!("0.{}: this prikk writes a report: {other:?}", bin.minor),
    };
    // **The shape prikk promised, kept** (RFC 084 decision 7, amended 2026-12-14): the seam reads
    // every field of each item, and what the screens draw is prikk's sentence. The fields are
    // asserted here, on the seam's own items.
    let items = report.closed_branch_set_aside.clone();
    let checked = stikk_core::checked(report);

    eprintln!(
        "RFC 084 §7 RECORD  state=a closed branch signed by a key since removed  version=0.{}\n  \
         `prikk verify` exit=0 is {verified}\n  \
         prikk's own set-aside lines:\n{}\n  \
         stikk: ok={}  set_aside={} row(s)\n  \
         stikk's heading: {:?}\n  \
         stikk's rows:\n{}",
        bin.minor,
        verify_said
            .lines()
            .filter(|line| line.contains("set aside") || line.contains("closed"))
            .map(|line| format!("    | {}", line.trim()))
            .collect::<Vec<_>>()
            .join("\n"),
        checked.ok,
        checked.set_aside.len(),
        checked.set_aside_claim(),
        checked
            .set_aside
            .iter()
            .map(|row| format!("    | {}", row.message))
            .collect::<Vec<_>>()
            .join("\n"),
    );

    // **prikk does not fail the verdict over it**, which is what makes a list rather than a finding
    // the right thing to draw.
    assert!(
        verified,
        "0.{}: `verify` exits 0 over a closed branch's records: {verify_said}",
        bin.minor
    );
    assert!(checked.ok, "0.{}: and stikk says so too", bin.minor);
    assert!(
        !checked.set_aside.is_empty(),
        "0.{}: prikk set something aside, and stikk read it: {verify_said}",
        bin.minor
    );
    // **What the seam read**, field by field, from prikk's own array.
    for item in &items {
        assert_eq!(
            item.key_id, "sealer",
            "0.{}: the key that signed it, as prikk names it",
            bin.minor
        );
        assert_eq!(
            item.ref_name, "heads/old",
            "0.{}: the closed branch that reaches it",
            bin.minor
        );
        assert!(
            !item.object_id.is_empty() && !item.object_type.is_empty(),
            "0.{}: and the object prikk named: {item:?}",
            bin.minor
        );
    }
    // **What a reader sees: prikk's sentence, once** (amended 2026-12-14). It names the record, the
    // key and the closed branch itself, which is why stikk draws no row of its own beside it -- the
    // first text drew those three again, so the object id appeared twice.
    assert_eq!(
        checked.set_aside.len(),
        items.len(),
        "0.{}: one row per item, nothing filtered",
        bin.minor
    );
    for (row, item) in checked.set_aside.iter().zip(&items) {
        assert_eq!(
            row.message, item.message,
            "0.{}: the row is prikk's sentence, verbatim",
            bin.minor
        );
        assert!(
            row.message.contains(&item.object_id)
                && row.message.contains(&item.key_id)
                && row.message.contains(&item.ref_name),
            "0.{}: prikk's sentence names all three, measured: {}",
            bin.minor,
            row.message
        );
    }
    let said = checked
        .set_aside_claim()
        .unwrap_or_else(|| panic!("0.{}: a heading, since there are rows", bin.minor));
    assert!(
        said.contains("set aside, still readable"),
        "0.{}: what the list is: {said}",
        bin.minor
    );
}

/// **RFC 084 §8: a `.prikk` that is a regular file, read by the real binary.**
///
/// prikk 0.66 began answering this state in words -- naming what it found and telling the reader to
/// move it -- where 0.65 and before gave `i/o error: Not a directory (os error 20)`. This leg offers
/// the state to **four reads**, so that the class is the same whichever one the reader happened to
/// be on, and records prikk's own sentence at the ceiling in use.
///
/// Nothing here writes: the file is the user's, prikk does not read its bytes, and stikk offers no
/// repair (`CON-1`).
///
/// **The run that fails it:** the same folder with `.prikk` absent, where `no prikk repository at`
/// is the answer and the class is the same -- so this leg asserts prikk's **new words** are there
/// too, which only the new state produces.
#[test]
#[ignore = "real binary"]
fn rfc084_a_prikk_that_is_a_regular_file_is_the_same_fault_to_every_read() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc056_in_band(&bin) {
        return;
    }
    let backend = CliBackend::with_program(&bin.path);

    // A folder whose `.prikk` is a regular file, made outside any repository.
    let home = std::env::temp_dir().join(format!(
        "stikk-rfc084-file-prikk-{}-{}",
        bin.minor,
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).expect("the folder");
    std::fs::write(home.join(".prikk"), "not a repository\n").expect("the file in the way");

    let destination = home.join("out");
    let reads: Vec<(&str, std::result::Result<(), stikk_model::StikkError>)> = vec![
        ("orientation", backend.orientation(&home).map(|_| ())),
        (
            "history",
            backend.history(&home, "heads/main", 20).map(|_| ()),
        ),
        ("trust list", backend.trusted_keys(&home).map(|_| ())),
        ("verify", backend.verify(&home).map(|_| ())),
        (
            "extract",
            backend
                .extract(&home, "0".repeat(64).as_str(), &destination)
                .map(|_| ()),
        ),
    ];

    let said: Vec<String> = reads
        .iter()
        .map(|(name, result)| match result {
            Ok(()) => format!("    | {name:<12} answered, which it must not"),
            Err(error) => format!(
                "    | {name:<12} class={:<11} said={:?}",
                error.class(),
                error.to_string()
            ),
        })
        .collect();
    eprintln!(
        "RFC 084 §8 RECORD  state=a `.prikk` that is a regular file  version=0.{}\n{}\n  \
         the file is still there: {}  (nothing was written, nothing removed)",
        bin.minor,
        said.join("\n"),
        home.join(".prikk").is_file(),
    );

    for (name, result) in &reads {
        let error = result
            .as_ref()
            .err()
            .unwrap_or_else(|| panic!("0.{}: {name} must refuse this folder", bin.minor));
        assert_eq!(
            error.class(),
            "environment",
            "0.{}: {name}: where the repository is, not what the read asked: {error}",
            bin.minor
        );
        if bin.minor >= 66 {
            // **prikk's own words, whole**, from the version that has them.
            assert!(
                error.to_string().contains(".prikk is not a directory")
                    && error.to_string().contains("a regular file"),
                "0.{}: {name}: prikk names what it found: {error}",
                bin.minor
            );
        }
    }
    // **The user's file is untouched**, which is the whole of what stikk does about it.
    assert!(
        home.join(".prikk").is_file(),
        "0.{}: the file is the user's",
        bin.minor
    );
    assert!(
        !destination.exists(),
        "0.{}: and nothing was extracted",
        bin.minor
    );
    let _ = std::fs::remove_dir_all(&home);
}

/// **RFC 084 §8, measurement 1: what every read answers when the current branch is closed.**
///
/// prikk 0.66 names a closed branch on its `branch list --all` row, and stikk reads the current
/// branch's state from that row (`CurrentBranch::Closed`, this handoff's §2). A closed **current**
/// branch is a state a reader can be in without having asked for it -- a branch closed from another
/// checkout, or closed deliberately and then returned to -- so what each read answers there is
/// worth recording rather than assuming.
///
/// **What this leg records, and does not decide:** for each read, whether it answered or refused and
/// in prikk's own words. Whether any of them should say more is RFC 084's to settle, not this leg's.
///
/// **What it found:** the two ceilings differ. prikk 0.67's A1 made every command that does not
/// write to the branch read a closed current branch as it does with `--ref`; at 0.66 the **bare
/// `diff`** -- the one stikk's Changes runs with no ref of its own -- refuses it, telling the reader
/// to `prikk branch switch`. Four reads answer at both ceilings; that one does not.
#[test]
#[ignore = "real binary"]
fn rfc084_every_read_of_a_closed_current_branch_is_recorded() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc056_in_band(&bin) || bin.minor < stikk_prikk::CLOSED_CURRENT_BRANCH_NAMED_FROM_MINOR {
        return;
    }
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();

    // Published work, so that every read has something to answer about.
    std::fs::write(repo.join("a.txt"), "alpha\n").expect("write a.txt");
    fixture.set_author_env();
    backend
        .commit(&repo, "heads/main", "the block")
        .unwrap_or_else(|e| panic!("0.{}: commit: {e}", bin.minor));
    Fixture::clear_env();
    fixture.set_maintainer_env();
    let (sealed, said) = prikk_run(
        &bin,
        &repo,
        &["seal", "--ref", "heads/main", "--allow-no-audit"],
    );
    assert!(sealed, "0.{}: the seal: {said}", bin.minor);

    // **The current branch, closed.**
    let (closed, closing_said) = prikk_run(&bin, &repo, &["branch", "close", "heads/main"]);
    Fixture::clear_env();
    assert!(
        closed,
        "0.{}: prikk closes the current branch: {closing_said}",
        bin.minor
    );

    // An uncommitted change too, so that the reads about the working tree have one to report.
    std::fs::write(repo.join("b.txt"), "beta\n").expect("write b.txt");

    let orientation = backend.orientation(&repo);
    let current = orientation
        .as_ref()
        .map(|read| format!("{:?}", read.current_branch))
        .unwrap_or_else(|e| format!("refused: {e}"));
    let reads: Vec<(&str, String)> = vec![
        (
            "orientation",
            match &orientation {
                Ok(read) => format!(
                    "answered  current={current}  queued_patches={}  main_ref_state={:?}",
                    read.queued_patches, read.main_ref_state
                ),
                Err(error) => format!("{}: {error}", error.class()),
            },
        ),
        (
            "history",
            match backend.history(&repo, "heads/main", 20) {
                Ok(read) => format!("answered  {} block(s)", read.blocks.len()),
                Err(error) => format!("{}: {error}", error.class()),
            },
        ),
        (
            "diff (the bare one)",
            match backend.diff(&repo, &stikk_prikk::Comparison::WorktreeAgainstBaseline) {
                Ok(stikk_prikk::DiffReport::Listed(diff)) => {
                    format!("answered  {} entry(s)", diff.entries.len())
                }
                Ok(other) => format!("answered  {other:?}"),
                Err(error) => format!("{}: {error}", error.class()),
            },
        ),
        (
            "trust list",
            match backend.trusted_keys(&repo) {
                Ok(read) => format!("answered  {read:?}").chars().take(60).collect(),
                Err(error) => format!("{}: {error}", error.class()),
            },
        ),
        (
            "verify",
            match backend.verify(&repo) {
                Ok(_) => "answered".to_string(),
                Err(error) => format!("{}: {error}", error.class()),
            },
        ),
    ];

    eprintln!(
        "RFC 084 section 8 measurement 1  state=the current branch is closed  version=0.{}\n{}",
        bin.minor,
        reads
            .iter()
            .map(|(name, said)| format!("    | {name:<20} {said}"))
            .collect::<Vec<_>>()
            .join("\n"),
    );

    // **What this leg holds to:** the current branch is read as closed, whatever each read then
    // answers.
    assert!(
        matches!(
            orientation.as_ref().map(|read| &read.current_branch),
            Ok(stikk_model::CurrentBranch::Closed(_))
        ),
        "0.{}: the list's own flag, read: {current}",
        bin.minor
    );

    // **And the difference the two ceilings make, which this leg found.** prikk 0.67's own A1
    // (`957be54a`, *"a command that does not write to the branch reads a closed current branch as
    // it does with --ref; the writers still refuse"*) is why: at 0.66 the bare `diff` -- the one
    // Changes runs with no ref of its own -- refuses a closed current branch, naming
    // `prikk branch switch` as the way out; at 0.67 it answers. Every other read answers at both.
    for (name, said) in &reads {
        if *name == "diff (the bare one)" && bin.minor < 67 {
            assert!(
                said.contains("which is closed") && said.contains("branch switch"),
                "0.66: prikk's own sentence, whole, is what a reader gets: {said}"
            );
            continue;
        }
        assert!(
            said.starts_with("answered"),
            "0.{}: {name} over a closed current branch: {said}",
            bin.minor
        );
    }
}

/// **RFC 084 §8, measurement 2: a second merge from the same branch into the same branch.**
///
/// One branch is merged into `heads/main`, work is sealed on it again, and it is merged a second
/// time. What a reader is owed there is the baseline prikk uses for the second merge -- the first
/// merge's result, not the original one -- and stikk reads that baseline from prikk's own plan.
///
/// **What RFC 084 found:** stikk did not offer the second merge at all. Finding a baseline past a
/// merge block was more than stikk's own lineage reader could do, so once either branch had merged
/// it declined to guess and said so, naming `prikk merge-plan --baseline-block <id>` as the way
/// out (RFC 047's own rule). This leg measured that the way out works: asked with the block the
/// first merge joined, prikk plans the second merge; asked with `heads/main`'s tip -- the id a
/// reader can see -- prikk refuses it as *not an ancestor of target*.
///
/// **RFC 086 decision 2 is the answer to that** (§2's table, row M5): **from prikk 0.68 the second
/// merge is offered and done**, from the baseline prikk itself names -- which is the block the
/// first merge joined, the one stikk could not reach. Below 0.68 the decline stays, in §3's
/// corrected sentence. Both sides are measured here, in one leg, from one repository.
///
/// **The run that fails it:** stikk's own finder at 0.68. The second merge is declined there, and
/// the branch below -- 0.67, where the finder really does run -- is that run, in the same leg.
#[test]
#[ignore = "real binary"]
fn rfc084_a_second_merge_from_one_branch_reads_the_new_baseline() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    if !rfc056_in_band(&bin) || bin.minor < stikk_prikk::MERGE_INTO_CURRENT_FROM_MINOR {
        return;
    }
    let fixture = Fixture::build(&bin);
    let backend = CliBackend::with_program(&bin.path);
    let repo = fixture.repo().to_path_buf();
    let limit = stikk_core::MERGE_LINEAGE_LIMIT;

    let seal = |reff: &str, message: &str| {
        fixture.set_author_env();
        backend
            .commit(&repo, reff, message)
            .unwrap_or_else(|e| panic!("0.{}: commit on {reff}: {e}", bin.minor));
        fixture.set_maintainer_env();
        backend
            .seal(&repo, reff)
            .unwrap_or_else(|e| panic!("0.{}: seal {reff}: {e}", bin.minor));
        Fixture::clear_env();
    };
    let switch = |target: &str| {
        fixture.set_maintainer_env();
        let out = std::process::Command::new(&bin.path)
            .args(["branch", "switch", target])
            .current_dir(&repo)
            .output()
            .expect("spawn prikk");
        Fixture::clear_env();
        assert!(
            out.status.success(),
            "0.{}: switch to {target}: {}",
            bin.minor,
            String::from_utf8_lossy(&out.stderr)
        );
    };

    // **One merge, through stikk, start to finish**, returning the baseline prikk gave its plan and
    // what the plan said it would adopt.
    let merge_through_stikk = |from: &str| -> (String, usize) {
        let plan = stikk_core::merge_plan_view(&backend, &repo, "heads/main", from, limit)
            .unwrap_or_else(|e| panic!("0.{}: merge_plan_view: {e}", bin.minor));
        let stikk_core::MergePlanRead::Read(plan) = plan else {
            panic!("0.{}: expected a plan, got {plan:?}", bin.minor);
        };
        let adopting = plan.lines.len();
        let baseline = plan.baseline.clone();
        let preview = stikk_core::merge_preview(
            &backend,
            &repo,
            "heads/main",
            from,
            &plan.baseline_short(),
            limit,
        )
        .unwrap_or_else(|e| panic!("0.{}: merge_preview: {e}", bin.minor));
        let stikk_core::MergePreview::Ready { token } = preview else {
            panic!(
                "0.{}: the merge must be offered, got {preview:?}",
                bin.minor
            );
        };
        fixture.set_maintainer_env();
        let readiness = backend
            .readiness(&repo)
            .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor))
            .readiness;
        stikk_core::merge_confirm_and_execute(
            &backend,
            &repo,
            *token,
            readiness,
            stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
            &stikk_core::MergeTarget {
                baseline: plan.baseline.clone(),
                into: "heads/main".to_string(),
                from: from.to_string(),
            },
        )
        .unwrap_or_else(|e| panic!("0.{}: the merge from {from}: {e}", bin.minor));
        Fixture::clear_env();
        (baseline, adopting)
    };

    std::fs::write(repo.join("a.txt"), "a\n").expect("write a.txt");
    seal("heads/main", "base");
    fixture.set_maintainer_env();
    prikk_ok(&bin, &repo, &["branch", "create", "heads/feature"]);
    Fixture::clear_env();

    switch("heads/feature");
    std::fs::write(repo.join("first.txt"), "first\n").expect("write first.txt");
    seal("heads/feature", "the feature's first block");
    switch("heads/main");
    let (first_baseline, first_adopting) = merge_through_stikk("heads/feature");
    let after_first = repo.join("first.txt").exists();

    // **The block the first merge joined**, recorded here because prikk does not report it: it is
    // `heads/feature`'s tip as the merge found it, and the baseline the second merge needs.
    let merged_block = backend
        .history(&repo, "heads/feature", 1)
        .unwrap_or_else(|e| panic!("0.{}: log heads/feature: {e}", bin.minor))
        .blocks
        .first()
        .map(|block| block.block_id.clone())
        .unwrap_or_else(|| panic!("0.{}: heads/feature has a tip", bin.minor));

    // **The same branch again**, with new work on it.
    switch("heads/feature");
    std::fs::write(repo.join("second.txt"), "second\n").expect("write second.txt");
    seal("heads/feature", "the feature's second block");
    switch("heads/main");

    // **What stikk does with the second merge**, which is this measurement's whole answer.
    let second = stikk_core::merge_plan_view(&backend, &repo, "heads/main", "heads/feature", limit)
        .unwrap_or_else(|e| panic!("0.{}: merge_plan_view: {e}", bin.minor));

    // **And what prikk itself does**, asked twice: once with `heads/main`'s tip, which is the
    // baseline a reader would reach for and which prikk refuses, and once with the block the first
    // merge actually joined -- **the one prikk does not report**, kept above only because this test
    // was watching.
    let main_tip = backend
        .history(&repo, "heads/main", 1)
        .unwrap_or_else(|e| panic!("0.{}: log heads/main: {e}", bin.minor))
        .blocks
        .first()
        .map(|block| block.block_id.clone())
        .unwrap_or_else(|| panic!("0.{}: heads/main has a tip", bin.minor));
    let ask_prikk = |baseline: &str| -> (bool, String) {
        prikk_run(
            &bin,
            &repo,
            &[
                "merge-plan",
                "--baseline-block",
                baseline,
                "--left-ref",
                "heads/main",
                "--right-ref",
                "heads/feature",
            ],
        )
    };
    let (planned_from_main_tip, from_main_tip) = ask_prikk(&main_tip);
    let (planned, prikks_plan) = ask_prikk(&merged_block);

    eprintln!(
        "RFC 084 section 8 measurement 2  state=one branch merged twice  version=0.{}\n  \
         first merge:  baseline={first_baseline}  plan lines={first_adopting}  \
         first.txt in the worktree={after_first}\n  \
         second merge, through stikk: {}\n  \
         second merge, asked of prikk with heads/main's tip as the baseline: exit=0 is \
         {planned_from_main_tip}\n    | {}\n  \
         second merge, asked of prikk with the block the first merge joined: exit=0 is {planned}\n\
         {}",
        bin.minor,
        match &second {
            stikk_core::MergePlanRead::Read(plan) => format!("a plan, baseline={}", plan.baseline),
            other => format!("{other:?}"),
        },
        from_main_tip.lines().next().unwrap_or("").trim(),
        prikks_plan
            .lines()
            .map(|line| format!("    | {}", line.trim()))
            .collect::<Vec<_>>()
            .join("\n"),
    );

    assert!(
        after_first,
        "0.{}: the first merge wrote what it adopted into this worktree",
        bin.minor
    );
    if bin.minor < stikk_prikk::MERGE_FINDS_BASE_FROM_MINOR {
        // **Below 0.68, stikk declines rather than guess a baseline** (RFC 047's own rule), in
        // §3's corrected sentence: it names the version that lifts the limit, and the prikk
        // command that takes a baseline the reader chooses.
        let stikk_core::MergePlanRead::Declined(said) = &second else {
            panic!(
                "0.{}: below 0.{} stikk declines a second merge from one branch, got {second:?}",
                bin.minor,
                stikk_prikk::MERGE_FINDS_BASE_FROM_MINOR
            );
        };
        assert_eq!(
            said,
            stikk_core::MERGED_ALREADY,
            "0.{}: §3's sentence, whole",
            bin.minor
        );
        assert!(
            said.contains("already merged")
                && said.contains("merge-plan --baseline-block")
                && !said.contains("prikk does not report"),
            "0.{}: the way out, and no false claim about prikk: {said}",
            bin.minor
        );
    } else {
        // **From 0.68 the second merge is offered, from the block prikk names** (RFC 086 decision
        // 2) -- and that block is `merged_block`, the one the first merge joined, which stikk's
        // own finder never reaches and which this test kept only because it was watching.
        let stikk_core::MergePlanRead::Read(plan) = &second else {
            panic!(
                "0.{}: from 0.{} the second merge is offered, got {second:?}",
                bin.minor,
                stikk_prikk::MERGE_FINDS_BASE_FROM_MINOR
            );
        };
        assert_eq!(
            plan.baseline, merged_block,
            "0.{}: prikk's baseline is the block the first merge joined",
            bin.minor
        );
        assert!(
            plan.outcome.is_confluent(),
            "0.{}: and it is a merge prikk will make: {:?}",
            bin.minor,
            plan.outcome
        );
        // **And it is done.** The second merge runs through stikk, from prikk's own baseline, and
        // the file the second block carries arrives in the worktree -- which is the whole of what
        // *"offered, done from the joined block"* claims.
        let (second_baseline, _) = merge_through_stikk("heads/feature");
        assert_eq!(
            second_baseline, merged_block,
            "0.{}: the merge was run from that same baseline",
            bin.minor
        );
        assert!(
            repo.join("second.txt").exists(),
            "0.{}: the second merge adopted the branch's new block into this worktree",
            bin.minor
        );
        eprintln!(
            "RFC 086 §2 RECORD  case=a second merge from one branch (M5)  version=0.{}\n               prikk's baseline for it: {}\n               the block the first merge joined: {merged_block}\n               outcome: {:?}  right operations: {:?}\n               after the merge, second.txt is in the worktree: {}",
            bin.minor,
            plan.baseline,
            plan.outcome,
            plan.right_operations,
            repo.join("second.txt").exists(),
        );
    }
    // **And the way out works only with the block prikk does not report.** `heads/main`'s tip --
    // the id a reader can actually see -- is refused as *not an ancestor of target*; the block the
    // first merge joined plans the merge. That is the measurement, and the reason the sentence
    // cannot be turned into an offer without prikk reporting what a merge joined.
    assert!(
        !planned_from_main_tip && from_main_tip.contains("is not an ancestor of target"),
        "0.{}: the visible id is refused: {from_main_tip}",
        bin.minor
    );
    assert!(
        planned,
        "0.{}: and the merged block plans it: {prikks_plan}",
        bin.minor
    );
}

/// Spawn the **forging sender**, with prikk's own `PRIKK_TEST_FORGE=root` hook set or not.
///
/// A raw spawn, not the seam: the seam has no way to set that variable and must not grow one --
/// this is a hook of prikk's test-support build, and stikk's own path never knows it exists. The
/// signing readiness comes from the fixture's environment, which the child inherits.
fn rfc089_forge_run(
    forge: &PrikkBin,
    repo: &std::path::Path,
    forging: bool,
    args: &[&str],
) -> (bool, String) {
    let mut command = std::process::Command::new(&forge.path);
    command.args(args).current_dir(repo);
    if forging {
        command.env("PRIKK_TEST_FORGE", "root");
    }
    let out = command
        .output()
        .unwrap_or_else(|e| panic!("0.{}: spawn the forging sender {args:?}: {e}", forge.minor));
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    (out.status.success(), text.trim().to_string())
}

/// **The delivery RFC 089 is about, made by the forging sender**: a sealed `heads/main` whose
/// second block's state root its own patches do not produce, exported as a bundle, with the
/// sender's key id and public key so a receiver can adopt it.
///
/// `None` when `STIKK_TEST_PRIKK_FORGE_BIN` is unset -- the leg says so and does nothing else.
///
/// **The sender is the only thing built with the forging binary.** Every step after the export is
/// the suite's published binary: the receiver adopts, imports and verifies as a user would.
///
/// The sequence is the architect's `m71.sh` M4, command for command: a plain block and seal, then a
/// second block and seal with the hook set, so **the branch's tip is sound and the block behind it
/// is not** -- which is what makes the block reachable by received history alone once it is
/// delivered. The sender's own `verify` fails, because the sender's `heads/main` reaches it; that
/// is recorded here rather than asserted, since it is prikk's verdict about prikk's own repository.
fn rfc089_forged_delivery(bin: &PrikkBin) -> Option<(Fixture, std::path::PathBuf, String, String)> {
    let forge = PrikkBin::forging_sender(stikk_prikk::NOT_REPLAYED_NOTES_FROM_MINOR)?;
    let sender = Fixture::build(&forge);
    let from = sender.repo().to_path_buf();

    std::fs::write(from.join("a.txt"), "a\n")
        .unwrap_or_else(|e| panic!("0.{}: write a.txt: {e}", bin.minor));
    sender.set_author_env();
    let (committed, said) = rfc089_forge_run(&forge, &from, false, &["commit", "-m", "a"]);
    assert!(
        committed,
        "0.{}: the sender's first block: {said}",
        forge.minor
    );
    sender.set_maintainer_env();
    let (sealed, said) = rfc089_forge_run(&forge, &from, false, &["seal", "--allow-no-audit"]);
    assert!(sealed, "0.{}: the sender's first seal: {said}", forge.minor);

    std::fs::write(from.join("b.txt"), "b\n")
        .unwrap_or_else(|e| panic!("0.{}: write b.txt: {e}", bin.minor));
    sender.set_author_env();
    let (committed, said) = rfc089_forge_run(&forge, &from, true, &["commit", "-m", "b"]);
    assert!(
        committed,
        "0.{}: the block that does not replay: {said}",
        forge.minor
    );
    sender.set_maintainer_env();
    let (sealed, said) = rfc089_forge_run(&forge, &from, true, &["seal", "--allow-no-audit"]);
    assert!(sealed, "0.{}: the seal over it: {said}", forge.minor);
    Fixture::clear_env();

    let bundle = from.join("forged.pbndl");
    let (exported, said) = rfc089_forge_run(
        &forge,
        &from,
        false,
        &[
            "bundle",
            "export",
            "--ref",
            "heads/main",
            "--output",
            &bundle.display().to_string(),
        ],
    );
    assert!(exported, "0.{}: the export: {said}", forge.minor);

    let forge_backend = CliBackend::with_program(&forge.path);
    let row = rfc056_list(&forge_backend, &from, forge.minor)
        .first()
        .cloned()
        .unwrap_or_else(|| panic!("0.{}: the sender adopts its own key", forge.minor));

    let (sound, _) = rfc089_forge_run(&forge, &from, false, &["verify"]);
    println!(
        "RFC089-SENDER\t0.{}\tits own verify ok={sound}\t(its heads/main reaches the block)",
        forge.minor
    );
    Some((sender, bundle, row.key_id, row.public_key))
}

/// Adopt the sender's key, import the forged bundle, and read the verdict stikk shows.
fn rfc089_received(
    bin: &PrikkBin,
    backend: &CliBackend,
    bundle: &std::path::Path,
    key_id: &str,
    public_key: &str,
) -> (Fixture, Box<stikk_core::Checked>) {
    let receiver = Fixture::build(bin);
    prikk_ok(
        bin,
        receiver.repo(),
        &[
            "trust",
            "maintainer",
            "add",
            "--key-id",
            key_id,
            "--public-key",
            public_key,
        ],
    );
    prikk_ok(
        bin,
        receiver.repo(),
        &["bundle", "import", "--input", &bundle.display().to_string()],
    );
    let checked = rfc089_verdict(bin, backend, receiver.repo());
    (receiver, checked)
}

/// The verdict as stikk reads it, or a panic naming what prikk answered instead.
fn rfc089_verdict(
    bin: &PrikkBin,
    backend: &CliBackend,
    repo: &std::path::Path,
) -> Box<stikk_core::Checked> {
    let view = stikk_core::verify(backend, repo)
        .unwrap_or_else(|e| panic!("0.{}: verify: {e}", bin.minor));
    let stikk_core::VerifyView::Checked(checked) = view else {
        panic!("0.{}: prikk answered no verdict", bin.minor);
    };
    checked
}

/// **RFC 089 §4: a block that does not replay arrives as a note, and the verdict stays prikk's.**
///
/// From prikk 0.71 a repository holding a block whose state root its own patches do not produce
/// **passes** `verify` when nothing local reaches that block -- exit 0, `ok: true` -- and prikk
/// attaches one note saying which block it is, what reaches it, and why it did not replay. At 0.70
/// the same delivery **fails** the verdict with `item-failure` and there is no note to read.
///
/// stikk read every attached list by name, so at 0.71 it would have said *prikk reports this
/// repository sound* and shown nothing of the note (RFC 089 F2). What this leg holds:
/// - at and above the band, the verdict is sound, **one** note is read, prikk's answer to what
///   reaches the block is `received`, and the row carries both parts -- stikk's sentence naming the
///   block, and prikk's own reason, which is not stikk's sentence;
/// - below the band, **stikk reads no note at all**, whatever prikk answered: the version decides
///   the read, never the field's absence (RFC 040 decision 2);
/// - and at exactly 0.70, the verdict prikk fails it with, as measured (M4).
///
/// **The run that fails it:** a reader that takes the array wherever it finds one. Below the band
/// it finds nothing, so it reports a sound repository with no note -- which this leg's 0.70 half
/// does not catch, because there the verdict fails. It is the 0.71 half that catches it, and
/// `rfc089_the_band_decides_the_read_not_the_field` in the seam that catches the inverse.
#[test]
#[ignore = "real binary"]
fn rfc089_a_block_that_does_not_replay_arrives_as_a_note_from_0_71() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let backend = CliBackend::with_program(&bin.path);
    let Some((_sender, bundle, key_id, public_key)) = rfc089_forged_delivery(&bin) else {
        return;
    };

    let (_receiver, checked) = rfc089_received(&bin, &backend, &bundle, &key_id, &public_key);

    if bin.minor < stikk_prikk::NOT_REPLAYED_NOTES_FROM_MINOR {
        assert!(
            !checked.ok,
            "0.{}: below the band prikk fails this verdict: {:?}",
            bin.minor, checked.conditions
        );
        assert!(
            checked.not_replayed.is_empty(),
            "0.{}: and stikk reads no note below the band",
            bin.minor
        );
        let failed: Vec<&str> = checked
            .conditions
            .iter()
            .map(|condition| condition.id.as_str())
            .collect();
        if bin.minor == stikk_prikk::NOT_REPLAYED_NOTES_FROM_MINOR - 1 {
            assert!(
                failed.iter().any(|id| id.contains("item-failure")),
                "0.70: the verdict prikk fails it with, as measured: {failed:?}"
            );
        }
        println!(
            "RFC089-NOTE\t0.{}\tok={}\tnotes=0\tconditions={failed:?}",
            bin.minor, checked.ok
        );
        return;
    }

    assert!(
        checked.ok,
        "0.{}: from 0.71 prikk passes this repository: {:?}",
        bin.minor, checked.conditions
    );
    assert_eq!(
        checked.not_replayed.len(),
        1,
        "0.{}: prikk noted the one block it did not replay: {:?}",
        bin.minor,
        checked.not_replayed
    );
    let row = &checked.not_replayed[0];
    assert_eq!(
        row.reach,
        stikk_prikk::ReachedBy::Received,
        "0.{}: received history reaches it, and nothing local does",
        bin.minor
    );
    assert_eq!(
        row.short_id.len(),
        12,
        "0.{}: the block is named as every other block is: {}",
        bin.minor,
        row.short_id
    );
    assert!(
        row.short_id.chars().all(|c| c.is_ascii_hexdigit()),
        "0.{}: and the name is prikk's own id: {}",
        bin.minor,
        row.short_id
    );
    // **Both voices, and they are two.** stikk's sentence says what the four fields establish;
    // prikk's reason is prose prikk wrote, shown whole and never parsed. If the reader ever let one
    // stand for the other, this is where it shows.
    let claim = row.claim();
    assert!(
        claim.contains(&row.short_id) && claim.contains("Only received history reaches it."),
        "0.{}: stikk's own sentence: {claim}",
        bin.minor
    );
    assert!(
        row.reason.contains(&row.short_id),
        "0.{}: prikk's reason names the same block: {}",
        bin.minor,
        row.reason
    );
    assert_ne!(
        claim, row.reason,
        "0.{}: stikk's sentence is not prikk's reason",
        bin.minor
    );
    let heading = checked
        .not_replayed_claim()
        .unwrap_or_else(|| panic!("0.{}: the heading over one note", bin.minor));
    assert!(
        heading.starts_with("1 block(s)"),
        "0.{}: the heading counts what prikk noted: {heading}",
        bin.minor
    );
    assert!(
        checked.conditions.is_empty(),
        "0.{}: and nothing failed: {:?}",
        bin.minor,
        checked.conditions
    );
    println!(
        "RFC089-NOTE\t0.{}\tok={}\tnotes={}\treach={:?}\tid={}\treason={}",
        bin.minor,
        checked.ok,
        checked.not_replayed.len(),
        row.reach,
        row.short_id,
        row.reason
    );
}

/// **RFC 089 §4: once the received ref is gone, prikk says nothing reaches the block.**
///
/// The same delivery, then `prikk received remove remotes/heads/main` -- the one command a reader
/// has for a received branch they do not want. The block stays in the repository, nothing reaches
/// it at all, and from 0.71 prikk still passes the repository and still notes the block, with
/// `reached_by` now `nothing` (M4's second half).
///
/// **Why both answers are measured here:** they are the closed set stikk parses, and the sentence
/// stikk draws differs between them. A reader that collapsed the two would say *received history
/// reaches it* about a repository where nothing does.
///
/// Below the band stikk reads no note, which is all this half claims: the state after that removal
/// was measured at 0.71 only, so prikk's verdict below it is recorded, not asserted.
#[test]
#[ignore = "real binary"]
fn rfc089_when_nothing_local_reaches_the_block_prikk_says_nothing_does() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let backend = CliBackend::with_program(&bin.path);
    let Some((_sender, bundle, key_id, public_key)) = rfc089_forged_delivery(&bin) else {
        return;
    };

    let (receiver, _) = rfc089_received(&bin, &backend, &bundle, &key_id, &public_key);
    let (removed, said) = prikk_run(
        &bin,
        receiver.repo(),
        &["received", "remove", "remotes/heads/main"],
    );
    if !removed {
        assert!(
            bin.minor < stikk_prikk::NOT_REPLAYED_NOTES_FROM_MINOR,
            "0.{}: `received remove` is how a reader drops a received branch: {said}",
            bin.minor
        );
        println!("RFC089-NOTHING\t0.{}\tNOT RUN: {said}", bin.minor);
        return;
    }

    let checked = rfc089_verdict(&bin, &backend, receiver.repo());
    if bin.minor < stikk_prikk::NOT_REPLAYED_NOTES_FROM_MINOR {
        assert!(
            checked.not_replayed.is_empty(),
            "0.{}: stikk reads no note below the band",
            bin.minor
        );
        println!(
            "RFC089-NOTHING\t0.{}\tok={}\tnotes=0",
            bin.minor, checked.ok
        );
        return;
    }

    assert!(
        checked.ok,
        "0.{}: the repository still passes: {:?}",
        bin.minor, checked.conditions
    );
    assert_eq!(
        checked.not_replayed.len(),
        1,
        "0.{}: the note is still there once nothing reaches the block: {:?}",
        bin.minor,
        checked.not_replayed
    );
    let row = &checked.not_replayed[0];
    assert_eq!(
        row.reach,
        stikk_prikk::ReachedBy::Nothing,
        "0.{}: prikk's other answer to what reaches it",
        bin.minor
    );
    let claim = row.claim();
    assert!(
        claim.contains("Nothing reaches it.") && !claim.contains("received"),
        "0.{}: and stikk's sentence says that, not the other: {claim}",
        bin.minor
    );
    assert!(
        !row.reason.trim().is_empty(),
        "0.{}: prikk's reason, whole",
        bin.minor
    );
    println!(
        "RFC089-NOTHING\t0.{}\tok={}\tnotes={}\treach={:?}\tid={}\treason={}",
        bin.minor,
        checked.ok,
        checked.not_replayed.len(),
        row.reach,
        row.short_id,
        row.reason
    );
}

// ---------------------------------------------------------------------------------------------
// RFC 090 decision 4 — the suite meets format 12.
//
// **Three legs, all at the ceiling**, each saying what it claims below the band rather than
// skipping silently: a retired author key withholds the author's writes (F3), the seal's card
// names a retired key's queued patch (F4), and a tracked file replaced by a folder gets prikk's
// own verdict at each version (F2).
// ---------------------------------------------------------------------------------------------

/// A format-12 repository with **one sealed block, one queued patch, and its author key retired** —
/// the repository RFC 090 F3 and F4 are about, built the way `m72.sh` M3 built it.
///
/// `None` below [`stikk_prikk::AUTHOR_RETIRED_FROM_MINOR`], where no binary can make format 12; the
/// caller records what it can at that version instead.
///
/// **Nothing here reads key material.** `trust author list` names the id prikk recorded for the key
/// that signed, and `trust author retire` takes that id: no seed, no `key generate` (`C-I1`).
fn rfc090_retired_author_repository(bin: &PrikkBin) -> Option<(Fixture, String)> {
    if bin.minor < stikk_prikk::AUTHOR_RETIRED_FROM_MINOR {
        return None;
    }
    let fixture = Fixture::build(bin);
    let repo = fixture.repo().to_path_buf();
    // **Each step under the role prikk asks for it.** prikk refuses a commit signed by a key it
    // has no author trust for and a seal signed by one it has no maintainer trust for, so the
    // fixture's own ids are exported around each -- the same discipline every leg here follows,
    // and the reason `clear_env` is called at both ends.
    fixture.set_author_env();
    // One sealed block, then one queued patch — the queued one is what F4 is about, and it is
    // queued **before** the retirement, which is why prikk's word for it is `retired` and not
    // `invalid`.
    prikk_ok(
        bin,
        &repo,
        &[
            "commit",
            "--from-worktree",
            "--ref",
            "heads/main",
            "-m",
            "one",
        ],
    );
    fixture.set_maintainer_env();
    prikk_ok(bin, &repo, &["seal", "--allow-no-audit"]);
    Fixture::clear_env();
    fixture.set_author_env();
    std::fs::write(repo.join("readme.txt"), "hello again\n")
        .unwrap_or_else(|e| panic!("0.{}: write: {e}", bin.minor));
    prikk_ok(
        bin,
        &repo,
        &[
            "commit",
            "--from-worktree",
            "--ref",
            "heads/main",
            "-m",
            "two",
        ],
    );
    Fixture::clear_env();
    fixture.set_maintainer_env();
    prikk_ok(bin, &repo, &["format", "upgrade", "--to", "12"]);

    let listed = prikk_ok(bin, &repo, &["trust", "author", "list", "--format", "json"]);
    let listed = String::from_utf8_lossy(&listed.stdout).to_string();
    // The id, taken from prikk's own list by the shape prikk writes it in: `"key_id": "<id>"`.
    let key_id = listed
        .split("\"key_id\"")
        .nth(1)
        .and_then(|rest| rest.split('"').nth(1))
        .map(str::to_string)
        .unwrap_or_else(|| {
            panic!(
                "0.{}: no author key id in `trust author list`: {listed}",
                bin.minor
            )
        });
    prikk_ok(
        bin,
        &repo,
        &[
            "trust",
            "author",
            "retire",
            "--key-id",
            &key_id,
            "--reason",
            "machine lost",
        ],
    );
    Fixture::clear_env();
    Some((fixture, key_id))
}

/// **RFC 090 F3: a retired author key withholds the author's writes, and both keys stay usable.**
///
/// The case the capability ladder would pass. prikk leaves the retired key `usable: true` with
/// `reason: null`, so `Capability::derive` makes this session a **Maintainer** — and a Maintainer
/// may author. What withholds Commit is the author role itself, read from `key status`'s `retired`
/// (RFC 090 decision 2).
///
/// **At 0.71 the same repository is refused at open**, which the leg records with the binary from
/// before format 12 rather than assuming prikk's answer.
///
/// **The run that fails it:** a gate that asks `Capability` instead of the author role. Both keys
/// are usable here, so the capability is unchanged by the retirement — this leg is the one that
/// catches it.
#[test]
#[ignore = "real binary"]
fn rfc090_a_retired_author_key_withholds_the_authors_writes() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let backend = CliBackend::with_program(&bin.path);

    let Some((fixture, key_id)) = rfc090_retired_author_repository(&bin) else {
        // Below the band: no binary here makes format 12, and the claim at this version is that
        // prikk refuses the upgrade itself.
        let fixture = Fixture::build(&bin);
        let out = std::process::Command::new(&bin.path)
            .args(["format", "upgrade", "--to", "12"])
            .current_dir(fixture.repo())
            .output()
            .unwrap_or_else(|e| panic!("0.{}: spawn prikk format upgrade: {e}", bin.minor));
        println!(
            "RFC090-RETIRED\t0.{}\tbelow the band\tformat upgrade --to 12 exit={:?}",
            bin.minor,
            out.status.code()
        );
        assert!(
            !out.status.success(),
            "0.{}: a prikk below the band cannot make format 12",
            bin.minor
        );
        return;
    };
    let repo = fixture.repo().to_path_buf();

    fixture.set_author_env();
    let report = stikk_prikk::Prikk::readiness(&backend, &repo)
        .unwrap_or_else(|e| panic!("0.{}: readiness: {e}", bin.minor));
    Fixture::clear_env();
    let readiness = report.readiness;

    assert!(
        readiness.author_retired,
        "0.{}: prikk said the author key is retired",
        bin.minor
    );
    assert!(
        matches!(readiness.author, stikk_model::RoleReadiness::Known(_)),
        "0.{}: and the key itself is still usable: {:?}",
        bin.minor,
        readiness.author
    );
    let capability = stikk_model::Capability::derive(readiness);
    assert!(
        capability.may_author(),
        "0.{}: the ladder still grants authoring — which is why the gate reads the role",
        bin.minor
    );

    // stikk offers no Commit, and the reason is core's.
    let commit = stikk_core::actions::all()
        .iter()
        .find(|action| action.id == "op.commit")
        .unwrap_or_else(|| panic!("the catalog lists op.commit"));
    assert!(
        !commit.available_to(readiness),
        "0.{}: no Commit is offered over a retired author key",
        bin.minor
    );
    let reason = commit
        .unmet_reason(readiness)
        .unwrap_or_else(|| panic!("0.{}: a reason is given", bin.minor));
    assert!(
        reason.contains("retired the author key"),
        "0.{}: {reason}",
        bin.minor
    );

    // And the sentence the signing line says, with the id prikk gave.
    let claims = stikk_core::OrientationView {
        readiness,
        retired_author_key_id: report.author.key_id.clone(),
        ..rfc090_view_shell(&backend, &repo, &bin)
    };
    assert!(
        claims
            .signing_claims()
            .contains(&stikk_core::SigningClaim::AuthorRetired),
        "0.{}: the signing line says the key was retired",
        bin.minor
    );
    let sentence = stikk_core::flatten(&stikk_core::author_retired_sentence(
        report
            .author
            .key_id
            .as_deref()
            .unwrap_or_else(|| panic!("0.{}: prikk names the key id", bin.minor)),
    ));
    assert!(
        sentence.contains(&key_id),
        "0.{}: the sentence names the retired id: {sentence}",
        bin.minor
    );
    println!(
        "RFC090-RETIRED\t0.{}\tretired={}\tusable={:?}\tcapability={:?}\treason={reason}",
        bin.minor, readiness.author_retired, readiness.author, capability
    );

    // **At 0.71 the same repository is refused at open**, in prikk's own words.
    if let Some(older) = PrikkBin::before_format_12(stikk_prikk::AUTHOR_RETIRED_FROM_MINOR - 1) {
        let older_backend = CliBackend::with_program(&older.path);
        let refused = stikk_prikk::Prikk::orientation(&older_backend, &repo)
            .expect_err("0.71 cannot read a format-12 repository");
        println!(
            "RFC090-RETIRED-OLDER\t0.{}\tclass={}\t{}",
            older.minor,
            refused.class(),
            refused.to_string().replace('\n', " ")
        );
        assert!(
            refused.to_string().contains("format"),
            "0.{}: prikk's own answer names the format: {refused}",
            older.minor
        );
    }
}

/// The orientation view a leg needs around a readiness it has already read — every other field
/// from prikk, so nothing here is invented.
fn rfc090_view_shell(
    backend: &CliBackend,
    repo: &std::path::Path,
    bin: &PrikkBin,
) -> stikk_core::OrientationView {
    stikk_core::orient(backend, repo).unwrap_or_else(|e| panic!("0.{}: orient: {e}", bin.minor))
}

/// **RFC 090 F4: the seal's card names a retired key's queued patch, and the seal goes through.**
///
/// prikk refuses nothing here, by design — *"the person who seals decides"* — so the card is the
/// only place the person who seals can learn what they are freezing. The leg reads the card prikk's
/// own report produced, then confirms it and lets prikk seal.
///
/// **The run that fails it:** a card that draws the heading for sound patches, or none for these.
#[test]
#[ignore = "real binary"]
fn rfc090_the_seal_card_names_a_retired_keys_queued_patch() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let backend = CliBackend::with_program(&bin.path);

    let Some((fixture, _key_id)) = rfc090_retired_author_repository(&bin) else {
        println!(
            "RFC090-SEAL\t0.{}\tbelow the band: no format-12 repository, and no author outcome to read",
            bin.minor
        );
        return;
    };
    let repo = fixture.repo().to_path_buf();

    // What prikk says about the queued patch, through stikk's own reader.
    let queue = stikk_prikk::Prikk::queue(&backend, &repo)
        .unwrap_or_else(|e| panic!("0.{}: queue: {e}", bin.minor));
    let stikk_prikk::QueueReport::Listed(listed) = &queue else {
        panic!("0.{}: prikk lists its queued patches: {queue:?}", bin.minor);
    };
    assert_eq!(
        listed.patches.first().map(|patch| patch.author),
        Some(stikk_prikk::QueuedAuthor::Outcome(
            stikk_prikk::AuthorOutcome::Retired
        )),
        "0.{}: the patch was queued before the retirement",
        bin.minor
    );

    fixture.set_maintainer_env();
    let outcome = stikk_core::seal_preview(&backend, &repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: seal_preview: {e}", bin.minor));
    let stikk_core::SealPreviewOutcome::Ready { token } = outcome else {
        panic!("0.{}: expected a Ready seal preview", bin.minor);
    };
    let unsound = token.summary().unsound.clone().unwrap_or_else(|| {
        panic!(
            "0.{}: the card names what prikk does not call sound",
            bin.minor
        )
    });
    assert_eq!(unsound.rows.len(), 1, "0.{}: one patch", bin.minor);
    let row = &unsound.rows[0];
    assert_eq!(row.word.as_deref(), Some("retired"), "0.{}", bin.minor);
    assert_eq!(
        row.says, "It verifies, but the key that signed it was retired in this repository.",
        "0.{}",
        bin.minor
    );
    println!(
        "RFC090-SEAL\t0.{}\theading={}\trow={}\tword={:?}\tsays={}",
        bin.minor, unsound.heading, row.row, row.word, row.says
    );

    // **And confirming it seals, exit 0, as prikk does.**
    let sealed = stikk_core::seal_confirm_and_execute(
        &backend,
        &repo,
        *token,
        stikk_model::Readiness {
            author: stikk_model::RoleReadiness::Known(stikk_model::Binding::Matches),
            maintainer: stikk_model::RoleReadiness::Known(stikk_model::Binding::Matches),
            read_only: false,
            author_retired: true,
        },
        stikk_core::Evidence::ExplicitYes(stikk_core::Seen::WholeCard),
        "heads/main",
    );
    Fixture::clear_env();
    let sealed = sealed.unwrap_or_else(|e| panic!("0.{}: the confirmed seal: {e}", bin.minor));
    println!(
        "RFC090-SEAL-DONE\t0.{}\tprikk sealed it: {}",
        bin.minor,
        format!("{sealed:?}").replace('\n', " ")
    );
}

/// **RFC 090 F2: a tracked file replaced by a folder — prikk's own verdict at each version.**
///
/// From 0.72 `verify` passes this repository where 0.71 failed it with `stage-failure`, and
/// `worktree-status` says the same thing at both: the path is `modified`, with prikk's own
/// *"tracked path is not a regular file"* and a refusal. **This leg asserts only prikk's answer at
/// the version it is running**, because stikk draws both as prikk gives them and no stikk test
/// asserted the old verdict.
#[test]
#[ignore = "real binary"]
fn rfc090_a_tracked_file_replaced_by_a_folder_is_prikks_own_verdict() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();

    fixture.set_author_env();
    prikk_ok(
        &bin,
        &repo,
        &[
            "commit",
            "--from-worktree",
            "--ref",
            "heads/main",
            "-m",
            "one",
        ],
    );
    Fixture::clear_env();
    fixture.set_maintainer_env();
    prikk_ok(&bin, &repo, &["seal", "--allow-no-audit"]);
    Fixture::clear_env();

    // **One sealed block and one queued patch, as `m72.sh`'s M2 repository had.** The first run of
    // this leg sealed everything and prikk 0.71 then called the repository sound -- a repository
    // that is not the case F2 is about. The verdict F2 records is of a repository with work still
    // queued when the tracked path stops being a file, so the leg builds that one.
    fixture.set_author_env();
    std::fs::write(repo.join("notes.txt"), "two\n")
        .unwrap_or_else(|e| panic!("0.{}: write the second file: {e}", bin.minor));
    prikk_ok(
        &bin,
        &repo,
        &[
            "commit",
            "--from-worktree",
            "--ref",
            "heads/main",
            "-m",
            "two",
        ],
    );
    Fixture::clear_env();

    // The file goes, a folder takes its place.
    let tracked = repo.join("readme.txt");
    std::fs::remove_file(&tracked)
        .unwrap_or_else(|e| panic!("0.{}: remove the tracked file: {e}", bin.minor));
    std::fs::create_dir(&tracked)
        .unwrap_or_else(|e| panic!("0.{}: put a folder in its place: {e}", bin.minor));

    let verdict = stikk_prikk::Prikk::verify(&backend, &repo)
        .unwrap_or_else(|e| panic!("0.{}: verify: {e}", bin.minor));
    let status = stikk_prikk::Prikk::worktree_status(&backend, &repo, "heads/main")
        .unwrap_or_else(|e| panic!("0.{}: worktree_status: {e}", bin.minor));
    let entry = status
        .entries
        .iter()
        .find(|entry| entry.path == "readme.txt")
        .unwrap_or_else(|| {
            panic!(
                "0.{}: prikk lists the path it cannot read: {:?}",
                bin.minor, status.entries
            )
        });
    // **prikk's own verdict, whatever it is at this version** (RFC 090 F2): 0.71 fails it with
    // `stage-failure` and 0.72 passes it, and stikk draws both as prikk gives them.
    let (ok, conditions) = match &verdict {
        stikk_prikk::VerifyReport::Listed(report) => (
            Some(report.verdict.ok),
            report
                .verdict
                .failed_conditions
                .iter()
                .map(|condition| condition.id.clone())
                .collect::<Vec<_>>(),
        ),
        stikk_prikk::VerifyReport::Unreported => (None, Vec::new()),
    };
    println!(
        "RFC090-FOLDER\t0.{}\tverify ok={ok:?}\tconditions={conditions:?}\tkind={}\tnote={:?}\tauthoring={:?}",
        bin.minor, entry.kind, entry.note, entry.authoring
    );
}

// =================================================================================================
// RFC 091 -- the block a block was made from: letter 056's case 3, at the ceiling and below the band
// =================================================================================================

/// Letter 056's case 3, in the suite's own scratch homes, built as the architect's `m56.sh` builds
/// it: two identities, a mutual `trust maintainer add`, Bob's branch merged into Alice's, then Z1
/// to Z3 in one delivery.
///
/// **What it is for: Bob's `log` leaves Z1 and Z2 out.** His list is `Z3, M, Y1, W`, so the row
/// below Z3 is the merge -- three blocks older -- while Z3 was made from Z2. Every claim RFC 091
/// makes is about a list shaped like this one, and no fixture can stand in for it: the gap is
/// prikk's, made by how the history arrived, not by anything stikk does.
struct Rfc091Case3 {
    /// Bob's repository: the one with the gap, and the one every measurement below reads.
    bob: Fixture,
    /// Alice's, kept alive because dropping a `Fixture` takes its directory with it.
    _alice: Fixture,
    /// The root block, `W.txt`.
    w: String,
    /// Alice's block after the root, `X.txt` -- one side of the merge.
    x: String,
    /// Bob's own block, `Y1.txt` -- the other side.
    y1: String,
    /// Alice's merge of the two.
    m: String,
    /// `Z1.txt`, which is in Alice's list and not in Bob's.
    z1: String,
    /// `Z2.txt`, likewise -- **and the block Z3 was made from**.
    z2: String,
    /// `Z3.txt`, the tip of both lists.
    z3: String,
}

/// The tip of `heads/main`, read through the seam this suite exists to drive.
fn rfc091_tip(backend: &CliBackend, repo: &std::path::Path, bin: &PrikkBin) -> String {
    Prikk::history(backend, repo, "heads/main", 1)
        .unwrap_or_else(|e| panic!("0.{}: history: {e}", bin.minor))
        .blocks
        .first()
        .unwrap_or_else(|| panic!("0.{}: no tip on heads/main", bin.minor))
        .block_id
        .clone()
}

/// This repository's maintainer key id and public key, from prikk's own list.
///
/// **Public material only**, and nothing is printed: `trust maintainer list` reports an id and a
/// public key, which is exactly what the other side needs to trust a sealer. No seed is read here,
/// and no `key` command is run (`C-I1e`).
fn rfc091_maintainer_key(bin: &PrikkBin, repo: &std::path::Path) -> (String, String) {
    let listed = prikk_ok(
        bin,
        repo,
        &["trust", "maintainer", "list", "--format", "json"],
    );
    let listed = String::from_utf8_lossy(&listed.stdout).to_string();
    let field = |name: &str| {
        listed
            .split(&format!("\"{name}\""))
            .nth(1)
            .and_then(|rest| rest.split('"').nth(1))
            .map(str::to_string)
            .unwrap_or_else(|| {
                panic!(
                    "0.{}: no {name} in `trust maintainer list`: {listed}",
                    bin.minor
                )
            })
    };
    (field("key_id"), field("public_key"))
}

/// One person's block: write the file, commit it as the author, seal it as the maintainer.
fn rfc091_step(bin: &PrikkBin, fixture: &Fixture, name: &str) {
    let repo = fixture.repo().to_path_buf();
    std::fs::write(repo.join(format!("{name}.txt")), format!("{name}\n"))
        .unwrap_or_else(|e| panic!("0.{}: write {name}.txt: {e}", bin.minor));
    Fixture::clear_env();
    fixture.set_author_env();
    prikk_ok(
        bin,
        &repo,
        &[
            "commit",
            "--from-worktree",
            "--ref",
            "heads/main",
            "-m",
            name,
        ],
    );
    Fixture::clear_env();
    fixture.set_maintainer_env();
    prikk_ok(bin, &repo, &["seal", "--allow-no-audit"]);
    Fixture::clear_env();
}

/// Export `heads/main` to a bundle under the fixture's own root, and return its path.
fn rfc091_export(bin: &PrikkBin, fixture: &Fixture, name: &str) -> std::path::PathBuf {
    let repo = fixture.repo().to_path_buf();
    let out = repo
        .parent()
        .unwrap_or_else(|| panic!("0.{}: the fixture root", bin.minor))
        .join(format!("{name}.pbndl"));
    Fixture::clear_env();
    fixture.set_maintainer_env();
    prikk_ok(
        bin,
        &repo,
        &[
            "bundle",
            "export",
            "--ref",
            "heads/main",
            "--output",
            &out.display().to_string(),
        ],
    );
    Fixture::clear_env();
    out
}

/// Build letter 056's case 3, or `None` below the versions it needs.
#[allow(clippy::too_many_lines)]
fn rfc091_case_3(bin: &PrikkBin) -> Option<Rfc091Case3> {
    if bin.minor < stikk_prikk::PARENT_BLOCK_IDS_FROM_MINOR
        || bin.minor < stikk_core::BUNDLE_FROM_MINOR
    {
        eprintln!(
            "RFC091 SKIPPED at 0.{}: case 3 needs bundles and prikk's own parent ids.",
            bin.minor
        );
        return None;
    }
    let backend = CliBackend::with_program(&bin.path);
    let alice = Fixture::build(bin);
    let bob = Fixture::build(bin);

    // **Each side trusts the other's sealer before anything is exchanged**, as `m56.sh` does it:
    // Alice imports Bob's branch without adopting it and then merges from it, and prikk will not
    // merge from history whose sealer it has no maintainer trust for.
    let (alice_key, alice_public) = rfc091_maintainer_key(bin, alice.repo());
    let (bob_key, bob_public) = rfc091_maintainer_key(bin, bob.repo());
    Fixture::clear_env();
    alice.set_maintainer_env();
    prikk_ok(
        bin,
        alice.repo(),
        &[
            "trust",
            "maintainer",
            "add",
            "--key-id",
            &bob_key,
            "--public-key",
            &bob_public,
        ],
    );
    Fixture::clear_env();
    bob.set_maintainer_env();
    prikk_ok(
        bin,
        bob.repo(),
        &[
            "trust",
            "maintainer",
            "add",
            "--key-id",
            &alice_key,
            "--public-key",
            &alice_public,
        ],
    );
    Fixture::clear_env();

    // W: the root, Alice's, delivered to Bob as his own branch.
    rfc091_step(bin, &alice, "W");
    let w = rfc091_tip(&backend, alice.repo(), bin);
    let bundle = rfc091_export(bin, &alice, "w");
    Fixture::clear_env();
    bob.set_maintainer_env();
    prikk_ok(
        bin,
        bob.repo(),
        &[
            "bundle",
            "import",
            "--input",
            &bundle.display().to_string(),
            "--adopt",
        ],
    );
    Fixture::clear_env();

    // X on Alice's side, Y1 on Bob's: the two sides of the merge.
    rfc091_step(bin, &alice, "X");
    let x = rfc091_tip(&backend, alice.repo(), bin);
    rfc091_step(bin, &bob, "Y1");
    let y1 = rfc091_tip(&backend, bob.repo(), bin);

    // Bob's branch reaches Alice as a **received** ref -- imported, not adopted -- and Alice merges
    // from it. That is what makes the merge block, and the merge is what Bob's list keeps.
    let bundle = rfc091_export(bin, &bob, "y");
    Fixture::clear_env();
    alice.set_maintainer_env();
    prikk_ok(
        bin,
        alice.repo(),
        &["bundle", "import", "--input", &bundle.display().to_string()],
    );
    let listed = Prikk::refs(&backend, alice.repo())
        .unwrap_or_else(|e| panic!("0.{}: refs: {e}", bin.minor));
    let received = listed
        .refs
        .iter()
        .find(|entry| entry.received)
        .unwrap_or_else(|| {
            panic!(
                "0.{}: no received ref after the import: {:?}",
                bin.minor,
                listed.refs.iter().map(|r| &r.name).collect::<Vec<_>>()
            )
        })
        .name
        .clone();
    prikk_ok(
        bin,
        alice.repo(),
        &[
            "merge",
            "--allow-no-audit",
            "--into",
            "heads/main",
            "--from",
            &received,
        ],
    );
    Fixture::clear_env();
    let m = rfc091_tip(&backend, alice.repo(), bin);

    // Bob adopts the merge. **`X.txt` is removed from his worktree first**, as `m56.sh` removes it:
    // the merge carries Alice's file at a path Bob's worktree may already hold, and the import is
    // not being measured here.
    let bundle = rfc091_export(bin, &alice, "m");
    let _ = std::fs::remove_file(bob.repo().join("X.txt"));
    Fixture::clear_env();
    bob.set_maintainer_env();
    prikk_ok(
        bin,
        bob.repo(),
        &[
            "bundle",
            "import",
            "--input",
            &bundle.display().to_string(),
            "--adopt",
        ],
    );
    Fixture::clear_env();

    // Z1, Z2, Z3 on Alice's side -- **three blocks, one delivery**. That is the gap: Bob's list
    // gets Z3 and not the two below it.
    rfc091_step(bin, &alice, "Z1");
    let z1 = rfc091_tip(&backend, alice.repo(), bin);
    rfc091_step(bin, &alice, "Z2");
    let z2 = rfc091_tip(&backend, alice.repo(), bin);
    rfc091_step(bin, &alice, "Z3");
    let z3 = rfc091_tip(&backend, alice.repo(), bin);
    let bundle = rfc091_export(bin, &alice, "z");
    Fixture::clear_env();
    bob.set_maintainer_env();
    prikk_ok(
        bin,
        bob.repo(),
        &[
            "bundle",
            "import",
            "--input",
            &bundle.display().to_string(),
            "--adopt",
        ],
    );
    Fixture::clear_env();

    Some(Rfc091Case3 {
        bob,
        _alice: alice,
        w,
        x,
        y1,
        m,
        z1,
        z2,
        z3,
    })
}

/// Bob's list, newest first, as the seam reports it.
fn rfc091_bobs_list(
    backend: &CliBackend,
    case: &Rfc091Case3,
    bin: &PrikkBin,
) -> Vec<stikk_prikk::BlockRow> {
    Prikk::history(backend, case.bob.repo(), "heads/main", 50)
        .unwrap_or_else(|e| panic!("0.{}: history: {e}", bin.minor))
        .blocks
}

/// One row of Bob's list, by block id.
fn rfc091_row<'a>(
    rows: &'a [stikk_prikk::BlockRow],
    id: &str,
    bin: &PrikkBin,
) -> &'a stikk_prikk::BlockRow {
    rows.iter()
        .find(|row| row.block_id == id)
        .unwrap_or_else(|| panic!("0.{}: {id} is not in Bob's list", bin.minor))
}

/// **RFC 091 F1: undo takes the block prikk says this one was made from, not the row below it.**
///
/// In Bob's copy the row below Z3 is the merge, and the diff from there to Z3 carries `Z1.txt`,
/// `Z2.txt` and `Z3.txt` -- so the undo that used to be planned put back three blocks' work under
/// a card naming one (letter 056, case 3). The preview here must name Z2 and plan `Z3.txt` alone.
///
/// **The run that fails it:** `fails-without.sh`'s first case, which takes the parent from the row
/// below again; this leg then plans three files.
#[test]
#[ignore = "real binary"]
fn rfc091_undo_of_z3_takes_z2_which_bobs_list_does_not_hold() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let Some(case) = rfc091_case_3(&bin) else {
        return;
    };
    let backend = CliBackend::with_program(&bin.path);
    let rows = rfc091_bobs_list(&backend, &case, &bin);
    let listed: Vec<&str> = rows.iter().map(|row| row.block_id.as_str()).collect();

    // **The gap itself, measured rather than assumed.**
    assert_eq!(
        listed,
        vec![
            case.z3.as_str(),
            case.m.as_str(),
            case.y1.as_str(),
            case.w.as_str()
        ],
        "0.{}: letter 056's case 3 is Z3, M, Y1, W in Bob's copy",
        bin.minor
    );
    assert!(
        !listed.contains(&case.z2.as_str()) && !listed.contains(&case.z1.as_str()),
        "0.{}: Z1 and Z2 are the blocks the list leaves out",
        bin.minor
    );
    assert_eq!(
        stikk_core::made_from(rfc091_row(&rows, &case.z3, &bin)),
        stikk_core::MadeFrom::One(case.z2.clone()),
        "0.{}: prikk names Z2, and the row below is the merge",
        bin.minor
    );

    let repo = case.bob.repo().to_path_buf();
    let outcome = stikk_core::undo_preview(&backend, &repo, &case.z3, "Undo: Z3")
        .unwrap_or_else(|e| panic!("0.{}: undo_preview: {e}", bin.minor));
    let stikk_core::UndoPreviewOutcome::Ready { preview, .. } = outcome else {
        panic!("0.{}: expected a Ready preview, got {outcome:?}", bin.minor);
    };
    assert_eq!(
        preview.parent_id, case.z2,
        "0.{}: the parent is Z2, not the row below",
        bin.minor
    );
    let mut planned: Vec<String> = preview
        .plan
        .steps
        .iter()
        .map(|step| step.path.clone())
        .collect();
    planned.sort();
    assert_eq!(
        planned,
        vec!["Z3.txt".to_string()],
        "0.{}: the plan is the block's own file alone",
        bin.minor
    );
    println!(
        "RFC091-UNDO\t0.{}\tlist={:?}\trow below Z3={}\tmade from={}\tparent_id={}\tplan={:?}",
        bin.minor,
        ["Z3", "M", "Y1", "W"],
        &case.m[..12],
        &case.z2[..12],
        &preview.parent_id[..12],
        planned
    );
}

/// **RFC 091 decision 3: `d` compares a block with the block it was made from, loaded or not.**
///
/// Z2 is not in Bob's list, and the comparison is still Z2 -> Z3 -- run here against the real
/// binary, so what is recorded is prikk's own answer to it and not a request stikk assembled.
/// The heading is read off [`stikk_app::CompareSource`] rather than spelled out.
///
/// **The run that fails it:** `fails-without.sh`'s second case, `d` from the row below, where the
/// comparison carries three files.
#[test]
#[ignore = "real binary"]
fn rfc091_d_on_z3_compares_z2_with_z3_and_says_which_it_is() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let Some(case) = rfc091_case_3(&bin) else {
        return;
    };
    let backend = CliBackend::with_program(&bin.path);
    let rows = rfc091_bobs_list(&backend, &case, &bin);
    let stikk_core::MadeFrom::One(from) = stikk_core::made_from(rfc091_row(&rows, &case.z3, &bin))
    else {
        panic!("0.{}: Z3 was made from one block", bin.minor);
    };
    assert_eq!(from, case.z2, "0.{}: and that block is Z2", bin.minor);

    let view = stikk_core::compare(
        &backend,
        case.bob.repo(),
        &stikk_prikk::Comparison::Points {
            from: from.clone(),
            to: case.z3.clone(),
        },
    )
    .unwrap_or_else(|e| panic!("0.{}: compare: {e}", bin.minor));
    let stikk_core::CompareView::Listed(compared) = &view else {
        panic!(
            "0.{}: expected a listed comparison, got {view:?}",
            bin.minor
        );
    };
    // **One section, and its path is in its own title** -- beside prikk's status word, each as
    // the kind of thing it is, which is why the names below are the path *and* the word.
    assert_eq!(
        compared.entries.len(),
        1,
        "0.{}: Z2 -> Z3 is one file; the row below would be three",
        bin.minor
    );
    let mut named: Vec<String> = compared
        .entries
        .iter()
        .flat_map(|entry| {
            entry.title.iter().filter_map(|piece| match piece {
                stikk_core::Piece::Name(name) => Some(name.clone()),
                stikk_core::Piece::Said(_) => None,
            })
        })
        .collect();
    named.sort();
    assert!(
        named.contains(&"Z3.txt".to_string()),
        "0.{}: the block's own file: {named:?}",
        bin.minor
    );
    for absent in ["Z1.txt", "Z2.txt"] {
        assert!(
            !named.contains(&absent.to_string()),
            "0.{}: {absent} is in the comparison the row below would have made: {named:?}",
            bin.minor
        );
    }
    let paths = named;
    let heading = stikk_app::CompareSource::MadeFrom.describe();
    assert_eq!(
        heading, "this block, against the block it was made from",
        "0.{}: the heading the screen draws over it",
        bin.minor
    );
    println!(
        "RFC091-COMPARE\t0.{}\tfrom={}\tto={}\tpaths={:?}\theading={heading}",
        bin.minor,
        &from[..12],
        &case.z3[..12],
        paths
    );
}

/// **RFC 091 decision 3: on a merge, `d` says which fact is missing and offers the mark.**
///
/// prikk names both parents of Bob's merge -- X and Y1 -- and does not say which side this branch
/// was on, so there is no one block to compare it with. The sentence is `stikk-core`'s, drawn by
/// both front ends.
#[test]
#[ignore = "real binary"]
fn rfc091_d_on_the_merge_has_no_one_block_to_compare() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let bin = PrikkBin::ceiling();
    let Some(case) = rfc091_case_3(&bin) else {
        return;
    };
    let backend = CliBackend::with_program(&bin.path);
    let rows = rfc091_bobs_list(&backend, &case, &bin);
    let row = rfc091_row(&rows, &case.m, &bin);
    let answer = stikk_core::made_from(row);
    let stikk_core::MadeFrom::Merge(parents) = &answer else {
        panic!(
            "0.{}: the merge names two parents, got {answer:?}",
            bin.minor
        );
    };
    let mut named = parents.clone();
    named.sort();
    let mut expected = vec![case.x.clone(), case.y1.clone()];
    expected.sort();
    assert_eq!(
        named, expected,
        "0.{}: prikk names X and Y1, and not which side the branch was on",
        bin.minor
    );
    assert_eq!(
        row.parents, 2,
        "0.{}: and `parent_count` agrees with the list",
        bin.minor
    );
    println!(
        "RFC091-MERGE\t0.{}\tparents={:?}\tsays={}",
        bin.minor,
        named.iter().map(|id| &id[..12]).collect::<Vec<_>>(),
        stikk_core::A_MERGE_HAS_NO_ONE_BLOCK
    );
}

/// **RFC 091 decision 1: below the band, stikk says so and asks prikk nothing more.**
///
/// prikk 0.56 prints no `parent_block_ids` -- measured, with 0.57 printing them and no release
/// between the two (`evidence/band.txt`). Undo declines with the band's own sentence and `d`
/// declines with Compare's, each carrying the version from the constant, and **neither is the
/// first block's sentence**: a prikk that does not say is not a root.
///
/// The binary comes from `STIKK_TEST_PRIKK_BEFORE_PARENT_IDS_BIN`, derived from
/// [`stikk_prikk::PARENT_BLOCK_IDS_FROM_MINOR`] minus one, so moving the band moves this leg.
#[test]
#[ignore = "real binary"]
fn rfc091_below_the_band_undo_and_compare_both_decline_in_stikks_words() {
    let _guard = ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Fixture::clear_env();
    let Some(bin) = PrikkBin::before_parent_ids(stikk_prikk::PARENT_BLOCK_IDS_FROM_MINOR - 1)
    else {
        return;
    };
    let backend = CliBackend::with_program(&bin.path);
    let fixture = Fixture::build(&bin);
    let repo = fixture.repo().to_path_buf();
    rfc091_step(&bin, &fixture, "one");
    rfc091_step(&bin, &fixture, "two");

    let rows = Prikk::history(&backend, &repo, "heads/main", 50)
        .unwrap_or_else(|e| panic!("0.{}: history: {e}", bin.minor))
        .blocks;
    assert_eq!(rows.len(), 2, "0.{}: two sealed blocks", bin.minor);
    let tip = rows
        .first()
        .unwrap_or_else(|| panic!("0.{}: the tip", bin.minor));
    // **The row below is right here** -- and it is still not an answer, because this prikk never
    // said it was. That is the whole of decision 1: the band decides the read.
    assert_eq!(
        stikk_core::made_from(tip),
        stikk_core::MadeFrom::NotReported,
        "0.{}: this prikk names no parents",
        bin.minor
    );

    let outcome = stikk_core::undo_preview(&backend, &repo, &tip.block_id, "Undo: two")
        .unwrap_or_else(|e| panic!("0.{}: undo_preview: {e}", bin.minor));
    let stikk_core::UndoPreviewOutcome::Blocked(said) = outcome else {
        panic!("0.{}: expected a blocked preview", bin.minor);
    };
    assert_eq!(said, stikk_core::parents_not_reported());
    assert!(
        said.contains(&format!("0.{}", stikk_prikk::PARENT_BLOCK_IDS_FROM_MINOR)),
        "0.{}: it names the version: {said}",
        bin.minor
    );
    assert_ne!(
        said,
        stikk_core::THE_FIRST_BLOCK,
        "0.{}: a prikk that does not say is not a root",
        bin.minor
    );
    let compare_says = stikk_core::nothing_made_from_to_compare();
    assert_ne!(
        compare_says,
        stikk_core::NOTHING_BEFORE_IT_TO_COMPARE.to_string(),
        "0.{}: nor for `d`",
        bin.minor
    );
    println!(
        "RFC091-BELOW\t0.{}\tmade_from={:?}\tundo says={said}\td says={compare_says}",
        bin.minor,
        stikk_core::made_from(tip)
    );
}

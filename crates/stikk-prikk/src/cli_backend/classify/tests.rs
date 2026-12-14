//! Golden-message tests for the failure classifier (design TS-03; RFC 007; RFC 017).
//!
//! Every message below is either **captured live** against a real prikk binary (the provenance comment
//! names the exact command and version) or **read from prikk's source** at a named tag with a
//! `file:line` citation, never composed from prikk's documentation or prose (RFC 017 F2's own defect:
//! five arms matched strings nobody had ever captured, some of them never emitted at any version stikk
//! has supported). Where a test is source-read rather than live-provoked, its comment says so — the
//! review request for that increment reports which is which and why.
//!
//! Two tags are cited here. **0.33.0** is RFC 017's, when this file was written. **0.38.0** is
//! RFC 021's re-baseline, which added the second class word for the six reclassified preconditions,
//! the four-genuine-locks correspondence, and the symlink-authoring refusal — all re-read or
//! re-captured at that tag, and each marked accordingly rather than the file's provenance being
//! re-stamped wholesale.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use stikk_model::RequestCategory;

use super::*;

fn on_stderr(msg: &str) -> (&str, &str) {
    ("", msg)
}

#[test]
fn a_missing_ref_is_a_refusal_verbatim() {
    let (out, err) = on_stderr("error: ref \"heads/nope\" does not exist");
    let e = classify(out, err, RequestCategory::ReadHistory);
    assert_eq!(e.class(), "refusal");
    assert!(e.to_string().contains("does not exist"));
}

#[test]
fn a_foreign_directory_is_environment_via_the_no_such_file_arm_not_the_deleted_one() {
    // RFC 017 §2 row 1/2, F3: captured live — `prikk status` in an empty directory, prikk 0.33.0 —
    // `not a prikk repository` is confirmed absent from every prikk output (never emitted at any
    // version) and has been deleted. A foreign directory is still classified `environment`, but only
    // because the discovery failure surfaces as `i/o error: No such file or directory`, which the
    // `no such file` arm below catches — correct by accident until this increment named which arm
    // actually does it.
    let (out, err) = on_stderr("error: i/o error: No such file or directory (os error 2)");
    let e = classify(out, err, RequestCategory::ReadHistory);
    assert_eq!(e.class(), "environment");
    assert!(e.to_string().contains("No such file or directory"));
}

#[test]
fn not_a_prikk_repository_is_no_longer_matched_because_prikk_never_says_it() {
    // The deleted arm's own string, proven to degrade safely (RFC 017 decision 1's own test
    // requirement) — nothing has ever emitted this, so this test exists only to show the degradation
    // is safe, not to defend a real shape.
    let (out, err) = on_stderr("error: not a prikk repository (no .prikk directory found)");
    let e = classify(out, err, RequestCategory::ReadHistory);
    assert_eq!(e.class(), "refusal");
}

#[test]
fn a_permission_fault_is_environment() {
    // Captured live: `chmod 000 .prikk && prikk status`, prikk 0.33.0.
    let (out, err) = on_stderr("error: i/o error: Permission denied (os error 13)");
    let e = classify(out, err, RequestCategory::ReadHistory);
    assert_eq!(e.class(), "environment");
}

#[test]
fn unsupported_prikk_version_and_could_not_prikk_are_no_longer_matched() {
    // RFC 017 F2: both confirmed absent from prikk's own output — `"unsupported prikk version"` is
    // stikk's own version-gate wording (never prikk's), and no message anywhere pairs `"could not"`
    // with the literal word `"prikk"`. Proven safe to have deleted: an unrelated `"could not"` message
    // now degrades to a verbatim refusal rather than a guessed environment fault.
    let (out, err) = on_stderr("error: could not do the thing prikk asked for");
    let e = classify(out, err, RequestCategory::ReadHistory);
    assert_eq!(e.class(), "refusal");
}

#[test]
fn a_retired_repository_format_is_environment_with_the_real_migration_message() {
    // RFC 017 F2/§5: the old fixture asserted `run \`prikk migrate\` to upgrade` — prikk has no
    // `migrate` command and never has. This is captured **live**: a real repository was built with a
    // real prikk 0.19.0 binary (`prikk init` at the `0.19.0` tag — format 2 was current then; RFC 017
    // says it was retired "after 0.19.0"), then read with the real prikk 0.33.0 binary via `prikk
    // status`. prikk's real message says migration is **not supported**, the opposite of the deleted
    // fixture's claim.
    let (out, err) = on_stderr(
        "error: integrity error: this repository uses format 2, which prikk no longer supports \
         (this version requires format 6). format-2 support was removed after 0.19.0; migration from \
         format 2 is not supported.",
    );
    let e = classify(out, err, RequestCategory::ReadHistory);
    assert_eq!(e.class(), "environment");
    assert!(
        e.to_string()
            .contains("migration from format 2 is not supported")
    );
}

#[test]
fn the_invented_migrate_command_fixture_no_longer_matches_anything_it_used_to() {
    // The deleted arm's own invented string (RFC 017 F2's "worst of it"): proven to degrade safely
    // rather than silently keep asserting a migration path prikk does not offer.
    let (out, err) =
        on_stderr("error: retired repository format 2; run `prikk migrate` to upgrade");
    let e = classify(out, err, RequestCategory::ReadHistory);
    assert_eq!(e.class(), "refusal");
}

#[test]
fn a_cross_ref_commit_refusal_at_0_33_0_is_still_not_a_lock_conflict() {
    // RFC 017 F1's regression guard: prikk 0.33.0 reworded this message's class prefix from
    // `lock conflict:` to `precondition not met:` (our own upstream report, acted on within a day).
    // Captured live: `prikk commit --from-worktree --ref heads/other -m x` against a repository whose
    // active WAL owns `heads/main`, prikk 0.33.0. The match never depended on either class word.
    let (out, err) = on_stderr(
        "error: precondition not met: active WAL is owned by heads/main; requested ref heads/other",
    );
    let e = classify(out, err, RequestCategory::QueueMutation);
    assert_eq!(e.class(), "cross-ref");
    assert!(e.to_string().contains("active WAL is owned by"));
}

#[test]
fn seals_own_cross_ref_wording_also_classifies_cross_ref_rfc_016_f4() {
    // RFC 016 F4/§6: seal's cross-ref refusal is worded differently from commit's in **both** the
    // class prefix (seal carries none at 0.33.0, where commit's became `precondition not met:`) and
    // the trailing clause (`"requested seal ref is …"` vs commit's `"requested ref …"`). Captured live:
    // `prikk seal --allow-no-audit --ref heads/other` against a repository whose active WAL owns
    // `heads/main`, prikk 0.33.0 — no class prefix at all, confirmed byte-for-byte at 0.28.0 too. The
    // old two-clause match (`"active wal is owned by"` **and** `"requested ref"`) would never have
    // fired here, since seal's trailing text is "requested seal ref is", not "requested ref" — this is
    // the regression test for the widening in `is_cross_ref_conflict`.
    let (out, err) =
        on_stderr("error: active WAL is owned by heads/main; requested seal ref is heads/other");
    let e = classify(out, err, RequestCategory::Publication);
    assert_eq!(e.class(), "cross-ref");
    assert!(e.to_string().contains("requested seal ref is"));
}

#[test]
fn a_genuine_held_lock_is_still_a_lock_conflict() {
    // Captured live: an `active.lock` file pre-placed at the path prikk expects, then
    // `prikk commit --from-worktree --ref heads/main -m x`, prikk 0.33.0.
    let (out, err) = on_stderr(
        "error: lock conflict: active lock already exists: /tmp/repo/.prikk/active/default/active.lock",
    );
    let e = classify(out, err, RequestCategory::QueueMutation);
    assert_eq!(e.class(), "lock-conflict");
}

#[test]
fn a_lock_authority_mismatch_is_a_lock_conflict() {
    // Source-read, not live-provoked (`lock.rs`'s own literal): needs a second repository authority to
    // construct, which stikk has no UI path to build today. Quoted verbatim from
    // `prikk-store/src/lock.rs:52` at the `0.33.0` tag.
    let (out, err) =
        on_stderr("error: lock conflict: active lock belongs to a different repository authority");
    let e = classify(out, err, RequestCategory::QueueMutation);
    assert_eq!(e.class(), "lock-conflict");
}

#[test]
fn a_ref_cas_mismatch_is_a_lock_conflict() {
    // Source-read, not live-provoked (`refs.rs:450` at the `0.33.0` tag) — a real CAS race needs two
    // genuinely concurrent mutations, timing-dependent to construct reliably in a test harness.
    let (out, err) = on_stderr(
        "error: lock conflict: ref CAS mismatch for heads/main: expected \"abc\", got \"def\"",
    );
    let e = classify(out, err, RequestCategory::Publication);
    assert_eq!(e.class(), "lock-conflict");
}

#[test]
fn a_ref_moved_during_planning_is_a_lock_conflict() {
    // Source-read, not live-provoked (`rollback_draft.rs:165` at the `0.33.0` tag) — needs an in-flight
    // rollback draft, which stikk does not build yet.
    let (out, err) = on_stderr(
        "error: lock conflict: rollback-draft target ref changed during planning; retry rollback-draft",
    );
    let e = classify(out, err, RequestCategory::Recovery);
    assert_eq!(e.class(), "lock-conflict");
}

#[test]
fn another_writer_and_ref_state_precondition_are_no_longer_matched() {
    // RFC 017 F2: both confirmed absent — they appear only in `PrikkError`'s own doc comments,
    // describing the class, never as actual output text.
    for msg in [
        "error: lock conflict: another writer holds the lock",
        "error: lock conflict: ref-state precondition failed",
    ] {
        let (out, err) = on_stderr(msg);
        // Both still carry the `lock conflict:` class prefix, which is no longer sufficient alone —
        // proving the narrowing actually narrowed, not merely renamed the same broad match.
        let e = classify(out, err, RequestCategory::Publication);
        assert_eq!(
            e.class(),
            "refusal",
            "expected {msg:?} to degrade, got {e:?}"
        );
    }
}

// RFC 021 §3/§4 — **both class words are live inside the supported range.** prikk 0.35 reclassified
// all six of the precondition sites RFC 017 F4 found from `PrikkError::LockConflict` to
// `PrikkError::Precondition`, which renders `precondition not met:` instead of `lock conflict:`. The
// message text is byte-identical on both sides; only the class word moved. stikk supports 0.28 through
// 0.38, so a user on 0.34 sees the first wording and a user on 0.35+ sees the second — **the fixtures
// below therefore carry both, rather than the older being replaced by the newer.** Replacing would
// silently drop the half of the range that is still reachable.
//
// Which release: bisected live across real 0.33.0/0.34.0/0.35.0/0.36.0/0.37.0/0.38.0 binaries on
// 2026-09-12 using the full-queue commit path (the one site with a stikk UI path) — `lock conflict:`
// through 0.34.0, `precondition not met:` from 0.35.0 on. prikk's own
// `tests/rfc132_part2_precondition_prefix.rs` at the 0.38.0 tag documents the change as RFC 132 part 2
// and names all six sites.
//
// That this changes no stikk behaviour is the point RFC 017 F1/F4 built for: the classifier matches
// each message's own semantic clause, never the class prefix. Each test below asserts *both* wordings
// reach the same class, which is the claim that has to hold, not that either one parses.
const FULL_QUEUE_LOCK_WORDING: &str = "error: lock conflict: active WAL has 1 queued patches, at or above the configured limit (1); \
     run `prikk seal` before committing again";
const FULL_QUEUE_PRECONDITION_WORDING: &str = "error: precondition not met: active WAL has 1 queued patches, at or above the configured limit \
     (1); run `prikk seal` before committing again";

#[test]
fn the_full_queue_precondition_is_no_longer_a_lock_conflict_the_live_defect() {
    // RFC 017 F4, the acceptance-critical fix. Captured live twice: at prikk 0.33.0 (RFC 017) and
    // again at prikk 0.38.0 (RFC 021), both with `PRIKK_ACTIVE_PATCH_WARN=1
    // PRIKK_ACTIVE_PATCH_LIMIT=1 prikk commit --from-worktree --ref heads/main -m x` on a repository
    // already at the limit. This is the ordinary commit path, shipped since 0.4.0 — nothing is locked
    // and no other writer exists, and it must never render `FR-106`'s "another writer is active"
    // gloss again, under either class word.
    for msg in [FULL_QUEUE_LOCK_WORDING, FULL_QUEUE_PRECONDITION_WORDING] {
        let (out, err) = on_stderr(msg);
        let e = classify(out, err, RequestCategory::QueueMutation);
        assert_eq!(
            e.class(),
            "refusal",
            "expected {msg:?} to degrade, got {e:?}"
        );
    }
}

#[test]
fn the_active_rs_full_queue_wording_also_falls_through() {
    // `active.rs`'s own copy of the same check words its tail differently ("run doctor or seal" vs
    // "run `prikk seal`") — source-read at both the 0.33.0 and 0.38.0 tags, never live-provoked, since
    // it is reached by rollback-draft-append rather than commit and stikk builds neither. All four
    // wordings share "queued patches"/"configured limit", so none matches the narrowed lock-conflict
    // arm.
    for msg in [
        "error: lock conflict: active WAL has 64 queued patches, at or above the configured limit \
         (64); run doctor or seal before appending again",
        "error: precondition not met: active WAL has 64 queued patches, at or above the configured \
         limit (64); run doctor or seal before appending again",
    ] {
        let (out, err) = on_stderr(msg);
        let e = classify(out, err, RequestCategory::QueueMutation);
        assert_eq!(
            e.class(),
            "refusal",
            "expected {msg:?} to degrade, got {e:?}"
        );
    }
}

#[test]
fn the_other_four_captured_preconditions_are_refusals_under_either_class_word() {
    // RFC 017 F4's remaining four sites: `refs.rs`, `rollback_verify.rs`, `seal_from_accepted.rs`, and
    // `rollback_draft.rs` — source-read at the 0.33.0 tag and re-read at 0.38.0, where all four now
    // construct `PrikkError::Precondition`. **`rollback-draft`'s is additionally captured live at
    // 0.38.0** (`prikk rollback-draft --append-inverse --ref heads/main -m undo` over a non-empty
    // active WAL), which is the one of the four that has a CLI path at all; the other three have no
    // stikk UI path either (RFC 016 builds only the ordinary seal ceremony, not rollback-verify or
    // sync's accepted-claim seal). All must fall through to a verbatim refusal under both class
    // words, since none is a lock and none has a view to route into yet (RFC 017 §3's rule, applied
    // uniformly).
    //
    // *(This test was named "other five" and listed four sites — an off-by-one in RFC 017's own
    // bookkeeping, corrected here while re-reading the same sites at 0.38. Two full-queue sites plus
    // these four are the six prikk's RFC 132 part 2 reclassified.)*
    for tail in [
        "repository mutation is blocked by incomplete ref publication; run verify/doctor and use \
         signer-backed seal retry",
        "rollback-draft-verify requires an active WAL containing only the rollback draft",
        "sealing from an accepted claim requires an empty active WAL -- seal or discard local work \
         first",
        "rollback-draft requires an empty active WAL",
    ] {
        for prefix in ["error: lock conflict: ", "error: precondition not met: "] {
            let msg = format!("{prefix}{tail}");
            let (out, err) = on_stderr(&msg);
            let e = classify(out, err, RequestCategory::QueueMutation);
            assert_eq!(
                e.class(),
                "refusal",
                "expected {msg:?} to degrade, got {e:?}"
            );
        }
    }
}

#[test]
fn the_symlink_authoring_refusal_degrades_verbatim() {
    // RFC 021 §6, carried against RFC 014 rather than acted on. Captured live at prikk 0.38.0:
    // `ln -sf real.txt link.txt` in the worktree, then `prikk commit --from-worktree --ref
    // heads/main -m x`. Two facts worth pinning together: `worktree-status` reports the symlink as an
    // ordinary `untracked` path with `unsupported paths: 0` — it does **not** mark the path commit
    // will then refuse over — and the commit refusal is an `integrity error:` by class word while
    // being a precondition in substance.
    //
    // stikk must not read the `integrity error:` prefix as `IntegrityFinding`: RFC 017 §3 removed that
    // arm precisely because it had no captured evidence and no view to route into, and routing this
    // into a verify report would be a confident wrong picture. Degrading to prikk's own words is the
    // honest answer, and this test is what keeps it that way.
    let (out, err) = on_stderr(
        "error: integrity error: worktree authoring: unsupported symlink authoring: link.txt: \
         worktree symlink authoring is out of scope",
    );
    let e = classify(out, err, RequestCategory::QueueMutation);
    assert_eq!(e.class(), "refusal");
    assert!(
        e.to_string()
            .contains("worktree symlink authoring is out of scope")
    );
}

#[test]
fn the_four_genuine_locks_prikk_still_constructs_at_0_38_all_classify_lock_conflict() {
    // RFC 021's convergence finding. RFC 017 F4 narrowed `is_lock_conflict` by hand, from 0.33's
    // taxonomy, to the four clauses that name an actual lock — while prikk still carried ten
    // `lock conflict:` sites. prikk 0.35 then reclassified the other six upstream, and at the 0.38.0
    // tag `PrikkError::LockConflict` has **exactly four** construction sites left: `lock.rs` ×2
    // (`{kind} lock already exists: {path}`, `active lock belongs to a different repository
    // authority`), `refs.rs` (`ref CAS mismatch for …`), and `rollback_draft.rs` (`rollback-draft
    // target ref changed during planning; retry rollback-draft`).
    //
    // **Those are the same four this arm matches** — stikk's hand-narrowing and prikk's own taxonomy
    // arrived at the same set from opposite directions. This test pins that correspondence so a future
    // reclassification shows up here rather than as a silently mis-glossed refusal.
    for msg in [
        "error: lock conflict: active lock already exists: /tmp/repo/.prikk/active/default/active.lock",
        "error: lock conflict: active lock belongs to a different repository authority",
        "error: lock conflict: ref CAS mismatch for heads/main: expected \"abc\", got \"def\"",
        "error: lock conflict: rollback-draft target ref changed during planning; retry rollback-draft",
    ] {
        let (out, err) = on_stderr(msg);
        let e = classify(out, err, RequestCategory::Publication);
        assert_eq!(
            e.class(),
            "lock-conflict",
            "expected {msg:?} to stay a lock conflict, got {e:?}"
        );
    }
}

#[test]
fn seals_empty_queue_refusal_degrades_to_a_verbatim_refusal() {
    // RFC 016 §2/§6: captured live — `prikk seal --allow-no-audit` with nothing queued, byte-identical
    // at both prikk 0.28.0 and 0.33.0. Not among RFC 017 F4's six preconditions (a distinct refusal,
    // never carrying prikk's `lock conflict:`/`precondition not met:` class word at either version) —
    // stikk prevents this client-side from the queue count it already knows (RFC 016 decision 4), and
    // the classifier's job is only to make the rare race that survives prevention land honestly.
    let (out, err) = on_stderr("error: active WAL has no patch records to seal");
    let e = classify(out, err, RequestCategory::Publication);
    assert_eq!(e.class(), "refusal");
    assert!(e.to_string().contains("no patch records to seal"));
}

#[test]
fn a_missing_signing_key_is_not_ready_for_either_role() {
    // Captured live: `prikk commit` / `prikk seal --allow-no-audit` with no `PRIKK_*_KEY_ID` set,
    // prikk 0.33.0. Both roles produce the identical shape.
    for msg in [
        "error: author signing is required: set PRIKK_AUTHOR_KEY_ID (no signing key configured)",
        "error: maintainer signing is required: set PRIKK_MAINTAINER_KEY_ID (no signing key \
         configured)",
    ] {
        let (out, err) = on_stderr(msg);
        let e = classify(out, err, RequestCategory::Trust);
        assert_eq!(
            e.class(),
            "not-ready",
            "expected {msg:?} to be not-ready, got {e:?}"
        );
    }
}

#[test]
fn not_ready_and_key_not_adopted_are_no_longer_matched() {
    // RFC 017 F2: neither string appears anywhere in prikk's source. The redundant `"maintainer"` +
    // `"required"` clause is also gone — the real message already satisfies `"no signing key"`, so it
    // added nothing.
    let (out, err) = on_stderr("error: some other maintainer condition is required and not met");
    let e = classify(out, err, RequestCategory::Trust);
    assert_eq!(e.class(), "refusal");
}

#[test]
fn a_trust_refusal_is_not_ready_for_both_captured_wordings() {
    // RFC 017 F5/§6, captured live: `prikk seal --allow-no-audit` with a different (untrusted)
    // `PRIKK_MAINTAINER_KEY_ID`/`_SEED` pair than the one `prikk setup` adopted, prikk 0.33.0 — both
    // variants reached by using a different key id, and by reusing the trusted id with a different seed.
    for msg in [
        "error: invalid signature: maintainer signer key id different-maintainer is not trusted by \
         policy",
        "error: invalid signature: maintainer signer public key does not match trusted key maintainer",
    ] {
        let (out, err) = on_stderr(msg);
        let e = classify(out, err, RequestCategory::Publication);
        assert_eq!(
            e.class(),
            "not-ready",
            "expected {msg:?} to be not-ready, got {e:?}"
        );
    }
}

#[test]
fn an_integrity_finding_no_longer_exists_every_string_degrades_in_every_category() {
    // RFC 017 F2/§3: none of `"finding"`, `"verify"`, `"doctor"` was ever founded on real `verify`
    // output — a real `prikk verify`/`prikk doctor` run against a clean repository (prikk 0.33.0)
    // produces only success text (exit 0), never reaching the classifier at all, and corrupting a real
    // repository object to force a genuine finding was judged disproportionate to this increment's
    // scope (RFC 017 §3: narrow to what can be captured, and this could not be, cheaply). The arm is
    // removed entirely rather than kept on a guess — `FR-100`'s Verify view does not exist yet, and an
    // arm routing into a view that is not built is worse than none.
    let msg = "error: verify finding: block 76cee1dc has an unverifiable author signature";
    for category in [RequestCategory::Integrity, RequestCategory::ReadHistory] {
        let (out, err) = on_stderr(msg);
        let e = classify(out, err, category);
        assert_eq!(
            e.class(),
            "refusal",
            "expected {category:?} to degrade, got {e:?}"
        );
    }
}

#[test]
fn a_schema_skew_message_stays_a_refusal_not_an_integrity_finding() {
    // RFC 012 F-e / RFC 017 F0: `integrity error:` is now known to be the prefix of *both* schema skew
    // and retired formats, neither of which is a verify finding — sharpening the caution this test
    // already enforced. The gloss/next-step for this shape belong in `present()` (message-shape
    // recognition on an already-correct `Refusal`), never here. Message captured live from a real
    // prikk 0.30.0 reading a repository a real prikk 0.31.0 had written (RFC 012).
    let msg = "error: integrity error: format-2 patch does not accept envelope schema 3 \
               (accepted: [1, 2])";
    let as_read = classify("", msg, RequestCategory::ReadHistory);
    assert_eq!(as_read.class(), "refusal");
    let as_integrity = classify("", msg, RequestCategory::Integrity);
    assert_eq!(as_integrity.class(), "refusal");
}

#[test]
fn an_unrecognized_message_degrades_to_a_verbatim_refusal() {
    // RR-5 / NFR-I03: never a fabricated specific class, never a dropped message.
    let (out, err) = on_stderr("error: something entirely new prikk started saying");
    let e = classify(out, err, RequestCategory::ReadHistory);
    assert_eq!(e.class(), "refusal");
    assert!(e.to_string().contains("something entirely new"));
}

#[test]
fn stdout_is_used_when_stderr_is_empty() {
    let e = classify(
        "error: ref \"tags/gone\" does not exist\n",
        "",
        RequestCategory::ReadHistory,
    );
    assert_eq!(e.class(), "refusal");
    assert!(e.to_string().contains("tags/gone"));
}

#[test]
fn a_directory_with_no_repository_is_environment_at_prikk_0_45_and_above() {
    // RFC 034 F3, captured live: `prikk status` in an empty directory at prikk 0.45.0 and 0.46.0.
    // Through 0.44 the same state surfaced as `i/o error: No such file or directory` and matched the
    // `no such file` arm; from 0.45 prikk states it as a precondition, and the class must not change
    // with prikk's wording. Matched on `no prikk repository at`, never on the class prefix.
    let (out, err) =
        on_stderr("error: precondition not met: no prikk repository at /tmp/empty-dir");
    let e = classify(out, err, RequestCategory::ReadHistory);
    assert_eq!(e.class(), "environment");
    assert!(e.to_string().contains("no prikk repository at"));
}

#[test]
fn a_repository_newer_than_the_binary_is_environment_and_no_number_is_read() {
    // RFC 034 F3/F4, captured live: a repository created by prikk 0.46.0 (format 7 from birth), read by
    // prikk 0.44.0. **prikk names `0`, not 7** — stikk letter 015 reports that, and nothing here parses
    // or asserts the number: the clause alone carries the class.
    let (out, err) = on_stderr("error: unsupported format version: 0");
    let e = classify(out, err, RequestCategory::ReadHistory);
    assert_eq!(e.class(), "environment");
    assert!(e.to_string().contains("unsupported format version"));

    // A different number is the same state, and classifies the same way.
    let (out, err) = on_stderr("error: unsupported format version: 9");
    assert_eq!(
        classify(out, err, RequestCategory::ReadHistory).class(),
        "environment"
    );
}

/// **stikk's own words in a classified message, with prikk's own words cut away.**
///
/// Every claim stikk makes about this state is in the part before `prikk said:`; after it is
/// prikk's sentence, which stikk does not write and must not be asserted against. Splitting here
/// is what lets the next two tests say *this word appears nowhere stikk speaks* without the
/// assertion depending on prikk's wording.
fn stikks_own_words(said: &str) -> &str {
    said.split("prikk said:").next().unwrap_or(said)
}

/// **RFC 077 §5 (finding F-B): the state says what prikk's refusal establishes, and no more.**
///
/// prikk's whole message for this is `unsupported format version: 9` -- measured at 0.60.0 against
/// a repository prikk 0.62.0 made, in
/// `.git-exclude/reports/077-prikk-0-62-rebaseline/evidence/refusals.txt`, for `log`, `status`,
/// `verify` and `trust maintainer list` alike. A reader shown that alone cannot tell whether
/// anything is wrong with their repository or their prikk simply does not read it, and **from
/// prikk 0.61 every new repository is format 9**, so this is what a user with an older
/// `STIKK_PRIKK_BIN` meets at their first read.
///
/// **No claim about the repository, either way** (the Handoff A review): prikk refused at open,
/// before reading anything, so nothing has checked it -- and a newer prikk is the *usual* cause of
/// an unread format marker, not the only one prikk's words rule in.
///
/// **The run that fails it** is the arm as it was at the first push: its sentence ended *"the
/// repository itself is sound and needs no repair"*, which fails the third assertion below, and
/// stated the newer prikk as fact, which fails the second.
#[test]
fn a_repository_newer_than_the_binary_says_the_prikk_does_not_read_it_and_keeps_prikks_words() {
    let (out, err) = on_stderr("error: unsupported format version: 9");
    let e = classify(out, err, RequestCategory::ReadHistory);
    assert_eq!(e.class(), "environment", "stikk's own to fix, not prikk's");
    let said = e.to_string();
    let stikks = stikks_own_words(&said);
    // **stikk's sentence**: what prikk's refusal establishes, and the way out.
    assert!(
        stikks.contains("does not read this repository's format"),
        "what prikk's refusal establishes: {said}"
    );
    assert!(
        stikks.contains("usually means a newer prikk made it"),
        "the usual cause, as a likelihood and not a fact: {said}"
    );
    assert!(said.contains("STIKK_PRIKK_BIN"), "and the way out: {said}");
    // **No claim about the repository's condition, either way.** Nothing has checked it.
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
            "{claim} must not appear where stikk speaks: {said}"
        );
    }
    // **And prikk's own words are kept, whole and attributed** (`ER-02`).
    assert!(
        said.contains("prikk said: error: unsupported format version: 9"),
        "prikk's message, verbatim: {said}"
    );
}

/// The same for every number prikk names, and for the other commands measured at 0.60 -- including
/// **the same silence about the repository's condition**, whichever message prikk sent.
#[test]
fn every_too_old_refusal_says_the_same_thing() {
    for message in [
        "error: unsupported format version: 0",
        "error: unsupported format version: 9",
        "unsupported format version: 9",
    ] {
        let (out, err) = on_stderr(message);
        let said = classify(out, err, RequestCategory::ReadHistory).to_string();
        let stikks = stikks_own_words(&said);
        assert!(
            stikks.contains("does not read this repository's format")
                && stikks.contains("usually means a newer prikk made it"),
            "{message}: {said}"
        );
        for claim in [
            "sound",
            "needs no repair",
            "damaged",
            "corrupt",
            "broken",
            "repair",
        ] {
            assert!(!stikks.contains(claim), "{message}: {claim}: {said}");
        }
        assert!(said.contains(message), "{message}: kept whole: {said}");
    }
}

#[test]
fn the_retired_format_refusal_is_still_its_own_state() {
    // The clause added above must not swallow the older one: a **retired** format (too old for every
    // prikk) and a format **this binary is too old for** are different answers to give, and prikk words
    // them differently. This is the format-2 capture, asserted to still classify environment through the
    // `uses format` + `no longer supports` pair rather than the new clause.
    let (out, err) = on_stderr(
        "error: integrity error: this repository uses format 2, which prikk no longer supports \
         (this version requires format 6). format-2 support was removed after 0.19.0; migration from \
         format 2 is not supported.",
    );
    let e = classify(out, err, RequestCategory::ReadHistory);
    assert_eq!(e.class(), "environment");
    assert!(!e.to_string().contains("unsupported format version"));
}

// ---------------------------------------------------------------------------------------------
// **RFC 074 decision 6: waiting.** prikk 0.59 makes a writer wait up to five seconds for a lock
// whose holder appears to be running. Two things reach stikk from that, and neither may change
// what stikk says.
// ---------------------------------------------------------------------------------------------

/// **The refusal at the bound is today's lock refusal, suffix and all.**
///
/// Read from prikk's source at the 0.59.0 tag: `lock.rs:348-353` builds the sentence, and
/// `lock.rs:719-724` appends ` (waited {N} s: {why})` when the writer waited. The clause stikk
/// matches -- `lock already exists` -- sits before the suffix and is untouched, so the suffix must
/// not move the message out of `lock-conflict`.
#[test]
fn the_bound_refusal_with_its_waited_suffix_is_still_a_lock_conflict() {
    let without = "error: lock conflict: active lock already exists: /tmp/repo/.prikk/active/default/active.lock -- run `prikk unlock` to list held locks, or `prikk unlock --lock <path>` to clear one once the process that held it is confirmed gone";
    let with_suffix = format!("{without} (waited 5 s: pid 4812 still appears to be running)");

    for msg in [without, with_suffix.as_str()] {
        let (out, err) = on_stderr(msg);
        let e = classify(out, err, RequestCategory::Publication);
        assert_eq!(
            e.class(),
            "lock-conflict",
            "0.59's wait suffix must not reclassify this: {msg:?} -> {e:?}"
        );
    }
}

/// **The `waiting …` line is not a refusal of its own.**
///
/// prikk prints it on **stderr** after one second, from `lock.rs:698-704`, while the command is
/// still running; the command may then succeed. If stikk ever did classify a successful command's
/// stderr, this line must not read as a lock conflict, a refusal naming a way out, or a trust
/// problem -- it is a progress note about a wait that may yet end well.
///
/// (Whether stikk classifies it at all is the stronger answer, and the suite's own leg measures
/// that against the real binary: `run` returns `Ok(stdout)` before stderr is read at all.)
#[test]
fn the_waiting_line_matches_no_classifier_pattern() {
    let waiting = "waiting for the active lock held by pid 4812 (it appears to be running); giving up after 5 s (PRIKK_LOCK_WAIT_SECONDS sets this)";
    let (out, err) = on_stderr(waiting);
    let e = classify(out, err, RequestCategory::Publication);
    assert_ne!(
        e.class(),
        "lock-conflict",
        "a wait in progress is not a lock conflict: {e:?}"
    );
    assert_ne!(e.class(), "not-ready", "nor a readiness problem: {e:?}");
}

/// **The lock sentence prikk 0.63 gives a holder that appears to be running** (RFC 078 §5.7).
///
/// **Quoted from 0.63.0's release notes, not measured.** A holder that *appears to be running* is a
/// live process holding the lock for the whole of the wait; provoking it means a second process
/// racing this one, and the suite's own leg provokes the reachable half instead — a lock whose
/// holder is gone (`a_genuinely_held_lock_classifies_lock_conflict_at_both_ends`). The head of the
/// sentence is that leg's measured shape (`"{kind} lock already exists: {path}"`); the clause after
/// `--` is the notes' *After* text, verbatim:
///
/// > its holder, pid 1234, appears to be running: wait for that process to finish, then run the
/// > command again (waited 5 s: pid 1234 still appears to be running)
///
/// The notes say the `refusal-v1` id (`lock-conflict`), the exit code and `details` are unchanged,
/// and that only this tail was reworded — 0.62.0 named `prikk unlock` here, which refuses such a
/// holder. **So the one thing that matters to stikk is that the reword did not move the clause the
/// classifier matches**, which is the head: `is_lock_conflict` reads `lock already exists`, never
/// the class prefix and never the tail.
///
/// **The run that fails it:** the same sentence with the head reworded too — asserted below, so
/// this test fails if a future prikk moves the clause rather than the way out.
#[test]
fn rfc078_the_lock_sentence_for_a_running_holder_is_a_lock_conflict() {
    let quoted = "lock conflict: active lock already exists: \
                  /repo/.prikk/active/default/active.lock -- its holder, pid 1234, appears to be \
                  running: wait for that process to finish, then run the command again (waited 5 \
                  s: pid 1234 still appears to be running)";
    let (out, err) = on_stderr(quoted);
    let e = classify(out, err, RequestCategory::Publication);
    assert_eq!(e.class(), "lock-conflict", "{e:?}");
    // **prikk's words, whole** — the wait, the pid and both clauses, with nothing of stikk's
    // added. (`Display` puts stikk's class word in front of them; the message itself is prikk's.)
    let StikkError::LockConflict { message } = &e else {
        panic!("a lock conflict: {e:?}")
    };
    assert_eq!(message, quoted, "the message is prikk's, verbatim");

    // **The run that fails it:** the same tail under a head that no longer carries the clause.
    let moved = "lock conflict: the active lock is held: /repo/.prikk/active/default/active.lock \
                 -- its holder, pid 1234, appears to be running: wait for that process to finish, \
                 then run the command again";
    let (out, err) = on_stderr(moved);
    let e = classify(out, err, RequestCategory::Publication);
    assert_eq!(
        e.class(),
        "refusal",
        "with the clause gone this is a bare refusal, which is what the arm's provenance note is \
         for: {e:?}"
    );
}

// ============================================================ RFC 083 decision 5

#[test]
fn a_symbolic_link_prikk_is_environment_at_0_65() {
    // **RFC 083 decision 5 / F3**, prikk 0.65's own words, from the RFC's measurement on the
    // binary. A fact about **where the repository is**, like *no prikk repository at*, so the
    // class is environment and not a refusal of the operation that happened to ask.
    let (out, err) = on_stderr(
        "error: precondition not met: .prikk is a symbolic link (to ../repo/.prikk); prikk does \
         not follow one for its repository directory: use the directory itself (run prikk where \
         it is, or move it here)",
    );
    let e = classify(out, err, RequestCategory::ReadHistory);
    assert_eq!(e.class(), "environment");
    // prikk's words, whole: the clause decides the class and changes no text.
    assert!(e.to_string().contains("use the directory itself"));
}

#[test]
fn prikk_0_64s_words_for_the_same_link_are_still_a_refusal() {
    // **The band this decision does not cross.** At 0.64 prikk said only *i/o error: Not a
    // directory (os error 20)*, which names nothing about a repository and matches no clause.
    // stikk invents no class from it: the default stands, and 0.65's clause is what gives the
    // same fact its right class. Asserted so that a future widening of `is_environment` -- to
    // *not a directory*, say, which any i/o error could carry -- is a deliberate change with a
    // test to argue with, not a quiet one.
    let (out, err) = on_stderr("error: i/o error: Not a directory (os error 20)");
    let e = classify(out, err, RequestCategory::ReadHistory);
    assert_eq!(e.class(), "refusal");
}

// ============================================================ RFC 084 decision 8

/// **A `.prikk` that is a regular file is where the repository is, not what the command did**
/// (RFC 084 decision 8).
///
/// prikk 0.66 began saying so in words -- *"`.prikk` is not a directory (it is a regular file); …
/// move the file out of the way"* -- where 0.65 and before answered the same state with
/// *"i/o error: Not a directory (os error 20)"*, which matched no clause and fell to the default,
/// a refusal. It is the same fact as a symbolic-link `.prikk`, and takes the same class.
///
/// **The run that fails it:** the 0.65 wording below, which this classifier still reads as a
/// refusal -- and which is why the clause is on prikk's new words and not on the old ones.
#[test]
fn rfc084_a_prikk_that_is_a_regular_file_is_an_environment_fault() {
    for kind in [
        "a regular file",
        "a socket",
        "a named pipe",
        "a block device",
    ] {
        let said = format!(
            "error: precondition not met: .prikk is not a directory (it is {kind}); prikk keeps a \
             repository in a directory named .prikk: move the file out of the way to use prikk here"
        );
        let err = classify("", &said, RequestCategory::ReadHistory);
        assert_eq!(
            err.class(),
            "environment",
            "{kind}: where the repository is, not what the read asked"
        );
        // **prikk's words whole**, the kind included: the class is decided, nothing is rewritten.
        assert!(
            err.to_string().contains(kind),
            "{kind}: prikk names what it found, and stikk keeps it: {err}"
        );
    }
}

/// **prikk's older answer to the same state is still a refusal**, which is what this clause does
/// not reach backwards for (RFC 084 decision 8).
///
/// `i/o error: Not a directory (os error 20)` says nothing about `.prikk`, and a clause matching it
/// would catch an i/o error about any path in any command. The states a pre-0.66 prikk answers this
/// way stay what they were.
#[test]
fn rfc084_the_older_not_a_directory_wording_is_untouched() {
    let err = classify(
        "",
        "error: i/o error: Not a directory (os error 20)",
        RequestCategory::ReadHistory,
    );
    assert_eq!(
        err.class(),
        "refusal",
        "unchanged by this handoff, and named in the request: {err}"
    );
}

//! The JSON readers for prikk's three machine-readable reports (RFC 026 §6).
//!
//! prikk 0.39 gave `log`, `branch` and `tag` a `--format json` — `log-report-v1`, `branch-list-v1`,
//! `tag-list-v1`. **These three were the entire remainder of stikk's prose parsing**, and each has
//! already cost a re-baseline: `log`'s shape moved at 0.30, 0.32 and 0.35; `branch list --all` quietly
//! included tag refs until 0.39 quietly stopped.
//!
//! # Both paths stay
//!
//! **JSON at ≥ 0.39, prose below.** The floor is 0.28 and the prose parsers are the only thing that
//! works there, so they are not deleted and their fixtures are not retired — a parser that is still
//! reachable is a parser that is still tested. The version gate lives in `cli_backend.rs`, beside the
//! call that chooses the flag, rather than here.
//!
//! # Names and ids are validated here, exactly as the prose readers validate them
//!
//! `parse.rs`'s module doc says **every ref name crossing this boundary goes through
//! [`RefName::parse`], and every id through [`ObjectId::parse`]** (`INV-9`/`UD-02`; RFC 012 F-d,
//! RFC 009 F2). When these readers first landed they did neither, which made that sentence false for
//! the seam as a whole at prikk ≥ 0.39 — that is, on the path carrying all the traffic. A shape prikk
//! would never emit means stikk misread prikk, so it refuses rather than travelling onward as an
//! unvalidated string.
//!
//! **This is not about crashing.** Nothing downstream panics on a short id — `ObjectId::abbreviated`
//! and the History view both slice defensively, and `inert()` neutralizes a control-bearing name at the
//! cell (`C-T2a`). It is the defence-in-depth boundary this project chose twice, applied at the only
//! place it can be: where prikk's bytes become stikk's values.
//!
//! Struct fields stay `String` above this boundary, as they do for the prose readers — the guarantee
//! lives at the parse boundary, not in every downstream type (`parse.rs`'s `required_ref_field`
//! records the measurement behind that call).
//!
//! # The schema version is checked, and checked loudly
//!
//! Every report names its own schema. stikk verifies that name before reading a field: a
//! `log-report-v2` is not something to parse optimistically and hope the fields it wanted survived —
//! that is the RFC 012 F-e failure shape, applied to JSON. An unknown schema is an environment error
//! naming both what was found and what stikk knows, the same way the version gate does.

use stikk_model::{CurrentBranch, ObjectId, RefName, StikkError};

use crate::json::{self, Json};
use crate::{
    ActiveSessions, Authoring, BinaryBlob, BlockRow, BundleConflict, BundleEffect,
    BundlePreviewRead, ClosedBranchSetAside, Comparison, Connectivity, DeclarationResolution, Diff,
    DiffEntry, DiffFile, DiffSide, DiffTarget, EffectKind, ExtractReport, FailedCondition,
    FileContent, FileMeta, History, ImportRefusal, NotReplayedNote, NotReplayedObject,
    OperationContent, Orientation, ParentsNamed, PatchMessage, PatchOperation,
    PublicationTrustIssue, Queue, QueueTarget, QueueThreshold, QueuedElsewhere, QueuedMessage,
    QueuedOnSide, QueuedOperation, QueuedPatch, QueuedPath, ReachedBy, ReceivedUnadopted, RefEntry,
    RefPublicationIssue, RenameDeclaration, SealOutcome, SealVerdict, ShownPatch, StageStatus,
    StaleTemp, StateFile, StateFiles, TempFiles, ThresholdStatus, TrustAdded, TrustedKey,
    UnjudgeableReason, UnjudgeableTemp, UnpublishedBranch, UnsupportedPath, Verdict, Verification,
    VerifyStage, WarningCounts, WorktreeEntry, WorktreeStatus,
};

type Result<T> = std::result::Result<T, StikkError>;

/// The schema names stikk knows how to read. Checked rather than assumed (see the module doc).
const LOG_SCHEMA: &str = "log-report-v1";
const BRANCH_SCHEMA: &str = "branch-list-v1";
const TAG_SCHEMA: &str = "tag-list-v1";
const STATUS_SCHEMA: &str = "status-report-v1";
const SHOW_SCHEMA: &str = "show-report-v1";
const TREE_SCHEMA: &str = "tree-listing-v1";
const DIFF_SCHEMA: &str = "diff-report-v1";
const VERIFY_SCHEMA: &str = "verify-report-v1";
/// `merge-plan --format json`'s document (prikk ≥ 0.60, RFC 076 decision 4).
const MERGE_PLAN_SCHEMA: &str = "merge-plan-v1";
/// `bundle verify --format json`'s document (prikk ≥ 0.60, RFC 076 decision 5).
const BUNDLE_VERIFY_SCHEMA: &str = "bundle-verify-v1";
const BUNDLE_PREVIEW_SCHEMA: &str = "bundle-preview-v1";
const PATH_CONTENT_SCHEMA: &str = "path-content-v1";
const EXTRACT_REPORT_SCHEMA: &str = "extract-report-v1";
const TRUST_LIST_SCHEMA: &str = "trust-list-v1";
const TRUST_ADD_SCHEMA: &str = "trust-add-v1";
/// prikk's own refusal document, which `extract --format json` prints on **stdout** at
/// exit 1 (RFC 053 F1). Recognized by this and nothing else — never by its prose.
pub(super) const REFUSAL_SCHEMA: &str = "refusal-v1";

/// The first prikk minor whose queued patches carry `message` (prikk 0.42; RFC 028 as revised).
const QUEUED_MESSAGE_FROM_MINOR: u32 = 42;

/// A required ref-name field, validated at this boundary (`INV-9`; RFC 012 F-d).
///
/// The error names the field **and** the value, the way the prose readers' do: a caller debugging this
/// needs to see the shape prikk sent, and an environment error is the right class because a shape prikk
/// would never emit means stikk misread prikk, not that the user did anything.
fn ref_name_field<'a>(value: &'a Json, key: &str) -> Result<&'a str> {
    let name = value.str_field(key)?;
    RefName::parse(name).map_err(|_| {
        StikkError::environment_msg(format!(
            "prikk's JSON report has an unrecognized ref name in `{key}`: {name:?}"
        ))
    })?;
    Ok(name)
}

/// A required object-id field, validated at this boundary (RFC 009 F2).
fn object_id_field<'a>(value: &'a Json, key: &str) -> Result<&'a str> {
    let id = value.str_field(key)?;
    ObjectId::parse(id).map_err(|_| {
        StikkError::environment_msg(format!(
            "prikk's JSON report has an unrecognized object id in `{key}`: {id:?}"
        ))
    })?;
    Ok(id)
}

/// An optional object-id field: absent or `null` read as `None`, and anything present is validated.
fn opt_object_id_field<'a>(value: &'a Json, key: &str) -> Result<Option<&'a str>> {
    let Some(id) = value.opt_str_field(key)? else {
        return Ok(None);
    };
    ObjectId::parse(id).map_err(|_| {
        StikkError::environment_msg(format!(
            "prikk's JSON report has an unrecognized object id in `{key}`: {id:?}"
        ))
    })?;
    Ok(Some(id))
}

/// Parse `text`, then confirm it announces `want` — **after asking whether it is a refusal**.
///
/// **The refusal comes first** (RFC 074 decision 5). prikk answers some commands' refusals as a
/// `refusal-v1` document on stdout, and `extract` and `trust` already catch that at their own call
/// sites. `verify` and `worktree-status` print nothing on stdout at a refusal today; prikk's RFC 174
/// would print one there, and until this change every reader would have called it *"an unknown
/// schema version — upgrade stikk"* and thrown prikk's `message` away. Asking here, in the one
/// function every reader goes through, means prikk's words reach the reader whichever command
/// printed them, on the day that ships and with no further change.
///
/// **The order is the one rule.** A document that is not a `refusal-v1` keeps today's behaviour
/// exactly: an unknown schema is still an environment error, and text that is not JSON still fails
/// where it always did — [`refusal_message`] answers `None` for both, and never consumes the text.
///
/// The id is not carried onto the error: [`StikkError::Refusal`] holds a message, and the one
/// caller that routes by a refusal id reads it with [`refusal_id_and_message`] before any reader is
/// reached (`cli_backend.rs`, trust).
fn report(text: &str, want: &str) -> Result<Json> {
    if let Some(message) = refusal_message(text)? {
        return Err(StikkError::Refusal { message });
    }
    let value = json::parse(text)?;
    let found = value.str_field("schema_version")?;
    if found != want {
        return Err(StikkError::environment_msg(format!(
            "prikk reported schema `{found}` where stikk reads `{want}`. stikk does not guess at an \
             unknown schema version — upgrade stikk, or run a prikk whose report it knows."
        )));
    }
    Ok(value)
}

/// `prikk log --format json` (`log-report-v1`), prikk ≥ 0.39.
///
/// **The minor is for `parent_block_ids` alone** (RFC 091 decision 1): the band decides whether the
/// key is required, and the caller holds the version. See [`parent_block_ids`].
///
/// # Errors
/// [`StikkError::Environment`] if the text is not JSON, announces another schema, is missing a
/// field this shape requires, or names parents the block's own `parent_count` disagrees with.
pub(super) fn history(text: &str, prikk_minor: u32) -> Result<History> {
    let value = report(text, LOG_SCHEMA)?;
    let reff = ref_name_field(&value, "ref")?.to_string();
    let mut blocks = Vec::new();
    for block in value.array_field("blocks")? {
        blocks.push(BlockRow {
            block_id: object_id_field(block, "block_id")?.to_string(),
            ref_state_id: object_id_field(block, "ref_state_id")?.to_string(),
            update_seq: block.u64_field("update_seq")?,
            kind: block.str_field("kind")?.to_string(),
            rollback_block: block.bool_field("rollback_block")?,
            parents: block.u64_field("parent_count")?,
            parent_block_ids: parent_block_ids(
                block,
                prikk_minor,
                block.u64_field("parent_count")?,
            )?,
            patches: block.u64_field("patch_count")?,
            rollback_patches: block.u64_field("rollback_patch_count")?,
            required_attestations: block.u64_field("required_attestation_count")?,
            messages: patch_messages(block)?,
            previous_ref_state: opt_object_id_field(block, "previous_ref_state_id")?
                .map(str::to_string),
        });
    }
    Ok(History { reff, blocks })
}

/// **A block's own parents** (RFC 091 decision 1), at or above
/// [`crate::PARENT_BLOCK_IDS_FROM_MINOR`].
///
/// **The band decides, never the key's absence.** At or above it the key is *required*: prikk
/// writes it on every block from 0.57 (measured, `architect/m91.txt`), so a report without it is a
/// report stikk does not understand — and reading it as *no parents* would say every block is a
/// root, a claim about the repository rather than about the version. Below the band
/// [`ParentsNamed::NotReported`] is the answer **whatever the document holds**: a key stikk has
/// never measured there is not one it will read.
///
/// **Each entry is an object id**, checked as every other id in this file is, and **the list's
/// length must equal `parent_count`**. Those are two statements of the same fact in one report, and
/// prikk writes both; where they disagree, stikk does not know which to believe and says so,
/// naming both numbers. A reader that trusted the list would show a merge as an ordinary block the
/// moment prikk emitted one id of two.
fn parent_block_ids(block: &Json, prikk_minor: u32, parent_count: u64) -> Result<ParentsNamed> {
    if prikk_minor < crate::PARENT_BLOCK_IDS_FROM_MINOR {
        return Ok(ParentsNamed::NotReported);
    }
    let ids = block
        .array_field("parent_block_ids")?
        .iter()
        .map(|id| match id {
            Json::String(id) => {
                ObjectId::parse(id).map(|_| id.clone()).map_err(|_| {
                    StikkError::environment_msg(format!(
                        "prikk's log report has an unrecognized object id in                          `parent_block_ids`: {id:?}"
                    ))
                })
            }
            other => Err(StikkError::environment_msg(format!(
                "prikk's log report has a `parent_block_ids` entry that is not a string: {}",
                other.render()
            ))),
        })
        .collect::<Result<Vec<_>>>()?;
    if ids.len() as u64 != parent_count {
        return Err(StikkError::environment_msg(format!(
            "prikk's log report names {} parent id(s) for a block whose `parent_count` is              {parent_count}",
            ids.len()
        )));
    }
    Ok(ParentsNamed::Named(ids))
}

/// A block's `patch_messages` array. **Absent and empty mean the same thing** and both are normal: a
/// block sealed entirely below prikk 0.32 carries no messages at all (RFC 015 F4), and `patch_count`
/// stays the authoritative total either way.
fn patch_messages(block: &Json) -> Result<Vec<PatchMessage>> {
    // **Absent is tolerated; a wrong type is not.** They are different rules and this file now gives
    // one answer to both questions — absence is how a pre-0.32 block spells "no messages", while a
    // `patch_messages` that is suddenly an object is a schema change and must say so.
    let items = match block.get("patch_messages") {
        None => return Ok(Vec::new()),
        Some(Json::Array(items)) => items,
        // `array_field` produces exactly the error this case needs, naming the field and what it
        // found; calling it is cheaper than a second message that could drift from that one.
        Some(_) => return block.array_field("patch_messages").map(|_| Vec::new()),
    };
    items
        .iter()
        .map(|item| {
            Ok(PatchMessage {
                patch_id: object_id_field(item, "patch_id")?.to_string(),
                message: item.str_field("message")?.to_string(),
            })
        })
        .collect()
}

/// `prikk branch list --all --format json` (`branch-list-v1`), prikk ≥ 0.39.
///
/// **Two arrays, not one.** `branches` and `received` are separate in the schema where the prose form
/// distinguished them by a `received` marker, so the flag stikk carries on [`RefEntry`] comes from
/// *which array an entry was in* rather than from parsing a word out of a line.
///
/// # Errors
/// As [`history`].
pub(super) fn refs(text: &str, prikk_minor: u32) -> Result<crate::BranchList> {
    let value = report(text, BRANCH_SCHEMA)?;
    let unpublished_current = unpublished_current_branch(&value, prikk_minor)?;
    let mut out = Vec::new();
    for (key, received) in [("branches", false), ("received", true)] {
        // **prikk 0.41 always emits both arrays** — a repository that has never received anything
        // reports `"received": []`, measured on a fresh one. The tolerance below is deliberate slack
        // for a prikk that might omit an empty array, not a description of one that does; absence is
        // read as empty, and a wrong type still errors.
        let entries = match value.get(key) {
            Some(Json::Array(items)) => items.as_slice(),
            None => &[],
            Some(_) => value.array_field(key)?,
        };
        for entry in entries {
            out.push(RefEntry {
                name: ref_name_field(entry, "ref_name")?.to_string(),
                id: object_id_field(entry, "ref_state_id")?.to_string(),
                // **Required on `branches`, structural on `received`.** prikk's emitter puts `closed`
                // on every branch and on no received ref, deliberately, so which array an entry came
                // from already answers the question — the same reasoning `received` itself uses. It
                // was `unwrap_or(false)` and that was the one silent field in three parsers, on the
                // one fact the ref picker shows: if prikk renamed it, every closed branch would have
                // quietly rendered as open.
                closed: if received {
                    false
                } else {
                    entry.bool_field("closed")?
                },
                received,
            });
        }
    }
    Ok(crate::BranchList {
        refs: out,
        unpublished_current,
    })
}

/// `branch-list-v1`'s `unpublished_current_branch` (RFC 037 decision 3), prikk ≥
/// [`crate::UNPUBLISHED_BRANCH_FROM_MINOR`].
///
/// **The band decides whether prikk can answer; the field's absence never does.** Below 0.47 the
/// key does not exist and the answer is [`UnpublishedBranch::NotReported`]; at or above it the key
/// is **required**, because a prikk in that band that omitted it would mean stikk is reading a
/// report it does not understand, not that there is no such branch (`C-T2c′`).
///
/// [`Json::opt_str_field`] is deliberately not used: it reads absent and `null` alike as "no
/// value", and those are the two states this function exists to tell apart.
fn unpublished_current_branch(value: &Json, prikk_minor: u32) -> Result<UnpublishedBranch> {
    const KEY: &str = "unpublished_current_branch";
    match value.get(KEY) {
        None if prikk_minor < crate::UNPUBLISHED_BRANCH_FROM_MINOR => {
            Ok(UnpublishedBranch::NotReported)
        }
        None => Err(StikkError::environment_msg(format!(
            "prikk's branch listing has no `{KEY}`, which prikk 0.{} and later always report (this \
             is 0.{prikk_minor})",
            crate::UNPUBLISHED_BRANCH_FROM_MINOR
        ))),
        Some(Json::Null) => Ok(UnpublishedBranch::None),
        Some(Json::String(_)) => Ok(UnpublishedBranch::Branch(
            ref_name_field(value, KEY)?.to_string(),
        )),
        Some(other) => Err(StikkError::environment_msg(format!(
            "prikk's branch listing has a `{KEY}` that is neither a branch name nor null: {}",
            other.render()
        ))),
    }
}

/// `prikk tree --ref <block-id> --format json` (`tree-listing-v1`), prikk ≥ 0.46 — the files present
/// at one block (RFC 037 decision 1).
///
/// # The reader is strict, and this is the one read where that is the whole point
///
/// Every other report stikk reads is *about* something stikk named; this one could silently be about
/// a **different block** and still parse. prikk answers `tree` for a ref name as readily as for a
/// block id, and for an unpublished current branch it answers `target_block_id: null` with
/// `entries: []` and **exit 0** (measured at 0.51.0). A lax reader handed that would render "0
/// files" for a block that has files — a confident, wrong picture of history (`T-T2`/`T-T4`), which
/// is the one thing this view must never produce. So:
///
/// - the schema must be `tree-listing-v1`;
/// - `target_block_id` must be present, non-null, a valid object id, and **equal to `asked`**;
/// - every entry must carry `path`, `kind`, `mode` and `size`, and `path` must not be empty.
///
/// Anything else is stikk's environment error (UD-02) — never a short file list.
///
/// **An entry's `kind` is kept, not checked.** `file` is the only value prikk has ever emitted
/// (`PointEntryKind` has one variant, and 0.51 refuses to author a symlink at all — measured), and
/// prikk marked the type `#[non_exhaustive]`. Refusing a word stikk has not seen would take the file
/// list away over a field that is carried for honesty, not read for meaning (RFC 037 §2).
///
/// `encoding` and `content_id` are measured and deliberately **not** carried: `tree` reports them,
/// and nothing in Block detail shows them. They are named here so the next reader knows they were
/// seen and skipped rather than missed.
///
/// # Errors
/// As [`history`], plus the three checks above.
pub(super) fn tree(text: &str, asked: &str) -> Result<StateFiles> {
    let value = report(text, TREE_SCHEMA)?;
    // Not `opt_object_id_field`: `null` must fail here, and it reads as `None` there. prikk writes
    // `null` for an unpublished current branch, and stikk asked with a block id.
    let target = object_id_field(&value, "target_block_id")?;
    if target != asked {
        return Err(StikkError::environment_msg(format!(
            "stikk asked prikk for the files at block {asked:?} and prikk's report is about \
             {target:?}. stikk does not show one block's files under another block's name."
        )));
    }
    let mut files = Vec::new();
    let mut total_bytes: u64 = 0;
    for entry in value.array_field("entries")? {
        let path = entry.str_field("path")?;
        if path.is_empty() {
            return Err(StikkError::environment_msg(
                "prikk's tree listing has an entry with an empty path".to_string(),
            ));
        }
        let kind = entry.str_field("kind")?.to_string();
        let mode = entry.u64_field("mode")?;
        let mode = u32::try_from(mode).map_err(|_| {
            StikkError::environment_msg(format!(
                "prikk's tree listing has a file mode stikk cannot hold: {mode} for {path:?}"
            ))
        })?;
        // Saturating, not wrapping: a total that silently wrapped past `u64::MAX` would be a number
        // stikk made up. It cannot happen with real sizes, and the alternative is an arithmetic
        // panic in a read.
        total_bytes = total_bytes.saturating_add(entry.u64_field("size")?);
        files.push(StateFile {
            path: path.to_string(),
            kind: Some(kind),
            mode: Some(mode),
        });
    }
    Ok(StateFiles {
        target_block: target.to_string(),
        files,
        total_bytes,
    })
}

/// `prikk diff [--from <a>] [--to <b>] --format json` (`diff-report-v1`), prikk ≥ 0.46 — one
/// comparison (RFC 038 decision 2).
///
/// # Strict where stikk relies on the shape, prikk's word where it does not
///
/// - each side's `target_block_id` is a **64-hex id**, or the literal `worktree` **exactly where
///   `point` is `worktree`** (§7 trap 3): a side claiming to be the worktree while naming a point
///   is a report stikk has misread, not a comparison to render;
/// - each entry's side objects **agree with its status**: `added` has `to` and no `from`,
///   `deleted` has `from` and no `to`, `renamed` carries `from_path`, and the rest have both.
///   **Absence is read per status, never as a general rule** — the rule RFC 035 learned when prikk
///   0.47 began writing a `path` where it had written none;
/// - `minimal` is a boolean and `hunks` a list of strings.
///
/// **A status stikk has not measured is kept as prikk's word, with its hunks** — only its side
/// objects go unchecked, since stikk does not know which ones that status should have. prikk's
/// schema already names one it says it does not produce today (`symlink`), so this is a case that
/// exists on paper and will one day exist in a report.
///
/// `comparison` is passed because **`queued_patches`'s absence means "none queued" on exactly one
/// side of one comparison** (§7 trap 2) — the bare `diff`'s left side — and nothing anywhere else.
/// The shape of the request is the only thing that distinguishes them.
///
/// # Errors
/// As [`history`], plus every rule above.
pub(super) fn diff(text: &str, comparison: &Comparison) -> Result<Diff> {
    let value = report(text, DIFF_SCHEMA)?;
    let bare = matches!(comparison, Comparison::WorktreeAgainstBaseline);
    Ok(Diff {
        // Only a bare `diff`'s **left** side folds a queue in. The right side of one is the
        // worktree, and neither side of a two-point comparison has a queue at all.
        from: diff_side(value.get("from").ok_or_else(|| missing("from"))?, bare)?,
        to: diff_side(value.get("to").ok_or_else(|| missing("to"))?, false)?,
        entries: value
            .array_field("entries")?
            .iter()
            .map(diff_entry)
            .collect::<Result<Vec<_>>>()?,
        unsupported_paths: value
            .array_field("unsupported_paths")?
            .iter()
            .map(|entry| {
                Ok(UnsupportedPath {
                    path: non_empty_path(entry, "path")?.to_string(),
                    refusal: entry.str_field("refusal")?.to_string(),
                })
            })
            .collect::<Result<Vec<_>>>()?,
    })
}

/// `prikk verify --format json` (`verify-report-v1`), prikk >= 0.39.
///
/// **Strict where stikk relies on the shape, and only there** (RFC 040 decision 2). The schema,
/// the verdict, each condition's two strings and each stage's name and status are required,
/// because every one of them is something the view states as fact. Nothing counts or names a
/// stage: 0.39 reports 14 and 0.51 reports 17 (both measured for Handoff A), and a reader that
/// knew the list would have broken between them.
///
/// **`ok` must equal `failed_conditions` being empty.** prikk derives both from one declaration,
/// so they cannot disagree in a report stikk understands -- and if they ever did, there is no
/// honest way to pick one. Believing `ok` would hide damage; believing the conditions would
/// contradict prikk's own verdict. It is stikk's environment error instead (`T-T4`).
///
/// # Errors
/// As [`history`], plus every rule above.
pub(super) fn verify(text: &str, prikk_minor: u32) -> Result<Verification> {
    let value = report(text, VERIFY_SCHEMA)?;

    let verdict_value = value
        .get("verdict")
        .ok_or_else(|| verify_rule("has no `verdict`"))?;
    let ok = verdict_value.bool_field("ok")?;
    let failed_conditions = verdict_value
        .array_field("failed_conditions")?
        .iter()
        .map(|condition| {
            Ok(FailedCondition {
                id: condition.str_field("id")?.to_string(),
                message: condition.str_field("message")?.to_string(),
            })
        })
        .collect::<Result<Vec<_>>>()?;

    if ok != failed_conditions.is_empty() {
        return Err(verify_rule(format!(
            "says `ok` is {ok} while listing {} failing condition(s). prikk derives both from \
             one declaration, so stikk does not choose between them",
            failed_conditions.len()
        )));
    }

    let active_sessions = match value.get("active_sessions") {
        // Optional, and absent is *not reported* -- never zero sessions (`C-T2c'`).
        None => None,
        Some(sessions) => Some(ActiveSessions {
            count: sessions.u64_field("count")?,
            verified_count: sessions.u64_field("verified_count")?,
        }),
    };

    let stages = value
        .array_field("stages")?
        .iter()
        .map(stage)
        .collect::<Result<Vec<_>>>()?;

    // **What prikk attached to the verdict** (prikk ≥ 0.60, RFC 076 decision 3). Both arrays are
    // *always written* at 0.60 and absent below it, and absent is the same as none — so the
    // reader needs no version band: a 0.59 report simply carries neither, which is what it
    // means, because 0.59 failed the verdict instead of attaching anything to it.
    let received_unadopted = match value.get("received_unadopted") {
        None => Vec::new(),
        Some(_) => value
            .array_field("received_unadopted")?
            .iter()
            .map(|item| {
                Ok(ReceivedUnadopted {
                    code: item.str_field("code")?.to_string(),
                    key_id: item.str_field("key_id")?.to_string(),
                    message: item.str_field("message")?.to_string(),
                    object_id: item.str_field("object_id")?.to_string(),
                    object_type: item.str_field("object_type")?.to_string(),
                })
            })
            .collect::<Result<Vec<_>>>()?,
    };
    // **What prikk set aside** (prikk >= `CLOSED_BRANCH_SET_ASIDE_FROM_MINOR`, RFC 084 decision 7):
    // records only closed branches reach, signed by a key that does not count here. prikk reports
    // them and exits 0.
    //
    // **The band decides, never absence.** Every field is written from 0.66, and the array with
    // them, so a 0.66 report that does not carry it is a report stikk does not understand. Absence
    // would otherwise read as *none set aside*, which is a claim about the repository rather than
    // about the version -- the one mistake RFC 040 decision 2's strictness exists to prevent.
    let closed_branch_set_aside =
        if prikk_minor < crate::version::CLOSED_BRANCH_SET_ASIDE_FROM_MINOR {
            Vec::new()
        } else {
            value
                .array_field("closed_branch_set_aside")?
                .iter()
                .map(|item| {
                    Ok(ClosedBranchSetAside {
                        code: item.str_field("code")?.to_string(),
                        object_type: item.str_field("object_type")?.to_string(),
                        object_id: item.str_field("object_id")?.to_string(),
                        key_id: item.str_field("key_id")?.to_string(),
                        ref_name: item.str_field("ref_name")?.to_string(),
                        message: item.str_field("message")?.to_string(),
                    })
                })
                .collect::<Result<Vec<_>>>()?
        };
    // **What prikk notes about a block that does not replay** (prikk >=
    // `NOT_REPLAYED_NOTES_FROM_MINOR`, RFC 089 decision 2): a block nothing local reaches, which
    // prikk notes while passing the repository. At 0.70 the same delivery failed the verdict.
    //
    // **The band decides, never absence**, exactly as `closed_branch_set_aside` above: the array is
    // always written from 0.71, so a 0.71 report that does not carry it is a report stikk does not
    // understand. Absence would otherwise read as *nothing noted*, which is a claim about the
    // repository rather than about the version.
    //
    // **`object_type` and `reached_by` are closed sets**, and a value outside either is an
    // environment error that names it, escaped, as `UnjudgeableReason`'s is: stikk's sentence for
    // the row is chosen by `reached_by` and says what the object is, so a word prikk has added is
    // one stikk has no sentence for and must not guess at.
    let not_replayed_notes = if prikk_minor < crate::version::NOT_REPLAYED_NOTES_FROM_MINOR {
        Vec::new()
    } else {
        value
            .array_field("not_replayed_notes")?
            .iter()
            .map(|item| {
                Ok(NotReplayedNote {
                    object_id: object_id_field(item, "object_id")?.to_string(),
                    object_type: note_word(
                        item,
                        "object_type",
                        NotReplayedObject::parse,
                        "what kind of object prikk has noted",
                    )?,
                    reached_by: note_word(
                        item,
                        "reached_by",
                        ReachedBy::parse,
                        "what prikk means by a new answer to what reaches a block",
                    )?,
                    reason: note_reason(item)?,
                })
            })
            .collect::<Result<Vec<_>>>()?
    };
    // **The detail behind the `publication-trust` condition** (RFC 077 §4, F-A). Absent means
    // none, as above; `code` and `message` are required, because each is something a row states as
    // fact, and the three that name what the finding is about are optional -- prikk writes `null`
    // for a repository-wide one, such as a damaged chain.
    let publication_trust_issues = match value.get("publication_trust_issues") {
        None => Vec::new(),
        Some(_) => value
            .array_field("publication_trust_issues")?
            .iter()
            .map(|item| {
                Ok(PublicationTrustIssue {
                    code: item.str_field("code")?.to_string(),
                    message: item.str_field("message")?.to_string(),
                    object_id: item.opt_str_field("object_id")?.map(ToString::to_string),
                    object_type: item.opt_str_field("object_type")?.map(ToString::to_string),
                    key_id: item.opt_str_field("key_id")?.map(ToString::to_string),
                })
            })
            .collect::<Result<Vec<_>>>()?,
    };
    let ref_publication_issues = match value.get("ref_publication_issues") {
        None => Vec::new(),
        Some(_) => value
            .array_field("ref_publication_issues")?
            .iter()
            .map(|item| {
                Ok(RefPublicationIssue {
                    code: item.str_field("code")?.to_string(),
                    // `null` when the finding is about no one ref.
                    ref_name: item.opt_str_field("ref_name")?.map(ToString::to_string),
                    message: item.str_field("message")?.to_string(),
                    blocking: item.bool_field("blocking")?,
                })
            })
            .collect::<Result<Vec<_>>>()?,
    };

    // **The temporary files an atomic replace left** (prikk ≥ 0.61, RFC 077 decision 3). As with
    // the two arrays above, the object is *always written* at 0.61 and absent below it, and absent
    // means none — so no version band. `reason` is a **closed set** on prikk's own JSON page: a
    // value outside it is an environment error that names it, because stikk's sentence for the row
    // is chosen by the reason.
    let temp_files = match value.get("temp_files") {
        None => TempFiles::default(),
        Some(files) => TempFiles {
            stale: files
                .array_field("stale")?
                .iter()
                .map(|item| {
                    Ok(StaleTemp {
                        path: temp_path(item)?,
                        pid: item.u64_field("pid")?,
                    })
                })
                .collect::<Result<Vec<_>>>()?,
            unjudgeable: files
                .array_field("unjudgeable")?
                .iter()
                .map(|item| {
                    let word = item.str_field("reason")?;
                    let reason = UnjudgeableReason::parse(word).ok_or_else(|| {
                        let mut escaped = String::new();
                        crate::escape::escape_into(&mut escaped, word);
                        verify_rule(format!(
                            "reports a temporary file stikk cannot place: `reason` {escaped}. \
                             stikk does not guess at why prikk could not judge a writer"
                        ))
                    })?;
                    Ok(UnjudgeableTemp {
                        path: temp_path(item)?,
                        pid: item.u64_field("pid")?,
                        reason,
                    })
                })
                .collect::<Result<Vec<_>>>()?,
        },
    };

    // **How many warning lines prikk printed, by kind** (prikk >= 0.60, RFC 078 decision 4).
    // prikk draws a `warning:` line for each and **leaves the verdict sound**, so a screen showing
    // the verdict alone said *"sound"* over 19 kinds of thing prikk had just named. stikk draws two
    // of them itself (the temporary files above) and says how many of the rest there are.
    //
    // **The keys are open and nothing here names one.** 0.60 defined 18 kinds, 0.61 retired one
    // and added two, 0.63 added `anchor_not_read`: a reader that knew the list would have broken
    // three times in four releases. Each value is read with the object's own `u64_field`, so a
    // negative, fractional or oversized number is the environment error that **names the key** --
    // a count stikk cannot hold is not quietly dropped, and never becomes `0`.
    //
    // **Absent is read here as *not reported*, and the band is in `cli_backend::verify`**, beside
    // the command it chooses, as every other banded read puts it: this reader is given a document,
    // not a version.
    let warning_counts = match value.get("warning_counts") {
        None => WarningCounts::not_reported(),
        Some(counts @ Json::Object(fields)) => {
            let mut read = Vec::with_capacity(fields.len());
            for (kind, _) in fields {
                read.push((kind.clone(), counts.u64_field(kind)?));
            }
            WarningCounts::reported(read)
        }
        Some(_) => {
            return Err(verify_rule("has a `warning_counts` that is not an object"));
        }
    };

    Ok(Verification {
        verdict: Verdict {
            ok,
            failed_conditions,
        },
        active_sessions,
        stages,
        received_unadopted,
        closed_branch_set_aside,
        not_replayed_notes,
        publication_trust_issues,
        ref_publication_issues,
        temp_files,
        warning_counts,
        // prikk's own JSON, re-rendered the way the other raw views carry it. The frontend bounds
        // it; nothing is dropped here.
        raw: value.render(),
    })
}

/// One temporary file's path, **required and never empty** (RFC 077 decision 3).
///
/// The path is the whole of what a row says: a reader shown a blank one would be told a temporary
/// file exists and not which. `non_empty_path` says *diff report* in its words, so this is the
/// verify report's own.
fn temp_path(item: &Json) -> Result<String> {
    let path = item.str_field("path")?;
    if path.is_empty() {
        return Err(verify_rule(
            "reports a temporary file whose `path` is empty".to_string(),
        ));
    }
    Ok(path.to_string())
}

/// One **closed-set** word of a not-replayed note, validated at this boundary (RFC 089 decision 2).
///
/// The error names the field and the value, **escaped**, as the unjudgeable temporary file's
/// `reason` is: prikk's word reaches a reader here, and a control character in it must not reach a
/// terminal. `what` finishes the sentence that says why stikk refuses the report rather than
/// drawing something for a word it does not know.
fn note_word<T>(
    item: &Json,
    key: &str,
    parse: impl Fn(&str) -> Option<T>,
    what: &str,
) -> Result<T> {
    let word = item.str_field(key)?;
    parse(word).ok_or_else(|| {
        verify_rule(format!(
            "notes a block it did not replay that stikk cannot place: `{key}` {}. stikk does not \
             guess at {what}",
            crate::escape::quoted(word)
        ))
    })
}

/// A note's `reason`: **required, and never empty** (RFC 089 decision 2).
///
/// It is prikk's whole account of what the check said, and the only part of the row that is
/// prikk's own words. A reader shown a blank one would be told a block does not replay and not
/// what prikk found.
fn note_reason(item: &Json) -> Result<String> {
    let reason = item.str_field("reason")?;
    if reason.is_empty() {
        return Err(verify_rule(
            "notes a block it did not replay whose `reason` is empty".to_string(),
        ));
    }
    Ok(reason.to_string())
}

/// One stage. **The status word decides which field is required** -- and an unmeasured word
/// requires none, because stikk cannot know what travels with it.
fn stage(entry: &Json) -> Result<VerifyStage> {
    let name = entry.str_field("stage")?.to_string();
    if name.is_empty() {
        return Err(verify_rule("has a stage whose `stage` is empty"));
    }
    let word = entry.str_field("status")?;
    let status = match word {
        "evaluated" => StageStatus::Evaluated,
        "failed" => StageStatus::Failed {
            message: entry.str_field("message")?.to_string(),
        },
        "not_evaluated" => StageStatus::NotEvaluated {
            blocked_by: entry.str_field("blocked_by")?.to_string(),
        },
        "halted" => StageStatus::Halted {
            after: entry.str_field("after")?.to_string(),
        },
        // **Kept as prikk's word**, with whatever fields it carries left to the raw view. Folding
        // an unmeasured outcome into `evaluated` would be stikk inventing a clean result.
        other => StageStatus::Other(other.to_string()),
    };
    Ok(VerifyStage {
        stage: name,
        status,
    })
}

/// Whether `text` announces itself as a `verify-report-v1`, **without reading it**.
///
/// **This is how exit 1 tells a refusal from a report stikk cannot read** (RFC 040 review v1 §2).
/// prikk exits 1 both when it refuses to verify at all and when it verified and found damage, and
/// only the second prints a report. Treating every unreadable stdout as a refusal was right for
/// the first and wrong for the second: a `verify-report-v1` whose shape this reader rejects — a
/// future stage status, or an `ok` that disagrees with its own conditions — would have been shown
/// as *prikk refused*, which is the one thing Verify must never say about a damaged repository.
///
/// So the question asked here is only *did prikk print a verify report*, not *can stikk read it*.
/// [`verify`] answers the second, and its error is the honest one when this returns `true`.
pub(super) fn announces_verify_report(text: &str) -> bool {
    let Ok(value) = json::parse(text) else {
        return false;
    };
    matches!(value.str_field("schema_version"), Ok(schema) if schema == VERIFY_SCHEMA)
}

fn verify_rule(detail: impl std::fmt::Display) -> StikkError {
    StikkError::environment_msg(format!("prikk's verify report {detail}"))
}

fn missing(key: &str) -> StikkError {
    StikkError::environment_msg(format!("prikk's diff report has no `{key}`"))
}

/// A required, non-empty path field.
fn non_empty_path<'a>(value: &'a Json, key: &str) -> Result<&'a str> {
    let path = value.str_field(key)?;
    if path.is_empty() {
        return Err(StikkError::environment_msg(format!(
            "prikk's diff report has an entry whose `{key}` is empty"
        )));
    }
    Ok(path)
}

/// One side of a comparison. `folds_a_queue` is true only for a bare `diff`'s left side.
fn diff_side(side: &Json, folds_a_queue: bool) -> Result<DiffSide> {
    const WORKTREE: &str = "worktree";
    let point = side.str_field("point")?.to_string();
    let target = side.str_field("target_block_id")?;
    let target = if target == WORKTREE {
        // **The word, and only where the point says so.** `worktree` is not an object id, and a
        // side that named a point while claiming the worktree as its target would be a report
        // stikk does not understand — which is not the same as a comparison it can render.
        if point != WORKTREE {
            return Err(StikkError::environment_msg(format!(
                "prikk's diff report has a side whose target is {WORKTREE:?} while its point is \
                 {point:?}"
            )));
        }
        DiffTarget::Worktree
    } else {
        if point == WORKTREE {
            return Err(StikkError::environment_msg(format!(
                "prikk's diff report has a {WORKTREE:?} side whose target is an id: {target:?}"
            )));
        }
        DiffTarget::Block(object_id_field(side, "target_block_id")?.to_string())
    };
    let queued = if folds_a_queue {
        // Absent here, and only here, means none queued (§7 trap 2).
        QueuedOnSide::Queued(match side.get("queued_patches") {
            None => 0,
            Some(_) => side.u64_field("queued_patches")?,
        })
    } else {
        QueuedOnSide::NotApplicable
    };
    Ok(DiffSide {
        point,
        target,
        queued,
    })
}

/// One differing path, with its side objects checked against its status.
fn diff_entry(entry: &Json) -> Result<DiffEntry> {
    let path = non_empty_path(entry, "path")?.to_string();
    let status = entry.str_field("status")?.to_string();
    let from_path = match entry.get("from_path") {
        None => None,
        Some(_) => Some(non_empty_path(entry, "from_path")?.to_string()),
    };
    let from = entry.get("from").map(diff_file).transpose()?;
    let to = entry.get("to").map(diff_file).transpose()?;

    // **Per status, never as a general rule** (RFC 038 decision 2). A status stikk has not
    // measured is skipped here rather than guessed at: stikk does not know which sides it should
    // have, and refusing the whole report over a field it cannot predict would lose every other
    // entry prikk listed.
    let wrong = |what: &str| -> Result<()> {
        Err(StikkError::environment_msg(format!(
            "prikk's diff report has an entry for {path:?} with status {status:?} that {what}"
        )))
    };
    match status.as_str() {
        "added" if from.is_some() => wrong("carries a `from` side")?,
        "added" if to.is_none() => wrong("carries no `to` side")?,
        "deleted" if to.is_some() => wrong("carries a `to` side")?,
        "deleted" if from.is_none() => wrong("carries no `from` side")?,
        "renamed" if from_path.is_none() => wrong("carries no `from_path`")?,
        "modified" | "mode" | "binary" | "renamed" if from.is_none() || to.is_none() => {
            wrong("is missing a side")?;
        }
        _ => {}
    }

    Ok(DiffEntry {
        path,
        status,
        from_path,
        from,
        to,
        minimal: entry.bool_field("minimal")?,
        hunks: entry
            .array_field("hunks")?
            .iter()
            .map(|hunk| match hunk {
                Json::String(text) => Ok(text.clone()),
                other => Err(StikkError::environment_msg(format!(
                    "prikk's diff report has a hunk that is not a string: {}",
                    other.render()
                ))),
            })
            .collect::<Result<Vec<_>>>()?,
        raw: entry.render(),
    })
}

/// One side's file metadata.
fn diff_file(side: &Json) -> Result<DiffFile> {
    let mode = side.u64_field("mode")?;
    Ok(DiffFile {
        kind: side.str_field("kind")?.to_string(),
        encoding: side.str_field("encoding")?.to_string(),
        mode: u32::try_from(mode).map_err(|_| {
            StikkError::environment_msg(format!(
                "prikk's diff report has a file mode stikk cannot hold: {mode}"
            ))
        })?,
        size: side.u64_field("size")?,
        // **On a binary side only**, measured — so it is read where present and never required.
        content_id: match side.get("content_id") {
            None => None,
            Some(_) => Some(object_id_field(side, "content_id")?.to_string()),
        },
    })
}

/// `prikk tag list --format json` (`tag-list-v1`), prikk ≥ 0.39.
///
/// A tag points at a **block**, not a RefState, so `target_block_id` fills [`RefEntry::id`] — the same
/// value the prose parser took from the same place. Tags are never closed and never received.
///
/// # Errors
/// As [`history`].
pub(super) fn tags(text: &str) -> Result<Vec<RefEntry>> {
    let value = report(text, TAG_SCHEMA)?;
    value
        .array_field("tags")?
        .iter()
        .map(|tag| {
            Ok(RefEntry {
                name: ref_name_field(tag, "ref_name")?.to_string(),
                id: object_id_field(tag, "target_block_id")?.to_string(),
                closed: false,
                received: false,
            })
        })
        .collect()
}

#[cfg(test)]
// `pub(super)` so `cli_backend`'s own tests can drive a captured report through `CliBackend` (review
// C1 of RFC 027 B) rather than keep a second copy of the capture.
pub(super) mod tests;

/// The `key-status-v1` schema name (prikk ≥ 0.41).
const KEY_STATUS_SCHEMA: &str = "key-status-v1";

/// `prikk key status --format json` (`key-status-v1`), prikk ≥ 0.41.
///
/// Returns the two roles' rows, keyed by prikk's own `role` value. A role prikk does not report is
/// **absent, not assumed ready** — the caller decides what that means, and today it means the same as
/// unusable.
///
/// **Every state below was measured against a real prikk 0.41.0**, one repository per state
/// (RFC 026 Handoff B): `usable: false` with each of the four reasons, and `binding` at `unrecorded`,
/// `matches`, `not-adopted`, `mismatch` and `null`. `public_key` and `binding` are both `null`
/// whenever the seed is unusable, so neither may be required.
///
/// # Errors
/// As [`history`]. `public_key` is validated as an object id when present — it is a 64-hex value and
/// the same boundary applies (`INV-9`'s sibling, RFC 009 F2).
pub(super) fn key_status(
    text: &str,
    minor: u32,
) -> Result<Vec<(String, crate::RoleDetail, RoleFacts)>> {
    let value = report(text, KEY_STATUS_SCHEMA)?;
    let mut out = Vec::new();
    for role in value.array_field("roles")? {
        let name = role.str_field("role")?.to_string();
        let usable = role.bool_field("usable")?;
        let retired = retired(role, &name, minor)?;
        let binding = match role.opt_str_field("binding")? {
            None => stikk_model::Binding::Absent,
            Some("matches") => stikk_model::Binding::Matches,
            Some("unrecorded") => stikk_model::Binding::Unrecorded,
            Some("not-adopted") => stikk_model::Binding::NotAdopted,
            Some("mismatch") => stikk_model::Binding::Mismatch,
            // **An unknown binding is not a parse failure and not a pass.** prikk may add a state;
            // stikk treating it as `Absent` withholds nothing it should grant and claims nothing it
            // cannot support, which is the safe direction. The re-baseline that adds the variant will
            // find it here.
            Some(_) => stikk_model::Binding::Absent,
        };
        let detail = crate::RoleDetail {
            reason: role.opt_str_field("reason")?.map(str::to_string),
            key_id: role.opt_str_field("key_id")?.map(str::to_string),
            key_id_source: role.opt_str_field("key_id_source")?.map(str::to_string),
            public_key: opt_object_id_field(role, "public_key")?.map(str::to_string),
            stale_seed_variable: false,
        };
        out.push((
            name,
            detail,
            RoleFacts {
                usable,
                binding,
                retired,
            },
        ));
    }
    Ok(out)
}

/// **Whether this role's key was retired in this repository**, from `key status`'s `retired`
/// (RFC 090 decision 2), read only at and above [`version::AUTHOR_RETIRED_FROM_MINOR`].
///
/// **Two closed fields, not one** (RFC 090 Handoff A §2.2), because prikk writes two different
/// things and neither is the other's default:
/// - **the author's is `true` or `false`.** `null` there would be prikk saying it does not know,
///   and there is no such state: a repository has retired that key or it has not;
/// - **the maintainer's is `null`.** Only an author key can be retired, so a boolean there would
///   be a state prikk does not have.
///
/// Both were measured at format 10 on 0.72 (`architect/m72.txt` M1b) and the author's `true` at
/// format 12 (M3).
///
/// **A role stikk does not know is not read.** prikk reports two today; if it adds a third, this
/// requires nothing of its `retired`, because stikk has no gate behind it and inventing a rule for
/// an unknown role would refuse a report stikk could otherwise use. The re-baseline that adds the
/// role will find this comment.
///
/// # Errors
/// An environment error naming the field **and the value it held**, escaped (`ER-02`): a missing
/// field, a `null` where the author's boolean belongs, or a boolean where the maintainer's `null`
/// does. Absence is never read as a value (`UD-02`).
fn retired(role: &Json, name: &str, minor: u32) -> Result<Option<bool>> {
    if minor < crate::version::AUTHOR_RETIRED_FROM_MINOR {
        return Ok(None);
    }
    let got = role.get("retired");
    // **What prikk had there, in its own words where it has any.** A value is named by what it is
    // when it carries no text of its own, so the message never invents one: `"true"` is prikk's,
    // `a number` is stikk's description of prikk's.
    let said = || match got {
        None => "absent".to_string(),
        Some(Json::Null) => crate::escape::quoted("null"),
        Some(Json::Bool(flag)) => crate::escape::quoted(if *flag { "true" } else { "false" }),
        Some(Json::String(text)) => crate::escape::quoted(text),
        Some(Json::Number(n)) => crate::escape::quoted(&n.to_string()),
        Some(Json::OtherNumber(text)) => crate::escape::quoted(text),
        Some(Json::Array(_)) => "an array".to_string(),
        Some(Json::Object(_)) => "an object".to_string(),
        Some(Json::TooDeep) => "nested past stikk's depth limit".to_string(),
    };
    match (name, got) {
        ("author", Some(Json::Bool(flag))) => Ok(Some(*flag)),
        ("author", _) => Err(StikkError::environment_msg(format!(
            "prikk's `key status` has the author role's `retired` as {}; stikk reads only true or \
             false there, and does not read its absence as a value",
            said()
        ))),
        ("maintainer", Some(Json::Null)) => Ok(None),
        ("maintainer", _) => Err(StikkError::environment_msg(format!(
            "prikk's `key status` has the maintainer role's `retired` as {}; stikk reads only null \
             there, because only an author key can be retired",
            said()
        ))),
        _ => Ok(None),
    }
}

/// The facts from a `key status` row that decide what stikk offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct RoleFacts {
    pub(super) usable: bool,
    pub(super) binding: stikk_model::Binding,
    /// `retired`, from [`AUTHOR_RETIRED_FROM_MINOR`](crate::version::AUTHOR_RETIRED_FROM_MINOR):
    /// `Some(true)` only for an author key this repository retired. **Below the band, and for the
    /// maintainer role, always `None`** -- which is *not retired* only because nothing there can
    /// be.
    pub(super) retired: Option<bool>,
}

/// The worktree-status report's schema (prikk ≥ 0.38; the verdict fields are additive from 0.39).
const WORKTREE_SCHEMA: &str = "worktree-status-report-v1";

/// `prikk worktree-status --format json` (`worktree-status-report-v1`), prikk ≥ 0.39 (RFC 027
/// decision 2).
///
/// **Held to the shape prikk's emitter writes, and refused otherwise** — this report decides whether
/// commit is offered, so a field read optimistically is a verdict stikk invented:
///
/// - `authoring` is exactly `"authored"` with `refusal: null`, or `"refused"` with a string `refusal`.
///   Any other pair is a schema error.
/// - `refused_count` must equal the number of refused entries. prikk computes both from one list, so a
///   disagreement means stikk misread the report — there is no right number to pick between.
/// - `ref` and a non-null `queued_elsewhere` are ref names, validated at this boundary (`INV-9`).
/// - `queued_elsewhere` must be **present** (as `null` or a name): its absence would read as "nothing
///   queued elsewhere", which is the one warning RFC 009 exists to keep.
///
/// **Paths are not validated as repository paths** (RFC 027 decision 2): an `unsupported-path` entry's
/// path is by definition not one, and is carried as reported, to be rendered inert. Per-kind counts are
/// derived from `changes`, which is the list prikk's own counters are computed from. **`declarations`
/// is read too** (RFC 030 amendment A1), and must be present: a declaration made after a preview changes
/// what `commit` authors without changing `changes`, so its absence cannot be read as "none".
///
/// # Errors
/// [`StikkError::Environment`] if the text is not JSON, announces another schema, or breaks any rule
/// above.
pub(super) fn worktree_status(text: &str, prikk_minor: u32) -> Result<WorktreeStatus> {
    let value = report(text, WORKTREE_SCHEMA)?;
    let reff = ref_name_field(&value, "ref")?.to_string();
    let tracked = value.u64_field("tracked_files")?;
    let unchanged = value.u64_field("unchanged_files")?;
    let clean = value.bool_field("clean")?;
    let refused_count = value.u64_field("refused_count")?;

    let queued_elsewhere = match value.get("queued_elsewhere") {
        None => {
            return Err(StikkError::environment_msg(
                "prikk's JSON report is missing `queued_elsewhere`; stikk does not read its absence \
                 as \"nothing queued elsewhere\"",
            ));
        }
        Some(Json::Null) => None,
        Some(_) => Some(QueuedElsewhere::Ref(
            ref_name_field(&value, "queued_elsewhere")?.to_string(),
        )),
    };

    let mut entries = Vec::new();
    for change in value.array_field("changes")? {
        entries.push(WorktreeEntry {
            kind: change.str_field("kind")?.to_string(),
            path: change.str_field("path")?.to_string(),
            note: change.str_field("detail")?.to_string(),
            authoring: authoring(change)?,
        });
    }

    let refused_listed = entries
        .iter()
        .filter(|entry| matches!(entry.authoring, Authoring::Refused(_)))
        .count();
    if u64::try_from(refused_listed).ok() != Some(refused_count) {
        return Err(StikkError::environment_msg(format!(
            "prikk's JSON report says `refused_count` is {refused_count} but lists {refused_listed} \
             refused entries; stikk does not choose between them"
        )));
    }

    // RFC 034 decision 4: prikk's own verdict on each declaration, and how many it would refuse, read
    // only inside the band (see `DECLARATION_VERDICT_FROM_MINOR`).
    let reads_verdict = prikk_minor >= DECLARATION_VERDICT_FROM_MINOR;
    let declarations = declarations(&value, reads_verdict)?;
    let refused_declarations = if reads_verdict {
        let reported = value.u64_field("refused_declaration_count")?;
        let listed = declarations
            .iter()
            .filter(|declaration| {
                declaration.resolution == Some(crate::DeclarationResolution::Refused)
            })
            .count();
        // The same rule `refused_count` carries: prikk computes both from one list, so a disagreement
        // means stikk misread the report, and there is no right number to pick between.
        if u64::try_from(listed).ok() != Some(reported) {
            return Err(StikkError::environment_msg(format!(
                "prikk's JSON report says `refused_declaration_count` is {reported} but resolves \
                 {listed} declarations \"refused\"; stikk does not choose between them"
            )));
        }
        Some(reported)
    } else {
        None
    };

    // RFC 086 decision 8: what prikk left out of the report, read only inside its own band.
    let skipped = if prikk_minor >= crate::WORKTREE_SKIPPED_FROM_MINOR {
        // **Required at the band**, as every other array of this report is: an absent `skipped`
        // would read as *"prikk left nothing out"*, which is the guess `UD-02` refuses. An empty
        // array is the report of zero; a missing field is not one.
        value
            .array_field("skipped")?
            .iter()
            .map(|entry| {
                Ok(crate::SkippedPath {
                    path: entry.str_field("path")?.to_string(),
                    // **prikk's word, carried and never matched on**, so a kind prikk adds later
                    // is shown rather than refused (`WorktreeEntry::kind`'s rule).
                    kind: entry.str_field("kind")?.to_string(),
                    detail: entry.str_field("detail")?.to_string(),
                })
            })
            .collect::<Result<Vec<_>>>()?
    } else {
        Vec::new()
    };

    let count = |kind: &str| {
        u64::try_from(entries.iter().filter(|entry| entry.kind == kind).count()).unwrap_or(u64::MAX)
    };
    Ok(WorktreeStatus {
        reff,
        clean,
        tracked,
        unchanged,
        missing: count("missing"),
        modified: count("modified"),
        untracked: count("untracked"),
        unsupported: count("unsupported-path"),
        refused: Some(refused_count),
        refused_declarations,
        queued_elsewhere,
        entries,
        declarations,
        skipped,
    })
}

/// The first prikk minor whose declaration verdict stikk reads (RFC 034 §1).
///
/// **The fields exist from 0.43, and stikk skips that release deliberately:** its classifier resolved a
/// directory destination as `rename` while `commit` recorded a deletion (stikk letter 014, fixed in
/// 0.44 — measured here at 0.43.0 against 0.44.0), it is reported to hang on a FIFO destination
/// (prikk's letter 017 §2), and `content_changed`/`mode_changed` changed meaning in 0.44. One band,
/// rather than a matrix for a superseded release.
const DECLARATION_VERDICT_FROM_MINOR: u32 = 44;

/// The report's `declarations` array: required present, each entry a string `old_path` and `new_path`
/// (RFC 030 amendment A1). Paths are carried as reported.
///
/// **From prikk 0.44 each entry also carries prikk's own verdict** (RFC 034 decision 4): `resolution`,
/// `refusal`, `content_changed` and `mode_changed`, all required present — a missing one would read as
/// "unknown" for a prikk that does in fact report it, which is the shape `UD-02` refuses to guess at.
/// Below the band every field is `None`, and the reader does not look.
///
/// **Two rules, both measured:** `resolution: "refused"` comes with a refusal and no other resolution
/// does, and `content_changed`/`mode_changed` are `null` for anything but a resolved rename.
fn declarations(value: &Json, reads_verdict: bool) -> Result<Vec<RenameDeclaration>> {
    value
        .array_field("declarations")?
        .iter()
        .map(|declaration| {
            let old_path = declaration.str_field("old_path")?.to_string();
            let new_path = declaration.str_field("new_path")?.to_string();
            if !reads_verdict {
                return Ok(RenameDeclaration {
                    old_path,
                    new_path,
                    resolution: None,
                    refusal: None,
                    content_changed: None,
                    mode_changed: None,
                });
            }
            let resolution =
                DeclarationResolution::from_label(declaration.str_field("resolution")?);
            let refusal = match (&resolution, declaration.get("refusal")) {
                (DeclarationResolution::Refused, Some(Json::String(reason))) => {
                    Some(reason.clone())
                }
                (DeclarationResolution::Refused, other) => {
                    return Err(StikkError::environment_msg(format!(
                        "prikk's JSON report resolves the declaration {old_path} -> {new_path} \
                         \"refused\" with `refusal` {other:?}; stikk shows prikk's own refusal and \
                         will not invent one"
                    )));
                }
                (_, Some(Json::Null) | None) => None,
                (resolution, Some(_)) => {
                    return Err(StikkError::environment_msg(format!(
                        "prikk's JSON report carries a `refusal` on the declaration {old_path} -> \
                         {new_path}, whose resolution is {:?}; stikk reads a refusal only on \
                         \"refused\"",
                        resolution.label()
                    )));
                }
            };
            Ok(RenameDeclaration {
                old_path,
                new_path,
                resolution: Some(resolution),
                refusal,
                content_changed: opt_bool_field(declaration, "content_changed")?,
                mode_changed: opt_bool_field(declaration, "mode_changed")?,
            })
        })
        .collect()
}

/// A field that is `true`, `false` or `null`, and **must be present**: its absence would be
/// indistinguishable from prikk's own "unknown", and stikk does not read a missing field as a value
/// (`UD-02`). `None` is unknown, never "unchanged" (`C-T2c′`).
fn opt_bool_field(value: &Json, key: &str) -> Result<Option<bool>> {
    match value.get(key) {
        Some(Json::Bool(flag)) => Ok(Some(*flag)),
        Some(Json::Null) => Ok(None),
        Some(_) => Err(StikkError::environment_msg(format!(
            "prikk's JSON report has `{key}` as neither a boolean nor null"
        ))),
        None => Err(StikkError::environment_msg(format!(
            "prikk's JSON report is missing `{key}`; stikk does not read its absence as a value"
        ))),
    }
}

/// One change's verdict: exactly one of prikk's two legal `authoring`/`refusal` pairs.
fn authoring(change: &Json) -> Result<Authoring> {
    let verdict = change.str_field("authoring")?;
    match (verdict, change.get("refusal")) {
        ("authored", Some(Json::Null)) => Ok(Authoring::Authored),
        ("refused", Some(Json::String(reason))) => Ok(Authoring::Refused(reason.clone())),
        (verdict, refusal) => Err(StikkError::environment_msg(format!(
            "prikk's JSON report has an entry with `authoring` {verdict:?} and `refusal` {refusal:?}; \
             stikk reads only \"authored\" with null, or \"refused\" with a reason"
        ))),
    }
}

/// A queue rule broken: stikk's environment error, naming the rule (RFC 027 B, C1).
fn queue_rule(detail: impl std::fmt::Display) -> StikkError {
    StikkError::environment_msg(format!(
        "prikk's status report breaks a queue rule: {detail}"
    ))
}

/// A field that must be present, as a string or `null`. Unlike `Json::opt_str_field`, **absence is an
/// error**: `status-report-v1` writes every queue field, `null` included, so a missing one is a shape
/// change.
fn nullable_str<'a>(value: &'a Json, key: &str) -> Result<Option<&'a str>> {
    match value.get(key) {
        None => Err(queue_rule(format!("missing field `{key}`"))),
        Some(Json::Null) => Ok(None),
        Some(Json::String(s)) => Ok(Some(s)),
        Some(_) => Err(queue_rule(format!("`{key}` should be a string or null"))),
    }
}

/// As [`nullable_str`], for an integer.
fn nullable_u64(value: &Json, key: &str) -> Result<Option<u64>> {
    match value.get(key) {
        None => Err(queue_rule(format!("missing field `{key}`"))),
        Some(Json::Null) => Ok(None),
        Some(Json::Number(n)) => Ok(Some(*n)),
        Some(_) => Err(queue_rule(format!("`{key}` should be a number or null"))),
    }
}

/// `prikk status --format json` as **Orientation** reads it (`status-report-v1`), prikk ≥
/// [`crate::ORIENTATION_JSON_FROM_MINOR`] (RFC 057 decision 1).
///
/// **The same report the Queue view reads, and a different part of it.** [`queue`] takes
/// `queue.patches`; this takes the rows of RFC 057 F1's table and **ignores `patches`**, so
/// neither reader has to know about the other's fields. `provisional_worktree` is ignored too
/// (decision 4): it is not in Orientation today, and reading it would be a visible change of
/// its own.
///
/// **Every rule here is stikk's, and breaking one is an environment error, never prikk's
/// refusal** (`UD-02`):
///
/// - the schema is checked first;
/// - `queue.target_ref` and `queue.target_ref_status` are read by [`queue_target`], the Queue
///   view's own reader, so the two cannot disagree about what a missing-metadata queue is;
/// - `queue.threshold_status` and its two numbers are read by [`queue_threshold`], likewise,
///   and both vocabularies are **closed**: an unknown word is a shape error;
/// - `trailing_partial_wal_bytes` is a required number, and `heads_main_ref_state` a validated
///   object id or `null`;
/// - `current_branch` is a validated ref name, or `null` for
///   [`stikk_model::CurrentBranch::Unresolved`] carrying **stikk's** sentence (decision 3) --
///   there is no sentinel to carry here, as there is in the prose;
/// - `interrupted_materialization` is `null`, or an object whose `routes` is a non-empty array
///   of non-empty strings, carried verbatim.
///
/// **A missing key is an error, not an absence.** prikk writes every key of this report, with
/// `null` where the prose would omit a line (F1, measured in all five states), so a key that is
/// not there means stikk is reading a report it does not know.
///
/// # Errors
/// [`StikkError::Environment`] naming the broken rule or the missing field.
pub(super) fn orientation(text: &str) -> Result<Orientation> {
    let value = report(text, STATUS_SCHEMA)?;
    let queue = match value.get("queue") {
        Some(queue @ Json::Object(_)) => queue,
        Some(_) => return Err(status_rule("`queue` should be an object")),
        None => return Err(status_rule("missing field `queue`")),
    };
    let queued_patches = queue.u64_field("count")?;
    // **The Queue view's own readers**, so one report cannot mean two things (RFC 057 §2).
    let queued_target = match queue_target(queue)? {
        QueueTarget::Ref(name) => Some(name),
        // Both missing-metadata forms map to `None`, exactly as the prose path maps prikk's two
        // sentinels: Orientation names a ref it can trust, or none.
        QueueTarget::MissingMetadata
        | QueueTarget::MalformedMetadata
        | QueueTarget::NotReported => None,
    };
    let active_patch_warning =
        queue_threshold(queue, queued_patches)?.and_then(|threshold| match threshold.status {
            ThresholdStatus::None => None,
            ThresholdStatus::Warn => Some(crate::ActivePatchWarning::Threshold {
                blocking: false,
                count: queued_patches,
                threshold: threshold.warn,
            }),
            ThresholdStatus::HardLimit => Some(crate::ActivePatchWarning::Threshold {
                blocking: true,
                count: queued_patches,
                threshold: threshold.hard_limit,
            }),
        });
    Ok(Orientation {
        queued_patches,
        queued_target,
        main_ref_state: opt_object_id_field(&value, "heads_main_ref_state")?
            .map(ToString::to_string),
        trailing_partial_wal_bytes: value.u64_field("trailing_partial_wal_bytes")?,
        active_patch_warning,
        current_branch: json_current_branch(&value)?,
        interrupted_materialization: interrupted_routes(&value)?,
    })
}

/// `current_branch`: a validated ref name, or `null` (RFC 057 decision 3).
///
/// **`null` carries stikk's sentence, not prikk's.** The prose prints a sentinel
/// (`<unresolved; run `prikk doctor`>`) which the prose path carries verbatim; the JSON prints
/// nothing but `null`, so there is nothing to carry and the words are stikk's.
fn json_current_branch(value: &Json) -> Result<CurrentBranch> {
    match nullable_str(value, "current_branch")? {
        None => Ok(CurrentBranch::Unresolved(
            CURRENT_BRANCH_UNRESOLVED_JSON.to_string(),
        )),
        Some(name) => RefName::parse(name)
            .map(CurrentBranch::Branch)
            .map_err(|_| {
                status_rule(format!(
                    "has a `current_branch` that is not a ref name: {name:?}"
                ))
            }),
    }
}

/// **stikk's own words** for `current_branch: null` (RFC 057 decision 3).
const CURRENT_BRANCH_UNRESOLVED_JSON: &str = "unresolved \u{2014} `prikk doctor` can say why";

/// `interrupted_materialization`: `null`, or an object whose `routes` is a non-empty array of
/// non-empty strings (RFC 057 F1, from prikk's `print_status_json`).
///
/// **The routes are commands, carried verbatim.** An empty list would say *"a checkout stopped
/// part-way, and here is nothing to do about it"*, which is worse than either answer, so it is
/// a shape error.
fn interrupted_routes(value: &Json) -> Result<Option<Vec<String>>> {
    let field = match value.get("interrupted_materialization") {
        None => return Err(status_rule("missing field `interrupted_materialization`")),
        Some(Json::Null) => return Ok(None),
        Some(field @ Json::Object(_)) => field,
        Some(_) => {
            return Err(status_rule(
                "`interrupted_materialization` should be an object or null",
            ));
        }
    };
    let routes = field.array_field("routes")?;
    if routes.is_empty() {
        return Err(status_rule(
            "`interrupted_materialization.routes` is empty, so prikk named no way out",
        ));
    }
    routes
        .iter()
        .map(|route| match route {
            Json::String(route) if !route.trim().is_empty() => Ok(route.clone()),
            _ => Err(status_rule(
                "every `interrupted_materialization.routes` entry should be a non-empty string",
            )),
        })
        .collect::<Result<Vec<_>>>()
        .map(Some)
}

/// A broken rule in `status-report-v1`, as Orientation reads it.
fn status_rule(detail: impl std::fmt::Display) -> StikkError {
    StikkError::environment_msg(format!("prikk's status report {detail}"))
}

/// `prikk status --format json`'s `queue` (`status-report-v1`), prikk ≥ 0.39 (RFC 028 decision 1).
///
/// **Every rule here is stikk's, and breaking one is an environment error, never prikk's refusal**:
/// - the schema is checked first;
/// - `count` equals the patches listed;
/// - `target_ref` parses as a ref name when present, and `target_ref_status` is `null` beside it; without
///   one, the status is `null`, `missing-metadata` or `malformed-metadata`;
/// - `threshold_status` is `null` exactly when the queue is empty, and `warn_threshold`/`hard_limit` with
///   it; otherwise the status is `none`, `warn` or `hard-limit`;
/// - `patch_id` parses as an object id;
/// - each path object carries exactly one of `path` and `unresolved_node_id`;
/// - `rename-path` carries `author_key_id`;
/// - **the message, by version**: at ≥ 0.42 the field is present, as `null` or a string; below 0.42 it is
///   absent. A message present below 0.42 is a shape stikk has not seen there, and refuses too.
///
/// `prikk_minor` is passed in for the message rule, as `parse::orientation` takes it for `current branch:`.
///
/// # Errors
/// [`StikkError::Environment`] naming the broken rule or missing field.
pub(super) fn queue(text: &str, prikk_minor: u32) -> Result<Queue> {
    let value = report(text, STATUS_SCHEMA)?;
    let queue = match value.get("queue") {
        Some(queue @ Json::Object(_)) => queue,
        Some(_) => return Err(queue_rule("`queue` should be an object")),
        None => return Err(queue_rule("missing field `queue`")),
    };
    let count = queue.u64_field("count")?;
    let listed = queue.array_field("patches")?;
    if u64::try_from(listed.len()).ok() != Some(count) {
        return Err(queue_rule(format!(
            "`count` is {count} but {} patch(es) are listed",
            listed.len()
        )));
    }
    let target = queue_target(queue)?;
    let threshold = queue_threshold(queue, count)?;
    let patches = listed
        .iter()
        .map(|patch| queued_patch(patch, prikk_minor))
        .collect::<Result<Vec<_>>>()?;
    Ok(Queue {
        count,
        target,
        threshold,
        patches,
        already_sealed_in: already_sealed(queue, prikk_minor)?,
    })
}

/// `queue.already_sealed`, from prikk ≥ [`crate::ALREADY_SEALED_FROM_MINOR`] (RFC 063 F8,
/// decision 9).
///
/// **Required at or above the band, and `null` is a value there** — prikk writes the key for every
/// queue, so a missing one is a shape stikk has not measured rather than "no block" (`UD-02`).
/// Below the band the field is **not looked for**: at 0.57 and earlier the state it describes made
/// `status --format json` exit 1, so there is no report to read it from.
///
/// An object must carry a `block_id` that is a real object id. `route` is prikk's own next step and
/// is deliberately not read: it names `prikk seal --allow-no-audit`, which is stikk's own Seal.
fn already_sealed(queue: &Json, prikk_minor: u32) -> Result<Option<String>> {
    if prikk_minor < crate::ALREADY_SEALED_FROM_MINOR {
        return Ok(None);
    }
    match queue.get("already_sealed") {
        None => Err(queue_rule(format!(
            "missing field `already_sealed`, which prikk reports from 0.{}",
            crate::ALREADY_SEALED_FROM_MINOR
        ))),
        Some(Json::Null) => Ok(None),
        Some(already @ Json::Object(_)) => {
            Ok(Some(object_id_field(already, "block_id")?.to_string()))
        }
        Some(_) => Err(queue_rule(
            "`already_sealed` should be an object or null".to_string(),
        )),
    }
}

fn queue_target(queue: &Json) -> Result<QueueTarget> {
    let target = nullable_str(queue, "target_ref")?;
    let status = nullable_str(queue, "target_ref_status")?;
    match (target, status) {
        (Some(_), None) => Ok(QueueTarget::Ref(
            ref_name_field(queue, "target_ref")?.to_string(),
        )),
        (None, Some("missing-metadata")) => Ok(QueueTarget::MissingMetadata),
        (None, Some("malformed-metadata")) => Ok(QueueTarget::MalformedMetadata),
        (None, None) => Ok(QueueTarget::NotReported),
        (_, Some(other @ ("missing-metadata" | "malformed-metadata"))) => Err(queue_rule(format!(
            "`target_ref` names a ref beside `target_ref_status: {other:?}`"
        ))),
        (_, Some(other)) => Err(queue_rule(format!(
            "`target_ref_status` is {other:?}, which is not null, \"missing-metadata\" or \
             \"malformed-metadata\""
        ))),
    }
}

fn queue_threshold(queue: &Json, count: u64) -> Result<Option<QueueThreshold>> {
    let status = nullable_str(queue, "threshold_status")?;
    let warn = nullable_u64(queue, "warn_threshold")?;
    let hard_limit = nullable_u64(queue, "hard_limit")?;
    match (count, status, warn, hard_limit) {
        (0, None, None, None) => Ok(None),
        (1.., Some(status), Some(warn), Some(hard_limit)) => {
            let status = match status {
                "none" => ThresholdStatus::None,
                "warn" => ThresholdStatus::Warn,
                "hard-limit" => ThresholdStatus::HardLimit,
                other => {
                    return Err(queue_rule(format!(
                        "`threshold_status` is {other:?}, which is not \"none\", \"warn\" or \
                         \"hard-limit\""
                    )));
                }
            };
            Ok(Some(QueueThreshold {
                status,
                warn,
                hard_limit,
            }))
        }
        _ => Err(queue_rule(format!(
            "`threshold_status`, `warn_threshold` and `hard_limit` must all be null exactly when the \
             queue is empty, but `count` is {count} and they are {status:?}, {warn:?}, {hard_limit:?}"
        ))),
    }
}

fn queued_patch(patch: &Json, prikk_minor: u32) -> Result<QueuedPatch> {
    let patch_id = object_id_field(patch, "patch_id")?.to_string();
    let reports_messages = prikk_minor >= QUEUED_MESSAGE_FROM_MINOR;
    let message = match (patch.get("message"), reports_messages) {
        (None, false) => QueuedMessage::NotReported,
        (Some(Json::Null), true) => QueuedMessage::None,
        (Some(Json::String(text)), true) => QueuedMessage::Text(text.clone()),
        (None, true) => {
            return Err(queue_rule(format!(
                "patch {patch_id} has no `message` field, which prikk \
                 0.{QUEUED_MESSAGE_FROM_MINOR} and later always write (this is 0.{prikk_minor})"
            )));
        }
        (Some(_), false) => {
            return Err(queue_rule(format!(
                "patch {patch_id} carries a `message` field, which prikk 0.{prikk_minor} does not \
                 write — a shape stikk has not seen at this version"
            )));
        }
        (Some(_), true) => {
            return Err(queue_rule(format!(
                "patch {patch_id}'s `message` should be a string or null"
            )));
        }
    };
    let operations = patch
        .array_field("operations")?
        .iter()
        .map(queued_operation)
        .collect::<Result<Vec<_>>>()?;
    let author = queued_author(patch, &patch_id, prikk_minor)?;
    Ok(QueuedPatch {
        patch_id,
        message,
        operations,
        author,
    })
}

/// **What prikk says about one queued patch's author signature** (RFC 090 decision 3), read only at
/// and above [`version::PATCH_AUTHOR_FROM_MINOR`].
///
/// **Required there, and `null` is one of its values.** The field is written for every queued patch
/// from 0.60 (measured at 0.60 and every later binary on this machine, `evidence/band.txt`), so a
/// report at that band without it is a report stikk does not understand -- and read as absent it
/// would say *no author key*, which is a claim about the patch.
///
/// # Errors
/// A queue-rule error naming the patch, for a missing field, an `author` that is neither an object
/// nor `null`, a missing `outcome`, or **a word outside prikk's closed set**, escaped. The last is
/// the same rule an unknown `authoring` already meets: this read feeds the seal's own count.
fn queued_author(patch: &Json, patch_id: &str, prikk_minor: u32) -> Result<crate::QueuedAuthor> {
    if prikk_minor < crate::version::PATCH_AUTHOR_FROM_MINOR {
        // **Not looked for below the band**, and if prikk wrote one anyway it is not read: the
        // band is what stikk has measured, and a field from an unmeasured version is not evidence.
        return Ok(crate::QueuedAuthor::NotReported);
    }
    match patch.get("author") {
        None => Err(queue_rule(format!(
            "patch {patch_id} carries no `author`, which prikk 0.{} and later always write (this \
             is 0.{prikk_minor})",
            crate::version::PATCH_AUTHOR_FROM_MINOR
        ))),
        Some(Json::Null) => Ok(crate::QueuedAuthor::NoKey),
        Some(author @ Json::Object(_)) => {
            let word = author.str_field("outcome")?;
            crate::AuthorOutcome::parse(word)
                .map(crate::QueuedAuthor::Outcome)
                .ok_or_else(|| {
                    queue_rule(format!(
                        "patch {patch_id}'s author `outcome` is {}, which is not one of prikk's \
                         five: \"sound\", \"unverifiable\", \"invalid\", \"unreadable\", \
                         \"retired\"",
                        crate::escape::quoted(word)
                    ))
                })
        }
        Some(_) => Err(queue_rule(format!(
            "patch {patch_id}'s `author` is neither an object nor null"
        ))),
    }
}

fn queued_operation(operation: &Json) -> Result<QueuedOperation> {
    let kind = operation.str_field("kind")?.to_string();
    let paths = operation
        .array_field("paths")?
        .iter()
        .map(queued_path)
        .collect::<Result<Vec<_>>>()?;
    let author_key_id = operation
        .opt_str_field("author_key_id")?
        .map(str::to_string);
    // prikk cannot construct a rename without its asserting author (RFC 028 F1).
    if kind == "rename-path" && author_key_id.is_none() {
        return Err(queue_rule(
            "a `rename-path` operation carries no `author_key_id`",
        ));
    }
    Ok(QueuedOperation {
        kind,
        paths,
        author_key_id,
    })
}

fn queued_path(path: &Json) -> Result<QueuedPath> {
    match (path.get("path"), path.get("unresolved_node_id")) {
        (Some(Json::String(path)), None) => Ok(QueuedPath::Path(path.clone())),
        (None, Some(Json::String(node))) => Ok(QueuedPath::UnresolvedNode(node.clone())),
        _ => Err(queue_rule(
            "a path object must carry exactly one of `path` and `unresolved_node_id`, as a string",
        )),
    }
}

/// A `show-report-v1` rule broken: stikk's environment error, naming the rule (RFC 035 §3).
fn show_rule(detail: impl std::fmt::Display) -> StikkError {
    StikkError::environment_msg(format!("prikk's show report breaks a rule: {detail}"))
}

/// `prikk show <block-id|patch-id> --format json` (`show-report-v1`), prikk ≥ 0.39 (RFC 035 decision 1).
///
/// **Measured at 0.46.0 and 0.51.0, identical at both** (RFC 035 §2; re-measured at 0.51.0 when this
/// reader was written). Every rule below is stikk's, and breaking one is an environment error, never
/// prikk's refusal:
/// - the schema is checked first;
/// - `patch_id` parses as an object id, and `queued` is a boolean — **prikk's word**, never inferred
///   from which id stikk asked with (§5 trap 5);
/// - each `paths[]` element carries **exactly one** of `path` and `unresolved_node_id`. Neither, or
///   both, is an error. **Never keyed on a field's absence** (trap 2): prikk 0.47 started writing a
///   `path` where there had been none, and filed it as `### Changed`;
/// - content is read **per operation kind**, in §2's measured shape, and `content.kind` must agree with
///   the operation's own `kind` (measured equal for all six kinds at both versions) — a disagreement is
///   a shape stikk has not seen, not a tie to break;
/// - **a kind stikk does not know is kept, not refused** (§3 rule 3): its content is
///   [`OperationContent::Unrendered`], its kind word and raw fields survive, and the report reads fine;
/// - **a `content`/`preimage` whose own `kind` is not one stikk knows is named, not dropped**
///   ([`FileContent::Unrendered`]; §3 rule 5) — it is not an error and not empty (`C-T2c′`);
/// - order is prikk's, for the patches and for their operations (§3 rule 7).
///
/// # Errors
/// [`StikkError::Environment`] naming the broken rule or missing field.
pub(super) fn show(text: &str) -> Result<Vec<ShownPatch>> {
    let value = report(text, SHOW_SCHEMA)?;
    value
        .array_field("patches")?
        .iter()
        .map(shown_patch)
        .collect()
}

fn shown_patch(patch: &Json) -> Result<ShownPatch> {
    let patch_id = object_id_field(patch, "patch_id")?.to_string();
    let queued = patch.bool_field("queued")?;
    let operations = patch
        .array_field("operations")?
        .iter()
        .map(patch_operation)
        .collect::<Result<Vec<_>>>()?;
    Ok(ShownPatch {
        patch_id,
        queued,
        operations,
    })
}

fn patch_operation(operation: &Json) -> Result<PatchOperation> {
    let kind = operation.str_field("kind")?.to_string();
    let paths = operation
        .array_field("paths")?
        .iter()
        .map(queued_path)
        .collect::<Result<Vec<_>>>()?;
    let content = operation_content(operation, &kind)?;
    Ok(PatchOperation {
        kind,
        paths,
        content,
        raw: operation.render(),
    })
}

/// The content for one operation, by prikk's kind word.
///
/// **An unknown kind returns before `content` is looked at at all.** It is not merely unread: prikk may
/// pair a future kind with a shape stikk has never seen, and refusing it would turn a report stikk
/// could still show most of into no report (§3 rule 3).
fn operation_content(operation: &Json, kind: &str) -> Result<OperationContent> {
    const KNOWN: [&str; 6] = [
        "edit-text",
        "create-file",
        "delete-node",
        "replace-binary",
        "change-perm",
        "rename-path",
    ];
    if !KNOWN.contains(&kind) {
        return Ok(OperationContent::Unrendered);
    }
    let content = match operation.get("content") {
        Some(content @ Json::Object(_)) => content,
        Some(other) => {
            return Err(show_rule(format!(
                "a `{kind}` operation's `content` should be an object, got {other:?}"
            )));
        }
        None => {
            return Err(show_rule(format!(
                "a `{kind}` operation carries no `content`, which prikk writes for every kind stikk \
                 reads (measured at 0.46.0 and 0.51.0)"
            )));
        }
    };
    // prikk tags the content object with the operation's own kind. Held equal rather than ignored: the
    // two disagreeing would mean stikk is reading one operation's content under another's name.
    let tag = content.str_field("kind")?;
    if tag != kind {
        return Err(show_rule(format!(
            "a `{kind}` operation's `content` is tagged `{tag}`"
        )));
    }
    match kind {
        "edit-text" => Ok(OperationContent::TextEdit {
            old_span: content.str_field("old_span_text")?.to_string(),
            replacement: content.str_field("replacement_text")?.to_string(),
        }),
        "create-file" => Ok(OperationContent::FileCreated {
            content: file_content(content, "content")?,
            mode: content.u64_field("mode")?,
        }),
        "delete-node" => {
            let preimage = match content.get("preimage") {
                Some(preimage @ Json::Object(_)) => preimage,
                _ => {
                    return Err(show_rule(
                        "a `delete-node` operation has no `preimage` object",
                    ));
                }
            };
            Ok(OperationContent::NodeDeleted {
                node_kind: preimage.str_field("kind")?.to_string(),
                content: file_content(preimage, "content")?,
            })
        }
        "replace-binary" => Ok(OperationContent::BinaryReplaced {
            old: binary_blob(content, "old")?,
            new: binary_blob(content, "new")?,
        }),
        "change-perm" => Ok(OperationContent::PermChanged {
            old_mode: content.u64_field("old_mode")?,
            new_mode: content.u64_field("new_mode")?,
        }),
        // `KNOWN`'s last member; kept exhaustive rather than `_` so adding a kind to `KNOWN` without a
        // reader for it fails to compile instead of silently becoming `Unrendered`.
        "rename-path" => {
            let author_key_ids = content
                .array_field("author_key_ids")?
                .iter()
                .map(|id| match id {
                    Json::String(id) => Ok(id.clone()),
                    other => Err(show_rule(format!(
                        "`author_key_ids` should hold strings, got {other:?}"
                    ))),
                })
                .collect::<Result<Vec<_>>>()?;
            Ok(OperationContent::PathRenamed {
                author_key_id: content.str_field("author_key_id")?.to_string(),
                author_key_ids,
            })
        }
        other => Err(show_rule(format!(
            "stikk names `{other}` a kind it reads but has no reader for it — a stikk defect, not a \
             report defect"
        ))),
    }
}

/// A content object at `key`, read by **its own** `kind` (RFC 035 §3 rule 5).
///
/// **All three of prikk's kinds are read** (review v1 §2.4), each strictly: `text` carries its text,
/// `binary` carries an object id and a size — the same two facts `replace-binary` carries, read by the
/// same function — and `unavailable` carries the blob id prikk does not hold. §2's table named only
/// `text` because the measurement behind it created only text files; `binary` is any image in a
/// repository, and arrived as "no content to show" until this was fixed.
///
/// A kind beyond those three is still carried as a word, which is what rule 5 exists for.
fn file_content(value: &Json, key: &str) -> Result<FileContent> {
    let content = match value.get(key) {
        Some(content @ Json::Object(_)) => content,
        Some(other) => {
            return Err(show_rule(format!(
                "`{key}` should be an object, got {other:?}"
            )));
        }
        None => return Err(show_rule(format!("missing field `{key}`"))),
    };
    match content.str_field("kind")? {
        "text" => Ok(FileContent::Text(content.str_field("text")?.to_string())),
        "binary" => Ok(FileContent::Binary(BinaryBlob {
            blob_id: object_id_field(content, "blob_id")?.to_string(),
            size: content.u64_field("size")?,
        })),
        "unavailable" => Ok(FileContent::Unavailable(
            object_id_field(content, "blob_id")?.to_string(),
        )),
        other => Ok(FileContent::Unrendered(other.to_string())),
    }
}

/// One blob, by identity and size. **The `{kind: "binary", blob_id, size}` shape is the same wherever
/// prikk writes it** — `replace-binary`'s `old`/`new`, and a `create-file` or `delete-node` of a binary
/// file (measured at 0.51.0) — so one set of rules reads all of them. `file_content` reads the same two
/// fields directly, because there the `kind` tag has already been matched.
fn binary_blob(content: &Json, key: &str) -> Result<BinaryBlob> {
    let blob = match content.get(key) {
        Some(blob @ Json::Object(_)) => blob,
        _ => return Err(show_rule(format!("`{key}` should be an object"))),
    };
    let kind = blob.str_field("kind")?;
    if kind != "binary" {
        return Err(show_rule(format!(
            "`{key}` is tagged `{kind}` where `replace-binary` reports `binary`"
        )));
    }
    Ok(BinaryBlob {
        blob_id: object_id_field(blob, "blob_id")?.to_string(),
        size: blob.u64_field("size")?,
    })
}

/// A rule this reader enforces, broken. An **environment** error, like every other shape rule here:
/// prikk answered, and the answer was not the shape this stikk knows.
fn bundle_rule(detail: impl std::fmt::Display) -> StikkError {
    StikkError::environment_msg(format!(
        "prikk's bundle preview is not the shape stikk reads: {detail}"
    ))
}

/// A field that must be present, as a string or `null` — the bundle reader's own, so its errors
/// name the report a reader is looking at.
fn bundle_nullable_str<'a>(value: &'a Json, key: &str) -> Result<Option<&'a str>> {
    match value.get(key) {
        None => Err(bundle_rule(format!("missing field `{key}`"))),
        Some(Json::Null) => Ok(None),
        Some(Json::String(s)) => Ok(Some(s)),
        Some(_) => Err(bundle_rule(format!("`{key}` should be a string or null"))),
    }
}

/// As [`bundle_nullable_str`], for an integer.
fn bundle_nullable_u64(value: &Json, key: &str) -> Result<Option<u64>> {
    match value.get(key) {
        None => Err(bundle_rule(format!("missing field `{key}`"))),
        Some(Json::Null) => Ok(None),
        Some(Json::Number(n)) => Ok(Some(*n)),
        Some(_) => Err(bundle_rule(format!("`{key}` should be a number or null"))),
    }
}

/// One `effects` row.
fn bundle_effect(entry: &Json) -> Result<BundleEffect> {
    let path = entry.str_field("path")?;
    if path.is_empty() {
        return Err(bundle_rule("an effect's `path` is empty"));
    }
    let word = entry.str_field("kind")?;
    let kind = EffectKind::parse(word).ok_or_else(|| {
        bundle_rule(format!(
            "an effect is `{word}`, which is not one of prikk's four kinds (created, deleted, \
             edited, permission-changed) — stikk does not guess at a kind it does not know"
        ))
    })?;
    Ok(BundleEffect {
        path: path.to_string(),
        kind,
        current_bytes: bundle_nullable_u64(entry, "current_bytes")?,
        after_bytes: bundle_nullable_u64(entry, "after_bytes")?,
    })
}

/// `prikk bundle preview --format json` (`bundle-preview-v1`), prikk ≥ 0.53 (RFC 050 decision 1).
///
/// **Every enumerated value is closed** (`UD-02`): `connectivity`, `conflict` and each effect's
/// `kind` are prikk's own vocabularies, and a word outside one means stikk misread prikk. Refusing
/// is the only safe answer — the sentence stikk would otherwise draw about the bundle would be
/// about the wrong thing.
///
/// **`conflict` is nullable and the absence is carried, not invented** (measured at 0.53):
/// `already-included` and `does-not-connect` report `null`, where there is nothing to apply, and
/// `no-local-history` reports `applies-cleanly`. Folding `null` into a fourth word would make
/// stikk claim prikk said something it did not.
///
/// `sealed_by_note` and `rename_note` are prikk's own sentences, carried verbatim; the ref names
/// are validated at this boundary like every other (`INV-9`).
///
/// # Errors
/// [`StikkError::Environment`] if the text is not JSON, announces another schema, is missing a
/// field this shape requires, or carries a word outside one of the three vocabularies.
pub(super) fn bundle_preview(text: &str, prikk_minor: u32) -> Result<BundlePreviewRead> {
    let value = report(text, BUNDLE_PREVIEW_SCHEMA)?;
    let word = value.str_field("connectivity")?;
    let connectivity = Connectivity::parse(word).ok_or_else(|| {
        bundle_rule(format!(
            "`connectivity` is `{word}`, which is not one of prikk's five (no-local-history, \
             does-not-connect, already-included, fast-forward, diverged) — stikk does not guess \
             at a connectivity it does not know"
        ))
    })?;
    let conflict = match bundle_nullable_str(&value, "conflict")? {
        None => None,
        Some(word) => Some(BundleConflict::parse(word).ok_or_else(|| {
            bundle_rule(format!(
                "`conflict` is `{word}`, which is not one of prikk's three (applies-cleanly, \
                 conflict, undetermined) — stikk does not guess at an answer it does not know"
            ))
        })?),
    };
    let mut effects = Vec::new();
    for entry in value.array_field("effects")? {
        effects.push(bundle_effect(entry)?);
    }
    let mut sealed_by = Vec::new();
    match value.get("sealed_by") {
        Some(Json::Array(ids)) => {
            for id in ids {
                match id {
                    Json::String(id) => sealed_by.push(id.clone()),
                    _ => return Err(bundle_rule("`sealed_by` should hold strings")),
                }
            }
        }
        _ => return Err(bundle_rule("missing field `sealed_by`")),
    }
    Ok(BundlePreviewRead {
        bundle_ref: ref_name_field(&value, "bundle_ref")?.to_string(),
        local_ref: ref_name_field(&value, "local_ref")?.to_string(),
        connectivity,
        conflict,
        conflict_detail: bundle_nullable_str(&value, "conflict_detail")?.map(str::to_string),
        sealed_by,
        sealed_by_note: value.str_field("sealed_by_note")?.to_string(),
        seal_outcomes: seal_outcomes(&value, prikk_minor)?,
        import_refusals: import_refusals(&value, prikk_minor)?,
        effects,
        rename_note: value.str_field("rename_note")?.to_string(),
    })
}

/// `sealed_by_signatures[]` (prikk ≥ [`crate::SEAL_OUTCOMES_FROM_MINOR`]; RFC 063 F6, §D1–D3).
///
/// **Required at the band, and `None` below it.** prikk writes the field for every preview from
/// 0.56, so a missing one is a shape stikk has not measured — not *"nothing was checked"*. The
/// difference decides whether the card says prikk checked each seal or says it cannot.
///
/// An outcome word stikk does not know is a shape error, as everywhere in this reader: a verdict
/// invented here would decide whether a reader is warned that a seal may be forged.
fn seal_outcomes(value: &Json, prikk_minor: u32) -> Result<Option<Vec<SealOutcome>>> {
    if prikk_minor < crate::SEAL_OUTCOMES_FROM_MINOR {
        return Ok(None);
    }
    let Some(entries) = value.get("sealed_by_signatures") else {
        return Err(bundle_rule(format!(
            "missing field `sealed_by_signatures`, which prikk reports from 0.{}",
            crate::SEAL_OUTCOMES_FROM_MINOR
        )));
    };
    let Json::Array(entries) = entries else {
        return Err(bundle_rule("`sealed_by_signatures` should be an array"));
    };
    let mut out = Vec::with_capacity(entries.len());
    for entry in entries {
        let key_id = entry.str_field("key_id")?.to_string();
        let word = entry.str_field("outcome")?;
        let outcome = SealVerdict::parse(word).ok_or_else(|| {
            bundle_rule(format!(
                "`outcome` is `{word}`, which is not one of prikk's three (sound, unverifiable, \
                 invalid) — stikk does not guess at a verdict on a signature"
            ))
        })?;
        out.push(SealOutcome { key_id, outcome });
    }
    Ok(Some(out))
}

/// `import_refusals[]` (prikk ≥ [`crate::IMPORT_REFUSALS_FROM_MINOR`]; RFC 063 F6, §D1).
///
/// **Not read at 0.57, where the list is partial** — a list that is sometimes complete would make
/// an empty one mean two different things. At the band it is required, and `id` and `message` are
/// the only fields read: stikk keys on the id and shows the message verbatim.
fn import_refusals(value: &Json, prikk_minor: u32) -> Result<Option<Vec<ImportRefusal>>> {
    if prikk_minor < crate::IMPORT_REFUSALS_FROM_MINOR {
        return Ok(None);
    }
    let Some(entries) = value.get("import_refusals") else {
        return Err(bundle_rule(format!(
            "missing field `import_refusals`, which prikk reports in full from 0.{}",
            crate::IMPORT_REFUSALS_FROM_MINOR
        )));
    };
    let Json::Array(entries) = entries else {
        return Err(bundle_rule("`import_refusals` should be an array"));
    };
    let mut out = Vec::with_capacity(entries.len());
    for entry in entries {
        out.push(ImportRefusal {
            id: entry.str_field("id")?.to_string(),
            message: entry.str_field("message")?.to_string(),
        });
    }
    Ok(Some(out))
}

fn files_rule(detail: impl std::fmt::Display) -> StikkError {
    StikkError::environment_msg(format!(
        "prikk's report is not the shape stikk reads: {detail}"
    ))
}

/// `prikk cat --path <p> --ref <block> --format json` (`path-content-v1`), prikk ≥ 0.54
/// (RFC 053 decision 1).
///
/// **Four fields, each required.** A missing one, or one of the wrong type, is a shape error and
/// not a default (`UD-02`): a `size` stikk invented would go onto a card as a fact, and a `mode`
/// it invented would decide whether the reader is warned that the copy loses its execute bit.
///
/// `kind` and `encoding` are carried as prikk's own words rather than parsed into a vocabulary:
/// nothing in this increment branches on them, and a closed enum would refuse a report stikk has
/// no reason to refuse.
///
/// # Errors
/// [`StikkError::Environment`] if the text is not JSON, announces another schema, or is missing a
/// field this shape requires.
pub(super) fn path_content(text: &str) -> Result<FileMeta> {
    let value = report(text, PATH_CONTENT_SCHEMA)?;
    Ok(FileMeta {
        kind: value.str_field("kind")?.to_string(),
        encoding: value.str_field("encoding")?.to_string(),
        mode: u32::try_from(value.u64_field("mode")?)
            .map_err(|_| files_rule("`mode` does not fit a u32"))?,
        size: value.u64_field("size")?,
    })
}

/// `prikk extract [--plan-only] --format json` (`extract-report-v1`), prikk ≥ 0.54
/// (RFC 053 decision 1).
///
/// **The fields stikk reads, and no more.** prikk also reports `extract_repository`, `point`,
/// `point_kind` and `claim_parent_block_id`; stikk already knows the first three — it chose the
/// repository and the point — and reading them back would be stikk checking prikk against
/// stikk's own argument rather than learning anything. Each field below is required.
///
/// # Errors
/// [`StikkError::Environment`] if the text is not JSON, announces another schema, or is missing a
/// field this shape requires.
pub(super) fn extract_report(text: &str) -> Result<ExtractReport> {
    let value = report(text, EXTRACT_REPORT_SCHEMA)?;
    Ok(ExtractReport {
        target_block_id: object_id_field(&value, "target_block_id")?.to_string(),
        provisional: value.bool_field("provisional")?,
        written: value.bool_field("written")?,
        file_count: value.u64_field("file_count")?,
        total_bytes: value.u64_field("total_bytes")?,
        largest_file_bytes: value.u64_field("largest_file_bytes")?,
    })
}

/// prikk's `refusal-v1` document, if `text` is one — **recognized by `schema_version` alone**
/// (RFC 053 decision 1, §7 trap 4).
///
/// Returns prikk's `message`, verbatim, for a caller to carry into a refusal. `None` where the
/// text is not JSON or announces another schema, which is how a caller tells a refusal document
/// apart from ordinary stderr prose without reading either.
///
/// **A `refusal-v1` with no `message` is a shape error, not a `None`**: answering `None` there
/// would send the caller on to parse the same text as a report, and the refusal would be lost.
///
/// # Errors
/// [`StikkError::Environment`] if the text announces `refusal-v1` and has no string `message`.
pub(super) fn refusal_message(text: &str) -> Result<Option<String>> {
    let Ok(value) = json::parse(text) else {
        return Ok(None);
    };
    if value.str_field("schema_version").ok() != Some(REFUSAL_SCHEMA) {
        return Ok(None);
    }
    Ok(Some(
        value
            .str_field("message")
            .map_err(|_| files_rule("a `refusal-v1` document with no string `message`"))?
            .to_string(),
    ))
}

/// `prikk trust maintainer add --format json`'s success document (`trust-add-v1`), prikk ≥
/// [`crate::TRUST_ADD_JSON_FROM_MINOR`] (RFC 063 F7, measured in §E0).
///
/// **All four fields are required.** `adopted_count` reaches the result screen as a number, and a
/// count stikk invented would tell the reader how many keys their repository trusts (`UD-02`).
pub(super) fn trust_added(text: &str) -> Result<TrustAdded> {
    let value = report(text, TRUST_ADD_SCHEMA)?;
    Ok(TrustAdded {
        key_id: value.str_field("key_id")?.to_string(),
        public_key: value.str_field("public_key")?.to_string(),
        newly_added: value.bool_field("newly_added")?,
        adopted_count: value.u64_field("adopted_count")?,
    })
}

/// A `refusal-v1` document's **id and message**, for a caller that routes by the id (RFC 063 F7).
///
/// `None` when stdout is not a refusal document at all — then the caller falls through to the
/// classifier, exactly as [`refusal_message`]'s callers do.
pub(super) fn refusal_id_and_message(text: &str) -> Result<Option<(String, String)>> {
    let Ok(value) = json::parse(text) else {
        return Ok(None);
    };
    if value.str_field("schema_version").ok() != Some(REFUSAL_SCHEMA) {
        return Ok(None);
    }
    let id = value
        .str_field("refusal")
        .map_err(|_| trust_rule("a `refusal-v1` document with no string `refusal` id"))?
        .to_string();
    let message = value
        .str_field("message")
        .map_err(|_| trust_rule("a `refusal-v1` document with no string `message`"))?
        .to_string();
    Ok(Some((id, message)))
}

/// A rule the trust readers enforce, broken — an **environment** error, as everywhere here.
fn trust_rule(detail: impl std::fmt::Display) -> StikkError {
    StikkError::environment_msg(format!(
        "prikk's trust report is not the shape stikk reads: {detail}"
    ))
}

/// `prikk trust maintainer list --format json` (`trust-list-v1`), prikk ≥ 0.54
/// (RFC 054 decision 1).
///
/// **Order is prikk's**, and kept: it is adoption order, which is the only order prikk offers and
/// the one a reader comparing two repositories' lists would expect. **An empty `keys` is a
/// list**, not a missing field and not an error — a repository made with `init` alone has adopted
/// nothing.
///
/// Both fields are required of every entry. A key with no `public_key` could not be compared with
/// `key status`'s, which is the whole of how a row is marked *yours*.
///
/// **And prikk's defect, where prikk says there is one** (prikk ≥ 0.61, RFC 077 decision 2).
/// `defect` and `defect_message` are *always written* at 0.61 and **absent below it**, and absent
/// is the same as `null` — nothing to say — so the reader needs no version band, exactly as the
/// verify report's two 0.60 arrays do not. The pair is read together: **a defect with no sentence,
/// or a sentence with no defect, is an environment error**, because the row stikk draws is the
/// sentence and the id alone would leave the reader a defect nobody worded.
///
/// # Errors
/// [`StikkError::Environment`] if the text is not JSON, announces another schema, is missing a
/// field this shape requires, or carries one of `defect` and `defect_message` without the other.
pub(super) fn trust_list(text: &str) -> Result<Vec<TrustedKey>> {
    let value = report(text, TRUST_LIST_SCHEMA)?;
    let mut keys = Vec::new();
    for entry in value.array_field("keys")? {
        let key_id = entry.str_field("key_id")?.to_string();
        let defect = entry.opt_str_field("defect")?.map(ToString::to_string);
        let defect_message = entry
            .opt_str_field("defect_message")?
            .map(ToString::to_string);
        if defect.is_some() != defect_message.is_some() {
            let which = if defect.is_some() {
                "a defect and no sentence for it"
            } else {
                "a sentence for a defect it does not name"
            };
            return Err(trust_rule(format!(
                "marks the key `{key_id}` with {which}. prikk writes the two together, and \
                 stikk shows the sentence"
            )));
        }
        keys.push(TrustedKey {
            key_id,
            public_key: entry.str_field("public_key")?.to_string(),
            defect,
            defect_message,
        });
    }
    Ok(keys)
}

/// `prikk merge-plan --format json` (`merge-plan-v1`), prikk ≥
/// [`crate::MERGE_PLAN_JSON_FROM_MINOR`] (RFC 076 decision 4).
///
/// **`status`, `outcome` and `action` are closed sets**, read from prikk's own JSON page at
/// 0.60.0. A value outside one is an environment error that **names the value** — stikk does not
/// guess at an id prikk has added, because a plan is what decides whether a merge may be run.
///
/// `action_message` is prikk's own sentence for the next step: prose, shown verbatim, never
/// matched on.
///
/// # Errors
/// [`StikkError::Environment`] if the text is not JSON, announces another schema, is missing a
/// field, or carries a value outside one of the three closed sets. A `refusal-v1` is prikk's
/// refusal, as everywhere ([`report`]).
pub(super) fn merge_plan(text: &str) -> Result<MergePlanDocument> {
    let value = report(text, MERGE_PLAN_SCHEMA)?;
    let closed = |field: &str, word: &str| {
        let mut escaped = String::new();
        crate::escape::escape_into(&mut escaped, word);
        StikkError::environment_msg(format!(
            "prikk's merge plan reports a `{field}` stikk does not know: {escaped}. stikk does \
             not guess at a plan's verdict."
        ))
    };
    let status_word = value.str_field("status")?;
    let status =
        crate::MergeStatus::parse(status_word).ok_or_else(|| closed("status", status_word))?;
    let outcome_word = value.str_field("outcome")?;
    let outcome = crate::MergeOutcome::parse_id(outcome_word)
        .ok_or_else(|| closed("outcome", outcome_word))?;
    let action_word = value.str_field("action")?;
    let action =
        crate::MergeAction::parse(action_word).ok_or_else(|| closed("action", action_word))?;
    Ok(MergePlanDocument {
        status,
        outcome,
        action,
        action_message: value.str_field("action_message")?.to_string(),
        // **The baseline prikk planned from** (RFC 086 decision 2): the block prikk chose at
        // 0.68 and above, and the one stikk gave below it. Required at every version that has
        // this document -- `baseline_block_id` is in `merge-plan-v1` from 0.60 and was in every
        // plan measured at 0.67, 0.68, 0.69 and 0.70 -- so it is read strictly, like `status`.
        baseline: value.str_field("baseline_block_id")?.to_string(),
        // **What the adopted side holds that the other lacks** (RFC 086 decision 7). Read
        // strictly: a missing field, or one that is not a number, is a refusal of the document,
        // as every other field of this shape is. **`0` means nothing to adopt**, which prikk
        // promised in letter 051 and pins with a test from 0.70; stikk reads the count and never
        // `action_message`, which is prose.
        right_operations: value
            .get("right")
            .ok_or_else(|| {
                StikkError::environment_msg(
                    "prikk's merge plan has no `right` side, so stikk cannot tell whether there \
                     is anything to merge.",
                )
            })?
            .u64_field("operation_count")?,
    })
}

/// What [`merge_plan`] read: the three ids, prikk's sentence, the baseline and the adopted side's
/// own count.
#[derive(Debug)]
pub(super) struct MergePlanDocument {
    pub(super) status: crate::MergeStatus,
    pub(super) outcome: crate::MergeOutcome,
    pub(super) action: crate::MergeAction,
    pub(super) action_message: String,
    pub(super) baseline: String,
    pub(super) right_operations: u64,
}

/// `prikk bundle verify --format json` (`bundle-verify-v1`), prikk ≥
/// [`crate::BUNDLE_VERIFY_JSON_FROM_MINOR`] (RFC 076 decision 5) — **prikk's `note`**.
///
/// The one field stikk reads from this document: prikk's own sentence that a bundle that
/// verifies is not a bundle that is trusted, because a standalone bundle carries no trust
/// material to check a signature against. Shown verbatim, never matched on.
///
/// # Errors
/// [`StikkError::Environment`] if the text is not JSON, announces another schema, or carries no
/// string `note`. A `refusal-v1` — a file that does not decode — is prikk's refusal ([`report`]).
pub(super) fn bundle_verify_note(text: &str) -> Result<String> {
    let value = report(text, BUNDLE_VERIFY_SCHEMA)?;
    Ok(value.str_field("note")?.to_string())
}

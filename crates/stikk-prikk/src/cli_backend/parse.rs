//! Output parsers for prikk commands, confined here per design SEAM-03 (UD-02).
//!
//! Every parser refuses rather than fabricates on an unrecognized shape: a missing expected field is
//! an [`StikkError::Environment`], never a silent default, because encountering it means either
//! stikk misread prikk or the prikk version is outside the validated range. Golden fixtures in
//! `parse/tests.rs` pin the shapes these read — **captured from a real `prikk` run, never composed by
//! hand or by analogy**, each with a provenance comment naming the command and prikk version it came
//! from (RFC 009 §0). A hand-written fixture is a defect, not a shortcut: RFC 009's F1 was exactly
//! that — a `queued patches: 3` fixture prikk has never emitted, which made Orientation's parser pass
//! its test while refusing on every real repository with queued work.
//!
//! **Every ref name is validated through [`stikk_model::RefName::parse`] at this boundary** (`INV-9`;
//! RFC 012 F-d), the same role [`ObjectId::parse`] already played for ids here (RFC 009 F2): an empty
//! or control-character-bearing name is a shape prikk would never emit, so it refuses rather than
//! travelling further as an unvalidated string. Struct fields (`History.reff`, `RefEntry.name`,
//! `WorktreeStatus.reff`, `Orientation.queued_target`) stay plain `String` above this boundary —
//! `RefName`'s guarantee lives here, at the parse boundary, not in every downstream type — matching
//! `ObjectId`'s own precedent rather than the alternative of changing every field's type (see the RFC
//! 012 review request for the diff-size measurement behind that call).
//!
//! **The same boundary is enforced in [`super::parse_json`]**, which reads the same three surfaces at
//! prikk ≥ 0.39 (RFC 026 §6). It did not at first, and that made the paragraph above false for the
//! seam as a whole on the path carrying all the traffic — caught in review, with the evidence sitting
//! in that module's own test fixtures, which had been using `"a"` as an object id.

use stikk_model::{CurrentBranch, ObjectId, RefName, Result, StikkError};

use crate::{
    Authoring, BlockRow, CommitChange, CommitResult, History, Orientation, PatchMessage,
    QueuedElsewhere, RefEntry, RenameDeclaration, SealResult, StateFiles, WorktreeEntry,
    WorktreeStatus,
};

/// Parse `prikk status` output into an [`Orientation`].
///
/// Expected lines (order-independent), from `prikk status`:
/// ```text
/// prikk repository: <path>/.prikk
/// active WAL records: <n>
/// trailing partial WAL bytes: <n>
/// heads/main RefState: <hex> | <not published>
/// queued patches: <n> [targeting <ref>]
/// [warning: active patches …]
/// status: …
/// ```
/// The `queued patches:` value is a bare count only when the queue is empty; otherwise prikk appends
/// ` targeting <ref>` (RFC 009 F1 — this is not new drift, `git log -S` dates it to prikk 0.18.0).
/// prikk may also print an active-patch threshold `warning:` line before the closing `status:` line
/// (`PRIKK_ACTIVE_PATCH_WARN`/`_LIMIT`; design `C-D2a`) — read here as of the commit increment (RFC
/// 014 F5), verbatim and un-parsed further: whichever of the two wordings prikk used (approaching the
/// recommended threshold, or at the hard limit) is carried through unchanged, distinguished only by
/// its own text, never by stikk re-deriving the thresholds itself.
///
/// **`prikk_minor` is passed in** (RFC 030 decision 1) because only the version can tell a prikk with no
/// current-branch pointer (below 0.42, where no `current branch:` line exists) from a 0.42 report that
/// lost its line — and the second is a parse failure, never "not reported" (`C-T2c′`). The call site
/// already holds the handshake, exactly as it does to choose `--format json`.
pub(super) fn orientation(status: &str, prikk_minor: u32) -> Result<Orientation> {
    let (queued_patches, queued_target) =
        parse_queued(&required_field(status, "queued patches:")?)?;
    let trailing_partial_wal_bytes = required_u64(status, "trailing partial WAL bytes:")?;
    let main_ref_state = optional_object_id(status, "heads/main RefState:")?;
    // **prikk's own sentence, verbatim** (`ER-02`), which is the only form this band has: below
    // `ORIENTATION_JSON_FROM_MINOR` there is no report to read the numbers from (RFC 057
    // decision 2).
    let active_patch_warning = status
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("warning: active patches"))
        .map(|line| crate::ActivePatchWarning::Said(line.to_string()));
    let current_branch = current_branch(status, prikk_minor)?;
    Ok(Orientation {
        queued_patches,
        queued_target,
        main_ref_state,
        trailing_partial_wal_bytes,
        active_patch_warning,
        current_branch,
        // **Never set on this path** (RFC 057 decision 1). prikk prints its
        // `interrupted materialization:` line only at ≥ 0.43, which is the JSON band, so the
        // reading that used to be here could no longer be reached by any supported prikk.
        interrupted_materialization: None,
    })
}

/// prikk's unresolved form, byte for byte as prikk 0.42.0 prints it (`main.rs:490` at that tag; captured
/// in `STATUS_QUEUED_UNRESOLVED_0_42_FIXTURE`). Matched exactly: a different text is a shape stikk has not
/// seen, and refusing it is how that becomes a test failure rather than a guess.
const CURRENT_BRANCH_UNRESOLVED: &str = "<unresolved; run `prikk doctor`>";

/// Read prikk's `current branch:` line by label (RFC 030 decision 1). Three outcomes and two failures:
/// no line below 0.42 is [`CurrentBranch::NotReported`]; no line at ≥ 0.42 is a parse error; prikk's
/// unresolved form is [`CurrentBranch::Unresolved`], verbatim; a valid ref name is
/// [`CurrentBranch::Branch`]; anything else is a parse error.
fn current_branch(status: &str, prikk_minor: u32) -> Result<CurrentBranch> {
    let from = crate::CURRENT_BRANCH_FROM_MINOR;
    match field(status, "current branch:") {
        None if prikk_minor < from => Ok(CurrentBranch::NotReported),
        None => Err(StikkError::environment_msg(format!(
            "prikk 0.{prikk_minor}'s status is missing its \"current branch:\" line, which prikk \
             0.{from} and later always print"
        ))),
        Some(value) if value == CURRENT_BRANCH_UNRESOLVED => {
            Ok(CurrentBranch::Unresolved(value.to_string()))
        }
        // **Any other `<…>` value is refused, not read as a branch.** `RefName::parse` is deliberately
        // light — it rejects only empty and control-bearing names, because prikk polices its own
        // namespace — so on its own it would accept a reworded sentinel such as `<unresolved>` as a
        // branch named exactly that. Angle brackets are prikk's sentinel convention (`<not published>`,
        // `<missing metadata>`, the unresolved form above), and no branch prikk creates (`heads/<name>`)
        // is spelled that way: a sentinel stikk has not seen is a parse error (`C-T2c′`).
        Some(value) if value.starts_with('<') => Err(StikkError::environment_msg(format!(
            "prikk field \"current branch:\" is a sentinel stikk does not know: {value:?}"
        ))),
        Some(value) => RefName::parse(value)
            .map(CurrentBranch::Branch)
            .map_err(|_| {
                StikkError::environment_msg(format!(
                    "prikk field \"current branch:\" is neither prikk's unresolved form nor a ref \
                     name: {value:?}"
                ))
            }),
    }
}

/// Parse the `queued patches:` field's value into a count and, when the queue targets a specific ref, a
/// look at that ref (RFC 009 F1/F2). A bare integer means an empty queue; `<n> targeting <ref>` means
/// `<ref>` is the queue's target — unless `<ref>` is one of prikk's own sentinel forms for unreadable
/// active-ref metadata (`<missing metadata>`, `<malformed metadata>`), which map to `None` rather than
/// a fabricated ref name. Any other trailing shape refuses (UD-02) rather than guesses.
fn parse_queued(value: &str) -> Result<(u64, Option<String>)> {
    let mut parts = value.splitn(2, ' ');
    let count_str = parts.next().unwrap_or_default();
    let count = count_str.parse::<u64>().map_err(|_| {
        StikkError::environment_msg(format!(
            "prikk field \"queued patches:\" is not a number: {value:?}"
        ))
    })?;
    let rest = parts.next().map(str::trim).unwrap_or("");
    if rest.is_empty() {
        return Ok((count, None));
    }
    let Some(target) = rest.strip_prefix("targeting ") else {
        return Err(StikkError::environment_msg(format!(
            "prikk field \"queued patches:\" has an unrecognized tail: {value:?}"
        )));
    };
    let queued_target = match target.trim() {
        "<missing metadata>" | "<malformed metadata>" => None,
        other => {
            // RFC 012 F-d: a target that is neither sentinel nor a shape prikk could ever emit as a
            // ref name refuses (UD-02) rather than travelling as an unvalidated string.
            RefName::parse(other).map_err(|_| {
                StikkError::environment_msg(format!(
                    "prikk field \"queued patches:\" targets an invalid ref name: {other:?}"
                ))
            })?;
            Some(other.to_string())
        }
    };
    Ok((count, queued_target))
}

/// Find the value after a `label` prefix on some line, trimmed. `None` if the label is absent.
fn field<'a>(text: &'a str, label: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|line| line.trim().strip_prefix(label).map(str::trim))
}

fn required_u64(text: &str, label: &str) -> Result<u64> {
    let value = field(text, label)
        .ok_or_else(|| StikkError::environment_msg(format!("prikk output is missing {label:?}")))?;
    value.parse::<u64>().map_err(|_| {
        StikkError::environment_msg(format!("prikk field {label:?} is not a number: {value:?}"))
    })
}

/// prikk's sentinel forms for "no object id here" (RFC 009 F2): an absent chain link (`log`'s
/// `<none>`), an unpublished ref (`status`'s `<not published>`), and unreadable active-ref metadata
/// (`status`'s `<missing metadata>` / `<malformed metadata>`, the same forms [`parse_queued`] handles).
/// All map to `None`; stikk assumed only `<none>` existed, which turned `<not published>` into a
/// fabricated object id (F2's defect).
const OBJECT_ID_SENTINELS: [&str; 4] = [
    "<none>",
    "<not published>",
    "<missing metadata>",
    "<malformed metadata>",
];

/// Read an object-id field: a known sentinel maps to `None`, a valid 64-hex id maps to `Some`, and
/// anything else — a sentinel this parser does not yet know, or plain corruption — refuses (RFC 009
/// F2, UD-02) rather than passing an unrecognized value through as if it were an identity.
fn optional_object_id(text: &str, label: &str) -> Result<Option<String>> {
    match field(text, label) {
        None => Ok(None),
        Some(value) if OBJECT_ID_SENTINELS.contains(&value) => Ok(None),
        Some(value) => {
            ObjectId::parse(value).map_err(|_| {
                StikkError::environment_msg(format!(
                    "prikk field {label:?} is neither a known sentinel nor a valid object id: \
                     {value:?}"
                ))
            })?;
            Ok(Some(value.to_string()))
        }
    }
}

/// Parse `prikk log` output into a ref's block lineage (RFC 006). Blocks are introduced by a
/// `block <id>` line followed by indented `label: value` fields; a new `block` line, or end of input,
/// ends the current block. Refuses (rather than guesses) on a malformed count or a truncated block.
pub(super) fn history(text: &str) -> Result<History> {
    let reff = required_ref_field(text, "ref:")?;
    let mut blocks = Vec::new();
    // `group[0]` is a block id; the following entries are that block's field lines. A `block <id>`
    // line starts a new group; lines before the first block (the `repository:`/`ref:` header) are
    // skipped because `group` is still empty.
    let mut group: Vec<&str> = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        if let Some(id) = trimmed.strip_prefix("block ") {
            if !group.is_empty() {
                blocks.push(decode_block(&group)?);
            }
            group.clear();
            group.push(id.trim());
        } else if !group.is_empty() {
            group.push(trimmed);
        }
    }
    if !group.is_empty() {
        blocks.push(decode_block(&group)?);
    }
    Ok(History { reff, blocks })
}

/// Decode one block's lines. `lines[0]` is the block id; the rest are `label: value` fields.
fn decode_block(lines: &[&str]) -> Result<BlockRow> {
    let block_id = (*lines
        .first()
        .ok_or_else(|| StikkError::environment_msg("empty block group in prikk log"))?)
    .to_string();
    let group = lines.get(1..).unwrap_or(&[]).join("\n");
    Ok(BlockRow {
        block_id,
        ref_state_id: required_field(&group, "ref-state:")?,
        update_seq: required_u64(&group, "update-seq:")?,
        kind: required_field(&group, "kind:")?,
        rollback_block: required_bool(&group, "rollback-block:")?,
        parents: required_u64(&group, "parents:")?,
        // **The prose form names no parent ids at all** (RFC 091 decision 1), at any version it is
        // read at: prose is read only below `JSON_REPORTS_FROM_MINOR` (0.39), which is eighteen
        // minors below the band `parent_block_ids` begins at. So this is not a band test with one
        // possible answer -- it is the answer, and a band read here would be a gate on a version
        // this function is never given.
        parent_block_ids: crate::ParentsNamed::NotReported,
        patches: required_u64(&group, "patches:")?,
        rollback_patches: required_u64(&group, "rollback-patches:")?,
        required_attestations: required_u64(&group, "required-attestations:")?,
        messages: parse_patch_messages(&group)?,
        previous_ref_state: optional_object_id(&group, "previous-ref-state:")?,
    })
}

/// Parse every `patch <id>: <message>` line in a block group (design FR-011; RFC 015 F1). One line per
/// patch **that carries a message** — `-m` has always been mandatory, but the message was validated
/// and discarded below prikk 0.32 (`UD-01`), so an older patch contributes no line at all: an empty
/// result is normal (RFC 015 F4), not a shape error. The message is everything after the id's **first**
/// `": "` (RFC 015 §3) — it may itself contain colons, or text resembling a field label, and cannot
/// forge one, because every line here starts with the fixed prefix `patch `, which no other field
/// shares (`patches:`, the count, has no space after `patch`).
fn parse_patch_messages(text: &str) -> Result<Vec<PatchMessage>> {
    text.lines()
        .filter_map(|line| line.strip_prefix("patch "))
        .map(|rest| {
            let (id, message) = rest.split_once(": ").ok_or_else(|| {
                StikkError::environment_msg(format!(
                    "prikk log's patch line has no \": \" separator: {rest:?}"
                ))
            })?;
            ObjectId::parse(id).map_err(|_| {
                StikkError::environment_msg(format!(
                    "prikk log's patch line has an invalid patch id: {id:?}"
                ))
            })?;
            Ok(PatchMessage {
                patch_id: id.to_string(),
                message: message.to_string(),
            })
        })
        .collect()
}

/// Parse `prikk checkout --patch-plan` into the tip state file set (RFC 006). File paths are the
/// indented `file: <path>` lines.
///
/// **This is the band below [`crate::TREE_FROM_MINOR`], and it is the whole reason
/// [`crate::StateFile`]'s `kind` and `mode` are optional**: the plan prints a bare `file: <path>`
/// and says nothing else about it. They come back `None` — *not reported* — and never a `0` mode,
/// which would be a claim prikk never made (`C-T2c′`).
pub(super) fn state_files(text: &str) -> Result<StateFiles> {
    let target_block = required_field(text, "target block:")?;
    let total_bytes = required_u64(text, "result content bytes:")?;
    let files = text
        .lines()
        .filter_map(|line| {
            line.trim_start()
                .strip_prefix("file:")
                .map(|path| crate::StateFile {
                    path: path.trim().to_string(),
                    kind: None,
                    mode: None,
                })
        })
        .collect();
    Ok(StateFiles {
        target_block,
        files,
        total_bytes,
    })
}

/// Parse `prikk branch list --all` into every ref pointer (RFC 006; corrected RFC 009 F3). Named for
/// branches (open, closed, received), but does **not** reliably exclude tags — prikk's ref-pointer
/// index carries no namespace filter, so a tag can appear here too (RFC 012 FR-014). `tags` (`prikk tag
/// list`) is the documented source for tags; `stikk_core::list_refs` merges both, deduplicated, so
/// stikk's own behavior does not depend on whether this parser's output happens to include one. prikk
/// prints the literal line `no branches` (or `tag list`'s `no tags`) when there are none; otherwise each
/// line is `<name> <64-hex-id> [(closed)|(received)]`.
///
/// Anchored on the id's shape, unlike before: a line with two tokens whose second is not a 64-hex id
/// (the literal `no branches` included) previously became a phantom `RefEntry { name: "no", id:
/// "branches" }` (RFC 009 F3's defect) because this was the one parser that refused on nothing. It now
/// refuses on anything but the recognized empty-list line or the exact ref-line shape.
pub(super) fn refs(text: &str) -> Result<Vec<RefEntry>> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line == "no branches" || line == "no tags" {
            continue;
        }
        let mut parts = line.split_whitespace();
        let name = parts
            .next()
            .ok_or_else(|| StikkError::environment_msg("empty ref line in prikk branch list"))?;
        let id = parts.next().ok_or_else(|| {
            StikkError::environment_msg(format!("ref line missing an id: {line:?}"))
        })?;
        // RFC 012 F-d: validated at this parse boundary (UD-02), same as the id below.
        RefName::parse(name).map_err(|_| {
            StikkError::environment_msg(format!(
                "prikk branch list line has an unrecognized ref name: {line:?}"
            ))
        })?;
        ObjectId::parse(id).map_err(|_| {
            StikkError::environment_msg(format!(
                "prikk branch list line has an unrecognized id: {line:?}"
            ))
        })?;
        let (closed, received) = match parts.next() {
            None => (false, false),
            Some("(closed)") => (true, false),
            Some("(received)") => (false, true),
            Some(other) => {
                return Err(StikkError::environment_msg(format!(
                    "prikk branch list line has an unrecognized marker {other:?}: {line:?}"
                )));
            }
        };
        if parts.next().is_some() {
            return Err(StikkError::environment_msg(format!(
                "prikk branch list line has unexpected trailing content: {line:?}"
            )));
        }
        out.push(RefEntry {
            name: name.to_string(),
            id: id.to_string(),
            closed,
            received,
        });
    }
    Ok(out)
}

/// Parse `prikk tag list` into every tag pointer (RFC 012 FR-014 completion). Unlike `branch list`,
/// prikk's own `--help` documents this command's shape as "name, target block" with no marker at all
/// — tags are neither closeable nor received — so any trailing token past the id refuses rather than
/// guessing at a meaning that does not exist. `no tags` is the recognized empty-list line, the same
/// shape `refs` already tolerates for it (RFC 009 F3).
pub(super) fn tags(text: &str) -> Result<Vec<RefEntry>> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line == "no tags" {
            continue;
        }
        let mut parts = line.split_whitespace();
        let name = parts
            .next()
            .ok_or_else(|| StikkError::environment_msg("empty tag line in prikk tag list"))?;
        let id = parts.next().ok_or_else(|| {
            StikkError::environment_msg(format!("tag line missing a target block id: {line:?}"))
        })?;
        RefName::parse(name).map_err(|_| {
            StikkError::environment_msg(format!(
                "prikk tag list line has an unrecognized ref name: {line:?}"
            ))
        })?;
        ObjectId::parse(id).map_err(|_| {
            StikkError::environment_msg(format!(
                "prikk tag list line has an unrecognized target block id: {line:?}"
            ))
        })?;
        if parts.next().is_some() {
            return Err(StikkError::environment_msg(format!(
                "prikk tag list line has unexpected trailing content: {line:?}"
            )));
        }
        out.push(RefEntry {
            name: name.to_string(),
            id: id.to_string(),
            closed: false,
            received: false,
        });
    }
    Ok(out)
}

/// The distinguishing prefix of prikk's queued-elsewhere warning (RFC 009 F4): present only when the
/// active WAL holds queued patches for a **different** ref than the one `worktree-status` was asked
/// about. Matched by prefix, not the full line, because the note names the specific refs involved.
const QUEUED_ELSEWHERE_PREFIX: &str = "note: the active WAL has queued";

/// Parse `prikk worktree-status` into a [`WorktreeStatus`] (design FR-034; RFC 008; RFC 009 F4).
///
/// The `worktree: clean|changed against baseline` headline is the shape anchor — its absence means
/// this is not a worktree-status report (the caller then treats the outcome as a real failure). Count
/// lines are flush-left (`modified files: N`); per-path entries are indented (`  modified <path> —
/// <note>`), which is how the two are told apart despite sharing a first word. A flush-left `note:`
/// line is prose, not shape: only the queued-elsewhere warning is captured (verbatim, never
/// paraphrased — ER-02), and any other `note:` line — including prikk's generic "use `prikk commit`"
/// hint — passes through unread rather than causing a refusal. Refusing on an unrecognized `note:`
/// would make every future prikk note a user-visible outage; only a malformed *count* or a missing
/// *headline* refuses.
///
/// **The entry scan is bounded by a section, not by indentation alone** (RFC 021 F0): entries are the
/// indented lines between the `worktree:` headline and the **next flush-left line**, whatever that
/// line is. Scanning every indented line in the document is what made stikk fabricate an entry on
/// prikk 0.38, which prints a flush-left `live rename declarations: N` followed by indented
/// `  <old> -> <new>` lines — and `prikk mv "modified draft.txt" renamed.txt` yields a declaration
/// whose first token is `modified`, a change kind. stikk then reported three changes where prikk
/// reported two, the third a file that does not exist in a state prikk never named (`T-T4`). The fix
/// is the section boundary and deliberately **not** a reject list for `->`: a heuristic against that
/// one collision would leave whatever indented section prikk adds next to fabricate the same way.
///
/// Two things the boundary has to survive, both covered by fixtures in `parse/tests.rs`:
///
/// - **Pre-0.38 output has no rename section at all.** The region simply runs from the headline to the
///   first `note:` line, or to end of input. 0.28–0.32 captures parse to exactly the entries they did
///   before this became section-aware; those fixtures are that regression suite.
/// - **The headline may say `clean`**, with no entries under it. An empty region is normal, not a
///   malformed report.
///
/// A blank line inside the region is skipped rather than treated as its boundary: every section prikk
/// introduces is introduced by a flush-left *label*, so a label is what ends the region. Ending it on a
/// blank line instead would risk dropping a real entry — the same wrong-picture failure in the other
/// direction.
///
/// **`prikk_minor` is passed in** for the same reason [`orientation`] takes it: only the version tells a
/// prikk with no rename declarations (below 0.38) from a 0.38 report that lost its section.
pub(super) fn worktree_status(text: &str, prikk_minor: u32) -> Result<WorktreeStatus> {
    // One lookup for the headline: its value decides `clean`, and its position opens the entries
    // region below. Locating it twice — once by value, once by position — is how those two could
    // disagree about which line they mean.
    let (headline_line, headline) = text
        .lines()
        .enumerate()
        .find_map(|(index, line)| {
            line.trim()
                .strip_prefix("worktree:")
                .map(|value| (index, value.trim()))
        })
        .ok_or_else(|| {
            StikkError::environment_msg(
                "prikk worktree-status output is missing the worktree: headline",
            )
        })?;
    let clean = headline.starts_with("clean");
    let reff = required_ref_field(text, "ref:")?;
    let entries = text
        .lines()
        .skip(headline_line + 1)
        .take_while(|line| {
            line.trim().is_empty() || line.starts_with(' ') || line.starts_with('\t')
        })
        .filter_map(parse_worktree_entry)
        .collect();
    // Prose carries prikk's sentence itself; the JSON reader carries only the ref (RFC 027 F6).
    let queued_elsewhere = text
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with(QUEUED_ELSEWHERE_PREFIX))
        .map(|line| QueuedElsewhere::Note(line.to_string()));
    Ok(WorktreeStatus {
        // RFC 034: unreported on the prose path, never zero (`C-T2c′`), exactly as `refused` is.
        refused_declarations: None,
        reff,
        clean,
        tracked: required_u64(text, "tracked files:")?,
        unchanged: required_u64(text, "unchanged files:")?,
        missing: required_u64(text, "missing files:")?,
        modified: required_u64(text, "modified files:")?,
        untracked: required_u64(text, "untracked files:")?,
        unsupported: required_u64(text, "unsupported paths:")?,
        // Prose is read only below 0.39, where prikk reports no verdict: unreported, never zero.
        refused: None,
        entries,
        queued_elsewhere,
        declarations: prose_declarations(text, prikk_minor)?,
        // RFC 086 decision 8: prose is read only below 0.39, far below the band where prikk
        // reports what it left out. Empty as a version fact, not an unreported zero.
        skipped: Vec::new(),
    })
}

/// The first prikk minor whose `worktree-status` prints `live rename declarations:` (prikk 0.38).
const RENAME_DECLARATIONS_FROM_MINOR: u32 = 38;

/// The `live rename declarations: N` section of prose `worktree-status` (prikk ≥ 0.38; RFC 030
/// amendment A1): the count, then one indented `  <old> -> <new>` line per declaration, as
/// `WORKTREE_RENAME_0_38_FIXTURE` shows. **No section below 0.38 is an empty list**, a version fact:
/// `prikk mv` does not exist there. **No section at 0.38 or later is a parse error**, because prikk
/// prints it unconditionally from 0.38 — `0` on a clean worktree — so its absence is an unreported
/// zero, not "none" (`C-T2c′`). The declaration comparison is the only thing that catches a `prikk mv`
/// between a commit's preview and its confirmation (RFC 030 M7), so it must not lose its input silently.
///
/// **Held to prikk's own count, and refused rather than guessed.** prikk prints each line as
/// `"  {} -> {}"` with no quoting, so a name that itself contains ` -> ` leaves the split point
/// unknowable from the text: such a line is a parse error, not a best guess.
fn prose_declarations(text: &str, prikk_minor: u32) -> Result<Vec<RenameDeclaration>> {
    let mut lines = text.lines();
    let Some(count) = lines
        .by_ref()
        .find_map(|line| line.strip_prefix("live rename declarations:"))
    else {
        if prikk_minor < RENAME_DECLARATIONS_FROM_MINOR {
            return Ok(Vec::new());
        }
        return Err(StikkError::environment_msg(format!(
            "prikk 0.{prikk_minor}'s worktree-status is missing its \"live rename declarations:\" \
             section, which prikk 0.{RENAME_DECLARATIONS_FROM_MINOR} and later always print"
        )));
    };
    let count: u64 = count.trim().parse().map_err(|_| {
        StikkError::environment_msg(format!(
            "prikk field \"live rename declarations:\" is not a number: {count:?}"
        ))
    })?;
    let mut declarations = Vec::new();
    for line in lines.take_while(|line| line.starts_with(' ') || line.starts_with('\t')) {
        let mut parts = line.trim_start().split(" -> ");
        match (parts.next(), parts.next(), parts.next()) {
            (Some(old), Some(new), None) if !old.is_empty() && !new.is_empty() => {
                declarations.push(RenameDeclaration {
                    // RFC 034: prikk's own verdict rides in the JSON report from 0.44; the prose
                    // reader serves prikk < 0.39, which reports none of it.
                    resolution: None,
                    refusal: None,
                    content_changed: None,
                    mode_changed: None,
                    old_path: old.to_string(),
                    new_path: new.to_string(),
                });
            }
            _ => {
                return Err(StikkError::environment_msg(format!(
                    "prikk's rename declaration cannot be split unambiguously into old and new \
                     paths: {line:?}"
                )));
            }
        }
    }
    if u64::try_from(declarations.len()).ok() != Some(count) {
        return Err(StikkError::environment_msg(format!(
            "prikk says \"live rename declarations: {count}\" but lists {}",
            declarations.len()
        )));
    }
    Ok(declarations)
}

/// Decode one indented entry line `  <kind> <path> — <note>`. **The kind is the first word, whatever
/// the word is** (RFC 027 F0): prikk prints exactly one indented line per change inside the region
/// [`worktree_status`] scopes (`print_worktree_status`, read at 0.28.0, 0.38.0, 0.39.0 and 0.41.0), so
/// there is no other indented line there to tell apart. A closed list of kind words is how
/// `unsupported-path` — printed at every one of those tags — was counted and never listed.
///
/// Returns `None` only for a line with no word boundary at all: blank, or a single bare word.
fn parse_worktree_entry(line: &str) -> Option<WorktreeEntry> {
    let trimmed = line.trim_start();
    let (kind, rest) = trimmed.split_once(' ')?;
    // The path runs up to the " — " separator; the note is the remainder. A path may contain spaces,
    // so split on the separator rather than on whitespace.
    let (path, note) = match rest.split_once(" — ") {
        Some((path, note)) => (path.trim(), note.trim()),
        None => (rest.trim(), ""),
    };
    Some(WorktreeEntry {
        kind: kind.to_string(),
        path: path.to_string(),
        note: note.to_string(),
        // RFC 027 decision 3. A ≥ 0.39 prose line's `[refused: …]` suffix stays in the note unparsed:
        // stikk reads the verdict from JSON there, and never from prose.
        authoring: Authoring::Unreported,
    })
}

/// A required string field.
fn required_field(text: &str, label: &str) -> Result<String> {
    Ok(field(text, label)
        .ok_or_else(|| StikkError::environment_msg(format!("prikk output is missing {label:?}")))?
        .to_string())
}

/// A required ref-name field: fetched like [`required_field`], then validated through
/// [`RefName::parse`] (RFC 012 F-d, `INV-9`) — empty or control-character-bearing is a shape prikk
/// would never emit, so it refuses (UD-02) rather than passing the raw text through. The validated
/// value is still returned as a plain `String`: `RefName` exists to guard this parse boundary, the
/// same role `ObjectId::parse` already plays for ids here (RFC 009 F2) — neither newtype's adoption
/// changed the struct field types it validates, and this stays consistent with that precedent (see the
/// review request for the fuller rationale, including the diff-size measurement behind it).
fn required_ref_field(text: &str, label: &str) -> Result<String> {
    let value = required_field(text, label)?;
    RefName::parse(&value).map_err(|_| {
        StikkError::environment_msg(format!(
            "prikk field {label:?} is not a valid ref name: {value:?}"
        ))
    })?;
    Ok(value)
}

/// A required boolean field (`true`/`false`).
fn required_bool(text: &str, label: &str) -> Result<bool> {
    match required_field(text, label)?.as_str() {
        "true" => Ok(true),
        "false" => Ok(false),
        other => Err(StikkError::environment_msg(format!(
            "prikk field {label:?} is not a bool: {other:?}"
        ))),
    }
}

/// A required object-id field: fetched like [`required_field`], then validated through
/// [`ObjectId::parse`] (RFC 009 F2, UD-02) — unlike [`optional_object_id`], no sentinel is legal here,
/// since a successful commit always mints a real patch id.
fn required_object_id_field(text: &str, label: &str) -> Result<String> {
    let value = required_field(text, label)?;
    ObjectId::parse(&value).map_err(|_| {
        StikkError::environment_msg(format!(
            "prikk field {label:?} is not a valid object id: {value:?}"
        ))
    })?;
    Ok(value)
}

/// Parse `prikk commit --from-worktree` output into a [`CommitResult`] (design `FR-050`; RFC 014 §2).
///
/// Expected shape:
/// ```text
/// recorded worktree patch in active WAL
/// baseline ref: <ref>
/// patch id: <64-hex>
/// WAL sequence: <n>
/// operations: <n>
/// referenced blobs: <n>
/// text edits: <n>
///   <operation> <path>
///   …
/// note: …
/// [note: …]
/// ```
/// The headline is the shape anchor — its absence means this is not a commit report. Indented lines
/// are the per-path changes; flush-left `note:` lines are captured **every one, verbatim, in order**
/// (RFC 014 F4) — never assumed to be a fixed count, since a future prikk removing or adding one (RFC
/// 123, message-as-evidence, already has) is not a shape this parser should refuse on.
pub(super) fn commit(text: &str) -> Result<CommitResult> {
    if !text
        .lines()
        .any(|line| line.trim() == "recorded worktree patch in active WAL")
    {
        return Err(StikkError::environment_msg(
            "prikk commit output is missing its \"recorded worktree patch in active WAL\" headline",
        ));
    }
    let baseline_ref = required_ref_field(text, "baseline ref:")?;
    let patch_id = required_object_id_field(text, "patch id:")?;
    let wal_sequence = required_u64(text, "WAL sequence:")?;
    let operations = required_u64(text, "operations:")?;
    let referenced_blobs = required_u64(text, "referenced blobs:")?;
    let text_edits = required_u64(text, "text edits:")?;
    let changes = text
        .lines()
        .filter(|line| line.starts_with(' ') || line.starts_with('\t'))
        .filter_map(|line| {
            let trimmed = line.trim();
            let (operation, path) = trimmed.split_once(' ')?;
            Some(CommitChange {
                operation: operation.to_string(),
                path: path.to_string(),
            })
        })
        .collect();
    let notes = text
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("note:"))
        .map(str::to_string)
        .collect();
    Ok(CommitResult {
        baseline_ref,
        patch_id,
        wal_sequence,
        operations,
        referenced_blobs,
        text_edits,
        changes,
        notes,
    })
}

/// Parse `prikk seal --allow-no-audit` output into a [`SealResult`] (design `FR-052`; RFC 016 §5/§2).
///
/// Expected shape, identical at 0.28.0 and 0.33.0 (re-verified live at both ends of the supported
/// range — no version gate needed, unlike `log`'s RFC 015 F1 shape change):
/// ```text
/// sealed active WAL into block
/// patches: <n>
/// block id: <64-hex>
/// <ref> RefState: <64-hex>
/// note: …
/// [note: …]
/// ```
/// The headline anchors the shape. The `RefState` line's label is **not** a fixed `"heads/main
/// RefState:"` the way `status`'s is — seal can target any branch — so it is found by its stable
/// `" RefState: "` infix rather than a `field()`-style fixed prefix, and the ref half is validated
/// through [`RefName::parse`] like every other ref this boundary reads (`INV-9`). `SealResult.reff` is
/// **this parsed ref**, prikk's own stated fact, not merely the caller's argument echoed back —
/// [`CommitResult::baseline_ref`]'s own precedent.
pub(super) fn seal(text: &str) -> Result<SealResult> {
    if !text
        .lines()
        .any(|line| line.trim() == "sealed active WAL into block")
    {
        return Err(StikkError::environment_msg(
            "prikk seal output is missing its \"sealed active WAL into block\" headline",
        ));
    }
    let patches = required_u64(text, "patches:")?;
    let block_id = required_object_id_field(text, "block id:")?;
    let ref_state_line = text
        .lines()
        .map(str::trim)
        .find_map(|line| line.split_once(" RefState: "))
        .ok_or_else(|| {
            StikkError::environment_msg("prikk seal output is missing its \"<ref> RefState:\" line")
        })?;
    let (sealed_ref, ref_state) = ref_state_line;
    RefName::parse(sealed_ref).map_err(|_| {
        StikkError::environment_msg(format!(
            "prikk seal's RefState line names an invalid ref: {sealed_ref:?}"
        ))
    })?;
    ObjectId::parse(ref_state).map_err(|_| {
        StikkError::environment_msg(format!(
            "prikk seal's RefState line carries an invalid object id: {ref_state:?}"
        ))
    })?;
    let notes = text
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("note:"))
        .map(str::to_string)
        .collect();
    Ok(SealResult {
        patches,
        block_id,
        reff: sealed_ref.to_string(),
        ref_state: ref_state.to_string(),
        notes,
    })
}

#[cfg(test)]
mod tests;

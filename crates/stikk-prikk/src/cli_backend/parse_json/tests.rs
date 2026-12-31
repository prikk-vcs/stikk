//! Tests for the three JSON readers.
//!
//! **Every fixture here is captured from a real prikk 0.41.0 binary**, 2026-09-13, against a
//! repository built by `probe41.sh` — `init`, two `key generate --out`, `trust maintainer add`, one
//! `commit --from-worktree`, one `seal --allow-no-audit`, `branch create heads/feature`, and
//! `tag create tags/v1 --target heads/main -m one`. Captured, never written: the rule RFC 009
//! established and every re-baseline since has held to.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use super::*;

/// **The reader, at a version below the one array it bands** (RFC 084 decision 7).
///
/// Every fixture in this file was captured from prikk 0.39 to 0.62, which wrote no
/// `closed_branch_set_aside[]`, and reading one as though it came from 0.66 would be an error about
/// the version rather than about the fixture. The tests that are *about* the band call
/// `super::verify` with the minor they mean.
fn verify(text: &str) -> Result<Verification> {
    super::verify(text, 65)
}

/// Real 64-hex object ids for the hand-written fixtures below.
///
/// **Not placeholders.** `"a"` used to do here, and the JSON readers accepted it — which is precisely
/// how the missing `ObjectId::parse` boundary showed up in this file rather than in the product
/// (review C1). A fixture that could not come out of prikk tests the reader against a world that does
/// not exist.
const BLOCK: &str = "fc583771beda77401062553767f20b1d17f313f28e3add6c3722ff2ad85e2cb7";
const STATE: &str = "ab2ee88ddfc741240fdecc423edba4c4d65df60338464902059d34c87101cddb";
const PREV: &str = "7a8cf8d4e1fd0d1f04cbc8d7a590c0e0950d1b319b8ebe7fa45bf3a1f0b5b7f9";

/// `prikk log --ref heads/main --limit 2 --format json` at 0.41.0.
const LOG_0_41: &str = r#"{
  "schema_version": "log-report-v1",
  "repository": "/tmp/probe-cbnR/repo/.prikk",
  "ref": "heads/main",
  "blocks": [
    {
      "block_id": "fc583771beda77401062553767f20b1d17f313f28e3add6c3722ff2ad85e2cb7",
      "ref_state_id": "ab2ee88ddfc741240fdecc423edba4c4d65df60338464902059d34c87101cddb",
      "update_seq": 1,
      "kind": "Root",
      "rollback_block": false,
      "parent_count": 0,
      "patch_count": 1,
      "rollback_patch_count": 0,
      "required_attestation_count": 0,
      "patch_messages": [
        {"patch_id": "29042a475dd101cb8deb41232c134b48f07eca9170f0839676917c0a5f9021ac", "message": "first commit"}
      ],
      "previous_ref_state_id": null
    }
  ]
}"#;

/// `prikk branch list --all --format json` at 0.41.0.
const BRANCH_0_41: &str = r#"{
  "schema_version": "branch-list-v1",
  "branches": [
    {"ref_name": "heads/feature", "ref_state_id": "7a8cf8d4e1fd0d1f04cbc8d7a590c0e0950d1b319b8ebe7fa45bf3a1f0b5b7f9", "closed": false},
    {"ref_name": "heads/main", "ref_state_id": "ab2ee88ddfc741240fdecc423edba4c4d65df60338464902059d34c87101cddb", "closed": false}
  ],
  "received": []
}"#;

/// `prikk tag list --format json` at 0.41.0.
const TAG_0_41: &str = r#"{
  "schema_version": "tag-list-v1",
  "tags": [
    {"ref_name": "tags/v1", "target_block_id": "fc583771beda77401062553767f20b1d17f313f28e3add6c3722ff2ad85e2cb7"}
  ]
}"#;

#[test]
fn the_captured_log_report_parses_to_the_block_it_describes() {
    let history = history(LOG_0_41, 41).expect("captured 0.41 log report");
    assert_eq!(history.reff, "heads/main");
    assert_eq!(history.blocks.len(), 1);
    let block = &history.blocks[0];
    assert_eq!(block.kind, "Root");
    assert_eq!(block.update_seq, 1);
    assert_eq!(block.patches, 1);
    assert!(!block.rollback_block);
    assert_eq!(block.parents, 0);
    // Genesis: no previous RefState, and `null` is how the schema spells that.
    assert_eq!(block.previous_ref_state, None);
    assert_eq!(block.messages.len(), 1);
    assert_eq!(block.messages[0].message, "first commit");
}

/// A block sealed entirely below prikk 0.32 carries no messages (RFC 015 F4). **Absent and empty must
/// read the same**, and neither is an error — `patch_count` stays the authoritative total.
#[test]
fn a_block_with_no_patch_messages_is_normal_whether_the_field_is_absent_or_empty() {
    for spelling in [r#""patch_messages": [],"#, ""] {
        let text = format!(
            r#"{{"schema_version": "log-report-v1", "ref": "heads/main", "blocks": [
                {{"block_id": "{BLOCK}", "ref_state_id": "{STATE}", "update_seq": 2, "kind": "Normal",
                  "rollback_block": false, "parent_count": 1, "patch_count": 3,
                  "rollback_patch_count": 0, "required_attestation_count": 0, {spelling}
                  "previous_ref_state_id": "{PREV}"}}]}}"#
        );
        let history = history(&text, 41).expect("a message-less block is normal");
        assert_eq!(history.blocks[0].messages.len(), 0);
        assert_eq!(
            history.blocks[0].patches, 3,
            "the count is still authoritative"
        );
        assert_eq!(history.blocks[0].previous_ref_state.as_deref(), Some(PREV));
    }
}

#[test]
fn the_captured_branch_report_parses_both_arrays() {
    let refs = refs(BRANCH_0_41, 41)
        .expect("captured 0.41 branch report")
        .refs;
    assert_eq!(refs.len(), 2);
    assert_eq!(refs[0].name, "heads/feature");
    assert!(!refs[0].received);
    assert!(!refs[0].closed);
    // **No tags.** prikk 0.39 stopped including tag refs in `branch list --all`; at 0.38 this same
    // command listed `tags/v1` too. stikk's `history::list_refs` de-duplicates by name either way
    // (RFC 012), so the ref picker showed each tag once before and shows it once now.
    assert!(
        !refs.iter().any(|r| r.name.starts_with("tags/")),
        "0.39+ does not list tags here: {refs:?}"
    );
}

/// `received` marks an entry by **which array it came from**, not by a word parsed out of a line.
#[test]
fn a_received_ref_is_flagged_by_its_array() {
    let text = format!(
        r#"{{"schema_version": "branch-list-v1",
        "branches": [{{"ref_name": "heads/main", "ref_state_id": "{BLOCK}", "closed": true}}],
        "received": [{{"ref_name": "heads/theirs", "ref_state_id": "{STATE}"}}]}}"#
    );
    let refs = refs(&text, 41).expect("both arrays").refs;
    assert_eq!(refs.len(), 2);
    assert!(refs[0].closed && !refs[0].received);
    // The received entry carries no `closed` field at all — prikk never emits one there — and stikk
    // does not read for it: `false` is structural, from which array the entry came out of.
    assert!(refs[1].received && !refs[1].closed);
}

/// A repository that has never received a ref omits the array entirely — an empty list spelled by
/// omission, not a schema mismatch.
#[test]
fn an_absent_received_array_is_an_empty_list() {
    let text = format!(
        r#"{{"schema_version": "branch-list-v1",
        "branches": [{{"ref_name": "heads/main", "ref_state_id": "{BLOCK}", "closed": false}}]}}"#
    );
    assert_eq!(refs(&text, 41).map(|r| r.refs.len()).ok(), Some(1));
}

#[test]
fn the_captured_tag_report_parses_to_its_target_block() {
    let tags = tags(TAG_0_41).expect("captured 0.41 tag report");
    assert_eq!(tags.len(), 1);
    assert_eq!(tags[0].name, "tags/v1");
    // A tag points at a block, and that block id is what the prose parser read from the same place.
    assert_eq!(
        tags[0].id,
        "fc583771beda77401062553767f20b1d17f313f28e3add6c3722ff2ad85e2cb7"
    );
    assert!(!tags[0].closed && !tags[0].received);
}

/// **The schema name is checked before any field is read.** A `-v2` report is not something to parse
/// optimistically and hope the fields survived — that is RFC 012 F-e's failure shape in JSON.
#[test]
fn an_unknown_schema_version_is_refused_and_names_both_versions() {
    let text = LOG_0_41.replace("log-report-v1", "log-report-v2");
    let err = history(&text, 41).expect_err("stikk does not guess at an unknown schema");
    let message = err.to_string();
    assert!(message.contains("log-report-v2"), "{message}");
    assert!(message.contains("log-report-v1"), "{message}");
}

/// Reading the wrong report's JSON is caught by the same check, rather than producing an empty list.
#[test]
fn a_report_of_the_wrong_kind_is_refused_not_read_as_empty() {
    assert!(refs(TAG_0_41, 41).is_err());
    assert!(tags(BRANCH_0_41).is_err());
    assert!(history(BRANCH_0_41, 41).is_err());
}

/// **A control character in a ref name is refused**, exactly as the prose reader refuses it.
///
/// This test asserted the opposite until review C1: it required the name to be *carried through* to
/// the renderer, on the reasoning that `inert()` neutralizes it at the cell. That reasoning is true
/// and it is not the whole rule — `INV-9`/`UD-02` put the boundary at the parse, because a shape prikk
/// would never emit means stikk misread prikk, and the prose reader has refused it since RFC 012 F-d.
/// Carrying it onward made the JSON path quietly laxer than the prose path it replaced.
#[test]
fn a_control_character_in_a_ref_name_is_refused_the_way_the_prose_reader_refuses_it() {
    let escaped_esc = "\\u001b";
    let text = format!(
        r#"{{"schema_version": "tag-list-v1",
        "tags": [{{"ref_name": "tags/{escaped_esc}[2Jpwned", "target_block_id": "{BLOCK}"}}]}}"#
    );
    let err = tags(&text).expect_err("a control-bearing ref name is not a shape prikk emits");
    let message = err.to_string();
    assert!(message.contains("unrecognized ref name"), "{message}");
    assert!(message.contains("ref_name"), "names the field: {message}");
}

/// One refusal per field family, so the boundary cannot be lost a field at a time.
///
/// Each case swaps exactly one field for a shape prikk never emits and requires an error naming the
/// field. The bad ref name is **empty** and the bad ids are one character: `RefName::parse` refuses
/// empty and control-bearing names (it does not police the rest of the grammar — that is prikk's job,
/// and stikk guessing at it would be the fabrication `C-T2b` forbids), while `ObjectId::parse` wants a
/// full object id.
#[test]
fn every_name_and_id_field_in_the_log_report_is_validated() {
    let log_with = |field: &str, value: &str| {
        let quoted_previous = if field == "previous_ref_state_id" {
            format!("\"{value}\"")
        } else {
            "null".to_string()
        };
        format!(
            r#"{{"schema_version": "log-report-v1", "ref": "{ref_name}", "blocks": [
                {{"block_id": "{block}", "ref_state_id": "{state}", "update_seq": 1,
                  "kind": "Root", "rollback_block": false, "parent_count": 0, "patch_count": 1,
                  "rollback_patch_count": 0, "required_attestation_count": 0,
                  "patch_messages": [{{"patch_id": "{patch}", "message": "m"}}],
                  "previous_ref_state_id": {quoted_previous}}}]}}"#,
            ref_name = if field == "ref" { value } else { "heads/main" },
            block = if field == "block_id" { value } else { BLOCK },
            state = if field == "ref_state_id" {
                value
            } else {
                STATE
            },
            patch = if field == "patch_id" { value } else { PREV },
        )
    };

    // The control: every field well-formed, so a failure below is the swap and not the fixture.
    assert!(
        history(&log_with("none", ""), 41).is_ok(),
        "the control must parse"
    );

    for (field, bad) in [
        ("ref", ""),
        ("block_id", "a"),
        ("ref_state_id", "a"),
        ("patch_id", "a"),
        ("previous_ref_state_id", "a"),
    ] {
        let err = history(&log_with(field, bad), 41)
            .expect_err(&format!("`{field}` = {bad:?} must be refused"));
        let message = err.to_string();
        assert!(
            message.contains(field),
            "the error must name the field it refused: {message}"
        );
        assert!(
            message.contains(&format!("{bad:?}")),
            "the error must show the value prikk sent: {message}"
        );
    }
}

/// The same, for the two ref listings.
#[test]
fn every_name_and_id_field_in_the_ref_listings_is_validated() {
    let branch = |name: &str, id: &str| {
        format!(
            r#"{{"schema_version": "branch-list-v1",
            "branches": [{{"ref_name": "{name}", "ref_state_id": "{id}", "closed": false}}]}}"#
        )
    };
    assert!(
        refs(&branch("heads/main", BLOCK), 41).is_ok(),
        "the control must parse"
    );
    assert!(refs(&branch("", BLOCK), 41).is_err(), "an empty ref name");
    assert!(refs(&branch("heads/main", "a"), 41).is_err());

    let tag = |name: &str, id: &str| {
        format!(
            r#"{{"schema_version": "tag-list-v1",
            "tags": [{{"ref_name": "{name}", "target_block_id": "{id}"}}]}}"#
        )
    };
    assert!(
        tags(&tag("tags/v1", BLOCK)).is_ok(),
        "the control must parse"
    );
    assert!(tags(&tag("", BLOCK)).is_err(), "an empty ref name");
    assert!(tags(&tag("tags/v1", "a")).is_err());

    // And a received entry is validated as strictly as a branch one.
    let received = r#"{"schema_version": "branch-list-v1", "branches": [],
        "received": [{"ref_name": "heads/theirs", "ref_state_id": "a"}]}"#;
    assert!(
        refs(received, 41).is_err(),
        "received entries are not a laxer path"
    );
}

/// **`closed` is required on a branch**, because it carries a fact the ref picker shows.
///
/// It read `unwrap_or(false)` until review C2 — the one silent field in three parsers. If prikk
/// renamed or dropped it, every closed branch would have rendered as open and nothing would have said
/// so. prikk emits it on every branch entry and on no received one, deliberately, so which array an
/// entry came from is what decides whether stikk reads for it.
#[test]
fn a_branch_missing_closed_is_a_schema_change_and_says_so() {
    let text = format!(
        r#"{{"schema_version": "branch-list-v1",
        "branches": [{{"ref_name": "heads/main", "ref_state_id": "{BLOCK}"}}]}}"#
    );
    let err = refs(&text, 41).expect_err("a branch without `closed` is a schema change");
    assert!(err.to_string().contains("closed"), "{err}");

    // A wrong type is caught by the same read, rather than quietly meaning `false`.
    let wrong = format!(
        r#"{{"schema_version": "branch-list-v1",
        "branches": [{{"ref_name": "heads/main", "ref_state_id": "{BLOCK}", "closed": "yes"}}]}}"#
    );
    assert!(refs(&wrong, 41).is_err());
}

/// `patch_messages`: **absent is tolerated, a wrong type is not.** Two different rules, and this file
/// used to give one answer to both.
#[test]
fn a_wrong_typed_patch_messages_field_errors_where_an_absent_one_does_not() {
    let with = |messages: &str| {
        format!(
            r#"{{"schema_version": "log-report-v1", "ref": "heads/main", "blocks": [
                {{"block_id": "{BLOCK}", "ref_state_id": "{STATE}", "update_seq": 1,
                  "kind": "Root", "rollback_block": false, "parent_count": 0, "patch_count": 1,
                  "rollback_patch_count": 0, "required_attestation_count": 0, {messages}
                  "previous_ref_state_id": null}}]}}"#
        )
    };
    assert!(
        history(&with(""), 41).is_ok(),
        "absent is how a pre-0.32 block spells it"
    );
    assert!(history(&with(r#""patch_messages": [],"#), 41).is_ok());
    assert!(
        history(&with(r#""patch_messages": {},"#), 41).is_err(),
        "an object where an array belongs is a schema change"
    );
}

// --- RFC 091: `parent_block_ids`, and the band that decides whether it is read -----------------

/// One `log-report-v1` block, with whatever `parent_count` and `parent_block_ids` spelling a case
/// needs. **The ids are real object ids** (`BLOCK`, `STATE`, `PREV`), because the reader checks
/// each one and a fixture of `"a"` would fail for the wrong reason.
fn log_with_parents(parent_count: u64, parents: &str) -> String {
    format!(
        r#"{{"schema_version": "log-report-v1", "ref": "heads/main", "blocks": [
            {{"block_id": "{BLOCK}", "ref_state_id": "{STATE}", "update_seq": 2, "kind": "Normal",
              "rollback_block": false, "parent_count": {parent_count}, "patch_count": 1,
              "rollback_patch_count": 0, "required_attestation_count": 0, {parents}
              "previous_ref_state_id": "{PREV}"}}]}}"#
    )
}

/// **At the band, prikk's own ids, in prikk's own order** (RFC 091 decision 1).
#[test]
fn at_the_band_a_blocks_parents_are_the_ids_prikk_named() {
    let text = log_with_parents(2, &format!(r#""parent_block_ids": ["{PREV}", "{STATE}"],"#));
    let history = history(&text, crate::PARENT_BLOCK_IDS_FROM_MINOR).expect("two named parents");
    assert_eq!(
        history.blocks[0].parent_block_ids,
        ParentsNamed::Named(vec![PREV.to_string(), STATE.to_string()]),
        "prikk's order, kept"
    );
}

/// **A root block is `Named(vec![])`, not `NotReported`**: prikk said, and the answer is none.
/// Those are the two facts `ParentsNamed` exists to keep apart.
#[test]
fn a_root_at_the_band_is_named_with_no_parents() {
    let text = log_with_parents(0, r#""parent_block_ids": [],"#);
    let history = history(&text, crate::PARENT_BLOCK_IDS_FROM_MINOR).expect("a root block");
    assert_eq!(
        history.blocks[0].parent_block_ids,
        ParentsNamed::Named(Vec::new())
    );
}

/// **The band decides, never the key's absence** (decision 1): at or above it the key is required,
/// and a report without it is a report stikk does not understand. Reading it as *no parents* would
/// say the block is a root — a claim about the repository.
#[test]
fn at_the_band_an_absent_parent_block_ids_is_refused_and_names_the_field() {
    let err = history(&log_with_parents(1, ""), crate::PARENT_BLOCK_IDS_FROM_MINOR)
        .expect_err("the key is required from 0.57");
    let message = err.to_string();
    assert!(message.contains("parent_block_ids"), "{message}");
}

/// **And below it, not reported whatever the document holds.** A 0.55 that carried the key would
/// still be a version stikk has never measured it on; the band is the answer, not the document.
#[test]
fn below_the_band_the_parents_are_not_reported_even_when_the_key_is_there() {
    let text = log_with_parents(1, &format!(r#""parent_block_ids": ["{PREV}"],"#));
    let history = history(&text, crate::PARENT_BLOCK_IDS_FROM_MINOR - 1).expect("below the band");
    assert_eq!(
        history.blocks[0].parent_block_ids,
        ParentsNamed::NotReported,
        "the band decides"
    );
    // And the count prikk did report is still read, as it always was.
    assert_eq!(history.blocks[0].parents, 1);
}

/// **An entry that is not an object id is refused, naming what it found** — the same rule every
/// other id in this report is read under.
#[test]
fn a_parent_id_that_is_not_an_object_id_is_refused_and_shows_it() {
    let text = log_with_parents(1, r#""parent_block_ids": ["not-an-id"],"#);
    let err = history(&text, crate::PARENT_BLOCK_IDS_FROM_MINOR).expect_err("not an object id");
    let message = err.to_string();
    assert!(message.contains("parent_block_ids"), "{message}");
    assert!(message.contains("not-an-id"), "{message}");
}

/// **An entry that is not a string at all** — a number where an id belongs — is refused and
/// rendered, rather than silently skipped.
#[test]
fn a_parent_entry_that_is_not_a_string_is_refused_and_rendered() {
    let text = log_with_parents(1, r#""parent_block_ids": [7],"#);
    let err = history(&text, crate::PARENT_BLOCK_IDS_FROM_MINOR).expect_err("not a string");
    let message = err.to_string();
    assert!(message.contains("parent_block_ids"), "{message}");
    assert!(message.contains('7'), "{message}");
}

/// **The two statements of one fact must agree** (decision 1): the list's length against the
/// block's own `parent_count`. Where they disagree stikk does not know which to believe, and the
/// error names **both** numbers.
///
/// Without this, a merge whose report named one id of two would read as an ordinary block — which
/// is undo's guard 3 and Compare's merge sentence both gone, on a block that has two parents.
#[test]
fn a_parent_list_that_disagrees_with_parent_count_is_refused_and_names_both_numbers() {
    let text = log_with_parents(2, &format!(r#""parent_block_ids": ["{PREV}"],"#));
    let err = history(&text, crate::PARENT_BLOCK_IDS_FROM_MINOR)
        .expect_err("one id where the count says two");
    let message = err.to_string();
    assert!(message.contains('1'), "the number of ids: {message}");
    assert!(message.contains('2'), "the count prikk reported: {message}");
    assert!(message.contains("parent_count"), "{message}");
}

// --- RFC 026: `key-status-v1` -----------------------------------------------------------------
//
// Every constant below is captured from a real prikk 0.41.0, one repository per state, 2026-09-13.
// The states are not hypothetical: each was produced by putting a repository into it and asking.

/// Fresh repository, seed-file override, nothing signed yet — **the default state of every new
/// repository**, and so the first commit every new user makes.
const KS_UNRECORDED: &str = r#"{"schema_version":"key-status-v1","roles":[{"role":"author",
  "source":"seed-file-override","path":"/tmp/ks/a.seed","usable":true,"reason":null,
  "key_id":"author","key_id_source":"default",
  "public_key":"61535ba01d029f09e898dd245b4b96ab68e86c4e1b5c12709f801b124b5aaed2",
  "binding":"unrecorded"}]}"#;

/// After signing: the key binds to what the repository records.
const KS_MATCHES: &str = r#"{"schema_version":"key-status-v1","roles":[{"role":"author",
  "source":"seed-file-override","path":"/tmp/ks/a.seed","usable":true,"reason":null,
  "key_id":"author","key_id_source":"environment",
  "public_key":"946f3fe3409b6881b9cdcc0302417a87dae832bfdc3a2c9ba49e28d8d9c19e66",
  "binding":"matches"}]}"#;

/// A different seed under the same key id — prikk will refuse at signing time.
const KS_MISMATCH: &str = r#"{"schema_version":"key-status-v1","roles":[{"role":"author",
  "source":"seed-file-override","path":"/tmp/ks/other.seed","usable":true,"reason":null,
  "key_id":"author","key_id_source":"environment",
  "public_key":"23f674f45c1619f060344469423d791c3383fb21785cf227ed7811e04d281c55",
  "binding":"mismatch"}]}"#;

/// MAINTAINER whose key the repository's trust policy has not adopted.
const KS_NOT_ADOPTED: &str = r#"{"schema_version":"key-status-v1","roles":[{"role":"maintainer",
  "source":"seed-file-override","path":"/tmp/ks/m.seed","usable":true,"reason":null,
  "key_id":"maintainer","key_id_source":"default",
  "public_key":"3734a7a32300be15304c43d3536bb81a001252803debd81d5b6c3c9aef99e286",
  "binding":"not-adopted"}]}"#;

/// The four unusable shapes prikk produced, one per `reason`. **`public_key` and `binding` are both
/// `null` in every one**, which is why neither may be a required field.
const KS_UNUSABLE: [(&str, &str); 4] = [
    (
        "missing",
        r#"{"schema_version":"key-status-v1","roles":[{"role":"author","source":"key-directory","path":"/tmp/cfg/prikk/author.seed","usable":false,"reason":"missing","key_id":"author","key_id_source":"default","public_key":null,"binding":null}]}"#,
    ),
    (
        "override-missing",
        r#"{"schema_version":"key-status-v1","roles":[{"role":"author","source":"seed-file-override","path":"/tmp/ks/nope.seed","usable":false,"reason":"override-missing","key_id":"author","key_id_source":"default","public_key":null,"binding":null}]}"#,
    ),
    (
        "readable-by-others (mode 0644)",
        r#"{"schema_version":"key-status-v1","roles":[{"role":"author","source":"seed-file-override","path":"/tmp/ks/loose.seed","usable":false,"reason":"readable-by-others (mode 0644)","key_id":"author","key_id_source":"default","public_key":null,"binding":null}]}"#,
    ),
    (
        "undecodable",
        r#"{"schema_version":"key-status-v1","roles":[{"role":"author","source":"seed-file-override","path":"/tmp/ks/bad.seed","usable":false,"reason":"undecodable","key_id":"author","key_id_source":"default","public_key":null,"binding":null}]}"#,
    ),
];

/// The prikk these `key status` captures were taken from: **0.41**, which is below
/// [`AUTHOR_RETIRED_FROM_MINOR`](crate::version::AUTHOR_RETIRED_FROM_MINOR), so `retired` is not
/// looked for in any of them -- and a capture that predates a field must not be read as though the
/// field were missing from a prikk that writes it (RFC 090 Handoff A §2.2).
const CAPTURED_KEY_STATUS_MINOR: u32 = 41;

#[test]
fn every_binding_prikk_emits_parses_to_its_own_state() {
    for (text, want) in [
        (KS_UNRECORDED, stikk_model::Binding::Unrecorded),
        (KS_MATCHES, stikk_model::Binding::Matches),
        (KS_MISMATCH, stikk_model::Binding::Mismatch),
        (KS_NOT_ADOPTED, stikk_model::Binding::NotAdopted),
    ] {
        let rows = key_status(text, CAPTURED_KEY_STATUS_MINOR).expect("captured 0.41 key status");
        assert_eq!(rows.len(), 1);
        assert!(rows[0].2.usable);
        assert_eq!(rows[0].2.binding, want, "for {text}");
    }
}

/// **prikk's `reason` travels verbatim** (`ER-02`). Four reasons do not become one "not ready".
#[test]
fn each_unusable_reason_is_carried_word_for_word() {
    for (reason, text) in KS_UNUSABLE {
        let rows = key_status(text, CAPTURED_KEY_STATUS_MINOR).expect("captured 0.41 key status");
        assert!(!rows[0].2.usable, "{reason}");
        assert_eq!(rows[0].1.reason.as_deref(), Some(reason));
        // Both are null whenever the seed is unusable — measured on all four.
        assert_eq!(rows[0].1.public_key, None, "{reason}");
        assert_eq!(rows[0].2.binding, stikk_model::Binding::Absent, "{reason}");
    }
}

/// **prikk always has a key id**, defaulting to the role's own name, and says which.
///
/// This is the half of RFC 026 F4 that made the confirmation card render *nothing*: stikk read the id
/// from `PRIKK_<ROLE>_KEY_ID` and got `None` on the default setup, while prikk would have signed as
/// `author` all along.
#[test]
fn the_key_id_is_always_present_and_says_where_it_came_from() {
    let rows = key_status(KS_UNRECORDED, CAPTURED_KEY_STATUS_MINOR).expect("captured");
    assert_eq!(rows[0].1.key_id.as_deref(), Some("author"));
    assert_eq!(rows[0].1.key_id_source.as_deref(), Some("default"));
    let rows = key_status(KS_MATCHES, CAPTURED_KEY_STATUS_MINOR).expect("captured");
    assert_eq!(rows[0].1.key_id_source.as_deref(), Some("environment"));
}

/// A `binding` prikk has not shipped yet reads as `Absent` — **withholding nothing it should grant,
/// claiming nothing it cannot support**, which is the safe direction for an unknown state.
#[test]
fn an_unrecognized_binding_is_absent_rather_than_a_pass_or_a_parse_error() {
    let text = KS_MATCHES.replace("\"matches\"", "\"rebound-by-policy\"");
    let rows = key_status(&text, CAPTURED_KEY_STATUS_MINOR)
        .expect("an unknown binding is not a parse failure");
    assert_eq!(rows[0].2.binding, stikk_model::Binding::Absent);
}

/// **prikk 0.72's own `key status`, with nothing retired** — captured from the installed 0.72.0 in
/// a format-12 repository (`evidence/captures.txt`, the *before* leg). Two fields stikk does not
/// read came with it, `source`/`path` and `temporary_files`, and they are kept exactly as prikk
/// wrote them: a fixture trimmed to what the reader wants proves less than the report it came from.
const KS_72_NOT_RETIRED: &str = r#"{
  "schema_version": "key-status-v1",
  "roles": [
    {
      "role": "author",
      "source": "key-directory",
      "path": "/tmp/before/home/.config/prikk/author.seed",
      "usable": true,
      "reason": null,
      "key_id": "ed25519-f9351bae8e9296a5",
      "key_id_source": "key-file",
      "public_key": "f9351bae8e9296a5ae1f3676816573182c6e430c0c7f7f3ec25807a6c92b9403",
      "binding": "matches",
      "retired": false,
      "temporary_files": []
    },
    {
      "role": "maintainer",
      "source": "key-directory",
      "path": "/tmp/before/home/.config/prikk/maintainer.seed",
      "usable": true,
      "reason": null,
      "key_id": "ed25519-666eb45210b28f70",
      "key_id_source": "key-file",
      "public_key": "666eb45210b28f706792f216ee3472a6b0a186daa0c024eae5d02f88213d23f7",
      "binding": "matches",
      "retired": null,
      "temporary_files": []
    }
  ]
}"#;

/// **The same repository after `prikk trust author retire`** (`evidence/captures.txt`, the *after*
/// leg): one field moves, and **the key stays usable** — `usable: true`, `reason: null`, `binding:
/// "matches"`. That is RFC 090 F3's whole point, and it is why the gate reads this field and not
/// the capability.
const KS_72_RETIRED: &str = r#"{
  "schema_version": "key-status-v1",
  "roles": [
    {
      "role": "author",
      "source": "key-directory",
      "path": "/tmp/after/home/.config/prikk/author.seed",
      "usable": true,
      "reason": null,
      "key_id": "ed25519-f9351bae8e9296a5",
      "key_id_source": "key-file",
      "public_key": "f9351bae8e9296a5ae1f3676816573182c6e430c0c7f7f3ec25807a6c92b9403",
      "binding": "matches",
      "retired": true,
      "temporary_files": []
    },
    {
      "role": "maintainer",
      "source": "key-directory",
      "path": "/tmp/after/home/.config/prikk/maintainer.seed",
      "usable": true,
      "reason": null,
      "key_id": "ed25519-666eb45210b28f70",
      "key_id_source": "key-file",
      "public_key": "666eb45210b28f706792f216ee3472a6b0a186daa0c024eae5d02f88213d23f7",
      "binding": "matches",
      "retired": null,
      "temporary_files": []
    }
  ]
}"#;

/// The author's row for one role, from a `key status` text read at `minor`.
fn author_row(text: &str, minor: u32) -> RoleFacts {
    let rows = key_status(text, minor).expect("prikk 0.72's own key status");
    rows.iter()
        .find(|(name, _, _)| name == "author")
        .expect("the author role")
        .2
}

/// **Both values prikk writes for the author's `retired`, read from prikk's own reports** (RFC 090
/// decision 2).
///
/// The two captures differ in that one field and nothing else that matters here: both keys are
/// `usable` in both, so a reader that answered from usability would answer the same twice.
#[test]
fn the_authors_retired_is_read_from_both_of_prikks_own_reports() {
    let not_retired = author_row(KS_72_NOT_RETIRED, 72);
    let retired = author_row(KS_72_RETIRED, 72);
    assert_eq!(not_retired.retired, Some(false));
    assert_eq!(retired.retired, Some(true));
    assert!(
        not_retired.usable && retired.usable,
        "prikk leaves a retired key usable; if that ever changes, RFC 090 F3's case changes with it"
    );
}

/// **The maintainer's `retired` is `null`, and that is required** — only an author key can be
/// retired, so a boolean there is a state prikk does not have.
#[test]
fn the_maintainers_retired_is_null_and_a_boolean_there_is_refused() {
    let rows = key_status(KS_72_RETIRED, 72).expect("prikk 0.72's own key status");
    let maintainer = rows
        .iter()
        .find(|(name, _, _)| name == "maintainer")
        .expect("the maintainer role")
        .2;
    assert_eq!(maintainer.retired, None);

    // The maintainer's `null` made a `false`: the same word every author row carries, in the row
    // that may not carry it.
    let text = KS_72_RETIRED.replace("\"retired\": null", "\"retired\": false");
    let err = key_status(&text, 72).expect_err("a maintainer cannot be retired");
    let said = err.to_string();
    assert!(said.contains("retired"), "{said}");
    assert!(said.contains("\"false\""), "the value is named: {said}");
    assert!(said.contains("maintainer"), "the role is named: {said}");
}

/// **Every wrong value in the author's row is refused, and the message names the field and the
/// value** (`ER-02`; RFC 090 Handoff A §2.2).
///
/// A missing field is refused for the reason `UD-02` gives: read as absent it would say *not
/// retired*, which is a claim about the repository and not about the version.
#[test]
fn a_retired_the_author_cannot_hold_is_refused_and_named() {
    for (what, text, want) in [
        (
            "null",
            KS_72_RETIRED.replacen("\"retired\": true", "\"retired\": null", 1),
            "\"null\"",
        ),
        (
            "a word",
            KS_72_RETIRED.replacen("\"retired\": true", "\"retired\": \"yes\"", 1),
            "\"yes\"",
        ),
        (
            "a number",
            KS_72_RETIRED.replacen("\"retired\": true", "\"retired\": 1", 1),
            "\"1\"",
        ),
        (
            "an object",
            KS_72_RETIRED.replacen("\"retired\": true", "\"retired\": {\"by\": \"me\"}", 1),
            "an object",
        ),
        (
            "nothing at all",
            KS_72_RETIRED.replacen("      \"retired\": true,\n", "", 1),
            "absent",
        ),
    ] {
        let err = key_status(&text, 72).unwrap_err();
        let said = err.to_string();
        assert!(said.contains("retired"), "{what}: {said}");
        assert!(said.contains("author"), "{what}: the role is named: {said}");
        assert!(said.contains(want), "{what}: the value is named: {said}");
    }
}

/// **The band decides the read, never absence** (RFC 090 Handoff A §2.2).
///
/// Below it the field is not looked for, so a report that predates it reads; at it the field is
/// required, so the same report **fails** — which is what makes the band a band and not a default.
#[test]
fn retired_is_required_at_the_band_and_not_looked_for_below_it() {
    let without = KS_72_RETIRED
        .replacen("      \"retired\": true,\n", "", 1)
        .replacen("      \"retired\": null,\n", "", 1);

    // Below: 0.71's own shape, which has no `retired` at all, reads as it always did.
    for minor in [41, 71] {
        let rows = key_status(&without, minor).expect("a report from before the field");
        assert!(
            rows.iter().all(|(_, _, facts)| facts.retired.is_none()),
            "below the band the field is not looked for"
        );
    }

    // At it: the same text is a report stikk does not understand.
    let err = key_status(&without, crate::version::AUTHOR_RETIRED_FROM_MINOR)
        .expect_err("a 0.72 report without `retired` is not a 0.72 report");
    assert!(err.to_string().contains("retired"), "{err}");

    // And prikk's own 0.72 report reads at the band, which is the run that proves the check above
    // is about the missing field and not about the band itself.
    assert_eq!(
        author_row(KS_72_RETIRED, crate::version::AUTHOR_RETIRED_FROM_MINOR).retired,
        Some(true)
    );
}

/// `public_key` is a 64-hex value and crosses the same boundary every other id does (RFC 026 §2).
#[test]
fn a_malformed_public_key_is_refused_at_the_boundary() {
    let text = KS_MATCHES.replace(
        "946f3fe3409b6881b9cdcc0302417a87dae832bfdc3a2c9ba49e28d8d9c19e66",
        "a",
    );
    let err = key_status(&text, CAPTURED_KEY_STATUS_MINOR)
        .expect_err("a one-character public key is not a shape prikk emits");
    assert!(err.to_string().contains("public_key"), "{err}");
}

// ---------------------------------------------------------------------------------------------
// `worktree-status-report-v1` (RFC 027 decision 2).
//
// **Both fixtures are captured from a real prikk 0.41.0 binary**, 2026-09-13, by RFC 027 Handoff B's
// probe: the real-binary harness's own `Fixture`, its repository moved to the neutral `/tmp/repo`
// before any capture, stdout on prikk's dirty exit (1). Never edited after capture. The rule-breaking
// variants below are **derived from these by one textual substitution each**, so every other byte a
// variant carries is still prikk's.
// ---------------------------------------------------------------------------------------------

/// `prikk worktree-status --ref heads/main --format json` at 0.41.0: `readme.txt` committed and sealed,
/// then rewritten, and an untracked symlink `link.txt -> readme.txt` created beside it (RFC 027 F1's
/// measured shape). `prikk commit` on this tree prints `error: ` followed by exactly `link.txt`'s
/// `refusal`.
pub(in crate::cli_backend) const WORKTREE_SYMLINK_JSON_0_41: &str = r#"{
  "schema_version": "worktree-status-report-v1",
  "repository": "/tmp/repo/.prikk",
  "ref": "heads/main",
  "tracked_files": 1,
  "unchanged_files": 0,
  "clean": false,
  "refused_count": 1,
  "queued_elsewhere": null,
  "changes": [
    {"path": "link.txt", "kind": "untracked", "detail": "worktree file is not in the baseline", "authoring": "refused", "refusal": "precondition not met: link.txt: worktree symlink authoring is out of scope"},
    {"path": "readme.txt", "kind": "modified", "detail": "tracked file bytes differ from the baseline", "authoring": "authored", "refusal": null}
  ],
  "declarations": []
}
"#;

/// `prikk worktree-status --ref heads/other --format json` at 0.41.0, on a repository whose active WAL
/// holds one unsealed patch for `heads/main` (RFC 027 F6's measured shape). The prose report for the same
/// tree carries prikk's warning sentence; this one carries the ref and nothing more.
const WORKTREE_QUEUED_JSON_0_41: &str = r#"{
  "schema_version": "worktree-status-report-v1",
  "repository": "/tmp/repo/.prikk",
  "ref": "heads/other",
  "tracked_files": 0,
  "unchanged_files": 0,
  "clean": false,
  "refused_count": 0,
  "queued_elsewhere": "heads/main",
  "changes": [
    {"path": "readme.txt", "kind": "untracked", "detail": "worktree file is not in the baseline", "authoring": "authored", "refusal": null}
  ],
  "declarations": []
}
"#;

/// `prikk worktree-status --format json` at **0.70.0**, captured by the architect's `m70.sh` (W2):
/// a repository made inside the worktree, with one real change beside it. The repository path is
/// the capture's, shortened to `/tmp/repo/.prikk` as the two fixtures above are.
///
/// **This is the only 0.70-shaped capture in this file**, and it is here because RFC 086 decision
/// 8's field exists nowhere below the band.
const WORKTREE_SKIPPED_JSON_0_70: &str = r#"{
  "schema_version": "worktree-status-report-v1",
  "repository": "/tmp/repo/.prikk",
  "ref": "heads/main",
  "current_branch": "heads/main",
  "tracked_files": 1,
  "unchanged_files": 1,
  "clean": false,
  "refused_count": 0,
  "refused_declaration_count": 0,
  "queued_elsewhere": null,
  "behind_ref": null,
  "changes": [
    {"path": "b.txt", "kind": "untracked", "detail": "worktree file is not in the baseline", "authoring": "authored", "refusal": null}
  ],
  "skipped": [
    {"path": "sub/.prikk", "kind": "nested-repository", "detail": "a nested repository's own `.prikk`: it is not part of this repository, and commit never reads it"}
  ],
  "declarations": []
}
"#;

/// `fixture` with `from` replaced once by `to` — and a failure, not a silent no-op, if `from` is not
/// there, so a variant cannot quietly become a copy of the capture.
pub(in crate::cli_backend) fn variant(fixture: &str, from: &str, to: &str) -> String {
    assert!(
        fixture.contains(from),
        "variant source text {from:?} is not in the fixture"
    );
    fixture.replacen(from, to, 1)
}

/// **RFC 086 decision 8: what prikk left out, read at 0.70 and not below it.**
///
/// - **a kind stikk has not seen is read and carried**, because nothing matches on `kind` -- the
///   rule [`crate::WorktreeEntry::kind`] already carries, so a kind prikk adds later reaches the
///   screen instead of refusing the whole report;
/// - **a report with no `skipped` is refused** at the band: an absent array would read as *"prikk
///   left nothing out"*, and an empty one is the report of zero (`UD-02`, `C-T2c'`);
/// - **at 0.69 the field is not read at all**, even when it is there -- the band decides, not the
///   document.
///
/// **The run that fails it:** the reader with the band removed. At 0.69 it would then carry an
/// entry from a release whose shape this handoff never measured, and the *"no `skipped`"* case
/// would pass by reading an absence as zero.
#[test]
fn rfc086_what_prikk_left_out_is_read_at_0_70_only() {
    let at_the_band = crate::WORKTREE_SKIPPED_FROM_MINOR;

    let read = worktree_status(WORKTREE_SKIPPED_JSON_0_70, at_the_band).expect("parses at 0.70");
    assert_eq!(
        read.skipped,
        vec![crate::SkippedPath {
            path: "sub/.prikk".to_string(),
            kind: "nested-repository".to_string(),
            detail: "a nested repository's own `.prikk`: it is not part of this repository, and \
                     commit never reads it"
                .to_string(),
        }],
        "prikk's path, word and sentence, each as prikk wrote it"
    );
    assert_eq!(
        read.entries.len(),
        1,
        "and the real change beside it is still a change"
    );

    // A kind stikk has never seen, carried rather than refused.
    let unknown = variant(
        WORKTREE_SKIPPED_JSON_0_70,
        "\"kind\": \"nested-repository\"",
        "\"kind\": \"something-prikk-added-later\"",
    );
    let read = worktree_status(&unknown, at_the_band).expect("an unknown kind is not a refusal");
    assert_eq!(
        read.skipped.first().map(|path| path.kind.as_str()),
        Some("something-prikk-added-later"),
        "prikk's word, carried"
    );

    // No `skipped` at all, at the band: refused, not read as nothing.
    let missing = variant(
        WORKTREE_SKIPPED_JSON_0_70,
        "  \"skipped\": [\n    {\"path\": \"sub/.prikk\", \"kind\": \"nested-repository\", \"detail\": \"a nested repository's own `.prikk`: it is not part of this repository, and commit never reads it\"}\n  ],\n",
        "",
    );
    let err = worktree_status(&missing, at_the_band)
        .expect_err("at the band an absent `skipped` is a shape error");
    assert!(matches!(err, StikkError::Environment { .. }), "{err:?}");
    assert!(err.to_string().contains("skipped"), "{err}");

    // An empty array is the report of zero, and reads.
    let empty = variant(
        WORKTREE_SKIPPED_JSON_0_70,
        "{\"path\": \"sub/.prikk\", \"kind\": \"nested-repository\", \"detail\": \"a nested repository's own `.prikk`: it is not part of this repository, and commit never reads it\"}",
        "",
    );
    assert!(
        worktree_status(&empty, at_the_band)
            .expect("an empty array parses")
            .skipped
            .is_empty(),
        "prikk saying it left nothing out"
    );

    // And one below the band: the field is not read, present or not.
    assert!(
        worktree_status(WORKTREE_SKIPPED_JSON_0_70, at_the_band - 1)
            .expect("parses at 0.69")
            .skipped
            .is_empty(),
        "below the band stikk does not read it, even where prikk sent it"
    );
    assert!(
        worktree_status(&missing, at_the_band - 1)
            .expect("and a report without it parses below the band")
            .skipped
            .is_empty()
    );
}

#[test]
fn a_refused_symlink_reads_with_prikks_reason_verbatim() {
    let s = worktree_status(WORKTREE_SYMLINK_JSON_0_41, 41).expect("parses");
    assert_eq!(s.reff, "heads/main");
    assert!(!s.clean);
    assert_eq!((s.tracked, s.unchanged), (1, 0));
    assert_eq!(s.refused, Some(1));
    assert_eq!(s.queued_elsewhere, None);
    assert_eq!(s.entries.len(), 2, "entries were {:?}", s.entries);

    let link = s
        .entries
        .iter()
        .find(|e| e.path == "link.txt")
        .expect("link.txt");
    assert_eq!(link.kind, "untracked");
    assert_eq!(
        link.authoring,
        Authoring::Refused(
            "precondition not met: link.txt: worktree symlink authoring is out of scope".into()
        ),
        "the reason is prikk's string, byte for byte"
    );
    // `detail`, not the prose line: no `[refused: ...]` suffix rides in the note.
    assert_eq!(link.note, "worktree file is not in the baseline");

    let readme = s
        .entries
        .iter()
        .find(|e| e.path == "readme.txt")
        .expect("readme.txt");
    assert_eq!(readme.kind, "modified");
    assert_eq!(readme.authoring, Authoring::Authored);

    // Per-kind counts, derived from the same list prikk's own counters come from.
    assert_eq!(
        (s.modified, s.missing, s.untracked, s.unsupported),
        (1, 0, 1, 0)
    );
}

#[test]
fn queued_elsewhere_reads_as_the_typed_ref() {
    let s = worktree_status(WORKTREE_QUEUED_JSON_0_41, 41).expect("parses");
    assert_eq!(s.reff, "heads/other");
    assert_eq!(
        s.queued_elsewhere,
        Some(QueuedElsewhere::Ref("heads/main".into())),
        "JSON carries the ref, never a sentence stikk would then have to pretend is prikk's"
    );
    assert_eq!(s.refused, Some(0), "a JSON report of zero is a real zero");
    assert_eq!(s.entries[0].authoring, Authoring::Authored);
}

#[test]
fn the_worktree_report_schema_is_checked_first() {
    let text = variant(
        WORKTREE_SYMLINK_JSON_0_41,
        "worktree-status-report-v1",
        "worktree-status-report-v2",
    );
    let err = worktree_status(&text, 42).unwrap_err();
    assert_eq!(err.class(), "environment");
    assert!(
        err.to_string().contains("worktree-status-report-v2"),
        "{err}"
    );
}

#[test]
fn only_prikks_two_authoring_pairs_are_read() {
    let refused_reason = r#""authoring": "refused", "refusal": "precondition not met: link.txt: worktree symlink authoring is out of scope""#;
    let authored = r#""authoring": "authored", "refusal": null"#;
    let illegal = [
        // "refused" with no reason is not a verdict stikk can show.
        variant(
            WORKTREE_SYMLINK_JSON_0_41,
            refused_reason,
            r#""authoring": "refused", "refusal": null"#,
        ),
        // "authored" with a reason contradicts itself.
        variant(
            WORKTREE_SYMLINK_JSON_0_41,
            authored,
            r#""authoring": "authored", "refusal": "why""#,
        ),
        // A third verdict word.
        variant(
            WORKTREE_SYMLINK_JSON_0_41,
            authored,
            r#""authoring": "deferred", "refusal": null"#,
        ),
        // `refusal` absent rather than null.
        variant(
            WORKTREE_SYMLINK_JSON_0_41,
            authored,
            r#""authoring": "authored""#,
        ),
    ];
    for text in illegal {
        let err = worktree_status(&text, 42).expect_err("an illegal authoring pair must not parse");
        assert_eq!(err.class(), "environment", "{err}");
    }
}

#[test]
fn a_refused_count_that_disagrees_with_the_entries_is_refused() {
    for count in ["0", "2"] {
        let text = variant(
            WORKTREE_SYMLINK_JSON_0_41,
            r#""refused_count": 1"#,
            &format!(r#""refused_count": {count}"#),
        );
        let err = worktree_status(&text, 42).expect_err("no number is picked between the two");
        assert_eq!(err.class(), "environment");
        assert!(err.to_string().contains("refused_count"), "{err}");
    }
}

#[test]
fn a_missing_queued_elsewhere_is_refused_not_read_as_nothing_queued() {
    let text = variant(
        WORKTREE_SYMLINK_JSON_0_41,
        "  \"queued_elsewhere\": null,\n",
        "",
    );
    let err = worktree_status(&text, 42).expect_err("absence is not null");
    assert_eq!(err.class(), "environment");
    assert!(err.to_string().contains("queued_elsewhere"), "{err}");
}

#[test]
fn the_ref_and_the_queued_ref_are_validated_as_ref_names() {
    // The JSON escape `` decodes to BEL — a control character no ref name may carry.
    let bad_ref = variant(
        WORKTREE_SYMLINK_JSON_0_41,
        r#""ref": "heads/main""#,
        r#""ref": "heads/main""#,
    );
    assert_eq!(
        worktree_status(&bad_ref, 42).unwrap_err().class(),
        "environment"
    );

    let bad_queued = variant(
        WORKTREE_QUEUED_JSON_0_41,
        r#""queued_elsewhere": "heads/main""#,
        r#""queued_elsewhere": """#,
    );
    assert_eq!(
        worktree_status(&bad_queued, 42).unwrap_err().class(),
        "environment"
    );
}

#[test]
fn at_0_41_an_unsupported_path_is_carried_as_reported_not_validated() {
    // **A prikk 0.41 fact, kept true of 0.41** (RFC 029 Handoff A §5): 0.41 marked these `authored`
    // with an absolute path. 0.42 marks them refused, relative — see
    // `at_0_42_every_unsupported_path_reads_as_refused_with_prikks_reason`.
    // RFC 027 decision 2: an `unsupported-path` entry's path is by definition not a safe repository
    // path — absolute, and here with a backslash and prikk's U+FFFD (the JSON escapes `\\` and
    // `�`). Validating it would drop F0's entries a second way. `authored`, as prikk 0.41 marks
    // these (F5).
    let text = variant(
        WORKTREE_SYMLINK_JSON_0_41,
        r#"{"path": "link.txt", "kind": "untracked", "detail": "worktree file is not in the baseline", "authoring": "refused", "refusal": "precondition not met: link.txt: worktree symlink authoring is out of scope"}"#,
        r#"{"path": "/tmp/repo/back\\sl�sh.txt", "kind": "unsupported-path", "detail": "worktree path is not representable as a safe Prikk path", "authoring": "authored", "refusal": null}"#,
    );
    let text = variant(&text, r#""refused_count": 1"#, r#""refused_count": 0"#);
    let s = worktree_status(&text, 42).expect("parses");
    let entry = s
        .entries
        .iter()
        .find(|e| e.kind == "unsupported-path")
        .expect("listed");
    assert_eq!(entry.path, "/tmp/repo/back\\sl\u{fffd}sh.txt");
    assert_eq!(s.unsupported, 1);
}

// ---------------------------------------------------------------------------------------------
// prikk 0.42 (RFC 029 Handoff A §4–§5). Captured, never written: a real 0.42.0 binary, the harness's
// own `Fixture`, moved to the neutral `/tmp/repo` before capture, nothing edited after.
// ---------------------------------------------------------------------------------------------

/// `prikk worktree-status --ref heads/main --format json` at **0.42.0**, 2026-09-13: `readme.txt` committed
/// and sealed, then three names prikk cannot represent written beside it — `back\slash.txt`, a name with
/// the byte `0xFF`, and `nested/sub\dir.txt`. Stdout on prikk's dirty exit (1).
///
/// **What moved since 0.41** (RFC 029 F-table): every `unsupported-path` entry is `"refused"` with
/// `commit`'s own text and counted in `refused_count`, and `path` is relative to the worktree. At 0.41
/// the same names were `"authored"` and absolute (`WORKTREE_UNSUPPORTED_0_41_FIXTURE`).
const WORKTREE_UNSUPPORTED_JSON_0_42: &str = r#"{
  "schema_version": "worktree-status-report-v1",
  "repository": "/tmp/repo/.prikk",
  "ref": "heads/main",
  "current_branch": "heads/main",
  "tracked_files": 1,
  "unchanged_files": 1,
  "clean": false,
  "refused_count": 3,
  "queued_elsewhere": null,
  "changes": [
    {"path": "back\\slash.txt", "kind": "unsupported-path", "detail": "worktree path is not representable as a safe Prikk path: invalid name: backslashes are not allowed in repository paths", "authoring": "refused", "refusal": "invalid name: backslashes are not allowed in repository paths"},
    {"path": "bad�name.txt", "kind": "unsupported-path", "detail": "worktree path is not representable as a safe Prikk path: invalid name: worktree path is not valid UTF-8: bad�name.txt", "authoring": "refused", "refusal": "invalid name: worktree path is not valid UTF-8: bad�name.txt"},
    {"path": "nested/sub\\dir.txt", "kind": "unsupported-path", "detail": "worktree path is not representable as a safe Prikk path: invalid name: backslashes are not allowed in repository paths", "authoring": "refused", "refusal": "invalid name: backslashes are not allowed in repository paths"}
  ],
  "declarations": []
}
"#;

/// `prikk log --ref heads/main --format json` at **0.42.0**, 2026-09-13, with `.prikk/current-branch`
/// malformed (`heads/main`, no newline) and `--ref` given explicitly, so prikk answers with
/// `"current_branch": null`. **Kept so that a reader which someday requires the field fails a test, not
/// a user** (RFC 029 Handoff A §4.3).
const LOG_CURRENT_BRANCH_NULL_0_42: &str = r#"{
  "schema_version": "log-report-v1",
  "repository": "/tmp/repo/.prikk",
  "ref": "heads/main",
  "current_branch": null,
  "blocks": [
    {
      "block_id": "a1f061a21cc916a9d85275ad9dba207f798df4b154e7a67c213a37044c5caaf1",
      "ref_state_id": "ca027b8ca6ee25ecf032eb8bda8c259057910d486849f3985ffbafdefe9acbdb",
      "update_seq": 1,
      "kind": "Root",
      "rollback_block": false,
      "parent_count": 0,
      "patch_count": 1,
      "rollback_patch_count": 0,
      "required_attestation_count": 0,
      "patch_messages": [
        {"patch_id": "319961d778c4ef2829dcf619ae2eae08c6c91cbb023c8fa65ca10e81d6b55fdf", "message": "first patch"}
      ],
      "previous_ref_state_id": null
    }
  ]
}
"#;

#[test]
fn at_0_42_every_unsupported_path_reads_as_refused_with_prikks_reason() {
    // RFC 029 Handoff A §5. prikk 0.42 began reporting unrepresentable names as refused — the answer
    // RFC 027's Q1 ruling (b) waited for. Nothing in stikk's reader changed to read it.
    let s = worktree_status(WORKTREE_UNSUPPORTED_JSON_0_42, 42).expect("captured 0.42 report");
    assert_eq!(s.unsupported, 3);
    assert_eq!(s.refused, Some(3), "refused_count counts them");
    let mut paths: Vec<&str> = Vec::new();
    for entry in &s.entries {
        assert_eq!(entry.kind, "unsupported-path", "{entry:?}");
        let Authoring::Refused(reason) = &entry.authoring else {
            panic!("0.42 marks every unsupported-path refused: {entry:?}");
        };
        assert!(
            entry.note.ends_with(reason.as_str()),
            "prikk's detail ends with commit's own reason: {entry:?}"
        );
        assert!(
            !entry.path.starts_with('/'),
            "0.42 reports the path relative to the worktree: {entry:?}"
        );
        paths.push(&entry.path);
    }
    paths.sort_unstable();
    assert_eq!(
        paths,
        [
            "back\\slash.txt",
            "bad\u{fffd}name.txt",
            "nested/sub\\dir.txt"
        ]
    );
    let backslash = s
        .entries
        .iter()
        .find(|e| e.path == "back\\slash.txt")
        .expect("listed");
    assert_eq!(
        backslash.authoring,
        Authoring::Refused("invalid name: backslashes are not allowed in repository paths".into())
    );
}

#[test]
fn a_0_42_json_report_whose_current_branch_is_null_still_reads() {
    // RFC 029 Handoff A §4.3: stikk reads no `current_branch` at A; a `null` there must not fail a read.
    assert!(LOG_CURRENT_BRANCH_NULL_0_42.contains("\"current_branch\": null"));
    let h = history(LOG_CURRENT_BRANCH_NULL_0_42, 41).expect("captured 0.42 log report");
    assert_eq!(h.reff, "heads/main");
    assert_eq!(h.blocks.len(), 1);
}

// ---------------------------------------------------------------------------------------------
// RFC 030 amendment A1 — `declarations`, read and required.
// ---------------------------------------------------------------------------------------------

/// `prikk worktree-status --ref heads/main --format json` at **0.42.0**, 2026-09-15 (RFC 030 handoff v2
/// §5a, M7): the harness's `Fixture` with `a.txt` committed and sealed, moved to the neutral `/tmp/repo`
/// before capture; then `mv a.txt b.txt` in the shell, then `prikk mv a.txt b.txt`, which printed
/// `declared a.txt -> b.txt (already moved on disk; no bytes touched)`. Stdout on prikk's dirty exit (1).
/// Nothing edited after capture.
///
/// **The shape that made declarations part of what commit's confirmation compares**: the same two
/// `changes` a preview taken before `prikk mv` lists, and one declaration that makes `commit` author
/// `rename-path a.txt -> b.txt`.
const WORKTREE_DECLARATION_JSON_0_42: &str = r#"{
  "schema_version": "worktree-status-report-v1",
  "repository": "/tmp/repo/.prikk",
  "ref": "heads/main",
  "current_branch": "heads/main",
  "tracked_files": 2,
  "unchanged_files": 1,
  "clean": false,
  "refused_count": 0,
  "queued_elsewhere": null,
  "changes": [
    {"path": "a.txt", "kind": "missing", "detail": "tracked file is absent from the worktree", "authoring": "authored", "refusal": null},
    {"path": "b.txt", "kind": "untracked", "detail": "worktree file is not in the baseline", "authoring": "authored", "refusal": null}
  ],
  "declarations": [
    {"old_path": "a.txt", "new_path": "b.txt"}
  ]
}
"#;

#[test]
fn a_0_42_declaration_is_read_beside_the_entries_it_leaves_unchanged() {
    let s = worktree_status(WORKTREE_DECLARATION_JSON_0_42, 42).expect("captured 0.42 report");
    assert_eq!(
        s.declarations,
        vec![RenameDeclaration {
            // The 0.42 capture predates prikk's own verdict, and the reader is told so.
            resolution: None,
            refusal: None,
            content_changed: None,
            mode_changed: None,
            // The 0.42 capture predates prikk's own verdict, and the reader is told so.
            old_path: "a.txt".into(),
            new_path: "b.txt".into(),
        }]
    );
    let entries: Vec<(&str, &str)> = s
        .entries
        .iter()
        .map(|e| (e.kind.as_str(), e.path.as_str()))
        .collect();
    assert_eq!(entries, [("missing", "a.txt"), ("untracked", "b.txt")]);
}

#[test]
fn the_other_json_worktree_fixtures_report_no_declarations() {
    for (name, text) in [
        ("WORKTREE_SYMLINK_JSON_0_41", WORKTREE_SYMLINK_JSON_0_41),
        ("WORKTREE_QUEUED_JSON_0_41", WORKTREE_QUEUED_JSON_0_41),
        (
            "WORKTREE_UNSUPPORTED_JSON_0_42",
            WORKTREE_UNSUPPORTED_JSON_0_42,
        ),
    ] {
        let s = worktree_status(text, 42).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert!(s.declarations.is_empty(), "{name}: {:?}", s.declarations);
    }
}

#[test]
fn a_missing_declarations_array_is_refused_not_read_as_none() {
    // Its absence cannot mean "none": a declaration changes what commit authors without changing `changes`.
    let text = variant(
        WORKTREE_SYMLINK_JSON_0_41,
        r#""declarations": []"#,
        r#""declarations_moved": []"#,
    );
    let err = worktree_status(&text, 42).expect_err("a report without its declarations");
    assert_eq!(err.class(), "environment");
    assert!(err.to_string().contains("declarations"), "{err}");
}

#[test]
fn a_declaration_without_both_paths_is_refused() {
    let text = variant(
        WORKTREE_DECLARATION_JSON_0_42,
        r#""new_path": "b.txt""#,
        r#""destination": "b.txt""#,
    );
    let err = worktree_status(&text, 42).expect_err("a declaration missing new_path");
    assert_eq!(err.class(), "environment");
    assert!(err.to_string().contains("new_path"), "{err}");
}

// ---------------------------------------------------------------------------------------------
// RFC 028 Handoff A: `status --format json`'s queue (`status-report-v1`), prikk >= 0.39.
// ---------------------------------------------------------------------------------------------

// Captured verbatim from a real prikk 0.42.0 binary on 2026-09-15T05:46Z, from a neutral `/tmp/repo` (RFC 028 Handoff A §2):
// two patches committed onto a sealed `heads/main`: `add b`, then `prikk mv a.txt c.txt` and `rename a to c`.
// Capture file: `status-queue-two-patch-0.42.json`.
const STATUS_QUEUE_TWO_PATCH_0_42: &str = r#"{
  "schema_version": "status-report-v1",
  "repository": "/tmp/repo/.prikk",
  "active_wal_records": 2,
  "trailing_partial_wal_bytes": 0,
  "heads_main_ref_state": "20444fe9438c81bffa57c9b1ddf7b59f6a1bb57ea18f2d0833d019f7e0a9fb29",
  "current_branch": "heads/main",
  "queue": {
    "count": 2,
    "target_ref": "heads/main",
    "target_ref_status": null,
    "threshold_status": "none",
    "warn_threshold": 800,
    "hard_limit": 1000,
    "patches": [
      {"patch_id": "493e58168d7759ee72dd98f21f428a6b3f82023e519830a1ad9fa76f684c1a1a", "message": "add b", "operations": [
        {"kind": "create-file", "paths": [{"path": "b.txt"}]}
      ]},
      {"patch_id": "71c62d0a05e58564356ee39573c0baba7abac83f87553c0b7f00c417089d2478", "message": "rename a to c", "operations": [
        {"kind": "rename-path", "paths": [{"path": "a.txt"},{"path": "c.txt"}], "author_key_id": "author"}
      ]}
    ]
  }
}
"#;

// Captured verbatim from a real prikk 0.42.0 binary on 2026-09-15T05:46Z, from a neutral `/tmp/repo` (RFC 028 Handoff A §2):
// `doc.txt` committed and sealed; then edited and committed (`edit doc`); then deleted and committed (`delete doc`) — `STATUS_JSON_UNRESOLVED_NODE_0_38_FIXTURE`'s recipe, now with messages.
// Capture file: `status-queue-unresolved-node-0.42.json`.
const STATUS_QUEUE_UNRESOLVED_NODE_0_42: &str = r#"{
  "schema_version": "status-report-v1",
  "repository": "/tmp/repo/.prikk",
  "active_wal_records": 2,
  "trailing_partial_wal_bytes": 0,
  "heads_main_ref_state": "983f0990e322a10333897533deca9d3911d70da14597f240a5335cd85c73d594",
  "current_branch": "heads/main",
  "queue": {
    "count": 2,
    "target_ref": "heads/main",
    "target_ref_status": null,
    "threshold_status": "none",
    "warn_threshold": 800,
    "hard_limit": 1000,
    "patches": [
      {"patch_id": "af0fb3f2d7c2b509c7383a23a1c387a2134fdad26f825f3ad446c0c5a7c59029", "message": "edit doc", "operations": [
        {"kind": "edit-text", "paths": [{"unresolved_node_id": "751ae57a14ec0a61402a5118108c41dedd8e5d409c716faaa79a584c2edea6e1"}]}
      ]},
      {"patch_id": "1cab8c21fe1639c54e2f8521ecbfcd53f057bfce9567e0a3991b4a40f222048e", "message": "delete doc", "operations": [
        {"kind": "delete-node", "paths": [{"path": "doc.txt"}]}
      ]}
    ]
  }
}
"#;

// Captured verbatim from a real prikk 0.41.0 binary on 2026-09-15T05:46Z, from a neutral `/tmp/repo` (RFC 028 Handoff A §2):
// the same two-patch recipe as `STATUS_QUEUE_TWO_PATCH_0_42`, on prikk 0.41.0: no `message` field, and no `current_branch`.
// Capture file: `status-queue-two-patch-0.41.json`.
const STATUS_QUEUE_TWO_PATCH_0_41: &str = r#"{
  "schema_version": "status-report-v1",
  "repository": "/tmp/repo/.prikk",
  "active_wal_records": 2,
  "trailing_partial_wal_bytes": 0,
  "heads_main_ref_state": "309e32e147c9c34528917a1a50cedbdce114ac6936d047f6c7cbee5a69b80dbf",
  "queue": {
    "count": 2,
    "target_ref": "heads/main",
    "target_ref_status": null,
    "threshold_status": "none",
    "warn_threshold": 800,
    "hard_limit": 1000,
    "patches": [
      {"patch_id": "49d234ae86c48f9126a84acc26d847836b361d8a923081b16188bcc16293e15f", "operations": [
        {"kind": "create-file", "paths": [{"path": "b.txt"}]}
      ]},
      {"patch_id": "80ed9246a501996bfc41b1d9ff0d3f6a7e36d636e47e3d8be08a7c6e73e0ae14", "operations": [
        {"kind": "rename-path", "paths": [{"path": "a.txt"},{"path": "c.txt"}], "author_key_id": "author"}
      ]}
    ]
  }
}
"#;

// Captured verbatim from a real prikk 0.42.0 binary on 2026-09-15T05:46Z, from a neutral `/tmp/repo` (RFC 028 Handoff A §2):
// one patch committed on a fresh repository, read with `PRIKK_ACTIVE_PATCH_WARN=1` (RFC 028 F3's recipe).
// Capture file: `status-queue-warn-0.42.json`.
const STATUS_QUEUE_WARN_0_42: &str = r#"{
  "schema_version": "status-report-v1",
  "repository": "/tmp/repo/.prikk",
  "active_wal_records": 1,
  "trailing_partial_wal_bytes": 0,
  "heads_main_ref_state": null,
  "current_branch": "heads/main",
  "queue": {
    "count": 1,
    "target_ref": "heads/main",
    "target_ref_status": null,
    "threshold_status": "warn",
    "warn_threshold": 1,
    "hard_limit": 1000,
    "patches": [
      {"patch_id": "3829ccfb080c07011497119384f429bbcf32395695bfc6030dc3fe20da56f321", "message": "one patch", "operations": [
        {"kind": "create-file", "paths": [{"path": "w.txt"}]}
      ]}
    ]
  }
}
"#;

// Captured verbatim from a real prikk 0.42.0 binary on 2026-09-15T05:46Z, from a neutral `/tmp/repo` (RFC 028 Handoff A §2):
// a freshly initialised repository with nothing queued.
// Capture file: `status-queue-empty-0.42.json`.
const STATUS_QUEUE_EMPTY_0_42: &str = r#"{
  "schema_version": "status-report-v1",
  "repository": "/tmp/repo/.prikk",
  "active_wal_records": 0,
  "trailing_partial_wal_bytes": 0,
  "heads_main_ref_state": null,
  "current_branch": "heads/main",
  "queue": {
    "count": 0,
    "target_ref": null,
    "target_ref_status": null,
    "threshold_status": null,
    "warn_threshold": null,
    "hard_limit": null,
    "patches": []
  }
}
"#;

// Captured verbatim from a real prikk 0.42.0 binary on 2026-09-15T05:46Z, from a neutral `/tmp/repo` (RFC 028 Handoff A §2):
// the two-patch recipe committed by prikk 0.41.0, then read by prikk 0.42.0. **Both messages are present**: 0.41 already stored them, so this is not a route to a `null` message.
// Capture file: `status-queue-written-0.41-read-0.42.json`.
const STATUS_QUEUE_WRITTEN_0_41_READ_0_42: &str = r#"{
  "schema_version": "status-report-v1",
  "repository": "/tmp/repo/.prikk",
  "active_wal_records": 2,
  "trailing_partial_wal_bytes": 0,
  "heads_main_ref_state": "2d84fce3caa5c24f8e6dadb0988b21a3364ed4934139a740d7b0c51aa6ae3544",
  "current_branch": "heads/main",
  "queue": {
    "count": 2,
    "target_ref": "heads/main",
    "target_ref_status": null,
    "threshold_status": "none",
    "warn_threshold": 800,
    "hard_limit": 1000,
    "patches": [
      {"patch_id": "465da48a7dfdb54b26ce003ba2a18f4d8113bc618eb8a9b54f0b479554197714", "message": "add b", "operations": [
        {"kind": "create-file", "paths": [{"path": "b.txt"}]}
      ]},
      {"patch_id": "e212f78fa7622fc41ddf2421e83d45c5eeab41a1395a12479d4fd2b63b9a431c", "message": "rename a to c", "operations": [
        {"kind": "rename-path", "paths": [{"path": "a.txt"},{"path": "c.txt"}], "author_key_id": "author"}
      ]}
    ]
  }
}
"#;

// Captured verbatim from a real prikk 0.42.0 binary on 2026-09-15T05:50Z, from a neutral `/tmp/repo` (RFC 028 Handoff A §2):
// one patch committed, then **constructed state**: `.prikk/active/default/ref-name` emptied in a scratch repository, since prikk's CLI cannot produce it. prikk's output is verbatim.
// Capture file: `status-queue-missing-metadata-0.42.json`.
const STATUS_QUEUE_MISSING_METADATA_0_42: &str = r#"{
  "schema_version": "status-report-v1",
  "repository": "/tmp/repo/.prikk",
  "active_wal_records": 1,
  "trailing_partial_wal_bytes": 0,
  "heads_main_ref_state": null,
  "current_branch": "heads/main",
  "queue": {
    "count": 1,
    "target_ref": null,
    "target_ref_status": "missing-metadata",
    "threshold_status": "none",
    "warn_threshold": 800,
    "hard_limit": 1000,
    "patches": [
      {"patch_id": "a1fe84d365fd2bdbf237253fccbef77dd850463dd14c60f4d38e516037ce29bf", "message": "queued", "operations": [
        {"kind": "create-file", "paths": [{"path": "q.txt"}]}
      ]}
    ]
  }
}
"#;

// Captured verbatim from a real prikk 0.42.0 binary on 2026-09-15T05:50Z, from a neutral `/tmp/repo` (RFC 028 Handoff A §2):
// one patch committed, then **constructed state**: `.prikk/active/default/ref-name` set to `not a ref` in a scratch repository. prikk's output is verbatim.
// Capture file: `status-queue-malformed-metadata-0.42.json`.
const STATUS_QUEUE_MALFORMED_METADATA_0_42: &str = r#"{
  "schema_version": "status-report-v1",
  "repository": "/tmp/repo/.prikk",
  "active_wal_records": 1,
  "trailing_partial_wal_bytes": 0,
  "heads_main_ref_state": null,
  "current_branch": "heads/main",
  "queue": {
    "count": 1,
    "target_ref": null,
    "target_ref_status": "malformed-metadata",
    "threshold_status": "none",
    "warn_threshold": 800,
    "hard_limit": 1000,
    "patches": [
      {"patch_id": "a1fe84d365fd2bdbf237253fccbef77dd850463dd14c60f4d38e516037ce29bf", "message": "queued", "operations": [
        {"kind": "create-file", "paths": [{"path": "q.txt"}]}
      ]}
    ]
  }
}
"#;

/// **Constructed, not captured.** No honest capture produced a `null` message: prikk 0.42 requires `-m`,
/// and a queue committed by 0.41 carries its messages when 0.42 reads it
/// (`STATUS_QUEUE_WRITTEN_0_41_READ_0_42`). prikk's emitter writes `null` for a patch with no message
/// (`output/status.rs` at the 0.42.0 tag), so this is `STATUS_QUEUE_WARN_0_42` with that one value
/// replaced — the only case in this section tested against a literal stikk wrote.
fn constructed_null_message_0_42() -> String {
    STATUS_QUEUE_WARN_0_42.replace(r#""message": "one patch""#, r#""message": null"#)
}

/// **prikk 0.72's own `status`, with the author key retired** — captured from the installed 0.72.0
/// in a format-12 repository (`evidence/captures.txt`, the *after* leg). The queued patch was
/// committed before the retirement, which is why prikk's verdict on it is `retired` and not
/// `invalid`.
const STATUS_QUEUE_0_72_RETIRED: &str = r#"{
  "schema_version": "status-report-v1",
  "repository": "/tmp/after/repo/.prikk",
  "active_wal_records": 1,
  "trailing_partial_wal_bytes": 0,
  "heads_main_ref_state": "b215780ab5226386d00bc595e916925d1245ff9cce46ee09385b1482b1287512",
  "current_branch": "heads/main",
  "provisional_worktree": null,
  "interrupted_materialization": null,
  "queue": {
    "count": 1,
    "target_ref": "heads/main",
    "target_ref_status": null,
    "threshold_status": "none",
    "warn_threshold": 800,
    "hard_limit": 1000,
    "already_sealed": null,
    "patches": [
      {"patch_id": "4a31438918eaa2c0f5c7bc53377178324b69d030863e1fb27453639109d4e7ec", "message": "two", "author": {"outcome": "retired", "key_id": "ed25519-f9351bae8e9296a5", "public_key": "f9351bae8e9296a5ae1f3676816573182c6e430c0c7f7f3ec25807a6c92b9403"}, "operations": [
        {"kind": "edit-text", "paths": [{"path": "a.txt"}]}
      ]}
    ]
  }
}"#;

/// The one queued patch's author, from a `status` text read at `minor`.
fn queued_author_at(text: &str, minor: u32) -> crate::QueuedAuthor {
    queue_at(text, minor).patches[0].author
}

/// **Every word prikk writes, read from prikk's own report** (RFC 090 decision 3): `retired` as
/// captured, and the other four by putting each word where prikk put that one.
///
/// **Only `retired` and `sound` were produced by a real repository on this machine** (`sound` in
/// the same capture's *before* leg): `invalid`, `unverifiable` and `unreadable` need key records
/// stikk cannot make without `prikk key` commands it may never run (`C-I1e`). Each is read here
/// from prikk's own shape with its own word, and the record says which is which rather than
/// implying five measurements.
#[test]
fn every_author_outcome_prikk_writes_is_read_as_its_own() {
    assert_eq!(
        queued_author_at(STATUS_QUEUE_0_72_RETIRED, 72),
        crate::QueuedAuthor::Outcome(crate::AuthorOutcome::Retired),
        "prikk's own capture"
    );
    for outcome in [
        crate::AuthorOutcome::Sound,
        crate::AuthorOutcome::Unverifiable,
        crate::AuthorOutcome::Invalid,
        crate::AuthorOutcome::Unreadable,
        crate::AuthorOutcome::Retired,
    ] {
        let text = STATUS_QUEUE_0_72_RETIRED.replace(
            "\"outcome\": \"retired\"",
            &format!("\"outcome\": {:?}", outcome.as_id()),
        );
        assert_eq!(
            queued_author_at(&text, 72),
            crate::QueuedAuthor::Outcome(outcome),
            "{}",
            outcome.as_id()
        );
        // The word survives the round trip, which is what `as_id` is for.
        assert_eq!(crate::AuthorOutcome::parse(outcome.as_id()), Some(outcome));
    }
}

/// **A patch that names no author key is `null`, and that is a third state** — never *sound*, and
/// never *not reported* (RFC 090 decision 3).
#[test]
fn an_author_of_null_is_read_as_naming_no_key() {
    let text = STATUS_QUEUE_0_72_RETIRED.replace(
        "\"author\": {\"outcome\": \"retired\", \"key_id\": \"ed25519-f9351bae8e9296a5\", \
         \"public_key\": \"f9351bae8e9296a5ae1f3676816573182c6e430c0c7f7f3ec25807a6c92b9403\"}",
        "\"author\": null",
    );
    assert_eq!(
        queued_author_at(&text, 72),
        crate::QueuedAuthor::NoKey,
        "the substitution must have applied"
    );
}

/// **A word outside prikk's closed set fails the read, and the message names it** (RFC 090 decision
/// 3), as an unknown `authoring` already does: this read feeds the seal's own count, so a verdict
/// stikk does not know must not reach the card.
#[test]
fn an_author_outcome_outside_the_closed_set_is_refused_and_named() {
    let text = STATUS_QUEUE_0_72_RETIRED.replace("\"retired\"", "\"revoked\"");
    let said = queue_rule_error(&text, 72);
    assert!(said.contains("revoked"), "{said}");
    assert!(said.contains("outcome"), "{said}");
}

/// **The band decides the read, never absence** (RFC 090 §2.1's measurement).
///
/// Below 0.60 the field is not written and not looked for; at 0.60 and above it is required, so a
/// report without it is refused rather than read as *no author key*.
#[test]
fn the_queues_author_is_required_at_its_band_and_not_looked_for_below_it() {
    let without = STATUS_QUEUE_0_72_RETIRED.replace(
        ", \"author\": {\"outcome\": \"retired\", \"key_id\": \"ed25519-f9351bae8e9296a5\", \
         \"public_key\": \"f9351bae8e9296a5ae1f3676816573182c6e430c0c7f7f3ec25807a6c92b9403\"}",
        "",
    );
    assert_eq!(
        queued_author_at(&without, 59),
        crate::QueuedAuthor::NotReported,
        "0.59 does not write it (measured, `evidence/band.txt`)"
    );
    let said = queue_rule_error(&without, crate::version::PATCH_AUTHOR_FROM_MINOR);
    assert!(said.contains("author"), "{said}");
    // And prikk's own report reads at the band: the refusal above is about the missing field.
    assert_eq!(
        queued_author_at(
            STATUS_QUEUE_0_72_RETIRED,
            crate::version::PATCH_AUTHOR_FROM_MINOR
        ),
        crate::QueuedAuthor::Outcome(crate::AuthorOutcome::Retired)
    );
}

fn queue_at(text: &str, minor: u32) -> Queue {
    queue(text, minor).unwrap_or_else(|e| panic!("0.{minor}: {e}"))
}

fn queue_rule_error(text: &str, minor: u32) -> String {
    let err = queue(text, minor).expect_err("a broken rule must refuse");
    assert_eq!(err.class(), "environment", "{err}");
    err.to_string()
}

#[test]
fn the_captured_two_patch_queue_parses_to_what_it_shows_at_0_42() {
    let q = queue_at(STATUS_QUEUE_TWO_PATCH_0_42, 42);
    assert_eq!(q.count, 2);
    assert_eq!(q.target, QueueTarget::Ref("heads/main".into()));
    assert_eq!(
        q.threshold,
        Some(QueueThreshold {
            status: ThresholdStatus::None,
            warn: 800,
            hard_limit: 1000
        })
    );
    assert_eq!(
        q.patches,
        vec![
            QueuedPatch {
                patch_id: "493e58168d7759ee72dd98f21f428a6b3f82023e519830a1ad9fa76f684c1a1a".into(),
                message: QueuedMessage::Text("add b".into()),
                operations: vec![QueuedOperation {
                    kind: "create-file".into(),
                    paths: vec![QueuedPath::Path("b.txt".into())],
                    author_key_id: None,
                }],
                // 0.42 is below `PATCH_AUTHOR_FROM_MINOR`: the field is not written, and stikk
                // does not read its absence as a verdict.
                author: crate::QueuedAuthor::NotReported,
            },
            QueuedPatch {
                patch_id: "71c62d0a05e58564356ee39573c0baba7abac83f87553c0b7f00c417089d2478".into(),
                message: QueuedMessage::Text("rename a to c".into()),
                operations: vec![QueuedOperation {
                    kind: "rename-path".into(),
                    paths: vec![
                        QueuedPath::Path("a.txt".into()),
                        QueuedPath::Path("c.txt".into())
                    ],
                    author_key_id: Some("author".into()),
                }],
                author: crate::QueuedAuthor::NotReported,
            },
        ]
    );
}

#[test]
fn the_captured_unresolved_node_queue_keeps_the_node_apart_from_a_path() {
    let q = queue_at(STATUS_QUEUE_UNRESOLVED_NODE_0_42, 42);
    assert_eq!(q.count, 2);
    assert_eq!(q.patches[0].message, QueuedMessage::Text("edit doc".into()));
    assert_eq!(
        q.patches[0].operations,
        vec![QueuedOperation {
            kind: "edit-text".into(),
            paths: vec![QueuedPath::UnresolvedNode(
                "751ae57a14ec0a61402a5118108c41dedd8e5d409c716faaa79a584c2edea6e1".into()
            )],
            author_key_id: None,
        }]
    );
    assert_eq!(
        q.patches[1].message,
        QueuedMessage::Text("delete doc".into())
    );
    assert_eq!(
        q.patches[1].operations[0].paths,
        vec![QueuedPath::Path("doc.txt".into())]
    );
}

#[test]
fn at_0_41_the_message_is_not_reported_never_none() {
    let q = queue_at(STATUS_QUEUE_TWO_PATCH_0_41, 41);
    assert_eq!(q.count, 2);
    for patch in &q.patches {
        assert_eq!(patch.message, QueuedMessage::NotReported, "{patch:?}");
    }
    assert_eq!(q.patches[1].operations[0].kind, "rename-path");
    assert_eq!(
        q.patches[1].operations[0].author_key_id.as_deref(),
        Some("author")
    );
}

#[test]
fn the_three_message_states_stay_distinct() {
    let text = queue_at(STATUS_QUEUE_WARN_0_42, 42).patches[0]
        .message
        .clone();
    let none = queue_at(&constructed_null_message_0_42(), 42).patches[0]
        .message
        .clone();
    let not_reported = queue_at(STATUS_QUEUE_TWO_PATCH_0_41, 41).patches[0]
        .message
        .clone();
    assert_eq!(text, QueuedMessage::Text("one patch".into()));
    assert_eq!(none, QueuedMessage::None);
    assert_eq!(not_reported, QueuedMessage::NotReported);
    // A queue written by 0.41 and read by 0.42 is not a route to `null`: both messages survive.
    let mixed = queue_at(STATUS_QUEUE_WRITTEN_0_41_READ_0_42, 42);
    assert_eq!(
        mixed.patches[0].message,
        QueuedMessage::Text("add b".into())
    );
    assert_eq!(
        mixed.patches[1].message,
        QueuedMessage::Text("rename a to c".into())
    );
}

#[test]
fn a_warn_threshold_is_carried_with_prikks_numbers() {
    let q = queue_at(STATUS_QUEUE_WARN_0_42, 42);
    assert_eq!(
        q.threshold,
        Some(QueueThreshold {
            status: ThresholdStatus::Warn,
            warn: 1,
            hard_limit: 1000
        })
    );
}

#[test]
fn an_empty_queue_has_no_target_no_threshold_and_no_patches() {
    let q = queue_at(STATUS_QUEUE_EMPTY_0_42, 42);
    assert_eq!(q.count, 0);
    assert_eq!(q.target, QueueTarget::NotReported);
    assert_eq!(q.threshold, None);
    assert!(q.patches.is_empty());
}

#[test]
fn missing_and_malformed_metadata_are_held_apart_from_a_ref_and_from_nothing() {
    let missing = queue_at(STATUS_QUEUE_MISSING_METADATA_0_42, 42);
    assert_eq!(missing.count, 1);
    assert_eq!(missing.target, QueueTarget::MissingMetadata);
    let malformed = queue_at(STATUS_QUEUE_MALFORMED_METADATA_0_42, 42);
    assert_eq!(malformed.target, QueueTarget::MalformedMetadata);
}

// Each §3 rule, broken once. Every one is stikk's environment error, never prikk's refusal.

#[test]
fn an_unknown_status_schema_is_refused() {
    let text = STATUS_QUEUE_TWO_PATCH_0_42.replace("status-report-v1", "status-report-v2");
    let err = queue_rule_error(&text, 42);
    assert!(
        err.contains("status-report-v2") && err.contains("status-report-v1"),
        "{err}"
    );
}

#[test]
fn a_report_without_a_queue_is_refused() {
    let err = queue_rule_error(
        r#"{"schema_version": "status-report-v1", "active_wal_records": 0}"#,
        42,
    );
    assert!(err.contains("`queue`"), "{err}");
}

#[test]
fn a_count_that_disagrees_with_the_patches_listed_is_refused() {
    let text = STATUS_QUEUE_TWO_PATCH_0_42.replace(r#""count": 2"#, r#""count": 3"#);
    let err = queue_rule_error(&text, 42);
    assert!(
        err.contains("`count` is 3 but 2 patch(es) are listed"),
        "{err}"
    );
}

#[test]
fn a_target_ref_that_is_not_a_ref_name_is_refused() {
    let text = STATUS_QUEUE_TWO_PATCH_0_42.replace(
        r#""target_ref": "heads/main""#,
        "\"target_ref\": \"heads/\\u001b[2Jmain\"",
    );
    let err = queue_rule_error(&text, 42);
    assert!(err.contains("target_ref"), "{err}");
}

#[test]
fn a_target_ref_status_outside_its_vocabulary_is_refused() {
    let text = STATUS_QUEUE_MISSING_METADATA_0_42.replace("missing-metadata", "lost-metadata");
    let err = queue_rule_error(&text, 42);
    assert!(err.contains("lost-metadata"), "{err}");
}

#[test]
fn a_target_ref_beside_a_metadata_status_is_refused() {
    let text = STATUS_QUEUE_MISSING_METADATA_0_42
        .replace(r#""target_ref": null"#, r#""target_ref": "heads/main""#);
    let err = queue_rule_error(&text, 42);
    assert!(err.contains("beside"), "{err}");
}

#[test]
fn a_threshold_status_outside_its_vocabulary_is_refused() {
    let text = STATUS_QUEUE_WARN_0_42.replace(
        r#""threshold_status": "warn""#,
        r#""threshold_status": "high""#,
    );
    let err = queue_rule_error(&text, 42);
    assert!(err.contains("\"high\""), "{err}");
}

#[test]
fn a_null_threshold_on_a_non_empty_queue_is_refused() {
    let text = STATUS_QUEUE_WARN_0_42.replace(
        r#""threshold_status": "warn""#,
        r#""threshold_status": null"#,
    );
    let err = queue_rule_error(&text, 42);
    assert!(
        err.contains("null exactly when the queue is empty"),
        "{err}"
    );
}

#[test]
fn a_threshold_on_an_empty_queue_is_refused() {
    let text =
        STATUS_QUEUE_EMPTY_0_42.replace(r#""warn_threshold": null"#, r#""warn_threshold": 800"#);
    let err = queue_rule_error(&text, 42);
    assert!(
        err.contains("null exactly when the queue is empty"),
        "{err}"
    );
}

#[test]
fn a_patch_id_that_is_not_an_object_id_is_refused() {
    let text = STATUS_QUEUE_WARN_0_42.replace(
        "3829ccfb080c07011497119384f429bbcf32395695bfc6030dc3fe20da56f321",
        "3829ccfb",
    );
    let err = queue_rule_error(&text, 42);
    assert!(err.contains("patch_id"), "{err}");
}

#[test]
fn a_path_object_must_carry_exactly_one_of_path_and_unresolved_node_id() {
    let both = STATUS_QUEUE_WARN_0_42.replace(
        r#"{"path": "w.txt"}"#,
        r#"{"path": "w.txt", "unresolved_node_id": "3829ccfb080c07011497119384f429bbcf32395695bfc6030dc3fe20da56f321"}"#,
    );
    let neither = STATUS_QUEUE_WARN_0_42.replace(r#"{"path": "w.txt"}"#, "{}");
    for text in [both, neither] {
        let err = queue_rule_error(&text, 42);
        assert!(
            err.contains("exactly one of `path` and `unresolved_node_id`"),
            "{err}"
        );
    }
}

#[test]
fn a_rename_without_its_author_key_id_is_refused() {
    let text = STATUS_QUEUE_TWO_PATCH_0_42.replace(r#", "author_key_id": "author""#, "");
    let err = queue_rule_error(&text, 42);
    assert!(err.contains("author_key_id"), "{err}");
}

#[test]
fn at_0_42_a_patch_without_a_message_field_is_refused() {
    let err = queue_rule_error(STATUS_QUEUE_TWO_PATCH_0_41, 42);
    assert!(err.contains("no `message` field"), "{err}");
}

#[test]
fn below_0_42_a_patch_with_a_message_field_is_refused() {
    let err = queue_rule_error(STATUS_QUEUE_TWO_PATCH_0_42, 41);
    assert!(err.contains("carries a `message` field"), "{err}");
}

#[test]
fn at_0_42_a_message_of_the_wrong_type_is_refused() {
    let text = STATUS_QUEUE_WARN_0_42.replace(r#""message": "one patch""#, r#""message": 7"#);
    let err = queue_rule_error(&text, 42);
    assert!(err.contains("string or null"), "{err}");
}

// ---------------------------------------------------------------------------------------------
// RFC 034 decision 4: prikk's own verdict on each declaration, read only inside its band (≥ 0.44).
// Every fixture below is captured verbatim from the binary its name gives.
// ---------------------------------------------------------------------------------------------

/// `prikk worktree-status --ref heads/main --format json` at **0.46.0**: `a.txt` sealed, `prikk mv a.txt
/// b.txt`, then `b.txt` edited.
const WORKTREE_RENAME_CONTENT_JSON_0_46: &str = r#"{
  "schema_version": "worktree-status-report-v1",
  "repository": "/tmp/probe/rc/.prikk",
  "ref": "heads/main",
  "current_branch": "heads/main",
  "tracked_files": 2,
  "unchanged_files": 1,
  "clean": false,
  "refused_count": 0,
  "refused_declaration_count": 0,
  "queued_elsewhere": null,
  "changes": [
    {"path": "a.txt", "kind": "missing", "detail": "tracked file is absent from the worktree", "authoring": "authored", "refusal": null},
    {"path": "b.txt", "kind": "untracked", "detail": "worktree file is not in the baseline", "authoring": "authored", "refusal": null}
  ],
  "declarations": [
    {"old_path": "a.txt", "new_path": "b.txt", "resolution": "rename", "refusal": null, "content_changed": true, "mode_changed": false}
  ]
}"#;

/// The same command at **0.46.0** after `prikk mv a.txt b.txt` and a shell `mv b.txt a.txt`: prikk
/// reports the worktree **clean** and exits 0, and still refuses the declaration.
const WORKTREE_REFUSED_DECLARATION_JSON_0_46: &str = r#"{
  "schema_version": "worktree-status-report-v1",
  "repository": "/tmp/probe/rb/.prikk",
  "ref": "heads/main",
  "current_branch": "heads/main",
  "tracked_files": 2,
  "unchanged_files": 2,
  "clean": true,
  "refused_count": 0,
  "refused_declaration_count": 1,
  "queued_elsewhere": null,
  "changes": [],
  "declarations": [
    {"old_path": "a.txt", "new_path": "b.txt", "resolution": "refused", "refusal": "a.txt -> b.txt: the source is present in the worktree again, so the declared move is not what the worktree holds. Run `prikk mv b.txt a.txt` to drop the declaration, or `prikk mv a.txt b.txt` to make the move again", "content_changed": null, "mode_changed": null}
  ]
}"#;

/// The same command at **0.46.0** with the destination listed in `.prikkignore`.
const WORKTREE_DELETION_IGNORED_JSON_0_46: &str = r#"{
  "schema_version": "worktree-status-report-v1",
  "repository": "/tmp/probe/ri/.prikk",
  "ref": "heads/main",
  "current_branch": "heads/main",
  "tracked_files": 2,
  "unchanged_files": 1,
  "clean": false,
  "refused_count": 0,
  "refused_declaration_count": 0,
  "queued_elsewhere": null,
  "changes": [
    {"path": ".prikkignore", "kind": "untracked", "detail": "worktree file is not in the baseline", "authoring": "authored", "refusal": null},
    {"path": "a.txt", "kind": "missing", "detail": "tracked file is absent from the worktree", "authoring": "authored", "refusal": null}
  ],
  "declarations": [
    {"old_path": "a.txt", "new_path": "b.txt", "resolution": "deletion-ignored", "refusal": null, "content_changed": null, "mode_changed": null}
  ]
}"#;

/// The same state as `WORKTREE_RENAME_CONTENT_JSON_0_46`, captured from **0.43.0** — which reports every
/// field and whose classifier stikk does not trust (RFC 034 §1).
const WORKTREE_RENAME_CONTENT_JSON_0_43: &str = r#"{
  "schema_version": "worktree-status-report-v1",
  "repository": "/tmp/probe/rc/.prikk",
  "ref": "heads/main",
  "current_branch": "heads/main",
  "tracked_files": 2,
  "unchanged_files": 1,
  "clean": false,
  "refused_count": 0,
  "refused_declaration_count": 0,
  "queued_elsewhere": null,
  "changes": [
    {"path": "a.txt", "kind": "missing", "detail": "tracked file is absent from the worktree", "authoring": "authored", "refusal": null},
    {"path": "b.txt", "kind": "untracked", "detail": "worktree file is not in the baseline", "authoring": "authored", "refusal": null}
  ],
  "declarations": [
    {"old_path": "a.txt", "new_path": "b.txt", "resolution": "rename", "refusal": null, "content_changed": true, "mode_changed": false}
  ]
}"#;

#[test]
fn prikks_own_resolution_and_its_content_flags_are_read_at_0_44_and_above() {
    let s = worktree_status(WORKTREE_RENAME_CONTENT_JSON_0_46, 46).expect("captured 0.46 report");
    assert_eq!(s.refused_declarations, Some(0));
    let declaration = &s.declarations[0];
    assert_eq!(declaration.old_path, "a.txt");
    assert_eq!(declaration.new_path, "b.txt");
    assert_eq!(
        declaration.resolution,
        Some(DeclarationResolution::Rename),
        "prikk's own word, not stikk's inference"
    );
    assert_eq!(declaration.content_changed, Some(true));
    assert_eq!(declaration.mode_changed, Some(false));
    assert_eq!(declaration.refusal, None);
}

#[test]
fn a_refused_declaration_carries_prikks_refusal_and_is_counted_apart_from_paths() {
    let s =
        worktree_status(WORKTREE_REFUSED_DECLARATION_JSON_0_46, 46).expect("captured 0.46 report");
    // The row that makes the two counts different facts, and the clean check dangerous.
    assert!(s.clean, "prikk reports this worktree clean");
    assert_eq!(s.refused, Some(0), "no path is refused");
    assert_eq!(s.refused_declarations, Some(1), "one declaration is");
    let declaration = &s.declarations[0];
    assert_eq!(declaration.resolution, Some(DeclarationResolution::Refused));
    assert_eq!(
        declaration.refusal.as_deref(),
        Some(
            "a.txt -> b.txt: the source is present in the worktree again, so the declared move is not \
             what the worktree holds. Run `prikk mv b.txt a.txt` to drop the declaration, or `prikk mv \
             a.txt b.txt` to make the move again"
        ),
        "prikk's words, verbatim"
    );
    // Unknown, never "unchanged" (`C-T2c′`).
    assert_eq!(declaration.content_changed, None);
    assert_eq!(declaration.mode_changed, None);
}

#[test]
fn an_ignored_destination_is_prikks_own_word_for_it() {
    let s = worktree_status(WORKTREE_DELETION_IGNORED_JSON_0_46, 46).expect("captured 0.46 report");
    assert_eq!(
        s.declarations[0].resolution,
        Some(DeclarationResolution::DeletionIgnored)
    );
    assert_eq!(
        s.declarations[0]
            .resolution
            .as_ref()
            .map(DeclarationResolution::label),
        Some("deletion-ignored")
    );
}

#[test]
fn below_the_band_prikks_verdict_is_not_read_even_though_0_43_reports_it() {
    // RFC 034 §1: 0.43 carries every field, and stikk ignores them there — its classifier resolved a
    // directory destination as `rename` while `commit` recorded a deletion (measured at 0.43.0).
    let s = worktree_status(WORKTREE_RENAME_CONTENT_JSON_0_43, 43).expect("captured 0.43 report");
    assert_eq!(s.refused_declarations, None, "unreported, never zero");
    let declaration = &s.declarations[0];
    assert_eq!(declaration.old_path, "a.txt");
    assert_eq!(declaration.new_path, "b.txt");
    assert_eq!(declaration.resolution, None);
    assert_eq!(declaration.content_changed, None);
    assert_eq!(declaration.mode_changed, None);

    // The very same bytes, read as the band's first release, are read in full.
    let inside = worktree_status(WORKTREE_RENAME_CONTENT_JSON_0_43, 44).expect("parses");
    assert_eq!(
        inside.declarations[0].resolution,
        Some(DeclarationResolution::Rename)
    );
}

#[test]
fn a_refused_resolution_without_prikks_refusal_is_a_shape_error_not_a_guess() {
    let text = WORKTREE_REFUSED_DECLARATION_JSON_0_46.replace(
        r#""refusal": "a.txt -> b.txt: the source is present in the worktree again, so the declared move is not what the worktree holds. Run `prikk mv b.txt a.txt` to drop the declaration, or `prikk mv a.txt b.txt` to make the move again""#,
        r#""refusal": null"#,
    );
    let err = worktree_status(&text, 46).expect_err("stikk will not invent prikk's refusal");
    assert_eq!(err.class(), "environment");
    assert!(err.to_string().contains("refused"), "{err}");
}

#[test]
fn a_refusal_on_a_resolution_that_is_not_refused_is_a_shape_error() {
    let text = WORKTREE_RENAME_CONTENT_JSON_0_46
        .replace(r#""refusal": null"#, r#""refusal": "something""#);
    let err = worktree_status(&text, 46).expect_err("a refusal belongs only to `refused`");
    assert_eq!(err.class(), "environment");
}

#[test]
fn a_declaration_missing_its_content_flag_is_a_shape_error_not_unknown() {
    let text = WORKTREE_RENAME_CONTENT_JSON_0_46.replace(r#""content_changed": true, "#, "");
    let err = worktree_status(&text, 46).expect_err("absence is not null");
    assert_eq!(err.class(), "environment");
    assert!(err.to_string().contains("content_changed"), "{err}");
}

#[test]
fn the_refused_declaration_count_must_match_the_declarations_listed() {
    let text = WORKTREE_REFUSED_DECLARATION_JSON_0_46.replace(
        r#""refused_declaration_count": 1"#,
        r#""refused_declaration_count": 2"#,
    );
    let err = worktree_status(&text, 46).expect_err("no number is picked between the two");
    assert_eq!(err.class(), "environment");
    assert!(
        err.to_string().contains("refused_declaration_count"),
        "{err}"
    );
}

#[test]
fn an_unmodelled_resolution_is_kept_verbatim_rather_than_dropped() {
    let text = WORKTREE_RENAME_CONTENT_JSON_0_46
        .replace(r#""resolution": "rename""#, r#""resolution": "teleport""#);
    let s = worktree_status(&text, 46).expect("an unknown word is not a broken report");
    assert_eq!(
        s.declarations[0].resolution,
        Some(DeclarationResolution::Other("teleport".to_string()))
    );
    assert_eq!(
        s.declarations[0]
            .resolution
            .as_ref()
            .map(DeclarationResolution::label),
        Some("teleport")
    );
}

// ---------------------------------------------------------------------------------------------
// RFC 035 — `show-report-v1`, Patch detail's one read.
//
// **Every fixture below is captured from a real prikk 0.51.0 binary**, 2026-10-13, by
// `.git-exclude/reports/035-patch-detail-impl/capture035.sh`, which re-measured RFC 035 §2's whole
// table at the same time. `show-report-v1` carries no repository path, so nothing here is sanitised.
// ---------------------------------------------------------------------------------------------

/// `prikk show <block-id> --format json` at **0.51.0**, a block of **one** patch holding every operation
/// kind prikk emits. Every path resolves, because the block's end is that one patch's end (RFC 035 A1 F7).
const SHOW_BLOCK_ALL_KINDS_0_51: &str = r#"{
  "schema_version": "show-report-v1",
  "patches": [
    {
      "patch_id": "3a13fc9d6f581d1eda112d600b3aafdf1965fc4b0e940d0c0055077362ee7441",
      "queued": false,
      "operations": [
        {
          "kind": "delete-node",
          "paths": [
            {
              "path": "del.txt"
            }
          ],
          "content": {
            "kind": "delete-node",
            "preimage": {
              "kind": "file",
              "content": {
                "kind": "text",
                "text": "gone\n"
              }
            }
          }
        },
        {
          "kind": "create-file",
          "paths": [
            {
              "path": "created.txt"
            }
          ],
          "content": {
            "kind": "create-file",
            "content": {
              "kind": "text",
              "text": "new file\n"
            },
            "mode": 33188
          }
        },
        {
          "kind": "change-perm",
          "paths": [
            {
              "path": "moved.sh"
            }
          ],
          "content": {
            "kind": "change-perm",
            "old_mode": 33188,
            "new_mode": 33261
          }
        },
        {
          "kind": "replace-binary",
          "paths": [
            {
              "path": "b.bin"
            }
          ],
          "content": {
            "kind": "replace-binary",
            "old": {
              "kind": "binary",
              "blob_id": "a04c7b5b1c1bb9c0b28bee2d5ab4dc5707c3583199301c5e3eb7a069cbb28dc2",
              "size": 6
            },
            "new": {
              "kind": "binary",
              "blob_id": "8d71c569e89311208708dae4774995c92e9f15fd9ed2f026defa0db3ca45ba7d",
              "size": 7
            }
          }
        },
        {
          "kind": "edit-text",
          "paths": [
            {
              "path": "a.txt"
            }
          ],
          "content": {
            "kind": "edit-text",
            "old_span_text": "two",
            "replacement_text": "TWO"
          }
        },
        {
          "kind": "rename-path",
          "paths": [
            {
              "path": "mode.sh"
            },
            {
              "path": "moved.sh"
            }
          ],
          "content": {
            "kind": "rename-path",
            "author_key_id": "author",
            "author_key_ids": [
              "author"
            ]
          }
        }
      ]
    }
  ]
}"#;

/// **The same patch, same repository, asked about by its own patch id** — sealed. `edit-text`,
/// `replace-binary` and `change-perm` report a node id instead of a path, at 0.46.0 and 0.51.0 alike:
/// a bare sealed patch id carries no block context to resolve against (RFC 035 F1, A1 F7 row 2).
///
/// **The axis is the id, not the format** (F2, which corrected the architect's letter 016): both runs
/// above are `--format json`, and the only thing that changed is which id `show` was given.
const SHOW_PATCH_ALL_KINDS_0_51: &str = r#"{
  "schema_version": "show-report-v1",
  "patches": [
    {
      "patch_id": "3a13fc9d6f581d1eda112d600b3aafdf1965fc4b0e940d0c0055077362ee7441",
      "queued": false,
      "operations": [
        {
          "kind": "delete-node",
          "paths": [
            {
              "path": "del.txt"
            }
          ],
          "content": {
            "kind": "delete-node",
            "preimage": {
              "kind": "file",
              "content": {
                "kind": "text",
                "text": "gone\n"
              }
            }
          }
        },
        {
          "kind": "create-file",
          "paths": [
            {
              "path": "created.txt"
            }
          ],
          "content": {
            "kind": "create-file",
            "content": {
              "kind": "text",
              "text": "new file\n"
            },
            "mode": 33188
          }
        },
        {
          "kind": "change-perm",
          "paths": [
            {
              "unresolved_node_id": "0049c120a610326a8f4006e8821a9cccfdbcc0e9aa2dcb6218788b183d785cb3"
            }
          ],
          "content": {
            "kind": "change-perm",
            "old_mode": 33188,
            "new_mode": 33261
          }
        },
        {
          "kind": "replace-binary",
          "paths": [
            {
              "unresolved_node_id": "7cd2ab795c77f57e29912d1f8c812100ad0dcdc3866fd59ac049a20e2cb1e307"
            }
          ],
          "content": {
            "kind": "replace-binary",
            "old": {
              "kind": "binary",
              "blob_id": "a04c7b5b1c1bb9c0b28bee2d5ab4dc5707c3583199301c5e3eb7a069cbb28dc2",
              "size": 6
            },
            "new": {
              "kind": "binary",
              "blob_id": "8d71c569e89311208708dae4774995c92e9f15fd9ed2f026defa0db3ca45ba7d",
              "size": 7
            }
          }
        },
        {
          "kind": "edit-text",
          "paths": [
            {
              "unresolved_node_id": "51f48120ab2e848ecd64519f54cacd5d96ae1a52ad6f6cf13e8308587de7f8e9"
            }
          ],
          "content": {
            "kind": "edit-text",
            "old_span_text": "two",
            "replacement_text": "TWO"
          }
        },
        {
          "kind": "rename-path",
          "paths": [
            {
              "path": "mode.sh"
            },
            {
              "path": "moved.sh"
            }
          ],
          "content": {
            "kind": "rename-path",
            "author_key_id": "author",
            "author_key_ids": [
              "author"
            ]
          }
        }
      ]
    }
  ]
}"#;

/// **RFC 035 A1 F7, measured at 0.51.0**: two patches in **one** block, where patch 2 renames `a.txt`
/// to `z.txt`. Patch 1's `edit-text` reports `z.txt` — **a name patch 1 never saw** — because a sealed
/// block resolves its node-addressed operations against the state after *all* of its patches.
const SHOW_BLOCK_TWO_PATCHES_0_51: &str = r#"{
  "schema_version": "show-report-v1",
  "patches": [
    {
      "patch_id": "4db1669a176b64136838975ef7e2724e2161ad78b89c6dabc4efa24cd6818f66",
      "queued": false,
      "operations": [
        {
          "kind": "change-perm",
          "paths": [
            {
              "path": "m.sh"
            }
          ],
          "content": {
            "kind": "change-perm",
            "old_mode": 33188,
            "new_mode": 33261
          }
        },
        {
          "kind": "replace-binary",
          "paths": [
            {
              "path": "b.bin"
            }
          ],
          "content": {
            "kind": "replace-binary",
            "old": {
              "kind": "binary",
              "blob_id": "a04c7b5b1c1bb9c0b28bee2d5ab4dc5707c3583199301c5e3eb7a069cbb28dc2",
              "size": 6
            },
            "new": {
              "kind": "binary",
              "blob_id": "8d71c569e89311208708dae4774995c92e9f15fd9ed2f026defa0db3ca45ba7d",
              "size": 7
            }
          }
        },
        {
          "kind": "edit-text",
          "paths": [
            {
              "path": "z.txt"
            }
          ],
          "content": {
            "kind": "edit-text",
            "old_span_text": "",
            "replacement_text": "more\n"
          }
        }
      ]
    },
    {
      "patch_id": "c23a5d7d4d5d639b3e41e76806158e4bc475f113f3ed85858501010c2d830999",
      "queued": false,
      "operations": [
        {
          "kind": "edit-text",
          "paths": [
            {
              "path": "z.txt"
            }
          ],
          "content": {
            "kind": "edit-text",
            "old_span_text": "",
            "replacement_text": "again\n"
          }
        },
        {
          "kind": "rename-path",
          "paths": [
            {
              "path": "a.txt"
            },
            {
              "path": "z.txt"
            }
          ],
          "content": {
            "kind": "rename-path",
            "author_key_id": "author",
            "author_key_ids": [
              "author"
            ]
          }
        }
      ]
    }
  ]
}"#;

/// **F7 in the other direction, measured at 0.51.0**: patch 1 edits `d.txt`, patch 2 deletes it, both in
/// one block. Sealing **removes** a path prikk had already given — patch 1's `edit-text` is unresolved,
/// where the same patch queued named `d.txt`.
///
/// It also carries a content kind RFC 035 §2's table does not name: the delete's preimage was authored
/// by an earlier patch of the same block, so its bytes are not in the object store and prikk reports
/// `{"kind": "unavailable", "blob_id": …}` rather than text.
const SHOW_BLOCK_EDIT_THEN_DELETE_0_51: &str = r#"{
  "schema_version": "show-report-v1",
  "patches": [
    {
      "patch_id": "d0928f07202932ce5c40b2dd862f00a14af66d8678ce52fffae83395c0454810",
      "queued": false,
      "operations": [
        {
          "kind": "edit-text",
          "paths": [
            {
              "unresolved_node_id": "ab011b1bb05d2b0a527fe45c4fc20eba9604233dea617c1551031cf2fc01acd2"
            }
          ],
          "content": {
            "kind": "edit-text",
            "old_span_text": "one",
            "replacement_text": "two"
          }
        }
      ]
    },
    {
      "patch_id": "5f145b938b602102a2f0cedc27b95602ff15f3b5ad436a219ac770645122d8ae",
      "queued": false,
      "operations": [
        {
          "kind": "delete-node",
          "paths": [
            {
              "path": "d.txt"
            }
          ],
          "content": {
            "kind": "delete-node",
            "preimage": {
              "kind": "file",
              "content": {
                "kind": "unavailable",
                "blob_id": "0bd52da375c2211f015d1d740130d5e93f903cec906b1cbaf65b80e1d44a16e8"
              }
            }
          }
        }
      ]
    }
  ]
}"#;

/// The same every-kind patch **queued**, asked about by patch id at 0.51.0: `queued: true`, and every
/// path resolved — which is prikk 0.47's change (`### Changed`), absent at 0.46 (RFC 035 F2).
const SHOW_QUEUED_ALL_KINDS_0_51: &str = r#"{
  "schema_version": "show-report-v1",
  "patches": [
    {
      "patch_id": "3a13fc9d6f581d1eda112d600b3aafdf1965fc4b0e940d0c0055077362ee7441",
      "queued": true,
      "operations": [
        {
          "kind": "delete-node",
          "paths": [
            {
              "path": "del.txt"
            }
          ],
          "content": {
            "kind": "delete-node",
            "preimage": {
              "kind": "file",
              "content": {
                "kind": "text",
                "text": "gone\n"
              }
            }
          }
        },
        {
          "kind": "create-file",
          "paths": [
            {
              "path": "created.txt"
            }
          ],
          "content": {
            "kind": "create-file",
            "content": {
              "kind": "text",
              "text": "new file\n"
            },
            "mode": 33188
          }
        },
        {
          "kind": "change-perm",
          "paths": [
            {
              "path": "moved.sh"
            }
          ],
          "content": {
            "kind": "change-perm",
            "old_mode": 33188,
            "new_mode": 33261
          }
        },
        {
          "kind": "replace-binary",
          "paths": [
            {
              "path": "b.bin"
            }
          ],
          "content": {
            "kind": "replace-binary",
            "old": {
              "kind": "binary",
              "blob_id": "a04c7b5b1c1bb9c0b28bee2d5ab4dc5707c3583199301c5e3eb7a069cbb28dc2",
              "size": 6
            },
            "new": {
              "kind": "binary",
              "blob_id": "8d71c569e89311208708dae4774995c92e9f15fd9ed2f026defa0db3ca45ba7d",
              "size": 7
            }
          }
        },
        {
          "kind": "edit-text",
          "paths": [
            {
              "path": "a.txt"
            }
          ],
          "content": {
            "kind": "edit-text",
            "old_span_text": "two",
            "replacement_text": "TWO"
          }
        },
        {
          "kind": "rename-path",
          "paths": [
            {
              "path": "mode.sh"
            },
            {
              "path": "moved.sh"
            }
          ],
          "content": {
            "kind": "rename-path",
            "author_key_id": "author",
            "author_key_ids": [
              "author"
            ]
          }
        }
      ]
    }
  ]
}"#;
/// One patch of a report, by index, or a panic naming what was there instead.
fn only_patch(text: &str) -> ShownPatch {
    let mut patches = show(text).expect("captured 0.51 report");
    assert_eq!(patches.len(), 1, "fixture holds one patch");
    patches.remove(0)
}

/// Every operation kind prikk emits reads into prikk's own fields (RFC 035 decision 2, §2's table).
#[test]
fn every_operation_kind_reads_with_prikks_own_fields() {
    let patch = only_patch(SHOW_BLOCK_ALL_KINDS_0_51);
    assert!(!patch.queued, "prikk's word: this patch is sealed");
    let kinds: Vec<&str> = patch.operations.iter().map(|o| o.kind.as_str()).collect();
    assert_eq!(
        kinds,
        [
            "delete-node",
            "create-file",
            "change-perm",
            "replace-binary",
            "edit-text",
            "rename-path"
        ],
        "prikk's order, kept (§3 rule 7)"
    );
    let content: Vec<&OperationContent> = patch.operations.iter().map(|o| &o.content).collect();
    assert_eq!(
        content,
        [
            &OperationContent::NodeDeleted {
                node_kind: "file".to_string(),
                content: FileContent::Text("gone\n".to_string()),
            },
            &OperationContent::FileCreated {
                content: FileContent::Text("new file\n".to_string()),
                mode: 33188,
            },
            &OperationContent::PermChanged {
                old_mode: 33188,
                new_mode: 33261,
            },
            &OperationContent::BinaryReplaced {
                old: BinaryBlob {
                    blob_id: "a04c7b5b1c1bb9c0b28bee2d5ab4dc5707c3583199301c5e3eb7a069cbb28dc2"
                        .to_string(),
                    size: 6,
                },
                new: BinaryBlob {
                    blob_id: "8d71c569e89311208708dae4774995c92e9f15fd9ed2f026defa0db3ca45ba7d"
                        .to_string(),
                    size: 7,
                },
            },
            &OperationContent::TextEdit {
                old_span: "two".to_string(),
                replacement: "TWO".to_string(),
            },
            &OperationContent::PathRenamed {
                author_key_id: "author".to_string(),
                author_key_ids: vec!["author".to_string()],
            },
        ]
    );
    // `rename-path` carries two paths, old then new; every other kind here carries one.
    let paths: Vec<&[QueuedPath]> = patch
        .operations
        .iter()
        .map(|o| o.paths.as_slice())
        .collect();
    assert_eq!(paths[5].len(), 2, "old then new");
    assert_eq!(
        paths[5],
        [
            QueuedPath::Path("mode.sh".to_string()),
            QueuedPath::Path("moved.sh".to_string())
        ]
    );
    assert!(
        paths[..5].iter().all(|p| p.len() == 1),
        "one path each: {paths:?}"
    );
}

/// **The id decides what resolves, not the format** (RFC 035 F2 — the finding that corrected the
/// architect's letter 016, which had compared a prose run against a block id with a JSON run against a
/// patch id and blamed the visible axis).
///
/// Both fixtures here are `--format json`, from the same repository, for the same patch. The *only*
/// difference is the id `show` was given, and three operations lose their paths with it: `edit-text`,
/// `replace-binary` and `change-perm` are node-addressed, and a bare sealed patch id carries no block
/// to resolve against (A1 F7 row 2 — still true at 0.51, and prikk is not changing it).
#[test]
fn the_same_sealed_patch_resolves_by_block_id_and_not_by_patch_id() {
    let by_block = only_patch(SHOW_BLOCK_ALL_KINDS_0_51);
    let by_patch = only_patch(SHOW_PATCH_ALL_KINDS_0_51);
    assert_eq!(by_block.patch_id, by_patch.patch_id, "the same patch");
    assert!(
        !by_block.queued && !by_patch.queued,
        "sealed either way: `queued` is prikk's word, not an inference from the id asked with"
    );

    let resolution = |patch: &ShownPatch| -> Vec<(String, bool)> {
        patch
            .operations
            .iter()
            .map(|o| {
                (
                    o.kind.clone(),
                    o.paths.iter().all(|p| matches!(p, QueuedPath::Path(_))),
                )
            })
            .collect()
    };
    assert!(
        resolution(&by_block).iter().all(|(_, resolved)| *resolved),
        "asked with the block id, every path resolves"
    );
    assert_eq!(
        resolution(&by_patch),
        [
            ("delete-node".to_string(), true),
            ("create-file".to_string(), true),
            ("change-perm".to_string(), false),
            ("replace-binary".to_string(), false),
            ("edit-text".to_string(), false),
            ("rename-path".to_string(), true),
        ],
        "asked with the patch id, the three node-addressed kinds do not"
    );
    // The content is the same either way: only the paths differ (§2, measured).
    let content = |patch: &ShownPatch| -> Vec<OperationContent> {
        patch.operations.iter().map(|o| o.content.clone()).collect()
    };
    assert_eq!(content(&by_block), content(&by_patch));
}

/// **RFC 035 A1 F7**: in a block of more than one patch, a sealed patch's node-addressed path is
/// resolved at the **block's** end. Patch 1's `edit-text` therefore names `z.txt`, which patch 2
/// renamed it to and patch 1 never saw.
///
/// The reader renders prikk's value **as given** and corrects nothing (decision 3a): the label saying
/// where the name comes from is the view's job, and inventing `a.txt` here from patch 2's rename would
/// be stikk asserting a state prikk did not report.
#[test]
fn a_sealed_block_resolves_each_patch_at_the_blocks_end() {
    let patches = show(SHOW_BLOCK_TWO_PATCHES_0_51).expect("captured 0.51 report");
    let [first, second] = patches.as_slice() else {
        panic!("fixture holds two patches: {patches:?}")
    };
    let edit = first
        .operations
        .iter()
        .find(|o| o.kind == "edit-text")
        .expect("patch 1 edits");
    assert_eq!(
        edit.paths,
        [QueuedPath::Path("z.txt".to_string())],
        "prikk's name for it at the block's end, not patch 1's own"
    );
    let rename = second
        .operations
        .iter()
        .find(|o| o.kind == "rename-path")
        .expect("patch 2 renames");
    assert_eq!(
        rename.paths,
        [
            QueuedPath::Path("a.txt".to_string()),
            QueuedPath::Path("z.txt".to_string())
        ],
        "the rename itself still carries both of its own paths"
    );
}

/// **F7's other direction**: sealing can *remove* a path prikk had already given. Patch 1 edits
/// `d.txt`, patch 2 deletes it, and by the block's end there is no path to name.
///
/// The same fixture carries a content kind §2's table never saw — `unavailable`, for a preimage an
/// earlier patch of the same block authored, whose bytes are not in the object store. **It is named,
/// not dropped and not shown as empty** (§3 rule 5, `C-T2c′`), and it is not an error.
#[test]
fn an_edit_whose_file_is_deleted_later_in_the_block_loses_its_path() {
    let patches = show(SHOW_BLOCK_EDIT_THEN_DELETE_0_51).expect("captured 0.51 report");
    let [edited, deleted] = patches.as_slice() else {
        panic!("fixture holds two patches")
    };
    let [edit] = edited.operations.as_slice() else {
        panic!("patch 1 holds one operation")
    };
    assert!(
        matches!(edit.paths.as_slice(), [QueuedPath::UnresolvedNode(_)]),
        "unresolved at the block's end: {:?}",
        edit.paths
    );
    assert_eq!(
        edit.content,
        OperationContent::TextEdit {
            old_span: "one".to_string(),
            replacement: "two".to_string()
        },
        "the content is reported in full; only the path is gone"
    );
    let [delete] = deleted.operations.as_slice() else {
        panic!("patch 2 holds one operation")
    };
    assert_eq!(
        delete.content,
        OperationContent::NodeDeleted {
            node_kind: "file".to_string(),
            content: FileContent::Unavailable(
                "0bd52da375c2211f015d1d740130d5e93f903cec906b1cbaf65b80e1d44a16e8".to_string()
            ),
        },
        "prikk names the blob it does not hold, and stikk keeps the id (review v1 §2.4)"
    );
}

/// `queued` is prikk's word for whether the patch is still in the WAL (RFC 035 F0), and at 0.51 a
/// queued patch's paths resolve — prikk 0.47's `### Changed`, which is why nothing keys on absence.
#[test]
fn a_queued_patch_says_so_in_prikks_own_word() {
    let patch = only_patch(SHOW_QUEUED_ALL_KINDS_0_51);
    assert!(patch.queued);
    assert!(
        patch
            .operations
            .iter()
            .flat_map(|o| &o.paths)
            .all(|p| matches!(p, QueuedPath::Path(_))),
        "0.51 resolves a queued patch's paths against the baseline truncated at that patch"
    );
}

/// **A kind stikk does not know does not fail the report** (§3 rule 3): it keeps prikk's word and its
/// raw fields, and every other operation in the patch still reads.
#[test]
fn an_unknown_operation_kind_is_kept_not_refused() {
    let text = variant(
        SHOW_BLOCK_ALL_KINDS_0_51,
        "\"kind\": \"edit-text\",\n          \"paths\"",
        "\"kind\": \"rewrite-span\",\n          \"paths\"",
    );
    let patch = only_patch(&text);
    let unknown = patch
        .operations
        .iter()
        .find(|o| o.kind == "rewrite-span")
        .expect("prikk's kind word survives");
    assert_eq!(unknown.content, OperationContent::Unrendered);
    assert!(
        unknown.raw.contains("old_span_text"),
        "its raw fields survive for the raw view: {}",
        unknown.raw
    );
    assert_eq!(
        patch.operations.len(),
        6,
        "and every other operation still reads"
    );
}

/// **A content kind stikk does not know is named, not dropped** (§3 rule 5) — the constructed twin of
/// the `unavailable` preimage prikk really emits.
#[test]
fn an_unknown_content_kind_is_named_not_dropped() {
    let text = variant(
        SHOW_BLOCK_ALL_KINDS_0_51,
        "\"kind\": \"text\",\n                \"text\": \"gone\\n\"",
        "\"kind\": \"braille\",\n                \"text\": \"gone\\n\"",
    );
    let patch = only_patch(&text);
    assert_eq!(
        patch.operations[0].content,
        OperationContent::NodeDeleted {
            node_kind: "file".to_string(),
            content: FileContent::Unrendered("braille".to_string()),
        }
    );
}

/// The raw view's text is **prikk's fields in prikk's order** (decision 5), re-indented, with strings
/// re-escaped as JSON — never reordered and never summarised.
#[test]
fn the_raw_text_holds_prikks_fields_in_prikks_order() {
    let patch = only_patch(SHOW_BLOCK_ALL_KINDS_0_51);
    let edit = patch
        .operations
        .iter()
        .find(|o| o.kind == "edit-text")
        .expect("edits");
    assert_eq!(
        edit.raw,
        "{\n  \"kind\": \"edit-text\",\n  \"paths\": [\n    {\n      \"path\": \"a.txt\"\n    }\n  \
         ],\n  \"content\": {\n    \"kind\": \"edit-text\",\n    \"old_span_text\": \"two\",\n    \
         \"replacement_text\": \"TWO\"\n  }\n}"
    );
    // A node id is shown as prikk gave it, which is the raw view's whole point (RFC 035 F6).
    let by_patch = only_patch(SHOW_PATCH_ALL_KINDS_0_51);
    let perm = by_patch
        .operations
        .iter()
        .find(|o| o.kind == "change-perm")
        .expect("changes a mode");
    assert!(
        perm.raw.contains("\"unresolved_node_id\": \"0049c120a610326a8f4006e8821a9cccfdbcc0e9aa2dcb6218788b183d785cb3\""),
        "{}",
        perm.raw
    );
    // And prikk's integers, which the rendered view shows as octal *beside* these, never instead.
    assert!(perm.raw.contains("\"old_mode\": 33188"), "{}", perm.raw);
}

/// Every rule the reader holds, broken one at a time. **Each is stikk's environment error** — stikk
/// misread prikk, or prikk changed shape — never prikk's refusal (§3; RFC 027 B).
#[test]
fn a_show_report_that_breaks_a_rule_is_an_environment_error() {
    let cases: [(&str, String); 8] = [
        (
            "another schema",
            variant(
                SHOW_BLOCK_ALL_KINDS_0_51,
                "show-report-v1",
                "show-report-v2",
            ),
        ),
        (
            "a patch id that is not an object id",
            variant(
                SHOW_BLOCK_ALL_KINDS_0_51,
                "3a13fc9d6f581d1eda112d600b3aafdf1965fc4b0e940d0c0055077362ee7441",
                "3a13fc9d",
            ),
        ),
        (
            "`queued` as a string",
            variant(
                SHOW_BLOCK_ALL_KINDS_0_51,
                "\"queued\": false",
                "\"queued\": \"no\"",
            ),
        ),
        (
            "a path element with neither field",
            variant(
                SHOW_BLOCK_ALL_KINDS_0_51,
                "\"path\": \"del.txt\"",
                "\"node\": \"del.txt\"",
            ),
        ),
        (
            "a path element with both",
            variant(
                SHOW_BLOCK_ALL_KINDS_0_51,
                "\"path\": \"del.txt\"",
                "\"path\": \"del.txt\", \"unresolved_node_id\": \
                 \"ab011b1bb05d2b0a527fe45c4fc20eba9604233dea617c1551031cf2fc01acd2\"",
            ),
        ),
        (
            "content tagged with another kind",
            variant(
                SHOW_BLOCK_ALL_KINDS_0_51,
                "\"kind\": \"edit-text\",\n            \"old_span_text\"",
                "\"kind\": \"change-perm\",\n            \"old_span_text\"",
            ),
        ),
        (
            "a blob id that is not an object id",
            variant(
                SHOW_BLOCK_ALL_KINDS_0_51,
                "a04c7b5b1c1bb9c0b28bee2d5ab4dc5707c3583199301c5e3eb7a069cbb28dc2",
                "a04c7b5b",
            ),
        ),
        (
            "`author_key_ids` holding something other than a string",
            variant(
                SHOW_BLOCK_ALL_KINDS_0_51,
                "\"author_key_ids\": [\n              \"author\"\n            ]",
                "\"author_key_ids\": [\n              7\n            ]",
            ),
        ),
    ];
    for (what, text) in cases {
        let err = show(&text).expect_err(what);
        assert!(
            matches!(err, StikkError::Environment { .. }),
            "{what}: {err:?}"
        );
    }
}

/// A report whose `content` is missing for a kind stikk reads is a shape stikk has not seen — prikk
/// writes one for all six, at 0.46.0 and 0.51.0 (§2). Refused rather than rendered as an empty edit.
#[test]
fn a_known_kind_with_no_content_is_refused_rather_than_shown_empty() {
    let text = variant(
        SHOW_BLOCK_ALL_KINDS_0_51,
        "\"content\": {\n            \"kind\": \"edit-text\",\n            \"old_span_text\": \
         \"two\",\n            \"replacement_text\": \"TWO\"\n          }",
        "\"unrelated\": 1",
    );
    let err = show(&text).expect_err("no content for a kind stikk reads");
    assert!(matches!(err, StikkError::Environment { .. }), "{err:?}");
}

/// **Review v1 §2.4, measured at 0.51.0 before it was built**: a `create-file` of a binary file and a
/// `delete-node` of one, in a block of one patch. Both report `{"kind": "binary", "blob_id", "size"}`
/// for their content, **byte-identical queued and sealed** — the shape RFC 035 §2's table lacked,
/// because the measurement behind it created only text files.
const SHOW_BINARY_CONTENT_0_51: &str = r#"{
  "schema_version": "show-report-v1",
  "patches": [
    {
      "patch_id": "75ee085f8a38cb23089fb07c316927c446a0f3cd38f16d7bc58e116c07123ee9",
      "queued": false,
      "operations": [
        {
          "kind": "delete-node",
          "paths": [
            {
              "path": "old.bin"
            }
          ],
          "content": {
            "kind": "delete-node",
            "preimage": {
              "kind": "file",
              "content": {
                "kind": "binary",
                "blob_id": "0bd1148654b45af78aa952cc749a972555a5e0e4c190cba188640f96a626c36a",
                "size": 8
              }
            }
          }
        },
        {
          "kind": "create-file",
          "paths": [
            {
              "path": "new.bin"
            }
          ],
          "content": {
            "kind": "create-file",
            "content": {
              "kind": "binary",
              "blob_id": "4c80532eaf168c9f5e5899fbf871b07b76d14f462f1888b645c452a44ad55f38",
              "size": 12
            },
            "mode": 33188
          }
        }
      ]
    }
  ]
}"#;

/// **A binary file's content is read as a blob, not as an unknown kind** (review v1 §2.4). It carries
/// the same two facts `replace-binary` carries, so it is read by the same rules: an object id validated
/// at the boundary, and a size.
#[test]
fn binary_file_content_reads_as_a_blob() {
    let patch = only_patch(SHOW_BINARY_CONTENT_0_51);
    let kinds: Vec<&str> = patch.operations.iter().map(|o| o.kind.as_str()).collect();
    assert_eq!(kinds, ["delete-node", "create-file"], "prikk's order");
    assert_eq!(
        patch.operations[0].content,
        OperationContent::NodeDeleted {
            node_kind: "file".to_string(),
            content: FileContent::Binary(BinaryBlob {
                blob_id: "0bd1148654b45af78aa952cc749a972555a5e0e4c190cba188640f96a626c36a"
                    .to_string(),
                size: 8,
            }),
        }
    );
    assert_eq!(
        patch.operations[1].content,
        OperationContent::FileCreated {
            content: FileContent::Binary(BinaryBlob {
                blob_id: "4c80532eaf168c9f5e5899fbf871b07b76d14f462f1888b645c452a44ad55f38"
                    .to_string(),
                size: 12,
            }),
            mode: 33188,
        }
    );
}

/// The two measured content kinds are read strictly, exactly as `replace-binary`'s blobs are: a blob
/// id that is not an object id, or a missing size, is stikk's environment error rather than a blob
/// with a short id travelling onward.
#[test]
fn binary_and_unavailable_content_are_validated_at_the_boundary() {
    let cases: [(&str, String); 3] = [
        (
            "a binary content blob id that is not an object id",
            variant(
                SHOW_BINARY_CONTENT_0_51,
                "4c80532eaf168c9f5e5899fbf871b07b76d14f462f1888b645c452a44ad55f38",
                "4c80532e",
            ),
        ),
        (
            "binary content with no size",
            variant(SHOW_BINARY_CONTENT_0_51, "\"size\": 12", "\"length\": 12"),
        ),
        (
            "an unavailable blob id that is not an object id",
            variant(
                SHOW_BLOCK_EDIT_THEN_DELETE_0_51,
                "0bd52da375c2211f015d1d740130d5e93f903cec906b1cbaf65b80e1d44a16e8",
                "0bd52da3",
            ),
        ),
    ];
    for (what, text) in cases {
        let err = show(&text).expect_err(what);
        assert!(
            matches!(err, StikkError::Environment { .. }),
            "{what}: {err:?}"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// `tree-listing-v1` (RFC 037 decision 1) — prikk 0.51.0, captured 2026-10-14 by
// `.git-exclude/reports/037-read-prikk-json/capture037.sh`: a two-block lineage whose first block
// holds `a.txt`, and whose tip deletes it and adds an executable, a binary and a nested file.
// **Captured, never written**, including the field order and the one-line entry formatting.
// ---------------------------------------------------------------------------------------------

/// The lineage's **tip**: an executable (`33261`), a binary (which carries `content_id`), and a
/// nested path.
const TREE_TIP_0_51: &str = r#"{
  "schema_version": "tree-listing-v1",
  "point": "56e95d7b76573762a3624a99504a858756f6d954c9ccf3d7013572f6b6904e20",
  "target_block_id": "56e95d7b76573762a3624a99504a858756f6d954c9ccf3d7013572f6b6904e20",
  "prefix": null,
  "entries": [
    {"path": "b.txt", "kind": "file", "encoding": "text", "mode": 33261, "size": 4},
    {"path": "blob.bin", "kind": "file", "encoding": "binary", "mode": 33188, "size": 5, "content_id": "2ceff9242eda5254494b7e179764cccd1c544f41df9e8bf2ed3cb39b2d498538"},
    {"path": "nested/deep.txt", "kind": "file", "encoding": "text", "mode": 33188, "size": 5}
  ]
}"#;

/// The **older** block of the same lineage: it lists `a.txt`, which the tip deleted. This one
/// capture is the whole increment — prikk answering about a block that is not a tip.
const TREE_OLDER_0_51: &str = r#"{
  "schema_version": "tree-listing-v1",
  "point": "2b35728e3550eda58d9eaf4a3290eabbe874acb8a36382f607f3e4d68b021389",
  "target_block_id": "2b35728e3550eda58d9eaf4a3290eabbe874acb8a36382f607f3e4d68b021389",
  "prefix": null,
  "entries": [
    {"path": "a.txt", "kind": "file", "encoding": "text", "mode": 33188, "size": 4}
  ]
}"#;

/// **An unpublished current branch**: `target_block_id: null`, no entries, and **exit 0**. The one
/// report that would make a lax reader say "0 files" about a block that has files.
const TREE_UNPUBLISHED_0_51: &str = r#"{
  "schema_version": "tree-listing-v1",
  "point": "heads/main",
  "target_block_id": null,
  "prefix": null,
  "entries": []
}"#;

/// The tip block's id, as the capture carries it.
const TREE_TIP_ID: &str = "56e95d7b76573762a3624a99504a858756f6d954c9ccf3d7013572f6b6904e20";
/// The older block's id.
const TREE_OLDER_ID: &str = "2b35728e3550eda58d9eaf4a3290eabbe874acb8a36382f607f3e4d68b021389";

/// **Each block answers about itself.** This is RFC 037 F1, and the reason the whole increment
/// exists: the older block lists the file the tip deleted, and the tip does not list it.
#[test]
fn each_block_lists_its_own_files() {
    let tip = tree(TREE_TIP_0_51, TREE_TIP_ID).expect("the tip's listing");
    let older = tree(TREE_OLDER_0_51, TREE_OLDER_ID).expect("the older block's listing");

    assert_eq!(tip.target_block, TREE_TIP_ID);
    assert_eq!(older.target_block, TREE_OLDER_ID);

    let paths = |state: &crate::StateFiles| -> Vec<String> {
        state.files.iter().map(|f| f.path.clone()).collect()
    };
    assert_eq!(paths(&tip), ["b.txt", "blob.bin", "nested/deep.txt"]);
    assert_eq!(
        paths(&older),
        ["a.txt"],
        "the older block still holds the file its successor deleted"
    );
}

/// Every file carries **its own mode**, in prikk's integer spelling, and the executable bit is not
/// lost on the way through (`33261` is `100755`).
#[test]
fn each_file_carries_its_mode_and_prikks_kind() {
    let tip = tree(TREE_TIP_0_51, TREE_TIP_ID).expect("parses");
    assert_eq!(tip.files[0].mode, Some(0o100_755), "b.txt is executable");
    assert_eq!(tip.files[1].mode, Some(0o100_644));
    for file in &tip.files {
        assert_eq!(file.kind.as_deref(), Some("file"));
    }
}

/// **Total bytes is the sum of the entries' `size`** — computed from what prikk listed, never from
/// a separate field prikk might report about a different set of files.
#[test]
fn total_bytes_is_the_sum_of_the_entries() {
    let tip = tree(TREE_TIP_0_51, TREE_TIP_ID).expect("parses");
    assert_eq!(tip.total_bytes, 4 + 5 + 5);
    let older = tree(TREE_OLDER_0_51, TREE_OLDER_ID).expect("parses");
    assert_eq!(older.total_bytes, 4);
}

/// **A report about another block is refused, not rendered** (RFC 037 decision 1). Without this
/// check the view would show the tip's files under an older block's heading and look entirely
/// correct doing it (`T-T2`/`T-T4`).
#[test]
fn a_listing_about_another_block_is_an_environment_error() {
    let err = tree(TREE_TIP_0_51, TREE_OLDER_ID)
        .expect_err("the tip's report, asked for under the older block's id");
    assert!(matches!(err, StikkError::Environment { .. }), "{err:?}");
    let message = err.to_string();
    assert!(
        message.contains(TREE_OLDER_ID) && message.contains(TREE_TIP_ID),
        "the error names both ids, so the reader can see the mismatch: {message}"
    );
}

/// **A `null` `target_block_id` is refused too**, which `opt_str_field` would have read as "no
/// value" and waved through. This is the one prikk really emits — for an unpublished current
/// branch, with `entries: []` and exit 0 — so a lax reader would have shown "0 file(s)" for a block
/// that has files.
#[test]
fn an_unpublished_branch_listing_is_never_read_as_an_empty_block() {
    let err = tree(TREE_UNPUBLISHED_0_51, TREE_TIP_ID).expect_err("null target_block_id");
    assert!(matches!(err, StikkError::Environment { .. }), "{err:?}");
}

/// A `kind` stikk has not measured is **kept as prikk's word**, not refused (RFC 037 §2): the file
/// list is not worth losing over a field whose only measured value is `file`.
#[test]
fn an_unmeasured_kind_is_kept_rather_than_refused() {
    let text = variant(TREE_OLDER_0_51, r#""kind": "file""#, r#""kind": "symlink""#);
    let state = tree(&text, TREE_OLDER_ID).expect("an unknown kind does not cost the file list");
    assert_eq!(state.files[0].kind.as_deref(), Some("symlink"));
}

/// Everything the reader **does** require (RFC 037 §2), one broken report each. Every one of these
/// is an environment error: stikk misread prikk, and a short or wrong file list is the one outcome
/// this view must never produce.
#[test]
fn a_tree_listing_that_breaks_the_measured_shape_is_refused() {
    let cases = [
        (
            "another schema entirely",
            variant(TREE_OLDER_0_51, "tree-listing-v1", "tree-listing-v2"),
        ),
        (
            "no target_block_id at all",
            variant(TREE_OLDER_0_51, r#""target_block_id""#, r#""target_block""#),
        ),
        (
            // Replacing the whole field, not just the id: the same id also appears as `point`,
            // which this reader does not check, and a narrower replacement would have left the
            // field intact and quietly tested nothing.
            "a target_block_id that is not an object id",
            variant(
                TREE_OLDER_0_51,
                &format!(r#""target_block_id": "{TREE_OLDER_ID}""#),
                r#""target_block_id": "2b35728e""#,
            ),
        ),
        (
            "an entry with no path",
            variant(
                TREE_OLDER_0_51,
                r#""path": "a.txt""#,
                r#""pathname": "a.txt""#,
            ),
        ),
        (
            "an entry with an empty path",
            variant(TREE_OLDER_0_51, r#""path": "a.txt""#, r#""path": """#),
        ),
        (
            "an entry with no kind",
            variant(TREE_OLDER_0_51, r#""kind": "file""#, r#""type": "file""#),
        ),
        (
            "an entry with no mode",
            variant(TREE_OLDER_0_51, r#""mode": 33188"#, r#""perm": 33188"#),
        ),
        (
            "an entry with no size",
            variant(TREE_OLDER_0_51, r#""size": 4"#, r#""length": 4"#),
        ),
        (
            "a mode that is not a number",
            variant(TREE_OLDER_0_51, r#""mode": 33188"#, r#""mode": "33188""#),
        ),
        (
            "entries that are not an array",
            variant(TREE_OLDER_0_51, "\"entries\": [", "\"entries\": {\"0\": ["),
        ),
    ];
    for (what, text) in cases {
        let err = tree(&text, TREE_OLDER_ID).expect_err(what);
        assert!(
            matches!(err, StikkError::Environment { .. }),
            "{what}: {err:?}"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// `branch-list-v1`'s `unpublished_current_branch` (RFC 037 decision 3) — captured 2026-10-14 from
// real prikk 0.51.0 and 0.46.0 binaries, one capture per state. **Captured, never written.**
// ---------------------------------------------------------------------------------------------

/// A fresh repository at 0.51: nothing published, and prikk names the branch you are on.
const BRANCH_FRESH_0_51: &str = r#"{
  "schema_version": "branch-list-v1",
  "branches": [],
  "received": [],
  "unpublished_current_branch": "heads/main"
}"#;

/// The same repository with a commit **queued** and nothing sealed: still unpublished.
const BRANCH_QUEUED_0_51: &str = r#"{
  "schema_version": "branch-list-v1",
  "branches": [],
  "received": [],
  "unpublished_current_branch": "heads/main"
}"#;

/// After the first seal: `null`, and the branch is in `branches[]` instead.
const BRANCH_SEALED_0_51: &str = r#"{
  "schema_version": "branch-list-v1",
  "branches": [
    {"ref_name": "heads/main", "ref_state_id": "4c484507196cb1cb76a5e15f939121806c7da27ab9f630f6d72df0306166cf41", "closed": false, "current": true}
  ],
  "received": [],
  "unpublished_current_branch": null
}"#;

/// A fresh repository at **0.46**, one minor below the band: the key is **absent entirely**.
const BRANCH_FRESH_0_46: &str = r#"{
  "schema_version": "branch-list-v1",
  "branches": [],
  "received": []
}"#;

/// The three states prikk reports, each read as itself. **`null` and absent are not the same
/// fact**, and this is the test that keeps them apart.
#[test]
fn the_unpublished_current_branch_has_three_states() {
    for (what, text) in [
        ("fresh", BRANCH_FRESH_0_51),
        ("a queued commit, nothing sealed", BRANCH_QUEUED_0_51),
    ] {
        let list = refs(text, 51).expect(what);
        assert_eq!(
            list.unpublished_current,
            UnpublishedBranch::Branch("heads/main".to_string()),
            "{what}"
        );
    }

    let sealed = refs(BRANCH_SEALED_0_51, 51).expect("sealed");
    assert_eq!(
        sealed.unpublished_current,
        UnpublishedBranch::None,
        "prikk answered: there is none"
    );

    let old = refs(BRANCH_FRESH_0_46, 46).expect("0.46");
    assert_eq!(
        old.unpublished_current,
        UnpublishedBranch::NotReported,
        "0.46 cannot answer, which is not the same as answering none"
    );
}

/// **RFC 032's *published* test is untouched** (RFC 037 F4), and this is the assertion that says
/// so: the branch prikk names as unpublished is **not** in the list, and after the seal the same
/// name **is**. A `RefEntry` for it would have inverted the one question that list answers.
#[test]
fn the_unpublished_branch_is_never_in_the_ref_list() {
    let fresh = refs(BRANCH_FRESH_0_51, 51).expect("fresh");
    assert!(
        fresh.refs.is_empty(),
        "nothing is published yet: {:?}",
        fresh.refs
    );
    assert_eq!(fresh.unpublished_current.name(), Some("heads/main"));

    let sealed = refs(BRANCH_SEALED_0_51, 51).expect("sealed");
    assert_eq!(
        sealed
            .refs
            .iter()
            .map(|r| r.name.as_str())
            .collect::<Vec<_>>(),
        ["heads/main"],
        "the seal publishes it into the list"
    );
    assert_eq!(sealed.unpublished_current.name(), None);
}

/// **At or above the band the field is required** — its absence means stikk is reading a report it
/// does not understand, not that there is no such branch (`C-T2c′`). And a value that is neither a
/// branch name nor `null` is refused rather than carried.
#[test]
fn a_branch_listing_that_breaks_the_field_is_refused_inside_the_band() {
    let cases = [
        (
            "the field missing at 0.51",
            variant(
                BRANCH_FRESH_0_51,
                r#""unpublished_current_branch""#,
                r#""unpublished_branch""#,
            ),
        ),
        (
            // What `RefName::parse` actually rejects, which is the project-wide `INV-9` bar for
            // every ref name: empty, or carrying a control character. Testing against a stricter
            // rule would be testing a validator stikk does not have.
            "an empty ref name",
            variant(
                BRANCH_FRESH_0_51,
                r#""unpublished_current_branch": "heads/main""#,
                r#""unpublished_current_branch": """#,
            ),
        ),
        (
            "a ref name carrying a control character",
            variant(
                BRANCH_FRESH_0_51,
                r#""unpublished_current_branch": "heads/main""#,
                r#""unpublished_current_branch": "heads/ma\u001bin""#,
            ),
        ),
        (
            "a value that is neither a string nor null",
            variant(
                BRANCH_FRESH_0_51,
                r#""unpublished_current_branch": "heads/main""#,
                r#""unpublished_current_branch": true"#,
            ),
        ),
    ];
    for (what, text) in cases {
        let err = refs(&text, 51).expect_err(what);
        assert!(
            matches!(err, StikkError::Environment { .. }),
            "{what}: {err:?}"
        );
    }
}

/// **The same report, one minor below the band, is read without complaint.** The band decides, and
/// the field's absence never does — which is the whole reason the minor is a parameter here.
#[test]
fn the_field_is_not_required_below_the_band() {
    let text = variant(
        BRANCH_FRESH_0_51,
        r#",
  "unpublished_current_branch": "heads/main""#,
        "",
    );
    let list = refs(&text, 46).expect("0.46 reports no such field, and that is not an error");
    assert_eq!(list.unpublished_current, UnpublishedBranch::NotReported);
}

// ---------------------------------------------------------------------------------------------
// `diff-report-v1` (RFC 038) — prikk 0.51.0, captured 2026-10-14 by
// `.git-exclude/reports/038-compare/capture038.sh`. **Captured, never written.**
// ---------------------------------------------------------------------------------------------

/// Two blocks, carrying **every status F1 measured**: `added`, `binary`, `deleted`, `mode`,
/// `modified` (three of them: a CRLF change, a missing final newline, a trailing-space edit) and
/// `renamed`.
const DIFF_STATUSES_0_51: &str = r#"{
  "schema_version": "diff-report-v1",
  "from": {"point": "40603b7d9636b15537fa2468621231e91a327da6efc70cb758aac05d86da6d2b", "target_block_id": "40603b7d9636b15537fa2468621231e91a327da6efc70cb758aac05d86da6d2b"},
  "to": {"point": "05736a4b384b2c0bd106cea0f6dfc2aeb08658477dec543e61bd846f3bf5e3db", "target_block_id": "05736a4b384b2c0bd106cea0f6dfc2aeb08658477dec543e61bd846f3bf5e3db"},
  "entries": [
    {
      "path": "added.txt",
      "status": "added",
      "to": {"kind": "file", "encoding": "text", "mode": 33188, "size": 4},
      "minimal": true,
      "hunks": ["@@ -0,0 +1 @@\n+new\n"]
    },
    {
      "path": "b.bin",
      "status": "binary",
      "from": {"kind": "file", "encoding": "binary", "mode": 33188, "size": 6, "content_id": "a04c7b5b1c1bb9c0b28bee2d5ab4dc5707c3583199301c5e3eb7a069cbb28dc2"},
      "to": {"kind": "file", "encoding": "binary", "mode": 33188, "size": 7, "content_id": "8d71c569e89311208708dae4774995c92e9f15fd9ed2f026defa0db3ca45ba7d"},
      "minimal": true,
      "hunks": []
    },
    {
      "path": "crlf.txt",
      "status": "modified",
      "from": {"kind": "file", "encoding": "text", "mode": 33188, "size": 5},
      "to": {"kind": "file", "encoding": "text", "mode": 33188, "size": 6},
      "minimal": true,
      "hunks": ["@@ -1 +1 @@\n-crlf\n+crlf\r\n"]
    },
    {
      "path": "del.txt",
      "status": "deleted",
      "from": {"kind": "file", "encoding": "text", "mode": 33188, "size": 5},
      "minimal": true,
      "hunks": ["@@ -1 +0,0 @@\n-gone\n"]
    },
    {
      "path": "mode.sh",
      "status": "mode",
      "from": {"kind": "file", "encoding": "text", "mode": 33188, "size": 2},
      "to": {"kind": "file", "encoding": "text", "mode": 33261, "size": 2},
      "minimal": true,
      "hunks": []
    },
    {
      "path": "new.md",
      "status": "renamed",
      "from_path": "old.md",
      "from": {"kind": "file", "encoding": "text", "mode": 33188, "size": 8},
      "to": {"kind": "file", "encoding": "text", "mode": 33188, "size": 8},
      "minimal": true,
      "hunks": []
    },
    {
      "path": "nl.txt",
      "status": "modified",
      "from": {"kind": "file", "encoding": "text", "mode": 33188, "size": 3},
      "to": {"kind": "file", "encoding": "text", "mode": 33188, "size": 2},
      "minimal": true,
      "hunks": ["@@ -1 +1 @@\n-nl\n+nl\n\\ No newline at end of file\n"]
    },
    {
      "path": "text.txt",
      "status": "modified",
      "from": {"kind": "file", "encoding": "text", "mode": 33188, "size": 14},
      "to": {"kind": "file", "encoding": "text", "mode": 33188, "size": 14},
      "minimal": true,
      "hunks": ["@@ -1,3 +1,3 @@\n one\n-two\n+TWO\n three\n"]
    },
    {
      "path": "ws.txt",
      "status": "modified",
      "from": {"kind": "file", "encoding": "text", "mode": 33188, "size": 5},
      "to": {"kind": "file", "encoding": "text", "mode": 33188, "size": 7},
      "minimal": true,
      "hunks": ["@@ -1 +1 @@\n-keep\n+keep  \n"]
    }
  ],
  "unsupported_paths": []
}"#;

/// Two points that are the same block: **no entries, and that is a real answer**, not an
/// unreported one.
const DIFF_IDENTICAL_0_51: &str = r#"{
  "schema_version": "diff-report-v1",
  "from": {"point": "heads/main", "target_block_id": "05736a4b384b2c0bd106cea0f6dfc2aeb08658477dec543e61bd846f3bf5e3db"},
  "to": {"point": "05736a4b384b2c0bd106cea0f6dfc2aeb08658477dec543e61bd846f3bf5e3db", "target_block_id": "05736a4b384b2c0bd106cea0f6dfc2aeb08658477dec543e61bd846f3bf5e3db"},
  "entries": [],
  "unsupported_paths": []
}"#;

/// **The bare `diff`**: the worktree against the tip plus a queue of 1, with an unsupported path.
const DIFF_WORKTREE_0_51: &str = r#"{
  "schema_version": "diff-report-v1",
  "from": {"point": "heads/main", "target_block_id": "05736a4b384b2c0bd106cea0f6dfc2aeb08658477dec543e61bd846f3bf5e3db", "queued_patches": 1},
  "to": {"point": "worktree", "target_block_id": "worktree"},
  "entries": [
    {
      "path": "wt.txt",
      "status": "added",
      "to": {"kind": "file", "encoding": "text", "mode": 33188, "size": 3},
      "minimal": true,
      "hunks": ["@@ -0,0 +1 @@\n+wt\n"]
    }
  ],
  "unsupported_paths": [{"path": "link", "refusal": "precondition not met: link: worktree symlink authoring is out of scope"}]
}"#;

fn two_points() -> Comparison {
    Comparison::Points {
        from: "a".repeat(64),
        to: "b".repeat(64),
    }
}

/// Every status reads, with its side objects where its status says they are — and **prikk's hunks
/// arrive whole and unaltered**, which is the one thing stikk must not touch (§7 trap 1).
#[test]
fn every_measured_status_reads_with_its_own_sides() {
    let d = diff(DIFF_STATUSES_0_51, &two_points()).expect("the captured report");
    let got: Vec<(&str, &str)> = d
        .entries
        .iter()
        .map(|e| (e.status.as_str(), e.path.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("added", "added.txt"),
            ("binary", "b.bin"),
            ("modified", "crlf.txt"),
            ("deleted", "del.txt"),
            ("mode", "mode.sh"),
            ("renamed", "new.md"),
            ("modified", "nl.txt"),
            ("modified", "text.txt"),
            ("modified", "ws.txt"),
        ]
    );

    let by_path = |path: &str| -> &crate::DiffEntry {
        d.entries
            .iter()
            .find(|e| e.path == path)
            .unwrap_or_else(|| panic!("no entry for {path}"))
    };

    // `added` has a right side and no left; `deleted` the reverse.
    assert!(by_path("added.txt").from.is_none() && by_path("added.txt").to.is_some());
    assert!(by_path("del.txt").to.is_none() && by_path("del.txt").from.is_some());
    // `renamed` names the old path, and has both sides.
    assert_eq!(by_path("new.md").from_path.as_deref(), Some("old.md"));
    // `mode` carries both modes and no hunks.
    let mode = by_path("mode.sh");
    assert_eq!(mode.from.as_ref().map(|f| f.mode), Some(0o100_644));
    assert_eq!(mode.to.as_ref().map(|f| f.mode), Some(0o100_755));
    assert!(mode.hunks.is_empty());
    // `binary` carries both ids and sizes, and no hunks — never bytes.
    let bin = by_path("b.bin");
    assert_eq!(
        bin.from.as_ref().map(|f| f.encoding.as_str()),
        Some("binary")
    );
    assert!(bin.from.as_ref().is_some_and(|f| f.content_id.is_some()));
    assert!(bin.to.as_ref().is_some_and(|f| f.content_id.is_some()));
    assert!(bin.hunks.is_empty());
    // A text side carries no `content_id` at all.
    assert!(
        by_path("text.txt")
            .from
            .as_ref()
            .is_some_and(|f| f.content_id.is_none())
    );
}

/// **prikk's hunks arrive byte for byte**, including the three cases a whitespace-blind renderer
/// would lose: a CRLF line, a trailing-space edit, and a missing final newline with prikk's own
/// note after it.
#[test]
fn prikks_hunks_arrive_exactly_as_prikk_wrote_them() {
    let d = diff(DIFF_STATUSES_0_51, &two_points()).expect("parses");
    let hunks = |path: &str| -> Vec<String> {
        d.entries
            .iter()
            .find(|e| e.path == path)
            .map(|e| e.hunks.clone())
            .unwrap_or_default()
    };
    assert_eq!(
        hunks("text.txt"),
        ["@@ -1,3 +1,3 @@\n one\n-two\n+TWO\n three\n"]
    );
    assert_eq!(hunks("crlf.txt"), ["@@ -1 +1 @@\n-crlf\n+crlf\r\n"]);
    assert_eq!(hunks("ws.txt"), ["@@ -1 +1 @@\n-keep\n+keep  \n"]);
    assert_eq!(
        hunks("nl.txt"),
        ["@@ -1 +1 @@\n-nl\n+nl\n\\ No newline at end of file\n"]
    );
}

/// **Two identical points are an empty comparison, and an empty comparison is an answer.** It must
/// never be confused with the band below 0.46, where stikk asked nothing.
#[test]
fn identical_points_read_as_an_empty_comparison() {
    let d = diff(DIFF_IDENTICAL_0_51, &two_points()).expect("parses");
    assert!(d.entries.is_empty());
    assert!(d.unsupported_paths.is_empty());
    assert_eq!(d.from.queued, QueuedOnSide::NotApplicable);
}

/// The worktree form: **the word `worktree` as a target, a queue on the left side, and an
/// unsupported path with `commit`'s own refusal.**
#[test]
fn the_bare_diffs_sides_carry_the_worktree_and_the_queue() {
    let d = diff(DIFF_WORKTREE_0_51, &Comparison::WorktreeAgainstBaseline).expect("parses");
    assert_eq!(d.to.point, "worktree");
    assert_eq!(d.to.target, DiffTarget::Worktree);
    assert!(matches!(d.from.target, DiffTarget::Block(_)));
    assert_eq!(d.from.queued, QueuedOnSide::Queued(1));
    assert_eq!(
        d.to.queued,
        QueuedOnSide::NotApplicable,
        "only the left side of a bare diff folds a queue"
    );
    assert_eq!(d.unsupported_paths.len(), 1);
    assert_eq!(d.unsupported_paths[0].path, "link");
    assert!(
        d.unsupported_paths[0]
            .refusal
            .contains("worktree symlink authoring is out of scope"),
        "prikk's own words (`ER-02`)"
    );
}

/// **`queued_patches` absent means none queued on a bare `diff`'s left side, and nothing at all
/// anywhere else** (§7 trap 2). Both halves, because collapsing them would make every two-point
/// comparison read as "0 queued" — a claim prikk never made.
#[test]
fn an_absent_queue_count_means_none_only_on_a_bare_diffs_left_side() {
    let without = variant(DIFF_WORKTREE_0_51, r#", "queued_patches": 1"#, "");
    let d = diff(&without, &Comparison::WorktreeAgainstBaseline).expect("parses");
    assert_eq!(
        d.from.queued,
        QueuedOnSide::Queued(0),
        "absent here is none queued"
    );

    let two = diff(DIFF_STATUSES_0_51, &two_points()).expect("parses");
    assert_eq!(two.from.queued, QueuedOnSide::NotApplicable);
    assert_eq!(two.to.queued, QueuedOnSide::NotApplicable);
}

/// **A status stikk has not measured is kept with its hunks**, not refused. prikk's own schema
/// already names one it says it does not produce today.
#[test]
fn an_unmeasured_status_is_kept_as_prikks_word() {
    let text = variant(
        DIFF_STATUSES_0_51,
        r#""status": "modified""#,
        r#""status": "symlink""#,
    );
    let d = diff(&text, &two_points()).expect("an unknown status does not cost the comparison");
    assert!(
        d.entries.iter().any(|e| e.status == "symlink"),
        "prikk's word survives"
    );
    assert_eq!(d.entries.len(), 9, "and every other entry is still there");
}

/// Everything the reader **does** require, one broken report each.
#[test]
fn a_diff_report_that_breaks_the_measured_shape_is_refused() {
    let cases: Vec<(&str, String, Comparison)> = vec![
        (
            "another schema entirely",
            variant(DIFF_STATUSES_0_51, "diff-report-v1", "diff-report-v2"),
            two_points(),
        ),
        (
            "a target that is neither an id nor `worktree`",
            variant(
                DIFF_STATUSES_0_51,
                r#""target_block_id": "05"#,
                r#""target_block_id": "zz"#,
            ),
            two_points(),
        ),
        (
            // §7 trap 3: the word is only a target where the point says so.
            "a `worktree` target on a side whose point is a ref",
            variant(
                DIFF_WORKTREE_0_51,
                r#""point": "worktree", "target_block_id": "worktree""#,
                r#""point": "heads/other", "target_block_id": "worktree""#,
            ),
            Comparison::WorktreeAgainstBaseline,
        ),
        (
            "a `worktree` point whose target is an id",
            variant(
                DIFF_WORKTREE_0_51,
                r#""point": "worktree", "target_block_id": "worktree""#,
                &format!(
                    r#""point": "worktree", "target_block_id": "{}""#,
                    "c".repeat(64)
                ),
            ),
            Comparison::WorktreeAgainstBaseline,
        ),
        (
            "an `added` entry carrying a `from` side",
            variant(
                DIFF_STATUSES_0_51,
                r#""path": "added.txt",
      "status": "added","#,
                r#""path": "added.txt",
      "status": "added",
      "from": {"kind": "file", "encoding": "text", "mode": 33188, "size": 4},"#,
            ),
            two_points(),
        ),
        (
            "a `deleted` entry carrying a `to` side",
            variant(
                DIFF_STATUSES_0_51,
                r#""path": "del.txt",
      "status": "deleted","#,
                r#""path": "del.txt",
      "status": "deleted",
      "to": {"kind": "file", "encoding": "text", "mode": 33188, "size": 5},"#,
            ),
            two_points(),
        ),
        (
            "a `renamed` entry with no `from_path`",
            variant(DIFF_STATUSES_0_51, r#""from_path": "old.md","#, ""),
            two_points(),
        ),
        (
            "a `modified` entry missing a side",
            variant(
                DIFF_STATUSES_0_51,
                r#""path": "ws.txt",
      "status": "modified",
      "from": {"kind": "file", "encoding": "text", "mode": 33188, "size": 5},"#,
                r#""path": "ws.txt",
      "status": "modified","#,
            ),
            two_points(),
        ),
        (
            "an entry with an empty path",
            variant(DIFF_STATUSES_0_51, r#""path": "ws.txt""#, r#""path": """#),
            two_points(),
        ),
        (
            "a `minimal` that is not a boolean",
            variant(
                DIFF_STATUSES_0_51,
                r#""minimal": true"#,
                r#""minimal": "true""#,
            ),
            two_points(),
        ),
        (
            "a hunk that is not a string",
            variant(
                DIFF_STATUSES_0_51,
                r#""hunks": ["@@ -0,0 +1 @@\n+new\n"]"#,
                r#""hunks": [42]"#,
            ),
            two_points(),
        ),
        (
            "no `unsupported_paths` at all",
            variant(
                DIFF_STATUSES_0_51,
                r#""unsupported_paths""#,
                r#""unsupported""#,
            ),
            two_points(),
        ),
    ];
    for (what, text, comparison) in cases {
        let err = diff(&text, &comparison).expect_err(what);
        assert!(
            matches!(err, StikkError::Environment { .. }),
            "{what}: {err:?}"
        );
    }
}

/// **An entry's `raw` is multi-line, indented JSON**, which is what the raw view is for — and the
/// fact a consumer must not flatten. `Json::render` writes prikk's fields in prikk's order with a
/// per-depth pad; a view that handed the whole string to a prose escaper would turn every newline
/// into a literal `\n` and lose the nesting entirely (review v1 §2).
#[test]
fn an_entrys_raw_fields_are_multi_line_indented_json() {
    let d = diff(DIFF_STATUSES_0_51, &two_points()).expect("parses");
    let entry = d
        .entries
        .iter()
        .find(|e| e.path == "ws.txt")
        .expect("ws.txt");
    let lines: Vec<&str> = entry.raw.lines().collect();
    assert!(
        lines.len() > 10,
        "the raw fields span many lines, not one: {:?}",
        entry.raw
    );
    assert_eq!(lines[0], "{");
    assert!(
        lines.iter().any(|l| l.starts_with("  \"path\"")),
        "nesting is carried by leading spaces: {lines:?}"
    );
    assert!(
        lines.iter().any(|l| l.starts_with("    \"kind\"")),
        "and deeper nesting by more of them: {lines:?}"
    );
    // The hunk inside it keeps JSON's own escapes, so a content newline is `\n` **inside a string
    // value** — distinct from the newlines that separate the rows.
    assert!(
        entry.raw.contains(r#""@@ -1 +1 @@\n-keep\n+keep  \n""#),
        "{}",
        entry.raw
    );
}

// -------------------------------------------------------------------------------------------
// RFC 040: `verify-report-v1`.
//
// **Captured from real prikk binaries**, 2026-10-15, by the two scripts in
// `.git-exclude/reports/040-verify/`: a sound repository, one with a byte flipped inside
// `containers/blob/a.container`, and one with a queued commit's WAL record torn. The 0.39 report
// is the band floor's own, so both ends of the validated range are pinned here.

/// Sound, at **0.51.0**. 17 stages.
const VERIFY_SOUND_0_51: &str = r##"{
  "schema_version": "verify-report-v1",
  "verdict": {
    "ok": true,
    "failed_conditions": []
  },
  "active_sessions": {"count": 1, "verified_count": 1},
  "stages": [
    {"stage": "objects", "status": "evaluated"},
    {"stage": "refs", "status": "evaluated"},
    {"stage": "ref-update-schema-trust", "status": "evaluated"},
    {"stage": "wal-replay", "status": "evaluated"},
    {"stage": "wal-persistence", "status": "evaluated"},
    {"stage": "rollback-drafts", "status": "evaluated"},
    {"stage": "wal-record-schema", "status": "evaluated"},
    {"stage": "active-wal-metadata", "status": "evaluated"},
    {"stage": "commit-witness", "status": "evaluated"},
    {"stage": "publication-reclassification", "status": "evaluated"},
    {"stage": "commit-index", "status": "evaluated"},
    {"stage": "lifecycle-cache", "status": "evaluated"},
    {"stage": "wal-ordering", "status": "evaluated"},
    {"stage": "received-refs", "status": "evaluated"},
    {"stage": "local-tag-trust", "status": "evaluated"},
    {"stage": "object-connectivity", "status": "evaluated"},
    {"stage": "appended-file-tails", "status": "evaluated"}
  ]
}"##;

/// The **`item-failure`** case at 0.51.0: prikk exits 1 and still prints a complete report (F2).
const VERIFY_ITEM_FAILURE_0_51: &str = r##"{
  "schema_version": "verify-report-v1",
  "verdict": {
    "ok": false,
    "failed_conditions": [
      {"id": "item-failure", "message": "repository verification found at least one failed object, block, or ref; see item outcomes above"}
    ]
  },
  "active_sessions": {"count": 1, "verified_count": 1},
  "stages": [
    {"stage": "objects", "status": "evaluated"},
    {"stage": "refs", "status": "evaluated"},
    {"stage": "ref-update-schema-trust", "status": "evaluated"},
    {"stage": "wal-replay", "status": "evaluated"},
    {"stage": "wal-persistence", "status": "evaluated"},
    {"stage": "rollback-drafts", "status": "evaluated"},
    {"stage": "wal-record-schema", "status": "evaluated"},
    {"stage": "active-wal-metadata", "status": "evaluated"},
    {"stage": "commit-witness", "status": "evaluated"},
    {"stage": "publication-reclassification", "status": "evaluated"},
    {"stage": "commit-index", "status": "evaluated"},
    {"stage": "lifecycle-cache", "status": "evaluated"},
    {"stage": "wal-ordering", "status": "evaluated"},
    {"stage": "received-refs", "status": "evaluated"},
    {"stage": "local-tag-trust", "status": "evaluated"},
    {"stage": "object-connectivity", "status": "evaluated"},
    {"stage": "appended-file-tails", "status": "evaluated"}
  ]
}"##;

/// The **`commit-witness-integrity`** case at 0.51.0: exit 1, and a complete report.
const VERIFY_WITNESS_0_51: &str = r##"{
  "schema_version": "verify-report-v1",
  "verdict": {
    "ok": false,
    "failed_conditions": [
      {"id": "commit-witness-integrity", "message": "a queued commit you were told had succeeded disagrees with the WAL in a way the WAL's own sound prefix cannot explain (RFC 166)"}
    ]
  },
  "active_sessions": {"count": 1, "verified_count": 1},
  "stages": [
    {"stage": "objects", "status": "evaluated"},
    {"stage": "refs", "status": "evaluated"},
    {"stage": "ref-update-schema-trust", "status": "evaluated"},
    {"stage": "wal-replay", "status": "evaluated"},
    {"stage": "wal-persistence", "status": "evaluated"},
    {"stage": "rollback-drafts", "status": "evaluated"},
    {"stage": "wal-record-schema", "status": "evaluated"},
    {"stage": "active-wal-metadata", "status": "evaluated"},
    {"stage": "commit-witness", "status": "evaluated"},
    {"stage": "publication-reclassification", "status": "evaluated"},
    {"stage": "commit-index", "status": "evaluated"},
    {"stage": "lifecycle-cache", "status": "evaluated"},
    {"stage": "wal-ordering", "status": "evaluated"},
    {"stage": "received-refs", "status": "evaluated"},
    {"stage": "local-tag-trust", "status": "evaluated"},
    {"stage": "object-connectivity", "status": "evaluated"},
    {"stage": "appended-file-tails", "status": "evaluated"}
  ]
}"##;

/// Sound, at the band floor **0.39.0**. **14 stages, not 17**, and the three it lacks are absent
/// rather than renamed. This fixture is why nothing here counts or names a stage.
const VERIFY_SOUND_0_39: &str = r##"{
  "schema_version": "verify-report-v1",
  "verdict": {
    "ok": true,
    "failed_conditions": []
  },
  "active_sessions": {"count": 1, "verified_count": 1},
  "stages": [
    {"stage": "objects", "status": "evaluated"},
    {"stage": "refs", "status": "evaluated"},
    {"stage": "ref-update-schema-trust", "status": "evaluated"},
    {"stage": "wal-replay", "status": "evaluated"},
    {"stage": "wal-persistence", "status": "evaluated"},
    {"stage": "rollback-drafts", "status": "evaluated"},
    {"stage": "wal-record-schema", "status": "evaluated"},
    {"stage": "active-wal-metadata", "status": "evaluated"},
    {"stage": "publication-reclassification", "status": "evaluated"},
    {"stage": "commit-index", "status": "evaluated"},
    {"stage": "lifecycle-cache", "status": "evaluated"},
    {"stage": "wal-ordering", "status": "evaluated"},
    {"stage": "received-refs", "status": "evaluated"},
    {"stage": "local-tag-trust", "status": "evaluated"}
  ]
}"##;

#[test]
fn a_sound_report_reads_as_sound_with_every_stage_prikk_listed() {
    let report = verify(VERIFY_SOUND_0_51).expect("the captured sound report reads");
    assert!(report.verdict.ok);
    assert!(report.verdict.failed_conditions.is_empty());
    assert_eq!(
        report.active_sessions,
        Some(ActiveSessions {
            count: 1,
            verified_count: 1
        })
    );
    // prikk's order, and the count is prikk's rather than stikk's.
    assert_eq!(report.stages.len(), 17);
    assert_eq!(report.stages[0].stage, "objects");
    assert_eq!(report.stages[0].status, StageStatus::Evaluated);
    assert_eq!(report.stages[16].stage, "appended-file-tails");
    assert!(
        report
            .stages
            .iter()
            .all(|s| s.status == StageStatus::Evaluated)
    );
    // The raw view's text is prikk's own report, not a summary of it.
    assert!(report.raw.contains("verify-report-v1"));
}

#[test]
fn the_band_floors_shorter_stage_list_reads_just_as_well() {
    // **0.39 reports 14 stages and 0.51 reports 17**, both measured. A reader that knew the list
    // would have broken between two versions stikk claims to support.
    let report = verify(VERIFY_SOUND_0_39).expect("the captured 0.39 report reads");
    assert!(report.verdict.ok);
    assert_eq!(report.stages.len(), 14);
    let names: Vec<&str> = report.stages.iter().map(|s| s.stage.as_str()).collect();
    for absent in [
        "commit-witness",
        "object-connectivity",
        "appended-file-tails",
    ] {
        assert!(
            !names.contains(&absent),
            "{absent} is not a 0.39 stage: {names:?}"
        );
    }
}

#[test]
fn a_damaged_report_carries_prikks_condition_verbatim() {
    for (text, id, fragment) in [
        (
            VERIFY_ITEM_FAILURE_0_51,
            "item-failure",
            "see item outcomes above",
        ),
        (
            VERIFY_WITNESS_0_51,
            "commit-witness-integrity",
            "disagrees with the WAL",
        ),
    ] {
        let report = verify(text).expect("a damaged report still reads");
        assert!(!report.verdict.ok);
        assert_eq!(report.verdict.failed_conditions.len(), 1);
        let condition = &report.verdict.failed_conditions[0];
        assert_eq!(condition.id, id);
        assert!(condition.message.contains(fragment), "{condition:?}");
        // **Every stage still reported** on both damage cases (F2): the verdict carries the
        // signal, and the stages confirm coverage rather than pointing at the fault.
        assert!(
            report
                .stages
                .iter()
                .all(|s| s.status == StageStatus::Evaluated),
            "{:?}",
            report.stages
        );
    }
}

#[test]
fn a_verdict_that_disagrees_with_its_own_conditions_is_refused() {
    // prikk derives `ok` and the conditions from one declaration, so they cannot disagree in a
    // report stikk understands, and there is no honest way to pick one: believing `ok` hides
    // damage, believing the conditions contradicts prikk's own verdict. Both directions.
    let ok_but_failing = VERIFY_SOUND_0_51.replace(
        r#""failed_conditions": []"#,
        r#""failed_conditions": [{"id": "x", "message": "y"}]"#,
    );
    assert_eq!(
        verify(&ok_but_failing)
            .expect_err("ok: true beside a condition is refused")
            .class(),
        "environment"
    );

    let failing_but_ok = VERIFY_ITEM_FAILURE_0_51.replace(r#""ok": false"#, r#""ok": true"#);
    assert_eq!(
        verify(&failing_but_ok)
            .expect_err("ok: true beside conditions is refused")
            .class(),
        "environment"
    );
}

#[test]
fn the_readers_negatives_are_all_environment_errors() {
    const STAGE_ROW: &str = r#"{"stage": "refs", "status": "evaluated"}"#;
    for (label, text) in [
        (
            "another schema",
            VERIFY_SOUND_0_51.replace("verify-report-v1", "verify-report-v2"),
        ),
        (
            "a condition with no message",
            VERIFY_ITEM_FAILURE_0_51.replace(
                r#", "message": "repository verification found at least one failed object, block, or ref; see item outcomes above""#,
                "",
            ),
        ),
        (
            "a stage with no status",
            VERIFY_SOUND_0_51.replace(STAGE_ROW, r#"{"stage": "refs"}"#),
        ),
        (
            "a stage with no name",
            VERIFY_SOUND_0_51.replace(STAGE_ROW, r#"{"status": "evaluated"}"#),
        ),
        (
            "a stage whose name is empty",
            VERIFY_SOUND_0_51.replace(STAGE_ROW, r#"{"stage": "", "status": "evaluated"}"#),
        ),
        (
            "a failed stage with no message",
            VERIFY_SOUND_0_51.replace(STAGE_ROW, r#"{"stage": "refs", "status": "failed"}"#),
        ),
        (
            "a verdict that is not there",
            VERIFY_SOUND_0_51.replace(r#""verdict""#, r#""verdicts""#),
        ),
        ("not json at all", "error: no repository here".to_string()),
    ] {
        let err = verify(&text).err().unwrap_or_else(|| panic!("{label} must be refused"));
        assert_eq!(err.class(), "environment", "{label}");
    }
}

#[test]
fn an_unmeasured_stage_status_is_kept_as_prikks_word() {
    // Neither guessed at nor folded into `evaluated`, which would be stikk inventing a clean
    // result for an outcome it does not understand.
    let text = VERIFY_SOUND_0_51.replace(
        r#"{"stage": "refs", "status": "evaluated"}"#,
        r#"{"stage": "refs", "status": "skipped-for-now", "why": "a field stikk has never seen"}"#,
    );
    let report = verify(&text).expect("an unmeasured status still reads");
    let refs = report
        .stages
        .iter()
        .find(|s| s.stage == "refs")
        .expect("the refs stage is present");
    assert_eq!(
        refs.status,
        StageStatus::Other("skipped-for-now".to_string())
    );
    // Its own field is not lost: the raw view still carries prikk's whole report.
    assert!(
        report.raw.contains("a field stikk has never seen"),
        "{}",
        report.raw
    );
}

// ------------------------- RFC 077 §4 (F-A): what prikk found wrong with publication trust
//
// **Captured from prikk 0.62.0**, 2026-12-02, by
// `.git-exclude/reports/077-prikk-0-62-rebaseline/chain.sh`: a format-9 repository whose
// `.prikk/trust/transitions.container` was removed while its witness stayed -- the state a
// half-restored backup leaves. Captured, never written: the code and the sentence are prikk's.

/// prikk 0.62.0's own report for a damaged trust chain, trimmed to the fields this reads.
const VERIFY_CHAIN_BROKEN_0_62: &str = r##"{
  "schema_version": "verify-report-v1",
  "verdict": {
    "ok": false,
    "failed_conditions": [
      {"id": "publication-trust", "message": "repository has publication-trust issues"}
    ]
  },
  "active_sessions": {"count": 1, "verified_count": 1},
  "publication_trust_issues": [
    {"code": "PRIKK-TRUST-CHAIN-BROKEN", "object_type": null, "object_id": null, "key_id": null, "outcome": null, "message": "the trust chain is damaged (the chain holds 0 record(s) and its witness (outside the chain file) records 1: the chain file was lost or cut); no writer trusts a damaged chain, and nothing repairs one automatically (that would change what is trusted)"}
  ],
  "ref_publication_issues": [],
  "stages": [
    {"stage": "objects", "status": "evaluated"}
  ]
}"##;

/// **prikk's code and prikk's sentence, both read** (RFC 077 §4, F-A) -- and the three fields
/// prikk writes `null` for a repository-wide finding are read as absent, not refused.
#[test]
fn a_publication_trust_issue_carries_prikks_code_and_prikks_sentence() {
    let report = verify(VERIFY_CHAIN_BROKEN_0_62).expect("prikk 0.62.0's own report reads");
    assert!(!report.verdict.ok, "a damaged chain fails the verdict");
    assert_eq!(report.publication_trust_issues.len(), 1);
    let issue = &report.publication_trust_issues[0];
    assert_eq!(issue.code, "PRIKK-TRUST-CHAIN-BROKEN");
    assert!(
        issue.message.starts_with("the trust chain is damaged"),
        "prikk's words, verbatim: {}",
        issue.message
    );
    assert_eq!(issue.object_id, None, "`null` is nothing to say");
    assert_eq!(issue.object_type, None);
    assert_eq!(issue.key_id, None);
    // **The condition says far less**, which is the whole finding.
    assert_eq!(
        report.verdict.failed_conditions[0].message,
        "repository has publication-trust issues"
    );
}

/// **A code stikk has never seen is carried**, like `ReceivedUnadopted::code`: prikk names a new
/// kind of trust failure with each release, and a reader that routed on the code would turn one
/// into an error over a finding prikk had worded perfectly well.
#[test]
fn a_publication_trust_code_stikk_has_never_seen_is_still_prikks_sentence() {
    let text =
        VERIFY_CHAIN_BROKEN_0_62.replace("PRIKK-TRUST-CHAIN-BROKEN", "PRIKK-TRUST-SOMETHING-NEW");
    let report = verify(&text).expect("an open set's new value is not an error");
    assert_eq!(
        report.publication_trust_issues[0].code,
        "PRIKK-TRUST-SOMETHING-NEW"
    );
}

/// The object and the key **where prikk names them**, as a per-object finding does.
#[test]
fn a_publication_trust_issue_about_one_object_keeps_what_it_is_about() {
    let text = VERIFY_CHAIN_BROKEN_0_62
        .replace(r#""object_id": null"#, r#""object_id": "aaaa""#)
        .replace(r#""object_type": null"#, r#""object_type": "block""#)
        .replace(
            r#""key_id": null"#,
            r#""key_id": "ed25519-0f1e2d3c4b5a6978""#,
        );
    let report = verify(&text).expect("a per-object finding reads");
    let issue = &report.publication_trust_issues[0];
    assert_eq!(issue.object_id.as_deref(), Some("aaaa"));
    assert_eq!(issue.object_type.as_deref(), Some("block"));
    assert_eq!(issue.key_id.as_deref(), Some("ed25519-0f1e2d3c4b5a6978"));
}

/// Absent means none: every prikk that reports no such array, and every sound repository.
#[test]
fn a_report_without_publication_trust_issues_has_none() {
    let report = verify(VERIFY_SOUND_0_51).expect("the captured 0.51 report reads");
    assert!(report.publication_trust_issues.is_empty());
}

/// The two fields a row states as fact are required.
#[test]
fn a_publication_trust_issue_missing_its_words_is_an_environment_error() {
    for (label, text) in [
        (
            "no code",
            VERIFY_CHAIN_BROKEN_0_62.replace(r#""code": "PRIKK-TRUST-CHAIN-BROKEN", "#, ""),
        ),
        (
            "no message",
            VERIFY_CHAIN_BROKEN_0_62.replace(
                r#", "message": "the trust chain is damaged"#,
                r#", "msg": "the trust chain is damaged"#,
            ),
        ),
    ] {
        let err = verify(&text)
            .err()
            .unwrap_or_else(|| panic!("{label} must be refused"));
        assert_eq!(err.class(), "environment", "{label}");
    }
}

// ------------------------------------------- RFC 077: the temporary files prikk warns about
//
// **Captured from prikk 0.62.0**, 2026-12-02, by
// `.git-exclude/reports/077-prikk-0-62-rebaseline/temp-files.sh`: a format-9 repository with
// three temporaries planted under prikk's own naming rule -- one whose writer is this machine's
// and gone, one naming another machine's writer token, and one in the old style prikk wrote
// before 0.61. Captured, never written: the paths, the pids and the reasons are prikk's.

/// prikk 0.62.0's own `temp_files` block, with the rest of the report as 0.51's.
const VERIFY_TEMPS_0_62: &str = r##"{
  "schema_version": "verify-report-v1",
  "verdict": {
    "ok": true,
    "failed_conditions": []
  },
  "active_sessions": {"count": 1, "verified_count": 1},
  "temp_files": {
    "stale": [
      {"path": ".prikk/cache/commit-index.v1.tmp.999999.b4d031bf6b03caa6.0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d", "pid": 999999}
    ],
    "unjudgeable": [
      {"path": ".prikk/FORMAT.tmp.999999.1234567890abcdef.0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d", "pid": 999999, "reason": "other-machine-or-namespace"},
      {"path": ".prikk/containers/index.container.tmp.424242.beefbeefbeefbeefbeefbeefbeefbeef", "pid": 424242, "reason": "old-style-name"}
    ]
  },
  "warning_counts": {"stale_temp_files": 1, "unjudgeable_temp_files": 2, "object_temp_files": 0},
  "stages": [
    {"stage": "objects", "status": "evaluated"},
    {"stage": "refs", "status": "evaluated"}
  ]
}"##;

/// **prikk's two lists, in prikk's order, with prikk's reasons** (RFC 077 decision 3).
#[test]
fn the_temporary_files_prikk_warned_about_are_read_as_prikk_reported_them() {
    let report = verify(VERIFY_TEMPS_0_62).expect("prikk 0.62.0's own report reads");
    assert!(
        report.verdict.ok,
        "the verdict is sound, and these warnings do not change that -- which is why stikk has \
         to say them"
    );
    assert_eq!(report.temp_files.stale.len(), 1);
    assert_eq!(
        report.temp_files.stale[0].path,
        ".prikk/cache/commit-index.v1.tmp.999999.b4d031bf6b03caa6.\
         0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d"
    );
    assert_eq!(report.temp_files.stale[0].pid, 999_999);
    // **prikk's order, kept**: the other machine's first, as prikk listed them.
    let reasons: Vec<UnjudgeableReason> = report
        .temp_files
        .unjudgeable
        .iter()
        .map(|row| row.reason)
        .collect();
    assert_eq!(
        reasons,
        vec![
            UnjudgeableReason::OtherMachineOrNamespace,
            UnjudgeableReason::OldStyleName,
        ]
    );
    assert_eq!(report.temp_files.unjudgeable[1].pid, 424_242);
}

/// **prikk's warning counts, read whole, with open keys** (RFC 078 decision 4).
///
/// prikk's own JSON page: *"one integer per kind of warning line the text prints, always all of
/// them"*, and *"the sum is the number of `warning:` lines plus the `signature-envelope` lines of
/// the text"*. 0.60 defined 18 kinds, 0.61 retired one and added two, 0.63 added
/// `anchor_not_read` -- so **a reader that knew the list would have broken three times in four
/// releases**, and this one names no kind at all.
///
/// **The run that fails it:** before this, `warning_counts` was not read, so `total()` was 0 over
/// a report carrying three counts and `kinds()` was 0 over an object with three keys.
#[test]
fn the_warning_counts_are_read_as_prikk_sent_them_with_open_keys() {
    let report = verify(VERIFY_TEMPS_0_62).expect("prikk 0.62.0's own report reads");
    assert!(report.warning_counts.is_reported());
    // 1 + 2 + 0, prikk's own numbers from the capture above.
    assert_eq!(report.warning_counts.total(), 3);
    assert_eq!(report.warning_counts.kinds(), 3);
    assert_eq!(report.warning_counts.of("stale_temp_files"), 1);
    assert_eq!(report.warning_counts.of("unjudgeable_temp_files"), 2);
    // **A key prikk did not send answers 0**, which is prikk's own answer for a kind with no
    // warning: a reader cannot tell the two apart, and nothing stikk says depends on telling
    // them apart.
    assert_eq!(report.warning_counts.of("anchor_not_read"), 0);

    // **A kind stikk has never heard of is counted like any other.** This is the 0.63 shape: the
    // key prikk added, beside a name no release has ever used.
    let text = VERIFY_TEMPS_0_62.replace(
        r#""warning_counts": {"stale_temp_files": 1, "unjudgeable_temp_files": 2, "object_temp_files": 0}"#,
        r#""warning_counts": {"stale_temp_files": 1, "anchor_not_read": 1, "a_kind_from_the_future": 2}"#,
    );
    let later = verify(&text).expect("an open set's new key is not an error");
    assert_eq!(later.warning_counts.total(), 4);
    assert_eq!(later.warning_counts.of("a_kind_from_the_future"), 2);
    assert_eq!(later.warning_counts.kinds(), 3);
}

/// **A count stikk cannot hold is an environment error that names the key** (RFC 078 decision 4),
/// never a silent `0`.
///
/// A negative or fractional number, a number past `2^64 - 1`, a string, `null` and an object all
/// mean the same thing here: stikk is reading a report it does not know, and **a claim about how
/// many warnings prikk printed must not be built on a value stikk had to guess at**.
///
/// **The run that fails it:** with the value coerced (or the object unread), each of these reports
/// read as *sound, nothing else to say*.
#[test]
fn a_warning_count_that_is_not_a_count_is_refused_and_names_the_key() {
    for (label, value) in [
        ("negative", "-1"),
        ("fractional", "1.5"),
        ("past u64", "18446744073709551616"),
        ("a string", r#""1""#),
        ("null", "null"),
        ("an object", "{}"),
    ] {
        let text = VERIFY_TEMPS_0_62.replace(
            r#""object_temp_files": 0"#,
            &format!(r#""anchor_not_read": {value}"#),
        );
        let err = verify(&text)
            .err()
            .unwrap_or_else(|| panic!("{label} must be refused, not coerced"));
        let said = err.to_string();
        assert_eq!(err.class(), "environment", "{label}: {said}");
        assert!(
            said.contains("anchor_not_read"),
            "{label}: the key is named: {said}"
        );
    }

    // **And `warning_counts` itself must be an object.**
    let text = VERIFY_TEMPS_0_62.replace(
        r#""warning_counts": {"stale_temp_files": 1, "unjudgeable_temp_files": 2, "object_temp_files": 0}"#,
        r#""warning_counts": 3"#,
    );
    let err = verify(&text).expect_err("a number where the object belongs is refused");
    assert!(
        err.to_string().contains("warning_counts"),
        "{}",
        err.to_string()
    );
}

/// **Below 0.61 the block does not exist, and absent is none** -- so the reader needs no version
/// band, as RFC 076's own 0.60 arrays do not.
#[test]
fn a_verify_report_without_the_block_has_no_temporary_files() {
    let report = verify(VERIFY_SOUND_0_51).expect("the captured 0.51 report reads");
    assert!(
        report.temp_files.is_empty(),
        "a prikk that said nothing about temporary files has said nothing: {:?}",
        report.temp_files
    );
    let report = verify(VERIFY_SOUND_0_39).expect("the captured 0.39 report reads");
    assert!(report.temp_files.is_empty());
}

/// **`unjudgeable[].reason` is a closed set**, unlike a key's `defect`: each value is a sentence
/// stikk writes itself, because prikk's JSON gives the id alone. A value stikk cannot word is an
/// environment error **that names it**, never a row drawn with the reason left blank.
#[test]
fn a_reason_stikk_cannot_word_is_an_environment_error_that_names_it() {
    let text = VERIFY_TEMPS_0_62.replace("old-style-name", "something-prikk-adds-in-0-63");
    let err = verify(&text).expect_err("a reason stikk has no sentence for must be refused");
    assert_eq!(err.class(), "environment");
    assert!(
        err.to_string().contains("something-prikk-adds-in-0-63"),
        "the error names the value: {err}"
    );
}

/// The block's own required fields, each one something a row states as fact.
#[test]
fn a_temporary_file_missing_a_field_is_an_environment_error() {
    for (label, text) in [
        (
            "no path",
            VERIFY_TEMPS_0_62.replace(
                r#""path": ".prikk/cache/commit-index.v1.tmp.999999.b4d031bf6b03caa6.0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d", "#,
                "",
            ),
        ),
        (
            "an empty path",
            VERIFY_TEMPS_0_62.replace(
                ".prikk/cache/commit-index.v1.tmp.999999.b4d031bf6b03caa6.0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d",
                "",
            ),
        ),
        (
            "no pid",
            VERIFY_TEMPS_0_62.replace(r#", "pid": 999999}"#, "}"),
        ),
        (
            "no reason",
            VERIFY_TEMPS_0_62.replace(r#", "reason": "old-style-name""#, ""),
        ),
        (
            "stale is not an array",
            VERIFY_TEMPS_0_62.replace(r#""stale": ["#, r#""stale": {"0": ["#),
        ),
    ] {
        let err = verify(&text)
            .err()
            .unwrap_or_else(|| panic!("{label} must be refused"));
        assert_eq!(err.class(), "environment", "{label}");
    }
}

// ---------------------------------------------------------------- RFC 053: the files readers
//
// **Captured from a real prikk 0.54.1 and 0.55.0**, 2026-10-29, by
// `.git-exclude/reports/053-get-files-back/measure053.sh` — one repository with four files
// (`a.txt`, `bin.dat`, `dir/sub/d.txt`, an executable `run.sh`), two blocks, and a receiver that
// imported a bundle from it. Captured, never written.

/// `cat --path a.txt --ref <B1> --format json`, prikk 0.54.1.
const PATH_CONTENT_0_54: &str = r#"{
  "schema_version": "path-content-v1",
  "point": "f687c8ff7394b57414d88b191700eb67b4a15b5598cb11fb1bd848f0c1746243",
  "target_block_id": "f687c8ff7394b57414d88b191700eb67b4a15b5598cb11fb1bd848f0c1746243",
  "path": "a.txt", "kind": "file", "encoding": "text", "mode": 33188, "size": 4
}"#;

/// `extract --ref <B1> ../out1 --plan-only --format json`, prikk 0.54.1.
const EXTRACT_PLAN_0_54: &str = r#"{
  "schema_version": "extract-report-v1",
  "extract_repository": "/tmp/scratch/r/.prikk",
  "point": "f687c8ff7394b57414d88b191700eb67b4a15b5598cb11fb1bd848f0c1746243",
  "point_kind": "block",
  "target_block_id": "f687c8ff7394b57414d88b191700eb67b4a15b5598cb11fb1bd848f0c1746243",
  "claim_parent_block_id": null,
  "provisional": false,
  "written": false,
  "file_count": 4,
  "total_bytes": 30,
  "largest_file_bytes": 18
}"#;

/// `extract --ref remotes/heads/main ../out-recv --format json` in the receiver, prikk 0.54.1 —
/// the one measured report with `provisional: true` (RFC 053 F4).
const EXTRACT_PROVISIONAL_0_54: &str = r#"{
  "schema_version": "extract-report-v1",
  "extract_repository": "/tmp/scratch/s/.prikk",
  "point": "remotes/heads/main",
  "point_kind": "ref",
  "target_block_id": "3dfadd19129262f68dcd261c62b9c7d8c94865e9aba51ced36eba0519b99da5e",
  "claim_parent_block_id": null,
  "provisional": true,
  "written": true,
  "file_count": 3,
  "total_bytes": 25,
  "largest_file_bytes": 18
}"#;

/// `extract` into an existing directory, prikk 0.54.1: a `refusal-v1` document on **stdout**.
const REFUSAL_EXISTS_0_54: &str = r#"{"schema_version": "refusal-v1", "command": "extract", "refusal": "destination-exists", "reason": null, "message": "precondition not met: refusing to extract into an existing path: ../out1 (nothing was written)"}"#;

/// `extract` into a path inside the repository, **prikk 0.55.0** — the refusal 0.54 did not make
/// (RFC 053 F2, RFC 055 F2).
const REFUSAL_INSIDE_0_55: &str = r#"{"schema_version": "refusal-v1", "command": "extract", "refusal": "destination-inside-repository", "reason": null, "message": "precondition not met: refusing to extract into inside-out, inside this repository's own root /tmp/scratch/r -- choose a destination outside the repository (nothing was written)"}"#;

#[test]
fn path_content_reads_the_four_fields_stikk_uses() {
    let meta = path_content(PATH_CONTENT_0_54).expect("prikk 0.54.1's own report reads");
    assert_eq!(meta.kind, "file");
    assert_eq!(meta.encoding, "text");
    // `0o100644` — not executable, which is what the card's notice turns on.
    assert_eq!(meta.mode, 33188);
    assert_eq!(meta.mode & 0o111, 0);
    assert_eq!(meta.size, 4);
}

#[test]
fn an_executable_mode_survives_as_prikk_reported_it() {
    // `run.sh` at the same block: `0o100755`. The bit is the whole reason `mode` is read.
    let text = PATH_CONTENT_0_54.replace("\"mode\": 33188", "\"mode\": 33261");
    let meta = path_content(&text).expect("an executable file reads");
    assert_eq!(meta.mode, 33261);
    assert_ne!(meta.mode & 0o111, 0);
}

#[test]
fn a_path_content_missing_a_field_is_a_shape_error() {
    for (label, text) in [
        (
            "kind",
            PATH_CONTENT_0_54.replace("\"kind\": \"file\", ", ""),
        ),
        ("mode", PATH_CONTENT_0_54.replace("\"mode\": 33188, ", "")),
        ("size", PATH_CONTENT_0_54.replace(", \"size\": 4", "")),
        (
            "schema",
            PATH_CONTENT_0_54.replace("path-content-v1", "path-content-v2"),
        ),
    ] {
        let err = path_content(&text).err().unwrap_or_else(|| {
            panic!("{label}: a report stikk cannot read must be refused, not defaulted")
        });
        assert_eq!(err.class(), "environment", "{label}");
    }
}

#[test]
fn an_extract_plan_reads_its_counts_and_says_it_wrote_nothing() {
    let report = extract_report(EXTRACT_PLAN_0_54).expect("prikk 0.54.1's own plan reads");
    assert!(!report.written, "`--plan-only` writes nothing");
    assert!(!report.provisional);
    assert_eq!(report.file_count, 4);
    assert_eq!(report.total_bytes, 30);
    assert_eq!(report.largest_file_bytes, 18);
    assert_eq!(
        report.target_block_id,
        "f687c8ff7394b57414d88b191700eb67b4a15b5598cb11fb1bd848f0c1746243"
    );
}

#[test]
fn a_received_branchs_report_carries_provisional() {
    let report = extract_report(EXTRACT_PROVISIONAL_0_54).expect("the receiver's report reads");
    assert!(report.provisional, "RFC 053 F4: the notice turns on this");
    assert!(report.written);
    // **The point was a ref name and the report answers a block id**, which is why the field is
    // read as an object id rather than carried as prikk's `point`.
    assert_eq!(
        report.target_block_id,
        "3dfadd19129262f68dcd261c62b9c7d8c94865e9aba51ced36eba0519b99da5e"
    );
}

#[test]
fn a_truncated_extract_report_is_a_shape_error() {
    for (label, text) in [
        ("cut off", EXTRACT_PLAN_0_54[..120].to_string()),
        (
            "no provisional",
            EXTRACT_PLAN_0_54.replace("  \"provisional\": false,\n", ""),
        ),
        (
            "no file_count",
            EXTRACT_PLAN_0_54.replace("  \"file_count\": 4,\n", ""),
        ),
        (
            "another schema",
            EXTRACT_PLAN_0_54.replace("extract-report-v1", "extract-report-v2"),
        ),
    ] {
        let err = extract_report(&text)
            .err()
            .unwrap_or_else(|| panic!("{label} must be refused"));
        assert_eq!(err.class(), "environment", "{label}");
    }
}

/// **A `refusal-v1` is recognized by its `schema_version` and nothing else** (RFC 053 §7 trap 4),
/// and its `message` travels verbatim.
#[test]
fn a_refusal_document_is_recognized_by_its_schema_and_carries_prikks_message() {
    for (label, text, wanted) in [
        (
            "destination-exists, 0.54.1",
            REFUSAL_EXISTS_0_54,
            "precondition not met: refusing to extract into an existing path: ../out1 (nothing \
             was written)",
        ),
        (
            "destination-inside-repository, 0.55.0",
            REFUSAL_INSIDE_0_55,
            "precondition not met: refusing to extract into inside-out, inside this repository's \
             own root /tmp/scratch/r -- choose a destination outside the repository (nothing was \
             written)",
        ),
    ] {
        let message = refusal_message(text)
            .unwrap_or_else(|e| panic!("{label}: {e}"))
            .unwrap_or_else(|| panic!("{label}: a refusal-v1 must be recognized"));
        assert_eq!(message, wanted, "{label}: prikk's words, unrewritten");
    }
    // **Never parsed as a report**, which is the other half of the rule.
    assert!(extract_report(REFUSAL_EXISTS_0_54).is_err());
}

#[test]
fn anything_that_is_not_a_refusal_document_is_not_mistaken_for_one() {
    for (label, text) in [
        ("a real report", EXTRACT_PLAN_0_54),
        (
            "stderr prose",
            "error: precondition not met: refusing to extract into an existing path",
        ),
        ("empty", ""),
        (
            "another schema",
            r#"{"schema_version": "extract-report-v1"}"#,
        ),
    ] {
        assert_eq!(
            refusal_message(text).unwrap_or_else(|e| panic!("{label}: {e}")),
            None,
            "{label} is not a refusal document"
        );
    }
}

/// A `refusal-v1` with no `message` is a **shape error**, not a `None` — answering `None` would
/// send the caller on to parse the same text as a report, and prikk's refusal would be lost.
#[test]
fn a_refusal_document_without_a_message_is_a_shape_error() {
    let text = r#"{"schema_version": "refusal-v1", "command": "extract", "refusal": "io-failure"}"#;
    let err = refusal_message(text).expect_err("a refusal with no message must be refused");
    assert_eq!(err.class(), "environment");
}

// ---------------------------------------------------------------- RFC 054: the trust list
//
// **Captured from a real prikk 0.54.1**, 2026-10-29, by
// `.git-exclude/reports/054-trust-read/measure054.sh` — a bare repository, one after `setup`,
// and one with a second key adopted. Captured, never written.

/// A repository made with `init` alone: adopted nothing.
const TRUST_EMPTY_0_54: &str = r#"{
  "schema_version": "trust-list-v1",
  "keys": []
}"#;

/// After `setup`, and then a collaborator's key adopted — **in prikk's order**, which is
/// adoption order.
const TRUST_TWO_0_54: &str = r#"{
  "schema_version": "trust-list-v1",
  "keys": [
    {"key_id": "ed25519-31f369d3abb7f64c", "public_key": "31f369d3abb7f64cd2cf70be31158181e361f25444d8de122cdff59389e7e946"},
    {"key_id": "ed25519-9c0a44b1d2e3f501", "public_key": "9c0a44b1d2e3f5012b7c0a4e55d2117ab3340ef6627c118e2b4a9d0cf3e21847"}
  ]
}"#;

#[test]
fn an_empty_trust_list_is_a_list_and_not_an_error() {
    let keys = trust_list(TRUST_EMPTY_0_54).expect("a bare repository's own report reads");
    assert!(
        keys.is_empty(),
        "a repository that adopted nothing has adopted nothing — that is an answer"
    );
}

#[test]
fn the_trust_list_keeps_prikks_order_and_both_fields() {
    let keys = trust_list(TRUST_TWO_0_54).expect("prikk 0.54.1's own report reads");
    assert_eq!(keys.len(), 2);
    assert_eq!(keys[0].key_id, "ed25519-31f369d3abb7f64c");
    assert_eq!(
        keys[0].public_key,
        "31f369d3abb7f64cd2cf70be31158181e361f25444d8de122cdff59389e7e946"
    );
    // **Adoption order, kept** — the second is the collaborator's, adopted after `setup`'s.
    assert_eq!(keys[1].key_id, "ed25519-9c0a44b1d2e3f501");
}

#[test]
fn a_truncated_trust_list_is_a_shape_error() {
    for (label, text) in [
        ("cut off", TRUST_TWO_0_54[..70].to_string()),
        ("no keys array", r#"{"schema_version": "trust-list-v1"}"#.to_string()),
        (
            "an entry with no public key",
            TRUST_TWO_0_54.replace(
                r#", "public_key": "31f369d3abb7f64cd2cf70be31158181e361f25444d8de122cdff59389e7e946""#,
                "",
            ),
        ),
        (
            "another schema",
            TRUST_TWO_0_54.replace("trust-list-v1", "trust-list-v2"),
        ),
    ] {
        let err = trust_list(&text)
            .err()
            .unwrap_or_else(|| panic!("{label} must be refused"));
        assert_eq!(err.class(), "environment", "{label}");
    }
}

// ---------------------------------------------------------- RFC 077: a key prikk marks defective
//
// **Captured from prikk 0.62.0**, 2026-12-02, by
// `.git-exclude/reports/077-prikk-0-62-rebaseline/defect.sh`: a format-8 repository made at 0.60,
// where key A was adopted under key B's own derived id -- the binding 0.61 began refusing -- read
// back at 0.62. Captured, never written. The ids and the sentence are prikk's.

/// prikk 0.62.0's own answer for that repository: one sound key, one marked.
const TRUST_DEFECT_0_62: &str = r#"{
  "schema_version": "trust-list-v1",
  "keys": [
    {"key_id": "m1", "public_key": "9e45a6236bd70b9de3f346b92d3f90294f85033ebe774a165e15f550530c463f", "defect": null, "defect_message": null},
    {"key_id": "ed25519-d7835618377a6b6b", "public_key": "ba87c2bb58dcf5fd1e9357fcb574b0ac7c576909e76ea948914a6288b5d85fdb", "defect": "id-looks-derived-but-is-not-the-keys", "defect_message": "ed25519-d7835618377a6b6b has the shape of a fingerprint but is not this key's own id, which is ed25519-ba87c2bb58dcf5fd; what it signed verifies as before, and a reader may take the id for a fingerprint"}
  ],
  "trust_tip": "7cb9e438fa8a4841a93940f6951fe6f6a82248cb241206ec8694c5342be04bff",
  "chain": [],
  "for_a_statement": {"trust_tip": "7cb9e438fa8a4841a93940f6951fe6f6a82248cb241206ec8694c5342be04bff", "in_history": null}
}"#;

/// **prikk's defect, and prikk's sentence for it** (RFC 077 decision 2).
///
/// `null` is nothing to say, which is what prikk writes for every sound binding, and the fields
/// the chain brought with it (`trust_tip`, `chain`, `for_a_statement`) are skipped: they are the
/// features batch's, not this RFC's.
#[test]
fn a_defective_key_carries_prikks_id_and_prikks_sentence() {
    let keys = trust_list(TRUST_DEFECT_0_62).expect("prikk 0.62.0's own report reads");
    assert_eq!(
        keys.len(),
        2,
        "both keys are listed: prikk still trusts both"
    );
    assert_eq!(keys[0].defect, None, "`null` is nothing to say");
    assert_eq!(keys[0].defect_message, None);
    assert_eq!(
        keys[1].defect.as_deref(),
        Some("id-looks-derived-but-is-not-the-keys")
    );
    assert!(
        keys[1]
            .defect_message
            .as_deref()
            .expect("prikk's sentence")
            .starts_with("ed25519-d7835618377a6b6b has the shape of a fingerprint"),
        "prikk's words, verbatim: {:?}",
        keys[1].defect_message
    );
}

/// **Below 0.61 the two fields do not exist, and absent is nothing to say** -- so the reader needs
/// no version band, as the verify report's own 0.60 arrays do not.
///
/// The fixture is prikk 0.60.0's answer for the same repository, from the same record.
#[test]
fn a_trust_list_without_the_defect_fields_reads_as_nothing_to_say() {
    let keys = trust_list(TRUST_TWO_0_54).expect("a 0.54--0.60 report reads");
    assert!(
        keys.iter()
            .all(|key| key.defect.is_none() && key.defect_message.is_none()),
        "a prikk that says nothing about a defect has said nothing: {keys:?}"
    );
}

/// **The run that fails a guess, the other way round** (RFC 077 decision 2, and the departure the
/// review request names): prikk's JSON page calls `defect` an **open** set, so a value stikk has
/// never seen is **carried**, not refused -- *"a reader that meets one it does not know carries it
/// as a string"*. A reader that matched the two values prikk has today would make a prikk 0.63
/// upgrade an environment error, over a key prikk had worded perfectly well.
#[test]
fn a_defect_stikk_has_never_seen_is_still_prikks_sentence() {
    let text = TRUST_DEFECT_0_62.replace(
        "id-looks-derived-but-is-not-the-keys",
        "something-prikk-adds-in-0-63",
    );
    let keys = trust_list(&text).expect("an open set's new value is not an error");
    assert_eq!(
        keys[1].defect.as_deref(),
        Some("something-prikk-adds-in-0-63"),
        "carried as a string, for the record"
    );
    assert!(
        keys[1].defect_message.is_some(),
        "and prikk's sentence is what the reader is shown"
    );
}

/// **One without the other is an environment error**: the row stikk draws is the sentence, and an
/// id with no words would leave a reader a defect nobody worded.
#[test]
fn a_defect_without_a_sentence_is_refused_and_so_is_a_sentence_without_a_defect() {
    for (label, text) in [
        (
            "a defect with no sentence",
            TRUST_DEFECT_0_62.replace(
                r#", "defect_message": "ed25519-d7835618377a6b6b has the shape of a fingerprint but is not this key's own id, which is ed25519-ba87c2bb58dcf5fd; what it signed verifies as before, and a reader may take the id for a fingerprint""#,
                "",
            ),
        ),
        (
            "a sentence with no defect",
            TRUST_DEFECT_0_62.replace(
                r#""defect": "id-looks-derived-but-is-not-the-keys", "#,
                "",
            ),
        ),
    ] {
        let err = trust_list(&text)
            .err()
            .unwrap_or_else(|| panic!("{label} must be refused"));
        assert_eq!(err.class(), "environment", "{label}");
        assert!(
            err.to_string().contains("ed25519-d7835618377a6b6b"),
            "{label}: the error names the key: {err}"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// RFC 057: `status --format json` as Orientation reads it (`status-report-v1`), prikk >= 0.43.
//
// **The five fixtures below are prikk 0.55.0's own**, pasted from
// `.git-exclude/reports/057-orientation-json/measure057-0.55.txt` with only the scratch path
// normalised to `/tmp/repo/.prikk`. The same five are byte-identical at 0.53.0 and 0.54.1 once
// ids and paths are normalised (RFC 057's own measurement, re-run at 0.55.0 for this handoff).
// ---------------------------------------------------------------------------------------------

const STATUS_057_A_INIT_ONLY: &str = r#"{
  "schema_version": "status-report-v1",
  "repository": "/tmp/repo/.prikk",
  "active_wal_records": 0,
  "trailing_partial_wal_bytes": 0,
  "heads_main_ref_state": null,
  "current_branch": "heads/main",
  "provisional_worktree": null,
  "interrupted_materialization": null,
  "queue": {
    "count": 0,
    "target_ref": null,
    "target_ref_status": null,
    "threshold_status": null,
    "warn_threshold": null,
    "hard_limit": null,
    "patches": []
  }
}"#;

const STATUS_057_B_ONE_SEALED_BLOCK: &str = r#"{
  "schema_version": "status-report-v1",
  "repository": "/tmp/repo/.prikk",
  "active_wal_records": 0,
  "trailing_partial_wal_bytes": 0,
  "heads_main_ref_state": "9bc68aeb91179d8fa435414ece2eb4e1069f5cacbcbc1dcf1d96c8552c3b9d83",
  "current_branch": "heads/main",
  "provisional_worktree": null,
  "interrupted_materialization": null,
  "queue": {
    "count": 0,
    "target_ref": null,
    "target_ref_status": null,
    "threshold_status": null,
    "warn_threshold": null,
    "hard_limit": null,
    "patches": []
  }
}"#;

const STATUS_057_C_ONE_QUEUED: &str = r#"{
  "schema_version": "status-report-v1",
  "repository": "/tmp/repo/.prikk",
  "active_wal_records": 1,
  "trailing_partial_wal_bytes": 0,
  "heads_main_ref_state": "9bc68aeb91179d8fa435414ece2eb4e1069f5cacbcbc1dcf1d96c8552c3b9d83",
  "current_branch": "heads/main",
  "provisional_worktree": null,
  "interrupted_materialization": null,
  "queue": {
    "count": 1,
    "target_ref": "heads/main",
    "target_ref_status": null,
    "threshold_status": "none",
    "warn_threshold": 800,
    "hard_limit": 1000,
    "patches": [
      {"patch_id": "88ede5d343df3dd83dd84ebb9effd9d23268916ef11e75815293660a80a780ed", "message": "two", "operations": [
        {"kind": "create-file", "paths": [{"path": "b.txt"}]}
      ]}
    ]
  }
}"#;

const STATUS_057_D_WARN: &str = r#"{
  "schema_version": "status-report-v1",
  "repository": "/tmp/repo/.prikk",
  "active_wal_records": 1,
  "trailing_partial_wal_bytes": 0,
  "heads_main_ref_state": "9bc68aeb91179d8fa435414ece2eb4e1069f5cacbcbc1dcf1d96c8552c3b9d83",
  "current_branch": "heads/main",
  "provisional_worktree": null,
  "interrupted_materialization": null,
  "queue": {
    "count": 1,
    "target_ref": "heads/main",
    "target_ref_status": null,
    "threshold_status": "warn",
    "warn_threshold": 1,
    "hard_limit": 1000,
    "patches": [
      {"patch_id": "88ede5d343df3dd83dd84ebb9effd9d23268916ef11e75815293660a80a780ed", "message": "two", "operations": [
        {"kind": "create-file", "paths": [{"path": "b.txt"}]}
      ]}
    ]
  }
}"#;

const STATUS_057_E_HARD_LIMIT: &str = r#"{
  "schema_version": "status-report-v1",
  "repository": "/tmp/repo/.prikk",
  "active_wal_records": 1,
  "trailing_partial_wal_bytes": 0,
  "heads_main_ref_state": "9bc68aeb91179d8fa435414ece2eb4e1069f5cacbcbc1dcf1d96c8552c3b9d83",
  "current_branch": "heads/main",
  "provisional_worktree": null,
  "interrupted_materialization": null,
  "queue": {
    "count": 1,
    "target_ref": "heads/main",
    "target_ref_status": null,
    "threshold_status": "hard-limit",
    "warn_threshold": 1,
    "hard_limit": 1,
    "patches": [
      {"patch_id": "88ede5d343df3dd83dd84ebb9effd9d23268916ef11e75815293660a80a780ed", "message": "two", "operations": [
        {"kind": "create-file", "paths": [{"path": "b.txt"}]}
      ]}
    ]
  }
}"#;

/// **The two states no script can reach**, built in `print_status_json`'s exact shape
/// (`prikk-cli/src/output/status.rs`, read for RFC 057's F1 table). The writer:
///
/// ```text
/// None => json.push_str("  \"current_branch\": null,\n"),
/// ```
///
/// and, for the marker:
///
/// ```text
/// json.push_str(&format!(
///     "  \"interrupted_materialization\": {{\"routes\": [{}, {}]}},\n",
///     escape_json_string(&format!("prikk checkout --patch-materialize --ref {branch}")),
///     escape_json_string(&format!("prikk branch switch {branch}"))
/// ));
/// ```
const STATUS_057_UNRESOLVED_BRANCH: &str = r#"{
  "schema_version": "status-report-v1",
  "repository": "/tmp/repo/.prikk",
  "active_wal_records": 0,
  "trailing_partial_wal_bytes": 0,
  "heads_main_ref_state": "9bc68aeb91179d8fa435414ece2eb4e1069f5cacbcbc1dcf1d96c8552c3b9d83",
  "current_branch": null,
  "provisional_worktree": null,
  "interrupted_materialization": null,
  "queue": {
    "count": 0,
    "target_ref": null,
    "target_ref_status": null,
    "threshold_status": null,
    "warn_threshold": null,
    "hard_limit": null,
    "patches": []
  }
}"#;

/// As above, with the marker set. The branch inside the routes is the current one, which is how
/// prikk writes them.
const STATUS_057_INTERRUPTED: &str = r#"{
  "schema_version": "status-report-v1",
  "repository": "/tmp/repo/.prikk",
  "active_wal_records": 0,
  "trailing_partial_wal_bytes": 0,
  "heads_main_ref_state": "9bc68aeb91179d8fa435414ece2eb4e1069f5cacbcbc1dcf1d96c8552c3b9d83",
  "current_branch": "heads/main",
  "provisional_worktree": null,
  "interrupted_materialization": {"routes": ["prikk checkout --patch-materialize --ref heads/main", "prikk branch switch heads/main"]},
  "queue": {
    "count": 0,
    "target_ref": null,
    "target_ref_status": null,
    "threshold_status": null,
    "warn_threshold": null,
    "hard_limit": null,
    "patches": []
  }
}"#;

fn branch(name: &str) -> stikk_model::CurrentBranch {
    stikk_model::CurrentBranch::Branch(stikk_model::RefName::parse(name).expect("a ref name"))
}

/// **Every measured state, read into the `Orientation` the prose path builds** (RFC 057 F1).
#[test]
fn rfc057_each_measured_state_reads_into_the_same_orientation() {
    let a = orientation(STATUS_057_A_INIT_ONLY).expect("A parses");
    assert_eq!(a.queued_patches, 0);
    assert_eq!(a.queued_target, None);
    assert_eq!(a.main_ref_state, None, "`<not published>` is `null` here");
    assert_eq!(a.trailing_partial_wal_bytes, 0);
    assert_eq!(a.active_patch_warning, None, "an empty queue warns nothing");
    assert_eq!(a.current_branch, branch("heads/main"));
    assert_eq!(a.interrupted_materialization, None);

    let b = orientation(STATUS_057_B_ONE_SEALED_BLOCK).expect("B parses");
    assert_eq!(
        b.main_ref_state.as_deref(),
        Some("9bc68aeb91179d8fa435414ece2eb4e1069f5cacbcbc1dcf1d96c8552c3b9d83"),
        "a published heads/main is its RefState id"
    );
    assert_eq!(b.queued_patches, 0);

    let c = orientation(STATUS_057_C_ONE_QUEUED).expect("C parses");
    assert_eq!(c.queued_patches, 1);
    assert_eq!(c.queued_target.as_deref(), Some("heads/main"));
    assert_eq!(
        c.active_patch_warning, None,
        "`threshold_status: \"none\"` is not a warning, though the two numbers are present"
    );

    // **The two numbers are prikk's**, and which one is carried depends on which threshold the
    // queue is at: the warn threshold here, the hard limit below.
    let d = orientation(STATUS_057_D_WARN).expect("D parses");
    assert_eq!(
        d.active_patch_warning,
        Some(crate::ActivePatchWarning::Threshold {
            blocking: false,
            count: 1,
            threshold: 1,
        })
    );

    let e = orientation(STATUS_057_E_HARD_LIMIT).expect("E parses");
    assert_eq!(
        e.active_patch_warning,
        Some(crate::ActivePatchWarning::Threshold {
            blocking: true,
            count: 1,
            threshold: 1,
        })
    );
}

/// **`current_branch: null` is `Unresolved`, carrying stikk's own sentence** (RFC 057
/// decision 3). The prose path carries prikk's sentinel; the JSON has none to carry.
#[test]
fn rfc057_a_null_current_branch_is_unresolved_in_stikks_words() {
    let read = orientation(STATUS_057_UNRESOLVED_BRANCH).expect("parses");
    let stikk_model::CurrentBranch::Unresolved(said) = read.current_branch else {
        panic!("expected Unresolved, got {:?}", read.current_branch);
    };
    assert_eq!(said, "unresolved — `prikk doctor` can say why");
    assert!(
        !said.contains('<'),
        "prikk's sentinel is not in the JSON, so stikk does not invent one: {said:?}"
    );
}

/// **The routes, verbatim and in prikk's order** (RFC 057 decision 2). stikk adds the lead-in
/// where it draws them, and nothing to the commands themselves.
#[test]
fn rfc057_an_interrupted_materialization_carries_both_routes_verbatim() {
    let read = orientation(STATUS_057_INTERRUPTED).expect("parses");
    assert_eq!(
        read.interrupted_materialization,
        Some(vec![
            "prikk checkout --patch-materialize --ref heads/main".to_string(),
            "prikk branch switch heads/main".to_string(),
        ])
    );
    // And the rest of the report reads as it does without the marker.
    assert_eq!(read.current_branch, branch("heads/main"));
    assert_eq!(read.queued_patches, 0);
}

/// **Both vocabularies are closed, and a missing key is an error** (RFC 057 decision 1,
/// `UD-02`). prikk writes every key of this report, with `null` where the prose omits a line,
/// so a key that is not there means stikk is reading a report it does not know.
#[test]
fn rfc057_an_unknown_word_or_a_missing_key_is_refused() {
    let cases: [(&str, String, &str); 6] = [
        (
            "an unknown threshold_status",
            STATUS_057_D_WARN.replace(
                "\"threshold_status\": \"warn\"",
                "\"threshold_status\": \"urgent\"",
            ),
            "threshold_status",
        ),
        (
            "an unknown target_ref_status",
            STATUS_057_C_ONE_QUEUED
                .replace("\"target_ref\": \"heads/main\"", "\"target_ref\": null")
                .replace(
                    "\"target_ref_status\": null",
                    "\"target_ref_status\": \"borrowed\"",
                ),
            "target_ref_status",
        ),
        (
            "no current_branch key at all",
            STATUS_057_A_INIT_ONLY.replace("  \"current_branch\": \"heads/main\",\n", ""),
            "current_branch",
        ),
        (
            "no interrupted_materialization key at all",
            STATUS_057_A_INIT_ONLY.replace("  \"interrupted_materialization\": null,\n", ""),
            "interrupted_materialization",
        ),
        (
            "no trailing_partial_wal_bytes key at all",
            STATUS_057_A_INIT_ONLY.replace("  \"trailing_partial_wal_bytes\": 0,\n", ""),
            "trailing_partial_wal_bytes",
        ),
        (
            "no queue at all",
            STATUS_057_A_INIT_ONLY.replace("\"queue\": {", "\"not_the_queue\": {"),
            "queue",
        ),
    ];
    for (what, text, names) in cases {
        let err = orientation(&text).expect_err(what);
        assert_eq!(err.class(), "environment", "{what}: {err}");
        assert!(err.to_string().contains(names), "{what}: {err}");
    }
}

/// **An interrupted materialization with no route is a shape error**: it would say a checkout
/// stopped part-way and name no way out, which is worse than either answer.
#[test]
fn rfc057_an_interrupted_materialization_with_no_routes_is_refused() {
    for (what, text) in [
        (
            "an empty list",
            STATUS_057_INTERRUPTED.replace(
                "{\"routes\": [\"prikk checkout --patch-materialize --ref heads/main\", \"prikk branch switch heads/main\"]}",
                "{\"routes\": []}",
            ),
        ),
        (
            "a route that is not a string",
            STATUS_057_INTERRUPTED.replace(
                "\"prikk branch switch heads/main\"",
                "17",
            ),
        ),
    ] {
        let err = orientation(&text).expect_err(what);
        assert_eq!(err.class(), "environment", "{what}: {err}");
        assert!(err.to_string().contains("routes"), "{what}: {err}");
    }
}

/// **A `current_branch` that is not a ref name is refused**, the same rule the prose path keeps.
#[test]
fn rfc057_a_current_branch_that_is_not_a_ref_name_is_refused() {
    let text = STATUS_057_A_INIT_ONLY.replace(
        "\"current_branch\": \"heads/main\"",
        "\"current_branch\": \"\"",
    );
    let err = orientation(&text).expect_err("an empty name is not a ref");
    assert_eq!(err.class(), "environment");
    assert!(err.to_string().contains("current_branch"), "{err}");
}

/// **A report of another schema is refused before any field is read** — the RFC 012 F-e failure
/// shape, applied here as everywhere.
#[test]
fn rfc057_a_report_of_another_schema_is_refused() {
    let text = STATUS_057_A_INIT_ONLY.replace("status-report-v1", "status-report-v2");
    let err = orientation(&text).expect_err("v2 is not v1");
    assert_eq!(err.class(), "environment");
    assert!(err.to_string().contains("status-report-v1"), "{err}");
}

// ------------------------------------------------- RFC 063: an interrupted seal, from prikk 0.58

/// prikk 0.58.0's own report for the state, from `measure063-0.58.txt` §A1: a seal published its
/// block and was stopped before it emptied the queue, reproduced on disk by restoring
/// `.prikk/active/default/` after a seal. At 0.55 the same state made this command **exit 1** with
/// an integrity error, so there was no report to read at all (RFC 063 F8).
const STATUS_ALREADY_SEALED_0_58: &str = r#"{
  "schema_version": "status-report-v1",
  "repository": "/tmp/repo/.prikk",
  "active_wal_records": 1,
  "trailing_partial_wal_bytes": 0,
  "heads_main_ref_state": "20444fe9438c81bffa57c9b1ddf7b59f6a1bb57ea18f2d0833d019f7e0a9fb29",
  "current_branch": "heads/main",
  "provisional_worktree": null,
  "interrupted_materialization": null,
  "queue": {
    "count": 1,
    "target_ref": "heads/main",
    "target_ref_status": null,
    "threshold_status": "none",
    "warn_threshold": 800,
    "hard_limit": 1000,
    "already_sealed": {"block_id": "493e58168d7759ee72dd98f21f428a6b3f82023e519830a1ad9fa76f684c1a1a", "route": "prikk seal --allow-no-audit"},
    "patches": [
      {"patch_id": "71c62d0a05e58564356ee39573c0baba7abac83f87553c0b7f00c417089d2478", "message": "one", "operations": [
        {"kind": "create-file", "paths": [{"path": "one.txt"}]}
      ]}
    ]
  }
}
"#;

/// **The block id, and nothing else from the object** (RFC 063 decision 9): `route` is prikk's own
/// next step, and it names `prikk seal --allow-no-audit`, which is what stikk's Seal runs.
#[test]
fn an_interrupted_seal_is_read_as_its_block_at_0_58() {
    let q = queue_at(STATUS_ALREADY_SEALED_0_58, 58);
    assert_eq!(
        q.already_sealed_in.as_deref(),
        Some("493e58168d7759ee72dd98f21f428a6b3f82023e519830a1ad9fa76f684c1a1a")
    );
    assert_eq!(q.count, 1, "the queue is still listed as prikk listed it");
}

/// **`null` is a value, not an absence** — prikk writes the key for every queue at 0.58, and this
/// is the ordinary case (§A4's own report, after the seal finished).
#[test]
fn a_null_already_sealed_is_no_block_at_0_58() {
    let text = STATUS_ALREADY_SEALED_0_58.replace(
        r#""already_sealed": {"block_id": "493e58168d7759ee72dd98f21f428a6b3f82023e519830a1ad9fa76f684c1a1a", "route": "prikk seal --allow-no-audit"},"#,
        r#""already_sealed": null,"#,
    );
    assert_eq!(queue_at(&text, 58).already_sealed_in, None);
}

/// **A missing field is a shape error at 0.58**, naming it: prikk reports it for every queue, so an
/// absence is a report stikk has not measured rather than "no block" (`UD-02`).
#[test]
fn a_missing_already_sealed_is_refused_at_0_58() {
    let text = STATUS_ALREADY_SEALED_0_58.replace(
        r#""already_sealed": {"block_id": "493e58168d7759ee72dd98f21f428a6b3f82023e519830a1ad9fa76f684c1a1a", "route": "prikk seal --allow-no-audit"},"#,
        "",
    );
    let err = queue_rule_error(&text, 58);
    assert!(err.contains("already_sealed"), "{err}");
    assert!(err.contains("0.58"), "the band is named: {err}");
}

/// **A wrong type, and a `block_id` that is not an object id**, each refused where it is found.
#[test]
fn an_already_sealed_of_the_wrong_shape_is_refused_at_0_58() {
    let not_an_object =
        STATUS_ALREADY_SEALED_0_58.replace(r#"{"block_id": "493e58168d7759ee72dd98f21f428a6b3f82023e519830a1ad9fa76f684c1a1a", "route": "prikk seal --allow-no-audit"}"#, r#""493e5816""#);
    let err = queue_rule_error(&not_an_object, 58);
    assert!(err.contains("already_sealed"), "{err}");

    let bad_id = STATUS_ALREADY_SEALED_0_58.replace(
        "493e58168d7759ee72dd98f21f428a6b3f82023e519830a1ad9fa76f684c1a1a\", \"route",
        "not-an-id\", \"route",
    );
    let err = queue(&bad_id, 58).expect_err("a block id must be one");
    assert!(err.to_string().contains("block_id"), "{err}");
}

/// **At 0.57 the field is not looked for, and its absence is accepted** — the state it describes
/// made `status --format json` exit 1 there, so there is no report to read it from (F8).
#[test]
fn below_the_band_already_sealed_is_not_read() {
    assert_eq!(
        queue_at(STATUS_QUEUE_TWO_PATCH_0_42, 57).already_sealed_in,
        None
    );
    // Even when a prikk below the band does report one, stikk at that version does not read it:
    // the band is the one place this is decided.
    assert_eq!(
        queue_at(STATUS_ALREADY_SEALED_0_58, 57).already_sealed_in,
        None
    );
}

use crate::KeyIdConflict;

// ---------------------------------------------------------------------------------------------
// RFC 063 Handoff B: what prikk now checks for you (F6, F7).
//
// Every document below is **prikk 0.58's own**, copied from
// `.git-exclude/reports/063-prikk-0-58-rebaseline/measure063-0.58.txt` §D and §E, with only the
// ids shortened. Nothing here is transcribed from prikk's sources or from the RFC's prose.
// ---------------------------------------------------------------------------------------------

/// §D1: the receiver adopted its own key under the sender's id — the pre-0.45 default-id clash.
/// `outcome: invalid`, and the refusal prikk would give the import.
const PREVIEW_CLASH_0_58: &str = r#"{
  "schema_version": "bundle-preview-v1",
  "bundle_ref": "heads/main",
  "local_ref": "heads/main",
  "connectivity": "does-not-connect",
  "class": "does-not-connect",
  "ref_state_chain": "unrelated",
  "import_class": "no-local-history",
  "import_ref_state_chain": null,
  "import_refusals": [
    {"id": "forged-publication-signature", "message": "precondition not met: ref-state <id> carries a MAINTAINER signature by adopted key shared that does not verify: invalid signature: signature verification failed: signature error -- a forgery, or another maintainer using the same key id; if it is the latter, that maintainer should sign under a distinct id next time -- a key made by `prikk key generate --out <path>` has one (point PRIKK_MAINTAINER_SEED_FILE at it), or set PRIKK_MAINTAINER_KEY_ID -- and you adopt it under that id with `prikk trust maintainer add --key-id <that id> --public-key <its public key>`; refusing before admitting it", "object_type": "ref-state", "object_id": "<id>"}
  ],
  "import_adoption": null,
  "conflict": null,
  "conflict_detail": null,
  "sealed_by": ["shared"],
  "sealed_by_note": "recorded signer identity, continuity only -- not a trust decision",
  "sealed_by_signatures": [
    {"key_id": "shared", "outcome": "invalid"}
  ],
  "effects": [],
  "rename_note": "a moved path is not yet distinguishable from a delete plus a create in this preview -- until rename authoring lands, do not infer that any delete+create pair shown here was a move",
  "manifest": {"repository_format": 8, "tool_version": "0.58.0"}
}
"#;

/// §D1's preview **with one effect**, so a numeric field `bundle_preview` actually reads exists
/// to put a refused number in (RFC 064's column (b)). prikk's own report, with `effects` filled
/// from `measure050`'s shape.
const PREVIEW_WITH_AN_EFFECT_0_58: &str = r#"{
  "schema_version": "bundle-preview-v1",
  "bundle_ref": "heads/main",
  "local_ref": "heads/main",
  "connectivity": "does-not-connect",
  "class": "does-not-connect",
  "ref_state_chain": "unrelated",
  "import_class": "no-local-history",
  "import_ref_state_chain": null,
  "import_refusals": [
    {
      "id": "forged-publication-signature",
      "message": "precondition not met: ref-state <id> carries a MAINTAINER signature by adopted key shared that does not verify: invalid signature: signature verification failed: signature error -- a forgery, or another maintainer using the same key id; if it is the latter, that maintainer should sign under a distinct id next time -- a key made by `prikk key generate --out <path>` has one (point PRIKK_MAINTAINER_SEED_FILE at it), or set PRIKK_MAINTAINER_KEY_ID -- and you adopt it under that id with `prikk trust maintainer add --key-id <that id> --public-key <its public key>`; refusing before admitting it",
      "object_type": "ref-state",
      "object_id": "<id>"
    }
  ],
  "import_adoption": null,
  "conflict": null,
  "conflict_detail": null,
  "sealed_by": [
    "shared"
  ],
  "sealed_by_note": "recorded signer identity, continuity only -- not a trust decision",
  "sealed_by_signatures": [
    {
      "key_id": "shared",
      "outcome": "invalid"
    }
  ],
  "effects": [
    {
      "path": "a.txt",
      "kind": "edited",
      "current_bytes": 2,
      "after_bytes": 3
    }
  ],
  "rename_note": "a moved path is not yet distinguishable from a delete plus a create in this preview -- until rename authoring lands, do not infer that any delete+create pair shown here was a move",
  "manifest": {
    "repository_format": 8,
    "tool_version": "0.58.0"
  }
}"#;

/// §D2: distinct ids, the sender's key not adopted. `unverifiable`, and **no refusal**: this is
/// the ordinary first exchange, and the import lands.
const PREVIEW_NOT_ADOPTED_0_58: &str = r#"{
  "schema_version": "bundle-preview-v1",
  "bundle_ref": "heads/main",
  "local_ref": "heads/main",
  "connectivity": "does-not-connect",
  "class": "does-not-connect",
  "ref_state_chain": "unrelated",
  "import_class": "no-local-history",
  "import_ref_state_chain": null,
  "import_refusals": [],
  "import_adoption": null,
  "conflict": null,
  "conflict_detail": null,
  "sealed_by": ["shared"],
  "sealed_by_note": "recorded signer identity, continuity only -- not a trust decision",
  "sealed_by_signatures": [
    {"key_id": "shared", "outcome": "unverifiable"}
  ],
  "effects": [],
  "rename_note": "a moved path is not yet distinguishable from a delete plus a create in this preview -- until rename authoring lands, do not infer that any delete+create pair shown here was a move",
  "manifest": {"repository_format": 8, "tool_version": "0.58.0"}
}
"#;

/// §D3: the sender's key adopted under the sender's id. `sound`, and no refusal.
const PREVIEW_ADOPTED_0_58: &str = r#"{
  "schema_version": "bundle-preview-v1",
  "bundle_ref": "heads/main",
  "local_ref": "heads/main",
  "connectivity": "does-not-connect",
  "class": "does-not-connect",
  "ref_state_chain": "unrelated",
  "import_class": "no-local-history",
  "import_ref_state_chain": null,
  "import_refusals": [],
  "import_adoption": null,
  "conflict": null,
  "conflict_detail": null,
  "sealed_by": ["shared"],
  "sealed_by_note": "recorded signer identity, continuity only -- not a trust decision",
  "sealed_by_signatures": [
    {"key_id": "shared", "outcome": "sound"}
  ],
  "effects": [],
  "rename_note": "a moved path is not yet distinguishable from a delete plus a create in this preview -- until rename authoring lands, do not infer that any delete+create pair shown here was a move",
  "manifest": {"repository_format": 8, "tool_version": "0.58.0"}
}
"#;

#[test]
fn the_three_seal_outcomes_are_read_at_0_58() {
    for (text, want_key, want_outcome) in [
        (PREVIEW_CLASH_0_58, "shared", SealVerdict::Invalid),
        (
            PREVIEW_NOT_ADOPTED_0_58,
            "shared",
            SealVerdict::Unverifiable,
        ),
        (PREVIEW_ADOPTED_0_58, "shared", SealVerdict::Sound),
    ] {
        let read = super::bundle_preview(text, 58).expect("prikk 0.58's own preview reads");
        assert_eq!(
            read.seal_outcomes,
            Some(vec![SealOutcome {
                key_id: want_key.to_string(),
                outcome: want_outcome,
            }]),
            "{want_outcome:?}"
        );
        // The ids are still read as ids, beside the outcomes, because they answer different
        // questions and a card shows both.
        assert_eq!(read.sealed_by, vec![want_key.to_string()]);
    }
}

/// **The refusal is read by its id, and its message is prikk's own** (§D1). Only the clash has
/// one; the other two carry an empty list, which is prikk saying *nothing refused on this pass*.
#[test]
fn import_refusals_are_read_at_0_58_and_an_empty_list_is_an_answer() {
    let clash = super::bundle_preview(PREVIEW_CLASH_0_58, 58).expect("reads");
    let refusals = clash.import_refusals.expect("read at the band");
    assert_eq!(refusals.len(), 1);
    assert_eq!(refusals[0].id, "forged-publication-signature");
    // prikk's own sentence, verbatim and parsed by nothing.
    assert!(
        refusals[0]
            .message
            .contains("another maintainer using the same key id"),
        "{}",
        refusals[0].message
    );
    for text in [PREVIEW_NOT_ADOPTED_0_58, PREVIEW_ADOPTED_0_58] {
        let read = super::bundle_preview(text, 58).expect("reads");
        assert_eq!(
            read.import_refusals,
            Some(Vec::new()),
            "an empty list is prikk's answer, not a missing field"
        );
    }
}

/// **Each band at its edge** (F6): the outcomes from 0.56, the refusals from 0.58 — and below
/// each, the field is not looked for even when prikk sends it.
#[test]
fn the_two_bundle_bands_read_at_their_edges_and_not_below() {
    // 0.55: neither field is read, so a 0.58 document is read as a 0.55 one.
    let at_55 = super::bundle_preview(PREVIEW_CLASH_0_58, 55).expect("reads below both bands");
    assert_eq!(at_55.seal_outcomes, None, "0.55 checks no seal");
    assert_eq!(at_55.import_refusals, None, "0.55 lists no refusal");

    // 0.56 and 0.57: the outcomes are read, the refusals are not — at 0.57 the list is partial,
    // which is the whole reason for the second band.
    for minor in [56, 57] {
        let read = super::bundle_preview(PREVIEW_CLASH_0_58, minor).expect("reads");
        assert!(read.seal_outcomes.is_some(), "0.{minor} checks each seal");
        assert_eq!(
            read.import_refusals, None,
            "0.{minor}: a partial list is not read"
        );
    }

    // 0.58: both.
    let at_58 = super::bundle_preview(PREVIEW_CLASH_0_58, 58).expect("reads");
    assert!(at_58.seal_outcomes.is_some());
    assert!(at_58.import_refusals.is_some());
}

/// **A missing field at the band is a shape error, naming the band** — not "nothing was checked".
/// prikk writes both for every preview from their versions, so an absence is a prikk stikk has
/// not measured.
#[test]
fn a_missing_bundle_field_is_refused_at_its_band() {
    let without_outcomes =
        PREVIEW_CLASH_0_58.replace("\"sealed_by_signatures\"", "\"was_sealed_by_signatures\"");
    let err = super::bundle_preview(&without_outcomes, 56).expect_err("the band requires it");
    assert!(
        err.to_string().contains("sealed_by_signatures") && err.to_string().contains("from 0.56"),
        "{err}"
    );
    // ...and it is not required below the band.
    super::bundle_preview(&without_outcomes, 55).expect("0.55 does not look for it");

    let without_refusals =
        PREVIEW_CLASH_0_58.replace("\"import_refusals\"", "\"was_import_refusals\"");
    let err = super::bundle_preview(&without_refusals, 58).expect_err("the band requires it");
    assert!(
        err.to_string().contains("import_refusals") && err.to_string().contains("from 0.58"),
        "{err}"
    );
    super::bundle_preview(&without_refusals, 57).expect("0.57 does not look for it");
}

/// **A wrong shape in either list is refused, and an unknown outcome word is not a fourth case.**
/// A verdict stikk invented would decide whether a reader is warned that a seal may be forged.
#[test]
fn a_wrong_shape_in_either_bundle_list_is_refused() {
    for (needle, replacement, want) in [
        (
            "\"outcome\": \"invalid\"",
            "\"outcome\": \"probably-fine\"",
            "probably-fine",
        ),
        ("\"outcome\": \"invalid\"", "\"outcome\": 3", "outcome"),
        ("\"key_id\": \"shared\"", "\"key_id\": null", "key_id"),
    ] {
        let text = PREVIEW_CLASH_0_58.replace(needle, replacement);
        let err = super::bundle_preview(&text, 58).expect_err("a shape error");
        assert!(err.to_string().contains(want), "{want}: {err}");
    }
    // The whole field, not an array.
    let text = PREVIEW_CLASH_0_58.replace(
        "\"sealed_by_signatures\": [",
        "\"sealed_by_signatures\": {\"x\": [",
    );
    assert!(super::bundle_preview(&text, 58).is_err());
    // A refusal entry with no `id`.
    let text = PREVIEW_CLASH_0_58.replace("\"id\": \"forged-publication-signature\", ", "");
    let err = super::bundle_preview(&text, 58).expect_err("a shape error");
    assert!(err.to_string().contains("id"), "{err}");
}

/// §E0: `trust maintainer add --format json` on success.
const TRUST_ADD_OK_0_58: &str = r#"{
  "schema_version": "trust-add-v1",
  "key_id": "friend",
  "public_key": "<id>",
  "newly_added": true,
  "adopted_count": 2
}
"#;

/// §E1: the removed id re-adopted with a different key — prikk's refusal document, on **stdout**,
/// at exit 1.
const TRUST_ADD_REMOVED_ID_0_58: &str = r#"{"schema_version": "refusal-v1", "command": "trust-maintainer-add", "refusal": "maintainer-key-id-bound-to-removed-key", "reason": null, "message": "precondition not met: maintainer key id friend is not currently adopted (it was removed), but it stays bound to the public key it was first adopted with, and a different public key is refused: removing an id takes it out of the adopted set, not out of the record of which key it belongs to. Re-adopting friend with its original public key still works. A key id travels in every signature, so adopting this key under another local id would match none of its blocks: its maintainer must sign under a distinct id -- a key made by `prikk key generate --out <path>` has one (point PRIKK_MAINTAINER_SEED_FILE at it), or set PRIKK_MAINTAINER_KEY_ID -- and you adopt it under that id with `prikk trust maintainer add --key-id <that id> --public-key <its public key>`"}
"#;

#[test]
fn a_successful_adopt_is_read_from_trust_add_v1() {
    let added = super::trust_added(TRUST_ADD_OK_0_58).expect("prikk 0.58's own document reads");
    assert_eq!(added.key_id, "friend");
    assert!(added.newly_added);
    assert_eq!(added.adopted_count, 2);
    assert!(!added.public_key.is_empty());
}

/// **All four fields are required**: a count stikk invented would tell a reader how many keys
/// their repository trusts.
#[test]
fn a_trust_add_document_missing_a_field_is_refused() {
    for field in ["key_id", "public_key", "newly_added", "adopted_count"] {
        let text = TRUST_ADD_OK_0_58.replace(&format!("\"{field}\""), "\"gone\"");
        let err = super::trust_added(&text).expect_err("required");
        assert!(err.to_string().contains(field), "{field}: {err}");
    }
    // A different schema is not read as this one.
    let text = TRUST_ADD_OK_0_58.replace("trust-add-v1", "trust-add-v2");
    assert!(super::trust_added(&text).is_err());
}

/// **The refusal is recognized by its id**, and both of prikk's key-id conflicts map to the one
/// typed outcome (F7).
#[test]
fn a_refused_adopt_is_read_as_its_id_and_message() {
    let (id, message) = super::refusal_id_and_message(TRUST_ADD_REMOVED_ID_0_58)
        .expect("a document")
        .expect("a refusal document");
    assert_eq!(id, "maintainer-key-id-bound-to-removed-key");
    assert_eq!(
        KeyIdConflict::parse(&id),
        Some(KeyIdConflict::BoundToRemovedKey)
    );
    assert!(message.contains("it was removed"), "{message}");

    // The other conflict, and a refusal that is neither.
    assert_eq!(
        KeyIdConflict::parse("maintainer-key-id-adopted-with-different-key"),
        Some(KeyIdConflict::AdoptedWithDifferentKey)
    );
    assert_eq!(KeyIdConflict::parse("forged-publication-signature"), None);

    // Not a document at all: the caller falls through to the classifier.
    assert_eq!(
        super::refusal_id_and_message("error: precondition not met: something prose").expect("ok"),
        None
    );
}

// ---------------------------------------------------------------------------------------------
// RFC 064: a value stikk does not read costs nothing (decisions 1 and 3; F1's column (a)).
//
// **Every reader with a captured report is covered here.** The forms are F1's own four number
// forms; the depth forms are the same table in `a_skipped_deep_value_costs_no_reader_anything`.
// ---------------------------------------------------------------------------------------------

/// One read-field case: what it is, the field's name for the message, the report with a refused
/// number in that field, and the reader that must refuse it.
type Rfc064ReadField = (
    &'static str,
    &'static str,
    String,
    Box<dyn Fn(&str) -> bool>,
);

/// The four number forms F1 measured, each refused by every released stikk **wherever** it
/// appeared — including a field no reader looks at.
const RFC064_NUMBER_FORMS: &[&str] = &["-1", "0.5", "1e3", "18446744073709551616"];

/// `report` with one extra top-level field, `"x_added_field": <value>`, which **no reader looks
/// at** — exactly what `measure064.sh`'s column (a) injects.
///
/// Inserted after the opening brace, so it is a sibling of `schema_version` and the reader meets
/// it before anything it wants.
fn with_an_unread_field(report: &str, value: &str) -> String {
    let at = report
        .find('{')
        .unwrap_or_else(|| panic!("a captured report is an object: {report}"));
    format!(
        "{}{{\"x_added_field\": {value},{}",
        &report[..at],
        &report[at + 1..]
    )
}

/// Run every reader that has a captured report, and compare its result with and without an extra
/// unread field holding `value`.
///
/// **`assert_eq` on the reader's own result**, not on a field of it: *equal* is the claim —
/// nothing a reader returns may move because prikk added a field beside it.
fn every_reader_is_unchanged_by(value: &str) {
    macro_rules! same {
        ($what:literal, $call:expr, $report:ident) => {{
            let plain = $report;
            let injected = with_an_unread_field(plain, value);
            let want = {
                let text: &str = plain;
                $call(text)
            };
            let got = {
                let text: &str = &injected;
                $call(text)
            };
            let want = want.unwrap_or_else(|e| panic!("{}: the plain report reads: {e}", $what));
            let got = got.unwrap_or_else(|e| {
                panic!(
                    "{}: `{}` in an unread field must cost nothing: {e}",
                    $what, value
                )
            });
            assert_eq!(got, want, "{}: `{}` in an unread field", $what, value);
        }};
    }

    same!("history", |t| history(t, 41), LOG_0_41);
    same!("refs", |t| refs(t, 41), BRANCH_0_41);
    same!("tags", tags, TAG_0_41);
    same!("tree", |t| tree(t, TREE_TIP_ID), TREE_TIP_0_51);
    same!("diff", |t| diff(t, &two_points()), DIFF_STATUSES_0_51);
    // **`verify` is the one exception, and it is not an exception to the rule.** Its result
    // carries `raw`, the whole report re-rendered for Verify's raw view (RFC 035 decision 5), so
    // an added field *must* appear there — that view's job is to show the report's own shape.
    // Everything stikk derives is compared, and `raw` is compared after the added field is taken
    // back out, so nothing else may have moved either.
    {
        let plain = verify(VERIFY_SOUND_0_51).unwrap_or_else(|e| panic!("verify: plain: {e}"));
        let injected_text = with_an_unread_field(VERIFY_SOUND_0_51, value);
        let injected =
            verify(&injected_text).unwrap_or_else(|e| panic!("verify: `{value}` unread: {e}"));
        assert_eq!(injected.verdict, plain.verdict, "verify: `{value}`");
        assert_eq!(
            injected.active_sessions, plain.active_sessions,
            "verify: `{value}`"
        );
        assert_eq!(injected.stages, plain.stages, "verify: `{value}`");
        assert!(
            injected.raw.contains("\"x_added_field\""),
            "verify: the raw view shows the report's own shape: {}",
            injected.raw
        );
        // **The raw view differs by the added field and nothing else**, shown by reading the view
        // back, dropping that one field and re-rendering: a value's own rendering may be many
        // lines, so a textual splice would not say this.
        let read_back = crate::json::parse(&injected.raw)
            .unwrap_or_else(|e| panic!("verify: the raw view is readable: {e}"));
        let crate::json::Json::Object(fields) = read_back else {
            panic!("verify: the raw view is an object");
        };
        let without = crate::json::Json::Object(
            fields
                .into_iter()
                .filter(|(key, _)| key != "x_added_field")
                .collect(),
        );
        assert_eq!(
            without.render(),
            plain.raw,
            "verify: `{value}`: the raw view differs by the added field and nothing else"
        );
    }
    same!(
        "key_status",
        |t| key_status(t, CAPTURED_KEY_STATUS_MINOR),
        KS_MATCHES
    );
    same!(
        "worktree_status",
        |t| worktree_status(t, 41),
        WORKTREE_QUEUED_JSON_0_41
    );
    // `orientation` reads `interrupted_materialization`, which the 0.42-shaped fixture predates,
    // so each reader gets a report of a shape it can read: the 0.42 one for `queue`, the 0.57 one
    // for `orientation`.
    same!("queue", |t| queue(t, 42), STATUS_QUEUE_TWO_PATCH_0_42);
    same!("orientation", orientation, STATUS_057_B_ONE_SEALED_BLOCK);
    // The 0.58 shape too, since it is the one the ceiling reports.
    same!(
        "orientation (0.58)",
        orientation,
        STATUS_ALREADY_SEALED_0_58
    );
    same!("queue (0.58)", |t| queue(t, 58), STATUS_ALREADY_SEALED_0_58);
    same!("show", show, SHOW_BLOCK_ALL_KINDS_0_51);
    same!(
        "bundle_preview",
        |t| bundle_preview(t, 58),
        PREVIEW_CLASH_0_58
    );
    same!("path_content", path_content, PATH_CONTENT_0_54);
    same!("extract_report", extract_report, EXTRACT_PLAN_0_54);
    same!("trust_list", trust_list, TRUST_TWO_0_54);
    same!("trust_added", trust_added, TRUST_ADD_OK_0_58);
}

/// **F1's column (a), flipped.** Each of the four number forms, in a field no reader looks at,
/// leaves every reader's result **equal** to what the plain report gives.
#[test]
fn a_number_stikk_does_not_read_costs_no_reader_anything() {
    for value in RFC064_NUMBER_FORMS {
        every_reader_is_unchanged_by(value);
    }
}

/// **F1's column (b), unchanged.** The same four forms in a field each numeric reader **does**
/// read are still refused — and the sentence now names the field, which it could not before.
///
/// One field per reader, each the field that reader reads as a number.
#[test]
fn a_number_stikk_reads_is_still_refused_and_names_its_field() {
    for value in RFC064_NUMBER_FORMS {
        let cases: Vec<Rfc064ReadField> = vec![
            (
                // **F1's own column (b) field.**
                "status / orientation",
                "trailing_partial_wal_bytes",
                STATUS_057_B_ONE_SEALED_BLOCK.replace(
                    "\"trailing_partial_wal_bytes\": 0",
                    &format!("\"trailing_partial_wal_bytes\": {value}"),
                ),
                Box::new(|t: &str| orientation(t).is_err()),
            ),
            (
                // **`queue` reads `queue.count`, not `trailing_partial_wal_bytes`** — which is
                // exactly RFC 064's point, and worth stating here: F1's column (b) refused for
                // *both* readers only because the whole parse failed. Now each reader refuses
                // the fields it reads, and `queue` reads this one.
                "status / queue",
                "queue.count",
                STATUS_QUEUE_TWO_PATCH_0_42.replace("\"count\": 2", &format!("\"count\": {value}")),
                Box::new(|t: &str| queue(t, 42).is_err()),
            ),
            (
                "log",
                "blocks[].patch_count",
                LOG_0_41.replace("\"patch_count\": 1", &format!("\"patch_count\": {value}")),
                Box::new(|t: &str| history(t, 41).is_err()),
            ),
            (
                "worktree-status",
                "tracked_files",
                WORKTREE_QUEUED_JSON_0_41.replace(
                    "\"tracked_files\": 0",
                    &format!("\"tracked_files\": {value}"),
                ),
                Box::new(|t: &str| worktree_status(t, 41).is_err()),
            ),
            (
                "tree",
                "entries[].size",
                TREE_TIP_0_51.replace("\"size\": 4", &format!("\"size\": {value}")),
                Box::new(|t: &str| tree(t, TREE_TIP_ID).is_err()),
            ),
            (
                "diff",
                "to.size",
                DIFF_STATUSES_0_51.replace("\"size\": 4", &format!("\"size\": {value}")),
                Box::new(|t: &str| diff(t, &two_points()).is_err()),
            ),
            (
                "verify",
                "active_sessions.count",
                VERIFY_SOUND_0_51.replace(
                    "{\"count\": 1, \"verified_count\": 1}",
                    &format!("{{\"count\": {value}, \"verified_count\": 1}}"),
                ),
                Box::new(|t: &str| verify(t).is_err()),
            ),
            (
                "show",
                "content.mode",
                SHOW_BLOCK_ALL_KINDS_0_51.replace("\"mode\": 33188", &format!("\"mode\": {value}")),
                Box::new(|t: &str| show(t).is_err()),
            ),
            (
                "bundle preview",
                "effects[].after_bytes",
                PREVIEW_WITH_AN_EFFECT_0_58
                    .replace("\"after_bytes\": 3", &format!("\"after_bytes\": {value}")),
                Box::new(|t: &str| bundle_preview(t, 58).is_err()),
            ),
            (
                "cat",
                "size",
                PATH_CONTENT_0_54.replace("\"size\": 4", &format!("\"size\": {value}")),
                Box::new(|t: &str| path_content(t).is_err()),
            ),
            (
                "extract",
                "file_count",
                EXTRACT_PLAN_0_54.replace("\"file_count\": 4", &format!("\"file_count\": {value}")),
                Box::new(|t: &str| extract_report(t).is_err()),
            ),
        ];
        for (what, field, text, refuses) in cases {
            assert!(
                text.contains(value),
                "{what}: the fixture's `{field}` was replaced, or this test proves nothing"
            );
            assert!(
                refuses(&text),
                "{what}: `{value}` in `{field}`, a field stikk reads, must be refused"
            );
        }
    }
}

/// **And the refusal names the field** (RFC 064 decision 3), on the field F1 measured.
#[test]
fn the_refusal_for_a_read_field_names_it() {
    for value in RFC064_NUMBER_FORMS {
        let text = STATUS_057_B_ONE_SEALED_BLOCK.replace(
            "\"trailing_partial_wal_bytes\": 0",
            &format!("\"trailing_partial_wal_bytes\": {value}"),
        );
        let err = orientation(&text)
            .err()
            .unwrap_or_else(|| panic!("`{value}` in a read field is refused"));
        let said = err.to_string();
        assert!(
            said.contains("field `trailing_partial_wal_bytes`"),
            "`{value}`: the field is named: {said}"
        );
        assert!(
            said.contains("a number stikk does not hold"),
            "`{value}`: and what kind of value it is: {said}"
        );
    }
}

/// **F1's depth rows, flipped.** 17 levels, 1000 levels and 100 000 levels in a field no reader
/// looks at leave every reader's result **equal** to what the plain report gives.
///
/// The same eighteen reader runs as `a_number_stikk_does_not_read_costs_no_reader_anything`.
#[test]
fn a_skipped_deep_value_costs_no_reader_anything() {
    for levels in [17, 1000, 100_000] {
        let value = format!("{}0{}", "[".repeat(levels), "]".repeat(levels));
        every_reader_is_unchanged_by(&value);
    }
}

/// **A deep value in a field a reader reads is still refused, and names the field** (RFC 064
/// decision 3) — the field F1 measured, at both of its depths.
///
/// **The sentence is the wrong-type one, and that is right.** A top-level field's own value sits
/// at depth 1, so what the reader meets there is an *array* where it wants a number; the skip
/// begins 16 levels further in. The *"nested deeper than stikk reads"* sentence belongs to a
/// field whose value **is** the skipped one, which no schema nests that deep — it is asserted at
/// the accessor, in `json/tests.rs`'s
/// `every_accessor_refuses_a_skipped_value_and_names_the_field`.
#[test]
fn a_deep_value_in_a_read_field_is_refused_and_names_it() {
    for levels in [17, 1000] {
        let deep = format!("{}0{}", "[".repeat(levels), "]".repeat(levels));
        let text = STATUS_057_B_ONE_SEALED_BLOCK.replace(
            "\"trailing_partial_wal_bytes\": 0",
            &format!("\"trailing_partial_wal_bytes\": {deep}"),
        );
        let err = orientation(&text)
            .err()
            .unwrap_or_else(|| panic!("{levels} levels in a read field is refused"));
        let said = err.to_string();
        assert!(
            said.contains("field `trailing_partial_wal_bytes`"),
            "{levels}: the field is named: {said}"
        );
        assert!(
            said.contains("should be a number, got an array"),
            "{levels}: and what it found: {said}"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// **RFC 074 decision 5: every reader reads a refusal document first.**
//
// prikk answers some refusals as a `refusal-v1` document on stdout. `verify` and `worktree-status`
// print nothing there today, and prikk's RFC 174 would make them print one — at which point a
// reader that checked only its own schema would call it "an unknown schema version" and lose
// prikk's `message`. The check lives in `report`, which every reader goes through, so it is one
// rule rather than sixteen.
// ---------------------------------------------------------------------------------------------

/// prikk's refusal document, as `extract` prints it today (RFC 053 decision 1).
const A_REFUSAL: &str = r#"{"schema_version":"refusal-v1","refusal":"destination-inside-repository","message":"error: refusing to extract into the repository itself"}"#;

/// The same shape with a schema stikk does not know and no refusal in it.
const AN_UNKNOWN_SCHEMA: &str = r#"{"schema_version":"log-report-v9","blocks":[]}"#;

/// Every reader, given a refusal document, answers prikk's refusal with its message.
///
/// The arguments beside the text are immaterial — the refusal is recognized before a field is read
/// — so each is the simplest value that compiles, and the assertion is the same for all sixteen.
#[test]
fn every_reader_reads_a_refusal_document_first() {
    fn refused(what: &str, result: Result<()>) {
        match result {
            Err(StikkError::Refusal { message }) => assert_eq!(
                message, "error: refusing to extract into the repository itself",
                "{what} must carry prikk's own message, verbatim"
            ),
            other => panic!("{what}: expected prikk's refusal, got {other:?}"),
        }
    }

    refused("history", history(A_REFUSAL, 41).map(|_| ()));
    refused("refs", refs(A_REFUSAL, 59).map(|_| ()));
    refused("tree", tree(A_REFUSAL, "heads/main").map(|_| ()));
    refused(
        "diff",
        diff(A_REFUSAL, &Comparison::WorktreeAgainstBaseline).map(|_| ()),
    );
    refused("verify", verify(A_REFUSAL).map(|_| ()));
    refused("tags", tags(A_REFUSAL).map(|_| ()));
    refused(
        "key_status",
        key_status(A_REFUSAL, CAPTURED_KEY_STATUS_MINOR).map(|_| ()),
    );
    refused(
        "worktree_status",
        worktree_status(A_REFUSAL, 59).map(|_| ()),
    );
    refused("orientation", orientation(A_REFUSAL).map(|_| ()));
    refused("queue", queue(A_REFUSAL, 59).map(|_| ()));
    refused("show", show(A_REFUSAL).map(|_| ()));
    refused("bundle_preview", bundle_preview(A_REFUSAL, 59).map(|_| ()));
    refused("path_content", path_content(A_REFUSAL).map(|_| ()));
    refused("extract_report", extract_report(A_REFUSAL).map(|_| ()));
    refused("trust_added", trust_added(A_REFUSAL).map(|_| ()));
    refused("trust_list", trust_list(A_REFUSAL).map(|_| ()));
}

/// **The order is the one rule** (RFC 074 decision 5): an unknown schema that is not a refusal is
/// still an environment error, naming both versions, exactly as before this change.
#[test]
fn an_unknown_schema_that_is_not_a_refusal_still_errors() {
    let err =
        history(AN_UNKNOWN_SCHEMA, 41).expect_err("stikk does not guess at an unknown schema");
    assert!(matches!(err, StikkError::Environment { .. }), "{err:?}");
    let message = err.to_string();
    assert!(message.contains("log-report-v9"), "{message}");
    assert!(message.contains("log-report-v1"), "{message}");

    // And text that is not JSON at all fails where it always did.
    assert!(history("not json", 41).is_err());
}

/// **A `refusal-v1` with no `message` is a shape error, not a quiet fall-through** — answering
/// `None` there would send the reader on to parse the same text as a report, and prikk's refusal
/// would be lost. (`refusal_message`'s own rule, now reached by every reader.)
#[test]
fn a_refusal_document_with_no_message_is_an_error_not_a_report() {
    let text = r#"{"schema_version":"refusal-v1","refusal":"some-id"}"#;
    let err = verify(text).expect_err("a refusal with no message is a shape error");
    assert!(matches!(err, StikkError::Environment { .. }), "{err:?}");
}

/// **RFC 076 decision 4: `merge-plan-v1`'s three closed sets, read and refused.**
///
/// The ids are prikk's own, from its JSON page at 0.60.0. **A value outside a set is an
/// environment error naming it** — stikk does not guess at a plan's verdict, because the plan is
/// what decides whether a merge may be run.
#[test]
fn a_merge_plan_document_is_read_by_its_closed_ids() {
    // `baseline_block_id` and `right.operation_count` are required of every `merge-plan-v1`
    // (RFC 086 decisions 2 and 7): prikk has carried both since 0.60, measured at every ceiling
    // from 0.60 to 0.70, and stikk now decides the card from the second. They are in the fixture
    // for that reason, and the tests that follow still turn only on the three closed sets.
    let document = |status: &str, outcome: &str, action: &str| {
        format!(
            r#"{{"schema_version":"merge-plan-v1","baseline_block_id":"8e366600af69",
               "left":{{"operation_count":2}},"right":{{"operation_count":1}},
               "status":"{status}","outcome":"{outcome}",
               "action":"{action}","action_message":"review the evidence, then run 'prikk merge' to execute"}}"#
        )
    };
    let plan = merge_plan(&document(
        "confluent-subset",
        "confluent",
        "review-then-merge",
    ))
    .expect("prikk's own ids");
    assert_eq!(plan.status, crate::MergeStatus::ConfluentSubset);
    assert_eq!(plan.outcome, crate::MergeOutcome::Confluent);
    assert_eq!(plan.action, crate::MergeAction::ReviewThenMerge);
    assert_eq!(
        plan.baseline, "8e366600af69",
        "prikk's own baseline (RFC 086 §2)"
    );
    assert_eq!(
        plan.right_operations, 1,
        "what the adopted side holds (RFC 086 §4)"
    );
    assert_eq!(
        plan.action_message, "review the evidence, then run 'prikk merge' to execute",
        "prikk's own sentence, verbatim"
    );

    // Every id prikk's page lists, read.
    for (status, outcome, action) in [
        ("blocked-conflict", "conflict", "inspect-conflict"),
        (
            "blocked-ordered-dependency",
            "ordered-dependency",
            "inspect-ordering",
        ),
        ("blocked-unsupported", "unsupported", "inspect-unsupported"),
        ("blocked-deferred", "deferred", "inspect-deferred"),
        ("blocked-not-confluent", "not-confluent", "inspect-mismatch"),
        (
            "blocked-invalid-candidate",
            "invalid-candidate",
            "select-valid-candidates",
        ),
        (
            "blocked-evidence-failure",
            "evidence-failure",
            "repair-evidence",
        ),
    ] {
        merge_plan(&document(status, outcome, action))
            .unwrap_or_else(|e| panic!("{status}/{outcome}/{action}: {e}"));
    }

    // **The run that fails a guess**, one field at a time.
    for (field, text) in [
        (
            "status",
            document("blocked-something-new", "conflict", "inspect-conflict"),
        ),
        (
            "outcome",
            document("blocked-conflict", "something-new", "inspect-conflict"),
        ),
        (
            "action",
            document("blocked-conflict", "conflict", "do-something-new"),
        ),
    ] {
        let err = merge_plan(&text).expect_err("an id outside the closed set is not guessed at");
        let said = err.to_string();
        assert!(
            matches!(err, StikkError::Environment { .. }),
            "{field}: {err:?}"
        );
        assert!(
            said.contains(field) && said.contains("something-new")
                || said.contains("do-something-new"),
            "{field}: the error names the field and the value it did not know: {said}"
        );
    }
}

/// **The two fields RFC 086 made the plan turn on are required** (decisions 2 and 7): a document
/// without either is an environment error naming it, not a plan read with a guess in it.
///
/// **The run that fails it:** either field read as optional. A missing baseline defaulted to the
/// empty string would make the card's *"the baseline moved"* check compare nothing to the shown
/// id; a missing `right` defaulted to 0 would block every merge as having nothing to adopt.
#[test]
fn rfc086_a_plan_without_its_baseline_or_its_right_side_is_refused() {
    let full = r#"{"schema_version":"merge-plan-v1","baseline_block_id":"8e366600af69",
       "left":{"operation_count":2},"right":{"operation_count":1},
       "status":"confluent-subset","outcome":"confluent","action":"review-then-merge",
       "action_message":"review the evidence, then run 'prikk merge' to execute"}"#;
    merge_plan(full).expect("the whole document reads");

    for (what, text) in [
        (
            "baseline_block_id",
            full.replace(r#""baseline_block_id":"8e366600af69","#, ""),
        ),
        (
            "right",
            full.replace(r#""right":{"operation_count":1},"#, ""),
        ),
        (
            "operation_count",
            full.replace(r#""right":{"operation_count":1}"#, r#""right":{}"#),
        ),
    ] {
        let err = merge_plan(&text).expect_err("a plan missing a field stikk decides on");
        assert!(
            matches!(err, StikkError::Environment { .. }),
            "{what}: {err:?}"
        );
        let said = err.to_string();
        assert!(
            said.contains(what) || said.contains("anything to merge"),
            "{what}: the error says which field is missing: {said}"
        );
    }
}

/// A `refusal-v1` where a plan was asked for is prikk's refusal, as everywhere else.
#[test]
fn a_refused_merge_plan_is_prikks_refusal() {
    let text = r#"{"schema_version":"refusal-v1","refusal":"point-not-found","message":"precondition not met: ref heads/nope does not exist in this repository"}"#;
    let err = merge_plan(text).expect_err("a refusal is not a plan");
    let StikkError::Refusal { message } = &err else {
        panic!("expected prikk's refusal, got {err:?}");
    };
    assert!(
        message.contains("does not exist in this repository"),
        "{message}"
    );
}

// ------------------------------- RFC 084 §7: what prikk sets aside, read from the band

/// prikk 0.66's `closed_branch_set_aside[]`, in the shape prikk's own JSON reference gives: seven
/// rows, every one always present since `0.66.0` (read at the `0.67.0` tag).
///
/// Built field by field so that a test can leave **one** of them out without touching the rest of
/// the document, where the same names appear in other arrays.
fn rfc084_set_aside_item(without: Option<&str>) -> String {
    let fields: Vec<(&str, String)> = vec![
        (
            "code",
            "\"PRIKK-TRUST-CLOSED-BRANCH-SET-ASIDE\"".to_string(),
        ),
        ("object_type", "\"block\"".to_string()),
        ("object_id", format!("\"{}\"", "c".repeat(64))),
        ("key_id", "\"ed25519-0f1e2d3c4b5a6978\"".to_string()),
        ("ref_name", "\"heads/old\"".to_string()),
        (
            "message",
            "\"set aside, still readable: `prikk extract --ref heads/old <dir>` reads it\""
                .to_string(),
        ),
    ];
    let body = fields
        .iter()
        .filter(|(name, _)| Some(*name) != without)
        .map(|(name, value)| format!("      \"{name}\": {value}"))
        .collect::<Vec<_>>()
        .join(",\n");
    format!("{{\n{body}\n    }}")
}

/// A 0.66 report: the captured 0.51 one with prikk 0.66's array put in before `stages`.
fn rfc084_with_set_aside(items: &str) -> String {
    VERIFY_SOUND_0_51.replacen(
        r#""stages":"#,
        &format!("\"closed_branch_set_aside\": [\n    {items}\n  ],\n  \"stages\":"),
        1,
    )
}

/// **The array is read at 0.66 and above, item for item** (RFC 084 decision 7).
#[test]
fn rfc084_a_0_66_report_carries_what_prikk_set_aside() {
    let text = rfc084_with_set_aside(&rfc084_set_aside_item(None));
    let report = super::verify(&text, 66).expect("a 0.66 report reads");
    assert_eq!(report.closed_branch_set_aside.len(), 1);
    let item = &report.closed_branch_set_aside[0];
    assert_eq!(item.code, "PRIKK-TRUST-CLOSED-BRANCH-SET-ASIDE");
    assert_eq!(item.object_type, "block");
    assert_eq!(item.object_id, "c".repeat(64));
    assert_eq!(item.key_id, "ed25519-0f1e2d3c4b5a6978");
    assert_eq!(item.ref_name, "heads/old");
    assert!(
        item.message.starts_with("set aside, still readable"),
        "prikk's own sentence, whole: {}",
        item.message
    );
    // **The verdict is prikk's, unchanged**: a report whose only trust findings are here exits 0.
    assert!(report.verdict.ok, "prikk did not fail this verdict");
}

/// **An empty array at 0.66 is none set aside** -- which is what prikk writes for most
/// repositories.
#[test]
fn rfc084_a_0_66_report_with_an_empty_array_has_none() {
    let text = VERIFY_SOUND_0_51.replacen(
        r#""stages":"#,
        "\"closed_branch_set_aside\": [],\n  \"stages\":",
        1,
    );
    let report = super::verify(&text, 66).expect("an empty array reads");
    assert!(report.closed_branch_set_aside.is_empty());
}

/// **The band decides, never absence** (RFC 084 decision 7): a 0.66 report without the array is a
/// report stikk does not understand, because absence there would read as *none set aside* -- a
/// claim about the repository rather than about the version.
///
/// **The run that fails it:** the same document read at 0.65, in the test below.
#[test]
fn rfc084_a_0_66_report_without_the_array_is_an_error() {
    let err = super::verify(VERIFY_SOUND_0_51, 66)
        .expect_err("a 0.66 report must carry the array prikk 0.66 always writes");
    assert_eq!(err.class(), "environment", "{err}");
    assert!(
        format!("{err}").contains("closed_branch_set_aside"),
        "the error names the field: {err}"
    );
}

/// **Below the band there is nothing to read**, and nothing is read: a 0.65 report carries no such
/// array, and that is what 0.65 means.
#[test]
fn rfc084_below_the_band_the_array_is_not_looked_for() {
    let report = super::verify(VERIFY_SOUND_0_51, 65).expect("a 0.65 report reads");
    assert!(report.closed_branch_set_aside.is_empty());
    // **And a 0.65 prikk that somehow wrote one is still not read**: the version decides.
    let text = rfc084_with_set_aside(&rfc084_set_aside_item(None));
    let report = super::verify(&text, 65).expect("still reads");
    assert!(
        report.closed_branch_set_aside.is_empty(),
        "the band decides, not the document"
    );
}

/// **Every field is required** (RFC 084 decision 7), because each is something a row states as
/// fact -- the closed branch, the object, the key, prikk's sentence, and prikk's own code for it.
#[test]
fn rfc084_a_set_aside_item_missing_a_field_is_an_error() {
    for field in [
        "code",
        "object_type",
        "object_id",
        "key_id",
        "ref_name",
        "message",
    ] {
        let text = rfc084_with_set_aside(&rfc084_set_aside_item(Some(field)));
        let err = super::verify(&text, 66)
            .err()
            .unwrap_or_else(|| panic!("without `{field}` the report must be refused"));
        assert_eq!(err.class(), "environment", "without `{field}`: {err}");
    }
}

// ------------------- RFC 089 §2: the notes prikk attaches to a verdict it does not fail

/// **The block prikk noted at 0.71, verbatim from the architect's measurement** --
/// `.git-exclude/reports/089-prikk-0-71-rebaseline/architect/m71.txt`, M4. The sender's second
/// block is sealed with a state root its patches do not produce; the receiver imports the bundle
/// plainly, so the history lands under `remotes/`.
const RFC089_NOTED_BLOCK: &str = "072ff21772df37f5ee451ad934ffbfd34aa1f625bfd0edc66771cbe305d337fa";

/// **prikk's own reason for it**, verbatim from the same record.
const RFC089_NOTED_REASON: &str = "integrity error: format-2 Block \
                                   072ff21772df37f5ee451ad934ffbfd34aa1f625bfd0edc66771cbe305d337fa \
                                   state root does not match authoritative replay";

/// One `not_replayed_notes[]` item, field by field, so a test can leave **one** of them out
/// without touching the rest of the document -- where the same names appear in other arrays.
fn rfc089_note(reached_by: &str, without: Option<&str>) -> String {
    let fields: Vec<(&str, String)> = vec![
        ("object_id", format!("\"{RFC089_NOTED_BLOCK}\"")),
        ("object_type", "\"block\"".to_string()),
        ("reached_by", format!("\"{reached_by}\"")),
        ("reason", format!("{RFC089_NOTED_REASON:?}")),
    ];
    let body = fields
        .iter()
        .filter(|(name, _)| Some(*name) != without)
        .map(|(name, value)| format!("      \"{name}\": {value}"))
        .collect::<Vec<_>>()
        .join(",\n");
    format!("{{\n{body}\n    }}")
}

/// A 0.71 report: the captured 0.51 one with **both** of the arrays 0.71 always writes --
/// `closed_branch_set_aside[]` from 0.66, which this reader requires at 0.71 too, and the notes.
fn rfc089_report(notes: Option<&str>) -> String {
    let notes = match notes {
        None => String::new(),
        Some(items) => format!("\"not_replayed_notes\": [\n    {items}\n  ],\n  "),
    };
    VERIFY_SOUND_0_51.replacen(
        r#""stages":"#,
        &format!("\"closed_branch_set_aside\": [],\n  {notes}\"stages\":"),
        1,
    )
}

/// **M4's report, both kinds, read at 0.71** (RFC 089 decision 2).
///
/// The `received` note is the one prikk wrote after the plain import; the `nothing` note is the
/// same note after `received remove remotes/heads/main`, which prikk keeps (*"this note stays, as
/// the objects do"*). Both carry the same block and the same reason, measured.
#[test]
fn rfc089_a_0_71_report_carries_both_kinds_of_note() {
    for (word, reach) in [
        ("received", ReachedBy::Received),
        ("nothing", ReachedBy::Nothing),
    ] {
        let text = rfc089_report(Some(&rfc089_note(word, None)));
        let report = super::verify(&text, 71).expect("a 0.71 report reads");
        assert_eq!(report.not_replayed_notes.len(), 1, "{word}");
        let note = &report.not_replayed_notes[0];
        assert_eq!(note.object_id, RFC089_NOTED_BLOCK, "{word}");
        assert_eq!(note.object_type, NotReplayedObject::Block, "{word}");
        assert_eq!(note.reached_by, reach, "{word}");
        assert_eq!(note.reason, RFC089_NOTED_REASON, "{word}");
        // **The verdict is prikk's, unchanged**: a report whose only finding is a note exits 0.
        assert!(report.verdict.ok, "{word}: prikk did not fail this verdict");
    }
}

/// **An empty array at 0.71 is nothing noted** -- which is what prikk writes for every repository
/// that replays (M1 and M3, measured at 0.71).
#[test]
fn rfc089_a_0_71_report_with_an_empty_array_has_none() {
    let report = super::verify(&rfc089_report(Some("")), 71).expect("an empty array reads");
    assert!(report.not_replayed_notes.is_empty());
}

/// **The band decides, never absence** (RFC 089 decision 2): a 0.71 report without the array is a
/// report stikk does not understand, because absence there would read as *nothing noted* -- a
/// claim about the repository rather than about the version.
///
/// **The run that fails it:** the band ignored, so absence reads as no notes
/// (`fails-without.sh`, §2's first case).
#[test]
fn rfc089_a_0_71_report_without_the_array_is_an_error() {
    let err = super::verify(&rfc089_report(None), 71)
        .expect_err("a 0.71 report must carry the array prikk 0.71 always writes");
    assert_eq!(err.class(), "environment", "{err}");
    assert!(
        format!("{err}").contains("not_replayed_notes"),
        "the error names the field: {err}"
    );
}

/// **Below the band there is nothing to read**, and nothing is read: a 0.70 report carries no such
/// array, and that is what 0.70 means -- there the same delivery failed the verdict instead (F1).
#[test]
fn rfc089_below_the_band_the_array_is_not_looked_for() {
    let report = super::verify(&rfc089_report(None), 70).expect("a 0.70 report reads");
    assert!(report.not_replayed_notes.is_empty());
    // **And a 0.70 prikk that somehow wrote one is still not read**: the version decides.
    let text = rfc089_report(Some(&rfc089_note("received", None)));
    let report = super::verify(&text, 70).expect("still reads");
    assert!(
        report.not_replayed_notes.is_empty(),
        "the band decides, not the document"
    );
}

/// **An unknown value in either closed field is an environment error that names it** (RFC 089
/// decision 2), as `temp_files.unjudgeable[].reason` is: stikk's sentence for the row is chosen by
/// `reached_by` and says what the object is, so stikk does not guess at a word prikk has added.
///
/// **The run that fails it:** `reached_by` read as open text (`fails-without.sh`, §2's second
/// case).
#[test]
fn rfc089_a_note_with_an_unknown_word_is_an_error() {
    for (field, value) in [
        ("object_type", "ref-state"),
        ("reached_by", "queued"),
        // A word that is no word at all, which is the shape an older reader would have drawn.
        ("reached_by", ""),
    ] {
        let note = rfc089_note("received", None).replace(
            &format!(
                "\"{field}\": \"{}\"",
                if field == "object_type" {
                    "block"
                } else {
                    "received"
                }
            ),
            &format!("\"{field}\": \"{value}\""),
        );
        let err = super::verify(&rfc089_report(Some(&note)), 71)
            .err()
            .unwrap_or_else(|| panic!("`{field}` {value:?} must be refused"));
        assert_eq!(err.class(), "environment", "`{field}` {value:?}: {err}");
        let said = format!("{err}");
        assert!(
            said.contains(field) && said.contains(&format!("{value:?}")),
            "the error names the field and the value: {said}"
        );
    }
}

/// **Every field is required** (RFC 089 decision 2), because each is something the row states as
/// fact -- the block, what it is, what reaches it, and prikk's own reason.
#[test]
fn rfc089_a_note_missing_a_field_is_an_error() {
    for field in ["object_id", "object_type", "reached_by", "reason"] {
        let text = rfc089_report(Some(&rfc089_note("received", Some(field))));
        let err = super::verify(&text, 71)
            .err()
            .unwrap_or_else(|| panic!("without `{field}` the report must be refused"));
        assert_eq!(err.class(), "environment", "without `{field}`: {err}");
    }
    // **And an empty `reason` is not a reason**: the row would say a block does not replay and
    // not what prikk found.
    let text = rfc089_report(Some(
        &rfc089_note("received", None).replace(RFC089_NOTED_REASON, ""),
    ));
    let err = super::verify(&text, 71).expect_err("an empty `reason` is refused");
    assert_eq!(err.class(), "environment", "{err}");
    assert!(
        format!("{err}").contains("`reason` is empty"),
        "and says which field: {err}"
    );
}

/// **An `object_id` that is not an object id is an error too**, at this boundary as everywhere
/// else (RFC 009 F2): the row names the block, and a name that cannot be one is not shown.
#[test]
fn rfc089_a_note_whose_block_is_not_an_object_id_is_an_error() {
    let text = rfc089_report(Some(
        &rfc089_note("received", None).replace(RFC089_NOTED_BLOCK, "not-a-block"),
    ));
    let err = super::verify(&text, 71).expect_err("an unrecognized object id is refused");
    assert_eq!(err.class(), "environment", "{err}");
    assert!(
        format!("{err}").contains("object id"),
        "the error says what it could not read: {err}"
    );
}

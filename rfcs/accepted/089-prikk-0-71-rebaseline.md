# RFC 089 — The prikk 0.71.0 re-baseline

**Status.** **Accepted by the project owner 2026-12-28** (*"Yes. Accepted."*). The decisions are the architect's
recommendations. Scheduled for 0.24.0.
[Handoff A](../handoffs/089-prikk-0-71-rebaseline/a-the-0-71-rebaseline-handoff-v1.md), issued 2026-12-28, is taken after RFC 086's Handoff B v2 and before
RFC 087's: it waits on nothing, it is small, and it is in the code Handoff B leaves open.
**Handoff A v1 was approved 2026-12-28** (`2e63abc..7b5c564`).
**Proposed 2026-12-28** by the architect, after prikk 0.71.0 (released 2026-12-28, letter 054).

**Read** against:
- prikk's letters 053 (2026-12-26) and 054 (2026-12-28), and stikk's reply 035;
- the sources of `prikk` 0.70.0 and 0.71.0 and their six crates, from crates.io;
- the architect's measurement, `.git-exclude/reports/089-prikk-0-71-rebaseline/architect/m71.sh`, with its record
  `m71.txt`. It runs the published 0.70.0 and 0.71.0 binaries side by side on scratch repositories, and for M4 a
  sender built once from prikk 0.71.0's published source with `prikk-store`'s `test-support` feature;
- stikk's code on `main` at `388a121`.

**Tracks:** RFC 063's rule for a re-baseline: every statement of the validated range moves, and no released
version's record does.

**Touches:** `stikk-prikk` (`version.rs`, the verify reader, one new type), `stikk-core` (`verify.rs`), both front
ends' verify view, the suite and `real-binary.yml`, the range statements in the documents, `CHANGELOG.md`.

## Summary

**From 0.71, prikk's `verify` passes a repository it failed at 0.70, and attaches a note instead.** The note is for a
block that doesn't replay and that nothing local reaches: received history, or a block no ref reaches at all. stikk
reads every list prikk attaches to a verdict by name, and this one is new. **So at 0.71, stikk would say *"prikk
reports this repository sound"* and drop the note,** the one thing prikk says about that block.

stikk reads the notes from 0.71, and draws each one in both front ends: its own sentence for what prikk's fields
establish, then prikk's reason, whole, under prikk's label. The ceiling goes to 0.71. Nothing else in 0.71 reaches
stikk (F3).

## Findings

### F1 — A delivery 0.70 failed is a note at 0.71 (measured)

`m71.txt`, M4. A sender's second block is sealed with a state root its patches don't produce (prikk's own
`PRIKK_TEST_FORGE=root` hook, which no shipped build has). A receiver that trusts the sender's key imports the
bundle plainly, so the history lands under `remotes/`:

| | `verify --format json` | `verdict.ok` | failed | `not_replayed_notes` |
|---|---|---|---|---|
| 0.70.0 receiver | exit 1 | `false` | `item-failure` | absent |
| 0.71.0 receiver | exit 0 | `true` | none | one, `reached_by: "received"` |
| 0.71.0, after `received remove remotes/heads/main` | exit 0 | `true` | none | one, `reached_by: "nothing"` |

The note, verbatim:

```
{"object_id": "072ff217…37fa", "object_type": "block", "reached_by": "received",
 "reason": "integrity error: format-2 Block 072ff217…37fa state root does not match authoritative replay"}
```

- **The note outlives the ref.** After `received remove`, the note stays, with `reached_by` now `nothing`, as prikk's
  text says (*"this note stays, as the objects do"*).
- **The sender's own `verify` fails** (exit 1): its branch reaches the block. A note never stands where something
  local reaches the block.
- **The note carries no `message`.** `received_unadopted[]` and `closed_branch_set_aside[]` each carry prikk's
  sentence, and stikk draws it whole (RFC 076, RFC 084 decision 7). This one carries four fields: `object_id`,
  `object_type`, `reached_by` and `reason`. prikk's text form builds its sentence from them. stikk can't quote that
  sentence from the JSON.
- **The fields, from prikk's source** (`prikk-store-0.71.0/src/not_replayed.rs`, `block_state.rs:832`):
  - `object_type` is always a block;
  - `reached_by` is `received` (a `remotes/` ref reaches it) or `nothing`;
  - `reason` is *"what the check said"*.
- **The array is always written from 0.71,** empty where there's nothing to note (M1, M3).

### F2 — stikk drops it today

stikk's verify reader (`stikk-prikk/src/cli_backend/parse_json.rs`, `verify`) reads each attached list by name:
`received_unadopted`, `closed_branch_set_aside`, `publication_trust_issues`, `temp_files`. A name it doesn't read is
ignored. **So stikk at 0.71 shows a sound verdict and nothing else,** over a block prikk names as not replaying. stikk
runs a prikk above its ceiling, and says so, but the screen it draws is wrong.

### F3 — What else 0.71 changes doesn't reach stikk

- **The renamed refusal ids** (letters 053 and 054). `bundle preview` and `bundle import` now say
  `admission-refused`, `author-key-conflict` and `worktree-files-in-the-way`, and `archive import` says
  `archive-not-consistent`. **stikk keys on none of them:** it declines an import on any entry in `import_refusals[]`
  and shows each entry's message (`stikk-core/src/bundle.rs:573`). No suite test asserts one.
- **`unsupported-repository-format`** replaces `refused` for a format the binary doesn't read. stikk classifies that
  state by prikk's sentence, *"unsupported format version"*, which is unchanged
  (`prikk-error-0.71.0/src/lib.rs:349`).
- **The three ids stikk does route on are unchanged:** `not-a-repository` (measured, M2), the ambiguous merge base,
  and the trust key-id conflict. prikk's `merge.rs` and its trust code add no id.
- **`authoring` and `resolution`'s `refused`** are unchanged (letter 054 §1, and one site each in both sources).
- **The key paths of `status`, `log`, `diff` and `key status`** are identical at 0.70 and 0.71. `verify` gains only
  `not_replayed_notes[]` (M1).
- **Text output made safe for a terminal.** prikk now shows control characters in a message as `\u{..}`, and a
  file's content only when its standard output is a terminal. stikk reads JSON at every version from its JSON
  floors, and pipes, so neither reaches what it parses. Lines stikk shows verbatim may now hold `\u{1b}` as text
  where they held the character, which is safer, and stikk's own escaping still applies.
- **A temporary file in the worktree** is listed by `doctor --remove-stale-temps`, and kept. **`verify` doesn't list
  it** (M3: `temp_files` empty at both versions, while doctor names it at 0.71). stikk reads verify's list only, so
  its sentence for an unjudgeable temporary, that `--force` removes it, stays true of every file it's shown beside.
- **Not run by stikk:** `bundle import --adopt` and its new one-state meeting, `archive` and its `left_out`, and
  `status`'s text form, which stikk reads only below its JSON floor.

## Decisions

### 1. The ceiling to 0.71

- `VALIDATED_MAX_MINOR` from 70 to 71 (`stikk-prikk/src/version.rs:302`).
- `ceiling-0.71` from prikk's published Linux archive, checked against its `.sha256`.
- **The suite at 0.71 and 0.70:** the ceiling, and the last version without the notes.
- **Every range statement moves,** by RFC 063's rule and its grep: `README.md:118`, `docs/src/index.md:64`,
  `docs/src/guide/install.md:77`, `docs/src/guide/getting-started.md:24`, `docs/src/contributing/releasing.md:255`, and
  whatever else the grep finds. **No released version's record moves:** not *Shipped*, and not *"0.X works with"*.

### 2. stikk reads the notes from 0.71

- **A band constant,** `NOT_REPLAYED_NOTES_FROM_MINOR = 71`, beside the others in `version.rs`.
- **The band decides, never absence**, as for `closed_branch_set_aside` (RFC 084 decision 7). Below 0.71 there are no
  notes. From 0.71 the array is required: a report without it is one stikk doesn't understand. Read as absent, it
  would say *"nothing noted"*, which is a claim about the repository.
- **Each field is required:** `object_id` an object id, `object_type`, `reached_by`, and `reason` a non-empty string.
- **`object_type` and `reached_by` are closed sets,** because stikk's sentence is chosen by them: `block`, and
  `received` or `nothing`. A value outside them is stikk's environment error, naming the value (as `UnjudgeableReason`
  is read, RFC 077 decision 3). stikk doesn't guess what a new word means.
- **A type of its own,** `NotReplayedNote`, in `stikk-prikk`, carried on the verify report beside the other lists.

### 3. Each note is drawn, in stikk's words, then prikk's

- **The verdict line is unchanged:** *"prikk reports this repository sound"* is still true. prikk passed it.
- **A heading over the list, in core,** as `set_aside_claim` is, so the terminal and the window say the same thing:
  *"<n> block(s) that don't replay, which nothing local reaches. prikk notes them and doesn't count them against the
  verdict."*
- **Each row, built in core:**
  - **stikk's sentence, chosen by `reached_by`:**
    - `received`: *"Block <short id> doesn't replay. Only received history reaches it."*
    - `nothing`: *"Block <short id> doesn't replay. Nothing reaches it."*

    `<short id>` is stikk's usual short form (`bundle.rs`'s `short_id`). prikk's reason names the whole id today, so
    the row doesn't repeat it, and the short id still names the block if a later reason doesn't.
  - **prikk's `reason`, whole, under prikk's label:** *"prikk reported —"* in the terminal, `Label::PrikkReported` in
    the window. **stikk's sentence is never drawn under that label** (`C-T2b`, `ER-02`).
- **No action is offered.** prikk's text names `received remove` for a received block. stikk doesn't run it, and a
  card that suggested it would be a write stikk hasn't designed.
- **A failed verdict shows its notes too.** prikk can attach notes to a verdict that fails for another reason. Hiding
  them under the failure would be the same defect in the other direction (`Checked::attached`'s rule).

### 4. The suite measures a real note

- **A sender built from prikk 0.71.0's published source** with `prikk-store`'s `test-support` feature:
  `cargo install prikk --version =0.71.0 --locked --features prikk-store/test-support`. It builds in about 20 s on
  the owner's machine (measured). It's used **only as the sender**, with `PRIKK_TEST_FORGE=root`. Every receiver step
  runs the published binary. **It's never shipped, and never stands in for the ceiling.**
- **`STIKK_TEST_PRIKK_FORGE_BIN` names it.** In `real-binary.yml` it's built and required. Locally, a leg without it
  says so in the record and skips, as the maker binaries do.
- **The legs, at 0.71, read through stikk's backend:**
  - the plain import, then verify: sound, one note, `received`, and the row's words;
  - `received remove`, then verify: sound, the same note, `nothing`;
  - **at 0.70, the same delivery:** the verdict fails, and no note is read.
- **`real-binary.yml` also gains RFC 086's two carried maker binaries,** `STIKK_TEST_PRIKK_BEFORE_ID_SHAPE_BIN` and
  `STIKK_TEST_PRIKK_BEFORE_SECOND_ID_BIN`, since this handoff touches that workflow.

## What this RFC does not do

- **No letter.** Letter 054 asks for no answer, and stikk can draw the note from the four fields. If prikk later adds a
  `message`, stikk will draw that, as it does for the other lists.
- **No `received remove`,** and no other new write (decision 3).
- **Nothing for the renamed ids** (F3).
- **No `--adopt`** in stikk's imports. The new one-state meeting is prikk's, for a command stikk doesn't run.

## Evidence plan

**One handoff.**
- **Decision 1:** `version.rs`, the archive's checksum, the suite at 0.71 and 0.70 green, and the range grep before and
  after. The docs diff shows no released record moved.
- **Decision 2:**
  - **(parser)** a 0.71 report with notes of both kinds; one without the array (shape error); an unknown `reached_by`
    and an unknown `object_type` (each an environment error that names the value); and a 0.70 report without the
    array (no notes);
  - **the runs that fail it:** the band ignored, so a 0.71 report without the array reads as *"nothing noted"*; and
    `reached_by` read as open, so an unknown value draws a sentence.
- **Decision 3:**
  - **(core)** the heading and each row's two parts, for both kinds, and the notes shown under a failed verdict;
  - **(both front ends)** the terminal's golden frames and the window's fixtures, so every theme-by-size rule draws a
    note, and the sentence rules read both voices whole. **Each new sentence is drawn by at least one rule;** say
    which;
  - **the run that fails it:** stikk's sentence put under prikk's label. The voice guard fails.
- **Decision 4:** the three legs, verbatim, from `suite.sh`'s records at 0.71 and 0.70, and the CI run that builds the
  forging sender.
- **`cargo public-api diff`:** `NotReplayedNote`, the verify report's new field, and the band constant. State each row
  from the diff.

## Changelog

**For 0.24.0:**
- **prikk 0.71 is validated.**
- **Verify shows what prikk notes about history that doesn't replay:** received history, or a block nothing reaches.
  prikk passes the repository and notes the block, and stikk says so, rather than showing *"sound"* alone.

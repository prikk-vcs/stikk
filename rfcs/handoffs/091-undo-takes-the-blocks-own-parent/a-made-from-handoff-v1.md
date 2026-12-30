# Handoff A — RFC 091: Undo and Compare take the block a block was made from (v1)

**Companion to:** [RFC 091](../../accepted/091-undo-takes-the-blocks-own-parent.md), accepted 2026-12-30.
**Issued** 2026-12-30, against `main` at the commit that issues it.
**Taken after RFC 087's Handoff A** is approved and on `main`. Start from `main` then. Line numbers below are as at
issue; the name beside each is what to find.

> **What this is.** stikk takes the row below a block in `prikk log` to be the block it was made from, in undo and in
> History's `d`. When the list leaves blocks out, as prikk's letter 056 shows it can, undo puts back more than the
> block its card names (RFC 091 F1). §1 reads `parent_block_ids` at the seam, §2 asks *which block was this made
> from?* once in core, and §3 and §4 make undo and `d` take that answer. §5 is the suite.
>
> **Your report:** `.git-exclude/reports/091-undo-takes-the-blocks-own-parent/`. The architect's folder `architect/`
> is already there: read `m91.sh` and `m91.txt`, and never edit them. Read
> `.git-exclude/reports/prikk-letter-056/architect/m56.sh` and `m56.txt` too: §5 builds the same repositories. Copy
> into the report's root, from `090-prikk-0-72-rebaseline/` in its final state:
> - `gates.sh`, `fonts.sh`, `fonts-verdict.sh`, `fails-without.sh`, `fresh.sh`, `public-api.sh`, `suite.sh` and
>   `install-ceiling.sh`.
>
> Fix every header label.
>
> **The local machine** (`.git-exclude/tasks/dev-team/local-machine-load.md`) governs every local step.
>
> **Sanctioned:**
> - `crates/stikk-prikk`: `version.rs` (the band), `BlockRow` and its new type (`lib.rs`), the `log` readers
>   (`cli_backend/parse_json.rs`, and `cli_backend/parse.rs` below the JSON band), `null_backend.rs`, and their tests;
> - `crates/stikk-core`: the new `made_from` and its type, `undo.rs`, and their tests;
> - `crates/stikk-app`: `block_comparison`, `CompareSource`, its label, and their tests;
> - `crates/stikk-tui` and `crates/stikk-gui`: where each names `CompareSource`, the window's catalog, the golden
>   frames, the harness, `rules.rs` and their fixtures;
> - `crates/stikk-real-binary`;
> - `CHANGELOG.md`.
>
> **Not sanctioned:**
> - **reading the row below as a parent anywhere,** including as a fallback;
> - **`log-report-v2`, `--positions`, `mainline_parent_id`, or `log --ref <block-id>`.** They arrive in prikk 0.73,
>   and that re-baseline reads them;
> - the marked pair's order (`update_seq`), `bundle.rs`'s *"older than received"* guard, `merge.rs`;
> - `stikk-state`, the Snora pin, and `.git-exclude/projects/prikk` (read-only).

## 1. The seam reads `parent_block_ids` (decision 1)

1. **`PARENT_BLOCK_IDS_FROM_MINOR = 57`** in `version.rs`, with `m91.txt` as its measurement:
   - absent at 0.55 and present at 0.57;
   - no 0.56 binary, while prikk says 0.56;
   - set at the version measured, which is the safe direction.

   Nothing else names 57.
2. **`stikk_prikk::BlockRow::parent_block_ids: ParentsNamed`**, a closed type: `Named(Vec<String>)` or
   `NotReported`. Document both.
3. **`parse_json.rs`'s `history`** (at issue `:160`), at or above the band:
   - the key is **required**;
   - each entry is read as an object id;
   - **its length must equal `parent_count`,** or the read fails as an environment error naming both numbers.

   Below the band, `NotReported`, whatever the document holds.
4. **`parse.rs`'s prose `history`** (below the JSON band): `NotReported`.
5. `null_backend.rs` and every fixture that builds a `BlockRow` give the field. A fixture's parents are the row below
   only where that's what the fixture means.

## 2. One question in core: `made_from` (decision 1)

- **`stikk_core::made_from(&BlockRow) -> MadeFrom`**, with four answers: `Root`, `One(String)`, `Merge(Vec<String>)`,
  `NotReported`.
- **Nothing else in the workspace asks which block a block was made from.** Add a source check beside the other
  source checks, reading every crate: no `blocks.get(at + 1)` and no other index arithmetic on a lineage outside
  `made_from`'s tests. **Its failing run** is today's `undo.rs:1074`.

## 3. Undo takes `made_from` (decision 2)

At issue, `undo.rs:1061–1160`.

1. **`One(id)`:** the parent is `id`. The diff, `save_file`, `UndoPreview::parent_id` and the commit all use it. The
   loaded list is read only to find the block itself.
2. **`Root`:** guard 4, `THE_FIRST_BLOCK`, as today.
3. **Guard 4's other half** (`undo.rs:145`, the lineage that came back full) **goes,** with its constant and its
   tests. The parent is known by its id.
4. **`Merge`:** guard 3, `A_MERGE_BLOCK`, as today. **Its doc** (`undo.rs:138`) says what's true: prikk's list names
   both parents, and doesn't say which side the branch was on.
5. **`NotReported`:** a new guard in guard 3's place in the order. Its constant holds RFC 091's sentence, with the
   version built from `PARENT_BLOCK_IDS_FROM_MINOR`:

   > *"prikk before 0.57 doesn't say which block this one was made from, so stikk can't undo it."*

6. **The module doc** (`undo.rs:29–31`) says the parent is `made_from`'s, and why: letter 056, and RFC 091 F1.

## 4. `d` takes `made_from` (decision 3)

At issue, `app.rs:4128–4180`.

1. **`One(id)`:** compare `id` with the block, whether or not `id` is in the loaded list.
   - **`CompareSource::PreviousInHistory` becomes `MadeFrom`.** Its label (`app.rs:470`) becomes *"this block,
     against the block it was made from"*.
   - The banner *"the previous block is not in the loaded history …"* (`app.rs:4172`) goes.
2. **`Root`**, **`Merge`** and **`NotReported`:** no comparison, and the banner gives RFC 091 decision 3's sentence for
   each, word for word, each a constant in `stikk-core`. `NotReported`'s builds its version from the constant.
3. **Both front ends** match `CompareSource` exhaustively (`stikk-tui/src/view/compare.rs:142`,
   `stikk-gui/src/view/compare.rs:50`). The rename reaches them, and nothing else changes there. The window draws the
   banner's sentences through its catalog, as it draws every banner.

## 5. Evidence

- **The suite, at the 0.72 ceiling: letter 056's case 3,** built as `m56.sh` builds it, in the suite's own scratch
  homes. Two identities, an `--adopt` exchange, Alice's merge, then Z1 to Z3 in one delivery.
  - **Undo's preview of Z3 in Bob's copy:** `parent_id` is Z2, and the plan is `Z3.txt` alone.
  - **`d` on Z3:** Z2 → Z3, with the new label.
  - **`d` on M:** the merge sentence.
  - Record each as an `RFC091-` line, as RFC 090's legs do.
- **Below the band, with the suite's `ceiling-0.55`:** undo declines with the band's sentence, and so does `d`. Name
  the slot the leg uses. If no slot fits, add `STIKK_TEST_PRIKK_BEFORE_PARENT_IDS_BIN`:
  - derive its version from `PARENT_BLOCK_IDS_FROM_MINOR` minus one wherever it's installed;
  - install it in `real-binary.yml` as the other optional binaries are;
  - this handoff then sanctions that file.
- **Unit tests:**
  - `made_from` over its four answers;
  - the seam refuses `parent_block_ids` absent at or above the band, a non-id entry, and a length that disagrees
    with `parent_count`, each naming what it found.
- **The runs that fail it,** one per decision at least, in `fails-without.sh`:
  - undo's parent taken from the row below. Case 3's leg must plan `Z1.txt`, `Z2.txt`, `Z3.txt` and fail;
  - `d` from the row below;
  - the band ignored;
  - the length check removed;
  - the source check's own run (§2).
- **All gates once, after the commits:** the rustdoc gate (never exempted), `rfc_index`, `literal_guard` as its own
  step, and the records' freshness.
- **The window suite in both fonts,** because the window says new words. **The TUI goldens** for the new label.
- **`cargo public-api diff`** for every published crate, against `main` at issue and against 0.23.0. **State each
  Breaking row from the diff:** at least `BlockRow`'s field and `CompareSource`'s rename.
- **`CHANGELOG.md`:** RFC 091's change under `## Unreleased`. `git diff` the file's `^## ` and `^### ` lines against
  `main`, and show the result.

## 6. Submit

`.git-exclude/review-request/091-undo-takes-the-blocks-own-parent-a/review-request-v1.md`:
- §1's band, and the seam's three refusals;
- §2's source check and its failing run;
- §3's and §4's sentences, verbatim, as each front end draws them;
- §5's legs, verbatim from `suite.sh`'s records;
- every failing run, with its verdict and `fresh.sh`'s;
- the public-API rows;
- what it cost the local machine.

**Commits pushed to `main`, and CI green, before you submit:** every job, read from the run's own conclusion. If your
session refuses a push, say so, and don't commit on top of it.

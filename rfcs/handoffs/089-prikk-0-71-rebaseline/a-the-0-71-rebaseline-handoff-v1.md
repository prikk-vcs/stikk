# Handoff A — RFC 089: the prikk 0.71.0 re-baseline (v1)

**Companion to:** [RFC 089](../../accepted/089-prikk-0-71-rebaseline.md), accepted 2026-12-28.
**Issued** 2026-12-28, against `main` at the commit that issues it.
**Taken after RFC 086 Handoff B v2, and before RFC 087 Handoff A** (Snora 0.77). It starts from the tree Handoff B
leaves, so line numbers below are as at issue, and the name beside each is what to find.

> **What this is.** From 0.71, prikk's `verify` passes a repository it failed at 0.70, and attaches a note about the
> block that doesn't replay. stikk drops the note today and shows *"sound"* alone (RFC 089 F2). §1 moves the ceiling,
> §2 reads the notes, §3 draws them in both front ends, and §4 makes the suite meet a real one.
>
> **Your report:** `.git-exclude/reports/089-prikk-0-71-rebaseline/`. Copy `gates.sh`, `fonts.sh`,
> `fonts-verdict.sh`, `fails-without.sh`, `fresh.sh`, `public-api.sh`, `suite.sh` and `install-ceiling.sh` from
> `086-prikk-0-69-rebaseline-b/`, and fix every header label.
>
> **The architect's measurement** is `089-prikk-0-71-rebaseline/architect/m71.sh`, with its record `m71.txt` (M1 to
> M4). Read it, and never edit it. M4 is the case §4 puts in the suite.
>
> **The local machine** (`.git-exclude/tasks/dev-team/local-machine-load.md`) governs every local step.
>
> **Sanctioned:**
> - `crates/stikk-prikk`: `version.rs`, the verify reader (`cli_backend/parse_json.rs`, `verify`), the verify
>   report's type and the new `NotReplayedNote`, and their tests;
> - `crates/stikk-core`: `verify.rs`, and its tests;
> - `crates/stikk-tui`: `view/verify.rs`, its golden frames and fixtures (`golden.rs`, `readme_visuals.rs` where a
>   report is built);
> - `crates/stikk-gui`: `view/verify.rs`, `words.rs`, the harness and `rules.rs`;
> - `crates/stikk-real-binary`, and `.github/workflows/real-binary.yml` (§4);
> - the range statements in `README.md` and `docs/src/` (§1);
> - `CHANGELOG.md`.
>
> **Not sanctioned:**
> - **any write.** No card, key or action for a note: `received remove` isn't stikk's to run (RFC 089 decision 3);
> - **keying on any of 0.71's renamed refusal ids** (RFC 089 F3);
> - **`--adopt`** on any import;
> - **a forging prikk anywhere but the sender's side of §4.** It never stands in for the ceiling or the floor, and
>   nothing that ships is built with it;
> - `stikk-app`, `stikk-state`, the Snora pin, and `.git-exclude/projects/prikk` (read-only).

## 0. Carried

1. **`gates.sh` runs `literal_guard` as a step of its own, and reads `fonts.sh`'s two records,** green and fresh at
   `HEAD` (RFC 086 B §0). The window says new words, so `fonts.sh` runs.
2. **`real-binary.yml`'s two maker binaries from RFC 086 Handoff A:** `STIKK_TEST_PRIKK_BEFORE_ID_SHAPE_BIN` and
   `STIKK_TEST_PRIKK_BEFORE_SECOND_ID_BIN` are installed and set there, so CI runs the legs that need them. Name each
   leg that ran skipped in CI before this, and show it running after.

## 1. The ceiling to 0.71 (decision 1)

- `VALIDATED_MAX_MINOR` from 70 to 71 (`stikk-prikk/src/version.rs:302`).
- **`ceiling-0.71`** with `install-ceiling.sh 0.71.0`, from prikk's published Linux archive, checked against its
  `.sha256`. The record is the script's output.
- **The suite at 0.71 and 0.70,** green, with `suite.sh`'s own exit status.
- **Every range statement moves.** Grep `0\.70` (and `0.70.0`) across `README.md` and `docs/src/`, and show the hits
  before and after. RFC 089 names five: `README.md:118`, `docs/src/index.md:64`, `docs/src/guide/install.md:77`,
  `docs/src/guide/getting-started.md:24` and `docs/src/contributing/releasing.md:255`. **No released version's record
  moves:** not *Shipped*, and not *"0.X works with"*. For each hit you leave, say why.

## 2. stikk reads the notes from 0.71 (decision 2)

- **`NOT_REPLAYED_NOTES_FROM_MINOR = 71`** in `version.rs`, beside `CLOSED_BRANCH_SET_ASIDE_FROM_MINOR`, with a doc
  saying what it is the start of.
- **`NotReplayedNote`** in `stikk-prikk`, carried on the verify report beside `closed_branch_set_aside`:
  - `object_id`, read as an object id;
  - `object_type`: a closed enum with one value, from `block`;
  - `reached_by`: a closed enum, from `received` and `nothing`;
  - `reason`: a non-empty string, prikk's.
- **The reader,** in `verify` (`parse_json.rs:425`):
  - **below the band, no notes, and the field isn't read;**
  - **from the band, the array is required.** A report without it is the verify rule's environment error, as
    `closed_branch_set_aside`'s is. Read the comment there, and write this one's to match;
  - **an unknown `object_type` or `reached_by`** is an environment error that names the value, escaped, as
    `UnjudgeableReason`'s is (`parse_json.rs`, `temp_files`).
- **Tests (parser):** M4's report, both kinds, verbatim from `m71.txt`. A 0.71 report without the array. An unknown
  value for each closed field. A 0.70 report without the array, which reads no notes.
- **The runs that fail it,** in `fails-without.sh`:
  - the band ignored, so absence reads as no notes: the 0.71-without-the-array test fails;
  - `reached_by` read as open text: the unknown-value test fails.

## 3. Each note is drawn, in stikk's words and then prikk's (decision 3)

1. **Core** (`stikk-core/src/verify.rs`), as `SetAsideRow` and `set_aside_claim` are:
   - a row type for a note, holding **stikk's sentence** and **prikk's reason**, apart, so no front end can join
     them;
   - **the heading,** RFC 089 decision 3's words exactly: *"<n> block(s) that don't replay, which nothing local
     reaches. prikk notes them and doesn't count them against the verdict."*;
   - **stikk's sentence, by `reached_by`,** in a match with no `_` arm:
     - `received`: *"Block <short id> doesn't replay. Only received history reaches it."*
     - `nothing`: *"Block <short id> doesn't replay. Nothing reaches it."*

     `<short id>` is `bundle.rs`'s `short_id`. If it isn't reachable from `verify.rs` as it stands, move it to the
     place both can read, and say where;
   - **the notes are shown under a failed verdict too** (`Checked::attached`'s rule). The verdict line doesn't change.
2. **The terminal** (`stikk-tui/src/view/verify.rs`, beside the set-aside block at `:183`): the heading, then for each
   note stikk's sentence, then prikk's reason **under the label it draws for prikk's words** (*"prikk reported —"*).
3. **The window** (`stikk-gui/src/view/verify.rs`, beside the set-aside block at `:143`): the heading and stikk's
   sentences come from `words.rs`, as `Say::VerifySetAside` does today, because the window's words are its own
   catalog (the GUI rules' i18n requirement). prikk's reason is drawn under `Label::PrikkReported`.
4. **One English, two front ends.** The terminal reads core's strings, and the window reads its catalog. **Check
   whether a test already holds `Say::VerifySetAside` equal to `set_aside_claim` for the same count.** If one does,
   extend it to the new heading and both sentences. If none does, add one for all of them, and say that the set-aside
   pair was unguarded until now.
5. **Tests:**
   - **(core)** the heading for one and for three notes; each sentence; the two parts held apart; and notes under a
     failed verdict;
   - **(terminal)** golden frames for a sound verdict with one note of each kind, and for a failed verdict with a
     note;
   - **(window)** the same three in the fixtures, so every theme-by-size rule draws them, and the sentence rules read
     both voices whole. **Each new sentence is drawn by at least one rule;** say which;
   - **the run that fails it:** stikk's sentence drawn under prikk's label, in each front end. The voice guard fails.

## 4. The suite meets a real note (decision 4)

- **The forging sender:** prikk 0.71.0 from its published source with `prikk-store`'s `test-support` feature:
  `cargo install prikk --version =0.71.0 --locked --features prikk-store/test-support --root <dir>`. The architect's
  build took 20 s with 8 jobs. Record yours, and its `--version`.
  - **`STIKK_TEST_PRIKK_FORGE_BIN` names it.** A leg without it says so in the record and skips, locally, as the maker
    binaries do. **In `real-binary.yml` it's built and set,** so CI never skips it.
  - **It's the sender only,** with `PRIKK_TEST_FORGE=root` on the second seal, as M4 does. Every receiver step runs
    the suite's published binary.
- **The legs** (through stikk's backend, at the ceiling unless named):
  - a plain import of the forged bundle, then verify: sound, one note, `received`, and the row's two parts;
  - `received remove remotes/heads/main`, then verify: sound, the same note, `nothing`;
  - **at 0.70, the same delivery:** the verdict fails, and no note is read.
- **The run that fails it:** §2's reader with the array ignored. The first leg finds no note, and fails.

## 5. Gates, and the public API

- **All gates once before the push,** the rustdoc gate included (never exempted), `rfc_index`, `literal_guard` as its
  own step, and the records' freshness.
- **The window suite in both fonts,** because the window says new words.
- **The suite at 0.71 and 0.70,** green, with the forging sender set.
- **`cargo public-api diff`** for every published crate, against `main` at issue, and against 0.23.0. Expect
  `NotReplayedNote` and its two enums, the verify report's new field, the band constant, and core's row type. **State
  each Breaking row from the diff,** not from this list.
- **`CHANGELOG.md`:** RFC 089's *Changelog*, under `## Unreleased`. `git diff` the file's `^## ` lines against `main`,
  and show the result.

## 6. Submit

`.git-exclude/review-request/089-prikk-0-71-rebaseline-a/review-request-v1.md`:
- §0's two items, with the legs that now run in CI;
- §1's checksum record, the suite at both versions, and the range grep before and after;
- §2's reader and its tests;
- §3's words in both front ends, verbatim, which rule draws each sentence, and §3.4's finding;
- §4's three legs, verbatim from `suite.sh`'s records, and the CI run that built the sender;
- every failing run, with its verdict and `fresh.sh`'s;
- the public-API rows;
- what it cost the local machine.

**Commits pushed and CI green before you submit,** every job, read from the run's own conclusion. If your session
refuses a push, say so, and don't commit on top of it.

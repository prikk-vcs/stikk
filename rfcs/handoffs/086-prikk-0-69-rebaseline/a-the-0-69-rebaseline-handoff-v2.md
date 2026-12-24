# Handoff A — RFC 086: the prikk 0.68 to 0.70 re-baseline (v2)

**Companion to:** [RFC 086](../../accepted/086-prikk-0-69-rebaseline.md), accepted 2026-12-16 with Q1 answered A, and
amended 2026-12-20 for prikk 0.69 and 2026-12-24 for prikk 0.70. Decision 7 was settled by prikk's letter 051.
**Issued** 2026-12-24, against `main` at the commit that issues it. The ceiling today is prikk 0.67.
**It replaces v1** (issued 2026-12-20, never taken). What's new against v1: the ceiling is 0.70, and the suite runs at
0.70, 0.68 and 0.67, not 0.69 (§1); §7 is new (decision 8, what prikk leaves out); the old §7 and §8 are now §8 and §9.
**Taken after RFC 085 Handoff A v2,** which is in your hands now. **RFC 087's handoff (Snora 0.74) follows this one,
then RFC 080's.**

> **What this is.** §1 is the raise. §2 to §4 are the merge: prikk finds the baseline, the false sentence, and a merge
> with nothing to adopt. §5 and §6 are the trust cards. §7 is what prikk leaves out of a commit. It follows RFC 084's
> Handoff A in method.
>
> **Copy the report's scripts** into `.git-exclude/reports/086-prikk-0-69-rebaseline/`, beside the architect's
> `architect/` folder, which you read and never edit:
> - `suite.sh`, `install-ceiling.sh`, `range-grep.sh` and `public-api.sh` from `084-prikk-0-67-rebaseline/`;
> - `gates.sh`, `fonts.sh`, `fresh.sh` and `fails-without.sh` from `085-snora-0-72/`, which are the newest. They take
>   the script's digest before any `cd`, `fresh.sh` compares the record's commit with `HEAD`, and a case that selects
>   no test is a verdict.
>
> Fix every header label for this report.
>
> **The architect's measurement** is `architect/measure.sh` and `architect/nothing-to-adopt.sh`, with their records
> `m67.txt`, `m68.txt`, `m69.txt` and `nothing-to-adopt.txt`. Sections are cited below by name (M1 to M8, T1 to T4).
> **At 0.70:** `m70-merge.txt` and `nothing-to-adopt-070.txt` are the same two scripts, and answer as 0.69 did, and
> `m70.sh` with `m70.txt` measures 0.70's own changes (W1 to W3, B).
> **`m68.txt` was taken with prikk 0.68.0, and `m69.txt` with 0.69.0. This machine has neither installed now.** Your
> `ceiling-0.68` is the first 0.68 to run the suite.
>
> **The local machine** (`.git-exclude/tasks/dev-team/local-machine-load.md`) governs every local step.
>
> **Sanctioned:**
> - `crates/stikk-prikk`:
>   - the ceiling and two new band constants (§1, §2, §7);
>   - `Prikk::merge_plan`, `MergePlan` and the plan's JSON reader (§2, §4);
>   - `WorktreeStatus` and the worktree report's JSON reader (§7);
>   - the null backend, to match;
> - `crates/stikk-core`: `merge.rs` (§2 to §4), `trust.rs`'s remove card (§5), and `changes.rs` and `commit.rs` for
>   §7's lines;
> - `crates/stikk-app`, `crates/stikk-tui` and `crates/stikk-gui`: only where a type change reaches them. Every card
>   §2 to §6 change is drawn through the existing *blocked* path, so no new drawing is expected there. If one is
>   needed, say why. **§7 draws new lines** in both front ends' Changes view and commit card, and nothing else;
> - `crates/stikk-real-binary`;
> - `docs/src/reference/requirements.md`'s FR-084 note (§3), `CHANGELOG.md`, and §1's range statements: `README.md`,
>   `crates/stikk/README.md`, `docs/src/index.md`, `docs/src/guide/getting-started.md`, `docs/src/guide/install.md`,
>   `docs/src/contributing/releasing.md`, `ROADMAP.md`'s `NFR-R03`, and `docs/src/reference/requirements.md`'s
>   `ASM-2` (the number, and one clause for RFC 086 at the end of its raise chain);
> - the suite's binaries under `~/.local/share/stikk-test-prikk/`.
>
> **Not sanctioned:**
> - `stikk-state`, the floor (0.28), the workflows;
> - **baseline-finding below 0.68,** and any use of `parent_block_ids` (RFC 086, *What this RFC does not do*);
> - **undoing a merge** (RFC 058's deferral stands);
> - **offering a choice between two blocks** in a criss-cross (Q1 answered A);
> - **reading any of prikk's sentences to decide anything.** §4 decides from `right.operation_count`, and §5 from the
>   version;
> - **offering anything on §7's lines:** they aren't stikk's to act on;
> - `.git-exclude/projects/prikk`, which is read-only. **It has no tag after `0.67.0`,** so read 0.68 and 0.70
>   behaviour from the binaries and the letters, and don't fetch into it.

## 0. Carried from earlier reviews

Nothing is carried into this handoff.

## 1. The raise, three ceilings, and the range (decision 1)

1. **Install `ceiling-0.68` and `ceiling-0.70`** from prikk's published Linux archives, each checked against the
   release's `.sha256`. Record each checksum, `prikk --version`, and the installed binary's own hash. **Don't build
   prikk.** `ceiling-0.67` stays.
2. **First commit:** `VALIDATED_MAX_MINOR` from 67 to 70 (`crates/stikk-prikk/src/version.rs:302`), and the doc's
   history line.
3. **Run the whole suite at `ceiling-0.70`, `ceiling-0.68` and `ceiling-0.67`,** recording all three verbatim, before
   any other change.
   - **Every failure is a finding,** reported with its cause.
   - **`rfc084_a_second_merge_from_one_branch_reads_the_new_baseline`** (`real_binary.rs:20382`) records 0.67's
     behaviour: stikk declines, and prikk needs the joined block. At 0.68 it will meet a prikk that plans the merge
     itself. Report what it does there before §2 changes it.
4. **Every live statement of the range** to *"validated through 0.70.0"*, and the grep for `0\.67` over the same paths
   as 084-A, every hit left named. A released version's record isn't touched. `print_version_matrix` answers `28 70`.
5. **Recorded, not acted on** (RFC 086 decision 1): format 11, `move-earlier`, `doctor`'s sentences and `setup`.
   **Grep and record** that stikk reads no trust `chain`, runs no `doctor`, `setup` or `sync`, and passes no
   `--adopt`.

## 2. From 0.68, prikk finds the baseline (decision 2, Q1)

**The band.** `MERGE_FINDS_BASE_FROM_MINOR = 68` in `version.rs`, beside `MERGE_PLAN_JSON_FROM_MINOR`, read in one
place.

**The seam.**
- **`Prikk::merge_plan` takes the baseline as `Option<&str>`.**
  - `None` is asked only at the band and above. Below it, `None` is stikk's own bug: the seam returns an error naming
    it, and never runs prikk without the flag.
  - `Some(id)` is today's call.
- **`MergePlan::Read` gains `baseline: String`,** read from the document's `baseline_block_id` at
  `MERGE_PLAN_JSON_FROM_MINOR` and above. **The plan's own baseline is the one stikk shows** (FR-080).
- **The criss-cross prikk can't prove** (`refusal-v1`, id `merge-base-ambiguous`; exit 1) is read with
  `refusal_id_and_message`, as `trust_write` reads its ids. It becomes a variant of its own, `MergePlan::Ambiguous {
  message }`, carrying prikk's message whole. Any other refusal goes where it goes today.

**The core** (`merge.rs`).
- **`merge_plan_view` at 0.68 and above** asks with `None`, and reads no history for the baseline. The 200-block
  limit then plays no part in a merge.
- **Below 0.68**, `merge_baseline` and its reads stay exactly as they are.
- **`MergePlan::Ambiguous`** becomes `MergePlanRead::Declined`. The words are stikk's heading over prikk's message,
  and the way out is *"`prikk merge-plan --baseline-block <id>` takes one you choose yourself."* That's the same
  clause `MERGED_ALREADY` ends with, so make it one constant and use it in both places.
- **`merge_preview`'s check that the baseline didn't move** (`THE_BASELINE_MOVED`) compares against the plan's own
  baseline at every version.
- **The merge itself still passes `--baseline-block`,** with the baseline the reader saw. `Prikk::merge` keeps its
  signature.

**Tests:**
- **(seam)** at 0.68 and above, `merge-plan`'s argv has no `--baseline-block`. Below 0.68 it has one. And `merge`
  always gets the plan's baseline;
- **(seam)** `merge-base-ambiguous` read from a captured 0.68 document, and any other refusal left as it was;
- **(suite)** at 0.70, 0.68 and 0.67, in one test per case, each naming the version it ran at:

  | case | 0.70 | 0.68 | 0.67 |
  |---|---|---|---|
  | the first merge (M1) | offered, done | offered, done | offered, done |
  | a second merge from one branch (M5) | offered, done from the joined block | the same | declined, §3's sentence |
  | a criss-cross prikk proves (M7) | offered, done from the plan's baseline | declined, prikk's words | declined, stikk's finder |
  | **a criss-cross prikk can't prove** | declined, prikk's words | (as above) | (as above) |

  For the last row, **try to make one at 0.70** (several newest common blocks, none of them proving the merge). If you
  can't, say so, and the seam test stands for it. **Don't build prikk to make one.**
- **The run that fails it:** stikk's own finder at 0.68. The second merge is declined.

## 3. The sentence tells the truth (decision 3)

- **`MERGED_ALREADY`,** shown below 0.68 only, says exactly RFC 086 decision 3's words.
- **Its doc comment** loses *"prikk publishes no parent ids for stikk to follow"*, and says what's true: prikk reports
  a merge's parents in `log` since 0.57, and stikk finds no baseline across a merge below 0.68.
- **`LINEAGE_TRUNCATED` stays.**
- **FR-084's note** in `requirements.md`: from 0.68 prikk finds the baseline, and stikk shows the one prikk planned
  from. Below 0.68, stikk's narrow finder stays.
- **Grep `crates/` and `docs/`** for *"does not report which blocks"*, *"no parent ids"* and *"which block a merge
  joined"*, and record that nothing is left. A released version's record is left as it is.

## 4. A merge with nothing to adopt isn't offered (decision 7)

- **`MergePlan::Read` gains `right_operations: Option<u64>`,** from the document's `right.operation_count`. It's
  `None` below `MERGE_PLAN_JSON_FROM_MINOR`. Read it strictly: a missing field or a non-number at or above the band
  is a refusal of the document, as the reader's other fields are.
- **`merge_preview`:** at `Some(0)`, the card is blocked, before the outcome is looked at, with stikk's sentence:
  *"<from> holds nothing <into> lacks, so there is nothing to merge."* Use the two refs the card already shows,
  escaped as the card escapes them.
- **The *Merge plan* view is unchanged.** It shows prikk's plan, and from 0.69 prikk's own *"nothing to merge"*.
- **One rule, at `MERGE_PLAN_JSON_FROM_MINOR` and above.** Below it the card keeps today's Confirm.
- **Tests:**
  - **(core)** `Some(0)` blocks with the sentence; `Some(1)` and `None` don't;
  - **(suite)** a branch holding nothing new, and a branch already merged, at 0.70 and 0.67. No Confirm, and the
    sentence. **At 0.67, the already-merged branch is declined by §3's sentence first:** record which sentence each
    version gives, and why;
  - **the run that fails it:** the rule removed. The card offers Confirm, Confirm runs, and prikk refuses with *"no
    patches to adopt"*.

## 5. The remove card says it once (decision 4)

- **At 0.68 and above, `stays_trusted_as` isn't added** to the remove plan or to its result. Below 0.68, it's added
  as today.
- **Decided by the band** (`WRITERS_REFUSE_UNTRUSTED_HISTORY_FROM_MINOR` is 66, so don't reuse it): a constant of its
  own, `PRIKK_NAMES_THE_OTHER_ID_FROM_MINOR = 68`, or read `MERGE_FINDS_BASE_FROM_MINOR` if you can show the two are
  one fact. **They aren't, so expect the new constant.**
- **The consequence sentence is unchanged** at every version.
- **Tests:**
  - **(suite)** a repository holding one key under two ids, **made with the 0.67 binary,** then planned and removed
    with 0.70, 0.68 and 0.67. Record the card's words verbatim at each version, the plan and the result. prikk's note
    must appear once at 0.68 and 0.70, and stikk's notice only at 0.67;
  - **the run that fails it:** the notice at 0.68, which the test reads as the same fact twice.

## 6. One key, one id, and two races (decisions 5 and 6)

- **`already_trusted_as` stays the only check.** stikk doesn't read `also_adopted_as`.
- **(suite, 0.70 and 0.68)** for every key in a list, stikk's answer agrees with prikk's `also_adopted_as`. That
  includes the two-id repository made with 0.67.
- **The adopt race (0.70 and 0.68):** the key adopted elsewhere between stikk's preview and Confirm. The card shows
  prikk's refusal, `maintainer-key-bound-to-another-id`, whole, under `PRIKK_REFUSED_ADOPT`.
- **The remove race (0.70, 0.68 and 0.67):** the id removed elsewhere between the preview and Confirm. Record the
  result card's words at each version.
  - **If stikk's heading says a removal happened that prikk says it didn't make** (*"nothing to do: …"*), stop that
    item. Report it, with the words, and the architect amends decision 6. Don't fix it here.

## 7. stikk says what prikk leaves out (decision 8)

- **`WORKTREE_SKIPPED_FROM_MINOR = 70`** in `version.rs`, read in one place.
- **`WorktreeStatus` gains `skipped`,** read from the report at the band and above, and absent below it. At the band
  the array is required, and each entry's `path` and `detail` are required strings. **`kind` is carried as prikk's
  word and never matched on,** so a kind prikk adds later is shown, not refused.
- **Core puts the lines in both views it builds:** the Changes view, after the changes, and the commit card, after the
  changes it will record. The heading is stikk's, *"Left out by prikk"*, and each line is the path, escaped as paths
  are, and prikk's `detail`, verbatim. One builder feeds both, so the two front ends and the two places say it alike.
- **Measured at 0.70** (`m70.txt`): only a nested repository's own `.prikk` is skipped, and its other files stay
  changes. Your suite case shows both.
- **Tests:**
  - **(parser)** a report at 0.70 with a `skipped` entry of a kind stikk hasn't seen is read and shown; one with no
    `skipped` is refused; at 0.69 the field is not read;
  - **(suite, 0.70)** a repository made inside the worktree, alone and beside a real change: the Changes view and the
    commit card list it under the heading, in prikk's words, in both front ends' recorded state; after Confirm, the
    commit records only the change;
  - **(suite, 0.67)** the same worktree: record what stikk shows there, and don't change it;
  - **the run that fails it:** the lines removed from the builder. The test reads that as nothing said.

## 8. Gates, and the public API

- **All gates,** the rustdoc gate included (never exempted), `rfc_index` and the records' freshness. **The full set
  once before the push.**
- **The window suite in both fonts,** because §2, §4 and §7 change what the window says.
- **The suite at 0.70, 0.68 and 0.67, green,** with `suite.sh`'s own exit status shown.
- **`cargo public-api diff`** against 0.23.0 for every published crate, verbatim. **Name this handoff's rows** apart
  from 0.24.0's earlier ones. Expect:
  - `Prikk::merge_plan`'s signature;
  - `MergePlan::Read`'s two new fields, and `MergePlan::Ambiguous`;
  - `WorktreeStatus`'s `skipped`, and its entry type;
  - the new constants.
- **`CHANGELOG.md`:** RFC 086's *Changelog*, under `## Unreleased`. Every released version keeps its heading: `git
  diff` the file's `^## ` lines against `main`, and show the result.

## 9. Submit

`.git-exclude/review-request/086-prikk-0-69-rebaseline-a/review-request-v1.md`:
- §1's checksums, the suite at three ceilings before any change, the range grep, and the *"not used"* grep;
- §2's table, with every cell's evidence, and the seam tests;
- §3's sentence and the empty grep;
- §4's tests, and which sentence each version gives;
- §5's card words at three versions;
- §6's agreement and both races, with the remove race's words verbatim;
- §7's lines in both views at 0.70, and what 0.67 shows;
- every failing run, with its verdict from `fresh.sh`;
- the public-API rows of this handoff;
- what it cost the local machine.

**Commits pushed and CI green before you submit,** every job, read from the run's own conclusion. If your session
refuses a push, say so, and don't commit on top of it.

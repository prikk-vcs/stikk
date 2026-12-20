# RFC 086 — The prikk 0.68.0 and 0.69.0 re-baseline

**Status.** **Accepted by the project owner 2026-12-16,** with **Q1 answered A: a criss-cross is declined in
prikk's words** (*"Yes. Accepted."*; the recommendation was the architect's). Scheduled for 0.24.0.
[Handoff A](../handoffs/086-prikk-0-69-rebaseline/a-the-0-69-rebaseline-handoff-v1.md), issued 2026-12-20, is taken
after RFC 085's Handoff A v2 and before RFC 080's, which waits on RFC 085's approval. It had been planned after RFC
080's; it moved ahead because it waits on nothing.
**Amendment accepted by the project owner 2026-12-20** (*"Yes. Accepted."*; proposed by the architect the same day):
prikk 0.69.0 came out (letter 050) before this RFC's handoff was written, so the re-baseline covers it too, as RFC 084
covered 0.66 and 0.67. What changes:
- the ceiling goes to 0.69 (decision 1);
- a criss-cross now merges where prikk proves it (F6). Q1's answer still holds for one it can't prove;
- a merge with nothing to adopt is no longer offered (F7, decision 7). Letter 034 (sent 2026-12-20) asked
  how stikk can tell; prikk's letter 051 answered the same day, and decision 7 reads its answer.

The file was renamed from `086-prikk-0-68-rebaseline.md` with the amendment.
**Proposed 2026-12-16** by the architect, after prikk 0.68.0 (released 2026-12-16, letter 049). It was written in
`.git-exclude/reports/086-prikk-0-69-rebaseline/architect/` while the dev team's RFC 085 work held unpushed commits on
the shared `main`, and moved to `rfcs/accepted/` after they pushed.

**Read** against:
- prikk's letters 049 and 050 (`.git-exclude/upstream/prikk/receive/`);
- the architect's measurement, `.git-exclude/reports/086-prikk-0-69-rebaseline/architect/measure.sh`, run on the
  installed prikk 0.68.0 (`m68.txt`), then 0.69.0 (`m69.txt`), and the suite's `ceiling-0.67` (`m67.txt`), and
  `nothing-to-adopt.sh` at 0.67 and 0.69 (`nothing-to-adopt.txt`), in scratch repositories with their own `HOME`;
- stikk's code on `main` at `e97b1b8`.

**Tracks:**
- RFC 063's re-baseline rule;
- RFC 047 (merge) and FR-080 and FR-084;
- RFC 084 decisions 4 and 5 (the remove card; one key, one id).

**Touches:**
- `stikk-prikk`: the ceiling, one band constant and `merge_plan`;
- `stikk-core`: `merge.rs`, and the remove card in `trust.rs`;
- the range statements, `requirements.md`'s FR-084, `CHANGELOG.md` and `ROADMAP.md`.

## Summary

**prikk 0.68 finds a merge's baseline itself. stikk will use it,** and so will offer the merge it declines today:
the second merge from a branch that has merged before.

The rest of 0.68 asks little of stikk:
- prikk now refuses one key under a second id, which stikk already refuses;
- prikk's remove plan now says, in its own words, what stikk's notice says;
- four more changes don't reach stikk.

**And a correction.** stikk's sentence for the merge it declines says prikk doesn't report which blocks a merge
joined. **It does, and has since 0.57.** The roadmap repeats the claim, on the architect's approval, unmeasured.

## Findings

### F1 — prikk 0.68 finds the baseline, and names it

Measured (`m68.txt`, M1 to M6):
- **`merge-plan` without `--baseline-block`:**
  - exits 0;
  - its JSON's `baseline_block_id` names the block it chose;
  - its text says *"baseline block: <id>, the newest block both branches reach"*.

  0.67 exits 2: *"merge-plan requires --baseline-block"*.
- **With the flag given, the plan names the baseline it was given.** M2's plan is M1's.
- **A second merge from one branch** (b1 merged into main; then a block on each):
  - prikk chose C, the block the first merge joined. That is the right base;
  - the plan was confluent, and `merge` without the flag merged from the same C.
- **A criss-cross** (two branches, each having merged the other's head): `merge-plan` exits 1 with `refusal-v1`
  `merge-base-ambiguous`, naming both blocks. *"Either is accepted as the baseline, so prikk does not pick one."*
  **0.69 changes this (F6).**

### F2 — stikk declines what prikk now plans, and its sentence is false

- **stikk finds the baseline itself** (`merge.rs:86`, `merge_baseline`). It reads 200 blocks of each lineage and
  takes the latest block both list. **It declines when a merge sits above that block on either side** (decision 3 of
  RFC 047), and when the 200 blocks hold no shared one.
- **The sentence it declines with** (`MERGED_ALREADY`, `merge.rs:58`) says *"prikk does not report which blocks a merge
  joined"*.
  - **That's false at 0.67 and 0.68, measured** (M3, M4). `log --format json` gives a merge block's
    `parent_block_ids`, both of them, and `merge` prints *"adopted target block: <id>"*. `parent_block_ids` has been in
    `log` since 0.57 (`undo.rs:31` says so).
  - The doc comment above the sentence repeats it (*"prikk publishes no parent ids"*). So does the roadmap's
    prikk-side row *"which block a merge joined"*: RFC 084 Handoff A's finding 4, which the architect agreed to
    without measuring.

### F3 — One key under a second id: prikk refuses it too

- **0.68 refuses** `trust maintainer add` of a public key another id holds: exit 1, `refusal-v1`
  `maintainer-key-bound-to-another-id` (T1). 0.67 adopted it.
- **stikk already refuses** before prikk is asked (RFC 084 decision 5, `already_trusted_as`). It reads the list's
  public keys, which answers at every version. **prikk's refusal reaches a reader only in a race:** the key adopted
  elsewhere between stikk's preview and Confirm.
- **`trust-list-v1` gains `also_adopted_as`,** always present at 0.68 (T2). stikk compares public keys itself.

### F4 — The remove card would say one thing twice

- **For a repository that holds one key under two ids** (only one made before 0.68 can), prikk 0.68's plan and result
  add *"note: the key of <id> is also adopted as <other>: removing <id> ends only that id, and the key still seals,
  and what it signs counts, as <other>"*, and a *to stop it:* line (letter 049 §2; not in the architect's run, which
  0.68 refused to set up).
- **stikk's card prints prikk's lines whole** (`ER-02`), **and adds its own notice** (`stays_trusted_as`,
  `trust.rs:659`): *"This key is also trusted here as <other id>, and stays trusted …"*. **At 0.68 the reader would
  read the same fact twice, in two wordings.**
- **The card's consequence sentence** (RFC 084 decision 5, amended) is stikk's own line for every removal. It isn't
  the duplicate.

### F5 — What doesn't reach stikk

- **`remove` of an id that isn't adopted** says *"nothing to do: …"* at 0.68 (*"maintainer key was not trusted"* at
  0.67), exit 0 on both (T3). **A retired id isn't in `trust maintainer list`** at either version (T4), so stikk never
  offers to remove it. **One path is left:** an id removed elsewhere between the preview and Confirm. Whether stikk's
  result then claims a removal prikk says it didn't make hasn't been measured.
- **`doctor`'s new warning:** stikk doesn't run `doctor`.
- **`verify` beside a trust change** (letter 049 §3): 0 of 469 at 0.67, already.
- **A received signature's `created_at`** (§6): stikk doesn't run `sync accept`, and names no such refusal.
- **No format step, no new command, no new schema** (letter 049).

### F6 — prikk 0.69 merges a criss-cross it can prove (amendment)

Measured (`m69.txt`, M6 and M7):
- **The plan exits 0.** Its text says *"baseline block: <G>, one of 2 newest blocks both branches reach: the merge is
  proven from this one (1 tried, in block id order)"*, and *"shared patches: 1, … applied once"*. Its JSON keeps its
  schema: `baseline_block_id` is the block the proof started from.
- **`merge` with the plan's baseline given, as stikk passes it, made the same block** (`d7a255e2…`) as `merge` without
  the flag, from a copy of the same repository. `verify` exits 0 after both.
- **`merge-base-ambiguous` now means** several newest common blocks, and the merge proven from none of those tried. It
  names no block any more (letter 050 §1, *from our CHANGELOG*; not measured here).

### F7 — A merge with nothing to adopt is offered, then refused (amendment)

Measured (`nothing-to-adopt.txt`, at 0.67 and 0.69; `m69.txt`, M8):
- **Where the right side holds no patch the left lacks,** the plan is `confluent`, with `action` `review-then-merge`.
  At 0.69 its `action_message` says *"nothing to merge: …"*; at 0.67 it says *"review the evidence, then run 'prikk
  merge' to execute"*.
- **`merge` then refuses:** exit 1, *"precondition not met: heads/b1 has no patches to adopt since baseline <id>"*.
- **stikk offers Confirm on a `confluent` plan,** so this is the *offered, then refused* shape. It's older than this
  RFC: stikk reaches it today with a branch that holds nothing new. From 0.68 it reaches it after a merge too, the
  case decision 2 opens. And at 0.69 the card would say *"nothing to merge"* above a Confirm.
- **The plan's JSON gave `right.operation_count` 0 in each such case** (M6's plan and M8), and 1 or more where there
  was something to adopt. **Whether 0 means exactly *nothing to adopt* is prikk's to say,** and letter 034 asked.
  **Letter 051: it does.** prikk had offered to add an `action` id, `nothing-to-adopt`, in 0.70 (letter 050 §2).

## Decisions

### 1. The ceiling to 0.69 (amended)

- `VALIDATED_MAX_MINOR` from 67 to 69 (`stikk-prikk/src/version.rs:302`).
- `ceiling-0.68` and `ceiling-0.69` from prikk's published Linux archives, each checked against its `.sha256`.
- The suite at 0.69, 0.68 and 0.67. Every live range statement says *"validated through 0.69.0"*, by RFC 063's rule.
  A released version's record isn't touched.
- **What 0.69 changes that stikk doesn't use** (letter 050), recorded and not acted on:
  - format 11 is made only on request, and `trust-list-v1` `chain[].action` can say `move-earlier` there. stikk reads
    no chain;
  - `doctor`'s sentences, which stikk shows only in prikk's words;
  - `setup` and a closed standard output: stikk runs no `setup` and no `sync`.

### 2. From 0.68, prikk finds the baseline

- **A band constant, `MERGE_FINDS_BASE_FROM_MINOR = 68`,** read in one place.
- **At 0.68 and above, `merge_plan_view` asks prikk for the plan without `--baseline-block`,** and reads the baseline
  from the plan's `baseline_block_id`.
  - **No history read for the baseline,** so the 200-block limit no longer applies to a merge.
  - **The baseline shown is the one prikk planned from** (FR-080), as now.
- **The merge passes `--baseline-block` with the plan's baseline,** as today. The write is exactly the plan the reader
  confirmed. If a branch moved in between, prikk refuses, as it does today.
- **A criss-cross prikk can prove** is planned and offered like any other merge from 0.69 (F6). **One it can't**
  (`merge-base-ambiguous`) is declined in prikk's words, under stikk's heading, with no Confirm, per Q1.
- **Below 0.68, stikk's finder stays as it is.** No reader uses an older prikk (owner, *no users yet*), so stikk
  doesn't learn to follow `parent_block_ids` there.

### 3. The sentence tells the truth

**`MERGED_ALREADY`, shown below 0.68 only, becomes:** *"one of these branches has already merged, and stikk finds a
baseline after a merge only with prikk 0.68 or later. It will not guess one, because the wrong one makes prikk's plan
wrong. `prikk merge-plan --baseline-block <id>` takes one you choose yourself."*
- The doc comment above it loses *"prikk publishes no parent ids"*.
- `LINEAGE_TRUNCATED` is shown below 0.68 only, so it stays as it is.
- **FR-084's note** says that from 0.68 prikk finds the baseline, and stikk shows it.
- **The roadmap's prikk-side row *"which block a merge joined"* is removed,** with the reason: the block was always
  reported, and from 0.68 prikk finds the base itself.

### 4. The remove card says it once

- **At 0.68 and above, stikk's notice (`stays_trusted_as`) is not added** to the plan or to the result. prikk's lines
  say it, in the card.
- **Below 0.68 it stays.** 0.67's plan says nothing about the other id.
- **Decided by the band, not by reading prikk's words for a note.**
- The consequence sentence is unchanged at every version.

### 5. One key, one id: stikk's check stays the only one

- **`already_trusted_as` stays.** It answers at every version, so it's the one place that decides. stikk doesn't read
  `also_adopted_as`.
- **At 0.68, a test shows the two agree:** for each key in a list, stikk's answer and prikk's `also_adopted_as`.
- **The race** (the key adopted elsewhere between preview and Confirm) shows prikk's refusal, whole, under
  `PRIKK_REFUSED_ADOPT`. It's measured at 0.68.

### 6. Measured, and changed only if wrong

**An id removed elsewhere between the preview and Confirm,** at 0.67 and 0.68: the result card's words. **If stikk's
heading claims a removal that prikk says it didn't make,** the handoff reports it, and the architect amends this
decision.

### 7. A merge with nothing to adopt isn't offered (amendment)

- **The card shows the plan and prikk's sentence, with no Confirm,** and stikk says why in its own words: *"<from>
  holds nothing <into> lacks, so there is nothing to merge."*
- **stikk reads `right.operation_count` 0 as *nothing to adopt*,** from the plan's JSON, never from the sentence.
  prikk answered on 2026-12-20 (letter 051): it means exactly what `merge` refuses as *no patches to adopt*, at every
  version with `merge-plan-v1` (0.60 to 0.69). A patch always holds at least one operation, and at 0.69 the patches
  both sides hold are not counted. prikk writes the promise into its `json.md` and pins it with a test in 0.70, and
  adds no `nothing-to-adopt` value.
- **One rule, from `MERGE_PLAN_JSON_FROM_MINOR` (0.60) up.** Below 0.60 the plan is text only, and stikk reads one
  line of it (RFC 047). There the card keeps today's Confirm and prikk's refusal: no reader uses that prikk (owner,
  *no users yet*).
- **A seal on the right branch between the plan and Confirm can still change the answer,** as with any plan. prikk
  then refuses in its own words, as it does today.

## Q1 — A criss-cross: prikk names two baselines

prikk refuses to pick between two blocks, and says either is accepted. *(At 0.68. From 0.69 prikk merges the one it can
prove, and refuses, naming no block, only where it proves none (F6). The answer holds for that refusal.)*
- **A. Decline, in prikk's words (recommended).** The card shows prikk's refusal, which names both blocks, and stikk's
  way out names `prikk merge-plan --baseline-block <id>`. A reader who knows which history they mean has the command.
  One who doesn't can't learn it from two hashes.
- **B. Offer the two blocks as a choice,** each with its plan. That means two plans for the reader to compare, chosen
  between ids prikk itself calls equal. It's more to read, for a case a reader rarely meets.

**A is recommended:** it adds nothing a reader must judge without the means to judge it. **Answered A by the owner,
2026-12-16.**

## What this RFC does not do

- **No baseline-finding below 0.68,** and no use of `parent_block_ids` there.
- **No undoing a merge** (RFC 058's deferral stands).
- **No `doctor`.**
- **No letter of its own.** Letter 049 needed no answer. Letter 050 asks two questions, and letter 034 answers them
  and asks F7's.

## Evidence plan

**One handoff, after acceptance.** The suite at 0.69, 0.68 and 0.67, and:
- **Decision 2:**
  - **(seam)** the argv at 0.68 has no `--baseline-block` on `merge-plan`, and `merge` gets the plan's baseline;
  - **(suite)** the first merge, the second merge from one branch (offered and done, from the block the first merge
    joined), and the criss-cross (declined at 0.68; offered and done at 0.69, from the plan's baseline);
  - **(suite, at 0.67)** the same three: the first offered, the second and the criss-cross declined with stikk's
    sentence;
  - **the run that fails it:** stikk's finder at 0.68 declines the second merge.
- **Decision 3:** the sentence, and FR-084's note.
- **Decision 4:**
  - a two-id repository made with the 0.67 binary, then planned and removed with 0.68 and with 0.67. The card's
    words, verbatim, in both;
  - **the run that fails it:** the notice at 0.68, read as a duplicate.
- **Decision 5:** the agreement test, and the race at 0.68.
- **Decision 6:** the race, at both versions.
- **Decision 7:**
  - **(suite)** a branch holding nothing new, and a branch already merged, at 0.69 and 0.67: no Confirm, and the
    sentence;
  - **the run that fails it:** the card with the rule removed offers Confirm, and prikk refuses.
- **`cargo public-api`:** the new band constant, if it's public.

## Changelog

**For 0.24.0:**
- **with prikk 0.68, stikk offers a second merge from a branch that has merged before:** prikk finds the baseline,
  and stikk shows it;
- **the remove card no longer says twice that a key stays trusted under its other id,** with prikk 0.68;
- **with prikk 0.69, a merge between two branches that each merged the other is offered,** where prikk proves it;
- **a merge with nothing to bring in is no longer offered:** the card says there is nothing to merge;
- **validated through prikk 0.69.0.**

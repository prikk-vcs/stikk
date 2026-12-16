# RFC 086 — The prikk 0.68.0 re-baseline

**Status.** **Accepted by the project owner 2026-12-16,** with **Q1 answered A: a criss-cross is declined in
prikk's words** (*"Yes. Accepted."*; the recommendation was the architect's). Scheduled for 0.24.0; **its handoff
follows RFC 080's,** so the dev team has one at a time.
**Proposed 2026-12-16** by the architect, after prikk 0.68.0 (released 2026-12-16, letter 049). It was written in
`.git-exclude/reports/086-prikk-0-68-rebaseline/architect/` while the dev team's RFC 085 work held unpushed commits on
the shared `main`, and moved to `rfcs/accepted/` after they pushed.

**Read** against:
- prikk's letter 049 (`.git-exclude/upstream/prikk/receive/049-0-68-0-is-out-one-key-one-id-and-a-merge-finds-its-base.md`);
- the architect's measurement, `.git-exclude/reports/086-prikk-0-68-rebaseline/architect/measure.sh`, run on the
  installed prikk 0.68.0 (`m68.txt`) and the suite's `ceiling-0.67` (`m67.txt`), in scratch repositories with their
  own `HOME`;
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

## Decisions

### 1. The ceiling to 0.68

- `VALIDATED_MAX_MINOR` from 67 to 68 (`stikk-prikk/src/version.rs:302`).
- `ceiling-0.68` from prikk's published Linux archive, checked against its `.sha256`.
- The suite at 0.68 and 0.67. Every live range statement says *"validated through 0.68.0"*, by RFC 063's rule. A
  released version's record isn't touched.

### 2. From 0.68, prikk finds the baseline

- **A band constant, `MERGE_FINDS_BASE_FROM_MINOR = 68`,** read in one place.
- **At 0.68 and above, `merge_plan_view` asks prikk for the plan without `--baseline-block`,** and reads the baseline
  from the plan's `baseline_block_id`.
  - **No history read for the baseline,** so the 200-block limit no longer applies to a merge.
  - **The baseline shown is the one prikk planned from** (FR-080), as now.
- **The merge passes `--baseline-block` with the plan's baseline,** as today. The write is exactly the plan the reader
  confirmed. If a branch moved in between, prikk refuses, as it does today.
- **A criss-cross** (`merge-base-ambiguous`) is declined in prikk's words, under stikk's heading, with no Confirm,
  per Q1.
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

## Q1 — A criss-cross: prikk names two baselines

prikk refuses to pick between two blocks, and says either is accepted.
- **A. Decline, in prikk's words (recommended).** The card shows prikk's refusal, which names both blocks, and stikk's
  way out names `prikk merge-plan --baseline-block <id>`. A reader who knows which history they mean has the command.
  One who doesn't can't learn it from two hashes.
- **B. Offer the two blocks as a choice,** each with its plan. That means two plans for the reader to compare, chosen
  between ids prikk itself calls equal. It's more to read, for a case a reader rarely meets.

**A is recommended:** it adds nothing a reader must judge without the means to judge it. **Answered A by the owner, 2026-12-16.**

## What this RFC does not do

- **No baseline-finding below 0.68,** and no use of `parent_block_ids` there.
- **No undoing a merge** (RFC 058's deferral stands).
- **No `doctor`.**
- **No letter.** Letter 049 says *"No answer is due"*, and nothing here needs one.

## Evidence plan

**One handoff, after acceptance.** The suite at 0.68 and 0.67, and:
- **Decision 2:**
  - **(seam)** the argv at 0.68 has no `--baseline-block` on `merge-plan`, and `merge` gets the plan's baseline;
  - **(suite)** the first merge, the second merge from one branch (offered and done, from the block the first merge
    joined), and the criss-cross (declined), at 0.68;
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
- **`cargo public-api`:** the new band constant, if it's public.

## Changelog

**For 0.24.0:**
- **with prikk 0.68, stikk offers a second merge from a branch that has merged before:** prikk finds the baseline,
  and stikk shows it;
- **the remove card no longer says twice that a key stays trusted under its other id,** with prikk 0.68;
- **validated through prikk 0.68.0.**

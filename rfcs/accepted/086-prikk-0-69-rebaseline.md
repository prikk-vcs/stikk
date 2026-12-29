# RFC 086 — The prikk 0.68.0 to 0.70.0 re-baseline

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
**Second amendment accepted by the project owner 2026-12-24** (*"Yes. Accepted."*; proposed by the architect the
same day): prikk 0.70.0 came out (letter 052) before the dev team took
Handoff A, so the re-baseline covers it too. What changes:
- the ceiling goes to 0.70, and the suite runs at 0.70, 0.68 and 0.67 (decision 1). **Every case this RFC measured at
  0.69 gives the same answer at 0.70** (`m70-merge.txt`, `nothing-to-adopt-070.txt`);
- a nested repository's own store is left out of a commit by prikk, and stikk says so (F8, decision 8);
- what else 0.70 changes doesn't reach stikk (F9).

**[Handoff A v2](../handoffs/086-prikk-0-69-rebaseline/a-the-0-69-rebaseline-handoff-v2.md), issued 2026-12-24,
replaces v1,** which was never taken. The file names keep `0-69`, so the links, the handoff's folder and
the review folder it names stay as they are.
**Third amendment accepted by the project owner 2026-12-26** (*"Yes. Accepted."*; proposed by the architect the
same day). Handoff A measured the race decision 6 asked about, and
stikk's card is wrong in it at every version (F10). What changes:
- **at Confirm, a trust write re-reads the trusted keys,** and is stale if they aren't the ones its card showed
  (decision 6). prikk is not run, and nothing is written;
- **the result's heading says what stikk's own reads show:** *Trust changed* or *Trust unchanged* (decision 6);
- **an adopt that added nothing doesn't say "Adopted"** (decision 6);
- decision 5's race is caught by the same check, before prikk is asked.

**Handoff A was approved 2026-12-26** (review result v2). **[Handoff B](../handoffs/086-prikk-0-69-rebaseline/b-trust-writes-confirmed-against-the-keys-handoff-v1.md)**, issued the same day,
makes the third amendment's change. It's taken after RFC 085's Handoff A v2. **Handoff B v3 was approved 2026-12-29**
(`7d4abe9..b727abc`).
**Proposed 2026-12-16** by the architect, after prikk 0.68.0 (released 2026-12-16, letter 049). It was written in
`.git-exclude/reports/086-prikk-0-69-rebaseline/architect/` while the dev team's RFC 085 work held unpushed commits on
the shared `main`, and moved to `rfcs/accepted/` after they pushed.

**Read** against:
- prikk's letters 049 and 050 (`.git-exclude/upstream/prikk/receive/`);
- the architect's measurement, `.git-exclude/reports/086-prikk-0-69-rebaseline/architect/measure.sh`, run on the
  installed prikk 0.68.0 (`m68.txt`), then 0.69.0 (`m69.txt`), and the suite's `ceiling-0.67` (`m67.txt`), and
  `nothing-to-adopt.sh` at 0.67 and 0.69 (`nothing-to-adopt.txt`), in scratch repositories with their own `HOME`;
- for the second amendment, prikk's letter 052, and on the installed prikk 0.70.0: `measure.sh` again
  (`m70-merge.txt`), `nothing-to-adopt.sh` (`nothing-to-adopt-070.txt`), and `m70.sh` (`m70.txt`);
- stikk's code on `main` at `e97b1b8`;
- for the third amendment:
  - Handoff A's record of the race at 0.70, 0.68 and 0.67 (its review request v1, F1, and the suite's
    `RFC 086 §6 RECORD` lines);
  - `m70-trust.sh` (`m70-trust.txt`) on the installed prikk 0.70.0;
  - stikk's code at `aee9943`.

**Tracks:**
- RFC 063's re-baseline rule;
- RFC 047 (merge) and FR-080 and FR-084;
- RFC 084 decisions 4 and 5 (the remove card; one key, one id).

**Touches:**
- `stikk-prikk`: the ceiling, one band constant and `merge_plan`;
- `stikk-core`: `merge.rs`, and the remove card in `trust.rs`;
- the range statements, `requirements.md`'s FR-084, `CHANGELOG.md` and `ROADMAP.md`;
- for the third amendment: `stikk-model`'s `StaleCause`, `stikk-core`'s trust confirmations and `present.rs`, and
  `stikk-app`'s result-card title.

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
  result then claims a removal prikk says it didn't make hadn't been measured. *(Handoff A measured it: it does, F10.)*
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

### F8 — prikk 0.70 leaves a nested repository's store out of a commit (second amendment)

Measured (`m70.txt`, W1 to W3):
- **A worktree holding `sub/.prikk/`** (a repository made inside this one) **is clean at 0.70:** `worktree-status`
  exits 0, `clean` is `true`, and `changes` is empty. **A new array, `skipped`,** names it: `path` `sub/.prikk`,
  `kind` `nested-repository`, and `detail` *"a nested repository's own `.prikk`: it is not part of this repository,
  and commit never reads it"*.
- **Beside a real change, `skipped` stays,** and `commit --from-worktree` records only the change.
- **Only the store is skipped.** The nested repository's other files are this repository's files, as before.
- **At 0.69, prikk listed the store as changes** (letter 052 §1; not measured here, for no 0.69 binary is left on this
  machine). stikk's Commit there would have offered to record it. No reader uses that prikk (owner, *no users yet*).
- **stikk reads `clean`, `changes` and `refused_count`, and not `skipped`** (`parse_json.rs`, `worktree_status`). So at
  0.70 a reader who made a repository inside another sees nothing at all about it, and can't tell whether stikk saw it.

### F9 — What else 0.70 changes doesn't reach stikk (second amendment)

Read against stikk's code, and measured where stikk runs the command (`m70.txt`, B):
- **`show`'s author line gains a key** (letter 052 §1). stikk runs `show` only with `--format json`
  (`cli_backend.rs:982`), and reads no `author` object from any report.
- **`bundle import --adopt` moves a branch.** stikk passes no `--adopt`. Its plain preview and import at 0.70 land the
  bundle as `remotes/heads/main` with `adopted` `false`, as at 0.69 (B1).
- **A `--with-ref-log` bundle** previews and imports through stikk's path in the same shape, with the same answer
  (B2). Its `manifest.scope` and record counts are new fields, and stikk reads none of them. stikk never makes one.
- **A damaged bundle is refused before anything is written.** `bundle preview` lists `admission-refused` in
  `import_refusals[]`. **stikk already declines any import whose list isn't empty,** with prikk's messages, and keys on
  no id (`bundle.rs:573`). The import's own `refusal: "refused"` reaches a reader only in a race. prikk means to give
  the two one id in 0.71, and that needs nothing of stikk.
- **New values in open sets** (`author.outcome` `unreadable`; `verify`'s `ways_out[].kind`): stikk reads neither.
- **`archive import`'s `already_here`,** **`trust author list`,** and a closed standard error: stikk runs none of
  them.

### F10 — A trust write that changed nothing is headed *Trust changed* (third amendment)

- **Handoff A measured decision 6's race** at 0.70, 0.68 and 0.67: an id removed in another process between the card
  and Confirm. stikk runs the removal, prikk writes nothing, and the card is headed *" Trust changed "*
  (`stikk-app/src/overlay.rs:581`, one title for every outcome) over prikk's only line:
  - 0.70 and 0.68: *"nothing to do: doomed is not adopted any more (it was removed)"*;
  - 0.67: *"maintainer key was not trusted: doomed"*.

  The heading contradicts the line under it. The card also adds *"Open Verify to see what it says now."*, which points
  at a change this confirmation didn't make.
- **The cause is that nothing at Confirm reads the trusted keys.** `confirm` and `execute` compare the change token,
  which covers branches, tags, the queue and the current branch (`cli_backend.rs:1023`), not trust. Commit has the
  same kind of gap for the worktree, and RFC 030 closed it there: commit's confirmation re-reads the worktree and is
  stale with `StaleCause::Worktree` when it no longer matches the card (`commit.rs:625`). A trust write has no such
  check.
- **The same gap lets an adopt race through** (decision 5): the key adopted elsewhere between the card and Confirm.
  - Under another id (0.68 and later), prikk refuses, and the reader sees prikk's refusal.
  - Under the same id, prikk exits 0 with `newly_added` `false` and changes nothing (`m70-trust.txt` T5). stikk's
    result then says *"Adopted third. This repository now trusts 2 maintainer keys."* (`adopted_line`,
    `trust.rs:1458`) under *Trust changed*. Both are untrue of this confirmation. The card blocks that case before
    Confirm (`ALREADY_TRUSTED`), so only the race reaches it.
- **What prikk 0.70 does when nothing changes** (`m70-trust.txt`):
  - a second `remove` of an id, and a `remove` of an id never adopted, exit 0 with *"nothing to do: …"*, and the key
    list and `trust_tip` are unchanged (T3, T4);
  - a second `add` of the same key under the same id exits 0 with `newly_added` `false`, and nothing changes (T5);
  - every write that changes trust changes the key list stikk reads (`keys[]`). A retired key leaves it (T6).
- **`trust maintainer remove` has no `--format json`** at 0.70, so prikk gives no id-level answer for whether a
  removal happened. Its words aren't stikk's to read (`C-T2b`).

## Decisions

### 1. The ceiling to 0.70 (amended twice)

- `VALIDATED_MAX_MINOR` from 67 to 70 (`stikk-prikk/src/version.rs:302`).
- `ceiling-0.68` and `ceiling-0.70` from prikk's published Linux archives, each checked against its `.sha256`.
- **The suite at 0.70, 0.68 and 0.67:** the ceiling, the first version where prikk finds the baseline, and the last
  where stikk's finder runs. **0.69 isn't run:** every case this RFC reads from 0.69 answers the same at 0.70.
  Every live range statement says *"validated through 0.70.0"*, by RFC 063's rule.
  A released version's record isn't touched.
- **What 0.69 changes that stikk doesn't use** (letter 050), recorded and not acted on:
  - format 11 is made only on request, and `trust-list-v1` `chain[].action` can say `move-earlier` there. stikk reads
    no chain;
  - `doctor`'s sentences, which stikk shows only in prikk's words;
  - `setup` and a closed standard output: stikk runs no `setup` and no `sync`.
- **What 0.70 changes that stikk doesn't use** (F9), recorded and not acted on.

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
- **The race** (the key adopted elsewhere between preview and Confirm) **is stale at Confirm** (decision 6, third
  amendment), and prikk isn't asked. prikk's refusal, whole, under `PRIKK_REFUSED_ADOPT`, stays for the instant
  between stikk's read and prikk's write. *(It was shown for the whole race until the third amendment. Measured at
  0.68.)*

### 6. A trust write is confirmed against the keys its card showed (third amendment)

*It was "measured, and changed only if wrong": if stikk's heading claimed a removal that prikk said it didn't make, the
handoff reported it, and the architect amended this decision. Handoff A measured it, and it was wrong (F10).*

**1. At Confirm, stikk re-reads the trusted keys.** It does so inside `execute`, just before the write, as commit
re-reads the worktree (RFC 030).
- It compares them with the list the card was built from: each key's id, public key and prikk's defect, in prikk's
  order (`TrustedKeys`, as stikk reads it).
- **If they differ, the confirmation is stale,** with a new cause, `StaleCause::Trust`. prikk isn't run, nothing is
  written, and stikk says so in its own words:
  - headline: *": the trusted keys changed since this was last previewed."*
  - explanation: *"The keys this repository trusts aren't the ones this preview listed: a key was adopted, removed or
    retired since. Nothing was written. Previewing again shows what this change would do now, which is the only safe
    way forward."*
- **For both trust writes,** adopt and remove.
- **The same read gives a removal its key's public key.** It replaces the separate read before the write, whose
  failure is ignored today. **If the read fails, nothing is written,** as with commit's worktree read.
- **`trust_tip` isn't read.** The key list is what the card was built from, and every write measured changes it
  (F10). A field read is a field stikk must keep reading.

**2. The result's heading says what stikk's own reads show,** never what prikk's words say.
- core compares the list read in point 1 with the list it already re-reads after the write:
  - **different:** *" Trust changed "*;
  - **equal:** *" Trust unchanged "*.
- **Decided in core,** as a field of `TrustWriteResult`, with one title in `stikk-app` that both front ends draw.
- **When nothing changed, stikk adds nothing of its own:** no *"Open Verify …"* pointer, since there is nothing new for
  Verify to show, and no notice. prikk's lines are shown whole, as always.
- **The heading describes the list, not who changed it.** After point 1, *Trust unchanged* is reached only if prikk
  writes nothing. A change by someone else in the instant between stikk's read and prikk's write would show as
  *Trust changed*, and that is still true of the list.

**3. An adopt that added nothing says so.** prikk's `newly_added` (adopt's JSON, from 0.56) decides the line:
- `true`: *"Adopted <id>. This repository now trusts <n> maintainer keys."* (as today);
- `false`: *"<id> was already adopted. This repository trusts <n> maintainer keys."*

It's a field, not prikk's words. With point 2, the card's heading and its line agree.

**What this doesn't change:**
- the cards before Confirm, and what they block;
- prikk's lines, shown whole on every result;
- the change token, which still covers branches, tags, the queue and the current branch. A trust check there would cost
  a spawn on every token, for a fact only a trust write needs.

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

### 8. stikk says what prikk leaves out (second amendment)

- **From 0.70, stikk reads `skipped`,** with a band constant of its own, `WORKTREE_SKIPPED_FROM_MINOR = 70`. At the
  band it's required, and each entry's `path` and `detail` are required strings. `kind` is carried as prikk's word and
  never branched on, so a kind prikk adds later is shown, not refused.
- **The Changes view shows each entry** after the changes, under stikk's heading *"Left out by prikk"*, as the path and
  prikk's `detail`, verbatim (`ER-02`). **The commit card shows the same lines,** from the same read, so a reader who
  confirms a commit sees what it won't record.
- **Decided in core,** so both front ends show it alike. Nothing is offered on these lines: they aren't stikk's to act
  on.
- **Below 0.70, nothing changes.** No reader uses that prikk.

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

**Handoff A, after acceptance, and Handoff B for the third amendment, after A is approved.** The suite at 0.70, 0.68
and 0.67, and:
- **Decision 2:**
  - **(seam)** the argv at 0.68 has no `--baseline-block` on `merge-plan`, and `merge` gets the plan's baseline;
  - **(suite)** the first merge, the second merge from one branch (offered and done, from the block the first merge
    joined), and the criss-cross (declined at 0.68; offered and done at 0.70, from the plan's baseline);
  - **(suite, at 0.67)** the same three: the first offered, the second and the criss-cross declined with stikk's
    sentence;
  - **the run that fails it:** stikk's finder at 0.68 declines the second merge.
- **Decision 3:** the sentence, and FR-084's note.
- **Decision 4:**
  - a two-id repository made with the 0.67 binary, then planned and removed with 0.68 and with 0.67. The card's
    words, verbatim, in both;
  - **the run that fails it:** the notice at 0.68, read as a duplicate.
- **Decision 5:** the agreement test, and the race at 0.68 (A). In B, that race leg expects stale, not prikk's
  refusal.
- **Decision 6** (A measured the race at 0.70, 0.68 and 0.67; B makes the change):
  - **(suite, 0.70 and 0.67)** the id removed in another process between the card and Confirm: stale, with the trust
    cause and stikk's words, and the key list after Confirm is what the other process left;
  - **(suite, 0.70)** the key adopted in another process between the card and Confirm, under the same id and under
    another id: stale both times;
  - **(core, scripted backend)** a list that changed between the card and Confirm: stale, and **no write asked of the
    backend**, which is where "prikk isn't run" is proved. A write after which the list is equal: *" Trust unchanged "*,
    with no Verify pointer. One after which it differs: *" Trust changed "*. An adopt with `newly_added` `false`:
    point 3's line. A key-list read that fails before the write: the error, and no write asked of the backend;
  - **(both front ends)** the *" Trust unchanged "* card in the golden frames and in the window's theme-by-size rules;
  - **the run that fails it:** point 1 removed, so the race reaches prikk and the card reads *" Trust changed "* over
    *"nothing to do: …"*. That is F10's own record.
- **Decision 7:**
  - **(suite)** a branch holding nothing new, and a branch already merged, at 0.70 and 0.67: no Confirm, and the
    sentence;
  - **the run that fails it:** the card with the rule removed offers Confirm, and prikk refuses.
- **Decision 8:**
  - **(suite, 0.70)** a repository made inside the worktree: the Changes view and the commit card list it under the
    heading, with prikk's words; beside a real change, the commit records only the change;
  - **(parser)** a `skipped` entry with a kind stikk hasn't seen is shown; a missing `skipped` at 0.70 refuses the
    report;
  - **the run that fails it:** the lines removed from the view, which the test reads as nothing said.
- **`cargo public-api`:** the new band constants, if they're public. In B, `StaleCause::Trust` and the new field
  of `TrustWriteResult`: Breaking rows if `cargo public-api diff` says so.

## Changelog

**For 0.24.0:**
- **with prikk 0.68, stikk offers a second merge from a branch that has merged before:** prikk finds the baseline,
  and stikk shows it;
- **the remove card no longer says twice that a key stays trusted under its other id,** with prikk 0.68;
- **with prikk 0.69, a merge between two branches that each merged the other is offered,** where prikk proves it;
- **a merge with nothing to bring in is no longer offered:** the card says there is nothing to merge;
- **when prikk 0.70 leaves a repository made inside another out of a commit,** the changes and the commit card say so;
- **a trust change is confirmed against the keys its card showed:** if they changed since, nothing is written and
  stikk says so. The result says *Trust unchanged* when nothing changed;
- **validated through prikk 0.70.0.**

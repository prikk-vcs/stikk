# Handoff A — RFC 079: measure, survey, and Merge over a stopped run (v1)

**Companion to:** [RFC 079](../../accepted/079-the-desktop-app-writes.md), accepted 2026-12-05 with Q1 answered A.
**Issued** 2026-12-05.

> **What this is.** The groundwork before any writing card is drawn:
> - F3's measurement, and decision 2, which holds between the handoffs;
> - decision 3's survey of the terminal's writing cards, and its moves into core;
> - decision 9, Merge over a stopped run, with the measured table beside it;
> - F5's question.
>
> **No writing card is drawn here.** That's Handoffs B and C.
>
> **The local machine** (`.git-exclude/tasks/dev-team/local-machine-load.md`) governs every local step.
>
> **Sanctioned:**
> - `crates/stikk-gui`: decision 2 and its test, and the one sentence of `lib.rs:20` (§1.3);
> - `crates/stikk-core`: decision 3's moves and decision 9;
> - `crates/stikk-tui`: only to draw core's decisions;
> - `crates/stikk-real-binary`: decision 9's legs and §4's table;
> - `CHANGELOG.md`;
> - a new `.git-exclude/reports/079-the-desktop-app-writes-a/`.
>
> **Not sanctioned:**
> - **`stikk-app`.** If a decision needs it, stop and ask. Test fixtures in it that only follow a renamed item are
>   fine, but **name each one in the request**;
> - drawing a writing card;
> - fixing anything §4's table finds (it's reported, and the architect decides);
> - the release workflows, and `.git-exclude/projects/prikk` (read-only, at 0.60).

## 0. Read first

- **RFC 079, whole,** and **RFC 069 rule 6 as amended today** (a confirmation's entry is its text).
- **RFC 070's Handoff C,** §2 *The shape of a decision*: decision 3 follows it exactly.
- **`docs/src/contributing/development.md`, *One decision, one place*.**
- **prikk's letter 040, §3.3** (`.git-exclude/upstream/prikk/receive/040-0-63-0-is-out-and-your-026.md`): the merge
  that finishes a stopped switch, at 0.63.
- **RFC 078 Handoff A's §5 fixture** for a stopped switch, and its report: decision 9 and §4 reuse it.
- **The suite runs with `--test-threads=1`.** Watch CI with `gh run watch <id> -i 60`, one watcher at a time.

## 1. F3, then decision 2: a card not drawn is never read

1. **Measure first, at H,** with the harness's loaded program and the request channel it answers on
   (`harness::loaded`):
   - **Switch:** from History, run Switch on another branch, answer the preview so the confirmation arms, and let the
     window draw it and report its reading as it does for every card. Press `Enter` through the window's own message
     path. **Record whether a confirm-and-execute request reaches the channel.**
   - **Merge:** the same, from the Merge plan.
   - **Seal:** the same through the confirmation, then the consent: its toggle key, then `Enter`.

   **Keep each run's output in the report.** If a write request reaches the channel, that's decision 2's failing run.
   If none does, say what stopped it, with its file and line.
2. **Decision 2:** a card the desktop app draws as `NotDrawnYet` has **no reading sensors,** so the program never
   takes it as read.
   - **How is yours.** It must hold for every card still drawn that way, and stop holding for a card the moment it's
     drawn (Handoffs B and C).
   - **Tests (H):** for every `Overlay` drawn as `NotDrawnYet`, no `Reading` is reported, and §1.1's three presses
     send no write request.
3. **`lib.rs:20` says what is true** until decision 1 removes it. For example: *"It draws no writing card yet, and
   never takes one as read."*

## 2. Decision 3: the terminal's writing cards, surveyed

1. **Read `crates/stikk-tui/src/overlay.rs` for each of F1's 23 cards.** List every claim the renderer makes there:
   - a choice between sentences that make different claims;
   - a fact the renderer derives, rather than reads from the view.

   **A table in the request:** the card, the claim, the file and line, and whether core already decides it.
2. **Move each one into `stikk-core`,** in the shape of RFC 070 Handoff C §2:
   - a decision type beside the view that carries it;
   - the terminal matches it with no `_` arm, and words it with its own text. The desktop app matches it in B or C;
   - **a decision core already makes as a sentence stays as it is.**
3. **The terminal's golden frames:**
   - **expectation: none change,** because the words stay the terminal's;
   - **name every frame that does change,** with why.
4. **Tests:**
   - **(unit, core)** each decision's variants;
   - **(terminal)** each variant drawn, where a frame doesn't already show it.
5. **If a move needs `stikk-app`, stop and ask.**

## 3. Decision 9: Merge refuses over a stopped run

1. **In `merge_preview`** (`crates/stikk-core/src/merge.rs:364`), check `orientation.interrupted_materialization`
   **before every other guard,** as `switch_preview` does (`switch.rs:148`). Over a stopped run, block with
   `interrupted_sentence(routes)`.
   - **For every `into`:** the current branch and any other.
   - **How the orientation is read is yours.** `blocked_reason` already reads it at `merge.rs:549`; read it once.
2. **Tests:**
   - **(unit, core)** into the current branch and into another, over a stopped run; and one with no stopped run,
     unchanged;
   - **(suite, at 0.63 and at 0.62)**
     - prikk's 040 §3.3 state: a stopped switch of the current branch, with the merge into the current branch;
     - a stopped switch of another branch, with the merge onto that branch.

     **stikk blocks with prikk's route, and nothing is written:** no new block, the marker still there, and the
     worktree as it was;
   - **the run that fails it:** today's merge card arms in the first state.
3. **`CHANGELOG.md`,** under the unreleased heading, *Changed*: RFC 079's *Changelog* sentence.

## 4. The stopped-run table (measured, not changed)

**At 0.63, in the suite, over §3's two states**, for each of stikk's writing commands:
- commit;
- seal;
- merge (after §3, for the record);
- switch;
- branch create;
- branch close;
- tag create;
- undo;
- import;
- export;
- adopt a key;
- remove a key;
- save a file;
- save a block's files.

**Each row:**
- what stikk shows: stikk's block, prikk's refusal verbatim, or a result;
- the exit code, and the `refusal-v1` id where there is one;
- **what was written:** a new block, a moved or new ref, the worktree changed, the marker cleared, a file outside.

**A command that writes the worktree, or the stopped run's ref, without refusing is a finding.** Report it with its
row, and don't fix it here.

## 5. F5: why `SaveResult` takes text

**Read the history** of `003e126` and RFC 053's handoffs and reviews (`rfcs/handoffs/053-get-files-back/`).
- **Say what you find:** a reason that's recorded, or none.
- **Measure what a letter does on that card,** in the terminal and in the program's tests.
- **Don't change `stikk-app`.** The architect decides from your answer.

## 6. Gates, and the public API

- **All gates,** the rustdoc gate included (never exempted), and `rfc_index`. **The full set once before the push.**
- **The suite at 0.63 and 0.62, green.**
- **`cargo public-api diff`** against 0.23.0 for every published crate, verbatim. **Compute the Breaking rows from
  the diff,** including new fields the tool files under *Added*.

## 7. Submit

`.git-exclude/review-request/079-the-desktop-app-writes-a/review-request-v1.md`, with:
- §1's three runs, verbatim, and decision 2's tests;
- §2's table, each move, and the frames that changed;
- §3's tests, with the failing run;
- §4's table, and its findings;
- §5's answer;
- the public-API diff;
- what it cost the local machine.

**Commits pushed and CI green before you submit.** If your session refuses a push, say so, and don't commit on top of
it.

# Handoff A — RFC 076: the prikk 0.60 re-baseline (v1)

**Companion to:** [RFC 076](../../accepted/076-prikk-0-60-rebaseline.md), accepted with Q1 yes.
**Issued** 2026-12-01. **0.23.0's second conditional increment.** It's worked beside RFC 071 and RFC 072's handoffs,
and the 0.23.0 cut doesn't wait for it.

> **What this is.** RFC 076's decisions, in its order: the raise first, so the suite reports what it costs.
>
> **The local machine** (`.git-exclude/tasks/dev-team/local-machine-load.md`) governs every local step.
>
> **Sanctioned:**
> - `crates/stikk-prikk`, `crates/stikk-core`;
> - `crates/stikk-tui` and `crates/stikk-gui`, only to draw decisions 3–5;
> - `crates/stikk-real-binary`;
> - `CHANGELOG.md`;
> - the suite's binaries under `~/.local/share/stikk-test-prikk/`;
> - a new `.git-exclude/reports/076-prikk-0-60-rebaseline/`.
>
> **Not sanctioned:**
> - `stikk-app` and `stikk-state`. **If a decision needs either, stop and ask;**
> - the floor (0.28), the release workflows;
> - **any of decision 7's facts:** `recognized_by`, `author`, `truncated`, `--paths`, `--after`, `details`. They're
>   the features batch's.

## 0. Read first

- **RFC 076, whole,** and **RFC 074's Handoff A,** whose order and method this follows.
- **prikk's letters 037 and 038,** and its 0.60.0 CHANGELOG (`git show 0.60.0:CHANGELOG.md` in
  `.git-exclude/projects/prikk`). The `### Output changes` section lists every changed sentence.
- **prikk's JSON reference page at the tag,** `git show 0.60.0:docs/src/reference/json.md`. It's the contract for
  `merge-plan-v1`, `bundle-verify-v1`, `verify-report-v1`'s new fields and the `refusal-v1` ids. **Read the closed
  sets from it, never from memory.**
- **`docs/src/contributing/development.md`, *One decision, one place*:** decision 3's claim is decided in core.
- **The suite's binaries note,** `reference_stikk_suite_prikk_bins`. Run the suite with `--test-threads=1`.

## 1. The raise, and `ceiling-0.60` (decision 1)

1. **Install `ceiling-0.60`** from prikk's published 0.60.0 Linux archive, checked against the release's own
   `.sha256`. Record the checksum and `prikk --version`. Don't build prikk yourself.
2. **First commit:** `VALIDATED_MAX_MINOR` from 59 to 60, and the doc comment's history line.
3. **Run the whole real-binary suite at `ceiling-0.60` and at `ceiling-0.59`,** recording both outputs verbatim.
   **Every failure at 0.60 is a finding,** fixed by a later decision here or reported with its cause. None is
   skipped, and the ceiling isn't moved back.

## 2. Refusals on stdout (decision 2)

**For each command stikk runs that now prints `refusal-v1` on a refusal** (prikk's list: `status`, `worktree-status`,
`log`, `show`, `diff`, `tree`, `checkout --patch-plan`, `branch`, `tag`, `key status`, `verify` and
`trust maintainer list`, plus any other the CHANGELOG names that stikk runs):
- **reach a refusal at 0.59 and at 0.60, in the suite;**
- **record the `StikkError` class and the message stikk shows at each.** They must be the same.
- **State the mechanism:** `classify` reads stderr first (`pick_message`). Show one run where stderr is empty and the
  `refusal-v1` is what's read, if any command does that at 0.60. If none does, say so.
- **Where the two disagree, it's a finding,** fixed here, with the run that fails it.

**A table:** command, the state reached, its class and message at 0.59, its class and message at 0.60, and the
`refusal-v1` id at 0.60. **`details` is read nowhere,** and you show that by grep.

## 3. Verify, at 0.60 (decision 3)

- **The fixture:** a repository whose only finding is received history signed by a key it hasn't adopted. Build it
  through a real bundle or archive import from a second repository with its own maintainer key. **Also one whose
  publication is in flight,** if the suite can reach a non-blocking `ref_publication_issues[]` item; if it can't,
  say why, and use a reader-level fixture from prikk's page.
- **The reader** reads `received_unadopted[]` (`code`, `key_id`, `message`, `object_id`, `object_type`) and the
  non-blocking `ref_publication_issues[]` items, as the page defines them. The fields it doesn't use are skipped, as
  RFC 064 does.
- **The claim, in core:**
  - a decision type that says whether a sound verdict carries information beside it, and what;
  - both front ends match it exhaustively;
  - **each item's `message` is drawn verbatim,** under the prose rule;
  - a count heads them.
  - **No `argv` and no adoption is offered from Verify.**
- **Tests:**
  - **(suite)** at 0.59, the fixture fails `publication-trust` and stikk shows the failure. At 0.60 it's sound, **and
    the received history is drawn**;
  - **(unit, core)** every variant;
  - **(H, window, and the terminal's golden frames)** the drawing;
  - **the run that fails it:** today's Verify at 0.60, *"sound"* and *"no failed condition"* with nothing beside
    them.

## 4. `merge-plan-v1` (decision 4)

- **At prikk ≥ 0.60, `merge-plan --format json`.** Read `status`, `outcome` and `action` against **the page's closed
  sets**. A value outside them is an environment error with the value named, and the test for it is the run that
  fails a guess.
  - `action_message` is drawn verbatim as prikk's next step, under the prose rule, in both front ends;
  - the fields stikk doesn't use are skipped.
- **Below 0.60, the text reader is unchanged.**
- **The agreement test (suite):** for every plan status the suite can reach, **the outcome stikk reads from the JSON
  equals the one it reads from the text,** at 0.60. List the statuses reached, and say which it can't reach and why.
- **A refusal** is `refusal-v1`, shown as prikk's refusal.

## 5. `bundle-verify-v1` (decision 5)

- **At prikk ≥ 0.60, `bundle verify --format json`:** read its fields, and **draw `note` verbatim** wherever stikk
  shows the verification, in both front ends.
- **A damaged bundle** is `refusal-v1` with `input-undecodable`, shown as prikk's refusal. **Test it with a real
  damaged file** in the suite.
- **Below 0.60, the text reader is unchanged.** The agreement test: the fields stikk shows read the same from both
  forms at 0.60.

## 6. Exit codes and ids (decision 6)

- **Every `--ref` stikk passes:** list each call site, and show its value comes from `RefName::parse` or from a block
  id prikk printed. **A malformed value can't reach `log` or `worktree-status`.**
- **By grep:** no reader routes on `refused` against `point-not-found`.
- **The glosses (RFC 074 decision 3's method):** for each stikk gloss keyed on a prikk trust or signing sentence,
  compare it with what 0.60 prints in that state. **Where 0.60's sentence now names the step** (*"(adopted here:
  <ids>)"*, the maintainer first step), **stikk's gloss defers at 0.60 and above** and stays below. **Unit tests:**
  absent at 0.60 and present at 0.59, for the same sentence.

## 7. The fixture builder

0.60 changes `setup` (*"reusing the maintainer key …"*) and `key generate --role`. **If §1's run shows the builder
affected, fix it and say what changed. If it isn't, say so,** with the run that shows it.

## 8. Gates, and the public API

- **All gates,** the rustdoc gate included (never exempted), and `rfc_index`. **The full set once before the push.**
- **The suite at 0.60 and 0.59, green.**
- **`cargo public-api diff`** against 0.22.1 for every published crate, verbatim. Name any Breaking row for the 0.23.0
  proposal, including one the tool doesn't call one.
- **`CHANGELOG.md`:** RFC 076's *Changelog*, in the house style, under the unreleased heading.

## 9. Submit

`.git-exclude/review-request/076-prikk-0-60-rebaseline-a/review-request-v1.md`:
- §1's outputs and checksum;
- §2's table;
- each decision's tests with their failing runs;
- §4's and §5's agreement results;
- §6's call-site list;
- the public-API diff;
- what it cost the local machine.

**Commits pushed and CI green before you submit.** If your session refuses a push, say so, and don't commit on top of
it.

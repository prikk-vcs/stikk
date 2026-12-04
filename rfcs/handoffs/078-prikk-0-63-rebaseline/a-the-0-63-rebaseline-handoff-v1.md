# Handoff A — RFC 078: the prikk 0.63 re-baseline (v1)

**Companion to:** [RFC 078](../../accepted/078-prikk-0-63-rebaseline.md), accepted with Q1 answered: the first
increment of 0.24.0.
**Issued** 2026-12-04.

> **What this is.** RFC 078's decisions, in its order: the raise first, so the suite reports what it costs. It follows
> RFC 077's Handoff A in method.
>
> **The local machine** (`.git-exclude/tasks/dev-team/local-machine-load.md`) governs every local step. Its §3 and §5
> are new today: the watcher's fallback loop, and re-running a job GitHub never gave a runner.
>
> **Sanctioned:**
> - `crates/stikk-prikk` and `crates/stikk-core`;
> - `crates/stikk-tui` and `crates/stikk-gui`, only to draw decisions 2 to 4;
> - `crates/stikk-real-binary`;
> - `CHANGELOG.md`;
> - **decision 1's range statements:** `README.md`, `crates/stikk/README.md`, `docs/src/index.md`,
>   `docs/src/guide/getting-started.md`, `docs/src/guide/install.md`, `docs/src/contributing/releasing.md`,
>   `ROADMAP.md`'s `NFR-R03`, and `docs/src/reference/requirements.md`'s `ASM-2` (the number, and one clause for
>   RFC 078 at the end of its raise chain, after RFC 077's);
> - the suite's binaries under `~/.local/share/stikk-test-prikk/`;
> - a new `.git-exclude/reports/078-prikk-0-63-rebaseline/`.
>
> **Not sanctioned:**
> - `stikk-app` and `stikk-state`. **If a decision needs either, stop and ask.** Test fixtures in them that only
>   follow a renamed item are fine, but **name each one in the request**;
> - the floor (0.28), and the release workflows;
> - **decision 6's facts and actions**, among them running a route for the reader. **A fixture may run any prikk
>   command** to reach a state;
> - `.git-exclude/projects/prikk`, which is read-only and at 0.60. **Read 0.63 from GitHub** (§0).

## 0. Read first

- **RFC 078, whole.** Its *Checked on the binary* list is the architect's measurement in a scratch repository. The
  suite measures it again.
- **prikk's release notes for 0.63.0:** `gh api repos/prikk-vcs/prikk/releases/tags/0.63.0 --jq .body`.
- **prikk's JSON page at 0.63.0, the contract:**
  `gh api -H 'Accept: application/vnd.github.raw' 'repos/prikk-vcs/prikk/contents/docs/src/reference/json.md?ref=0.63.0'`.
  It defines `warning_counts` (21 keys at 0.63, *"always all of them"*), and `interrupted_materialization.routes`.
- **`docs/src/contributing/development.md`, *One decision, one place*:** decisions 2 to 4 are decided in core.
- **The GitHub API limit is shared with the owner's account.** Fetch each page once, and keep it under the report's
  `sources/`. Watch CI with `gh run watch <id> -i 60`, one watcher at a time.
- **The suite's binaries note.** Run the suite with `--test-threads=1`.

## 1. The raise, `ceiling-0.63`, and the range (decision 1)

1. **Install `ceiling-0.63`** from prikk's published 0.63.0 Linux archive, checked against the release's own
   `.sha256`. Record the checksum and `prikk --version`. **Don't build prikk yourself.** `ceiling-0.62` stays.
2. **First commit:** `VALIDATED_MAX_MINOR` from 62 to 63, and the module doc's history line.
3. **Run the whole real-binary suite at `ceiling-0.63` and at `ceiling-0.62`,** recording both outputs verbatim.
   - **At 0.63 every `init` makes a format-10 repository.** Confirm it in one fixture with `prikk format show`.
   - **Every failure at 0.63 is a finding,** fixed by a later decision here or reported with its cause. None is
     skipped, and the ceiling isn't moved back.
4. **Every live statement of the range,** in the sanctioned files, to *"validated through 0.63.0"* in each
   sentence's own form (the install guide's sample: `prikk 0.63.0`, *"(0.28 through 0.63)"*).
   - **Before committing, `git grep -n '0\.62'` over** `README.md`, `crates/*/README.md`, `docs/src`, `ROADMAP.md`
     and `crates/*/src`. Name every hit left, and what each one is (history, a band, a record), as 0.23.0's prep did.
   - `print_version_matrix` answers `28 63`. Record it.

## 2. The lead-in fits the number of routes (decision 2)

- **Core gives the lead-in from the routes' count** (`crates/stikk-core/src/orient.rs:29`):
  - one: *"A checkout or branch switch stopped part-way. Move aside any file it named, then run:"*;
  - two or more: *"… then run one of:"*.

  **How core exposes it is yours** (a function of the count, or two constants). If `INTERRUPTED_MATERIALIZATION`
  goes or changes meaning, that's Breaking: name it.
- **Both front ends' Orientation views** (`stikk-tui/src/view/orientation.rs`, `stikk-gui/src/view/orientation.rs`)
  draw core's lead-in. Neither writes its own.
- `interrupted_sentence` stays as it is.
- **Measured:** whether *"Move aside any file it named"* still fits what 0.63 leaves (§5's stopped switch). **Report
  it; don't change the clause on a reading.**
- **Tests:**
  - **(unit, core)** one route and two;
  - **(H, window, and the terminal's golden frames)** one route at 0.63;
  - **the run that fails it:** today's lead-in over one route, reading *"one of:"*.

## 3. A switch over a stopped run says the stopped run (decision 3)

- **In `switch_preview`** (`crates/stikk-core/src/switch.rs:119`), check `orientation.interrupted_materialization`
  **first**, before the *already the current branch* arm (`:132`). Over a stopped run, block with
  `interrupted_sentence(routes)`, the commit card's sentence (`commit.rs:286`).
- **Every target and every version:** the current branch, another branch, and the route's own branch.
- **Tests:**
  - **(unit, core)** each of the three targets, over a stopped run;
  - **(suite, at 0.63)** the stopped switch of §5: Switch to the current branch shows prikk's route;
  - **the run that fails it:** today's *"this is already the current branch."* there.

## 4. Verify's unsaid warnings (decision 4)

- **The reader, at 0.60 and above,** reads `warning_counts` as an object whose values are integers, with **open
  keys**.
  - **A missing object, or a value that isn't a non-negative integer, is an environment error** that names the key.
  - Below 0.60 the object doesn't exist, and nothing changes.
- **The claim, in core,** on `Checked`, beside `temps_found()`:
  - **the count stikk doesn't draw** is the sum, less `stale_temp_files` and `unjudgeable_temp_files`;
  - **a decision type** for none or N, matched with no `_` arm in both front ends;
  - **N's sentence is stikk's, with prikk's number:** *"prikk printed N other warning(s) that stikk doesn't show.
    `prikk verify` shows them."* Plural and singular are both right.
- **The fixture: a format-9 repository holding an anchor.** Made by prikk's own commands where possible: for
  example, `init --repository-format 9`, then an anchor copied from a format-10 repository.
  - **Show `prikk verify`'s own `warning:` line** and `warning_counts.anchor_not_read: 1`, so the fixture is prikk's
    state, not a guess.
  - If prikk refuses the copy as a different chain's anchor, say so, and use the state its notes name: a `format
    upgrade` stopped after the anchor.
- **Tests:**
  - **(suite)** at 0.63, sound, **with the count drawn**;
  - **(unit, core)** none, one, several, and a sum that includes the temporary-file kinds (which aren't counted
    twice);
  - **(unit, reader)** an unknown key is counted; a negative or a string value is the error;
  - **(H, window, and golden frames)** the drawing;
  - **the run that fails it:** today's Verify at 0.63, *"sound"* with nothing beside it.

## 5. Measured, no change expected (decision 5)

**Each in the suite at 0.63, unless it says otherwise.** Record what stikk shows: the class, the message and the
screen.
1. **A stopped switch.** Make it the way prikk's own 0.63 tests make one: read them on GitHub at the `0.63.0` tag, and
   keep what you read under `sources/`. **If the only way is a kill mid-write, stop and report before building a
   race.** Over it:
   - `merge`, `branch create --from`, `branch close` and `seal`, each refused in prikk's words, with nothing written;
   - the Orientation view's routes (decision 2), and Switch (decision 3).
2. **A format-10 repository opened by `ceiling-0.62`:** the too-old sentence (RFC 077 F-B).
3. **Format 10 with the anchor deleted:** Verify fails in prikk's words (`PRIKK-TRUST-CHAIN-BROKEN`). The Trust
   screen shows prikk's refusal or its list, whichever prikk gives, and never an empty list over a refusal.
4. **`commit` with a new file shaped like a worktree temporary** (`<name>.tmp.<digits>.<32 lowercase hex>`): refused
   verbatim, with nothing written.
5. **A successful switch that removed a temporary:** prikk's stderr line on the result card. If prikk only removes one
   whose bytes are the start of what it writes, build it so.
6. **`trust maintainer list` over a closed current branch:** the list is shown.
7. **(unit)** **The lock sentence for a running holder,** quoted from 0.63's notes: it's classified as
   `LockConflict`, with the message whole. **Name it as quoted from the notes, not measured.**

**Expectation: no code change.** **Where stikk shows less than prikk, or something else, that's a finding,** fixed
here with the run that fails it.

**A table:** state, version, class, message, and the `refusal-v1` id where there is one.

## 6. Gates, and the public API

- **All gates,** the rustdoc gate included (never exempted), and `rfc_index`. **The full set once before the push.**
- **The suite at 0.63 and 0.62, green.**
- **`cargo public-api diff`** against 0.23.0 for every published crate, verbatim. **Compute the Breaking rows from
  the diff,** including new fields the tool files under *Added*.
- **`CHANGELOG.md`:** RFC 078's *Changelog*, in the house style, under a new unreleased heading.

## 7. Submit

`.git-exclude/review-request/078-prikk-0-63-rebaseline-a/review-request-v1.md`:
- §1's outputs, checksum and range grep;
- each decision's tests, with their failing runs;
- §5's table, and the *"Move aside"* answer;
- the public-API diff;
- what it cost the local machine.

**Commits pushed and CI green before you submit.** If your session refuses a push, say so, and don't commit on top of
it.

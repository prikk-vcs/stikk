# Handoff A — RFC 077: the prikk 0.62 re-baseline (v1)

**Companion to:** [RFC 077](../../accepted/077-prikk-0-62-rebaseline.md), accepted with Q1 yes.
**Issued** 2026-12-02. **0.23.0's third conditional increment.** It's worked beside RFC 071's Handoff A.

> **What this is.** RFC 077's decisions, in its order: the raise first, so the suite reports what it costs.
>
> **The local machine** (`.git-exclude/tasks/dev-team/local-machine-load.md`) governs every local step.
>
> **Sanctioned:**
> - `crates/stikk-prikk` and `crates/stikk-core`;
> - `crates/stikk-tui` and `crates/stikk-gui`, only to draw decisions 2 and 3;
> - `crates/stikk-real-binary`;
> - `CHANGELOG.md`;
> - the suite's binaries under `~/.local/share/stikk-test-prikk/`;
> - a new `.git-exclude/reports/077-prikk-0-62-rebaseline/`.
>
> **Not sanctioned:**
> - `stikk-app` and `stikk-state`. **If a decision needs either, stop and ask;**
> - the floor (0.28), and the release workflows;
> - **decision 6's facts and commands:** the chain, the trust tip, statements, `retire`, `rotate`, `export`,
>   `import`, `format show` and `init --repository-format`. stikk doesn't run them. **A fixture may run them
>   through prikk itself**, to reach a state (§4);
> - `.git-exclude/projects/prikk`, which is read-only and still at 0.60. **Read 0.61 and 0.62 from GitHub** (§0).

## 0. Read first

- **RFC 077, whole,** and **RFC 076's Handoff A,** whose order and method this follows.
- **prikk's letter 039,** and **its release notes for 0.61.0 and 0.62.0:**
  `gh api repos/prikk-vcs/prikk/releases/tags/0.61.0 --jq .body`, and the same for 0.62.0.
- **prikk's JSON reference page at 0.62.0, the contract:**
  `gh api -H 'Accept: application/vnd.github.raw' 'repos/prikk-vcs/prikk/contents/docs/src/reference/json.md?ref=0.62.0'`.
  It defines `trust-list-v1`'s `defect` and `defect_message`, and `verify-report-v1`'s `temp_files`. **Read
  `defect`'s closed set from it, never from memory.** If the page doesn't close the set, stop and say so: decision 2
  matches it exhaustively.
- **`docs/src/contributing/development.md`, *One decision, one place*:** decisions 2 and 3 are decided in core.
- **The GitHub API limit is shared with the owner's account.** Fetch each page once and keep it in the report folder.
  Watch CI with `gh run watch <id> -i 60`, one watcher at a time.
- **The suite's binaries note.** Run the suite with `--test-threads=1`.

## 1. The raise, and `ceiling-0.62` (decision 1)

1. **Install `ceiling-0.62`** from prikk's published 0.62.0 Linux archive, checked against the release's own
   `.sha256`. Record the checksum and `prikk --version`. **Don't build prikk yourself.** `ceiling-0.60` stays.
2. **First commit:** `VALIDATED_MAX_MINOR` from 60 to 62, and the doc comment's history line.
3. **Run the whole real-binary suite at `ceiling-0.62` and at `ceiling-0.60`,** recording both outputs verbatim.
   - **At 0.62 every `init` makes a format-9 repository.** Confirm it in one fixture with `prikk format show`.
   - **Every failure at 0.62 is a finding,** fixed by a later decision here or reported with its cause. None is
     skipped, and the ceiling isn't moved back.

## 2. A defective key (decision 2)

- **The fixture:** a format-8 repository, made at 0.60. At 0.60, adopt a maintainer key under a fingerprint-shaped id
  that isn't its own; 0.61 refuses exactly that adoption (`maintainer-key-id-not-the-keys`). Then read it at 0.62.
  **Record what `trust maintainer list` prints in text and JSON.** If 0.60 can't make that adoption, say what you
  tried, and use a reader-level fixture from prikk's page.
- **The reader** takes `defect` and `defect_message`.
  - **A missing field is an environment error.**
  - `defect`'s value is matched against the page's closed set. **A value outside it is an environment error that
    names the value,** and its test is the run that fails a guess.
  - The other new fields (`trust_tip`, `chain`, `for_a_statement`) are skipped.
- **The claim, in core:**
  - a decision type that says whether a listed key is sound or carries prikk's defect;
  - both front ends match it exhaustively, with no `_` arm;
  - **`defect_message` is drawn verbatim** beside the key, under the prose rule;
  - **the key stays listed.**
- **Tests:**
  - **(suite)** the fixture at 0.62: the key is listed, with prikk's words beside it. **At 0.60:** the key is
    listed, and nothing more, because the fields don't exist;
  - **(unit, core)** every variant;
  - **(H, window, and the terminal's golden frames)** the drawing;
  - **the run that fails it:** today's Trust screen at 0.62, the key listed as if sound.

## 3. Verify's temporary-file warnings (decision 3)

- **The fixture:** a stale temporary in `.prikk/`. Its name follows the page:
  - **stale:** a writer that has gone (this machine, a pid not running);
  - **unjudgeable:** an old-style name.
  
  **Show each one with `prikk verify`'s own `warning:` line,** so the fixture is prikk's state, not a guess.
- **The reader** reads `temp_files.stale[]` and `unjudgeable[]`, with the fields the page gives, `reason` included.
  **`warning_counts.object_temp_files` isn't read.**
- **The claim, in core,** beside RFC 076's received-history claim, in the same decision type or one beside it. Say
  which, and why:
  - a sound verdict carries a count of each kind and prikk's words for each item;
  - prikk's way out is named as words: `prikk doctor --remove-stale-temps`, planned first. **No action is offered.**
- **Tests:**
  - **(suite)** at 0.62, sound, **with the warnings drawn**;
  - **(unit, core)** every variant;
  - **(H, window, and golden frames)** the drawing;
  - **the run that fails it:** today's Verify at 0.62, *"sound"* with nothing beside it.

## 4. The chain's failures (decision 4): measured

**Each one in the suite at 0.62.** Record what stikk shows: the class, the message, and the screen.
1. **A broken chain.** In a format-9 repository with one adopted key, delete `.prikk/trust/transitions.container`
   while `witness.container` stays.
   - **Verify fails, in prikk's words** (`PRIKK-TRUST-CHAIN-BROKEN`);
   - **the Trust screen shows prikk's refusal, never an empty list.**
2. **A retired key,** retired with prikk's own `trust maintainer retire`, at the current tips. **What does
   `trust-list-v1`'s `keys[]` hold for it?** stikk's Trust screen must say what prikk says. **If `keys[]` still lists
   it as adopted, or drops it while the text names it, that's a finding:** stop and report it before you fix it.
3. **A block signed after retirement:** `retire --at` an earlier block of a branch the key signed later. **Verify
   fails, in prikk's words** (`PRIKK-TRUST-SIGNED-AFTER-RETIREMENT`).

**Expectation: no code change.** stikk reads failed conditions and refusals generically. **Where it shows less than
prikk, or something else, it's a finding,** fixed here with the run that fails it.

## 5. Refusals and formats (decision 5): measured

- **`trust maintainer add`'s two new ids** at 0.62 (`maintainer-key-id-not-the-keys` and
  `maintainer-public-key-unusable`): stikk shows prikk's refusal verbatim, and `KeyIdConflict::parse` returns `None`
  for both.
- **Removing the last key, at 0.60 and at 0.62:** the class and message stikk shows at each.
  - 0.60 printed `error: integrity error: …`.
  - **If stikk called that a damaged repository, it's a finding.** Fix it for 0.60 as well, keyed on what 0.60
    prints. Test both versions.
- **A format-9 repository opened under `ceiling-0.60`:** the class and message. **It must say the prikk is too old,
  never that the repository is damaged** (`classify.rs:110-125`).
- **By grep:** no reader routes on `refused` against `point-not-found`. stikk doesn't run `log --after`; say so.

**A table:** state, version, class, message, and the `refusal-v1` id where there is one.

## 6. Gates, and the public API

- **All gates,** the rustdoc gate included (never exempted), and `rfc_index`. **The full set once before the push.**
- **The suite at 0.62 and 0.60, green.**
- **`cargo public-api diff`** against 0.22.1 for every published crate, verbatim. Name any Breaking row for the 0.23.0
  proposal, including one the tool doesn't call one.
- **`CHANGELOG.md`:** RFC 077's *Changelog*, in the house style, under the unreleased heading.

## 7. Submit

`.git-exclude/review-request/077-prikk-0-62-rebaseline-a/review-request-v1.md`:
- §1's outputs and checksum;
- `defect`'s closed set, as the page gives it;
- each decision's tests, with their failing runs;
- §4's three records and §5's table;
- the public-API diff;
- what it cost the local machine.

**Commits pushed and CI green before you submit.** If your session refuses a push, say so, and don't commit on top of
it.

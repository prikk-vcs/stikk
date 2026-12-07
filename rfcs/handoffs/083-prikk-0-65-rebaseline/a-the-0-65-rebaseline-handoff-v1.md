# Handoff A — RFC 083: the prikk 0.65 re-baseline (v1)

**Companion to:** [RFC 083](../../accepted/083-prikk-0-65-rebaseline.md), accepted with Q1 answered A (after RFC
081's Handoff A, approved 2026-12-08), and amended twice since: after prikk's letter 043, and on 081-A's evidence.
**Issued** 2026-12-08, against `main` at the commit that issues it.

> **What this is.** §0 is what RFC 081's review carried here. §1 to §7 are RFC 083's decisions, in its order, the
> raise first. It follows RFC 081's Handoff A in method.
>
> **Copy the report's scripts from `.git-exclude/reports/081-prikk-0-64-rebaseline/`,** never from an earlier
> report. Its `suite.sh` is the one that exits with cargo's status and keeps the RECORD lines (081-A §6). Fix its
> `gates.sh` header label for this report.
>
> **The local machine** (`.git-exclude/tasks/dev-team/local-machine-load.md`) governs every local step.
>
> **Sanctioned:**
> - `crates/stikk-prikk`: the ceiling, one new band constant (§3), the classifier clause, and `extract`'s id route
>   (§6);
> - `crates/stikk-core`: the trust sentences (§2), the closed-branch guards (§3), and Branch close's consequence
>   (§4);
> - `crates/stikk-app`: Switch's early answer uses core's sentence (§3), and nothing else;
> - `crates/stikk-tui` and `crates/stikk-gui`: only to draw §2 to §4;
> - `crates/stikk-real-binary`;
> - `docs/src/guide/getting-started.md` (§2), `CHANGELOG.md`, and §1's range statements: `README.md`,
>   `crates/stikk/README.md`, `docs/src/index.md`, `docs/src/guide/getting-started.md`, `docs/src/guide/install.md`,
>   `docs/src/contributing/releasing.md`, `ROADMAP.md`'s `NFR-R03`, and `docs/src/reference/requirements.md`'s
>   `ASM-2` (the number, §0's corrections, and one clause for RFC 083 at the end of its raise chain);
> - the suite's binaries under `~/.local/share/stikk-test-prikk/`, and a new
>   `.git-exclude/reports/083-prikk-0-65-rebaseline/`.
>
> **Not sanctioned:**
> - `stikk-state`, the floor (0.28), the workflows;
> - **a reopen action of stikk's own** (RFC 083 decision 7). Name prikk's command; never run it;
> - `.git-exclude/projects/prikk`, which is read-only and older than 0.65. **Read 0.65 from GitHub.**

## 0. Carried from RFC 081 Handoff A's review

From `.git-exclude/reviewed/081-prikk-0-64-rebaseline-a/review-result-v1.md` §2. Each is text that states something
the evidence doesn't hold.
1. **Unmeasured:** *"prikk 0.63 called that worktree clean and a branch switch quietly reset the file"*
   (`CHANGELOG.md`), and *"a switch reset the file without a word"* (`ASM-2`). §3.1 measured only the clean tree.
   **Measure a switch over a `chmod +x` file at 0.63 in the suite, or cut the clause.** Either is fine; say which.
2. **Unmeasured:** *"the `--patch-materialize-delete` form, which is the only one that works there now"*
   (`CHANGELOG.md`). Say only what §3.3 measured: stikk shows the route prikk names, the `-delete` form included.
3. **Wrong count:** `ASM-2`'s *"126 cases each"* for RFC 081 is **130**.
4. **The changelog's headline** says the ceiling is *"the one anybody installing prikk today gets"*. **Drop that
   clause** rather than restate it at 0.65, so it can't go stale again.

## 1. The raise, `ceiling-0.65`, and the range (decision 1)

1. **Install `ceiling-0.65`** from prikk's published 0.65.0 Linux archive, checked against the release's `.sha256`.
   Record the checksum, `prikk --version`, and the installed binary's own hash. **Don't build prikk.**
   `ceiling-0.64` stays.
2. **First commit:** `VALIDATED_MAX_MINOR` from 64 to 65, and the doc's history line.
3. **Run the whole suite at `ceiling-0.65` and `ceiling-0.64`,** recording both verbatim. **Every failure at 0.65
   is a finding,** reported with its cause. A fixture that relied on 0.64's behaviour (a seal onto a closed branch,
   for example) may follow 0.65's, **named in the request** with what it did before and after.
4. **Every live statement of the range** to *"validated through 0.65.0"*, and the grep for `0\.64` over the same
   paths as 081-A, every hit left named. A released version's record isn't touched. `print_version_matrix` answers
   `28 65`.

## 2. What adopting a key allows (decision 2)

- **The adopt card's consequence** (`ADOPT_CONSEQUENCE`, `crates/stikk-core/src/trust.rs:487`) becomes, word for
  word: *"From now on this repository accepts what this key signs: its seals, and its changes to branches, closing
  them included. Adopt only a key whose holder you trust with that."*
- **The same correction, in each one's own form:**
  - the glossary's trust entry (`glossary.rs:282`);
  - `trust_gloss` below 0.45 (`present.rs:561`);
  - `docs/src/guide/getting-started.md:373`;
  - the doc comments at `trust.rs:7` and `stikk-prikk/src/lib.rs:1252`.

  None may still say *"object trust, not ref authority"*, *"never lets it move"* or *"cannot move"*. **Grep for all
  three** and record the empty result.
- **Measured first, in the suite at 0.65 and 0.64,** before the sentence ships: in a fixture, adopt a second
  maintainer key, then, signing with that key, **seal onto a branch** and **close a branch**. Record each exit.
  **If prikk refuses either, stop and report:** the sentence would then claim more than prikk does.
- **Tests:**
  - **(H, window, and golden frames)** the adopt card at the theme × size matrix, with the new sentence whole;
  - **the run that fails it:** today's card, asserted against the new text.

## 3. No write onto a closed branch, at every version (decision 3)

**One rule, decided in core, before any token exists** (the `Blocked` posture, `C-T4d`), **from a fresh ref list's
`closed` flag**. Each guard checks the ref its operation writes onto:
- **Commit** (`commit_preview`, `commit.rs:121`): its `reff`. It reads the ref list already (`commit.rs:395`); check
  it **before** the worktree checks, so a closed branch is the reason given, not *"nothing to commit"*;
- **Seal** (`seal_preview`, `seal.rs:74`): its `reff`;
- **Undo** (`undo_preview`, `undo.rs:885`): the branch it commits onto. It goes **first among its guards**, for the
  same reason;
- **Branch create** (`create_branch_preview`, `refs.rs:92`): a closed branch already has the new name;
- **Switch** (`switch_preview`, `switch.rs:125`): its target. Today the program answers this early, from the picker's
  list (`stikk-app/src/app.rs:2141`). **Move the sentence into core** beside `ALREADY_THE_CURRENT_BRANCH`, and check
  it in `switch_preview` too. The program's early answer stays, using core's constant, as it already does for
  *already the current branch*.

**The sentences are core's.** Names go in the card's rows, never inside a consequence (`refs.rs`' rule):
- **over a closed branch it would write onto:** the branch is closed, and stikk's Switch goes to an open one, named
  as `commits_to_the_current_branch` names it;
- **over a closed name:** a closed branch already has this name;
- Switch keeps its sentence: *"this branch is closed; switch to an open one."*
- **At 0.65 and above,** the first two add prikk's command to reopen it, `prikk branch reopen <name>`.
  - **The band is a new constant in `stikk-prikk`** (`BRANCH_REOPEN_FROM_MINOR = 65`, or your name for it), the one
    place that number lives, like every other band.
  - **The reopen clause is the only part that depends on the version.** The guard itself holds at every version.

**Merge stays as it is** (RFC 047 decision 5).

**Tests:**
- **(unit, core)** each guard, open and closed, at 0.64 and 0.65 (the reopen clause's band);
- **(suite, at 0.65 and 0.64)** a current branch closed with `prikk branch close`, then each of Commit, Seal and
  Undo: blocked before prikk is asked, nothing written. Branch create over a closed name. Switch to a closed
  branch, through core;
- **(H, window, and golden frames)** each sentence;
- **the run that fails it:** today's Commit and Seal offered over a closed branch, and, at 0.64, the seal that
  reopened it. Record that seal's exit and the branch's state after it, **as the evidence for "at every version"**.

## 4. Branch close names the way back, at 0.65 and above (decision 4)

- **At 0.65 and above,** the consequence (`refs.rs:218`) says *"… every object remain; `prikk branch reopen` opens it
  again."* The name stays in the target row.
- **Below 0.65,** today's sentence stays.
- **Tests:** (unit) both bands; (golden frames) the card at 0.65.

## 5. Measured, no change expected (decision 6)

**At 0.65, in the suite:**
- **what stikk shows over a closed current branch:** Orientation, Changes and History. At 0.65 a read with no
  `--ref` refuses there. Record which of stikk's reads pass `--ref`, and what each screen shows;
- **Merge from a closed branch:** still refused by stikk.

**A finding is anything stikk shows that misleads,** reported for the architect, not fixed here.

## 6. A symbolic-link `.prikk` is an environment fault (decision 5)

- **`is_environment`** (`crates/stikk-prikk/src/cli_backend/classify.rs:158`) gains the clause `.prikk is a symbolic
  link`, beside *"no prikk repository at"*. prikk's words stay whole.
- **`extract_report`** (`cli_backend.rs:217`): a `refusal-v1` document whose id is **`not-a-repository`** becomes an
  environment fault, with the message whole. Every other id keeps today's path. Read the id with
  `refusal_id_and_message`, which `trust_write` already uses.
- **Tests:**
  - **(unit)** 0.65's status message; an `extract` document with `not-a-repository` at 0.64's words (*"i/o error: Not
    a directory (os error 20)"*) and at 0.65's;
  - **(suite, at 0.65, `#[cfg(unix)]`)** what stikk shows when opened beside a `.prikk` that is a link;
  - **the run that fails it:** without the clause, or without the id's route, the class is `refusal`.

## 7. Gates, and the public API

- **All gates,** the rustdoc gate included (never exempted), `rfc_index`, and the records' freshness. **The full set
  once before the push.**
- **The window suite in both fonts** (DejaVu Sans and Noto Sans), since §2 to §4 change what the window draws.
- **The suite at 0.65 and 0.64, green**, with `suite.sh`'s own exit status shown.
- **`cargo public-api diff`** against 0.23.0 for every published crate, verbatim. **Name this handoff's rows** apart
  from 0.24.0's earlier ones.
- **`CHANGELOG.md`:** RFC 083's *Changelog*, under `## Unreleased`. **The adopt-key correction is its own entry,**
  said plainly: since 0.18.0 stikk said an adopted key couldn't move a branch, and that was never true.

## 8. Submit

`.git-exclude/review-request/083-prikk-0-65-rebaseline-a/review-request-v1.md`:
- §0's four corrections, and which way you took the first;
- §1's checksum, the suite at both ceilings, and the range grep;
- §2's measurement, and the grep;
- §3's guards, each with its failing run, and the 0.64 seal's evidence;
- §5's table;
- §6's tests;
- the public-API rows of this handoff;
- what it cost the local machine.

**Commits pushed and CI green before you submit,** every job, read from the run's own conclusion. If your session
refuses a push, say so, and don't commit on top of it.

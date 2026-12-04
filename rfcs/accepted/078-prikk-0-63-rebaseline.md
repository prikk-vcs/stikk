# RFC 078 — The prikk 0.63.0 re-baseline

**Status.** **Accepted by the project owner 2026-12-04,** with **Q1 answered: the first increment of 0.24.0**
(*"Your recommendation is accepted."*; the recommendation was the architect's).
[Handoff A](../handoffs/078-prikk-0-63-rebaseline/a-the-0-63-rebaseline-handoff-v1.md).
**Handoff A approved 2026-12-04: RFC 078 is complete for 0.24.0,** and moves to `done/` with it. §5 needed no code
change.
**Amended 2026-12-04** by the architect, from Handoff A's measurement: F1's row on the refusals over a stopped run
read 0.63's notes wider than they say (below).
**Proposed 2026-12-04** by the architect, after prikk 0.63.0's release (published 2026-12-04; the owner
installed it the same day). The owner approved starting it (*"Approved."*, 2026-12-04).
**Read** against prikk's published release notes for 0.63.0 (GitHub release), its JSON reference page at the
`0.63.0` tag, and stikk's code on `main` at `528075c`.
**Checked on the binary, in a fresh scratch repository only** (prikk 0.63.0, isolated `HOME`; nothing of a real
repository touched):
- `init` makes **format 10** (`format show --format json` → `{"format": 10, "current": 10}`);
- `status --format json` on it: `interrupted_materialization` is `null`;
- `trust maintainer list --format json` exits `0`;
- `verify --format json` over one stale temporary: exit `0`, `verdict.ok: true`, **`warning_counts` has 21 keys**,
  only `stale_temp_files` nonzero, and `ways_out` holds one `stale-temps` entry (letter 026 §2.1);
- **prikk 0.62.0 (`ceiling-0.62`) on that format-10 repository:** exit `1`, stderr `error: unsupported format
  version: 10`, and a `refusal-v1` with the same message. stikk's classifier keys on that clause, never its number
  (`classify.rs:120`), so it says *"the prikk in use does not read this repository's format …"* (RFC 077 F-B).

**Every other "to measure" below is Handoff A's.**
**Tracks.**
- RFC 077, the 0.62 re-baseline, whose order and method this follows;
- RFC 063's rule, *every live statement of the range*;
- RFC 057 decision 2 (stikk's lead-in over prikk's routes);
- RFC 070 Handoff C's rule, *one decision, one place*.

**Touches.**
- `crates/stikk-prikk`: the ceiling, and the verify reader (`warning_counts`);
- `crates/stikk-core`: the lead-in over prikk's routes, the switch preview, and Verify's claim;
- `crates/stikk-tui` and `crates/stikk-gui`: drawing them;
- `crates/stikk-real-binary` and the suite's binaries;
- `CHANGELOG.md`, `ROADMAP.md`, and every live statement of the range.

## Summary

**0.63.0 adds a trust-chain anchor in a new repository format 10, and makes a stopped checkout or switch finish
before anything else runs over it.** No field stikk reads was removed or renamed. **Three things stikk says would
mislead at 0.63 without this RFC:**
1. **The Orientation view says "run one of:" above a single command.** `status-report-v1`'s
   `interrupted_materialization.routes` now holds *"the one command the marker names"*, where it held two.
2. **stikk refuses the very command prikk names.** At 0.63 the usual way out of a stopped switch is
   `prikk branch switch <the current branch>`. stikk's Switch answers *"this is already the current branch."* for that
   target, beside an Orientation view telling the reader to run it.
3. **Verify says sound alone over a warning prikk prints.** A format-9 repository holding the new anchor makes `verify`
   print a `warning:` line (`warning_counts.anchor_not_read`). stikk draws only the temporary-file warnings (RFC
   077), so it says nothing. **Seventeen other kinds have gone unsaid the same way since 0.60:** the page lists 18
   added at 0.60, one since retired (`object_temp_files`), and stikk reads none of them. This is RFC
   076's F2 and RFC 077's Summary 2 again, and this time the fix is for every kind at once.

**And stikk 0.23.0, validated to 0.62, tells everyone who installs prikk today that their prikk isn't checked.**

## Findings

### F1 — what 0.63 changes in what stikk runs and reads (from the release notes, the page and stikk's code)

| prikk change | What stikk does | Effect on stikk |
|---|---|---|
| `interrupted_materialization.routes`: one command, where it was two | carries them verbatim under `INTERRUPTED_MATERIALIZATION` (`orient.rs:29`), *"… then run one of:"* | **"one of" over one command** (Summary 1). The card's sentence form (`interrupted_sentence`) already reads right for one |
| `branch switch <the current branch>` now finishes a stopped switch, and is the route `status` names | `switch_preview` blocks a target equal to the current branch with `ALREADY_THE_CURRENT_BRANCH` (`switch.rs:132`) **before** it looks at a stopped run | **stikk contradicts prikk's route** (Summary 2). Already true below 0.63, where one of the two routes was this switch; 0.63 makes it the usual one |
| `verify-report-v1`: `warning_counts.anchor_not_read` (format 9 holding an anchor); `trailing_partial_bytes[].container` gains `trust-anchor` | reads neither `warning_counts` nor `trailing_partial_bytes` | **sound alone over prikk's `warning:` lines** (Summary 3) |
| a new repository is format 10; 0.62 and earlier refuse it at open | `classify`'s *binary too old* arm, keyed on the clause | **measured above:** said correctly |
| at format 10, an absent anchor or witness is `PRIKK-TRUST-CHAIN-BROKEN`, with new details | failed conditions and `publication_trust_issues[]`, generically | **to measure:** Verify fails in prikk's words |
| `merge`, `branch create --from`, `sync seal` and the `--adopt` imports refuse **into a current branch that is not the stopped run's ref**; `branch close` and `merge` refuse **onto the stopped run's ref** (exit `1`, nothing written). *Amended:* the row first listed `seal` and every target | stikk runs `merge`, `branch create --from`, `branch close` and `seal` (`prikk seal`, not `sync seal`); refusals reach the card verbatim | **measured (Handoff A §5):** `merge` and `branch close` onto the stopped run's ref refuse in prikk's words; `branch create --from` and `seal` there are allowed. A merge into the current branch over its own stopped switch is allowed, which letter 026 asks prikk about |
| `commit` refuses a new file named like a worktree temporary | the commit card's refusal path | **to measure:** shown verbatim, nothing written |
| the commands that write the worktree print *"removed N temporary file(s) …"* on **stderr** | a switch's stderr is the result card's `noted` lines (`cli_backend.rs:1408`) | **to measure:** shown as prikk's note on a successful switch |
| `lock conflict` for a running holder says to wait, and no longer names `prikk unlock` (`refusal-v1` id `lock-conflict`, unchanged) | `StikkError::LockConflict`, its message verbatim in a banner (`present.rs:352`); stikk names no `unlock` anywhere (grep) | none expected. **A live holder can't be made in the suite** (RFC 074; letter 026 §3), so a unit test classifies the notes' sentence |
| `trust maintainer list` answers over a closed or unusable current branch, where it refused | the Trust screen's list | **to measure:** the list is shown, where prikk's refusal was |
| the ways out over an unusable `.prikk/current-branch` are new sentences; `branch switch` exits `0` in two states where it refused | refusals verbatim; stikk doesn't switch to the current branch | none expected; measured with the rest |
| `format upgrade`, `init --repository-format 10`, the anchor, `doctor`'s three new codes, `uncommit` | none | new facts and commands (decision 6) |

## Decisions

### 1. The ceiling: 0.63, and every live statement of the range

- `VALIDATED_MAX_MINOR` goes from 62 to 63, first, so the suite reports what it costs. **The suite runs at 0.63 and
  0.62.** `ceiling-0.63` comes from prikk's published Linux archive, checked against its `.sha256`, never built
  locally. `ceiling-0.62` stays.
- **Every live statement of the range moves with it** (RFC 063's rule, which three re-baselines missed and 0.23.0's
  prep repaired): `README.md`, `crates/stikk/README.md`, `docs/src/index.md`, the getting-started and install guides,
  `releasing.md`, `ROADMAP.md`'s `NFR-R03`, `ASM-2`'s number and its raise chain, and `version.rs`'s module doc.
  **The evidence is a grep for `0\.62` over those paths,** with each hit left named as history.

### 2. The lead-in fits the number of routes

- **Core decides it from the list:** one route → *"A checkout or branch switch stopped part-way. Move aside any file
  it named, then run:"*; two or more → *"… then run one of:"*. Both front ends draw core's lead-in. Neither writes
  its own.
- `interrupted_sentence` (the card's form) is unchanged: it already reads *"… then run `x`."* for one.
- **Every prikk version,** since the count, not the version, decides.
- **Measured:** whether *"Move aside any file it named"* is still true of 0.63's route. 0.63's notes say a path that
  already holds the branch's bytes is no longer in the way. **If the clause no longer fits any state 0.63 leaves,
  say so; don't change it on a reading.**

### 3. A switch over a stopped run says the stopped run

- **In `switch_preview`, a stopped run is checked first,** before the *already the current branch* arm. Over one,
  the switch is blocked with **the same `interrupted_sentence(routes)` the commit card shows**: one fact, one
  wording, prikk's commands verbatim.
- **stikk doesn't run the route for the reader.** It writes the worktree from a plan stikk can't list (as
  `NO_FILE_PLAN` says of any switch without one). Offering *finish the stopped run* as an action belongs to the
  features batch (decision 6).
- **A switch to another branch over a stopped run** is prikk's to refuse at 0.63, and prikk's refusal names the way
  out. **But stikk blocks it the same way, at every version,** because below 0.63 prikk ran it and cleared the
  marker, leaving the stopped run's files to be committed (0.63's own *Fixed* entry). **That holds even where the
  target is the route's own branch:** stikk doesn't run routes, so it doesn't run one by another name. One rule, at
  every version.

### 4. Verify never says sound alone over a warning it doesn't draw

- **At 0.60 and above, the verify reader reads `warning_counts`** as an object of integers with **open keys**: a
  later prikk adds kinds, and the page says the object always holds all of them. **A missing object, or a value that
  isn't a non-negative integer, is an environment error.**
- **Core's claim:** the warnings stikk doesn't draw itself. That's the sum of `warning_counts`, less the kinds stikk
  already says in prikk's words (`stale_temp_files` and `unjudgeable_temp_files`, RFC 077).
  - **None:** nothing more is said.
  - **N:** a sound verdict is shown with *"prikk printed N other warning(s) that stikk doesn't show. `prikk verify`
    shows them."* stikk's sentence, prikk's number. **The `v` raw view already holds prikk's JSON.**
  - **Matched with no `_` arm** in both front ends.
- **Why a count, not a sentence per kind:** the JSON carries no sentence for most kinds. Writing stikk's own sentence
  for each would make stikk the author of prikk's findings, and a later kind would go unsaid again. A count can't be
  wrong about what it counts.
- **The run that fails it:** today's Verify at 0.63 over a format-9 repository holding an anchor (made by prikk's own
  `format upgrade` stopped after the anchor, or by copying an anchor in), saying *sound* with nothing beside it.

### 5. Measured, no change expected

- **The whole suite at 0.63 runs on format-10 repositories,** since `init` makes them. That measures stikk's commits,
  merges, seals and bundles there.
- **A format-10 repository opened by `ceiling-0.62`:** the too-old sentence (checked above; the suite holds it).
- **Format 10 with the anchor deleted:** Verify fails in prikk's words (`PRIKK-TRUST-CHAIN-BROKEN`), and the Trust
  screen shows prikk's refusal or its list, whichever prikk gives. Never an empty list over a refusal.
- **Over a stopped switch, at 0.63:** `merge`, `branch create --from`, `branch close` and `seal`, each refused in
  prikk's words, nothing written. Make the stopped switch the way prikk's 0.63 tests make it, read from its source
  on GitHub at the `0.63.0` tag (the local clone is at 0.60). **If it needs a kill mid-write, say so and stop before
  building a race.**
- **`commit` with a new file shaped like a worktree temporary:** refused verbatim.
- **A successful switch that removed a temporary:** prikk's stderr line on the result card.
- **`trust maintainer list` over a closed current branch:** the list is shown.
- **The lock sentence for a running holder:** a unit test classifies the sentence quoted from 0.63's notes as
  `LockConflict`, its message whole. **The live test stays open** (letter 026 §3).

**A table:** state, version, what stikk shows (class, message, screen), and the `refusal-v1` id where there is one.

### 6. What waits for the features batch

`format show` and `format upgrade`, `init --repository-format`, the anchor itself, `doctor`'s new codes, `uncommit`,
and **finishing a stopped run from stikk** are new facts and actions, not changes to what stikk already says. They
join the features batch after 0.23.0. `ROADMAP.md`'s RFC 172 row says what 0.63 built (§11, the anchor).

## Open question (answered)

**Answered by the owner 2026-12-04: the first increment of 0.24.0.** The recommendation was the architect's.

**Q1 — Which release carries RFC 078?**
- **The first increment of 0.24.0 (recommended):**
  - Decision 4 adds a field to `stikk_core::Checked`, which isn't `#[non_exhaustive]`, so it's Breaking. Under RFC
    011 that's a minor bump, not a patch.
  - No user is waiting on a patch, so splitting it buys nothing.
- **0.23.1, without decision 4:** decisions 1 to 3 and 5 ship as a patch. Decision 2 then keeps the existing
  `INTERRUPTED_MATERIALIZATION` constant and adds a second, so nothing is Breaking. Decision 4 waits for 0.24.0.
  That means two handoffs and two release preps.

## What this RFC does not do

- **No new screen and no new action.** Decision 3 blocks a switch; it offers nothing new.
- **No sentence of stikk's own for any of prikk's warning kinds.**
- **No reply letter.** Letter 026 (drafted, unsent) already names 0.63, and the next release's letter says what
  stikk read.

## Evidence plan

**Handoff A, on acceptance.**
- **The suite at 0.63 and 0.62,** with one fixture per new state:
  - a stopped switch whose route is `branch switch <the current branch>` (decisions 2 and 3, and §5's four refusals);
  - a format-9 repository holding an anchor (decision 4);
  - a format-10 repository with its anchor deleted;
  - a format-10 repository opened by 0.62;
  - a temporary-shaped new file at commit;
  - a closed current branch under `trust maintainer list`.
- **Both front ends drawing decisions 2 to 4,** each with the run that fails it: today's Orientation view, Switch and
  Verify at 0.63.
- **The range grep** (decision 1), every hit named.
- **`cargo public-api diff`** against 0.23.0 for every published crate. Breaking rows are named from the diff,
  including any the tool files under *Added*.
- **The local-machine rule** governs every local step.

## Changelog

**For the release Q1 names:**
- the validated ceiling is 0.63;
- over a stopped checkout or switch, the Orientation view says *"run:"* above one command, and Switch shows prikk's
  way out instead of *"already the current branch"*;
- Verify says how many of prikk's warnings it doesn't show, where it said *sound* alone.

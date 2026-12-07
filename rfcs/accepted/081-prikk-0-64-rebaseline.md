# RFC 081 — The prikk 0.64.0 re-baseline

**Status.** **Accepted by the project owner 2026-12-07,** with **Q1 answered A: after RFC 079's Handoff C**, which was
approved the same day (*"Both your recommendations are accepted."*; the recommendation was the architect's).
[Handoff A](../handoffs/081-prikk-0-64-rebaseline/a-the-0-64-rebaseline-handoff-v1.md).
**Handoff A approved 2026-12-08: RFC 081 is complete for 0.24.0,** and moves to `done/` with it. Decision 3 needed no
code change. Its lock case stopped where this RFC allowed: no way prikk supports holds the lock from outside, and
`checkout --patch-plan` takes none (read at the `0.64.0` tag, not measured). F1's Switch row is prikk's refusal
after Confirm, as RFC 045 decision 6 leaves a worktree with changes to prikk.
**Proposed 2026-12-06** by the architect, after prikk 0.64.0's release (published 2026-12-06; the owner
installed it the same day) and prikk's letter 041 (`.git-exclude/upstream/prikk/receive/041-0-64-0-is-out-what-your-json-shows-now.md`).
RFC 080 is reserved for the desktop app's start (`ROADMAP.md`).
**Read** against letter 041, which prikk measured on the published binary, and stikk's code on `main` at `afa9cb7`.
**Checked on the binary, in a fresh scratch repository only** (prikk 0.64.0, its own `HOME`; nothing of a real
repository touched):
- `init` makes **format 10**, as at 0.63;
- **after `chmod +x` of a committed file,** `worktree-status --format json` says `clean: false`, with one change:
  `{"path": "a.txt", "kind": "modified", "detail": "tracked file mode differs from the baseline (now executable)",
  "authoring": "authored", "refusal": null}`;
- `verify --format json` on a clean repository: exit `0`, `verdict.ok: true`, **`warning_counts` has 22 keys**
  (21 at 0.63), the new one `commit_index_stale_entries`.

**Every other "to measure" below is the handoff's.**
**Tracks.**
- RFC 078, the 0.63 re-baseline, whose order and method this follows;
- RFC 063's rule, *every live statement of the range*;
- RFC 078 decision 4 (Verify counts the warnings it doesn't draw);
- RFC 079 decision 9 (the four writers over a stopped run).

**Touches.**
- `crates/stikk-prikk`: the ceiling, and one word in the seam's test (decision 2);
- `crates/stikk-real-binary`: the suite at 0.64 and 0.63, and §3's fixtures;
- the documents that state the range (decision 1);
- `CHANGELOG.md`.

## Summary

**0.64.0 makes the checkouts, `mv` and `branch close` take the repository's lock, and counts a file's mode change as
a change.** No field stikk reads was removed or renamed (041 §1 and §2). **Nothing stikk says misleads at 0.64,** as
far as reading and one scratch repository show:
- **a mode change** reaches stikk as a `modified` entry with prikk's own detail, which the Changes view already
  draws as the entry's note (`parse_json.rs:939`, `view/changes.rs:404`);
- **a stopped run's routes** are prikk's text, which stikk shows verbatim, so the `-delete` form arrives as prikk
  writes it;
- **the new warning kind** is counted by RFC 078 decision 4, whose keys are open;
- **`archive import` and `export`'s new `lock-conflict`** doesn't reach stikk, which runs `bundle import` and
  `bundle export` (`cli_backend.rs:1187`, `:1209`), never `archive`.

**So this RFC is the ceiling, a measured table, and one word in a test.** It's what stikk 0.24.0 needs to stop
telling everyone who installs prikk today that their prikk isn't checked.

## Findings

### F1 — what 0.64 changes in what stikk runs and reads (from letter 041 and stikk's code)

| What changed | Where stikk meets it | Expected |
|---|---|---|
| A mode change is a change (`worktree-status-report-v1`) | Changes, Commit's preview, Switch's preview | drawn as `modified` with prikk's detail; Commit records it; Switch refuses over it, in stikk's words or prikk's |
| `declarations[].mode_changed` follows what `commit` records | the declarations card's *(mode also changes)* | follows prikk's value: no note for a `0600` rename |
| `routes` names `checkout --patch-materialize-delete` | Orientation, and the four writers' block (RFC 079 decision 9) | prikk's route verbatim |
| `commit-index-divergence` means only an entry `commit` would trust; other stale entries are a warning | Verify's verdict and its count of unsaid warnings | prikk's verdict; the new kind counted |
| `ways_out` beside an ok verdict, now documented | Verify (RFC 077's temporaries) | unchanged: 040 §3.1 said it was meant at 0.63 |
| `archive import` and `export` answer `lock-conflict` over a held lock | nowhere: stikk runs `bundle`, never `archive` | nothing to do |
| checkouts, `mv` and `branch close` wait on the lock (`PRIKK_LOCK_WAIT_SECONDS`, 5 s by default) | Switch's plan (`checkout --patch-plan`), Switch, Branch close | the plan is read-only: **measure whether it waits.** A write waits, then shows the lock banner |
| A killed run's new files can be narrower (041 §4); FAT and exFAT record no mode | nothing stikk reads | nothing to do |

### F2 — prikk's question (041 §5)

**Does stikk ever run `init` or `setup`?** No. The seam (`stikk-prikk`'s `cli_backend`) is the only place stikk
starts prikk, and it names neither. **But only `setup` is held by a test:**
`the_command_surface_never_names_key_or_setup` forbids `"setup"`, `"generate"` and `"public"`, not `"init"`. The
suite's fixtures run `init` (`stikk-real-binary/src/support.rs:322`), which is test support, not the seam.

## Decisions

### 1. The ceiling: 0.64, and every live statement of the range

- **`VALIDATED_MAX_MINOR` goes from 63 to 64,** first, so the suite reports what it costs. **The suite runs at 0.64 and
  0.63.** `ceiling-0.64` comes from prikk's published Linux archive, checked against its `.sha256`, never built
  locally. `ceiling-0.63` stays.
- **Every live statement of the range moves with it** (RFC 063's rule), as RFC 078 decision 1 lists them. **The
  evidence is a grep for `0\.63` over those paths,** with each hit left named as history. **A released version's
  record isn't touched** (*Shipped*, *0.X works with*).

### 2. The seam never runs `init`, and a test says so

**Add `"init"` to the words `the_command_surface_never_names_key_or_setup` forbids,** and say why in its message:
stikk opens a repository prikk made, and never makes one. That keeps the answer to 041 §5 true after today.
- **The run that fails it:** a line in `cli_backend` that passes `"init"`.

### 3. Measured, no change expected

**At 0.64, in the suite, each with what stikk shows** (class, message, screen), the exit code, and the `refusal-v1`
id where there is one:
- **a mode-only change** (`chmod +x` of a committed file): the Changes view's entry and note; Commit's preview and its
  result; Switch's preview over it;
- **a declared rename of a file set `0600`:** no *(mode also changes)*;
- **a stopped `-delete` checkout:** the route on Orientation and on each of the four writers' block, verbatim. Make it
  the way prikk's 0.64 tests make it, read from its source at the `0.64.0` tag on GitHub (the local clone is older).
  **If it needs a kill mid-write, say so and stop before building a race;**
- **Verify over a stale commit-index entry `commit` wouldn't trust:** `verdict.ok`, and the entry counted among the
  warnings stikk doesn't draw. The same way: from prikk's tests, or stop and say so;
- **the lock:** whether `checkout --patch-plan` waits on a held lock, and what Branch close shows after the wait.
  prikk declined a lock-holding command for tests (040), and RFC 078 left the live test open. **If the suite has no way
  prikk supports to hold the lock, record that.** 041 §1 says the sentence after the wait is the `lock-conflict`
  sentence stikk already classifies, and RFC 078 §5's unit test holds that sentence.

**A finding is anything stikk shows that misleads,** and it's reported for the architect, not fixed in the handoff.

### 4. What waits for the features batch

Nothing new. 0.64 adds no command or field stikk would show.

## Q1 — When does the dev team take it?

**0.24.0 carries it,** as the authorized scope says (*"a new prikk release gets its own re-baseline RFC first, as
always"*). **The open part is the order with RFC 079's Handoff C,** which is issued today and runs at 0.63.
- **A. After Handoff C is submitted (recommended).**
  - Handoff C is already in the dev team's hands, and it doesn't touch anything 0.64 changes.
  - One handoff open at a time, so neither one's measurements run on the other's half-finished tree.
  - Both land before 0.24.0 is prepared, so the release ships at 0.64.
- **B. First, before Handoff C starts.** That's the scope's *"first"* read literally: C's R pass and suite then run at
  0.64. It holds C until this RFC's handoff is approved.

## What this RFC does not do

- **No new screen, action or sentence of stikk's own.**
- **No band for 0.63's behaviour** (a mode change called clean). No user is on it, and the ceiling moves.
- **No letter of its own.** The answer to 041 §5 is letter 028, drafted for the owner.

## Evidence plan

**One handoff, on acceptance, in Q1's order.**
- **The suite at 0.64 and 0.63,** with §3's states as fixtures, and decision 2's test with its failing run.
- **The range grep** (decision 1), every hit named.
- **`cargo public-api diff`** against 0.23.0 for every published crate. Breaking rows are named from the diff.
- **The local-machine rule** governs every local step.

## Changelog

**For 0.24.0:** the validated ceiling is 0.64.

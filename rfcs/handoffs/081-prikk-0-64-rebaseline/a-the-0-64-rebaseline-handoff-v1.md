# Handoff A — RFC 081: the prikk 0.64 re-baseline (v1)

**Companion to:** [RFC 081](../../accepted/081-prikk-0-64-rebaseline.md), accepted with Q1 answered A: after RFC
079's Handoff C, which was approved 2026-12-07.
**Issued** 2026-12-07, against `main` at `ba8601f`.

> **What this is.** RFC 081's four decisions, in its order. The raise comes first, so the suite reports what it
> costs. It follows RFC 078's Handoff A in method.
>
> **RFC 081 was read against `afa9cb7`.** Handoff C landed since. The lines it cites in `stikk-prikk` haven't
> moved (`cli_backend.rs:1187` and `:1209` are still `bundle import` and `bundle export`), but **read every other
> line it cites again at `ba8601f`** before relying on it.
>
> **The local machine** (`.git-exclude/tasks/dev-team/local-machine-load.md`) governs every local step.
>
> **Sanctioned:**
> - `crates/stikk-prikk`: the ceiling (`version.rs`) and the seam's test (decision 2);
> - `crates/stikk-real-binary`: the suite, and §3's fixtures;
> - `CHANGELOG.md`;
> - **decision 1's range statements:** `README.md`, `crates/stikk/README.md`, `docs/src/index.md`,
>   `docs/src/guide/getting-started.md`, `docs/src/guide/install.md`, `docs/src/contributing/releasing.md`,
>   `ROADMAP.md`'s `NFR-R03`, and `docs/src/reference/requirements.md`'s `ASM-2` (the number, and one clause for
>   RFC 081 at the end of its raise chain, after RFC 078's);
>   - **a range statement anywhere else** (a doc comment that says *validated through 0.63*, for example) may move
>     too, **named in the request** with its file and line;
> - the suite's binaries under `~/.local/share/stikk-test-prikk/`;
> - a new `.git-exclude/reports/081-prikk-0-64-rebaseline/`.
>
> **Not sanctioned:**
> - `stikk-core`, `stikk-app`, `stikk-state`, `stikk-tui` and `stikk-gui`. **No decision changes what stikk
>   shows.** A finding is reported, not fixed (decision 3). If a suite case fails and the fix seems to need one of
>   these, stop and report it with its cause;
> - the floor (0.28), and the workflows. **CI reads the ceiling from `print_version_matrix`**, so the constant moves
>   it there too: check that, don't restate it;
> - `.git-exclude/projects/prikk`, which is read-only and older than 0.64. **Read 0.64 from GitHub** (§0).

## 0. Read first

- **RFC 081, whole.** Its *Checked on the binary* list is the architect's measurement in a scratch repository. The
  suite measures it again.
- **prikk's letter 041** (`.git-exclude/upstream/prikk/receive/041-0-64-0-is-out-what-your-json-shows-now.md`).
- **prikk's release notes for 0.64.0:** `gh api repos/prikk-vcs/prikk/releases/tags/0.64.0 --jq .body`.
- **prikk's JSON page at 0.64.0, the contract:**
  `gh api -H 'Accept: application/vnd.github.raw' 'repos/prikk-vcs/prikk/contents/docs/src/reference/json.md?ref=0.64.0'`.
  It defines `warning_counts` (22 keys at 0.64), the mode-change detail, and the new route.
- **The GitHub API limit is shared with the owner's account.** Fetch each page once, and keep it under the report's
  `sources/`. Watch CI with `gh run watch <id> -i 60`, one watcher at a time, in the background.
- **The suite's binaries note.** Run the suite with `--test-threads=1`.

## 1. The raise, `ceiling-0.64`, and the range (decision 1)

1. **Install `ceiling-0.64`** from prikk's published 0.64.0 Linux archive, checked against the release's own
   `.sha256`. Record the checksum and `prikk --version`. **Don't build prikk yourself.** `ceiling-0.63` stays.
2. **First commit:** `VALIDATED_MAX_MINOR` from 63 to 64 (`crates/stikk-prikk/src/version.rs:228`), and the doc's
   history line: what 0.64 changed that stikk shows (a mode change is drawn as `modified` with prikk's detail).
3. **Run the whole real-binary suite at `ceiling-0.64` and at `ceiling-0.63`,** recording both outputs verbatim.
   - **At 0.64 every `init` makes a format-10 repository.** Confirm it in one fixture with `prikk format show`.
   - **Every failure at 0.64 is a finding,** reported with its cause. None is skipped, and the ceiling isn't moved
     back. **A test whose expectation was 0.63's behaviour** (for example, a mode change read as clean) may follow
     prikk's documented 0.64 behaviour, **named in the request** with what it asserted before and after.
4. **Every live statement of the range,** in the sanctioned files, to *"validated through 0.64.0"* in each
   sentence's own form (the install guide's sample: `prikk 0.64.0`, *"(0.28 through 0.64)"*).
   - **Before committing, `git grep -n '0\.63'` over** `README.md`, `crates/*/README.md`, `docs/src`, `ROADMAP.md`
     and `crates/*/src`. **Name every hit left, and what each one is** (history, a band, a test fixture, a
     released version's record). A released version's record isn't touched (*Shipped*, *0.X works with*).
   - `print_version_matrix` answers `28 64`. Record it.

## 2. The seam never runs `init` (decision 2)

- **Add `"init"` to the words `the_command_surface_never_names_key_or_setup` forbids**
  (`crates/stikk-prikk/src/cli_backend/tests.rs:487`), and say why in its failure message: stikk opens a
  repository prikk made, and never makes one.
  - The test scans the seam's code lines, not its comments, so a comment may still name `init`. **Today no code
    line in the seam's files has `"init"`** (checked at `ba8601f`).
  - **The rename is yours:** if the test's name no longer says what it holds, rename it, and name it in the
    request.
- **The run that fails it:** a code line in `cli_backend` that passes `"init"`, in `fails-without.sh`.
  - The script restores the file, **then checks the tree is clean before it exits.** Nothing is staged while it
    runs.

## 3. Measured, no change expected (decision 3)

**Each in the suite at 0.64.** Record what stikk shows: the class, the message and the screen, the exit code, and
the `refusal-v1` id where there is one.
1. **A mode-only change** (`chmod +x` of a committed file):
   - the Changes view's entry and its note (prikk's detail);
   - Commit's preview, and its result;
   - Switch's preview over it.

   **Unix only:** Windows has no mode bit for this. Gate the case with `#[cfg(unix)]`, and say so in the request.
2. **A declared rename of a file set `0600`:** no *(mode also changes)* on the declarations card. Unix only, as above.
3. **A stopped `-delete` checkout:** the route on Orientation and on each of the four writers' blocks, verbatim (RFC
   079 decision 9).
   - **Make it the way prikk's 0.64 tests make it,** read from its source at the `0.64.0` tag on GitHub. Keep what
     you read under `sources/`.
   - **If it needs a kill mid-write, say so and stop before building a race.**
4. **Verify over a stale commit-index entry that `commit` wouldn't trust:** `verdict.ok`, and the entry counted
   among the warnings stikk doesn't draw (RFC 078 decision 4). The same way: from prikk's tests, or stop and say so.
5. **The lock:**
   - whether `checkout --patch-plan` waits on a held lock;
   - what Branch close shows after the wait.

   prikk declined to give a lock-holding command for tests (letter 040). **If the suite has no way prikk supports
   to hold the lock, record that, and stop there.** RFC 078 §5's unit test already holds the `lock-conflict`
   sentence. If a fixture does hold it, set `PRIKK_LOCK_WAIT_SECONDS` low so the suite stays short, and record the
   value.

**A table:** state, version, class, message, screen, exit code, and the `refusal-v1` id where there is one.

**Expectation: no code change.** **Anything stikk shows that misleads is a finding,** reported for the architect with
its evidence, and **not fixed here.**

## 4. Gates, and the public API

- **All gates,** the rustdoc gate included (never exempted), and `rfc_index`. **The full set once before the push.**
- **The suite at 0.64 and 0.63, green.**
- **`cargo public-api diff`** against 0.23.0 for every published crate, verbatim. **Compute the Breaking rows from
  the diff.** None is expected from this handoff; say so if the diff agrees.
- **`CHANGELOG.md`:** RFC 081's *Changelog* line, in the house style, under the existing `## Unreleased`.

## 5. Submit

`.git-exclude/review-request/081-prikk-0-64-rebaseline-a/review-request-v1.md`:
- §1's outputs, the checksum and the range grep;
- decision 2's test, with its failing run;
- §3's table, and each case you stopped at, with why;
- the public-API diff;
- what it cost the local machine.

**Commits pushed and CI green before you submit.** If your session refuses a push, say so, and don't commit on top of
it.

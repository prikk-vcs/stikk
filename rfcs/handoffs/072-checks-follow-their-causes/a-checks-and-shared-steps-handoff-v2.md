# Handoff A — RFC 072: checks follow their causes, and the release steps are written once (v2)

**Companion to:** [RFC 072](../../accepted/072-checks-follow-their-causes.md), **accepted 2026-11-25**. **Read the
RFC first**: F1–F3 and decisions 1–4. **Covers:** all of it. **0.23.0's increments 4 and 5.** **Not a release.**
**Issued** 2026-12-02. **This replaces v1.** If you've begun v1, keep what's done: v2's §1–§4 are v1's, with the
changes listed below.

**What changed since v1, and why:**
1. **The baseline is gone.** v1 compared the release's outputs with the 0.22.0 tag's trial run `45512394810`, whose
   artifacts were kept until 2026-12-01. The API lists none today. **v2 takes a fresh baseline** at the commit
   before this work (§0).
2. **The owner's licence rule goes into `deny.toml`** (2026-12-02), and **`SECURITY.md` says what's checked** (§1).
3. **The process is today's:** commits pushed and CI green before you submit, as in every handoff since RFC 069.
   v1's *"no branch, push after approval"* is retired.
4. **The local suite runs at the floor and the ceiling as they are now,** 0.28 and 0.60.
5. **The local machine** (`.git-exclude/tasks/dev-team/local-machine-load.md`) governs every local step.

> **What this increment is.** The supply-chain check starts running on the change that can make it fail. The three
> release steps that are copied (the installer fill, the Unix archive packaging and the workspace-version read) are
> written once, as scripts that both the release and its tests call. **Nothing the release produces changes,** and
> the trial's artifacts prove it byte for byte.
>
> **Sanctioned:**
> - `.github/workflows/`: `supply-chain.yml`, `release.yml`, `release-trial.yml`, `build-release.yml` and
>   `installers.yml`;
> - a new `.github/scripts/`;
> - **`deny.toml`, comments only** (§1.4);
> - **`SECURITY.md`, one new section** (§1.5);
> - `docs/src/contributing/releasing.md` and `CHANGELOG.md`.
>
> Anything else: stop and report.

---

## 0. Evidence plan

**First, before any commit of this work: the baseline.**
- Dispatch `release-trial.yml` at `main`'s head as it is, before your first commit.
- Record its run id and the SHA, and download its artifacts into `.git-exclude/reports/072-checks/baseline/`.
- **That run replaces `45512394810` everywhere v1 named it.**

| Question | Level | Evidence in the request |
|---|---|---|
| Do the scripts do exactly what the copies did? | local | each script run beside the step it replaces, on the same inputs, with outputs compared by `sha256sum` (§2.4) |
| Are the release's outputs unchanged? | CI | `release-trial.yml` at your pushed head, against **the baseline run:** the installer files equal by `sha256sum`; for `x86_64-unknown-linux-gnu` and `aarch64-apple-darwin`, the archive listings equal and the `.sha256` line shapes equal. **The version is the same at both SHAs,** so nothing should differ |
| Does the check follow the dependencies? | CI | your push touches `supply-chain.yml` and `deny.toml`, so it starts the check: show the run. A later push that touches no dependency file starts no check: show `gh run list --workflow supply-chain.yml` |
| Do the installers still install? | CI | `installers.yml` at your pushed head: every leg |
| Does the guard still read the version? | local | `.github/scripts/workspace-version.sh` prints the workspace's version. Its next real test is 0.23.0's tag |
| Gates | local | **all eight,** and the local suite at the floor (0.28) and the ceiling (0.60) |

**Run `actionlint` if it's available.** If it isn't, say so, as at RFC 066.

## 1. Commit 1: the supply-chain check follows the dependencies, and the licence rule is written down

`supply-chain.yml`:
1. **`on:`**
   - `push`, with `branches: [main]` and `paths:` `Cargo.lock`, `**/Cargo.toml`, `deny.toml` and
     `.github/workflows/supply-chain.yml`;
   - `workflow_dispatch`.

   **No `schedule:`, no `pull_request`.**
2. **`permissions: contents: read`** at the top.
3. **The header comment is rewritten.** Keep it short and true:
   - why a dependency change is the trigger: a red run then always names its cause;
   - that every prep still dispatches it at the SHA to be tagged, as the release gate;
   - that new advisories between releases come from **GitHub's Dependabot vulnerability alerts, which are enabled on
     the repository** (measured 2026-12-02: `GET /repos/prikk-vcs/stikk/vulnerability-alerts` answers 204);
   - that **RFC 020 Q1 was answered by the owner on 2026-11-25: no schedule** (RFC 072).
4. **`deny.toml`'s `[licenses]` comment states the owner's rule** (2026-11-24, refined 2026-12-02). **Comments only:
   the `allow` list doesn't change.**
   - stikk is Apache-2.0;
   - a dependency's licence must be permissive, or **MPL-2.0**;
   - **a crate licensed only under GPL or LGPL is never accepted;**
   - **an `OR` expression is taken under its permissive option,** which is how cargo-deny reads it. Name the two in
     the tree today:
     - `self_cell`: Apache-2.0 OR GPL-2.0-only, through the desktop app's text engine;
     - `r-efi`: MIT OR Apache-2.0 OR LGPL-2.1-or-later, UEFI targets only, through build-dependencies;
   - **MPL-2.0 joins `allow` only when a crate needing it joins the tree,** with that crate named beside it, as the
     list's existing rule says.

   **The run that fails it,** shown once and not committed: add a GPL-only licence expression to a scratch copy of
   the tree's metadata, or point `cargo deny check licenses` at a scratch crate that declares `GPL-3.0-only`. The
   check must refuse it.
5. **`SECURITY.md` gains a section, `## Dependencies`,** after *Scope*. It says what's true once this commit is
   pushed:
   > Every dependency, its licence and its known security advisories (the RustSec database, at any depth in the
   > tree) are checked with `cargo-deny` whenever the dependencies change, and before each release. stikk is
   > Apache-2.0: a dependency's licence must be permissive or MPL-2.0, and a dependency licensed only under GPL or
   > LGPL is never accepted.

   **Not `cargo-audit`:** it isn't run, and cargo-deny's advisory check reads the same RustSec database. **Don't
   name a tool the project doesn't run.**

## 2. Commit 2: the release steps, written once

**Unchanged from v1:**
1. **`.github/scripts/workspace-version.sh`:** prints the `stikk` package's version. The body is the guard's
   `cargo metadata --no-deps --format-version 1 | jq -r '.packages[] | select(.name=="stikk") | .version'`.
   - `release.yml`'s guard calls it, and **its comparison and its outputs stay exactly as they are**;
   - `release-trial.yml`'s first job calls it.
2. **`.github/scripts/fill-installers.sh <out-dir> <stikk-version> <prikk-floor> <prikk-version> <file>...`:** for each
   `scripts/<file>`:
   - writes `<out-dir>/<file>` with the three `sed` substitutions as they're written today;
   - `chmod +x` for the `.sh` files;
   - **fails, naming the file, if any placeholder survives.**

   `build-release.yml`'s installer job calls it, and keeps its own `.sha256` step after it. `installers.yml`'s three
   fill steps call it too: the shell scripts, the PowerShell scripts (in `bash`, as today) and the glibc leg.
3. **`.github/scripts/package-unix.sh <version> <target> <binary>`:**
   - makes `stikk-<version>-<target>/` holding the binary, `README.md`, `LICENSE` and `CHANGELOG.md`;
   - makes the `.tar.gz`, and its `.sha256` with `sha256sum`, or `shasum -a 256` where that's missing;
   - prints the two file names, one per line.

   `build-release.yml`'s *Package (unix)* step calls it, and sets `ASSET` and `ASSET_SHA` from what it prints.
   `installers.yml`'s glibc leg calls it **with the published version's name, as its comment explains** (its two
   versions). **Keep that comment.**
4. **Prove each script against the step it replaces, before any workflow uses it.** On this machine, run the old
   `sed` loop and the new script on the same inputs, then the old packaging lines and the new script on one built
   binary. Compare the filled files and the archives' listings by `sha256sum`, and show the outputs.
5. **Scripts are POSIX `sh`,** with `set -eu`, and no Bash-only syntax. The Windows legs run them through `bash`, as
   they do today.
6. **The Windows *Package (windows)* step stays where it is,** written once in PowerShell. `installers.yml` downloads
   the published zip and never packages one (RFC 072 decision 2).

## 3. Commit 3: the triggers and the text

1. **`release-trial.yml`'s and `installers.yml`'s `paths:`** gain `.github/scripts/**`.
2. **Each comment that says *"the way build-release.yml does"* or *"exactly as …"* (`installers.yml`)** now names the
   script it calls.
3. **`releasing.md`:** where it lists what a prep runs, say that the supply-chain check also runs on every dependency
   change, and still gates the release.
4. **`CHANGELOG.md`, `## Unreleased`, `### Changed`:** the RFC's line, and one line for `SECURITY.md`'s new section.

## 4. The traps

1. **No change to what's produced.** If a filled installer's `sha256sum` differs from the baseline's, stop and
   report.
2. **The guard's behaviour doesn't change.** It compares the tag with the version and stops the release on a
   mismatch, exactly as now.
3. **No placeholder check is lost.** `build-release.yml` refused a surviving placeholder, and so did one of
   `installers.yml`'s legs. The script refuses it for every caller.
4. **`.github/scripts/`, not `scripts/`.** `scripts/` holds the shipped installer templates, and helpers don't belong
   beside them.
5. **Nothing here tags, releases or publishes.** `release.yml` runs on a tag, and no tag is made.

## 5. Submit

**Commits pushed and CI green before you submit,** with the evidence §0 lists:
- the baseline run and the trial run at your head, compared;
- the supply-chain run your push started, and the `gh run list` showing a later push started none;
- every `installers.yml` leg;
- §1.4's failing run;
- §2.4's comparisons;
- all eight gates and the suite at 0.28 and 0.60;
- `actionlint`, or why not;
- what it cost the local machine.

**Package it to** `.git-exclude/review-request/072-checks-follow-their-causes-a/review-request-v1.md`. If your session
refuses a push, say so, and don't commit on top of it.

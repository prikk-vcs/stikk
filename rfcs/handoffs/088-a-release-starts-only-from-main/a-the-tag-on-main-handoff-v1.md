# Handoff A — RFC 088: a release starts only from a commit on `main` (v1)

**Companion to:** [RFC 088](../../accepted/088-a-release-starts-only-from-main.md), accepted 2026-12-27.
**Issued** 2026-12-27, against `main` at the commit that issues it.
**Taken after RFC 086 Handoff B v2,** which is yours now. It's small, and it must be on `main` before the 0.24.0 tag.

> **What this is.** §1 is one script and the two workflows that run it. §2 is the release documents. Nothing in the
> app changes.
>
> **Your report:** `.git-exclude/reports/088-a-release-starts-only-from-main/`. Copy `gates.sh`, `fresh.sh` and
> `fails-without.sh` from `086-prikk-0-69-rebaseline-b/`, and fix every header label.
>
> **The local machine** (`.git-exclude/tasks/dev-team/local-machine-load.md`) governs every local step.
>
> **Sanctioned:**
> - a new `.github/scripts/tag-on-main.sh`, and its test;
> - `.github/workflows/release.yml`: the `guard` job, and the header and `crates` comments that suggest a reviewer;
> - `.github/workflows/release-trial.yml`: the job that runs `workspace-version.sh`, or one beside it;
> - `.github/workflows/aur.yml`: the `push` job's comment that suggests a reviewer, and nothing else;
> - the workflow that runs the test in CI (§1), if one must change to run it;
> - `docs/src/contributing/releasing.md`, and `CHANGELOG.md`.
>
> **Not sanctioned:**
> - **the repository's settings:** environments, rulesets, secrets, variables. Read them only, and never a secret's
>   value;
> - **pushing a tag, or a branch that would run `release.yml`;**
> - pinning actions to commit SHAs (RFC 088, *What this RFC does not do*);
> - any crate.

## 0. Carried

- **`gates.sh` runs `literal_guard` on its own, and reads `fonts.sh`'s records** (RFC 086 B §0). This handoff changes
  no window, so state that `fonts.sh` isn't run, and why.
- **`real-binary.yml`'s two maker binaries stay carried.** This handoff doesn't touch that workflow.

## 1. The guard refuses a tag whose commit isn't on `main` (decision 1)

- **`.github/scripts/tag-on-main.sh <commit>`:**
  - fetches `main` from `origin` with enough history to answer (say how much, and why it's enough);
  - exits 0 if the commit is `origin/main`'s tip or an ancestor of it (`git merge-base --is-ancestor`);
  - otherwise prints `::error::` with RFC 088's sentence, the short id filled in, and exits non-zero;
  - a fetch that fails is an error with its own words, never a pass.
- **`release.yml`'s `guard`** runs it on `$GITHUB_SHA`, after the version check, in the same job. `actions/checkout`
  fetches one commit by default: give the step the history it needs, and no more than the script asks for.
- **`release-trial.yml`** runs it on the commit the trial started from, so the weekly trial reads the release's rule.
  On `main` it passes. Say what it does when the trial is started by hand from another branch, and why that's right.
- **A refused tag is left alone.** The script deletes and moves nothing.

**Tests:**
- **(script)** a scratch repository made by the test, with `main` and a side branch, standing in for `origin`:
  `main`'s tip passes; an older commit on `main` passes; a commit only on the side branch fails, with the sentence; a
  remote that can't be fetched fails, with its own words;
- **the run that fails it,** in `fails-without.sh`: the ancestry check replaced by `true`, so the side-branch case
  passes, and the test fails;
- **(CI)** the test runs in CI on every change to `.github/scripts/`. Name the workflow and the job. If none runs
  scripts' tests today, add a job to the workflow closest in purpose, and say why that one.

## 2. The documents say how a release is guarded (decision 2)

- **`releasing.md`'s *One-time setup*:** step 3's *"(Recommended) Add a manual approval gate"* is replaced by:
  - the three environments and their deployment rules (RFC 088 F1's table), and the two read-only lines that show
    them (`gh api repos/prikk-vcs/stikk/environments …` and `…/deployment-branch-policies`);
  - that no reviewer is configured, because the owner's authorization before the tag is the release's human act;
  - that a tag must be on a commit already on `main`, and what the guard says if it isn't.
- **The release flow's list** (the numbered steps further down) gains the check, where the guard is named.
- **The comments** in `release.yml` (the header, and the `crates` job) and `aur.yml` (the `push` job) that suggest a
  reviewer say instead, in a line each, that the environment is guarded by its deployment rule and the owner's
  authorization is the human act.
- **Grep** the workflows and `docs/` for `reviewer` and `approval`, and show what's left and why each stays.

## 3. Gates

- **All gates once before the push,** the rustdoc gate included (never exempted), `rfc_index` and `literal_guard`.
  The crates don't change, so say which gates confirm that and how long they took.
- **`actionlint`** over the three changed workflows, if it's installed or can be run without installing anything
  system-wide. If not, say so, and say what checked the YAML instead.
- **After the push:**
  - CI green, every job, read from the run's own conclusion;
  - `release-trial.yml` runs on the push (its `paths` include `.github/scripts/**` and itself). Read its conclusion,
    and quote the line where the new step passed.
- **`CHANGELOG.md`:** RFC 088's line under `## Unreleased`, `### Changed`. `git diff` the file's `^## ` lines against
  `main`, and show the result.

## 4. Submit

`.git-exclude/review-request/088-a-release-starts-only-from-main-a/review-request-v1.md`:
- the script, and how much history it fetches and why;
- the test's four cases, and the failing run;
- where CI runs the test, and the trial's run with the passing line;
- §2's diff and the grep;
- what it cost the local machine.

**Commits pushed and CI green before you submit,** every job, read from the run's own conclusion. If your session
refuses a push, say so, and don't commit on top of it.

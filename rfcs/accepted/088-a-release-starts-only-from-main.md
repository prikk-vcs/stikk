# RFC 088 — A release starts only from a commit on `main`

**Status.** **Accepted by the project owner 2026-12-27** (*"Authorized."*). The decisions are the architect's
recommendations, made the same day after omriss's letter on its release pipeline. Scheduled for 0.24.0, so the
0.24.0 tag is the first to pass the new check.
[Handoff A](../handoffs/088-a-release-starts-only-from-main/a-the-tag-on-main-handoff-v1.md), issued 2026-12-27, is
taken after RFC 086's Handoff B v2. **Handoff A v1 was approved 2026-12-27** (`946e884..652cae3`).

**Read** against:
- omriss's letter of 2026-12-26 to the app teams (`.git-exclude/upstream/omriss/receive/`): §1's `verify` job
  (*"The tagged commit is an ancestor of `main`"*), §2's environments, and lessons 1 to 3;
- the repository's settings, read on 2026-12-26 and 2026-12-27: environments, collaborators, rulesets;
- the environment-rule probe (`.git-exclude/reports/075-stores/architect/env-rule-probe.txt`);
- `.github/workflows/release.yml`, `aur.yml` and `release-trial.yml`, and `docs/src/contributing/releasing.md`, on
  `main` at the commit that issues this RFC.

**Touches:** `release.yml`'s guard, one new script under `.github/scripts/`, `release-trial.yml`, the reviewer comments
in `release.yml` and `aur.yml`, and `releasing.md`.

## Summary

**A version tag on any commit starts a release today,** and nothing published can be taken back. stikk will refuse a
tag whose commit isn't on `main`, before anything is published. The release documents will say how the environments
are guarded, and that the release's one human act is the owner's authorization.

## Findings

### F1 — The environments are guarded (done 2026-12-27, in settings)

| Environment | Deploys from | Holds |
|---|---|---|
| `release` | version tags (`[0-9]*.[0-9]*.[0-9]*`) | nothing stored; crates.io's trusted publisher names it |
| `aur` | version tags, and `main` | `AUR_SSH_PRIVATE_KEY` |
| `microsoft-store` | version tags (set by the owner, 2026-12-26) | the five Store secrets |

**Until 2026-12-27, `release` and `aur` accepted any branch.** A workflow pushed on a branch that named them could ask
crates.io for a publishing token, or read the AUR key. The rules were added on the owner's authorization (*"Yes."*),
and proved as omriss's letter does. A one-file branch, `0.0.0-env-probe`, was refused by all three environments
before any step ran, and a control environment with the same pattern as a branch rule accepted it. Everything the
probe made was then deleted.

### F2 — A tag on any commit publishes it

`release.yml`'s `guard` checks one thing: the tag equals the workspace version. **Every publishing job needs
`guard`:** `release`, `crates`, `build` and the AUR call. So a version tag pushed on a commit that never reached `main`
would publish that commit: the GitHub Release, the crates, the binaries and the AUR packages. A tag on an unmerged
branch, or on a local commit, is an easy mistake, and none of what follows can be undone.

**`main` can't be rewritten.** The `default` ruleset forbids deleting `main`, force-pushing it, and merge commits on it,
with no one allowed to bypass. So once a commit is on `main`, it stays there.

### F3 — A rule on who may create tags would guard nobody

The repository's only collaborator is `nabbisen`, an admin, and the owner, the architect and the dev team all act
through that account. A tag rule that admins may bypass stops no one. One that no one may bypass stops the owner's
own release tag. Either is a gate that guards nothing (omriss's lesson 1).

### F4 — The documents recommend a second approval

- `releasing.md` (*One-time setup*, step 3): *"(Recommended) Add a **manual approval gate** … The `crates` job then
  waits for a click before any publish."*
- `release.yml`'s header and its `crates` job, and `aur.yml`'s `push` job, say the same in comments.
- **No reviewer is configured,** and none of these documents mentions the deployment rules.

The release's human act is the owner's authorization, given in words before the tag. Only the owner authorizes
releases and tags. A reviewer's click would be the same decision taken twice.

## Decisions

### 1. The guard refuses a tag whose commit isn't on `main`

- **One script,** `.github/scripts/tag-on-main.sh`. It takes a commit and answers whether that commit is an ancestor of
  `origin/main`, or is its tip, after fetching `main`. It exits non-zero with stikk's sentence otherwise:
  *"the tagged commit <short id> is not on main: a release starts only from a commit already on main."*
- **`release.yml`'s `guard` runs it** on the tagged commit, beside the version check. Every publishing job already
  needs `guard`, so nothing is published from a refused tag.
- **`release-trial.yml` runs it too,** on the commit it was started from, as it runs `workspace-version.sh` (RFC 072
  decision 2). The weekly trial then reads the release's own rule, not a copy of it.
- **A refused tag stays as it is.** The guard doesn't delete it: deleting or moving a tag is the owner's act.

### 2. The documents say how a release is guarded

- **`releasing.md`'s *One-time setup* says:**
  - the three environments and their deployment rules, as in F1, and the read-only `gh api` lines that show them;
  - that no reviewer is configured, because the owner's authorization before the tag is the release's human act;
  - that a tag must be on a commit already on `main`.
- **The comments in `release.yml` and `aur.yml`** that suggest adding reviewers say the same, in a line each.

## What this RFC does not do

- **No rule on who may create tags** (F3).
- **No change to the environments.** They were set in F1, and the documents describe them.
- **Nothing for the Microsoft Store.** Its jobs are RFC 075's.
- **No pinning of actions to commit SHAs** (omriss's rule 5). That's a supply-chain question for its own RFC.

## Evidence plan

**One handoff.**
- **Decision 1:**
  - **(script)** a scratch repository with `main` and a side branch: `main`'s tip passes, an older commit on `main`
    passes, and a commit only on the side branch fails with the sentence;
  - **the run that fails it:** the check removed, so the side-branch commit passes. The test reads that as a release
    from a commit not on `main`;
  - **(CI)** the test runs in CI, and `release-trial.yml` runs green on `main` after the push.
- **Decision 2:** the documents' diff, and a grep showing no comment still suggests a reviewer.

## Changelog

**For 0.24.0,** under `### Changed`, as earlier changes to the release workflow are recorded:
- **a release starts only from a commit already on `main`:** a version tag on any other commit is refused before
  anything is published.

#!/bin/sh
# **A release starts only from a commit already on `main`** (RFC 088 decision 1).
#
#     tag-on-main.sh <commit>
#
# `release.yml`'s `guard` runs this on the tagged commit, beside the version check, and every
# publishing job needs `guard` -- so nothing is published from a tag this refuses.
# `release-trial.yml` runs it on the commit the trial started from, so the weekly trial reads the
# release's own rule rather than a copy of it (RFC 072 decision 2's discipline).
#
# **What it answers:** is this commit `origin/main`'s tip, or an ancestor of it?
#
#   exit 0  -- it is. The line says which of the two, for whoever reads the log.
#   exit 1  -- it is not, and the sentence RFC 088 writes is printed as a GitHub `::error::`.
#              **The tag is left exactly as it is.** Deleting or moving a tag is the owner's act,
#              and this script does neither -- it reads, and answers.
#   exit 2  -- the question could not be answered: no commit given, a commit this repository does
#              not have, no `main` on the remote, or a fetch that failed. **A check that cannot
#              read `main` is an error, never a pass** -- that is the whole point of having it.
#
# **How much history it fetches, and why that is enough.** One ref, `refs/heads/main`, and no tags.
# `actions/checkout` fetches a single commit, so `origin/main` is usually absent at the start and
# the fetch is what makes the answer possible at all. Measured on depth-1 clones (2026-12-27):
#
#   - a plain `git fetch` of `main` brings its history down to the commit the clone already has --
#     2 commits where the tagged commit was `main~1`, 4 where it was `main~3` -- because git will
#     not leave a broken graph behind. Enough to find the commit when it is there, and silent
#     about what it did not fetch;
#   - so where the repository is shallow, that one ref is **unshallowed** instead: main's complete
#     history, and nothing else. Measured, 5 of 5 commits, `git fsck --connectivity-only` clean
#     afterwards, and a commit only on a side branch still answered correctly.
#
# The walk runs **from `origin/main`**, never from the tagged commit, so none of the tagged
# commit's own history is needed and none is fetched for it.
set -eu

say() { printf '%s\n' "$*"; }

commit=${1:-}
if [ -z "$commit" ]; then
  say "::error::tag-on-main.sh needs the commit to check: tag-on-main.sh <commit>"
  exit 2
fi

full=$(git rev-parse --verify --quiet "${commit}^{commit}" || true)
if [ -z "$full" ]; then
  say "::error::tag-on-main.sh cannot read the commit ${commit}: this repository does not have it, so whether it is on main was not answered."
  exit 2
fi
short=$(git rev-parse --short "$full")

# `--unshallow` on a repository that is already complete is an error, so which fetch to run is
# decided here rather than guessed at.
if [ "$(git rev-parse --is-shallow-repository)" = true ]; then
  fetch_main() { git fetch --no-tags --unshallow origin "+refs/heads/main:refs/remotes/origin/main"; }
else
  fetch_main() { git fetch --no-tags origin "+refs/heads/main:refs/remotes/origin/main"; }
fi

if ! fetch_main; then
  say "::error::tag-on-main.sh could not fetch main from origin, so whether ${short} is on main was not answered. Nothing is published from an unanswered check."
  exit 2
fi

tip=$(git rev-parse --verify --quiet refs/remotes/origin/main || true)
if [ -z "$tip" ]; then
  say "::error::tag-on-main.sh fetched origin but found no main there, so whether ${short} is on main was not answered."
  exit 2
fi

# **One question, asked once.** A commit is its own ancestor as far as `--is-ancestor` is
# concerned, so this covers the tip as well; which of the two it is only changes what is said.
if git merge-base --is-ancestor "$full" "$tip"; then
  if [ "$full" = "$tip" ]; then
    say "the tagged commit ${short} is main's tip."
  else
    say "the tagged commit ${short} is on main, $(git rev-list --count "${full}..${tip}") commit(s) behind its tip."
  fi
  exit 0
fi

say "::error::the tagged commit ${short} is not on main: a release starts only from a commit already on main."
exit 1

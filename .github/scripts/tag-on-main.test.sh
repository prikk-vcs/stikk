#!/bin/sh
# **The guard's own test** (RFC 088 decision 1): a scratch repository with `main` and a side
# branch, standing in for `origin`, and the answers `tag-on-main.sh` has to give -- the four the
# evidence plan asks for, and two more in a shallow clone, which is the only kind CI ever has.
#
#     tag-on-main.test.sh
#
# It makes everything it reads under `mktemp -d` and removes it on the way out, whatever happens.
# It never touches this repository, and never the machine's own git configuration: `GIT_CONFIG_*`
# are pointed at `/dev/null` so the test measures git's behaviour and not whatever the person
# running it happens to have set (a global `commit.gpgsign`, an `init.defaultBranch`, a hook path).
#
# Run by CI's `the release scripts' own tests` job on every push and every pull request.
set -eu

HERE=$(cd "$(dirname "$0")" && pwd)
SCRIPT=$HERE/tag-on-main.sh
[ -x "$SCRIPT" ] || { printf '%s\n' "no executable $SCRIPT"; exit 2; }

WORK=$(mktemp -d) || exit 2
trap 'rm -rf "$WORK"' EXIT INT TERM HUP

GIT_CONFIG_GLOBAL=/dev/null
GIT_CONFIG_SYSTEM=/dev/null
GIT_TERMINAL_PROMPT=0
export GIT_CONFIG_GLOBAL GIT_CONFIG_SYSTEM GIT_TERMINAL_PROMPT

failures=0

# **A case is its exit status and its words, both.** A guard that refuses for the wrong reason, or
# passes while printing an error, would satisfy either one alone.
case_is() { # case_is <label> <dir> <commit> <want exit> <want text>
  label=$1
  dir=$2
  commit=$3
  want=$4
  words=$5
  printf '\n--- %s\n' "$label"
  out=$(cd "$dir" && "$SCRIPT" "$commit" 2>&1) && got=0 || got=$?
  printf '%s\n' "$out" | sed 's/^/    /'
  printf '    exit %s (expected %s)\n' "$got" "$want"
  if [ "$got" != "$want" ]; then
    printf 'FAILED: %s -- exit %s, expected %s\n' "$label" "$got" "$want"
    failures=$((failures + 1))
    return 0
  fi
  case $out in
    *"$words"*) : ;;
    *)
      printf 'FAILED: %s -- the answer does not say: %s\n' "$label" "$words"
      failures=$((failures + 1))
      ;;
  esac
}

# ---------------------------------------------------------------- the scratch origin
#
# `main` with three commits, and a side branch off `main~1` -- so the side commit is in the clone
# (a clone fetches every branch, as a tag pushed on an unmerged branch would be on the remote) and
# is on no part of `main`'s history.
git init -q -b main "$WORK/origin"
(
  cd "$WORK/origin"
  git config user.email stikk-test@example.invalid
  git config user.name "stikk test"
  git config commit.gpgsign false
  i=1
  while [ "$i" -le 3 ]; do
    printf 'line %s\n' "$i" >"f$i.txt"
    git add .
    git commit -q -m "commit $i"
    i=$((i + 1))
  done
  git checkout -q -b side main~1
  printf 'only here\n' >side.txt
  git add .
  git commit -q -m "a commit only on the side branch"
  git checkout -q main
)
git clone -q "file://$WORK/origin" "$WORK/work"

TIP=$(git -C "$WORK/work" rev-parse origin/main)
OLDER=$(git -C "$WORK/work" rev-parse 'origin/main~2')
SIDE=$(git -C "$WORK/work" rev-parse origin/side)
SIDE_SHORT=$(git -C "$WORK/work" rev-parse --short origin/side)

case_is "main's tip passes" "$WORK/work" "$TIP" 0 "is main's tip"
case_is "an older commit on main passes" "$WORK/work" "$OLDER" 0 "is on main"

# **The refused case also has to leave the tag alone** (decision 1's last line), so there is a tag
# on that commit while the guard runs, and it is read again afterwards.
git -C "$WORK/work" tag 9.9.9 "$SIDE"
case_is "a commit only on the side branch is refused" "$WORK/work" "$SIDE" 1 \
  "the tagged commit $SIDE_SHORT is not on main: a release starts only from a commit already on main."
still=$(git -C "$WORK/work" rev-parse --verify --quiet 'refs/tags/9.9.9' || true)
if [ "$still" = "$SIDE" ]; then
  printf '    the refused tag is still there, on the same commit\n'
else
  printf 'FAILED: the refused tag was moved or deleted: %s\n' "${still:-<gone>}"
  failures=$((failures + 1))
fi

# **A remote that cannot be fetched is an error, not a pass.** The clone is made first, so the
# commits are all there and only the remote is gone -- which is the shape of the real failure
# (a network or permission fault at tag time), and the one a guard must not read as a yes.
git clone -q "file://$WORK/origin" "$WORK/unreachable"
git -C "$WORK/unreachable" remote set-url origin "file://$WORK/no-such-repository"
case_is "a remote that cannot be fetched is refused" "$WORK/unreachable" "$TIP" 2 \
  "could not fetch main from origin"

# ---------------------------------------------------------------- the shallow pair
#
# **The branch CI actually takes.** `actions/checkout` fetches one commit, so on a runner the
# repository is shallow and the script unshallows `main` alone -- the four cases above all run in
# a complete clone and never reach that path. These two are a depth-1 clone of a tag, which is
# exactly what a release run holds: one at a commit on `main`, one at a commit that is only on the
# side branch, so the deepening cannot turn a refusal into a pass.
git -C "$WORK/origin" tag 0.9.0 'main~2'
git -C "$WORK/origin" tag 0.8.0 side
git clone -q --depth 1 --branch 0.9.0 "file://$WORK/origin" "$WORK/shallow-on-main" 2>/dev/null
git clone -q --depth 1 --branch 0.8.0 "file://$WORK/origin" "$WORK/shallow-off-main" 2>/dev/null
printf '\n(the two clones below are shallow: %s, %s)\n' \
  "$(git -C "$WORK/shallow-on-main" rev-parse --is-shallow-repository)" \
  "$(git -C "$WORK/shallow-off-main" rev-parse --is-shallow-repository)"
case_is "a shallow clone of an older commit on main passes" "$WORK/shallow-on-main" \
  "$(git -C "$WORK/shallow-on-main" rev-parse HEAD)" 0 "is on main"
case_is "a shallow clone of the side commit is refused" "$WORK/shallow-off-main" \
  "$(git -C "$WORK/shallow-off-main" rev-parse HEAD)" 1 \
  "is not on main: a release starts only from a commit already on main."

printf '\n'
if [ "$failures" -eq 0 ]; then
  printf 'tag-on-main.sh: every case answered as it must\n'
  exit 0
fi
printf 'tag-on-main.sh: %s case(s) failed\n' "$failures"
exit 1

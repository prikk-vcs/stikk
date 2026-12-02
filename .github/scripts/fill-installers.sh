#!/bin/sh
# **The installer fill, written once** (RFC 072 decision 2).
#
# `scripts/*` are templates with three placeholders. `build-release.yml` fills them for the
# release, and `installers.yml` fills them three more times to test the installers with the
# templates of the commit under test -- four copies of the same substitution, which is RFC 066
# F3's finding: a copy tests itself, not the release.
#
# Usage:
#   fill-installers.sh <out-dir> <stikk-version> <prikk-floor> <prikk-version> <file>...
#
# For each <file> it reads `scripts/<file>`, writes `<out-dir>/<file>` with the three
# substitutions, makes a `.sh` executable, and **refuses, naming the file, if a placeholder
# survives** -- no published script may carry one, and every caller gets that check from here.
#
# The caller's own steps stay its own: `build-release.yml` checksums each filled file afterwards,
# and `installers.yml` runs the filled scripts.
set -eu

if [ "$#" -lt 5 ]; then
  echo "usage: $0 <out-dir> <stikk-version> <prikk-floor> <prikk-version> <file>..." >&2
  exit 2
fi

out_dir="$1"
stikk_version="$2"
prikk_floor="$3"
prikk_version="$4"
shift 4

mkdir -p "$out_dir"

for f in "$@"; do
  sed -e "s/@STIKK_VERSION@/${stikk_version}/g" \
      -e "s/@PRIKK_FLOOR@/${prikk_floor}/g" \
      -e "s/@PRIKK_VERSION@/${prikk_version}/g" \
      "scripts/$f" > "$out_dir/$f"
  case "$f" in
    *.sh) chmod +x "$out_dir/$f" ;;
  esac
  # The same three placeholders the callers grepped for, as three patterns rather than one BRE
  # alternation: `\|` is a GNU extension, and these scripts run on macOS runners too.
  if grep -q -e '@STIKK_VERSION@' -e '@PRIKK_FLOOR@' -e '@PRIKK_VERSION@' "$out_dir/$f"; then
    echo "::error::$f still holds a placeholder after substitution"
    exit 1
  fi
done

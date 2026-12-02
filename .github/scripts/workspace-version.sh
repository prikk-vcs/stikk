#!/bin/sh
# **The workspace version, read in one place** (RFC 072 decision 2).
#
# `release.yml`'s `guard` compares the tag against this answer and refuses a tag that disagrees;
# `release-trial.yml` builds the version a tag would build. The command used to be written out in
# both files, so the trial read its own copy of the release's rule (RFC 066 F3, carried in
# `release-trial.yml`'s own comment until now).
#
# It prints the version of the `stikk` package -- the launcher, which carries the workspace
# version -- and nothing else, so a caller can take it with `$( )`.
set -eu

cargo metadata --no-deps --format-version 1 \
  | jq -r '.packages[] | select(.name=="stikk") | .version'

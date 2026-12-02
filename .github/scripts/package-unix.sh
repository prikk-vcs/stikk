#!/bin/sh
# **The Unix release archive, packaged once** (RFC 072 decision 2).
#
# `build-release.yml`'s *Package (unix)* step is what a release publishes; `installers.yml`'s
# glibc leg packaged the same archive again, by hand, to serve it from a local mirror -- the
# second of RFC 066 F3's copies.
#
# Usage:
#   package-unix.sh <version> <target> <binary>
#
# It makes `stikk-<version>-<target>/` holding the binary, README.md, LICENSE and CHANGELOG.md,
# the `.tar.gz` beside it, and the checksum line in the shape every other asset uses
# (`sha256sum`, or `shasum -a 256` where that is missing -- macOS runners have no `sha256sum`).
# **It prints the two file names, one per line**, so a caller can set its own variables from them.
#
# The directory must not already exist: `mkdir` without `-p` refuses rather than packaging a
# directory something else filled.
set -eu

if [ "$#" -ne 3 ]; then
  echo "usage: $0 <version> <target> <binary>" >&2
  exit 2
fi

version="$1"
target="$2"
binary="$3"

dist="stikk-${version}-${target}"
mkdir "$dist"
cp "$binary" "$dist/"
cp README.md LICENSE CHANGELOG.md "$dist/"
tar -czf "${dist}.tar.gz" "$dist"
if command -v sha256sum >/dev/null; then
  sha256sum "${dist}.tar.gz" > "${dist}.tar.gz.sha256"
else
  shasum -a 256 "${dist}.tar.gz" > "${dist}.tar.gz.sha256"
fi

echo "${dist}.tar.gz"
echo "${dist}.tar.gz.sha256"

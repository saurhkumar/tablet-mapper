#!/usr/bin/env bash
# Stamp a release version into Cargo.toml and Cargo.lock for this build only
# (nothing is committed). Used by .github/workflows/release.yml.
# Usage: set-version.sh 0.1.3
set -euo pipefail
VERSION="$1"
if ! [[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "not a version: $VERSION" >&2
  exit 1
fi
# First `version = ` line in Cargo.toml is the package version.
perl -0pi -e 's/^version = "[^"]*"/version = "'"$VERSION"'"/m' Cargo.toml
# The tablet-mapper entry in Cargo.lock (line endings may be CRLF on Windows).
perl -0pi -e 's/(name = "tablet-mapper"\r?\nversion = )"[^"]*"/$1"'"$VERSION"'"/' Cargo.lock
grep -m1 '^version' Cargo.toml

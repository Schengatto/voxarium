#!/usr/bin/env bash
# Prepares a version: Cargo.toml, Cargo.lock and changelog. Usage: set-version.sh 1.2.0
set -euo pipefail
new=$1 today=$(date +%F) repo=https://github.com/Schengatto/voxarium
[[ $new =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]] || { echo "Not a version: $new" >&2; exit 1; }
grep -qF "## [$new]" CHANGELOG.md && { echo "$new is already in the changelog" >&2; exit 1; }
old=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
perl -0pi -e 's/^version = "\Q'"$old"'\E"/version = "'"$new"'"/m' Cargo.toml
perl -0pi -e 's/(name = "voxarium"\nversion = )"[^"]*"/$1"'"$new"'"/' Cargo.lock
NEW=$new TODAY=$today REPO=$repo perl -0pi -e 's/## \[Unreleased\]\n/## [Unreleased]\n\n## [$ENV{NEW}] - $ENV{TODAY}\n/; s/^\[Unreleased\]: .*$/[Unreleased]: $ENV{REPO}\/compare\/v$ENV{NEW}...main\n[$ENV{NEW}]: $ENV{REPO}\/releases\/tag\/v$ENV{NEW}/m' CHANGELOG.md
.github/scripts/release-notes.sh "$new" >/dev/null
echo "$old -> $new. Review the changelog, commit, push, then run the Build workflow with \"publish\"."

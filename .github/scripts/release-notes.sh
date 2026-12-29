#!/usr/bin/env bash
# Prints the section of CHANGELOG.md about a version. Usage: release-notes.sh 1.2.0
set -euo pipefail
notes=$(awk -v v="$1" '/^## \[/ { on = index($0, "## [" v "]") == 1; next } /^\[.*\]: / { on = 0 } on' CHANGELOG.md | sed '/./,$!d')
[ -n "$notes" ] || { echo "::error::CHANGELOG.md has no notes for $1" >&2; exit 1; }
printf '%s\n' "$notes"

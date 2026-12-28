#!/usr/bin/env bash
# Builds the release package. Usage: package.sh <windows|linux> <path to THIRD-PARTY.txt>
set -euo pipefail
os=$1 notices=$2
root=$PWD work=$(mktemp -d)
mkdir -p dist

if [ "$os" = windows ]; then dir=$work/Voxarium exe=voxarium.exe; else dir=$work/voxarium exe=voxarium; fi
mkdir -p "$dir/licenze"
cp "target/release/$exe" LEGGIMI.md "$dir/"
cp LICENSE-MIT LICENSE-APACHE ui/LICENZA-*.txt "$notices" "$dir/licenze/"
# LAME is LGPL and its text is not in the crate metadata.
lame=$(find "${CARGO_HOME:-$HOME/.cargo}/registry/src" -path '*/mp3lame-sys-*/lame/COPYING' | head -n 1)
cp "$lame" "$dir/licenze/LICENZA-LAME-LGPL.txt"

if [ "$os" = windows ]; then
  (cd "$work" && 7z a -tzip -bso0 "$(cygpath -w "$root/dist/voxarium-windows.zip")" Voxarium)
else
  cp risorse/icona.png "$dir/"
  chmod +x "$dir/$exe"
  tar -C "$work" -czf "$root/dist/voxarium-linux.tar.gz" voxarium
fi
ls -l dist

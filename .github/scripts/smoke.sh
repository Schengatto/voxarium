#!/usr/bin/env bash
# Starts the built program with the fake engine and checks that the interface and the API answer.
set -euo pipefail
exe=$1
VOXARIUM_DIR=$(mktemp -d); if command -v cygpath >/dev/null; then VOXARIUM_DIR=$(cygpath -w "$VOXARIUM_DIR"); fi
export VOXARIUM_DIR VOXARIUM_FINTO=1
"$exe" --server &
pid=$!
trap 'kill $pid 2>/dev/null || true' EXIT
for _ in $(seq 30); do
  if curl -fsS http://127.0.0.1:8765/ -o page.html 2>/dev/null; then break; fi
  sleep 1
done
grep -q Voxarium page.html
rm page.html
curl -fsS -X POST -H 'Content-Type: application/json' -d '{}' http://127.0.0.1:8765/api/stato | grep -q installata
echo "The interface and the API answer."

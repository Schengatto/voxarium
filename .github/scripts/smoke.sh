#!/usr/bin/env bash
# Checks the built program with the fake engine: two agents ask for voices with nothing running, the background
# service starts once, outlives them, answers over HTTP and stops on request.
set -euo pipefail
exe=$1
VOXARIUM_DIR=$(mktemp -d); if command -v cygpath >/dev/null; then VOXARIUM_DIR=$(cygpath -w "$VOXARIUM_DIR"); fi
export VOXARIUM_DIR VOXARIUM_FINTO=1
trap '"$exe" stop >/dev/null || true' EXIT
fail() { echo "::error::$1"; exit 1; }

init='{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}'
list='{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"list_voices","arguments":{}}}'
agent() { printf '%s\n%s\n' "$init" "$list" | timeout 60 "$exe" mcp; }

"$exe" status | grep -q '"running":false' || fail "The service should be off at the start"
# The command returns only when the agent's pipes are closed: the service must not keep them open.
agent > second.txt & second=$!
first=$(agent) || fail "The first agent failed or hung"
wait $second || fail "The second agent failed or hung"
grep -q storyteller <<< "$first" || fail "The first agent got no tones"
grep -q storyteller second.txt || fail "The second agent got no tones"
rm second.txt

status=$("$exe" status); echo "$status"
grep -q '"running":true' <<< "$status" || fail "The service did not outlive the agents"
url=$(sed -n 's/.*"url":"\([^"]*\)".*/\1/p' <<< "$status")
curl -fsS "$url/" -o page.html; grep -q Voxarium page.html || fail "The interface does not answer"; rm page.html
curl -fsS "$url/mcp" -H 'Content-Type: application/json' -d "$list" | grep -q storyteller || fail "MCP over HTTP does not answer"
code=$(curl -s -o /dev/null -w '%{http_code}' "$url/mcp" -H 'Origin: https://example.com' -H 'Content-Type: application/json' -d "$list")
[ "$code" = 403 ] || fail "Another website can reach MCP ($code)"

"$exe" stop
"$exe" status | grep -q '"running":false' || fail "The service did not stop"
echo "Agents, background service and interface work."

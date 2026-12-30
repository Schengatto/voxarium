#!/usr/bin/env bash
# Checks the built program with the fake engine: two agents ask for voices with nothing running, the background
# service starts once, outlives them, answers over HTTP and stops on request.
set -euo pipefail
exe=$1
VOXARIUM_DIR=$(mktemp -d); if command -v cygpath >/dev/null; then VOXARIUM_DIR=$(cygpath -w "$VOXARIUM_DIR"); fi
export VOXARIUM_DIR VOXARIUM_FINTO=1
"$exe" --version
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
grep -q storyteller <<< "$first" || fail "The first agent got no tones: $(tail -c 300 <<< "$first" | tr '\n' ' ')"
grep -q storyteller second.txt || fail "The second agent got no tones"
rm second.txt

status=$("$exe" status); echo "$status"
grep -q '"running":true' <<< "$status" || fail "The service did not outlive the agents"
url=$(sed -n 's/.*"url":"\([^"]*\)".*/\1/p' <<< "$status")
json='Content-Type: application/json' key="Authorization: Bearer $(cat "$VOXARIUM_DIR/access.key")"
code() { curl -s -o /dev/null -w '%{http_code}' "$@"; }
expect() { local want=$1 what=$2; shift 2; got=$(code "$@" || true); [ "$got" = "$want" ] || fail "$what: expected $want, got $got"; }

# The interface opens with a link that works once; agents use the key.
link=$("$exe" link)
curl -fsS -c cookies.txt "$link" -o /dev/null
curl -fsS -b cookies.txt "$url/" -o page.html; grep -q Voxarium page.html || fail "The interface does not answer"; rm page.html cookies.txt
curl -fsS "$url/mcp" -H "$json" -H "$key" -d "$list" | grep -q storyteller || fail "MCP over HTTP does not answer"

# A project with a free title, and a voice that does not exist.
api() { curl -s "$url/api/$1" -H "$json" -H "$key" -d "$2"; }
api crea_progetto '{"title":"The mill: a \"tale\"?","description":"For children","cast":["Nobody"]}' | grep -q '"nome":"The_mill_a_tale"' || fail "A project can't be created"
api crea_progetto '{"title":"The mill: a \"tale\"?"}' | grep -q '"nome":"The_mill_a_tale_2"' || fail "Two projects can't have the same title"
api salva_progetto '{"nome":"The_mill_a_tale","title":"New title","righe":[],"opzioni":{}}' > /dev/null
api tutto '{}' | grep -q '"title":"New title"' || fail "The title of a project does not change"
expect 400 "A project without a title" "$url/api/crea_progetto" -H "$json" -H "$key" -d '{"title":" "}'
expect 400 "Renaming a voice that does not exist" "$url/api/rename_voice" -H "$json" -H "$key" -d '{"nome":"Nobody","name":"Somebody"}'

# Who must stay out.
expect 403 "A link used twice" "$link"
expect 403 "The interface without a key" "$url/"
expect 403 "A command without a key" "$url/api/tutto" -H "$json" -d '{}'
expect 401 "MCP without a key" "$url/mcp" -H "$json" -d "$list"
expect 403 "Another website" "$url/mcp" -H "$json" -H "$key" -H 'Origin: https://example.com' -d "$list"
expect 403 "A page of another website" "$url/api/tutto" -H "$json" -H "$key" -H 'Sec-Fetch-Site: cross-site' -d '{}'
expect 403 "Another host name" "$url/api/tutto" -H "$json" -H "$key" -H 'Host: example.com' -d '{}'
headers=$(curl -s -D - -o /dev/null "$url/" | tr -d '\r')
grep -qi '^x-frame-options: DENY' <<< "$headers" && grep -qi "frame-ancestors 'none'" <<< "$headers" || fail "The interface can be framed"

# The network: off at the start, then with its own key and without the commands about this computer.
expect 000 "The network before it is turned on" http://127.0.0.1:8766/
network=$("$exe" network on | sed -n 's/.*"header": "\(Authorization: Bearer [0-9a-f]*\)".*/\1/p')
[ -n "$network" ] || fail "No key for the network"
expect 403 "The network without a key" http://127.0.0.1:8766/
expect 403 "The network with the local key" http://127.0.0.1:8766/api/tutto -H "$json" -H "$key" -d '{}'
expect 200 "The network with its key" http://127.0.0.1:8766/api/tutto -H "$json" -H "$network" -d '{}'
expect 400 "Stopping the service from the network" http://127.0.0.1:8766/api/spegni -H "$json" -H "$network" -d '{}'
expect 400 "Opening the firewall from the network" http://127.0.0.1:8766/api/firewall_open -H "$json" -H "$network" -d '{}'
api firewall '{}' | grep -q '"state"' || fail "The state of the firewall can't be read"
if command -v cygpath > /dev/null; then
  # Windows adds a rule like this one when its question is dismissed: it must go away. Here the confirmation of Windows is off.
  path=$(cygpath -aw "$exe") netsh=/c/Windows/System32/netsh.exe
  MSYS2_ARG_CONV_EXCL='*' $netsh advfirewall firewall add rule name=voxarium.exe dir=in action=block protocol=TCP "program=$path" > /dev/null
  MSYS2_ARG_CONV_EXCL='*' $netsh advfirewall set allprofiles state on > /dev/null
  said=$(api firewall '{}'); echo "$said"; grep -q '"state":"blocked"' <<< "$said" || fail "A rule that blocks is not seen"
  said=$(api firewall_open '{}'); echo "$said"; grep -q '"state":"open"' <<< "$said" || fail "The firewall does not open"
  MSYS2_ARG_CONV_EXCL='*' $netsh advfirewall firewall show rule name=voxarium.exe > /dev/null && fail "The old rule is still there"
  MSYS2_ARG_CONV_EXCL='*' $netsh advfirewall firewall show rule name=Voxarium verbose || fail "There is no rule"
fi
VOXARIUM_KEY=${network##* }
export VOXARIUM_KEY
printf '%s\n' "$list" | timeout 60 "$exe" mcp --server http://127.0.0.1:8766 | grep -q storyteller || fail "An agent on another computer gets no voices"
"$exe" network off | grep -q '"network": false' || fail "The network does not turn off"

# One second of silence has no mark, and a file that is not audio gives a clear error.
silence=$(mktemp -d)/silence.wav
{ printf 'RIFF\044\175\000\000WAVEfmt \020\000\000\000\001\000\001\000\200\076\000\000\000\175\000\000\002\000\020\000data\000\175\000\000'; head -c 32000 /dev/zero; } > "$silence"
"$exe" check "$silence" | grep -q '"made_with_voxarium": false' || fail "Silence should has no mark"
"$exe" check "$0" 2> /dev/null && fail "A script is not an audio file"

"$exe" stop
"$exe" status | grep -q '"running":false' || fail "The service did not stop"
echo "Agents, background service, interface, network and access checks work."

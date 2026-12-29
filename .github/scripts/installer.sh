#!/usr/bin/env bash
# Builds the Windows installer from a package folder and tries it. Runs in Git Bash on Windows.
# Usage: installer.sh <folder with voxarium.exe> <output folder>
set -euo pipefail
folder=$(cygpath -aw "$1") out=$(cygpath -aw "$2")
export MSYS2_ARG_CONV_EXCL='*'
iscc="/c/Program Files (x86)/Inno Setup 6/ISCC.exe"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
plain=${version%%-*}
sed 's/$/\r/' TERMS.md > "$1/TERMS.txt"
build() { "$iscc" /Qp "/DVersion=$1" "/DFolder=$folder" "/DOut=$2" installer/voxarium.iss; }
build "$plain" "$out"

# From here on, only checks. Other versions of the installer are made with the same program inside.
fail() { echo "::error::$1"; exit 1; }
work=$(cygpath -m "$(mktemp -d)")
target="$(cygpath -u "$LOCALAPPDATA")/Programs/Voxarium"
run() { local log="$work/log.txt"; rm -f "$log"; code=0; "$1" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART "/LOG=$(cygpath -w "$log")" || code=$?; said=$(tr -d '\0' < "$log" | grep -o 'Installed version:.*' | tr -d '\r' || true); echo "$said (exit $code)"; }
setup="$2/voxarium-setup.exe"
export VOXARIUM_FINTO=1

run "$setup"; [ "$code" = 0 ] && [ "$said" = "Installed version: none" ] || fail "First installation"
"$target/voxarium.exe" --version | grep -q "voxarium $version" || fail "The installed program does not start"

# Reinstall while an agent keeps the program open.
( printf '%s\n' '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"list_voices","arguments":{}}}'; sleep 25 ) | "$target/voxarium.exe" mcp > "$work/agent.txt" & agent=$!
sleep 8
run "$setup"; [ "$code" = 0 ] && [ "$said" = "Installed version: $plain, this installer: $plain" ] || fail "Same version"
"$target/voxarium.exe" --version | grep -q "voxarium $version" || fail "The program is missing after installing again"
grep -q storyteller "$work/agent.txt" || fail "The agent got no answer"
wait $agent || true

mkdir -p "$work/newer" "$work/older"
build 99.0.0 "$(cygpath -w "$work/newer")"
run "$work/newer/voxarium-setup.exe"; [ "$code" = 0 ] && [ "$said" = "Installed version: $plain, this installer: 99.0.0" ] || fail "Upgrade"
build 0.0.1 "$(cygpath -w "$work/older")"
run "$work/older/voxarium-setup.exe"; [ "$code" != 0 ] && [ "$said" = "Installed version: $plain, this installer: 0.0.1" ] || fail "Going back should be refused"

data="$(cygpath -u "$LOCALAPPDATA")/Voxarium"
[ -d "$data" ] || fail "The service made no data folder"
"$target/unins000.exe" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
for _ in $(seq 30); do [ -e "$target/voxarium.exe" ] || break; sleep 1; done
[ ! -e "$target/voxarium.exe" ] || fail "The program is still there after uninstalling"
[ -d "$data" ] || fail "Uninstalling deleted the data without asking"
echo "The installer installs, reinstalls, upgrades, refuses to go back and uninstalls."

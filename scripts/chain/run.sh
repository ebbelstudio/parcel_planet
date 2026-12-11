#!/usr/bin/env bash
# Runs one scenario of the shipment chain verification without a window
# (docs/specs/sendungskette-abnahme/spur-s.md S-04): the pp-cli script
# scripts/chain/<name>.txt against pp-headless --dev, then checks that the
# script succeeded and that its last answer carries the checksum stored in
# the scenario's replay scripts/chain/replays/<name>.json.
#
#   scripts/chain/run.sh station_03
set -euo pipefail
name="${1:?usage: scripts/chain/run.sh <scenario>}"
root="$(cd "$(dirname "$0")/../.." && pwd)"
script="$root/scripts/chain/$name.txt"
replay="$root/scripts/chain/replays/$name.json"
[[ -f "$script" ]] || { echo "no script $script (scenario pending?)" >&2; exit 2; }
export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$PATH"
cd "$root"
cargo build -q -p headless -p tools
out="$(PP_ROOT="$root" target/debug/pp-cli --dev --compact script "$script")"
last="$(printf '%s\n' "$out" | tail -n 1)"
got="$(printf '%s' "$last" | python3 -c 'import json,sys; v=json.load(sys.stdin); print(v.get("checksum") or v.get("result",{}).get("checksum",""))')"
if [[ -f "$replay" ]]; then
  want="$(python3 -c 'import json,sys; v=json.load(open(sys.argv[1])); c=v.get("checkpoints") or []; print(c[-1]["checksum"] if c else v.get("final_checksum",""))' "$replay")"
  if [[ "$got" != "$want" ]]; then
    echo "FAIL $name: checksum $got, replay says $want" >&2; exit 1
  fi
fi
echo "OK $name checksum $got"

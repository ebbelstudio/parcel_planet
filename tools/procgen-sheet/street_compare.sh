#!/bin/sh
# A street reference picture rebuilt with game models, beside the picture:
# houses from assets/pipeline/houses/, props from pp-procgen props, vehicles
# and people from assets/models/, laid out by a scene file
# (tools/procgen-sheet/scenes/*.json, rendered by street_scene.py).
# Usage: tools/procgen-sheet/street_compare.sh <out.png> [scene.json]
# The picture is read from the main checkout (referenzen/ is not in git; the
# scene names it in "reference"); set PP_REF_ROOT to read it elsewhere.
set -e
out=${1:?usage: street_compare.sh <out.png> [scene.json]}
here=$(cd "$(dirname "$0")/../.." && pwd)
scene=${2:-$here/tools/procgen-sheet/scenes/strasse-05.json}
refroot=${PP_REF_ROOT:-$(cd "$(git -C "$here" rev-parse --git-common-dir)/.." && pwd)}
work=$(dirname "$out")/work
mkdir -p "$work/houses" "$work/props"
export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$PATH"
cargo run -q -p procgen --bin pp-procgen -- houses "$work/houses" >/dev/null
cargo run -q -p procgen --bin pp-procgen -- props "$work/props" >/dev/null
# code pieces of the gallery the scene uses (tram, handheld pieces), named
# 'props:pg_<id>' in the scene
for piece in pg_tram pg_cup pg_courier_bag; do
  cargo run -q -p procgen --bin pp-procgen -- gallery "$work/props" --filter=$piece >/dev/null
done
ref=$(python3 -c "import json,sys; print(json.load(open(sys.argv[1]))['reference'])" "$scene")
blender -b -P "$here/tools/procgen-sheet/street_scene.py" -- "$out" "$refroot/$ref" "$scene" "$work/houses" "$work/props" "$here/assets/models" 2>&1 | grep -E "^wrote|^missing|^cobble probe|Error" || true

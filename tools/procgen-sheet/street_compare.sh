#!/bin/sh
# The five street reference houses (assets/pipeline/houses/haus_01..05.ron)
# as one row with the camera and light of referenzen/stadtbild/05-strasse-nah,
# beside that picture (tools/procgen-sheet/street_scene.py).
# Usage: tools/procgen-sheet/street_compare.sh <out.png> [scene options, e.g. --az=-52 --el=34 --scale=1.0]
# The reference is read from the main checkout (referenzen/ is not in git);
# set PP_REF_ROOT to read it elsewhere.
set -e
out=${1:?usage: street_compare.sh <out.png> [options]}
shift
here=$(cd "$(dirname "$0")/../.." && pwd)
refroot=${PP_REF_ROOT:-$(cd "$(git -C "$here" rev-parse --git-common-dir)/.." && pwd)}
glb=$(dirname "$out")/glb
mkdir -p "$glb"
PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$PATH" cargo run -q -p procgen --bin pp-procgen -- houses "$glb" >/dev/null
blender -b -P "$here/tools/procgen-sheet/street_scene.py" -- "$out" "$refroot/referenzen/stadtbild/05-strasse-nah.jpg" \
  "$glb/haus_01.glb" "$glb/haus_02.glb" "$glb/haus_03.glb" "$glb/haus_04.glb" "$glb/haus_05.glb" "$@" 2>&1 | grep -E "^wrote|Error" || true

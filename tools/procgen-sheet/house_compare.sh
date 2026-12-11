#!/bin/sh
# Comparison sheets of the reference houses: builds assets/pipeline/houses/*.ron
# as GLB and renders four views each beside the Firefly views and the Tripo
# model (tools/procgen-sheet/house_views.py).
# Usage: tools/procgen-sheet/house_compare.sh <out_dir> [house ...]
# References are read from the main checkout (referenzen/ and assets/raw/
# are not in git); set PP_REF_ROOT to read them elsewhere.
set -e
out=${1:?usage: house_compare.sh <out_dir> [house ...]}
shift
here=$(cd "$(dirname "$0")/../.." && pwd)
refroot=${PP_REF_ROOT:-$(cd "$(git -C "$here" rev-parse --git-common-dir)/.." && pwd)}
mkdir -p "$out/glb"
PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$PATH" cargo run -q -p procgen --bin pp-procgen -- houses "$out/glb"
houses=${*:-02 03 04}
for n in $houses; do
  tripo="$refroot/assets/raw/bld_ref_house_$n/tripo.glb"
  set -- "$out" "haus_$n" "$out/glb/haus_$n.glb" --ref="$refroot/referenzen/haeuser/haus-$n"
  [ -f "$tripo" ] && set -- "$@" --tripo="$tripo"
  blender -b -P "$here/tools/procgen-sheet/house_views.py" -- "$@" 2>&1 | grep -E "^wrote|Error" || true
done

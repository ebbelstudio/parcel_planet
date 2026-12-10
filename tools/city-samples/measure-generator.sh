#!/bin/sh
# Measure the cities of our generator with the figures of real towns.
# Usage: measure-generator.sh <data dir> [png of plans] [real class ...]
# <data dir> holds summary.json of the real towns (see README.md) and .venv.
set -eu
data="$1"
png="${2:-}"
[ $# -ge 2 ] && shift 2 || shift 1
here="$(cd "$(dirname "$0")" && pwd)"
out="$data/generated"
mkdir -p "$out/samples" "$out/metrics"
PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$PATH" PP_SAMPLES_DIR="$out/samples" \
    cargo test -q -p sim --test sim_tests town::dump_city_samples -- --ignored >/dev/null
py="$data/.venv/bin/python"
"$py" "$here/analyze.py" "$out" --force >/dev/null
"$py" "$here/aggregate.py" "$out" "$out/summary.json" >/dev/null
[ -n "$png" ] && "$py" "$here/plot.py" "$out" "$png" 400 5_0 5_2 6_1 7_0 7_2 8_3 9_0 10_2
"$py" "$here/compare.py" "$data/summary.json" "$out/summary.json" "$@"

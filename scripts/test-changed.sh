#!/usr/bin/env bash
# Fast test stage: runs the tests of the crates changed against a base ref
# (default: main) and of every workspace crate that depends on them.
#   scripts/test-changed.sh            changed since main, incl. uncommitted
#   scripts/test-changed.sh <ref>      changed since <ref>
#   scripts/test-changed.sh --list     only print the crates
# Uses cargo nextest when installed, else cargo test. Falls back to the whole
# workspace when Cargo.toml, Cargo.lock or .cargo/ changed.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/opt/homebrew/bin:$PATH"
# Builds go to the build volume when its disk is mounted, else to the
# internal disk (a link left from an unplugged disk is dropped first).
"$(dirname "$0")/clean-targets.sh" --link "$PWD" || true

list=0
base=main
for a in "$@"; do
    case "$a" in
        --list) list=1 ;;
        *) base="$a" ;;
    esac
done

changed=$( { git diff --name-only "$(git merge-base "$base" HEAD)"; git diff --name-only; git ls-files --others --exclude-standard; } | sort -u)
crates=$(printf '%s\n' "$changed" | python3 "$(dirname "$0")/affected_crates.py")

if [ "$list" = 1 ]; then
    printf '%s\n' "$crates"
    exit 0
fi
if [ -z "$crates" ]; then
    echo "no crate changed since $base"
    exit 0
fi
if [ "$crates" = "--workspace" ]; then
    args=(--workspace)
else
    args=()
    for c in $crates; do args+=(-p "$c"); done
fi
echo "testing: ${args[*]}"
if command -v cargo-nextest >/dev/null; then
    cargo nextest run "${args[@]}"
else
    cargo test "${args[@]}"
fi

#!/bin/sh
# Free disk space taken by build folders without disturbing running builds.
# - Removes target/ in the main checkout (worktrees build in their own target/).
# - Removes target/debug/incremental in every worktree where no cargo/rustc
#   process currently runs. Cargo rebuilds it on demand.
# Usage: scripts/clean-targets.sh [--dry-run]
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
dry=${1:-}

busy_dirs() {
    for p in $(ps -axo pid=,comm= | awk '$2 ~ /(^|\/)(cargo|rustc|clippy-driver|cargo-nextest)$/ {print $1}'); do
        lsof -a -p "$p" -d cwd -Fn 2>/dev/null | sed -n 's/^n//p'
    done
}

remove() {
    if [ "$dry" = "--dry-run" ]; then
        echo "would remove $1 ($(du -sh "$1" | cut -f1))"
    else
        echo "removing $1 ($(du -sh "$1" | cut -f1))"
        rm -rf "$1"
    fi
}

busy=$(busy_dirs)
if [ -d "$root/target" ] && ! echo "$busy" | grep -qx "$root"; then
    remove "$root/target"
fi
for w in "$root"/.worktrees/*; do
    inc="$w/target/debug/incremental"
    [ -d "$inc" ] || continue
    if echo "$busy" | grep -q "^$w"; then
        echo "skipping $w: build running"
    else
        remove "$inc"
    fi
done
df -h "$root" | tail -1

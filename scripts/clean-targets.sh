#!/bin/sh
# Free disk space taken by build folders without disturbing running work.
#
# Manual run (default): removes target/ in the main checkout and
# target/debug/incremental in every worktree without a running build.
#
# --auto (hourly via launchd, see scripts/launchd/): decides on its own.
#   1. Removes a worktree (with its target/) when its branch is merged into
#      main, it has no uncommitted or untracked changes, nothing in it was
#      touched for IDLE_HOURS and no process works inside it. The branch stays.
#   2. Only when less than MIN_FREE_GB are free: removes the target/ of idle
#      worktrees and the main checkout, then target/debug/incremental of the
#      busy-free rest.
#
# --dry-run: only print what would be removed (works with both modes).
set -eu
PATH="/usr/bin:/bin:/usr/sbin:/sbin:$PATH"
root=$(cd "$(dirname "$0")/.." && pwd)
export ROOT="$root"
IDLE_HOURS=${IDLE_HOURS:-6}
MIN_FREE_GB=${MIN_FREE_GB:-20}

auto=""
dry=""
for arg in "$@"; do
    case "$arg" in
        --auto) auto=1 ;;
        --dry-run) dry=1 ;;
        *) echo "unknown option $arg" >&2; exit 2 ;;
    esac
done

log() { echo "$(date '+%Y-%m-%d %H:%M:%S') $*"; }

free_gb() { df -g "$root" | awk 'NR==2 {print $4}'; }

# Directories that a process currently works in (shells, builds, the client).
busy_dirs() {
    lsof -d cwd -Fn 2>/dev/null | sed -n 's/^n//p'
}

# Directories of running builds only.
build_dirs() {
    for p in $(ps -axo pid=,comm= | awk '$2 ~ /(^|\/)(cargo|rustc|clippy-driver|cargo-nextest)$/ {print $1}'); do
        lsof -a -p "$p" -d cwd -Fn 2>/dev/null | sed -n 's/^n//p'
    done
}

# True when a directory of the list ($2) lies inside $1. Worktrees are not
# part of the main checkout here.
in_use() {
    echo "$2" | awk -v d="$1" -v wt="$root/.worktrees/" '
        ($0 == d || index($0, d "/") == 1) && !(d == ENVIRON["ROOT"] && index($0, wt) == 1) { found = 1 }
        END { exit !found }'
}

# Newest change time in seconds of the worktree: git state, sources, builds.
last_touch() {
    w=$1
    gitdir=$(git -C "$w" rev-parse --git-dir)
    newest=0
    for f in "$gitdir/index" "$gitdir/HEAD" "$gitdir/logs/HEAD" "$w/target/debug" "$w/target/release"; do
        [ -e "$f" ] || continue
        t=$(stat -f %m "$f")
        [ "$t" -gt "$newest" ] && newest=$t
    done
    # Edited sources without a build or commit yet.
    recent=$(find "$w" \( -path "$w/target" -o -path "$w/.worktrees" -o -path "$w/.git" \) -prune \
        -o -type f -mmin "-$(( IDLE_HOURS * 60 ))" -print 2>/dev/null | head -1)
    [ -n "$recent" ] && newest=$(date +%s)
    echo "$newest"
}

idle() {
    [ $(( $(date +%s) - $(last_touch "$1") )) -ge $(( IDLE_HOURS * 3600 )) ]
}

remove() {
    if [ -n "$dry" ]; then
        log "would remove $1 ($(du -sh "$1" | cut -f1))"
    else
        log "removing $1 ($(du -sh "$1" | cut -f1))"
        rm -rf "$1"
    fi
}

busy=$(busy_dirs)
builds=$(build_dirs)

if [ -z "$auto" ]; then
    if [ -d "$root/target" ] && ! echo "$builds" | grep -qx "$root"; then
        remove "$root/target"
    fi
    for w in "$root"/.worktrees/*; do
        inc="$w/target/debug/incremental"
        [ -d "$inc" ] || continue
        if in_use "$w" "$builds"; then
            log "skipping $w: build running"
        else
            remove "$inc"
        fi
    done
    df -h "$root" | tail -1
    exit 0
fi

log "auto run, $(free_gb) GB free"

# 1. Merged, clean, idle worktrees go away completely.
merged=$(git -C "$root" branch --merged main --format='%(refname:short)')
for w in "$root"/.worktrees/*; do
    [ -d "$w" ] || continue
    branch=$(git -C "$w" branch --show-current)
    [ -n "$branch" ] || continue
    echo "$merged" | grep -qx "$branch" || continue
    [ -z "$(git -C "$w" status --porcelain)" ] || { log "keeping $w: uncommitted changes"; continue; }
    in_use "$w" "$busy" && { log "keeping $w: in use"; continue; }
    idle "$w" || continue
    if [ -n "$dry" ]; then
        log "would remove worktree $w (branch $branch merged, $(du -sh "$w" | cut -f1))"
    else
        log "removing worktree $w (branch $branch merged, $(du -sh "$w" | cut -f1))"
        git -C "$root" worktree remove "$w"
    fi
done
git -C "$root" worktree prune

# 2. Low on space: build folders of idle places, then incremental everywhere.
if [ "$(free_gb)" -lt "$MIN_FREE_GB" ]; then
    log "below $MIN_FREE_GB GB, removing build folders"
    for w in "$root" "$root"/.worktrees/*; do
        [ -d "$w/target" ] || continue
        in_use "$w" "$builds" && continue
        if idle "$w"; then
            remove "$w/target"
        elif [ -d "$w/target/debug/incremental" ]; then
            remove "$w/target/debug/incremental"
        fi
    done
fi

log "done, $(free_gb) GB free"

#!/bin/sh
# Free disk space taken by build folders without disturbing running work.
#
# Manual run (default): removes target/ in the main checkout and
# target/debug/incremental in every worktree without a running build.
#
# --auto (every 15 minutes via launchd, see scripts/launchd/): decides on its own.
#   1. Removes a worktree (with its target/) when its branch is merged into
#      main, it has no uncommitted or untracked changes, nothing in it was
#      touched for IDLE_HOURS and no process works inside it. The branch stays.
#      Files git ignores (logs, crash reports, assets/raw, ...) would go with
#      the worktree: they are first copied to .worktree-archive/<name>-<time>/
#      in the main checkout, and assets/raw also into the main assets/raw
#      (nothing there is overwritten). Only target/, node_modules/ and
#      .DS_Store are dropped. If a copy fails, the worktree stays.
#   2. Removes the target/ of every worktree (and the main checkout) that
#      nothing touched for IDLE_TARGET_MINUTES (30; a rebuild costs about 3.5
#      minutes since sccache keeps the dependencies).
#   3. Only when less than MIN_FREE_GB are free: removes the target/ of idle
#      worktrees and the main checkout, then target/debug/incremental of the
#      busy-free rest.
#
# --after-merge <worktree> (called by scripts/merge-to-main.sh): prunes old
#   build units and target/debug/incremental of that worktree only.
#
# --waiting <worktree> (called by scripts/merge-to-main.sh when another merge
#   holds the gate): removes the whole target/ of that worktree unless a build
#   runs in it. The gate rebuilds after merging main anyway, and a queue of
#   waiting threads held 3 to 7 GB each (10.12.2026).
#
# Both modes also prune stale build units of the workspace's own crates
# (target/<profile>/build/<crate>/<hash>/): every code change leaves a new
# hash folder behind, which made target/ grow to 18 GB in one worktree. Per
# crate the KEEP_UNITS newest folders stay, older ones go once they are
# older than an hour. Worktrees with a running build are skipped.
#
# Every mode keeps all target/ folders out of Time Machine backups
# (tmutil addexclusion). The mark sits on the folder itself, so a target/
# that cargo creates anew gets it on the next run. Local APFS snapshots
# still hold the whole disk; only the copy on the backup drive gets smaller.
#
# Build volume: when the external disk with BUILD_VOLUME is mounted, every
# target/ is a link to BUILD_VOLUME/<worktree>/target (main checkout: main).
# That disk is not backed up by Time Machine, so no local snapshot holds
# deleted builds and freed space comes back at once (Keith, 11.12.2026).
# Every mode first turns a real target/ without a running build into such a
# link (its old content is dropped), --link <worktree> does it for one
# worktree (git hook post-checkout, so a new worktree builds there from the
# start). Without the disk a dangling link is removed again, and cargo builds
# on the internal disk as before. Removing a linked target/ empties the
# folder on the build volume; folders of worktrees that are gone go too.
#
# --dry-run: only print what would be removed (works with both modes).
set -eu
PATH="/usr/bin:/bin:/usr/sbin:/sbin:$PATH"
# The main checkout, also when this script runs from a worktree's copy.
root=${CLEAN_ROOT:-$(dirname "$(git -C "$(dirname "$0")" rev-parse --path-format=absolute --git-common-dir)")}
export ROOT="$root"
IDLE_HOURS=${IDLE_HOURS:-6}
MIN_FREE_GB=${MIN_FREE_GB:-60}
IDLE_TARGET_MINUTES=${IDLE_TARGET_MINUTES:-30}
LOW_SPACE_IDLE_MINUTES=${LOW_SPACE_IDLE_MINUTES:-15}
KEEP_UNITS=${KEEP_UNITS:-10}
BUILD_VOLUME=${PP_BUILD_VOLUME:-"/Volumes/Ebbel Studio/software/parcel planet/build"}

auto=""
dry=""
after_merge=""
waiting=""
link_only=""
while [ $# -gt 0 ]; do
    case "$1" in
        --auto) auto=1 ;;
        --dry-run) dry=1 ;;
        --after-merge) after_merge=$(cd "$2" && pwd); shift ;;
        --waiting) waiting=$(cd "$2" && pwd); shift ;;
        --link) link_only=$(cd "$2" && pwd); shift ;;
        *) echo "unknown option $1" >&2; exit 2 ;;
    esac
    shift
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
# last_touch <dir> <minutes>: sources edited within <minutes> count as now.
last_touch() {
    w=$1
    gitdir=$(git -C "$w" rev-parse --git-dir 2>/dev/null || echo /nonexistent)
    newest=0
    for f in "$gitdir/index" "$gitdir/HEAD" "$gitdir/logs/HEAD" "$w/target/debug" "$w/target/release"; do
        [ -e "$f" ] || continue
        t=$(stat -f %m "$f")
        [ "$t" -gt "$newest" ] && newest=$t
    done
    # Edited sources without a build or commit yet.
    recent=$(find "$w" \( -path "$w/target" -o -path "$w/.worktrees" -o -path "$w/.git" \) -prune \
        -o -type f -mmin "-$2" -print 2>/dev/null | head -1)
    [ -n "$recent" ] && newest=$(date +%s)
    echo "$newest"
}

# idle <dir> [minutes]
idle() {
    m=${2:-$(( IDLE_HOURS * 60 ))}
    [ $(( $(date +%s) - $(last_touch "$1" "$m") )) -ge $(( m * 60 )) ]
}

ARCHIVE="$root/.worktree-archive"
INTEGRATION="$root/.worktrees/integration"

# Copies what git ignores in worktree $1 (except build output) out of it.
# Fails when a copy fails, so that the worktree is kept.
save_ignored() {
    w=$1
    list=$(git -C "$w" status --porcelain --ignored=matching | sed -n 's/^!! //p' \
        | grep -Ev '(^|/)target/?$|(^|/)node_modules/$|(^|/)\.DS_Store$' || true)
    [ -n "$list" ] || return 0
    dest="$ARCHIVE/$(basename "$w")-$(date '+%Y%m%d-%H%M%S')"
    if [ -n "$dry" ]; then
        log "would save ignored files of $w to $dest: $(echo "$list" | tr '\n' ' ')"
        return 0
    fi
    echo "$list" | while IFS= read -r p; do
        p=${p%/}
        mkdir -p "$dest/$(dirname "$p")" || return 1
        cp -Rp "$w/$p" "$dest/$(dirname "$p")/" || return 1
        if [ "$p" = "assets/raw" ] || [ "${p#assets/raw/}" != "$p" ]; then
            mkdir -p "$root/assets/raw" || return 1
            cp -Rpn "$w/$p" "$root/$(dirname "$p")/" || return 1
        fi
    done || return 1
    log "saved ignored files of $w to $dest: $(echo "$list" | tr '\n' ' ')"
}

remove() {
    if [ -n "$dry" ]; then
        log "would remove $1 ($(du -sh "$1/" | cut -f1))"
        return 0
    fi
    log "removing $1 ($(du -sh "$1/" | cut -f1))"
    # A target/ on the build volume: empty its folder there, keep the link.
    if [ -L "$1" ]; then
        d=$(cd "$1" && pwd -P) || return 0
        rm -rf "$d" 2>/dev/null || log "could not remove all of $d (in use)"
        mkdir -p "$d" 2>/dev/null || true
        return 0
    fi
    # A build that starts meanwhile may write into it: never abort the run.
    rm -rf "$1" 2>/dev/null || log "could not remove all of $1 (in use)"
}

# Whether the disk of the build volume is attached at all.
disk_present() {
    case "$BUILD_VOLUME" in
        /Volumes/*) [ -d "$(echo "$BUILD_VOLUME" | cut -d/ -f1-3)" ] ;;
        *) return 0 ;;
    esac
}

# Whether this process may write there. launchd jobs may lack the macOS
# permission for external disks (seen 11.12.2026): they then leave all
# links alone instead of half-moving a target/.
volume_mounted() {
    disk_present || return 1
    mkdir -p "$BUILD_VOLUME" 2>/dev/null || return 1
    probe="$BUILD_VOLUME/.write-probe-$$"
    { : > "$probe"; } 2>/dev/null || return 1
    rm -f "$probe"
}

# Folder on the build volume for checkout $1.
volume_dir() {
    if [ "$1" = "$root" ]; then echo "$BUILD_VOLUME/main"; else echo "$BUILD_VOLUME/$(basename "$1")"; fi
}

# Turns target/ of checkout $1 into a link to the build volume, or drops a
# dangling link when the disk is missing.
link_target() {
    w=$1
    t="$w/target"
    if ! disk_present; then
        if [ -L "$t" ]; then
            if [ -n "$dry" ]; then log "would drop dangling link $t"; else rm -f "$t" && log "build volume missing: dropped link $t"; fi
        fi
        return 0
    fi
    volume_mounted || return 0
    d="$(volume_dir "$w")/target"
    [ -L "$t" ] && [ "$(readlink "$t")" = "$d" ] && return 0
    if [ -n "$dry" ]; then
        log "would link $t to $d"
        return 0
    fi
    mkdir -p "$d" 2>/dev/null || { log "keeping $t: cannot create $d"; return 0; }
    if [ -L "$t" ]; then
        rm -f "$t"
    elif [ -e "$t" ]; then
        remove "$t"
        [ -e "$t" ] && { log "keeping $t on the internal disk: could not remove it"; return 0; }
    fi
    ln -s "$d" "$t" && log "linked $t to $d" || log "could not link $t"
    return 0
}

# Links every checkout without a running build; drops folders on the build
# volume whose worktree is gone.
link_all() {
    for w in "$root" "$root"/.worktrees/*; do
        [ -d "$w/.git" ] || [ -f "$w/.git" ] || continue
        in_use "$w" "$builds" && continue
        link_target "$w"
    done
    volume_mounted || return 0
    for d in "$BUILD_VOLUME"/*; do
        [ -d "$d" ] || continue
        n=$(basename "$d")
        [ "$n" = main ] && continue
        [ "$n" = sccache ] && continue
        [ -d "$root/.worktrees/$n" ] && continue
        if [ -n "$dry" ]; then log "would remove $d (worktree gone)"; else log "removing $d (worktree gone)"; rm -rf "$d"; fi
    done
}

# Keeps build folders out of Time Machine backups.
exclude_from_backup() {
    command -v tmutil >/dev/null 2>&1 || return 0
    for w in "$root" "$root"/.worktrees/*; do
        [ -d "$w/target" ] || continue
        [ -L "$w/target" ] && continue
        tmutil isexcluded "$w/target" 2>/dev/null | grep -q '^\[Excluded\]' && continue
        if [ -n "$dry" ]; then
            log "would exclude $w/target from Time Machine"
        elif tmutil addexclusion "$w/target" 2>/dev/null; then
            log "excluded $w/target from Time Machine"
        else
            log "could not exclude $w/target from Time Machine"
        fi
    done
}

# Removes old build units of the workspace crates in checkout $1.
prune_units() {
    w=$1
    names=$(sed -n 's/^name *= *"\(.*\)"/\1/p' "$w"/crates/*/Cargo.toml "$w"/engine/*/Cargo.toml 2>/dev/null | sort -u)
    for profile in "$w"/target/*/build; do
        [ -d "$profile" ] || continue
        for n in $names; do
            [ -d "$profile/$n" ] || continue
            ls -t "$profile/$n" | tail -n "+$(( KEEP_UNITS + 1 ))" | while IFS= read -r h; do
                u="$profile/$n/$h"
                [ -n "$(find "$u" -maxdepth 0 -mmin +60)" ] || continue
                if [ -n "$dry" ]; then
                    echo "$u"
                else
                    { rm -rf "$u" 2>/dev/null || true; } && echo "$u"
                fi
            done
        done
    done
}

prune_all_units() {
    for w in "$root" "$root"/.worktrees/*; do
        [ -d "$w/target" ] || continue
        in_use "$w" "$builds" && { log "skipping units of $w: build running"; continue; }
        before=$(du -sk "$w/target" | cut -f1)
        count=$(prune_units "$w" | wc -l | tr -d ' ')
        [ "$count" -gt 0 ] || continue
        if [ -n "$dry" ]; then
            log "would prune $count old build units in $w"
        else
            log "pruned $count old build units in $w ($(( (before - $(du -sk "$w/target" | cut -f1)) / 1024 )) MB)"
        fi
    done
}

if [ -n "$link_only" ]; then
    in_use "$link_only" "$(build_dirs)" || link_target "$link_only"
    exit 0
fi

if [ -n "$after_merge" ]; then
    count=$(prune_units "$after_merge" | wc -l | tr -d ' ')
    log "after merge: pruned $count old build units in $after_merge"
    [ -d "$after_merge/target/debug/incremental" ] && remove "$after_merge/target/debug/incremental"
    exclude_from_backup
    exit 0
fi

if [ -n "$waiting" ]; then
    [ -d "$waiting/target" ] || exit 0
    if in_use "$waiting" "$(build_dirs)"; then
        log "waiting for the gate: keeping $waiting/target, build running"
    else
        remove "$waiting/target"
    fi
    exit 0
fi

busy=$(busy_dirs)
builds=$(build_dirs)
link_all
prune_all_units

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
    exclude_from_backup
    df -h "$root" | tail -1
    exit 0
fi

log "auto run, $(free_gb) GB free"

# 1. Merged, clean, idle worktrees go away completely.
merged=$(git -C "$root" branch --merged main --format='%(refname:short)')
for w in "$root"/.worktrees/*; do
    [ -d "$w" ] || continue
    # A folder whose git metadata is gone is no worktree any more: leave it
    # alone (it may hold unsaved work) instead of aborting the whole run.
    branch=$(git -C "$w" branch --show-current 2>/dev/null) || { log "skipping $w: not a git worktree, check by hand"; continue; }
    [ -n "$branch" ] || continue
    echo "$merged" | grep -qx "$branch" || continue
    [ -z "$(git -C "$w" status --porcelain)" ] || { log "keeping $w: uncommitted changes"; continue; }
    in_use "$w" "$busy" && { log "keeping $w: in use"; continue; }
    idle "$w" || continue
    save_ignored "$w" || { log "keeping $w: could not save its ignored files"; continue; }
    if [ -n "$dry" ]; then
        log "would remove worktree $w (branch $branch merged, $(du -sh "$w" | cut -f1))"
    else
        log "removing worktree $w (branch $branch merged, $(du -sh "$w" | cut -f1))"
        git -C "$root" worktree remove "$w"
    fi
done
git -C "$root" worktree prune

# 2. Build folders of places nobody worked in for a while. The merge gate's
# integration worktree keeps its target/: every batch builds on it.
for w in "$root" "$root"/.worktrees/*; do
    [ -d "$w/target" ] || continue
    [ "$w" = "$INTEGRATION" ] && continue
    in_use "$w" "$builds" && continue
    idle "$w" "$IDLE_TARGET_MINUTES" && remove "$w/target"
done

# 3. Low on space: build folders of idle places, then incremental everywhere.
if [ "$(free_gb)" -lt "$MIN_FREE_GB" ]; then
    log "below $MIN_FREE_GB GB, removing build folders"
    for w in "$root" "$root"/.worktrees/*; do
        [ -d "$w/target" ] || continue
        [ "$w" = "$INTEGRATION" ] && continue
        in_use "$w" "$builds" && continue
        if idle "$w" "$LOW_SPACE_IDLE_MINUTES"; then
            remove "$w/target"
        elif [ -d "$w/target/debug/incremental" ]; then
            remove "$w/target/debug/incremental"
        fi
    done
fi

exclude_from_backup
log "done, $(free_gb) GB free"

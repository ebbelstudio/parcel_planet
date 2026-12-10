#!/bin/sh
# The merge gate: the only way a branch reaches main (skill zusammenfuehren).
#
# Run it inside the worktree of the branch, with everything committed:
#     scripts/merge-to-main.sh
# 1. Takes the gate lock, so that two threads never merge at the same time.
#    While another merge holds it, the branch is queued for the next batch
#    merge and the waiting worktree's target/ is removed
#    (scripts/clean-targets.sh --waiting) so that a queue does not fill the disk.
#    Run the gate again later: it says "already in main" once a batch took the
#    branch, or why the batch left it out.
# 2. scripts/merge_batch.py merges main, this branch and every queued branch
#    into one commit. A conflict leaves a branch out: resolve it in its
#    worktree (git merge main), commit, run the gate again.
# 3. Per branch scripts/merge_check.py: lines of main the branch would lose need
#    "Dropped: <reason>", changed test lines need "Test change: <reason>" in a
#    commit message; prints the features of docs/features.md that are touched.
# 4. cargo test --workspace, cargo clippy --workspace --all-targets -D warnings,
#    content-check once for the batch, in this worktree's own target. If they
#    fail, the batch is halved until the failing branches are found.
# 5. Fast-forwards main in the main checkout to the tested commit.
# The git hook scripts/githooks/reference-transaction refuses every other
# update of main.
set -eu
PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin:$PATH"
# The gate builds past the shared limit of compiler runs (scripts/rustc-wrapper.pl):
# every thread waits for it, so it must not queue behind their builds.
export PP_BUILD_PRIORITY=1

die() { echo "merge gate: $*" >&2; exit 1; }

wt=$(git rev-parse --show-toplevel)
common=$(git rev-parse --path-format=absolute --git-common-dir)
main_dir=$(dirname "$common")
branch=$(git branch --show-current)
[ -n "$branch" ] || die "no branch checked out"
[ "$branch" != "main" ] || die "run it in the worktree of your branch, not on main"
[ "$wt" != "$main_dir" ] || die "run it in a worktree under .worktrees/, not in the main checkout"
[ "$(git -C "$main_dir" branch --show-current)" = "main" ] || die "the main checkout is not on main"
[ "$(git config core.hooksPath || true)" = "$main_dir/scripts/githooks" ] ||
    echo "merge gate: note: the main lock is not installed (scripts/install-hooks.sh)" >&2

if [ -n "$(git status --porcelain)" ]; then
    git status --short >&2
    die "commit or remove these changes first (untracked files would be lost with the worktree)"
fi
[ -z "$(git -C "$main_dir" status --porcelain --untracked-files=no)" ] ||
    die "the main checkout has uncommitted changes to tracked files; ask Keith"

# Queue entry: a thread that finds the gate busy waits here and goes into the
# next batch merge (scripts/merge_batch.py) of whoever holds the lock.
queue="$common/pp-merge-queue"
mkdir -p "$queue"
qkey=$(echo "$branch" | sed 's|/|__|g')
head=$(git rev-parse HEAD)
if git merge-base --is-ancestor "$head" main; then
    rm -f "$queue/$qkey.queued" "$queue/$qkey.result"
    echo "== $branch ($(git log -1 --format='%h' "$head")) is already in main (batch merge)"
    exit 0
fi
if [ -f "$queue/$qkey.result" ] && [ "$(head -1 "$queue/$qkey.result")" = "$head" ]; then
    tail -n +2 "$queue/$qkey.result" >&2
    rm -f "$queue/$qkey.result"
    die "the batch merge left $branch out (see above)"
fi
rm -f "$queue/$qkey.result"

lock="$common/pp-merge-gate.lock"
if ! mkdir "$lock" 2>/dev/null; then
    pid=$(cat "$lock/pid" 2>/dev/null || true)
    if [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null; then
        printf '%s\n%s\n%s\n' "$branch" "$head" "$wt" > "$queue/$qkey.queued"
        # Waiting costs no disk: the batch builds in the lock holder's worktree.
        "$wt/scripts/clean-targets.sh" --waiting "$wt" >&2 || true
        die "another merge is running ($(cat "$lock/branch" 2>/dev/null)); $branch is queued for the next batch merge, run the gate again in a few minutes"
    fi
    rm -rf "$lock"
    mkdir "$lock"
fi
echo $$ > "$lock/pid"
echo "$branch" > "$lock/branch"
rm -f "$queue/$qkey.queued"
trap 'rm -rf "$lock" "$common/pp-merge-gate"' EXIT INT TERM

# Lost lines and changed tests (merge_check.py), cargo test, clippy and
# content-check for the whole batch, halving on failure.
state="$common/pp-merge-gate-batch"
rm -f "$state"
python3 "$wt/scripts/merge_batch.py" "$state" || true
[ -f "$state" ] || die "the batch merge stopped without a result"
landed=$(sed -n 's/^land //p' "$state")
if [ -n "$landed" ]; then
    echo "$landed" > "$common/pp-merge-gate"
    git -C "$main_dir" merge --ff-only "$landed"
    for b in $(sed -n 's/^branches //p' "$state"); do
        echo "$(date '+%Y-%m-%d %H:%M:%S') $b $landed" >> "$common/pp-merge-gate.log"
    done
    echo "== main is now $(git log -1 --format='%h' "$landed"): $(sed -n 's/^branches //p' "$state")"
fi
grep -qx "holder in" "$state" || die "$branch did not pass (see above); fix it and run the gate again"
git merge -q --ff-only "$landed"
# Clean up behind the merge: old build units and incremental of this worktree.
"$wt/scripts/clean-targets.sh" --after-merge "$wt" || true
[ -d "$main_dir/.worktrees/integration" ] &&
    "$wt/scripts/clean-targets.sh" --after-merge "$main_dir/.worktrees/integration" || true

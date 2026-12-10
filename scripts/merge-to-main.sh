#!/bin/sh
# The merge gate: the only way a branch reaches main (skill zusammenfuehren).
#
# Run it inside the worktree of the branch, with everything committed:
#     scripts/merge-to-main.sh
# 1. Takes the gate lock, so that two threads never merge at the same time.
#    While another merge holds it, the waiting worktree's target/ is removed
#    (scripts/clean-targets.sh --waiting) so that a queue does not fill the disk.
# 2. Merges main into the branch if it is behind. A conflict stops the gate:
#    resolve it in the worktree (git merge main), commit, run the gate again.
# 3. scripts/merge_check.py: lines of main the branch would lose need
#    "Dropped: <reason>", changed test lines need "Test change: <reason>" in a
#    commit message; prints the features of docs/features.md that are touched.
# 4. cargo test --workspace, cargo clippy --workspace --all-targets -D warnings,
#    content-check, all in the worktree's own target.
# 5. Fast-forwards main in the main checkout to the tested commit. If main
#    moved meanwhile, it starts again at 2.
# The git hook scripts/githooks/reference-transaction refuses every other
# update of main.
set -eu
PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin:$PATH"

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

lock="$common/pp-merge-gate.lock"
if ! mkdir "$lock" 2>/dev/null; then
    pid=$(cat "$lock/pid" 2>/dev/null || true)
    if [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null; then
        # Waiting costs no disk: the gate rebuilds after merging main anyway.
        "$wt/scripts/clean-targets.sh" --waiting "$wt" >&2 || true
        die "another merge is running ($(cat "$lock/branch" 2>/dev/null)), try again in a few minutes"
    fi
    rm -rf "$lock"
    mkdir "$lock"
fi
echo $$ > "$lock/pid"
echo "$branch" > "$lock/branch"
trap 'rm -rf "$lock" "$common/pp-merge-gate"' EXIT INT TERM

attempt=0
while :; do
    attempt=$((attempt + 1))
    [ "$attempt" -le 3 ] || die "main keeps moving; try again later"
    target=$(git rev-parse main)
    if ! git merge-base --is-ancestor "$target" HEAD; then
        echo "== merging main into $branch"
        if ! git merge --no-edit main; then
            git merge --abort || true
            die "main does not merge cleanly. Run 'git merge main' yourself, resolve every conflict keeping both sides' features, add 'Dropped: <reason>' to the message for anything you leave out, commit, and run the gate again"
        fi
    fi

    echo "== checking for lost lines and changed tests"
    python3 "$wt/scripts/merge_check.py" "$target" HEAD ||
        die "fix the findings above and run the gate again"

    echo "== cargo test --workspace"
    out="$common/pp-merge-gate-test.log"
    cargo test --workspace -q > "$out" 2>&1 || { tail -60 "$out" >&2; die "tests failed (full output: $out)"; }
    grep -E '^test result' "$out" | awk '{p+=$4; f+=$6} END {print p " passed, " f " failed"}'
    echo "== cargo clippy"
    cargo clippy --workspace --all-targets -q -- -D warnings
    echo "== content-check"
    cargo run -q -p content --bin content-check

    [ "$(git rev-parse main)" = "$target" ] || { echo "== main moved, once more"; continue; }
    break
done

head=$(git rev-parse HEAD)
echo "$head" > "$common/pp-merge-gate"
git -C "$main_dir" merge --ff-only "$head"
echo "$(date '+%Y-%m-%d %H:%M:%S') $branch $head" >> "$common/pp-merge-gate.log"
echo "== main is now $branch ($(git log -1 --format='%h %s' "$head"))"
# Clean up behind the merge: old build units and incremental of this worktree.
"$wt/scripts/clean-targets.sh" --after-merge "$wt" || true

#!/bin/sh
# Points git at the hooks in scripts/githooks of the main checkout, for the
# main checkout and every worktree (they share one config). An absolute path,
# so that worktrees of older branches use the same hooks.
set -eu
common=$(git rev-parse --path-format=absolute --git-common-dir)
main=$(dirname "$common")
git config core.hooksPath "$main/scripts/githooks"
echo "core.hooksPath = $main/scripts/githooks"

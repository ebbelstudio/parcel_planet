#!/usr/bin/env python3
"""Batch merge of the merge gate (scripts/merge-to-main.sh), run under the gate lock.

Usage: merge_batch.py <state-file>

Every branch that ran the gate while another merge held the lock waits in the
queue <git-common-dir>/pp-merge-queue/ (one file per branch: branch, commit,
worktree). The thread that holds the lock takes its own branch and the whole
queue into one batch, so that seven waiting threads need one build and one
test run instead of seven.

1. In the integration worktree .worktrees/integration (created on first use,
   its target/ kept warm by scripts/clean-targets.sh), on a detached HEAD at
   main, every branch of the batch is merged in order with "git merge". A branch that conflicts, or
   whose merge fails scripts/merge_check.py (lost lines, changed tests), is
   left out and gets a result file with the reason.
2. cargo test --workspace, cargo clippy -D warnings and content-check run once
   on the combined commit.
3. If they fail, the batch is halved and each half tested on top of what
   already passed, down to single branches; a single branch that fails gets a
   result file.
4. The passing commit is written to <state-file> ("land <commit>"), together
   with "holder in" or "holder out"; the gate fast-forwards main to it and,
   if it is in, the lock holder's branch too.

A waiting thread that runs the gate again finds its commit in main ("already
in main") or reads its result file.
"""

import os
import subprocess
import sys

QUEUE = "pp-merge-queue"
INTEGRATION = "integration"


def run(*args, check=True, **kw):
    return subprocess.run(args, check=check, text=True, capture_output=True, **kw)


def git(*args, check=True):
    return run("git", *args, check=check).stdout.strip()


def say(msg):
    print(msg, flush=True)


def queue_dir(common):
    return os.path.join(common, QUEUE)


def key(branch):
    return branch.replace("/", "__")


def read_queue(common):
    """[(branch, commit, worktree)] in the order the threads queued."""
    d = queue_dir(common)
    if not os.path.isdir(d):
        return []
    entries = []
    for name in os.listdir(d):
        if not name.endswith(".queued"):
            continue
        path = os.path.join(d, name)
        try:
            branch, commit, wt = open(path, encoding="utf-8").read().split("\n")[:3]
        except ValueError:
            continue
        entries.append((os.path.getmtime(path), branch, commit, wt))
    entries.sort()
    return [(b, c, w) for _, b, c, w in entries]


def write_result(common, branch, commit, text):
    path = os.path.join(queue_dir(common), key(branch) + ".result")
    with open(path, "w", encoding="utf-8") as f:
        f.write(commit + "\n" + text.rstrip() + "\n")
    q = os.path.join(queue_dir(common), key(branch) + ".queued")
    if os.path.exists(q):
        os.remove(q)
    say(f"   {branch}: left out ({text.splitlines()[0]})")


def is_ancestor(a, b):
    return run("git", "merge-base", "--is-ancestor", a, b, check=False).returncode == 0


def merge_one(branch, commit):
    """Merges commit into the detached HEAD. Returns None or the reason it failed."""
    before = git("rev-parse", "HEAD")
    if is_ancestor(commit, before):
        return None
    r = run("git", "merge", "--no-edit", "-m", f"Merge branch '{branch}' (batch merge)", commit, check=False)
    if r.returncode != 0:
        run("git", "merge", "--abort", check=False)
        run("git", "reset", "-q", "--hard", before, check=False)
        return ("does not merge cleanly with main and the rest of the batch. Run 'git merge main' "
                "in your worktree, resolve every conflict keeping both sides' features, commit and "
                "run the gate again.")
    check = run("python3", os.path.join(WT, "scripts", "merge_check.py"), before, "HEAD", check=False)
    if check.stdout.strip():
        say("\n".join("   " + l for l in check.stdout.rstrip().splitlines()))
    if check.returncode != 0:
        run("git", "reset", "-q", "--hard", before)
        return "merge_check.py failed:\n" + check.stdout + check.stderr + \
            "Fix the findings and run the gate again."
    return None


def build_checks(log):
    """cargo test, clippy and content-check on HEAD. Returns None or the failure."""
    steps = [
        ("cargo test --workspace", ["cargo", "test", "--workspace", "-q"]),
        ("cargo clippy", ["cargo", "clippy", "--workspace", "--all-targets", "-q", "--", "-D", "warnings"]),
        ("content-check", ["cargo", "run", "-q", "-p", "content", "--bin", "content-check"]),
    ]
    for name, cmd in steps:
        say(f"== {name}")
        with open(log, "w", encoding="utf-8") as f:
            r = subprocess.run(cmd, stdout=f, stderr=subprocess.STDOUT)
        out = open(log, encoding="utf-8", errors="replace").read()
        if name.startswith("cargo test"):
            passed = failed = 0
            for line in out.splitlines():
                if line.startswith("test result"):
                    w = line.split()
                    passed += int(w[3])
                    failed += int(w[5])
            say(f"   {passed} passed, {failed} failed")
        if r.returncode != 0:
            # The full log is overwritten by the next run of the batch: keep
            # what names the culprit (failing tests, panics, compile errors).
            keep = [l for l in out.splitlines()
                    if l.startswith(("error", "test ", "thread '", "  -->", "   -->"))
                    and ("FAILED" in l or "panicked" in l or l.startswith(("error", "  -->", "   -->")))]
            tail = "\n".join(keep[:40] or out.splitlines()[-60:])
            return f"{name} failed:\n{tail}"
    return None


def assemble(target, group):
    """Detached HEAD = target + group merged in order. Returns the branches
    that dropped out with their reasons."""
    run("git", "checkout", "-q", "--detach", target)
    dropped = []
    for branch, commit, _ in group:
        say(f"== merging {branch}")
        reason = merge_one(branch, commit)
        if reason:
            dropped.append((branch, commit, reason))
    return dropped


def main():
    state = sys.argv[1]
    global WT
    WT = git("rev-parse", "--show-toplevel")
    os.chdir(WT)
    common = git("rev-parse", "--path-format=absolute", "--git-common-dir")
    holder = git("branch", "--show-current")
    holder_head = git("rev-parse", "HEAD")
    # Every batch builds in one integration worktree whose target/ stays
    # warm from batch to batch, so a batch compiles only what changed.
    integ = os.path.join(os.path.dirname(common), ".worktrees", INTEGRATION)
    if not os.path.isdir(integ):
        run("git", "worktree", "prune", check=False)
        git("worktree", "add", "-q", "--detach", integ, "main")
    os.chdir(integ)
    # Build volume if its disk is mounted, else the internal disk.
    run(os.path.join(WT, "scripts", "clean-targets.sh"), "--link", integ, check=False)
    run("git", "reset", "-q", "--hard", check=False)
    run("git", "clean", "-qfd", check=False)
    log = os.path.join(common, "pp-merge-gate-test.log")
    target = git("rev-parse", "main")

    batch = [(holder, holder_head, WT)]
    for b, c, w in read_queue(common):
        if b == holder:
            continue
        if is_ancestor(c, target):
            os.remove(os.path.join(queue_dir(common), key(b) + ".queued"))
            continue
        batch.append((b, c, w))
    say(f"== batch of {len(batch)}: {', '.join(b for b, _, _ in batch)}")

    holder_reason = None
    landed = target
    try:
        # Pass 1: merges and merge_check once for everyone.
        for b, c, reason in assemble(target, batch):
            if b == holder:
                holder_reason = reason
            else:
                write_result(common, b, c, reason)
            batch = [e for e in batch if e[0] != b]

        # Pass 2: build and test, halving on failure.
        def solve(base, group):
            nonlocal holder_reason
            if not group:
                return base
            for b, c, reason in assemble(base, group):
                if b == holder:
                    holder_reason = reason
                else:
                    write_result(common, b, c, reason)
                group = [e for e in group if e[0] != b]
            if not group:
                return base
            failure = build_checks(log)
            if failure is None:
                return git("rev-parse", "HEAD")
            if len(group) == 1:
                b, c, _ = group[0]
                say(f"   {b} fails the checks")
                if b == holder:
                    holder_reason = failure
                else:
                    write_result(common, b, c, failure)
                return base
            say(f"   the batch of {len(group)} fails, halving")
            half = len(group) // 2
            base = solve(base, group[:half])
            return solve(base, group[half:])

        landed = solve(target, batch)
    finally:
        run("git", "checkout", "-q", "--detach", landed, check=False)

    included = [b for b, c, _ in batch if is_ancestor(c, landed)] if landed != target else []
    with open(state, "w", encoding="utf-8") as f:
        if landed != target:
            f.write(f"land {landed}\n")
        f.write("holder in\n" if holder in included else "holder out\n")
        f.write("branches " + " ".join(included) + "\n")
    if holder_reason:
        print(holder_reason, file=sys.stderr)


if __name__ == "__main__":
    main()

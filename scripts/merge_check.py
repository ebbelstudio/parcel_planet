#!/usr/bin/env python3
"""Checks of the merge gate (scripts/merge-to-main.sh) before a branch goes to main.

Usage: merge_check.py <main> <head>   (main must be an ancestor of head)

1. Lost lines: lines that are in main but not in head, and that no own
   (non-merge) commit of the branch removed. They went missing while main was
   merged in, i.e. another thread's work. Allowed only with a line
   "Dropped: <reason>" in a commit message of the branch.
2. Changed tests: lines removed or changed in test files need a line
   "Test change: <reason>" in a commit message of the branch. Adding tests needs
   nothing.
3. Feature register (docs/features.md): lists the features whose files the
   branch changes, with their guard tests.

Exit code 1 when 1 or 2 fail. Lines that change on purpose with every data
change (the GOLDEN checksum) and lines without content are ignored.
"""

import os
import re
import subprocess
import sys

IGNORED = [re.compile(r"^const GOLDEN: &str = ")]


def git(*args):
    return subprocess.run(["git", *args], check=True, capture_output=True, text=True).stdout


def meaningful(line):
    s = line.strip()
    if len(s) < 4 or not re.search(r"[A-Za-z0-9]", s):
        return False
    if s.startswith(("<<<<<<<", "=======", ">>>>>>>")):
        return False
    return not any(p.search(s) for p in IGNORED)


def removed_lines(diff):
    """{file: [line, ...]} of '-' lines in a unified diff."""
    out, current = {}, None
    for line in diff.splitlines():
        if line.startswith("--- "):
            current = None if line == "--- /dev/null" else line[6:]
        elif line.startswith("-") and not line.startswith("---") and current:
            if meaningful(line[1:]):
                out.setdefault(current, []).append(line[1:].strip())
    return out


def is_test_file(path):
    return "/tests/" in path or path.endswith(("_test.rs", "_tests.rs"))


def features():
    """Parses docs/features.md: [(name, [file prefixes], [guards])]."""
    try:
        text = open("docs/features.md", encoding="utf-8").read()
    except FileNotFoundError:
        return []
    result, current = [], None
    for line in text.splitlines():
        if line.startswith("## "):
            current = [line[3:].strip(), [], []]
            result.append(current)
        elif current and line.startswith("- Dateien:"):
            current[1] = re.findall(r"`([^`]+)`", line)
        elif current and line.startswith("- Wächter:"):
            current[2] = re.findall(r"`([^`]+)`", line)
    return result


def main():
    base, head = sys.argv[1], sys.argv[2]
    os.chdir(git("rev-parse", "--show-toplevel").strip())
    if subprocess.run(["git", "merge-base", "--is-ancestor", base, head]).returncode != 0:
        sys.exit(f"merge_check: {base} is not merged into {head} yet; merge it first (the gate does)")
    messages = git("log", "--format=%B", f"{base}..{head}")
    failed = False

    total = removed_lines(git("diff", "-U0", "--no-renames", base, head))
    own = {}
    for f, lines in removed_lines(git("log", "-p", "-U0", "--no-merges", "--no-renames", "--format=", f"{base}..{head}")).items():
        own.setdefault(f, set()).update(lines)
    lost = {f: [l for l in lines if l not in own.get(f, set())] for f, lines in total.items()}
    lost = {f: ls for f, ls in lost.items() if ls}
    if lost:
        print("Lines from main that the branch loses, though none of its own commits removed them:")
        for f, ls in lost.items():
            print(f"  {f}")
            for l in ls[:8]:
                print(f"      - {l[:120]}")
            if len(ls) > 8:
                print(f"      ... {len(ls) - 8} more")
        if re.search(r"^Dropped: \S", messages, re.M):
            print("  accepted: a commit of the branch says why (Dropped:).")
        else:
            print("  Restore them, or say why in the merge commit: a line 'Dropped: <reason>'.")
            failed = True

    tests = {f: ls for f, ls in total.items() if is_test_file(f)}
    if tests:
        print("Lines of existing tests that the branch removes or changes:")
        for f, ls in tests.items():
            print(f"  {f}: {len(ls)} lines, e.g. {ls[0][:100]}")
        if re.search(r"^Test change: \S", messages, re.M):
            print("  accepted: a commit of the branch says why (Test change:).")
        else:
            print("  Say why the old test was wrong in a commit: a line 'Test change: <reason>'.")
            failed = True

    changed = git("diff", "--name-only", base, head).split()
    hit = [(n, g) for n, files, g in features() if any(c == f or (f.endswith("/") and c.startswith(f)) for c in changed for f in files)]
    if hit:
        print("Features whose files change (docs/features.md); their guards run with the tests:")
        for n, g in hit:
            print(f"  {n}: {', '.join(g)}")

    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()

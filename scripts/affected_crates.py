"""Reads changed paths (one per line) on stdin and prints the workspace crates
they belong to plus every workspace crate that depends on them, one per line.
The guard tests always run.
Prints --workspace when a change touches the whole build (Cargo.toml,
Cargo.lock, .cargo/, rust-toolchain.toml) and nothing when no crate changed.
Data files (content/, balance/, locales/, assets/) count for the crates that
read them at run time: all of them, so they print --workspace too."""

import json
import os
import subprocess
import sys

WHOLE = ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".cargo/", "content/", "balance/", "locales/", "assets/", ".config/")

paths = [p.strip() for p in sys.stdin if p.strip()]
if any(p == w or p.startswith(w) for p in paths for w in WHOLE):
    print("--workspace")
    sys.exit(0)

meta = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--no-deps", "--offline"], text=True))
root = meta["workspace_root"]
pkgs = {}
for p in meta["packages"]:
    pkgs[p["name"]] = os.path.relpath(os.path.dirname(p["manifest_path"]), root) + "/"
names = set(pkgs)

# reverse dependencies inside the workspace (normal, dev and build deps)
users = {n: set() for n in names}
for p in meta["packages"]:
    for d in p["dependencies"]:
        if d["name"] in names:
            users[d["name"]].add(p["name"])

hit = {n for n, d in pkgs.items() if any(p.startswith(d) for p in paths)}
# The guard tests read the whole repo (instructions, specs, feature register):
# they run on every change.
if paths and "guards" in names:
    hit.add("guards")
todo = list(hit)
while todo:
    for u in users[todo.pop()]:
        if u not in hit:
            hit.add(u)
            todo.append(u)
for n in sorted(hit):
    print(n)

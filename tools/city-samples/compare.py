#!/usr/bin/env python3
"""Put the generator's figures next to those of real towns.

Usage: compare.py <real summary.json> <generated summary.json> [real class ...]
Prints every statistic both have: generated median, then the real median per class.
"""
import json
import sys

SKIP = (".p25", ".p75", "perimeter", "five_share", "park.area", "length_share.", "sliver", "station", "cemetery", "river", "church", "townhall")


def main():
    real = json.load(open(sys.argv[1]))["groups"]
    made = json.load(open(sys.argv[2]))["groups"]["all/any"]["stats"]
    classes = sys.argv[3:] or ["small_town", "town"]
    print("%-40s %10s" % ("statistic", "generator") + "".join(" %12s" % c for c in classes))
    for key in sorted(made):
        if any(part in key for part in SKIP):
            continue
        cells = []
        for cls in classes:
            entry = real["all/" + cls]["stats"].get(key)
            cells.append("%12s" % ("-" if entry is None else entry["median"]))
        print("%-40s %10s" % (key, made[key]["median"]) + " " + " ".join(cells))


if __name__ == "__main__":
    main()

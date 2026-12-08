#!/usr/bin/env python3
"""Draw figure-ground plans of samples (buildings black, streets grey) as one contact sheet.

Usage: plot.py <data dir> <out.png> <sample name part> [...]
"""
import gzip
import json
import math
import os
import sys

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.collections import LineCollection, PolyCollection

WIDTH = {"motorway": 3, "trunk": 3, "primary": 2.6, "secondary": 2.2, "tertiary": 1.8, "service": 0.5}


def draw(axis, path, extent):
    opener = gzip.open if path.endswith(".gz") else open
    with opener(path, "rt", encoding="utf-8") as handle:
        data = json.load(handle)
    place = data["place"]
    kx, ky = 111_320.0 * math.cos(math.radians(place["lat"])), 110_540.0

    def xy(pts):
        return [((lon - place["lon"]) * kx, (lat - place["lat"]) * ky) for lat, lon in pts]

    rings = []
    for record in data["buildings"]:
        rings += [xy(record["pts"])] if "pts" in record else [xy(r) for r in record["outer"]]
    axis.add_collection(PolyCollection(rings, facecolors="#222", edgecolors="none"))
    lines, widths = [], []
    for record in data["roads"]:
        if record["tags"].get("area") == "yes":
            continue
        lines.append(xy(record["pts"]))
        widths.append(WIDTH.get(record["tags"].get("highway"), 1.2))
    axis.add_collection(LineCollection(lines, colors="#c9a26b", linewidths=widths, zorder=0))
    axis.set_xlim(-extent, extent)
    axis.set_ylim(-extent, extent)
    axis.set_aspect("equal")
    axis.set_xticks([])
    axis.set_yticks([])
    axis.set_title("%s (%s Einw.), %d m" % (place["name"], format(place["population"], ","), extent * 2), fontsize=9)


def main():
    data_dir, target, wanted = sys.argv[1], sys.argv[2], sys.argv[3:]
    extent = 350
    if wanted and wanted[0].isdigit():
        extent, wanted = int(wanted[0]), wanted[1:]
    names = sorted(os.listdir(os.path.join(data_dir, "samples")))
    chosen = [n for w in wanted for n in names if w in n]
    columns = min(4, len(chosen))
    rows = math.ceil(len(chosen) / columns)
    figure, axes = plt.subplots(rows, columns, figsize=(4.2 * columns, 4.4 * rows), squeeze=False)
    for axis in axes.flat:
        axis.axis("off")
    for axis, name in zip(axes.flat, chosen):
        axis.axis("on")
        draw(axis, os.path.join(data_dir, "samples", name), extent)
    if any(name.endswith(".gz") for name in chosen):
        figure.text(0.5, 0.005, "Daten: © OpenStreetMap-Mitwirkende, ODbL 1.0", ha="center", fontsize=8)
    figure.tight_layout()
    figure.savefig(target, dpi=110)


if __name__ == "__main__":
    main()

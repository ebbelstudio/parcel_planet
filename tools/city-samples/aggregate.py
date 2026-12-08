#!/usr/bin/env python3
"""Condense the per-sample metrics of analyze.py into summary.json.

Every figure is first computed inside one town and then the median over the
towns of a size class is taken, so a metropolis counts as much as a village.

Usage: aggregate.py <data dir> <summary.json>
"""
import json
import os
import sys
from collections import defaultdict

import numpy as np

BANDS = ["0-150", "150-300", "300-500", "500-800", "800-1200", "1200-2000"]
CLASSES = ["village", "small_town", "town", "city", "big_city"]
TISSUES = ["closed", "rows", "open"]
NORTH_WEST = (
    "europe/netherlands", "europe/belgium", "europe/denmark", "europe/great-britain", "europe/germany/schleswig-holstein",
    "europe/germany/hamburg", "europe/germany/bremen", "europe/germany/niedersachsen", "europe/germany/nordrhein-westfalen",
    "europe/germany/mecklenburg-vorpommern", "europe/france/nord-pas-de-calais",
)
PCTS = (10, 25, 50, 75, 90)


def put_pcts(flat, key, values, minimum):
    if len(values) >= minimum:
        for p, v in zip(PCTS, np.percentile(np.asarray(values, dtype=float), PCTS)):
            flat["%s.p%d" % (key, p)] = float(v)


def put_share(flat, key, hits, total, minimum):
    if total >= minimum:
        flat[key] = hits / total


def tissue_of(block):
    if block.get("main", 0) < 4 or block.get("attached") is None or block.get("coverage", 0) < 0.05:
        return None
    if block["attached"] >= 0.7 and block["coverage"] >= 0.30:
        return "closed"
    return "rows" if block["attached"] >= 0.5 else "open"


def real_block(block):
    return block["area"] >= 400 and block["short"] >= 15 and block["compact"] >= 0.15


def block_stats(flat, key, blocks, minimum):
    if len(blocks) < minimum:
        return
    put_pcts(flat, key + ".area", [b["area"] for b in blocks], minimum)
    put_pcts(flat, key + ".short", [b["short"] for b in blocks], minimum)
    put_pcts(flat, key + ".long", [b["long"] for b in blocks], minimum)
    put_pcts(flat, key + ".elongation", [b["long"] / b["short"] for b in blocks], minimum)
    put_pcts(flat, key + ".rect", [b["rect"] for b in blocks], minimum)
    put_pcts(flat, key + ".perimeter", [b["perimeter"] for b in blocks], minimum)
    corners = [b["corners"] for b in blocks]
    for name, test in (("3", lambda c: c <= 3), ("4", lambda c: c == 4), ("5", lambda c: c == 5), ("6plus", lambda c: c >= 6)):
        flat["%s.corners_%s" % (key, name)] = sum(1 for c in corners if test(c)) / len(corners)
    angles = [a for b in blocks for a in b["corner_angles"]]
    put_pcts(flat, key + ".corner_angle", angles, 12)
    put_share(flat, key + ".corner_right", sum(1 for a in angles if 75 <= a <= 105), len(angles), 12)
    put_share(flat, key + ".corner_sharp", sum(1 for a in angles if a < 60), len(angles), 12)


def built_stats(flat, key, blocks, minimum):
    blocks = [b for b in blocks if "front_share" in b]
    if len(blocks) < minimum:
        return
    put_pcts(flat, key + ".coverage", [b["coverage"] for b in blocks], minimum)
    put_pcts(flat, key + ".front_share", [b["front_share"] for b in blocks], minimum)
    put_pcts(flat, key + ".facade_m", [b["facade_m"] for b in blocks if b.get("facade_m") is not None], minimum)
    put_pcts(flat, key + ".court_width", [b["court_width"] for b in blocks if "court_width" in b], minimum)
    put_pcts(flat, key + ".court_area", [b["court_area"] for b in blocks if "court_area" in b], minimum)
    put_pcts(flat, key + ".free_share", [b["free_share"] for b in blocks if "free_share" in b], minimum)
    put_pcts(flat, key + ".buildings_per_100m", [b["main"] * 100.0 / b["perimeter"] for b in blocks], minimum)
    corner = [d for b in blocks for d in b.get("corner_dist", [])]
    put_pcts(flat, key + ".corner_dist", corner, 12)
    put_share(flat, key + ".corner_built", sum(1 for d in corner if d <= 15), len(corner), 12)
    gaps = [g for b in blocks for g in b.get("gaps", [])]
    perimeter = sum(b["perimeter"] for b in blocks)
    flat[key + ".gaps_per_km"] = len(gaps) * 1000.0 / perimeter
    put_pcts(flat, key + ".gap_m", gaps, 8)
    flat[key + ".closed_ring"] = sum(1 for b in blocks if b["front_share"] >= 0.95) / len(blocks)
    flat[key + ".service_any"] = sum(1 for b in blocks if b["service_entries"] >= 1) / len(blocks)
    put_pcts(flat, key + ".service_entries", [b["service_entries"] for b in blocks], minimum)
    flat[key + ".passage_any"] = sum(1 for b in blocks if b["passages"] >= 1) / len(blocks)
    flat[key + ".alley_any"] = sum(1 for b in blocks if b["alleys"] >= 1) / len(blocks)


def building_stats(flat, key, rows, minimum):
    main = [r for r in rows if r[2] >= 0]
    if len(main) < minimum:
        return
    flat[key + ".aux_per_main"] = (len(rows) - len(main)) / len(main)
    put_pcts(flat, key + ".area", [r[1] for r in main], minimum)
    flat[key + ".attached"] = sum(1 for r in main if r[2] >= 1) / len(main)
    flat[key + ".mid_row"] = sum(1 for r in main if r[2] >= 2) / len(main)
    flat[key + ".semi"] = sum(1 for r in main if r[3] == 2) / len(main)
    put_pcts(flat, key + ".row_len", [r[3] for r in main if r[3] >= 3], minimum)
    for name, test in (("att", lambda r: r[2] >= 1), ("det", lambda r: r[2] == 0)):
        facing = [r for r in main if test(r) and r[4] <= 25 and r[5] > 2]
        put_pcts(flat, "%s.%s_width" % (key, name), [r[5] for r in facing], minimum)
        put_pcts(flat, "%s.%s_depth" % (key, name), [r[6] for r in facing], minimum)
        put_pcts(flat, "%s.%s_facade" % (key, name), [r[4] for r in facing], minimum)
    flat[key + ".rear"] = sum(1 for r in main if r[4] > 25) / len(main)


def flatten(metrics):
    flat = {}
    place = metrics["place"]
    for name in ("street_km_per_km2", "orientation_order", "main_arms", "block_count"):
        if metrics.get(name) is not None:
            flat[name] = metrics[name]
    for kind, value in metrics.get("length_share", {}).items():
        flat["length_share." + kind] = value
    marks = metrics["landmarks"]
    flat["square.within_300m"] = 1.0 if 0 <= marks["square_nearest_m"] <= 300 else 0.0
    flat["square.within_150m"] = 1.0 if 0 <= marks["square_nearest_m"] <= 150 else 0.0
    if marks["square_areas"]:
        flat["square.area_largest_central"] = max(marks["square_areas"])
        flat["square.count_central"] = len(marks["square_areas"])
    for kind in ("church", "townhall", "station", "cemetery"):
        value = marks[kind + "_nearest_m"]
        flat[kind + ".present"] = 1.0 if value >= 0 else 0.0
        if value >= 0:
            flat[kind + ".nearest_m"] = value
    flat["church.per_1000"] = marks["church_count"] * 1000.0 / place["population"]
    flat["church.count"] = marks["church_count"]
    if "church_at_square_share" in marks:
        flat["church.at_square"] = marks["church_at_square_share"]
    window_km2 = np.pi * (place["radius_m"] * 0.92) ** 2 / 1e6
    flat["park.per_km2"] = len(marks["park_areas"]) / window_km2
    flat["park.area_share"] = sum(marks["park_areas"]) / (window_km2 * 1e6)
    put_pcts(flat, "park.area", marks["park_areas"], 4)
    flat["river.near"] = 1.0 if marks["river_within_400m"] else 0.0

    for band, name in enumerate(BANDS):
        junction, segment = metrics["junctions"][band], metrics["segments"][band]
        for stat in ("dead_end_share", "three_share", "four_share", "five_share", "t_share", "four_right_share", "straight_share"):
            value = junction.get(stat) if stat in junction else segment.get(stat)
            if value is not None:
                flat["net.%s|%s" % (stat, name)] = value
        for stat, source in (("three_min_angle", junction), ("length", segment), ("sinuosity", segment), ("turn_per_100m", segment)):
            if source.get(stat):
                for p in PCTS:
                    flat["net.%s.p%d|%s" % (stat, p, name)] = source[stat]["p%d" % p]

    blocks = [b for b in metrics["blocks"] if real_block(b)]
    flat["sliver_share"] = 1.0 - len(blocks) / max(len(metrics["blocks"]), 1)
    for band, name in enumerate(BANDS):
        block_stats(flat, "block|" + name, [b for b in blocks if b["band"] == band], 5)
    if not metrics.get("buildings_mapped"):
        return flat

    if metrics.get("built_edge_m") is not None:
        flat["built_edge_m"] = metrics["built_edge_m"]
        if metrics.get("main_buildings"):
            flat["people_per_building"] = place["population"] / metrics["main_buildings"]
            flat["people_per_ha"] = place["population"] / (np.pi * max(metrics["built_edge_m"], 100) ** 2 / 1e4)
    for band, name in enumerate(BANDS):
        value = metrics["ring_coverage"][band]
        if value is not None:
            flat["ring_coverage|" + name] = value

    by_tissue = defaultdict(list)
    tissue_index = {}
    for block in blocks:
        tissue = tissue_of(block)
        if tissue:
            by_tissue[tissue].append(block)
            tissue_index[block["i"]] = tissue
    for band, name in enumerate(BANDS):
        here = [b for b in blocks if b["band"] == band]
        built = [b for b in here if b.get("coverage", 0) >= 0.05]
        built_stats(flat, "built|" + name, built, 5)
        if len(here) >= 5:
            empty = [b for b in here if b.get("coverage", 0) < 0.05]
            flat["empty.count_share|" + name] = len(empty) / len(here)
            total_area = sum(b["area"] for b in here)
            flat["empty.area_share|" + name] = sum(b["area"] for b in empty) / total_area
            typed = [tissue_of(b) for b in here]
            known = [t for t in typed if t]
            if len(known) >= 4:
                for tissue in TISSUES:
                    flat["tissue.%s|%s" % (tissue, name)] = known.count(tissue) / len(known)
            uses = defaultdict(float)
            for block in empty:
                uses[block.get("use", "unknown")] += block["area"]
            for use, area in uses.items():
                flat["empty.use.%s|%s" % (use, name)] = area / total_area
    for tissue in TISSUES:
        block_stats(flat, "block|" + tissue, by_tissue[tissue], 5)
        built_stats(flat, "built|" + tissue, by_tissue[tissue], 5)

    rows = metrics["building_rows"]
    for band, name in enumerate(BANDS):
        building_stats(flat, "bld|" + name, [r for r in rows if r[0] == band], 20)
    for tissue in TISSUES:
        building_stats(flat, "bld|" + tissue, [r for r in rows if tissue_index.get(r[7]) == tissue], 20)
    return flat


def main():
    data_dir, target = sys.argv[1], sys.argv[2]
    metrics_dir = os.path.join(data_dir, "metrics")
    groups = defaultdict(lambda: defaultdict(list))
    counts = defaultdict(lambda: defaultdict(int))
    regions = defaultdict(int)
    for name in sorted(os.listdir(metrics_dir)):
        with open(os.path.join(metrics_dir, name)) as handle:
            metrics = json.load(handle)
        if not metrics:
            continue
        flat = flatten(metrics)
        cls = metrics["place"]["class"]
        regions[metrics["region"]] += 1
        keys = [("all", cls), ("all", "any")]
        if metrics["region"] in NORTH_WEST:
            keys += [("north_west", cls), ("north_west", "any")]
        for key in keys:
            counts[key]["samples"] += 1
            counts[key]["buildings_mapped"] += 1 if metrics.get("buildings_mapped") else 0
            for stat, value in flat.items():
                groups[key][stat].append(value)
    summary = {
        "source": "OpenStreetMap contributors, ODbL 1.0, extracts from download.geofabrik.de",
        "method": "median over towns of the statistic inside each town; q1/q3 = quartiles over towns; n = towns",
        "bands_m_from_centre": BANDS, "regions": dict(regions), "groups": {},
    }
    for (group, cls), stats in sorted(groups.items()):
        entry = {"samples": counts[(group, cls)]["samples"], "buildings_mapped": counts[(group, cls)]["buildings_mapped"], "stats": {}}
        for stat, values in sorted(stats.items()):
            if len(values) < 8:
                continue
            q1, median, q3 = np.percentile(np.asarray(values, dtype=float), (25, 50, 75))
            entry["stats"][stat] = {"n": len(values), "median": round(float(median), 3), "q1": round(float(q1), 3), "q3": round(float(q3), 3), "mean": round(float(np.mean(values)), 3)}
        summary["groups"]["%s/%s" % (group, cls)] = entry
    with open(target, "w") as handle:
        json.dump(summary, handle, indent=1, sort_keys=True)
    print("towns", sum(regions.values()), "groups", len(summary["groups"]))


if __name__ == "__main__":
    main()

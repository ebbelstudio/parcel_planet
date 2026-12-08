#!/usr/bin/env python3
"""Cut street and building samples of real towns out of OpenStreetMap extracts.

For every region in regions.json the Geofabrik extract is downloaded once,
a quota of places (village to metropolis) is drawn from its place nodes,
a circular window around every place is written to
<data>/samples/<region>__<osm id>.json.gz, and the extract is deleted again.

Data: (c) OpenStreetMap contributors, ODbL 1.0, via download.geofabrik.de.
The samples stay local (data/city-samples/ is ignored by git).

Usage: fetch.py <data dir> [region ...]
"""
import gzip
import json
import math
import multiprocessing
import os
import random
import shutil
import subprocess
import sys
import time

import osmium

HERE = os.path.dirname(os.path.abspath(__file__))
BASE = "https://download.geofabrik.de/"
USER_AGENT = "city-pattern-study/1.0"
MIN_FREE_BYTES = 7 * 10**9

# Population classes: (name, min, max, window radius in m, share of a region's quota)
CLASSES = [
    ("village", 300, 2_000, 700, 0.15),
    ("small_town", 2_000, 10_000, 1000, 0.27),
    ("town", 10_000, 50_000, 1300, 0.27),
    ("city", 50_000, 200_000, 1600, 0.19),
    ("big_city", 200_000, 10**9, 2000, 0.12),
]

ROAD_CLASSES = {
    "motorway", "trunk", "primary", "secondary", "tertiary", "unclassified", "residential",
    "living_street", "pedestrian", "service", "motorway_link", "trunk_link", "primary_link",
    "secondary_link", "tertiary_link", "road",
}
WAY_KEYS = ("highway", "building", "amenity", "leisure", "landuse", "natural", "waterway", "railway", "place")
KEEP_TAGS = (
    "highway", "service", "area", "oneway", "bridge", "tunnel", "junction", "lanes", "width",
    "building", "building:levels", "amenity", "leisure", "landuse", "natural", "waterway",
    "railway", "place", "water",
)
FEATURES = {
    "amenity": {"place_of_worship", "townhall", "marketplace", "parking"},
    "leisure": {"park", "garden", "pitch", "playground"},
    "landuse": {
        "cemetery", "grass", "farmland", "meadow", "forest", "allotments", "railway", "industrial",
        "commercial", "retail", "residential", "brownfield", "construction", "greenfield", "village_green",
        "recreation_ground", "orchard", "vineyard",
    },
    "natural": {"water", "wood", "scrub"},
    "waterway": {"river", "canal", "stream"},
    "railway": {"rail", "station"},
    "place": {"square"},
}


def class_of(population):
    for name, lo, hi, radius, _ in CLASSES:
        if lo <= population < hi:
            return name, radius
    return None, 0


def parse_population(text):
    digits = "".join(ch for ch in text.split(";")[0] if ch.isdigit())
    return int(digits) if digits else 0


def download(path, target):
    if os.path.exists(target):
        return
    url = BASE + path + "-latest.osm.pbf"
    # Other threads build on the same disk: never start a download into the last few GB.
    waited = 0
    while shutil.disk_usage(os.path.dirname(target)).free < MIN_FREE_BYTES:
        if waited >= 3 * 3600:
            raise RuntimeError("disk too full for " + path)
        time.sleep(60)
        waited += 60
    for attempt in range(4):
        result = subprocess.run(
            ["curl", "-sSfL", "-A", USER_AGENT, "--retry", "2", "-o", target + ".part", url]
        )
        if result.returncode == 0:
            os.replace(target + ".part", target)
            return
        time.sleep(30 * (attempt + 1))
    raise RuntimeError("download failed: " + url)


def read_places(pbf):
    places = []
    processor = osmium.FileProcessor(pbf, osmium.osm.NODE).with_filter(osmium.filter.KeyFilter("place"))
    for node in processor:
        kind = node.tags.get("place")
        if kind not in ("city", "town", "village"):
            continue
        population = parse_population(node.tags.get("population", ""))
        cls, radius = class_of(population)
        if cls is None:
            continue
        places.append({
            "id": node.id, "name": node.tags.get("name", ""), "place": kind, "population": population,
            "class": cls, "radius_m": radius, "lat": node.location.lat, "lon": node.location.lon,
        })
    return places


def pick(places, quota, rng):
    """Draws the quota per class, spread over a coarse grid so one conurbation cannot take it all."""
    chosen = []
    spare = 0
    for name, _, _, _, share in CLASSES:
        want = round(quota * share) + spare
        pool = [p for p in places if p["class"] == name]
        cells = {}
        for place in pool:
            cells.setdefault((int(place["lat"] * 2), int(place["lon"] * 2)), []).append(place)
        order = sorted(cells)
        rng.shuffle(order)
        for cell in order:
            rng.shuffle(cells[cell])
        taken = []
        while len(taken) < want and any(cells[c] for c in order):
            for cell in order:
                if cells[cell] and len(taken) < want:
                    taken.append(cells[cell].pop())
        spare = want - len(taken)
        chosen += taken
    # Windows of neighbouring places must not overlap, the bigger place wins.
    chosen.sort(key=lambda p: -p["population"])
    kept = []
    for place in chosen:
        if all(distance_m(place, other) > place["radius_m"] + other["radius_m"] for other in kept):
            kept.append(place)
    return kept


def distance_m(a, b):
    dy = (a["lat"] - b["lat"]) * 111_320.0
    dx = (a["lon"] - b["lon"]) * 111_320.0 * math.cos(math.radians(a["lat"]))
    return math.hypot(dx, dy)


class Windows:
    CELL = 0.05

    def __init__(self, places):
        self.grid = {}
        for place in places:
            reach_lat = place["radius_m"] / 111_320.0
            reach_lon = reach_lat / math.cos(math.radians(place["lat"]))
            for i in range(int((place["lat"] - reach_lat) // self.CELL), int((place["lat"] + reach_lat) // self.CELL) + 1):
                for j in range(int((place["lon"] - reach_lon) // self.CELL), int((place["lon"] + reach_lon) // self.CELL) + 1):
                    self.grid.setdefault((i, j), []).append(place)

    def near(self, nodes):
        """Cheap test on both ends of a way before its coordinates are copied."""
        for node in (nodes[0], nodes[-1]):
            location = node.location
            if location.valid() and (int(location.lat // self.CELL), int(location.lon // self.CELL)) in self.grid:
                return True
        return False

    def hits(self, coords):
        found = None
        for lat, lon in coords:
            for place in self.grid.get((int(lat // self.CELL), int(lon // self.CELL)), ()):
                dy = (lat - place["lat"]) * 111_320.0
                dx = (lon - place["lon"]) * 111_320.0 * math.cos(math.radians(place["lat"]))
                if dx * dx + dy * dy <= place["radius_m"] ** 2:
                    if found is None:
                        found = []
                    if place not in found:
                        found.append(place)
        return found


def way_coords(way):
    coords = []
    for node in way.nodes:
        if not node.location.valid():
            return None
        coords.append((round(node.location.lat, 7), round(node.location.lon, 7)))
    return coords


def wanted(tags):
    highway = tags.get("highway")
    if highway in ROAD_CLASSES:
        return "roads"
    if "building" in tags and tags.get("building") != "no":
        return "buildings"
    for key, values in FEATURES.items():
        if tags.get(key) in values:
            return "features"
    if highway == "pedestrian":
        return "roads"
    return None


def cut(pbf, places, out_dir, region):
    windows = Windows(places)
    store = {p["id"]: {"roads": [], "buildings": [], "features": [], "nodes": []} for p in places}

    # Building multipolygons: outer and inner rings are ways without tags of their own.
    members = {}
    relations = []
    processor = osmium.FileProcessor(pbf, osmium.osm.RELATION).with_filter(osmium.filter.KeyFilter("building"))
    for relation in processor:
        if relation.tags.get("type") != "multipolygon":
            continue
        rings = [(m.ref, m.role) for m in relation.members if m.type == "w"]
        relations.append((relation.id, relation.tags.get("building"), rings))
        for ref, _ in rings:
            members[ref] = None

    processor = (
        osmium.FileProcessor(pbf, osmium.osm.NODE | osmium.osm.WAY)
        .with_locations("flex_mem")
        .with_filter(osmium.filter.EntityFilter(osmium.osm.WAY))
        .with_filter(osmium.filter.KeyFilter(*WAY_KEYS))
    )
    for way in processor:
        group = wanted(way.tags)
        if group is None or not windows.near(way.nodes):
            continue
        coords = way_coords(way)
        if not coords:
            continue
        hit = windows.hits(coords)
        if not hit:
            continue
        tags = {k: way.tags[k] for k in KEEP_TAGS if k in way.tags}
        record = {"id": way.id, "tags": tags, "pts": coords}
        if group == "roads":
            record["nodes"] = [n.ref for n in way.nodes]
        for place in hit:
            store[place["id"]][group].append(record)

    if members:
        processor = (
            osmium.FileProcessor(pbf, osmium.osm.NODE | osmium.osm.WAY)
            .with_locations("flex_mem")
            .with_filter(osmium.filter.EntityFilter(osmium.osm.WAY))
            .with_filter(osmium.filter.IdFilter(list(members)))
        )
        for way in processor:
            members[way.id] = way_coords(way)
        for rel_id, kind, rings in relations:
            outer = [members[ref] for ref, role in rings if role != "inner" and members.get(ref)]
            inner = [members[ref] for ref, role in rings if role == "inner" and members.get(ref)]
            if not outer:
                continue
            hit = windows.hits([pt for ring in outer for pt in ring])
            if not hit:
                continue
            record = {"id": -rel_id, "tags": {"building": kind}, "outer": outer, "inner": inner}
            for place in hit:
                store[place["id"]]["buildings"].append(record)

    # Churches, town halls and stations mapped as plain nodes.
    processor = osmium.FileProcessor(pbf, osmium.osm.NODE).with_filter(osmium.filter.KeyFilter("amenity", "railway"))
    for node in processor:
        kind = node.tags.get("amenity")
        if kind not in ("place_of_worship", "townhall", "marketplace") and node.tags.get("railway") != "station":
            continue
        hit = windows.hits([(node.location.lat, node.location.lon)])
        if hit:
            record = {"kind": kind or "station", "lat": round(node.location.lat, 7), "lon": round(node.location.lon, 7)}
            for place in hit:
                store[place["id"]]["nodes"].append(record)

    for place in places:
        data = {"place": place, "region": region, "source": "OpenStreetMap contributors, ODbL 1.0, via Geofabrik"}
        data.update(store[place["id"]])
        name = "%s__%d.json.gz" % (region.replace("/", "_"), place["id"])
        with gzip.open(os.path.join(out_dir, name), "wt", encoding="utf-8") as handle:
            json.dump(data, handle, separators=(",", ":"))


def work(job):
    data_dir, path, quota = job
    started = time.time()
    pbf = os.path.join(data_dir, path.replace("/", "_") + ".osm.pbf")
    try:
        download(path, pbf)
        size_mb = os.path.getsize(pbf) / 1e6
        places = read_places(pbf)
        chosen = pick(places, quota, random.Random(path))
        cut(pbf, chosen, os.path.join(data_dir, "samples"), path)
        return path, {"places": len(places), "chosen": len(chosen), "pbf_mb": round(size_mb), "seconds": round(time.time() - started)}
    except Exception as error:  # report and go on with the other regions
        return path, {"error": repr(error)}
    finally:
        if os.path.exists(pbf):
            os.remove(pbf)


def main():
    data_dir = sys.argv[1]
    only = set(sys.argv[2:])
    with open(os.path.join(HERE, "regions.json"), encoding="utf-8") as handle:
        regions = json.load(handle)
    os.makedirs(os.path.join(data_dir, "samples"), exist_ok=True)
    done_path = os.path.join(data_dir, "done.json")
    done = json.load(open(done_path)) if os.path.exists(done_path) else {}
    jobs = [(data_dir, r["path"], r["quota"]) for r in regions if r["path"] not in done and (not only or r["path"] in only)]
    # Three extracts at a time: polite to the download server and at most about 6 GB on disk.
    with multiprocessing.Pool(3) as pool:
        for path, result in pool.imap_unordered(work, jobs, chunksize=1):
            print(path, result, flush=True)
            if "error" not in result:
                done[path] = result
                with open(done_path, "w") as handle:
                    json.dump(done, handle, indent=1)


if __name__ == "__main__":
    main()

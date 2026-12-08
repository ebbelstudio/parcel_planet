#!/usr/bin/env python3
"""Measure how real towns are built: one metrics file per sample written by fetch.py.

Usage: analyze.py <data dir> [--force]
Writes <data>/metrics/<sample>.json. aggregate.py turns them into the summary.
"""
import gzip
import json
import math
import os
import sys
from collections import defaultdict
from multiprocessing import Pool

import numpy as np
import shapely
from shapely.geometry import LineString, Point, Polygon
from shapely.ops import polygonize, unary_union
from shapely.strtree import STRtree

BANDS = [0, 150, 300, 500, 800, 1200, 2000]
MAIN = {"motorway", "trunk", "primary", "secondary", "tertiary"}
AUX_BUILDINGS = {"garage", "garages", "shed", "carport", "roof", "hut", "greenhouse", "kiosk", "service", "transformer_tower"}
PCTS = (10, 25, 50, 75, 90)


def band_of(distance):
    for index in range(len(BANDS) - 1):
        if distance < BANDS[index + 1]:
            return index
    return None


def pcts(values, minimum=5):
    if len(values) < minimum:
        return None
    result = np.percentile(np.asarray(values, dtype=float), PCTS)
    return {"n": len(values), **{"p%d" % p: round(float(v), 2) for p, v in zip(PCTS, result)}}


def share(hits, total, minimum=5):
    return round(hits / total, 4) if total >= minimum else None


class Sample:
    def __init__(self, data):
        self.place = data["place"]
        self.radius = self.place["radius_m"]
        lat0, lon0 = self.place["lat"], self.place["lon"]
        self.kx = 111_320.0 * math.cos(math.radians(lat0))
        self.ky = 110_540.0
        self.lat0, self.lon0 = lat0, lon0
        self.data = data

    def xy(self, pts):
        return [((lon - self.lon0) * self.kx, (lat - self.lat0) * self.ky) for lat, lon in pts]


def build_graph(sample):
    """Street graph without service roads: junction nodes and the segments between them."""
    adjacency = defaultdict(list)  # node -> [(other node, way class, on roundabout)]
    position = {}
    for way in sample.data["roads"]:
        tags = way["tags"]
        kind = tags.get("highway")
        if kind == "service" or tags.get("area") == "yes" or tags.get("tunnel") in ("yes", "true"):
            continue
        nodes = way["nodes"]
        coords = sample.xy(way["pts"])
        roundabout = tags.get("junction") in ("roundabout", "circular")
        for node, coord in zip(nodes, coords):
            position[node] = coord
        for a, b in zip(nodes, nodes[1:]):
            if a != b:
                adjacency[a].append((b, kind, roundabout))
                adjacency[b].append((a, kind, roundabout))
    degree = {node: len(set(n for n, _, _ in arms)) for node, arms in adjacency.items()}
    segments = []
    seen = set()
    for start, arms in adjacency.items():
        if degree[start] == 2:
            continue
        for first, kind, roundabout in arms:
            if (start, first) in seen:
                continue
            path = [start, first]
            previous, current = start, first
            while degree[current] == 2 and current != start:
                following = [n for n, _, _ in adjacency[current] if n != previous]
                if not following:
                    break
                previous, current = current, following[0]
                path.append(current)
            seen.add((start, first))
            seen.add((path[-1], path[-2]))
            segments.append({"nodes": path, "kind": kind, "roundabout": roundabout, "pts": [position[n] for n in path]})
    return position, degree, adjacency, segments


def arm_bearing(position, adjacency, degree, node, first, reach=20.0):
    """Direction of an arm, measured to the point about `reach` metres along it."""
    origin = position[node]
    previous, current = node, first
    travelled = math.dist(origin, position[current])
    while travelled < reach and degree[current] == 2:
        following = [n for n, _, _ in adjacency[current] if n != previous]
        if not following:
            break
        previous, current = current, following[0]
        travelled += math.dist(position[previous], position[current])
    target = position[current]
    return math.degrees(math.atan2(target[1] - origin[1], target[0] - origin[0])) % 360.0


def turning(points):
    """Sum of direction changes along a polyline in degrees."""
    total = 0.0
    last = None
    for a, b in zip(points, points[1:]):
        if a == b:
            continue
        heading = math.atan2(b[1] - a[1], b[0] - a[0])
        if last is not None:
            delta = abs(heading - last)
            total += min(delta, 2 * math.pi - delta)
        last = heading
    return math.degrees(total)


def polygons_of(sample, record):
    try:
        if "pts" in record:
            pts = sample.xy(record["pts"])
            if len(pts) < 4 or pts[0] != pts[-1]:
                return None
            polygon = Polygon(pts)
        else:
            outers = [Polygon(sample.xy(r)) for r in record["outer"] if len(r) >= 4 and r[0] == r[-1]]
            inners = [Polygon(sample.xy(r)) for r in record["inner"] if len(r) >= 4 and r[0] == r[-1]]
            if not outers:
                return None
            polygon = unary_union(outers)
            if inners:
                polygon = polygon.difference(unary_union(inners))
        if not polygon.is_valid:
            polygon = polygon.buffer(0)
        return polygon if polygon.area > 0 else None
    except Exception:
        return None


def feature_kind(tags):
    if tags.get("place") == "square" or tags.get("amenity") == "marketplace" or (tags.get("highway") == "pedestrian" and tags.get("area") == "yes"):
        return "square"
    amenity = tags.get("amenity")
    if amenity in ("place_of_worship", "townhall", "parking"):
        return {"place_of_worship": "church", "townhall": "townhall", "parking": "parking"}[amenity]
    leisure = tags.get("leisure")
    if leisure in ("park", "garden"):
        return "park"
    if leisure in ("pitch", "playground"):
        return "sport"
    landuse = tags.get("landuse")
    if landuse in ("cemetery",):
        return "cemetery"
    if landuse in ("grass", "village_green", "recreation_ground"):
        return "green"
    if landuse in ("farmland", "meadow", "orchard", "vineyard"):
        return "farmland"
    if landuse in ("forest",) or tags.get("natural") in ("wood", "scrub"):
        return "wood"
    if landuse in ("industrial", "commercial", "retail"):
        return "commercial"
    if landuse == "railway":
        return "railway"
    if landuse == "allotments":
        return "allotments"
    if landuse in ("brownfield", "construction", "greenfield"):
        return "brownfield"
    if landuse == "residential":
        return "residential"
    if tags.get("natural") == "water":
        return "water"
    return None


def analyze(sample):
    radius = sample.radius
    inner = radius * 0.92
    out = {"place": sample.place, "region": sample.data["region"]}
    position, degree, adjacency, segments = build_graph(sample)
    if len(segments) < 10:
        return None

    # ---- junctions ----
    roundabout_nodes = set()
    for segment in segments:
        if segment["roundabout"]:
            roundabout_nodes.update(segment["nodes"])
    junction_bands = [defaultdict(int) for _ in BANDS[:-1]]
    angles3_min, angles3_max, angles4_dev = [[] for _ in BANDS[:-1]], [[] for _ in BANDS[:-1]], [[] for _ in BANDS[:-1]]
    junction_xy = {}
    for node, deg in degree.items():
        if deg == 2:
            continue
        x, y = position[node]
        distance = math.hypot(x, y)
        if deg >= 3:
            junction_xy[(round(x, 2), round(y, 2))] = deg
        if distance > inner or node in roundabout_nodes:
            continue
        band = band_of(distance)
        junction_bands[band][min(deg, 5)] += 1
        if deg in (3, 4):
            bearings = sorted(arm_bearing(position, adjacency, degree, node, n) for n in set(n for n, _, _ in adjacency[node]))
            gaps = [(b - a) % 360.0 for a, b in zip(bearings, bearings[1:] + bearings[:1])]
            if deg == 3:
                angles3_min[band].append(min(gaps))
                angles3_max[band].append(max(gaps))
            else:
                angles4_dev[band].append(max(abs(g - 90.0) for g in gaps))
    out["junctions"] = []
    for band in range(len(BANDS) - 1):
        counts = junction_bands[band]
        total = sum(counts.values())
        crossings = counts[3] + counts[4] + counts[5]
        out["junctions"].append({
            "n": total,
            "dead_end_share": share(counts[1], total, 8),
            "three_share": share(counts[3], crossings, 8),
            "four_share": share(counts[4], crossings, 8),
            "five_share": share(counts[5], crossings, 8),
            "t_share": share(sum(1 for g in angles3_max[band] if g >= 160), len(angles3_max[band]), 8),
            "three_min_angle": pcts(angles3_min[band], 8),
            "four_right_share": share(sum(1 for d in angles4_dev[band] if d <= 15), len(angles4_dev[band]), 4),
        })

    # ---- segments ----
    seg_len = [[] for _ in BANDS[:-1]]
    seg_sinuosity = [[] for _ in BANDS[:-1]]
    seg_turn = [[] for _ in BANDS[:-1]]
    straight = [[0, 0] for _ in BANDS[:-1]]
    length_by_kind = defaultdict(float)
    street_lines, street_kinds = [], []
    bearing_bins = np.zeros(36)
    for segment in segments:
        pts = segment["pts"]
        line = LineString(pts)
        street_lines.append(line)
        street_kinds.append(segment["kind"])
        mid = line.interpolate(0.5, normalized=True)
        distance = math.hypot(mid.x, mid.y)
        if distance > inner or segment["roundabout"]:
            continue
        band = band_of(distance)
        length = line.length
        length_by_kind["main" if segment["kind"] in MAIN else segment["kind"]] += length
        for a, b in zip(pts, pts[1:]):
            piece = math.dist(a, b)
            heading = math.degrees(math.atan2(b[1] - a[1], b[0] - a[0])) % 180.0
            bearing_bins[int(heading // 10) % 18] += piece
            bearing_bins[18 + int(heading // 10) % 18] += piece
        if degree[segment["nodes"][0]] >= 3 and degree[segment["nodes"][-1]] >= 3 and length >= 15:
            chord = math.dist(pts[0], pts[-1])
            seg_len[band].append(length)
            if chord > 5:
                seg_sinuosity[band].append(length / chord)
            turn = turning(pts) * 100.0 / length
            seg_turn[band].append(turn)
            straight[band][0] += 1 if turning(pts) < 5.0 else 0
            straight[band][1] += 1
    out["segments"] = [{
        "length": pcts(seg_len[b], 8), "sinuosity": pcts(seg_sinuosity[b], 8), "turn_per_100m": pcts(seg_turn[b], 8),
        "straight_share": share(straight[b][0], straight[b][1], 8),
    } for b in range(len(BANDS) - 1)]
    total_length = sum(length_by_kind.values())
    out["length_share"] = {k: round(v / total_length, 4) for k, v in length_by_kind.items()} if total_length else {}
    out["street_km_per_km2"] = round(total_length / 1000.0 / (math.pi * inner * inner / 1e6), 2)
    if bearing_bins.sum() > 0:
        p = bearing_bins / bearing_bins.sum()
        entropy = -float(np.sum(p[p > 0] * np.log(p[p > 0])))
        out["orientation_order"] = round(1.0 - ((entropy - 1.386) / (3.584 - 1.386)) ** 2, 3)

    # main roads leaving the centre
    ring = Point(0, 0).buffer(radius * 0.6).exterior
    crossings = [line.intersection(ring) for line, kind in zip(street_lines, street_kinds) if kind in MAIN and line.intersects(ring)]
    points = [(g.x, g.y) for c in crossings for g in getattr(c, "geoms", [c]) if g.geom_type == "Point"]
    arms = []
    for point in sorted(points, key=lambda q: math.atan2(q[1], q[0])):
        if all(math.dist(point, other) > 60 for other in arms):
            arms.append(point)
    out["main_arms"] = len(arms)

    # ---- buildings ----
    buildings, building_aux = [], []
    for record in sample.data["buildings"]:
        polygon = polygons_of(sample, record)
        if polygon is None or polygon.area < 12:
            continue
        for part in getattr(polygon, "geoms", [polygon]):
            if part.area >= 12:
                buildings.append(part)
                building_aux.append(record["tags"].get("building") in AUX_BUILDINGS or part.area < 30)
    street_tree = STRtree(street_lines)
    residential = [line for line, kind in zip(street_lines, street_kinds) if kind in ("residential", "living_street", "pedestrian")]
    coverage_ok = False
    if buildings and residential:
        building_tree = STRtree(buildings)
        mids = [line.interpolate(0.5, normalized=True) for line in residential]
        near = building_tree.query(mids, predicate="dwithin", distance=30.0)
        coverage_ok = len(set(near[0].tolist())) / len(mids) >= 0.6
    out["buildings_mapped"] = coverage_ok
    out["building_count"] = len(buildings)

    # ---- features ----
    features = defaultdict(list)
    for record in sample.data["features"]:
        kind = feature_kind(record["tags"])
        if kind is None:
            continue
        polygon = polygons_of(sample, record)
        if polygon is not None:
            features[kind].append(polygon)
    for record in sample.data["roads"]:
        if record["tags"].get("highway") == "pedestrian" and record["tags"].get("area") == "yes":
            polygon = polygons_of(sample, record)
            if polygon is not None:
                features["square"].append(polygon)
    for record in sample.data["buildings"]:
        kind = feature_kind(record["tags"])
        if kind in ("church", "townhall"):
            polygon = polygons_of(sample, record)
            if polygon is not None:
                features[kind].append(polygon)
    point_features = defaultdict(list)
    for record in sample.data["nodes"]:
        x, y = sample.xy([(record["lat"], record["lon"])])[0]
        kind = {"place_of_worship": "church", "townhall": "townhall", "marketplace": "square", "station": "station"}[record["kind"]]
        point_features[kind].append(Point(x, y))
    for record in sample.data["features"]:
        if record["tags"].get("railway") == "station" and record["pts"]:
            x, y = sample.xy(record["pts"][:1])[0]
            point_features["station"].append(Point(x, y))

    def centre_distances(kind):
        found = [g.centroid for g in features.get(kind, [])] + point_features.get(kind, [])
        return sorted(math.hypot(p.x, p.y) for p in found)

    squares = [s for s in features.get("square", []) if 150 <= s.area <= 40_000]
    churches = [g.centroid for g in features.get("church", [])] + point_features.get("church", [])
    church_distances = centre_distances("church")
    out["landmarks"] = {
        "square_count": len(squares),
        "square_nearest_m": round(min((math.hypot(s.centroid.x, s.centroid.y) for s in squares), default=-1), 1),
        "square_areas": [round(s.area) for s in squares if math.hypot(s.centroid.x, s.centroid.y) < 500][:20],
        "church_count": len(churches),
        "church_nearest_m": round(church_distances[0], 1) if church_distances else -1,
        "church_distances": [round(d) for d in church_distances[:30]],
        "townhall_nearest_m": round(min(centre_distances("townhall"), default=-1), 1),
        "station_nearest_m": round(min(centre_distances("station"), default=-1), 1),
        "park_count": len(features.get("park", [])),
        "park_areas": [round(p.area) for p in features.get("park", []) if p.area >= 200][:60],
        "park_distances": [round(math.hypot(p.centroid.x, p.centroid.y)) for p in features.get("park", []) if p.area >= 200][:60],
        "cemetery_nearest_m": round(min(centre_distances("cemetery"), default=-1), 1),
    }
    if squares and churches:
        square_union = unary_union(squares)
        out["landmarks"]["church_at_square_share"] = round(sum(1 for c in churches if c.distance(square_union) <= 60) / len(churches), 3)
    water_lines = [LineString(sample.xy(r["pts"])) for r in sample.data["features"] if r["tags"].get("waterway") in ("river", "canal") and len(r["pts"]) >= 2]
    out["landmarks"]["river_within_400m"] = any(line.distance(Point(0, 0)) <= 400 for line in water_lines)

    neighbours, group_size, block_of = [], {}, {}
    find = None
    if coverage_ok and buildings:
        array = np.array(buildings, dtype=object)
        tree = STRtree(buildings)
        touching = tree.query(array, predicate="dwithin", distance=0.4)
        parent = list(range(len(buildings)))

        def find(i):
            while parent[i] != i:
                parent[i] = parent[parent[i]]
                i = parent[i]
            return i

        neighbours = [0] * len(buildings)
        for a, b in zip(touching[0].tolist(), touching[1].tolist()):
            if a < b and not building_aux[a] and not building_aux[b]:
                neighbours[a] += 1
                neighbours[b] += 1
                parent[find(a)] = find(b)
        group_size = defaultdict(int)
        for i in range(len(buildings)):
            if not building_aux[i]:
                group_size[find(i)] += 1

    # ---- blocks ----
    merged = unary_union([line for line in street_lines])
    blocks = [b for b in polygonize(merged) if b.area >= 150 and b.exterior.distance(Point(0, 0)) is not None]
    disk = Point(0, 0).buffer(radius * 0.97)
    blocks = [b for b in blocks if disk.contains(b)]
    out["block_count"] = len(blocks)
    block_rows = []
    if blocks and buildings:
        block_tree = STRtree(blocks)
        centroids = shapely.centroid(np.array(buildings, dtype=object))
        pairs = block_tree.query(centroids, predicate="within")
        members = defaultdict(list)
        for building_index, block_index in zip(pairs[0].tolist(), pairs[1].tolist()):
            members[block_index].append(building_index)
            block_of[building_index] = block_index
    else:
        members = defaultdict(list)
    service_lines = [(LineString(sample.xy(r["pts"])), r["tags"]) for r in sample.data["roads"] if r["tags"].get("highway") == "service" and len(r["pts"]) >= 2]
    service_tree = STRtree([line for line, _ in service_lines]) if service_lines else None
    feature_list = [(kind, polygon) for kind, polygons in features.items() if kind not in ("church", "townhall", "square") for polygon in polygons]
    feature_tree = STRtree([polygon for _, polygon in feature_list]) if feature_list else None
    square_tree = STRtree(squares) if squares else None

    for index, block in enumerate(blocks):
        centroid = block.centroid
        band = band_of(math.hypot(centroid.x, centroid.y))
        if band is None:
            continue
        rectangle = block.minimum_rotated_rectangle
        corners = list(rectangle.exterior.coords)
        side_a, side_b = math.dist(corners[0], corners[1]), math.dist(corners[1], corners[2])
        long_side, short_side = max(side_a, side_b), min(side_a, side_b)
        ring_coords = list(block.exterior.coords)[:-1]
        corner_angles, corner_points = [], []
        count = len(ring_coords)
        for i, vertex in enumerate(ring_coords):
            if (round(vertex[0], 2), round(vertex[1], 2)) not in junction_xy:
                continue
            before, after = ring_coords[i - 1], ring_coords[(i + 1) % count]
            # look a bit further along both faces so short stubs at the node do not decide the angle
            j = i - 1
            while math.dist(ring_coords[j % count], vertex) < 12 and (i - j) < count - 1:
                j -= 1
            before = ring_coords[j % count]
            j = i + 1
            while math.dist(ring_coords[j % count], vertex) < 12 and (j - i) < count - 1:
                j += 1
            after = ring_coords[j % count]
            a1 = math.atan2(before[1] - vertex[1], before[0] - vertex[0])
            a2 = math.atan2(after[1] - vertex[1], after[0] - vertex[0])
            angle = abs(math.degrees(a1 - a2)) % 360.0
            angle = min(angle, 360.0 - angle)
            if angle < 165:
                corner_angles.append(angle)
                corner_points.append(vertex)
        row = {
            "i": index, "band": band, "area": round(block.area), "perimeter": round(block.length), "long": round(long_side, 1),
            "short": round(short_side, 1), "rect": round(block.area / rectangle.area, 3),
            "compact": round(4 * math.pi * block.area / block.length ** 2, 3), "corners": len(corner_angles),
            "corner_angles": [round(a) for a in corner_angles],
        }
        if os.environ.get("CITY_RINGS"):  # block outlines for a look at single blocks
            row["ring"] = [[round(x, 1), round(y, 1)] for x, y in ring_coords]
            row["corner_points"] = [[round(x, 1), round(y, 1)] for x, y in corner_points]
        mine = [buildings[i] for i in members.get(index, [])]
        if coverage_ok:
            built_area = sum(b.area for b in mine)
            row["coverage"] = round(min(built_area / block.area, 1.0), 3)
            row["buildings"] = len(mine)
            main = [i for i in members.get(index, []) if not building_aux[i]]
            row["main"] = len(main)
            row["attached"] = round(sum(1 for i in main if neighbours[i] >= 1) / len(main), 3) if main else None
            if mine and row["coverage"] >= 0.05 and block.area <= 150_000:
                union = unary_union(mine)
                boundary = block.exterior
                steps = max(int(boundary.length // 4), 8)
                samples = shapely.line_interpolate_point(boundary, np.linspace(0, boundary.length, steps, endpoint=False))
                distances = shapely.distance(samples, union)
                row["front_share"] = round(float(np.mean(distances <= 20.0)), 3)
                row["facade_m"] = round(float(np.median(distances[distances <= 30.0])), 1) if np.any(distances <= 30.0) else None
                # gaps in the frontage: runs of boundary without a building behind
                gaps, run = [], 0
                for hit in (distances <= 20.0):
                    if hit:
                        if run:
                            gaps.append(run * boundary.length / steps)
                        run = 0
                    else:
                        run += 1
                row["gaps"] = [round(g) for g in gaps if g >= 8][:30]
                if corner_points:
                    corner_distance = shapely.distance(np.array([Point(p) for p in corner_points], dtype=object), union)
                    row["corner_dist"] = [round(float(d), 1) for d in corner_distance]
                core = block.buffer(-10.0)
                if not core.is_empty:
                    free = core.difference(union)
                    parts = list(getattr(free, "geoms", [free])) if not free.is_empty else []
                    row["free_share"] = round(sum(p.area for p in parts) / block.area, 3)
                    if parts:
                        largest = max(parts, key=lambda p: p.area)
                        row["court_area"] = round(largest.area)
                        width = 0.0
                        for step in (2, 4, 6, 8, 10, 13, 16, 20, 25, 30, 40, 50):
                            if largest.buffer(-step).is_empty:
                                break
                            width = step * 2.0
                        row["court_width"] = width
                    else:
                        row["court_area"] = 0
                        row["court_width"] = 0.0
            if service_tree is not None:
                hits = service_tree.query(block, predicate="intersects")
                entries, alleys, passages = 0, 0, 0
                inside = block.buffer(-6.0)
                for hit in hits.tolist():
                    line, tags = service_lines[hit]
                    if inside.is_empty or not line.intersects(inside):
                        continue
                    if line.distance(block.exterior) <= 1.0:
                        entries += 1
                    alleys += 1 if tags.get("service") == "alley" else 0
                    passages += 1 if tags.get("tunnel") == "building_passage" else 0
                row["service_entries"], row["alleys"], row["passages"] = entries, alleys, passages
            else:
                row["service_entries"], row["alleys"], row["passages"] = 0, 0, 0
            if row["coverage"] < 0.05:
                use, best = "unknown", 0.0
                if square_tree is not None and len(square_tree.query(block.buffer(-2.0), predicate="intersects")):
                    use = "square"
                elif feature_tree is not None:
                    totals = defaultdict(float)
                    for hit in feature_tree.query(block, predicate="intersects").tolist():
                        kind, polygon = feature_list[hit]
                        try:
                            totals[kind] += polygon.intersection(block).area
                        except Exception:
                            pass
                    for kind, area in totals.items():
                        if area > best and area >= 0.3 * block.area:
                            use, best = kind, area
                row["use"] = use
        block_rows.append(row)
    out["blocks"] = block_rows

    # ---- buildings: rows, widths, setbacks ----
    building_rows = []
    if coverage_ok and buildings:
        nearest = street_tree.nearest(shapely.centroid(np.array(buildings, dtype=object)))
        ring_area = [0.0] * (len(BANDS) - 1)
        for i, building in enumerate(buildings):
            centroid = building.centroid
            distance = math.hypot(centroid.x, centroid.y)
            if distance > inner:
                continue
            band = band_of(distance)
            ring_area[band] += building.area
            if building_aux[i]:
                building_rows.append([band, round(building.area), -1, 0, 0, 0, 0, block_of.get(i, -1)])
                continue
            line = street_lines[int(nearest[i])]
            facade = building.distance(line)
            width = depth = 0.0
            if facade <= 30.0:
                along = line.project(centroid)
                p1, p2 = line.interpolate(max(along - 3, 0)), line.interpolate(min(along + 3, line.length))
                tx, ty = p2.x - p1.x, p2.y - p1.y
                norm = math.hypot(tx, ty)
                if norm > 0.1:
                    tx, ty = tx / norm, ty / norm
                    coords = np.asarray(building.exterior.coords)
                    u = coords[:, 0] * tx + coords[:, 1] * ty
                    v = -coords[:, 0] * ty + coords[:, 1] * tx
                    width, depth = float(u.max() - u.min()), float(v.max() - v.min())
            building_rows.append([band, round(building.area), min(neighbours[i], 3), group_size[find(i)], round(facade, 1), round(width, 1), round(depth, 1), block_of.get(i, -1)])
        out["ring_coverage"] = []
        for band in range(len(BANDS) - 1):
            lo, hi = BANDS[band], min(BANDS[band + 1], inner)
            out["ring_coverage"].append(round(ring_area[band] / (math.pi * (hi * hi - lo * lo)), 4) if hi > lo else None)
        # built-up edge: first 100 m ring whose coverage falls below 3 %
        rings = np.zeros(int(inner // 100) + 1)
        for building in buildings:
            c = building.centroid
            d = math.hypot(c.x, c.y)
            if d < inner:
                rings[int(d // 100)] += building.area
        edge = None
        for k in range(len(rings) - 1):
            if rings[k] / (math.pi * (((k + 1) * 100) ** 2 - (k * 100) ** 2)) < 0.03:
                edge = k * 100
                break
        out["built_edge_m"] = edge
        out["main_buildings"] = sum(1 for aux in building_aux if not aux)
    out["building_rows"] = building_rows
    return out


def run(args):
    source, target = args
    try:
        opener = gzip.open if source.endswith(".gz") else open
        with opener(source, "rt", encoding="utf-8") as handle:
            data = json.load(handle)
        result = analyze(Sample(data))
        with open(target, "w") as handle:
            json.dump(result, handle, separators=(",", ":"))
        return None
    except Exception as error:  # one broken sample must not stop the run
        return "%s: %r" % (os.path.basename(source), error)


def main():
    data_dir = sys.argv[1]
    force = "--force" in sys.argv
    source_dir, target_dir = os.path.join(data_dir, "samples"), os.path.join(data_dir, "metrics")
    os.makedirs(target_dir, exist_ok=True)
    jobs = []
    for name in sorted(os.listdir(source_dir)):
        target = os.path.join(target_dir, name.replace(".json.gz", ".json"))
        if force or not os.path.exists(target):
            jobs.append((os.path.join(source_dir, name), target))
    with Pool(6) as pool:
        for problem in pool.imap_unordered(run, jobs):
            if problem:
                print(problem, flush=True)
    print("analyzed", len(jobs))


if __name__ == "__main__":
    main()

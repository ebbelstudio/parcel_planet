"""Measure a whole town cut out by city_full.py: how houses stand along the
streets, where rows end and detached houses begin, where the green lies.

Usage: city_full_analyze.py <city.json.gz> <out.json> [map.png or -] [parcels.json.gz]
"""
import gzip
import json
import math
import os
import sys
from collections import Counter, defaultdict

import numpy as np
import shapely
from shapely.geometry import LineString, Point, Polygon
from shapely.ops import unary_union
from shapely.strtree import STRtree

BANDS_KM = [0, 0.5, 1, 2, 3, 5, 8, 12, 20, 40]
AUX = {"garage", "garages", "shed", "carport", "hut", "roof", "greenhouse", "kiosk", "transformer_tower", "service", "bunker", "cabin", "container"}
STREETS = {"residential", "living_street", "unclassified", "tertiary", "secondary", "primary", "pedestrian"}
GREEN_KINDS = ["park", "cemetery", "allotments", "forest", "field", "grass", "sport", "water"]
CELL = 100.0
FRONT_REACH = 30.0
HOMES = {"apartments", "residential", "house", "detached", "semidetached_house", "terrace"}
POSITIONS = ["normal", "corner", "through", "flag", "back"]


def band_of(d):
    for i in range(len(BANDS_KM) - 1):
        if d < BANDS_KM[i + 1] * 1000:
            return f"{BANDS_KM[i]}-{BANDS_KM[i + 1]}"
    return None


def pct(values, qs=(10, 25, 50, 75, 90)):
    if len(values) < 5:
        return None
    return [round(float(v), 1) for v in np.percentile(np.asarray(values, dtype=float), qs)]


def main():
    data = json.load(gzip.open(sys.argv[1]))
    shape = unary_union([Polygon(o, i) for o, i in data["boundary"]]).buffer(0)
    out = {"name": data["name"], "area_km2": data["area_km2"], "bands_km": BANDS_KM, "source": data["source"]}

    # --- buildings ---------------------------------------------------------
    polys, kinds = [], []
    for kind, _levels, pts in data["buildings"]:
        if len(pts) >= 4:
            p = Polygon(pts)
            if not p.is_valid:
                p = p.buffer(0)
            if p.geom_type == "Polygon" and p.area >= 4:
                polys.append(p)
                kinds.append(kind)
    geoms = np.array(polys, dtype=object)
    area = shapely.area(geoms)
    main = np.array([(k not in AUX) and a >= 35 for k, a in zip(kinds, area)])
    geoms, area = geoms[main], area[main]
    tags = np.array(kinds)[main]
    n = len(geoms)
    cent = shapely.get_coordinates(shapely.centroid(geoms))
    dist = np.hypot(cent[:, 0], cent[:, 1])
    tree = STRtree(geoms)
    a, b = tree.query(geoms, predicate="dwithin", distance=0.4)
    keep = a < b
    a, b = a[keep], b[keep]
    parent = np.arange(n)

    def find(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i

    neighbours = np.zeros(n, dtype=int)
    for i, j in zip(a.tolist(), b.tolist()):
        neighbours[i] += 1
        neighbours[j] += 1
        ri, rj = find(i), find(j)
        if ri != rj:
            parent[ri] = rj
    roots = np.array([find(i) for i in range(n)])
    group_size = np.bincount(roots, minlength=n)[roots]
    # Nearest other main building, wall to wall.
    idx, near_d = tree.query_nearest(geoms, exclusive=True, return_distance=True, all_matches=False)
    gap_wall = np.full(n, np.nan)
    gap_wall[idx[0]] = near_d
    rects = shapely.minimum_rotated_rectangle(geoms)

    # Kind of house: row (3 or more in a group), pair, detached small (a
    # one-family house), detached large.
    kind = np.where(group_size >= 3, "row", np.where(group_size == 2, "pair", np.where(area <= 220, "single", "large")))

    bands = defaultdict(lambda: defaultdict(list))
    for i in range(n):
        band = band_of(dist[i])
        if band:
            bands[band]["kind"].append(kind[i])
            bands[band]["area"].append(area[i])
            bands[band]["gap"].append(gap_wall[i])
            bands[band]["group"].append(group_size[i])

    # --- houses along streets ---------------------------------------------
    lines = [LineString(pts) for k, _s, pts in data["roads"] if k in STREETS and len(pts) >= 2]
    lines = np.array([l for l in lines if l.length >= 15], dtype=object)
    road_tree = STRtree(lines)
    (bi, ri), rd = road_tree.query_nearest(geoms, max_distance=40, return_distance=True, all_matches=False)
    good = shapely.get_type_id(rects[bi]) == 3
    bi, ri, rd = bi[good], ri[good], rd[good]
    pos = shapely.line_locate_point(lines[ri], shapely.centroid(geoms[bi]))
    p0 = shapely.get_coordinates(shapely.line_interpolate_point(lines[ri], np.maximum(pos - 2, 0)))
    p1 = shapely.get_coordinates(shapely.line_interpolate_point(lines[ri], pos + 2))
    tangent = p1 - p0
    norm = np.hypot(tangent[:, 0], tangent[:, 1])
    ok = norm > 0.5
    bi, ri, rd, pos, tangent, norm, p0 = bi[ok], ri[ok], rd[ok], pos[ok], tangent[ok], norm[ok], p0[ok]
    tangent = tangent / norm[:, None]
    corners = shapely.get_coordinates(shapely.get_exterior_ring(rects[bi])).reshape(-1, 5, 2)[:, :4, :]
    along = np.einsum("nkj,nj->nk", corners, tangent)
    across = np.einsum("nkj,nj->nk", corners, np.stack([-tangent[:, 1], tangent[:, 0]], axis=1))
    width = along.max(axis=1) - along.min(axis=1)
    depth = across.max(axis=1) - across.min(axis=1)
    rel = cent[bi] - p0
    side = np.sign(tangent[:, 0] * rel[:, 1] - tangent[:, 1] * rel[:, 0])
    rows = defaultdict(list)
    for k in range(len(bi)):
        rows[(int(ri[k]), int(side[k]))].append((pos[k], width[k], int(bi[k])))
    for i, w, d, s in zip(bi.tolist(), width.tolist(), depth.tolist(), rd.tolist()):
        band = band_of(dist[i])
        if band:
            bands[band]["width_" + kind[i]].append(w)
            bands[band]["depth_" + kind[i]].append(d)
            bands[band]["setback_" + kind[i]].append(s)
    street_stats = defaultdict(lambda: defaultdict(list))
    for (road, _side), items in rows.items():
        if len(items) < 3:
            continue
        items.sort()
        mid = items[len(items) // 2][2]
        band = band_of(dist[mid])
        if not band:
            continue
        covered, run, runs, gaps, pitch = 0.0, 1, [], [], []
        start, end = items[0][0] - items[0][1] / 2, items[0][0] + items[0][1] / 2
        first = start
        for (s0, w0, i0), (s1, w1, i1) in zip(items, items[1:]):
            gap = (s1 - w1 / 2) - (s0 + w0 / 2)
            if gap > 45:
                # The row ends here: a side street, a park, the edge of town.
                covered += end - start
                start = s1 - w1 / 2
                runs.append(run)
                run = 1
            else:
                gaps.append(max(gap, 0.0))
                pitch.append((s1 - s0, kind[i0], kind[i1]))
                if gap <= 1.5:
                    run += 1
                else:
                    runs.append(run)
                    run = 1
            end = s1 + w1 / 2
        covered += end - start
        runs.append(run)
        span = end - first
        if span < 30:
            continue
        st = street_stats[band]
        gap_sum = sum(gaps)
        st["front"].append(100 * (1 - gap_sum / max(gap_sum + sum(i[1] for i in items), 1)))
        st["gaps"].extend(gaps)
        st["runs"].extend(runs)
        for d, k0, k1 in pitch:
            if k0 == k1:
                st["pitch_" + k0].append(d)

    out["bands"] = {}
    for band in [f"{BANDS_KM[i]}-{BANDS_KM[i + 1]}" for i in range(len(BANDS_KM) - 1)]:
        if band not in bands or len(bands[band]["kind"]) < 30:
            continue
        v = bands[band]
        count = Counter(v["kind"])
        total = sum(count.values())
        ar = np.asarray(v["area"])
        kinds_arr = np.asarray(v["kind"])
        gaps = np.asarray(v["gap"])
        gaps = gaps[~np.isnan(gaps)]
        row = {
            "buildings": total,
            "share_count": {k: round(count[k] / total, 3) for k in ("row", "pair", "single", "large")},
            "share_footprint": {k: round(float(ar[kinds_arr == k].sum() / ar.sum()), 3) for k in ("row", "pair", "single", "large")},
            "row_length": pct([g for g, k in zip(v["group"], v["kind"]) if k == "row"]),
            "wall_gap": pct(gaps),
            "wall_gap_share": {
                "0": round(float((gaps < 0.5).mean()), 3), "0.5-3": round(float(((gaps >= 0.5) & (gaps < 3)).mean()), 3),
                "3-8": round(float(((gaps >= 3) & (gaps < 8)).mean()), 3), "8-20": round(float(((gaps >= 8) & (gaps < 20)).mean()), 3),
                "20+": round(float((gaps >= 20).mean()), 3),
            },
        }
        for k in ("row", "pair", "single", "large"):
            for m in ("width", "depth", "setback"):
                row[f"{m}_{k}"] = pct(v[f"{m}_{k}"])
        st = street_stats.get(band)
        if st and len(st["front"]) >= 5:
            g = np.asarray(st["gaps"])
            row["street"] = {
                "sides": len(st["front"]),
                "front_share": pct(st["front"]),
                "sides_closed": round(float((np.asarray(st["front"]) >= 90).mean()), 3),
                "sides_open": round(float((np.asarray(st["front"]) < 60).mean()), 3),
                "gap": pct(g[g > 1.5]) if (g > 1.5).sum() >= 5 else None,
                "gap_none": round(float((g <= 1.5).mean()), 3),
                "run_houses": pct(st["runs"]),
                "pitch": {k[6:]: pct(st[k]) for k in st if k.startswith("pitch_")},
            }
        out["bands"][band] = row

    # --- quarters of one-family houses and of rows ------------------------
    cells = defaultdict(list)
    for i in range(n):
        cells[(int(cent[i, 0] // CELL), int(cent[i, 1] // CELL))].append(kind[i])
    cell_kind = {}
    for key, ks in cells.items():
        if len(ks) < 3:
            continue
        c = Counter(ks)
        loose = (c["single"] + c["pair"]) / len(ks)
        tight = c["row"] / len(ks)
        cell_kind[key] = "single" if loose >= 0.7 else "row" if tight >= 0.6 else "mixed"
    out["cells"] = dict(Counter(cell_kind.values()))
    quarters = {}
    for want in ("single", "row"):
        todo = {k for k, v in cell_kind.items() if v == want}
        found = []
        while todo:
            stack = [todo.pop()]
            members = []
            while stack:
                x, y = stack.pop()
                members.append((x, y))
                for dx in (-1, 0, 1):
                    for dy in (-1, 0, 1):
                        q = (x + dx, y + dy)
                        if q in todo:
                            todo.remove(q)
                            stack.append(q)
            cx = (sum(m[0] for m in members) / len(members) + 0.5) * CELL
            cy = (sum(m[1] for m in members) / len(members) + 0.5) * CELL
            found.append((len(members), round(math.hypot(cx, cy))))
        found.sort(reverse=True)
        sizes = [f[0] for f in found]
        quarters[want] = {
            "count": len(found), "cells": sum(sizes), "size_ha": pct(sizes),
            "largest": found[:8],
            "in_quarters_of_10ha": round(sum(s for s in sizes if s >= 10) / max(sum(sizes), 1), 3),
        }
        by_band = Counter()
        for (x, y), v in cell_kind.items():
            band = band_of(math.hypot((x + 0.5) * CELL, (y + 0.5) * CELL))
            if band:
                by_band[(band, v)] += 1
    out["quarters"] = quarters
    out["cells_by_band"] = {}
    for (band, v), c in sorted(by_band.items()):
        out["cells_by_band"].setdefault(band, {})[v] = c

    # --- green ------------------------------------------------------------
    green = defaultdict(list)
    for k, pts, holes in data["areas"]:
        if k in GREEN_KINDS and len(pts) >= 4:
            p = Polygon(pts, [h for h in holes if len(h) >= 4]).buffer(0)
            if not p.is_empty:
                green[k].append(p)
    out["green"] = {"share": {}, "by_band": {}, "sizes_m2": {}, "count_per_km2": {}}
    unions = {k: unary_union(v).intersection(shape) for k, v in green.items()}
    for k, u in unions.items():
        out["green"]["share"][k] = round(u.area / shape.area, 4)
        sizes = [p.area for p in green[k]]
        out["green"]["sizes_m2"][k] = pct(sizes)
        out["green"]["count_per_km2"][k] = round(len(sizes) / (shape.area / 1e6), 2)
    centre = Point(0, 0)
    for i in range(len(BANDS_KM) - 1):
        ring = centre.buffer(BANDS_KM[i + 1] * 1000, 64).difference(centre.buffer(BANDS_KM[i] * 1000, 64)).intersection(shape)
        if ring.area < 1e4:
            continue
        row = {"land_km2": round(ring.area / 1e6, 2)}
        for k, u in unions.items():
            row[k] = round(u.intersection(ring).area / ring.area, 4)
        built = geoms[(dist >= BANDS_KM[i] * 1000) & (dist < BANDS_KM[i + 1] * 1000)]
        row["built"] = round(float(shapely.area(built).sum()) / ring.area, 4)
        out["green"]["by_band"][f"{BANDS_KM[i]}-{BANDS_KM[i + 1]}"] = row
    # How far the people live from a park: every twentieth house.
    if green["park"]:
        parks = [p for p in green["park"] if p.area >= 2000]
        if parks:
            park_tree = STRtree(parks)
            sample = shapely.centroid(geoms[::20])
            _i, d = park_tree.query_nearest(sample, return_distance=True, all_matches=False)
            out["green"]["park_distance_m"] = pct(d)

    # --- land parcels, where a cadastre file is given ---------------------
    if len(sys.argv) > 4:
        cad = json.load(gzip.open(sys.argv[4]))
        tangent_of = {int(i): tangent[k] for k, i in enumerate(bi.tolist())}
        width_of = {int(i): float(width[k]) for k, i in enumerate(bi.tolist())}
        plots, uses = [], []
        for use, rings in cad["parcels"]:
            if len(rings[0]) >= 4:
                q = Polygon(rings[0])
                if q.is_valid and 40 <= q.area <= 6000:
                    plots.append(shapely.geometry.polygon.orient(q.simplify(1.0)))
                    uses.append(use.split(";")[0])
        plots = np.array(plots, dtype=object)
        plot_tree = STRtree(plots)
        hb, hp = plot_tree.query(shapely.centroid(geoms), predicate="within")
        houses = defaultdict(list)
        for i, q in zip(hb.tolist(), hp.tolist()):
            houses[q].append(i)
        # Without a land use in the cadastre, a plot counts as a home plot
        # when it lies in a residential area of the map.
        living = [Polygon(pts) for k, pts, _h in data["areas"] if k == "residential" and len(pts) >= 4]
        living = [p if p.is_valid else p.buffer(0) for p in living]
        in_living = np.zeros(len(plots), dtype=bool)
        if living:
            in_living[STRtree(living).query(shapely.centroid(plots), predicate="within")[0]] = True
        built = np.zeros(len(plots), dtype=bool)
        built[list(houses)] = True
        lived = np.zeros(len(plots), dtype=bool)
        for q, mine in houses.items():
            lived[q] = any(tags[j] in HOMES or (tags[j] == "yes" and kind[j] != "large") for j in mine)
        home = np.array([(u.startswith("Wohnbau") or "gemischt" in u) if u else bool(in_living[q] or lived[q]) for q, u in enumerate(uses)])

        # Which edges of a plot lie on a street: close to a street line, about
        # parallel to it, and with no built plot in between.
        ring_xy, ring_of = shapely.get_coordinates(shapely.get_exterior_ring(plots), return_index=True)
        same = ring_of[1:] == ring_of[:-1]
        e0, e1, eplot = ring_xy[:-1][same], ring_xy[1:][same], ring_of[:-1][same]
        evec = e1 - e0
        elen = np.hypot(evec[:, 0], evec[:, 1])
        use_e = (elen >= 2.0) & built[eplot]
        e0, e1, eplot, evec, elen = e0[use_e], e1[use_e], eplot[use_e], evec[use_e], elen[use_e]
        edir = evec / elen[:, None]
        mid = (e0 + e1) / 2
        mids = shapely.points(mid)
        (ei, er), ed = road_tree.query_nearest(mids, max_distance=FRONT_REACH, return_distance=True, all_matches=False)
        rpos = shapely.line_locate_point(lines[er], mids[ei])
        ra = shapely.get_coordinates(shapely.line_interpolate_point(lines[er], np.maximum(rpos - 2, 0)))
        rb = shapely.get_coordinates(shapely.line_interpolate_point(lines[er], rpos + 2))
        rt = rb - ra
        rt /= np.maximum(np.hypot(rt[:, 0], rt[:, 1]), 1e-6)[:, None]
        parallel = np.abs(np.einsum("ij,ij->i", rt, edir[ei])) >= math.cos(math.radians(35))
        ei, ed = ei[parallel], ed[parallel]
        normal = np.stack([edir[ei, 1], -edir[ei, 0]], axis=1)
        way = shapely.get_coordinates(shapely.line_interpolate_point(lines[er[parallel]], rpos[parallel])) - mid[ei]
        # The street must lie on the outer side, and the way to it must not
        # cross another built plot. A lane running along the boundary counts.
        blocked = (np.einsum("ij,ij->i", way, normal) <= 0) & (ed > 3)
        for probe in (mid[ei] + 2.0 * normal, mid[ei] + way / 3, mid[ei] + way * 2 / 3):
            oi, oq = plot_tree.query(shapely.points(probe), predicate="within")
            hit = built[oq] & (oq != eplot[ei[oi]]) & (ed[oi] > 3)
            blocked[oi[hit]] = True
        front = np.zeros(len(elen), dtype=bool)
        front[ei[~blocked]] = True
        edges_of = defaultdict(list)
        for k, q in enumerate(eplot.tolist()):
            edges_of[q].append(k)
        street_d = np.full(n, 999.0)
        (si, _sr), sd = road_tree.query_nearest(geoms, max_distance=200, return_distance=True, all_matches=False)
        street_d[si] = sd

        drives = np.array([LineString(pts) for k, _s, pts in data["roads"] if k == "service" and len(pts) >= 2], dtype=object)
        drive_tree = STRtree(drives) if len(drives) else None
        stats = defaultdict(lambda: defaultdict(list))
        empty, where, rear = Counter(), Counter(), Counter()
        back_far, back_drive = [], []
        where_of = {}
        for q, plot in enumerate(plots):
            mine = houses.get(q, [])
            band = band_of(math.hypot(plot.centroid.x, plot.centroid.y))
            if not mine:
                if home[q] and band:
                    empty[(band, "empty")] += 1
                continue
            if band and home[q]:
                empty[(band, "built")] += 1
            i = max(mine, key=lambda j: area[j])
            if not home[q]:
                continue
            box = np.asarray(plot.minimum_rotated_rectangle.exterior.coords)
            longest = max(math.dist(box[0], box[1]), math.dist(box[1], box[2]))
            # Position in the block from the edges on a street.
            ks = edges_of[q]
            fk = [k for k in ks if front[k]]
            frontage = float(elen[fk].sum()) if fk else 0.0
            where_q = "normal"
            if frontage < 2.5:
                where_q = "back"
                back_far.append(float(lines[road_tree.nearest(plot)].distance(plot)))
                if drive_tree is not None:
                    back_drive.append(float(drives[drive_tree.nearest(plot)].distance(plot)))
            else:
                lead = max(fk, key=lambda k: elen[k])
                turned = [k for k in fk if abs(float(edir[k] @ edir[lead])) < math.cos(math.radians(45))]
                across = [abs(float((mid[k] - mid[lead]) @ np.array([-edir[lead][1], edir[lead][0]]))) for k in fk if k not in turned]
                if turned and float(elen[turned].sum()) >= 5:
                    where_q = "corner"
                elif across and max(across) >= 12:
                    where_q = "through"
                elif frontage < 6 and longest >= 2.2 * frontage and plot.area >= 250:
                    where_q = "flag"
                sides = [k for k in ks if not front[k] and elen[k] >= 8 and abs(float(edir[k] @ edir[lead])) < math.cos(math.radians(45))]
                if sides and where_q == "normal":
                    dev = [abs(90 - math.degrees(math.acos(min(abs(float(edir[k] @ edir[lead])), 1.0)))) for k in sides]
                    stats[kind[i]]["side_off_square"].append(float(np.average(dev, weights=elen[sides])))
            where_of[q] = where_q
            if band:
                where[(band, where_q)] += 1
                where[(kind[i], where_q)] += 1
                near = min(street_d[j] for j in mine)
                for j in mine:
                    rear[(band, where_q in ("back", "flag") or street_d[j] >= near + 12)] += 1
            t = tangent_of.get(i)
            if t is None:
                continue
            xy = np.asarray(plot.exterior.coords)
            al, ac = xy @ t, xy @ np.array([-t[1], t[0]])
            w, d = al.max() - al.min(), ac.max() - ac.min()
            for key in (kind[i], kind[i] + "|" + (band or ""), kind[i] + "/" + where_q):
                st = stats[key]
                st["width"].append(w)
                st["depth"].append(d)
                st["area"].append(plot.area)
                st["frontage"].append(frontage)
                st["fill"].append(100 * plot.area / max(w * d, 1))
                st["corners"].append(len(plot.exterior.coords) - 1)
                st["coverage"].append(100 * float(area[mine].sum()) / plot.area)
                st["house_share_of_width"].append(100 * min(width_of[i] / max(w, 1), 1.0))
        out["parcels"] = {"source": cad["source"], "count": len(plots), "kinds": {}, "empty_home_plots": {}, "position": {}, "rear_houses": {}}
        if os.environ.get("CITY_DEBUG"):
            # CITY_DEBUG="x,y,half,file.png": draw plots, street edges and back plots there.
            import matplotlib
            matplotlib.use("Agg")
            import matplotlib.pyplot as plt
            cx, cy, half, name = os.environ["CITY_DEBUG"].split(",")
            if cx.startswith("b"):
                # "b8-12,40,...": the 40th back plot of that ring.
                pick = [q for q, w in where_of.items() if w == "back" and band_of(math.hypot(plots[q].centroid.x, plots[q].centroid.y)) == cx[1:]][int(cy)]
                cx, cy = plots[pick].centroid.x, plots[pick].centroid.y
            cx, cy, half = float(cx), float(cy), float(half)
            box = shapely.box(cx - half, cy - half, cx + half, cy + half)
            fig, ax = plt.subplots(figsize=(14, 14), dpi=110)
            for q in plot_tree.query(box):
                x, y = plots[q].exterior.xy
                ax.fill(x, y, fc="#f3c6c0" if where_of.get(q) == "back" else "#ffe9b0" if where_of.get(q) == "corner" else "#d8ecd0" if where_of.get(q) == "through" else "#c9b6f0" if where_of.get(q) == "flag" else "#fff", ec="#999", lw=0.5)
            for i in tree.query(box):
                ax.fill(*geoms[i].exterior.xy, fc="#555", ec="none")
            for r in road_tree.query(box):
                ax.plot(*lines[r].xy, color="#1f5fbf", lw=1.2)
            if drive_tree is not None:
                for r in drive_tree.query(box):
                    ax.plot(*drives[r].xy, color="#1f5fbf", lw=0.8, ls=":")
            for k in np.where(front)[0]:
                if abs(mid[k][0] - cx) < half and abs(mid[k][1] - cy) < half:
                    ax.plot([e0[k][0], e1[k][0]], [e0[k][1], e1[k][1]], color="#0a0", lw=2.5)
            ax.set_xlim(cx - half, cx + half)
            ax.set_ylim(cy - half, cy + half)
            ax.set_aspect("equal")
            fig.savefig(name)
        out["parcels"]["back_plot_to_street_m"] = pct(back_far)
        out["parcels"]["back_plot_to_driveway_m"] = pct(back_drive)
        for key, st in sorted(stats.items()):
            if len(st["width"]) >= 20:
                row = {"n": len(st["width"])}
                for m, v in st.items():
                    row[m] = pct(v)
                c = np.asarray(st["corners"])
                row["four_corners"] = round(float((c == 4).mean()), 3)
                row["five_plus"] = round(float((c >= 5).mean()), 3)
                if st.get("side_off_square"):
                    row["sides_square_within_10deg"] = round(float((np.asarray(st["side_off_square"]) <= 10).mean()), 3)
                out["parcels"]["kinds"][key] = row
        for group in list(out["bands"]) + ["row", "pair", "single", "large"]:
            total = sum(where[(group, p)] for p in POSITIONS)
            if total >= 30:
                out["parcels"]["position"][group] = {p: round(where[(group, p)] / total, 3) for p in POSITIONS} | {"n": total}
        for band in out["bands"]:
            done, none = empty[(band, "built")], empty[(band, "empty")]
            if done + none >= 30:
                out["parcels"]["empty_home_plots"][band] = round(none / (done + none), 3)
            if rear[(band, True)] + rear[(band, False)] >= 30:
                out["parcels"]["rear_houses"][band] = round(rear[(band, True)] / (rear[(band, True)] + rear[(band, False)]), 3)

    json.dump(out, open(sys.argv[2], "w"), indent=1)
    print(data["name"], n, "main buildings", {k: round(float((kind == k).mean()), 2) for k in ("row", "pair", "single", "large")})

    if len(sys.argv) > 3 and sys.argv[3] != "-":
        import matplotlib
        matplotlib.use("Agg")
        import matplotlib.pyplot as plt
        from matplotlib.collections import LineCollection, PolyCollection

        minx, miny, maxx, maxy = shape.bounds
        w, h = maxx - minx, maxy - miny
        fig = plt.figure(figsize=(16, 16 * h / w), dpi=220)
        ax = fig.add_axes([0, 0, 1, 1])
        colors = {"forest": "#b9d6a8", "park": "#8fce7a", "cemetery": "#9bbf9b", "allotments": "#c9d98a", "field": "#eef0d8", "grass": "#dcebc8", "sport": "#cfe6c0", "water": "#a8c8ea"}
        for k in ("field", "grass", "forest", "sport", "allotments", "cemetery", "park", "water"):
            ax.add_collection(PolyCollection([np.asarray(p.exterior.coords) for p in green.get(k, []) if p.geom_type == "Polygon"], facecolors=colors[k], edgecolors="none"))
        ax.add_collection(LineCollection([np.asarray(pts) for _k, _s, pts in data["roads"] if _k != "service"], colors="#bbb", linewidths=0.25))
        tone = {"row": "#b3261e", "pair": "#e08a1e", "single": "#1f5fbf", "large": "#555"}
        for k, c in tone.items():
            ax.add_collection(PolyCollection([np.asarray(g.exterior.coords) for g in geoms[kind == k]], facecolors=c, edgecolors="none"))
        for geom in getattr(shape, "geoms", [shape]):
            ax.plot(*geom.exterior.xy, color="#333", lw=0.6)
        for r in (1, 2, 5, 10):
            ax.add_patch(plt.Circle((0, 0), r * 1000, fill=False, color="#000", lw=0.3, ls=":"))
        ax.set_xlim(minx, maxx)
        ax.set_ylim(miny, maxy)
        ax.set_aspect("equal")
        ax.axis("off")
        ax.text(minx + w * 0.01, maxy - h * 0.02, f"{data['name']}: rot Zeilen (3+), orange Doppelhäuser, blau freistehend bis 220 m², grau große Einzelbauten. Kreise 1, 2, 5, 10 km. © OpenStreetMap-Mitwirkende", fontsize=7, va="top")
        fig.savefig(sys.argv[3])


if __name__ == "__main__":
    main()

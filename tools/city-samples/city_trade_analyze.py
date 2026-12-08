"""Measure trade and industry of a whole town: how much land they take, where
the areas lie, how large halls, plots and blocks are, how supermarkets sit.

Usage: city_trade_analyze.py <city.json.gz> <trade.json.gz> <out.json> [parcels.json.gz] [map.png]
"""
import gzip
import json
import math
import sys
from collections import Counter, defaultdict

import numpy as np
import shapely
from shapely.geometry import LineString, Point, Polygon
from shapely.ops import polygonize, unary_union
from shapely.strtree import STRtree

BANDS_KM = [0, 1, 2, 3, 5, 8, 12, 20, 40]
AUX = {"garage", "garages", "shed", "carport", "hut", "roof", "greenhouse", "kiosk", "transformer_tower", "service", "bunker", "cabin", "container"}
STREETS = {"residential", "living_street", "unclassified", "tertiary", "secondary", "primary", "pedestrian", "trunk", "service_main"}
MAINS = {"primary", "secondary", "trunk", "primary_link", "secondary_link", "trunk_link"}
# Hall sizes by footprint, m2.
SIZES = [("tiny", 0, 200), ("small", 200, 800), ("medium", 800, 3000), ("large", 3000, 10000), ("huge", 10000, 1e9)]
TRADE = ("industrial", "commercial", "retail")


def band_of(d):
    for i in range(len(BANDS_KM) - 1):
        if d < BANDS_KM[i + 1] * 1000:
            return f"{BANDS_KM[i]}-{BANDS_KM[i + 1]}"
    return None


def pct(values, qs=(10, 25, 50, 75, 90)):
    if len(values) < 5:
        return None
    return [round(float(v), 1) for v in np.percentile(np.asarray(values, dtype=float), qs)]


def size_of(a):
    return next(name for name, lo, hi in SIZES if lo <= a < hi)


def poly(pts, holes=()):
    p = Polygon(pts, [h for h in holes if len(h) >= 4])
    return p if p.is_valid else p.buffer(0)


def sides(g):
    box = np.asarray(g.minimum_rotated_rectangle.exterior.coords)
    a, b = math.dist(box[0], box[1]), math.dist(box[1], box[2])
    return min(a, b), max(a, b)


def main():
    city = json.load(gzip.open(sys.argv[1]))
    trade = json.load(gzip.open(sys.argv[2]))
    shape = unary_union([Polygon(o, i) for o, i in city["boundary"]]).buffer(0)
    out = {"name": city["name"], "area_km2": city["area_km2"], "source": city["source"]}

    # --- land -------------------------------------------------------------
    land = defaultdict(list)
    for kind, pts, holes in trade["land"]:
        if len(pts) >= 4:
            kind = "industrial" if kind in ("port", "depot", "logistics", "harbour") else kind
            g = poly(pts, holes)
            if not g.is_empty:
                land[kind].append(g)
    homes = unary_union([poly(pts) for k, pts, _h in city["areas"] if k == "residential" and len(pts) >= 4])
    merged = {k: unary_union(v).intersection(shape) for k, v in land.items()}
    settled = homes.area + sum(merged[k].area for k in TRADE if k in merged)
    out["land_share_of_town"] = {k: round(g.area / shape.area, 4) for k, g in merged.items()}
    out["land_share_of_settled"] = {k: round(merged[k].area / settled, 4) for k in TRADE if k in merged}
    out["land_share_of_settled"]["residential"] = round(homes.area / settled, 4)
    rings = {}
    for i in range(len(BANDS_KM) - 1):
        ring = Point(0, 0).buffer(BANDS_KM[i + 1] * 1000, 64).difference(Point(0, 0).buffer(BANDS_KM[i] * 1000, 64)).intersection(shape)
        if ring.area < 1e4:
            continue
        row = {"land_km2": round(ring.area / 1e6, 2), "residential": round(homes.intersection(ring).area / ring.area, 4)}
        for k in TRADE:
            if k in merged:
                row[k] = round(merged[k].intersection(ring).area / ring.area, 4)
        rings[f"{BANDS_KM[i]}-{BANDS_KM[i + 1]}"] = row
    out["land_by_ring"] = rings

    # --- zones: touching areas of one kind, joined across a street ----------
    rails = [LineString(pts) for k, tunnel, pts in city["lines"] if k in ("rail", "light_rail") and not tunnel and len(pts) >= 2]
    waters = [LineString(pts) for k, _t, pts in city["lines"] if k in ("river", "canal") and len(pts) >= 2]
    waters += [poly(pts).exterior for k, pts, _h in city["areas"] if k == "water" and len(pts) >= 4 and poly(pts).area >= 20000]
    mains = [LineString(pts) for k, _s, pts in city["roads"] if k in MAINS and len(pts) >= 2]
    motorways = [LineString(pts) for k, _s, pts in city["roads"] if k in ("motorway", "motorway_link") and len(pts) >= 2]
    rail_u, water_u, main_u, motor_u = (unary_union(x) if x else None for x in (rails, waters, mains, motorways))
    zones = {}
    for k in TRADE:
        if k not in merged:
            continue
        grown = merged[k].buffer(15).buffer(-15)
        parts = [g for g in getattr(grown, "geoms", [grown]) if g.area >= 2000]
        zones[k] = parts
        ha = np.array([g.area / 1e4 for g in parts])
        dist = np.array([math.hypot(g.centroid.x, g.centroid.y) for g in parts])
        order = np.argsort(dist)
        cum = np.cumsum(ha[order]) / ha.sum()
        row = {
            "count": len(parts), "size_ha": pct(ha), "largest_ha": [round(float(v), 1) for v in sorted(ha, reverse=True)[:6]],
            "area_in_zones_from_10ha": round(float(ha[ha >= 10].sum() / ha.sum()), 3),
            "area_in_zones_from_50ha": round(float(ha[ha >= 50].sum() / ha.sum()), 3),
            "centre_distance_m_by_area": [round(float(dist[order][np.searchsorted(cum, q)])) for q in (0.1, 0.25, 0.5, 0.75, 0.9)],
        }
        for name, ref, reach in (("rail_100m", rail_u, 100), ("water_150m", water_u, 150), ("main_road_100m", main_u, 100), ("motorway_800m", motor_u, 800)):
            if ref is not None:
                hit = np.array([g.distance(ref) <= reach for g in parts])
                row["at_" + name] = round(float(ha[hit].sum() / ha.sum()), 3)
                big = ha >= 10
                if big.any():
                    row["at_" + name + "_from_10ha"] = round(float(ha[hit & big].sum() / ha[big].sum()), 3)
        zones_row = row
        out.setdefault("zones", {})[k] = zones_row

    # --- buildings in trade land -------------------------------------------
    geoms, tags = [], []
    for tag, _levels, pts in city["buildings"]:
        if len(pts) >= 4 and tag not in AUX:
            g = poly(pts)
            if g.geom_type == "Polygon" and g.area >= 30:
                geoms.append(g)
                tags.append(tag)
    geoms = np.array(geoms, dtype=object)
    area = shapely.area(geoms)
    cents = shapely.centroid(geoms)
    tree = STRtree(geoms)
    in_kind = np.full(len(geoms), "", dtype=object)
    for k in TRADE:
        if k in zones:
            zt = STRtree(zones[k])
            hit = zt.query(cents, predicate="within")[0]
            in_kind[hit] = k
    # Halls that touch count as one hall.
    a, b = tree.query(geoms, predicate="dwithin", distance=0.4)
    parent = np.arange(len(geoms))

    def find(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i

    for i, j in zip(a.tolist(), b.tolist()):
        if i < j and in_kind[i] and in_kind[i] == in_kind[j]:
            parent[find(i)] = find(j)
    groups = defaultdict(list)
    for i in range(len(geoms)):
        if in_kind[i]:
            groups[find(i)].append(i)
    out["halls"] = {}
    hall_geom, hall_kind = [], []
    for k in TRADE:
        rows = defaultdict(lambda: defaultdict(list))
        for members in groups.values():
            if in_kind[members[0]] != k:
                continue
            g = unary_union(list(geoms[members])) if len(members) > 1 else geoms[members[0]]
            fa = float(area[members].sum())
            short, long_ = sides(g)
            hall_geom.append(g)
            hall_kind.append(k)
            for key in ("all", size_of(fa)):
                rows[key]["area"].append(fa)
                rows[key]["short"].append(short)
                rows[key]["long"].append(long_)
                rows[key]["fill"].append(100 * fa / max(short * long_, 1))
                rows[key]["parts"].append(len(members))
        total_n = len(rows["all"]["area"])
        total_a = sum(rows["all"]["area"])
        res = {}
        for key, st in rows.items():
            res[key] = {"n": len(st["area"]), "share_count": round(len(st["area"]) / max(total_n, 1), 3), "share_area": round(sum(st["area"]) / max(total_a, 1), 3)}
            for m, v in st.items():
                res[key][m] = pct(v)
        zone_area = sum(g.area for g in zones.get(k, []))
        res["coverage_of_zone"] = round(total_a / max(zone_area, 1), 3)
        res["halls_per_ha"] = round(total_n / max(zone_area / 1e4, 1), 2)
        out["halls"][k] = res

    # --- streets and blocks in trade zones ----------------------------------
    street_lines = [LineString(pts) for k, s, pts in city["roads"] if (k in STREETS or (k == "service" and s == "")) and len(pts) >= 2]
    public = [LineString(pts) for k, s, pts in city["roads"] if k in STREETS and len(pts) >= 2]
    public_u = unary_union(public)
    all_u = unary_union(street_lines)
    blocks = np.array([b for b in polygonize(public_u) if 1500 <= b.area <= 2_000_000], dtype=object)
    bc = shapely.centroid(blocks)
    out["streets"] = {}
    for k in TRADE + ("residential",):
        parts = zones.get(k) if k != "residential" else [g for g in getattr(homes, "geoms", [homes]) if g.area >= 2000]
        if not parts:
            continue
        zone_u = unary_union(parts)
        zt = STRtree(parts)
        hit = np.unique(zt.query(bc, predicate="within")[0])
        mine = [b for b in blocks[hit] if b.intersection(zone_u).area >= 0.6 * b.area]
        row = {
            "public_km_per_km2": round(public_u.intersection(zone_u.buffer(8)).length / 1000 / (zone_u.area / 1e6), 2),
            "with_yard_roads_km_per_km2": round(all_u.intersection(zone_u.buffer(8)).length / 1000 / (zone_u.area / 1e6), 2),
            "blocks": len(mine),
        }
        if len(mine) >= 5:
            row["block_area_m2"] = pct([b.area for b in mine])
            ss = [sides(b) for b in mine]
            row["block_short_m"] = pct([s[0] for s in ss])
            row["block_long_m"] = pct([s[1] for s in ss])
        out["streets"][k] = row

    # --- plots in trade zones (cadastre) -------------------------------------
    if len(sys.argv) > 4 and sys.argv[4] != "-":
        cad = json.load(gzip.open(sys.argv[4]))
        plots = []
        for _use, ring in ((u, r[0]) for u, r in cad["parcels"]):
            if len(ring) >= 4:
                q = Polygon(ring)
                if q.is_valid and 150 <= q.area <= 400_000:
                    plots.append(q)
        plots = np.array(plots, dtype=object)
        pt = STRtree(plots)
        pc = shapely.centroid(plots)
        hb, hp = pt.query(cents, predicate="within")
        on_plot = defaultdict(list)
        for i, q in zip(hb.tolist(), hp.tolist()):
            on_plot[q].append(i)
        out["plots"] = {}
        for k in TRADE:
            if k not in zones:
                continue
            zt = STRtree(zones[k])
            inside = np.unique(zt.query(pc, predicate="within")[0])
            rows = defaultdict(lambda: defaultdict(list))
            empty = 0
            for q in inside.tolist():
                mine = [i for i in on_plot.get(q, [])]
                if not mine:
                    empty += 1
                    continue
                built = float(area[mine].sum())
                short, long_ = sides(plots[q])
                for key in ("all", size_of(built)):
                    rows[key]["plot_area"].append(plots[q].area)
                    rows[key]["plot_short"].append(short)
                    rows[key]["plot_long"].append(long_)
                    rows[key]["coverage"].append(100 * built / plots[q].area)
                    rows[key]["buildings"].append(len(mine))
            res = {"empty_share": round(empty / max(len(inside), 1), 3)}
            for key, st in rows.items():
                res[key] = {"n": len(st["plot_area"])} | {m: pct(v) for m, v in st.items()}
            out["plots"][k] = res

    # --- supermarkets and other large shops ---------------------------------
    parks = [poly(pts) for access, pts in trade["parking"] if len(pts) >= 4 and access not in ("private", "no")]
    parks = np.array([p for p in parks if p.area >= 150], dtype=object)
    park_tree = STRtree(parks) if len(parks) else None
    homes_tree = STRtree([g for g in getattr(homes, "geoms", [homes])])
    shop_rows = defaultdict(lambda: defaultdict(list))
    seen = defaultdict(set)
    spots = defaultdict(list)
    for kind, pts, _brand in trade["shops"]:
        ref = Point(pts[0]) if len(pts) == 1 else poly(pts).representative_point()
        hit = tree.query(ref, predicate="within")
        if len(hit) == 0:
            hit = tree.query(ref.buffer(8), predicate="intersects")
        if len(hit) == 0:
            continue
        i = int(hit[0])
        if i in seen[kind]:
            continue
        seen[kind].add(i)
        spots[kind].append((ref.x, ref.y))
        st = shop_rows[kind]
        short, long_ = sides(geoms[i])
        touching = len(tree.query(geoms[i], predicate="dwithin", distance=0.4)) - 1
        lot = 0.0
        if park_tree is not None:
            near = park_tree.query(geoms[i], predicate="dwithin", distance=40)
            lot = float(sum(parks[j].area for j in near))
        st["building"].append(float(area[i]))
        st["short"].append(short)
        st["long"].append(long_)
        st["parking"].append(lot)
        st["has_parking"].append(lot >= 400)
        st["standalone"].append(touching == 0)
        st["centre_m"].append(math.hypot(ref.x, ref.y))
        st["in"].append(in_kind[i] or ("residential" if len(homes_tree.query(ref, predicate="within")) else "other"))
        if lot >= 400:
            st["parking_with"].append(lot)
            st["parking_per_building"].append(lot / float(area[i]))
            st["building_with_parking"].append(float(area[i]))
    out["shops"] = {}
    house_pts = cents[::15]
    for kind, st in shop_rows.items():
        n = len(st["building"])
        if n < 5:
            continue
        row = {"n": n, "per_km2_settled": round(n / (settled / 1e6), 2)}
        for m in ("building", "short", "long", "centre_m", "parking_with", "parking_per_building", "building_with_parking"):
            row[m] = pct(st[m]) if m != "parking_per_building" else (None if len(st[m]) < 5 else [round(float(v), 2) for v in np.percentile(st[m], (10, 25, 50, 75, 90))])
        row["has_parking"] = round(float(np.mean(st["has_parking"])), 3)
        row["standalone"] = round(float(np.mean(st["standalone"])), 3)
        row["in"] = {k: round(v / n, 3) for k, v in Counter(st["in"]).items()}
        st_tree = STRtree(shapely.points(spots[kind]))
        _i, d = st_tree.query_nearest(house_pts, return_distance=True, all_matches=False)
        row["house_to_nearest_m"] = pct(d)
        out["shops"][kind] = row

    json.dump(out, open(sys.argv[3], "w"), indent=1)
    print(city["name"], out["land_share_of_town"], {k: v["count"] for k, v in out.get("zones", {}).items()})

    if len(sys.argv) > 5:
        import matplotlib
        matplotlib.use("Agg")
        import matplotlib.pyplot as plt
        from matplotlib.collections import LineCollection, PolyCollection

        minx, miny, maxx, maxy = shape.bounds
        w, h = maxx - minx, maxy - miny
        fig = plt.figure(figsize=(16, 16 * h / w), dpi=200)
        ax = fig.add_axes([0, 0, 1, 1])
        tone = {"residential": "#ecdcd2", "industrial": "#c9b3e6", "commercial": "#f6c98f", "retail": "#f29c9c"}
        ax.add_collection(PolyCollection([np.asarray(g.exterior.coords) for g in getattr(homes, "geoms", [homes])], facecolors=tone["residential"], edgecolors="none"))
        for k in TRADE:
            ax.add_collection(PolyCollection([np.asarray(g.exterior.coords) for g in zones.get(k, [])], facecolors=tone[k], edgecolors="none"))
        ax.add_collection(PolyCollection([np.asarray(pts) for kk, pts, _h in city["areas"] if kk == "water"], facecolors="#a8c8ea", edgecolors="none"))
        ax.add_collection(LineCollection([np.asarray(pts) for kk, _s, pts in city["roads"] if kk in MAINS or kk.startswith("motorway")], colors="#888", linewidths=0.5))
        ax.add_collection(LineCollection([np.asarray(l.coords) for l in rails], colors="#222", linewidths=0.6, linestyles="dashed"))
        ax.add_collection(PolyCollection([np.asarray(g.exterior.coords) for g, k in zip(hall_geom, hall_kind) if g.geom_type == "Polygon"], facecolors="#444", edgecolors="none"))
        for kind, color in (("supermarket", "#d00000"), ("doityourself", "#0050c8")):
            if spots.get(kind):
                xs, ys = zip(*spots[kind])
                ax.scatter(xs, ys, s=5, color=color, zorder=5)
        for geom in getattr(shape, "geoms", [shape]):
            ax.plot(*geom.exterior.xy, color="#333", lw=0.6)
        for r in (1, 2, 5, 10):
            ax.add_patch(plt.Circle((0, 0), r * 1000, fill=False, color="#000", lw=0.3, ls=":"))
        ax.set_xlim(minx, maxx)
        ax.set_ylim(miny, maxy)
        ax.set_aspect("equal")
        ax.axis("off")
        ax.text(minx + w * 0.01, maxy - h * 0.02, f"{city['name']}: violett Industrie, orange Gewerbe, rot Einzelhandel, beige Wohnen, dunkel Hallen. Rote Punkte Supermärkte, blaue Baumärkte. Gestrichelt Bahn. © OpenStreetMap-Mitwirkende", fontsize=7, va="top")
        fig.savefig(sys.argv[5])


if __name__ == "__main__":
    main()

"""Cut a whole town out of a Geofabrik extract: everything inside its
administrative boundary, in metres around its centre.

Usage: city_full.py <extract.osm.pbf> <out.json.gz> <name> <admin_level> <lat> <lon> <radius_km>

Data: (c) OpenStreetMap contributors, ODbL 1.0.
"""
import gzip
import json
import math
import sys

import osmium
from shapely.geometry import Point, Polygon
from shapely.ops import unary_union
from shapely.prepared import prep

GREEN = {
    ("leisure", "park"): "park", ("leisure", "garden"): "park", ("leisure", "playground"): "park",
    ("landuse", "village_green"): "park", ("landuse", "recreation_ground"): "park",
    ("landuse", "cemetery"): "cemetery", ("amenity", "grave_yard"): "cemetery",
    ("landuse", "allotments"): "allotments",
    ("landuse", "forest"): "forest", ("natural", "wood"): "forest",
    ("landuse", "meadow"): "field", ("landuse", "farmland"): "field", ("landuse", "grass"): "grass",
    ("landuse", "orchard"): "field", ("natural", "scrub"): "forest", ("natural", "heath"): "field",
    ("leisure", "pitch"): "sport", ("leisure", "sports_centre"): "sport", ("leisure", "stadium"): "sport",
    ("leisure", "golf_course"): "sport",
    ("natural", "water"): "water", ("landuse", "reservoir"): "water", ("landuse", "basin"): "water",
    ("landuse", "residential"): "residential", ("landuse", "commercial"): "commercial",
    ("landuse", "retail"): "commercial", ("landuse", "industrial"): "industrial",
    ("landuse", "railway"): "railway",
}
ROADS = {
    "motorway", "trunk", "primary", "secondary", "tertiary", "unclassified", "residential",
    "living_street", "pedestrian", "service", "motorway_link", "trunk_link", "primary_link",
    "secondary_link", "tertiary_link",
}


def main():
    path, out, name, level = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4]
    lat0, lon0, radius = float(sys.argv[5]), float(sys.argv[6]), float(sys.argv[7]) * 1000
    kx, ky = 111_320.0 * math.cos(math.radians(lat0)), 110_540.0

    def xy(n):
        return (round((n.lon - lon0) * kx, 1), round((n.lat - lat0) * ky, 1))

    def near(p):
        return abs(p[0]) <= radius and abs(p[1]) <= radius

    keys = osmium.filter.KeyFilter("building", "landuse", "leisure", "natural", "highway", "boundary", "amenity", "railway", "waterway")
    roads, buildings, areas, rails, boundary = [], [], [], [], []
    for o in osmium.FileProcessor(path).with_areas().with_filter(keys):
        tags = o.tags
        if o.is_way():
            kind = tags.get("highway")
            rail = tags.get("railway")
            water = tags.get("waterway")
            if kind in ROADS or rail in ("rail", "light_rail", "tram", "subway") or water in ("river", "canal", "stream"):
                pts = [xy(n) for n in o.nodes if n.location.valid()]
                if len(pts) >= 2 and (near(pts[0]) or near(pts[-1])):
                    if kind in ROADS:
                        roads.append([kind, tags.get("service", ""), pts])
                    else:
                        rails.append([rail or water, tags.get("tunnel", ""), pts])
        elif o.is_area():
            if tags.get("boundary") == "administrative" and tags.get("name") == name and tags.get("admin_level") == level:
                for outer in o.outer_rings():
                    boundary.append([[xy(n) for n in outer], [[xy(n) for n in inner] for inner in o.inner_rings(outer)]])
                continue
            building = tags.get("building")
            kind = None
            if building and building != "no":
                kind = "building"
            else:
                for key in ("leisure", "landuse", "natural", "amenity"):
                    kind = GREEN.get((key, tags.get(key)))
                    if kind:
                        break
            if not kind:
                continue
            for outer in o.outer_rings():
                pts = [xy(n) for n in outer]
                if len(pts) < 4 or not near(pts[0]):
                    continue
                if kind == "building":
                    buildings.append([building, tags.get("building:levels", ""), pts])
                else:
                    areas.append([kind, pts, [[xy(n) for n in inner] for inner in o.inner_rings(outer)]])
    if not boundary:
        raise SystemExit(f"no boundary {name} at level {level}")
    shape = unary_union([Polygon(o, i) for o, i in boundary]).buffer(0)
    inside = prep(shape.buffer(30))
    roads = [r for r in roads if inside.contains(Point(r[2][len(r[2]) // 2]))]
    rails = [r for r in rails if inside.contains(Point(r[2][len(r[2]) // 2]))]
    buildings = [b for b in buildings if inside.contains(Point(b[2][0]))]
    areas = [a for a in areas if inside.intersects(Polygon(a[1]).buffer(0))]
    data = {
        "name": name, "lat": lat0, "lon": lon0, "source": "OpenStreetMap contributors, ODbL 1.0, via download.geofabrik.de",
        "boundary": boundary, "area_km2": round(shape.area / 1e6, 2),
        "roads": roads, "lines": rails, "buildings": buildings, "areas": areas,
    }
    with gzip.open(out, "wt") as f:
        json.dump(data, f, separators=(",", ":"))
    print(name, data["area_km2"], "km2", len(roads), "roads", len(buildings), "buildings", len(areas), "areas")


if __name__ == "__main__":
    main()

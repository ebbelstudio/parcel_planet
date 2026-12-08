"""Cut trade and industry out of a Geofabrik extract for a town already cut
by city_full.py: industrial, commercial and retail land, harbours, shops and
car parks, in the metres of the town file.

Usage: city_trade.py <extract.osm.pbf> <city.json.gz> <out.json.gz>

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

LAND = {"industrial", "commercial", "retail", "railway", "harbour", "port", "depot", "logistics"}
SHOPS = {"supermarket", "doityourself", "furniture", "wholesale", "car", "garden_centre", "mall", "department_store", "hardware", "trade", "beverages"}


def main():
    city = json.load(gzip.open(sys.argv[2]))
    lat0, lon0 = city["lat"], city["lon"]
    kx, ky = 111_320.0 * math.cos(math.radians(lat0)), 110_540.0
    shape = unary_union([Polygon(o, i) for o, i in city["boundary"]]).buffer(0)
    inside = prep(shape.buffer(30))
    minx, miny, maxx, maxy = shape.bounds

    def xy(n):
        return (round((n.lon - lon0) * kx, 1), round((n.lat - lat0) * ky, 1))

    def near(p):
        return minx - 50 <= p[0] <= maxx + 50 and miny - 50 <= p[1] <= maxy + 50

    land, shops, parks = [], [], []
    keys = osmium.filter.KeyFilter("landuse", "shop", "amenity", "industrial")
    for o in osmium.FileProcessor(sys.argv[1]).with_areas().with_filter(keys):
        tags = o.tags
        if o.is_node():
            shop = tags.get("shop")
            if shop in SHOPS and o.location.valid():
                p = xy(o)
                if near(p) and inside.contains(Point(p)):
                    shops.append([shop, [p], tags.get("brand", "")])
        elif o.is_area():
            use = tags.get("landuse")
            kind = use if use in LAND else None
            if tags.get("industrial") in ("port", "depot", "logistics", "warehouse") and use == "industrial":
                kind = tags.get("industrial")
            shop = tags.get("shop")
            parking = tags.get("amenity") == "parking" and tags.get("parking", "surface") == "surface"
            if not (kind or shop in SHOPS or parking):
                continue
            for outer in o.outer_rings():
                pts = [xy(n) for n in outer]
                if len(pts) < 4 or not near(pts[0]) or not inside.contains(Point(pts[0])):
                    continue
                if kind:
                    land.append([kind, pts, [[xy(n) for n in inner] for inner in o.inner_rings(outer)]])
                if shop in SHOPS:
                    shops.append([shop, pts, tags.get("brand", "")])
                if parking:
                    parks.append([tags.get("access", ""), pts])
    out = {
        "name": city["name"], "lat": lat0, "lon": lon0,
        "source": "OpenStreetMap contributors, ODbL 1.0, via download.geofabrik.de",
        "land": land, "shops": shops, "parking": parks,
    }
    with gzip.open(sys.argv[3], "wt") as f:
        json.dump(out, f, separators=(",", ":"))
    print(city["name"], len(land), "areas", len(shops), "shops", len(parks), "car parks")


if __name__ == "__main__":
    main()

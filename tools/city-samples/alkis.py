"""Load the land parcels (Flurstücke) of a town from the open cadastre
service of its state and store them in the metres of the town file written
by city_full.py. Only outlines and the land use are kept, no owner data
(the services carry none).

Usage: alkis.py <city.json.gz> <out.json.gz> <nrw|hessen|berlin> [Gemeinde]

Data and licences:
  nrw     Geobasis NRW, ALKIS vereinfacht, Datenlizenz Deutschland Zero 2.0
  hessen  Hessische Verwaltung für Bodenmanagement und Geoinformation, ALKIS
          vereinfacht, free use without conditions (§ 24 HVGG)
  berlin  Geoportal Berlin, ALKIS Berlin Flurstücke, Datenlizenz Deutschland
          Zero 2.0
"""
import gzip
import json
import math
import re
import subprocess
import sys
import time

import numpy as np

# Service address, parcel type, UTM central meridian, EPSG code, answer format, source note.
SERVICES = {
    "nrw": ("https://www.wfs.nrw.de/geobasis/wfs_nw_alkis_vereinfacht", "ave:Flurstueck", 9.0, 25832, "gml", "Geobasis NRW, ALKIS vereinfacht, dl-de/zero-2-0"),
    "hessen": ("https://www.gds.hessen.de/wfs2/aaa-suite/cgi-bin/alkis/vereinf/wfs", "ave:Flurstueck", 9.0, 25832, "gml", "HVBG Hessen, ALKIS vereinfacht, freie Nutzung nach § 24 HVGG"),
    "berlin": ("https://gdi.berlin.de/services/wfs/alkis_flurstuecke", "alkis_flurstuecke:flurstuecke", 15.0, 25833, "json", "Geoportal Berlin, ALKIS Berlin Flurstücke, dl-de/zero-2-0"),
}
USER_AGENT = "city-pattern-study/1.0"
TILE = 1500
PAGE = 4000

A, F = 6378137.0, 1 / 298.257222101
E2 = F * (2 - F)
K0 = 0.9996


def utm(lat, lon, meridian):
    """ETRS89 to UTM around the given central meridian (numbers or arrays)."""
    phi, lam, lon0 = np.radians(lat), np.radians(lon), math.radians(meridian)
    ep2 = E2 / (1 - E2)
    n = A / np.sqrt(1 - E2 * np.sin(phi) ** 2)
    t, c, a = np.tan(phi) ** 2, ep2 * np.cos(phi) ** 2, (lam - lon0) * np.cos(phi)
    m = A * (
        (1 - E2 / 4 - 3 * E2**2 / 64 - 5 * E2**3 / 256) * phi
        - (3 * E2 / 8 + 3 * E2**2 / 32 + 45 * E2**3 / 1024) * np.sin(2 * phi)
        + (15 * E2**2 / 256 + 45 * E2**3 / 1024) * np.sin(4 * phi)
        - (35 * E2**3 / 3072) * np.sin(6 * phi)
    )
    x = K0 * n * (a + (1 - t + c) * a**3 / 6 + (5 - 18 * t + t * t + 72 * c - 58 * ep2) * a**5 / 120) + 500000
    y = K0 * (m + n * np.tan(phi) * (a * a / 2 + (5 - t + 9 * c + 4 * c * c) * a**4 / 24 + (61 - 58 * t + t * t + 600 * c - 330 * ep2) * a**6 / 720))
    return x, y


def frame(lat0, lon0, meridian):
    """Both ways between UTM and the metres of a town file. The town file
    is a plain grid of degrees, so the way back goes through degrees: a
    straight fit is off by tens of metres at the edge of a large town."""
    kx, ky = 111_320.0 * math.cos(math.radians(lat0)), 110_540.0

    def to_utm(x, y):
        return utm(lat0 + np.asarray(y) / ky, lon0 + np.asarray(x) / kx, meridian)

    def local(e, n):
        e, n = np.asarray(e, dtype=float), np.asarray(n, dtype=float)
        e0, n0 = utm(lat0, lon0, meridian)
        lat, lon = lat0 + (n - n0) / 111_200.0, lon0 + (e - e0) / kx
        for _ in range(6):
            ee, nn = utm(lat, lon, meridian)
            lat = lat + (n - nn) / 111_200.0
            lon = lon + (e - ee) / (111_320.0 * np.cos(np.radians(lat)))
        return np.round((lon - lon0) * kx, 2), np.round((lat - lat0) * ky, 2)

    return to_utm, local


def main():
    url0, typename, meridian, epsg, fmt, source = SERVICES[sys.argv[3]]
    town = sys.argv[4] if len(sys.argv) > 4 else None
    city = json.load(gzip.open(sys.argv[1]))
    lat0, lon0 = city["lat"], city["lon"]
    to_utm, to_local = frame(lat0, lon0, meridian)

    def local(e, n):
        x, y = to_local(e, n)
        return (float(x), float(y))

    xs = [p[0] for outer, _ in city["boundary"] for p in outer]
    ys = [p[1] for outer, _ in city["boundary"] for p in outer]
    corners = [to_utm(x, y) for x in (min(xs), max(xs)) for y in (min(ys), max(ys))]
    emin, emax = min(c[0] for c in corners), max(c[0] for c in corners)
    nmin, nmax = min(c[1] for c in corners), max(c[1] for c in corners)
    member = re.compile(r"<Flurstueck gml:id=.*?</Flurstueck>", re.S)
    field = lambda name, text: (re.search(rf"<{name}>([^<]*)</{name}>", text) or [None, ""])[1]
    parcels = {}
    e = emin
    while e < emax:
        n = nmin
        while n < nmax:
            start = 0
            while True:
                url = (
                    f"{url0}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES={typename}"
                    f"&BBOX={e:.0f},{n:.0f},{e + TILE:.0f},{n + TILE:.0f},urn:ogc:def:crs:EPSG::{epsg}&COUNT={PAGE}&STARTINDEX={start}"
                    + ("&OUTPUTFORMAT=application/json" if fmt == "json" else "")
                )
                text = subprocess.run(["curl", "-sSfL", "-A", USER_AGENT, "--retry", "3", url], capture_output=True, check=True).stdout.decode("utf-8", "replace")
                if fmt == "json":
                    found = json.loads(text)["features"]
                    for m in found:
                        rings = [[local(x, y) for x, y in poly[0]] for poly in m["geometry"]["coordinates"]]
                        parcels[m["properties"]["uuid"]] = ["", rings]
                    if len(found) < PAGE:
                        break
                    start += PAGE
                    continue
                found = member.findall(text)
                for m in found:
                    if town and field("gemeinde", m) != town:
                        continue
                    rings = []
                    for poly in re.findall(r"<gml:exterior>.*?<gml:posList>([^<]*)</gml:posList>", m, re.S):
                        v = [float(t) for t in poly.split()]
                        rings.append([local(v[i], v[i + 1]) for i in range(0, len(v), 2)])
                    if rings:
                        parcels[field("oid", m)] = [field("tntxt", m), rings]
                if len(found) < PAGE:
                    break
                start += PAGE
            time.sleep(0.5)
            n += TILE
        print(f"column {e:.0f}: {len(parcels)} parcels", flush=True)
        e += TILE
    out = {
        "name": city["name"], "lat": lat0, "lon": lon0,
        "source": source, "parcels": list(parcels.values()),
    }
    with gzip.open(sys.argv[2], "wt") as f:
        json.dump(out, f, separators=(",", ":"))
    print(city["name"], len(parcels), "parcels")


if __name__ == "__main__":
    main()

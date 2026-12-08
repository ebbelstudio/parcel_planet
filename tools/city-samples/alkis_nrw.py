"""Load the land parcels (Flurstücke) of a town in North Rhine-Westphalia
from the open cadastre service and store them in the metres of the town
file written by city_full.py.

Usage: alkis_nrw.py <city.json.gz> <out.json.gz> <Gemeinde>

Data: Geobasis NRW, ALKIS vereinfacht, Datenlizenz Deutschland Zero 2.0
(https://www.govdata.de/dl-de/zero-2-0).
"""
import gzip
import json
import math
import re
import subprocess
import sys
import time

URL = "https://www.wfs.nrw.de/geobasis/wfs_nw_alkis_vereinfacht"
USER_AGENT = "city-pattern-study/1.0"
TILE = 1500
PAGE = 4000

A, F = 6378137.0, 1 / 298.257222101
E2 = F * (2 - F)
K0, LON0 = 0.9996, math.radians(9.0)


def utm32(lat, lon):
    """ETRS89 to UTM zone 32 (EPSG:25832)."""
    phi, lam = math.radians(lat), math.radians(lon)
    ep2 = E2 / (1 - E2)
    n = A / math.sqrt(1 - E2 * math.sin(phi) ** 2)
    t, c, a = math.tan(phi) ** 2, ep2 * math.cos(phi) ** 2, (lam - LON0) * math.cos(phi)
    m = A * (
        (1 - E2 / 4 - 3 * E2**2 / 64 - 5 * E2**3 / 256) * phi
        - (3 * E2 / 8 + 3 * E2**2 / 32 + 45 * E2**3 / 1024) * math.sin(2 * phi)
        + (15 * E2**2 / 256 + 45 * E2**3 / 1024) * math.sin(4 * phi)
        - (35 * E2**3 / 3072) * math.sin(6 * phi)
    )
    x = K0 * n * (a + (1 - t + c) * a**3 / 6 + (5 - 18 * t + t * t + 72 * c - 58 * ep2) * a**5 / 120) + 500000
    y = K0 * (m + n * math.tan(phi) * (a * a / 2 + (5 - t + 9 * c + 4 * c * c) * a**4 / 24 + (61 - 58 * t + t * t + 600 * c - 330 * ep2) * a**6 / 720))
    return x, y


def main():
    city = json.load(gzip.open(sys.argv[1]))
    lat0, lon0 = city["lat"], city["lon"]
    kx, ky = 111_320.0 * math.cos(math.radians(lat0)), 110_540.0
    xs = [p[0] for outer, _ in city["boundary"] for p in outer]
    ys = [p[1] for outer, _ in city["boundary"] for p in outer]
    # The frame of the town file against UTM: an origin, a turn and a scale,
    # taken from two points far apart.
    e0, n0 = utm32(lat0, lon0)
    e1, n1 = utm32(lat0, lon0 + 5000 / kx)
    e2, n2 = utm32(lat0 + 5000 / ky, lon0)
    ax, ay = (e1 - e0) / 5000, (n1 - n0) / 5000
    bx, by = (e2 - e0) / 5000, (n2 - n0) / 5000
    det = ax * by - ay * bx

    def local(e, n):
        de, dn = e - e0, n - n0
        return (round((de * by - dn * bx) / det, 2), round((dn * ax - de * ay) / det, 2))

    def utm(x, y):
        return e0 + ax * x + bx * y, n0 + ay * x + by * y

    corners = [utm(x, y) for x in (min(xs), max(xs)) for y in (min(ys), max(ys))]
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
                    f"{URL}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES=ave:Flurstueck"
                    f"&BBOX={e:.0f},{n:.0f},{e + TILE:.0f},{n + TILE:.0f},urn:ogc:def:crs:EPSG::25832&COUNT={PAGE}&STARTINDEX={start}"
                )
                text = subprocess.run(["curl", "-sSfL", "-A", USER_AGENT, "--retry", "3", url], capture_output=True, check=True).stdout.decode("utf-8", "replace")
                found = member.findall(text)
                for m in found:
                    if field("gemeinde", m) != sys.argv[3]:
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
        "source": "Geobasis NRW, ALKIS vereinfacht, dl-de/zero-2-0", "parcels": list(parcels.values()),
    }
    with gzip.open(sys.argv[2], "wt") as f:
        json.dump(out, f, separators=(",", ":"))
    print(city["name"], len(parcels), "parcels")


if __name__ == "__main__":
    main()

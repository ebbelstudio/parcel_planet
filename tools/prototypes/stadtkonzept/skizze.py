#!/usr/bin/env python3
"""Throwaway sketch for docs/konzepte/stadtgenerierung.md.

Shows the three core steps of the concept on a made-up site (river, hill):
direction field -> streets as streamlines -> blocks -> lots filled per block.
Floats and no terrain data on purpose: this is a picture, not the generator.

    python3 skizze.py [seed] > plan.svg
"""
import math
import random
import sys

SEED = int(sys.argv[1]) if len(sys.argv) > 1 else 7
rnd = random.Random(SEED)

R = 600.0  # town radius
M = (0.0, 0.0)  # market
STEP = 6.0
RIVER_W = 30.0
HW_STREET, HW_MAIN = 4.0, 6.5


# ---------------------------------------------------------------- site
def height(x, y):
    return 55.0 * math.exp(-((x - 380) ** 2 + (y - 330) ** 2) / (2 * 230.0**2)) + 0.01 * x


def river_y(x):
    return -230.0 + 70.0 * math.sin(x / 240.0) + 0.08 * x


RIVER = [(x, river_y(x)) for x in range(-900, 901, 10)]


def river_nearest(x, y):
    """Distance to the river centre line and its tangent angle there."""
    best = (1e18, 0.0)
    i0 = max(0, min(len(RIVER) - 2, int((x + 900) / 10)))
    for i in range(max(0, i0 - 30), min(len(RIVER) - 1, i0 + 30)):
        (ax, ay), (bx, by) = RIVER[i], RIVER[i + 1]
        dx, dy = bx - ax, by - ay
        t = max(0.0, min(1.0, ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)))
        px, py = ax + dx * t, ay + dy * t
        d = math.hypot(x - px, y - py)
        if d < best[0]:
            best = (d, math.atan2(dy, dx))
    return best


def dry(x, y, margin=10.0):
    return river_nearest(x, y)[0] > RIVER_W / 2 + margin


# ---------------------------------------------------------------- direction field
def field_angle(x, y):
    """Major direction (mod pi): sum of basis fields as (cos 2a, sin 2a)."""
    a = b = 0.0

    def add(theta, w):
        nonlocal a, b
        a += w * math.cos(2 * theta)
        b += w * math.sin(2 * theta)

    add(0.35, 0.25)  # weak base direction
    d, tang = river_nearest(x, y)
    add(tang, 2.5 * math.exp(-d / 220.0))  # along the bank
    dx, dy = x - M[0], y - M[1]
    r = math.hypot(dx, dy)
    add(math.atan2(dy, dx) + math.pi / 2, 6.0 * math.exp(-r / 90.0))  # rings round the market
    e = 4.0
    gx = (height(x + e, y) - height(x - e, y)) / (2 * e)
    gy = (height(x, y + e) - height(x, y - e)) / (2 * e)
    add(math.atan2(gy, gx) + math.pi / 2, min(3.0, math.hypot(gx, gy) * 25.0))  # along contours
    noise = math.sin(x * 0.011 + 1.3 + SEED) * math.sin(y * 0.013 + 0.7) + 0.5 * math.sin(
        x * 0.027 - y * 0.021 + SEED * 0.37
    )
    return 0.5 * math.atan2(b, a) + 0.2 * noise


def dsep(fam, p):
    t = max(0.0, min(1.0, (math.hypot(p[0] - M[0], p[1] - M[1]) - 150.0) / 350.0))
    return (48.0 + 24.0 * t) if fam == 0 else (85.0 + 45.0 * t)


# ---------------------------------------------------------------- streamlines
class Line:
    def __init__(self, fam, main):
        self.fam, self.main, self.pts = fam, main, []
        self.joins = []  # (other line, index) where an end was joined


LINES = []
CELL = 30.0
HASH = [dict(), dict()]  # per family: cell -> [(line id, index, point)]


def hkey(p):
    return (int(math.floor(p[0] / CELL)), int(math.floor(p[1] / CELL)))


def nearest_same(fam, p, radius, skip=None):
    cx, cy = hkey(p)
    k = int(radius / CELL) + 1
    best = None
    for gx in range(cx - k, cx + k + 1):
        for gy in range(cy - k, cy + k + 1):
            for lid, idx, q in HASH[fam].get((gx, gy), ()):
                if skip is not None and lid == skip[0] and abs(idx - skip[1]) < 25:
                    continue
                d = math.hypot(p[0] - q[0], p[1] - q[1])
                if d < radius and (best is None or d < best[0]):
                    best = (d, lid, idx, q)
    return best


def trace(seed, fam, main, max_len):
    lid = len(LINES)
    halves = []
    for sign in (1, -1):
        pts, joined = [], None
        p = seed
        prev = None
        length = 0.0
        while length < max_len:
            def direction(q):
                th = field_angle(q[0], q[1]) + (math.pi / 2 if fam == 1 else 0.0)
                v = (math.cos(th), math.sin(th))
                if prev is None:
                    return (v[0] * sign, v[1] * sign)
                return v if v[0] * prev[0] + v[1] * prev[1] >= 0 else (-v[0], -v[1])

            v1 = direction(p)
            mid = (p[0] + v1[0] * STEP / 2, p[1] + v1[1] * STEP / 2)
            v2 = direction(mid)
            q = (p[0] + v2[0] * STEP, p[1] + v2[1] * STEP)
            rr = math.hypot(q[0], q[1])
            if rr > R + (90 if main else 0):
                break
            if not main and not dry(q[0], q[1], 6.0):
                break
            if math.hypot(q[0] - M[0], q[1] - M[1]) < 26.0:
                break  # the market stays free
            hit = nearest_same(fam, q, 0.55 * dsep(fam, q) if not main else 16.0)
            if hit:
                pts.append(hit[3])
                joined = (hit[1], hit[2])
                break
            pts.append(q)
            prev = v2
            p = q
            length += STEP
            # A ring closes on its own start.
            if sign == 1 and length > 120 and math.hypot(q[0] - seed[0], q[1] - seed[1]) < STEP * 1.2:
                pts.append(seed)
                joined = "closed"
                break
        halves.append((pts, joined))
        if joined == "closed":
            halves.append(([], None))
            break
    line = Line(fam, main)
    back = list(reversed(halves[1][0]))
    line.pts = back + [seed] + halves[0][0]
    if len(line.pts) < 6:
        return None
    if halves[1][1] and halves[1][1] != "closed":
        line.joins.append((0, halves[1][1]))
    if halves[0][1] and halves[0][1] != "closed":
        line.joins.append((len(line.pts) - 1, halves[0][1]))
    LINES.append(line)
    for i, q in enumerate(line.pts):
        HASH[fam].setdefault(hkey(q), []).append((lid, i, q))
    return line


def add_fixed(pts, fam, main):
    lid = len(LINES)
    line = Line(fam, main)
    line.pts = pts
    LINES.append(line)
    for i, q in enumerate(pts):
        HASH[fam].setdefault(hkey(q), []).append((lid, i, q))
    return line


def build_streets():
    queue = []

    def enqueue(line):
        if line is None:
            return
        n = len(line.pts)
        for i in range(3, n - 3, 6):
            p, q = line.pts[i - 1], line.pts[i + 1]
            l = math.hypot(q[0] - p[0], q[1] - p[1]) or 1.0
            nx, ny = -(q[1] - p[1]) / l, (q[0] - p[0]) / l
            d = dsep(line.fam, line.pts[i])
            for s in (1, -1):
                queue.append(((line.pts[i][0] + nx * d * s, line.pts[i][1] + ny * d * s), line.fam))
            queue.append((line.pts[i], 1 - line.fam))

    # Quay streets on both banks: the bank is a street.
    for side in (1, -1):
        pts = []
        for i in range(1, len(RIVER) - 1):
            (ax, ay), (bx, by) = RIVER[i - 1], RIVER[i + 1]
            l = math.hypot(bx - ax, by - ay)
            nx, ny = -(by - ay) / l, (bx - ax) / l
            p = (RIVER[i][0] + nx * side * (RIVER_W / 2 + 12), RIVER[i][1] + ny * side * (RIVER_W / 2 + 12))
            if math.hypot(p[0], p[1]) < R:
                pts.append(p)
        enqueue(add_fixed(pts, 0, False))
    # Main roads: across the river into the market, and out in three directions.
    for seed, fam in (((10.0, -120.0), 1), ((0.0, 70.0), 1), ((-75.0, 5.0), 1), ((80.0, 10.0), 1)):
        enqueue(trace(seed, fam, True, 5000.0))
    enqueue(trace((0.0, 40.0), 0, False, 400.0))  # ring round the market
    i = 0
    while i < len(queue):
        seed, fam = queue[i]
        i += 1
        if math.hypot(seed[0], seed[1]) > R - 20 or not dry(seed[0], seed[1], 8.0):
            continue
        if math.hypot(seed[0] - M[0], seed[1] - M[1]) < 34.0:
            continue
        if nearest_same(fam, seed, 0.95 * dsep(fam, seed)):
            continue
        enqueue(trace(seed, fam, False, rnd.uniform(140.0, 420.0)))


# ---------------------------------------------------------------- graph and blocks
def seg_x(p, q, a, b):
    d = (q[0] - p[0]) * (b[1] - a[1]) - (q[1] - p[1]) * (b[0] - a[0])
    if abs(d) < 1e-9:
        return None
    t = ((a[0] - p[0]) * (b[1] - a[1]) - (a[1] - p[1]) * (b[0] - a[0])) / d
    u = ((a[0] - p[0]) * (q[1] - p[1]) - (a[1] - p[1]) * (q[0] - p[0])) / d
    if -1e-6 <= t <= 1 + 1e-6 and -1e-6 <= u <= 1 + 1e-6:
        return t, u
    return None


def build_graph():
    cuts = [dict() for _ in LINES]  # line -> {(seg, t rounded): point}

    def cut(lid, seg, t, p):
        n = len(LINES[lid].pts)
        if t > 1 - 1e-6 and seg < n - 2:
            seg, t = seg + 1, 0.0
        cuts[lid][(seg, round(t, 4))] = p

    for lid, line in enumerate(LINES):
        for idx, (olid, oidx) in line.joins:
            p = LINES[olid].pts[oidx]
            cut(lid, min(idx, len(line.pts) - 2), 1.0 if idx else 0.0, p)
            if oidx >= len(LINES[olid].pts) - 1:
                cut(olid, oidx - 1, 1.0, p)
            else:
                cut(olid, oidx, 0.0, p)
    cell = 14.0
    grid = {}
    for lid, line in enumerate(LINES):
        for i in range(len(line.pts) - 1):
            p, q = line.pts[i], line.pts[i + 1]
            for gx in range(int(math.floor(min(p[0], q[0]) / cell)), int(math.floor(max(p[0], q[0]) / cell)) + 1):
                for gy in range(int(math.floor(min(p[1], q[1]) / cell)), int(math.floor(max(p[1], q[1]) / cell)) + 1):
                    grid.setdefault((gx, gy), []).append((lid, i))
    seen = set()
    for items in grid.values():
        for a in range(len(items)):
            for b in range(a + 1, len(items)):
                (la, ia), (lb, ib) = items[a], items[b]
                if la == lb or (la, ia, lb, ib) in seen:
                    continue
                seen.add((la, ia, lb, ib))
                r = seg_x(LINES[la].pts[ia], LINES[la].pts[ia + 1], LINES[lb].pts[ib], LINES[lb].pts[ib + 1])
                if r:
                    p, q = LINES[la].pts[ia], LINES[la].pts[ia + 1]
                    x = (p[0] + (q[0] - p[0]) * r[0], p[1] + (q[1] - p[1]) * r[0])
                    cut(la, ia, r[0], x)
                    cut(lb, ib, r[1], x)
    nodes, node_pt, edges, tails = {}, [], [], []

    def node(p):
        k = (round(p[0], 1), round(p[1], 1))
        if k not in nodes:
            nodes[k] = len(node_pt)
            node_pt.append(p)
        return nodes[k]

    for lid, line in enumerate(LINES):
        ks = sorted(cuts[lid])
        for a, b in zip(ks, ks[1:]):
            shape = [cuts[lid][a]] + [line.pts[i] for i in range(a[0] + 1, b[0] + 1)] + [cuts[lid][b]]
            shape = [p for j, p in enumerate(shape) if j == 0 or math.hypot(p[0] - shape[j - 1][0], p[1] - shape[j - 1][1]) > 0.05]
            if len(shape) >= 2:
                u, v = node(shape[0]), node(shape[-1])
                if u != v:
                    edges.append([u, v, shape, line.main])
        if line.main and ks:
            tails.append((line.pts[: ks[0][0] + 1] + [cuts[lid][ks[0]]], True))
            tails.append(([cuts[lid][ks[-1]]] + line.pts[ks[-1][0] + 1 :], True))
    # Remove dead ends until none is left.
    while True:
        deg = {}
        for u, v, _, _ in edges:
            deg[u] = deg.get(u, 0) + 1
            deg[v] = deg.get(v, 0) + 1
        keep = [e for e in edges if deg[e[0]] > 1 and deg[e[1]] > 1]
        if len(keep) == len(edges):
            break
        edges = keep
    return node_pt, edges, tails


def faces_of(node_pt, edges):
    out = {}
    for ei, (u, v, shape, _) in enumerate(edges):
        out.setdefault(u, []).append((math.atan2(shape[1][1] - shape[0][1], shape[1][0] - shape[0][0]), ei, 0))
        out.setdefault(v, []).append((math.atan2(shape[-2][1] - shape[-1][1], shape[-2][0] - shape[-1][0]), ei, 1))
    for n in out:
        out[n].sort()
    used, faces = set(), []
    for ei in range(len(edges)):
        for d in (0, 1):
            if (ei, d) in used:
                continue
            poly, widths, cur = [], [], (ei, d)
            while cur not in used:
                used.add(cur)
                e, dd = cur
                shape = edges[e][2] if dd == 0 else edges[e][2][::-1]
                poly.extend(shape[:-1])
                widths.extend([HW_MAIN if edges[e][3] else HW_STREET] * (len(shape) - 1))
                v = edges[e][1] if dd == 0 else edges[e][0]
                lst = out[v]
                i = next(j for j, (_, e2, d2) in enumerate(lst) if e2 == e and d2 == 1 - dd)
                _, e2, d2 = lst[(i - 1) % len(lst)]
                cur = (e2, d2)
            faces.append((poly, widths))
    return faces


def area(poly):
    return 0.5 * sum(poly[i][0] * poly[(i + 1) % len(poly)][1] - poly[(i + 1) % len(poly)][0] * poly[i][1] for i in range(len(poly)))


def inside(poly, p):
    c = False
    n = len(poly)
    for i in range(n):
        a, b = poly[i], poly[(i + 1) % n]
        if (a[1] > p[1]) != (b[1] > p[1]) and p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]:
            c = not c
    return c


def dist_boundary(poly, p):
    best = 1e18
    for i in range(len(poly)):
        a, b = poly[i], poly[(i + 1) % len(poly)]
        dx, dy = b[0] - a[0], b[1] - a[1]
        l2 = dx * dx + dy * dy or 1e-9
        t = max(0.0, min(1.0, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2))
        best = min(best, math.hypot(p[0] - a[0] - dx * t, p[1] - a[1] - dy * t))
    return best


# ---------------------------------------------------------------- lots
def rect(p, q, n, depth, setback=0.0):
    """Quad with front p-q, pushed `setback` along n, `depth` deep."""
    a = (p[0] + n[0] * setback, p[1] + n[1] * setback)
    b = (q[0] + n[0] * setback, q[1] + n[1] * setback)
    return [a, b, (b[0] + n[0] * depth, b[1] + n[1] * depth), (a[0] + n[0] * depth, a[1] + n[1] * depth)]


def overlap(r1, r2, tol=0.25):
    for r in (r1, r2):
        for i in range(4):
            ax, ay = r[(i + 1) % 4][0] - r[i][0], r[(i + 1) % 4][1] - r[i][1]
            l = math.hypot(ax, ay) or 1.0
            nx, ny = -ay / l, ax / l
            p1 = [x * nx + y * ny for x, y in r1]
            p2 = [x * nx + y * ny for x, y in r2]
            if max(p1) - tol <= min(p2) or max(p2) - tol <= min(p1):
                return False
    return True


def frontage(poly, widths):
    """The face boundary moved inwards by half the road width, as a closed walk."""
    n = len(poly)
    out = []
    for i in range(n):
        a, b, c = poly[i - 1], poly[i], poly[(i + 1) % n]
        d1 = (b[0] - a[0], b[1] - a[1])
        d2 = (c[0] - b[0], c[1] - b[1])
        l1, l2 = math.hypot(*d1) or 1.0, math.hypot(*d2) or 1.0
        n1, n2 = (-d1[1] / l1, d1[0] / l1), (-d2[1] / l2, d2[0] / l2)
        mx, my = n1[0] + n2[0], n1[1] + n2[1]
        ml = math.hypot(mx, my)
        hw = max(widths[i - 1], widths[i]) + 2.0  # road plus pavement
        if ml < 0.3:
            out.append((b[0] + n2[0] * hw, b[1] + n2[1] * hw))
        else:
            k = min(2.2, 2.0 / ml) * hw / ml
            out.append((b[0] + mx * k, b[1] + my * k))
    return out


def zone_of(p, on_main):
    d = math.hypot(p[0] - M[0], p[1] - M[1]) - (70.0 if on_main else 0.0)
    quay = river_nearest(p[0], p[1])[0] < 62.0 and d < 330.0
    if d < 185.0 or quay:
        return 0  # closed rows, yard
    if d < 330.0:
        return 1  # rows with front and back garden
    return 2  # detached, garden


FACADES = [
    ["#b5553c", "#a8492f", "#c2674a", "#9c4a36", "#b9603f"],  # brick
    ["#e9dcc0", "#f1e6cf", "#e2cfa8", "#d9c7a3", "#efe1c4"],  # render
    ["#e8a04c", "#d9694a", "#7fb7a6", "#e6c35a", "#c9705a", "#86a9c9"],  # mediterranean
]


def fill_face(poly, widths, outer, svg, stats):
    fr = frontage(poly, widths)
    n = len(fr)
    cum = [0.0]
    for i in range(n):
        cum.append(cum[-1] + math.hypot(fr[(i + 1) % n][0] - fr[i][0], fr[(i + 1) % n][1] - fr[i][1]))
    total = cum[-1]

    def at(s):
        s %= total
        lo, hi = 0, n
        while hi - lo > 1:
            mid = (lo + hi) // 2
            if cum[mid] <= s:
                lo = mid
            else:
                hi = mid
        a, b = fr[lo], fr[(lo + 1) % n]
        l = cum[lo + 1] - cum[lo] or 1.0
        t = (s - cum[lo]) / l
        return (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t), lo

    def ok(q):
        if not dry(q[0], q[1], 9.0) or math.hypot(q[0], q[1]) > R + 55:
            return False
        if outer:
            return not inside(poly, q)
        return inside(poly, q)

    placed = []
    s = 0.0
    style = rnd.randrange(3)
    run = 0
    while s < total - 5.0:
        p, seg = at(s)
        on_main = widths[seg] > HW_STREET
        z = zone_of(p, on_main)
        if z == 0:
            w, depth, setback, lot_depth = rnd.choice((6.0, 8.0, 8.0, 10.0)), 12.0, 0.0, 18.0
        elif z == 1:
            w, depth, setback, lot_depth = rnd.choice((6.0, 7.0, 8.0)), 10.0, 3.0, 26.0
        else:
            w, depth, setback, lot_depth = rnd.choice((14.0, 16.0, 18.0, 20.0)), 9.0, 5.0, 30.0
        q, _ = at(s + w)
        chord = math.hypot(q[0] - p[0], q[1] - p[1])
        if chord < w * 0.75:  # a corner inside the front: move past it
            s += 2.0
            run = 0
            continue
        ux, uy = (q[0] - p[0]) / chord, (q[1] - p[1]) / chord
        nrm = (-uy, ux)
        if z == 2:
            hw_house = min(10.0, w - 6.0)
            m0 = (p[0] + ux * (w - hw_house) / 2, p[1] + uy * (w - hw_house) / 2)
            house = rect(m0, (m0[0] + ux * hw_house, m0[1] + uy * hw_house), nrm, depth, setback)
        else:
            house = rect(p, q, nrm, depth, setback)
        lot = rect(p, q, nrm, lot_depth)
        probe = house + [((house[0][0] + house[2][0]) / 2, (house[0][1] + house[2][1]) / 2)]
        fits = all(ok(c) for c in probe) and all(dist_boundary(poly, c) > HW_STREET + 1.0 for c in house[2:])
        fits = fits and not any(overlap(house, h) for h, _ in placed[-40:])
        if not fits:
            s += 1.0
            run = 0
            continue
        # Garden or yard: as deep as the block allows, at most to its middle.
        lot_ok = all(ok(c) for c in lot[2:]) and all(dist_boundary(poly, c) > lot_depth * 0.9 for c in lot[2:])
        while not lot_ok and lot_depth > depth + setback + 2.0:
            lot_depth -= 2.0
            lot = rect(p, q, nrm, lot_depth)
            lot_ok = all(ok(c) for c in lot[2:]) and all(dist_boundary(poly, c) > lot_depth * 0.9 for c in lot[2:])
        placed.append((house, z))
        col = FACADES[style][rnd.randrange(len(FACADES[style]))]
        svg["lots"].append((lot, "#cfe0b4" if z else "#d8ccb4"))
        svg["houses"].append((house, col, z))
        if z and rnd.random() < 0.7:
            b = lot[2:]
            t = rnd.uniform(0.25, 0.75)
            svg["trees"].append(((b[0][0] * t + b[1][0] * (1 - t) - nrm[0] * 4, b[0][1] * t + b[1][1] * (1 - t) - nrm[1] * 4), 2.6))
        stats[z] += 1
        run += 1
        s += w
        if z == 1 and run >= rnd.randint(4, 8):
            s += 4.0  # a passage between two terraces
            run = 0
        if z == 2 and rnd.random() < 0.35:
            run = 0


# ---------------------------------------------------------------- drawing
def path(pts, close=False):
    return "M" + " L".join(f"{x:.1f},{-y:.1f}" for x, y in pts) + (" Z" if close else "")


def main():
    build_streets()
    node_pt, edges, tails = build_graph()
    faces = faces_of(node_pt, edges)
    svg = {"lots": [], "houses": [], "trees": []}
    stats = [0, 0, 0]
    out = []
    S = R + 110
    out.append(f"<svg xmlns='http://www.w3.org/2000/svg' viewBox='{-S} {-S} {2*S} {2*S}' width='1600' height='1600'>")
    out.append(f"<rect x='{-S}' y='{-S}' width='{2*S}' height='{2*S}' fill='#dfe7c6'/>")
    # Hill shading as contour lines.
    for level in range(10, 60, 8):
        pts = []
        for k in range(0, 361, 4):
            a = math.radians(k)
            lo, hi = 0.0, 700.0
            for _ in range(20):
                mid = (lo + hi) / 2
                if height(380 + math.cos(a) * mid, 330 + math.sin(a) * mid) - 0.01 * (380 + math.cos(a) * mid) > level:
                    lo = mid
                else:
                    hi = mid
            pts.append((380 + math.cos(a) * lo, 330 + math.sin(a) * lo))
        out.append(f"<path d='{path(pts, True)}' fill='none' stroke='#c3cfa6' stroke-width='1.2'/>")
    out.append(f"<path d='{path(RIVER)}' fill='none' stroke='#8fc0dc' stroke-width='{RIVER_W}' stroke-linecap='round'/>")
    kinds = {"platz": 0, "park": 0, "block": 0}
    deg = {}
    for u, v, _, _ in edges:
        deg[u] = deg.get(u, 0) + 1
        deg[v] = deg.get(v, 0) + 1
    parks = 0
    face_svg = []
    for poly, widths in faces:
        a = area(poly)
        outer = a < 0
        if not outer:
            c = (sum(p[0] for p in poly) / len(poly), sum(p[1] for p in poly) / len(poly))
            wet = not dry(c[0], c[1], 0.0) or sum(1 for p in poly if not dry(p[0], p[1], -4.0)) > len(poly) // 3
            if wet:
                continue
            fr = frontage(poly, widths)
            dc = math.hypot(c[0] - M[0], c[1] - M[1])
            if inside(poly, M):
                face_svg.append(f"<path d='{path(fr, True)}' fill='#e9dfc8' stroke='#cdbf9f' stroke-width='1'/>")
                face_svg.append(f"<circle cx='{M[0]}' cy='{-M[1]}' r='5' fill='#8fc0dc' stroke='#b9ad90' stroke-width='2'/>")
                kinds["platz"] += 1
                continue
            if a < 900:
                face_svg.append(f"<path d='{path(fr, True)}' fill='#e9dfc8'/>")
                svg["trees"].append((c, 3.5))
                kinds["platz"] += 1
                continue
            if 4500 < a < 12000 and 200 < dc < 420 and parks < 3 and rnd.random() < 0.25:
                parks += 1
                face_svg.append(f"<path d='{path(fr, True)}' fill='#a9cf8a' stroke='#8fb873' stroke-width='1'/>")
                for _ in range(int(a / 260)):
                    for _ in range(20):
                        q = (c[0] + rnd.uniform(-70, 70), c[1] + rnd.uniform(-70, 70))
                        if inside(fr, q) and dist_boundary(fr, q) > 4:
                            svg["trees"].append((q, rnd.uniform(3.0, 4.5)))
                            break
                kinds["park"] += 1
                continue
            kinds["block"] += 1
        fill_face(poly, widths, outer, svg, stats)
    for u, v, shape, is_main in edges:
        out.append(f"<path d='{path(shape)}' fill='none' stroke='#f7f3ea' stroke-width='{2*(HW_MAIN if is_main else HW_STREET)+4}' stroke-linecap='round' stroke-linejoin='round'/>")
    for shape, _ in tails:
        if len(shape) > 1:
            out.append(f"<path d='{path(shape)}' fill='none' stroke='#f7f3ea' stroke-width='{2*HW_MAIN+4}' stroke-linecap='round' stroke-linejoin='round'/>")
    for u, v, shape, is_main in edges:
        out.append(f"<path d='{path(shape)}' fill='none' stroke='#b9b2a3' stroke-width='{2*(HW_MAIN if is_main else HW_STREET)}' stroke-linecap='round' stroke-linejoin='round'/>")
    for shape, _ in tails:
        if len(shape) > 1:
            out.append(f"<path d='{path(shape)}' fill='none' stroke='#b9b2a3' stroke-width='{2*HW_MAIN}' stroke-linecap='round' stroke-linejoin='round'/>")
    out.extend(face_svg)
    for lot, col in svg["lots"]:
        out.append(f"<path d='{path(lot, True)}' fill='{col}' stroke='#b7c79c' stroke-width='0.4'/>")
    for house, col, z in svg["houses"]:
        out.append(f"<path d='{path(house, True)}' fill='{col}' stroke='#6d5a4a' stroke-width='0.5'/>")
    for (x, y), r in svg["trees"]:
        out.append(f"<circle cx='{x:.1f}' cy='{-y:.1f}' r='{r:.1f}' fill='#6fa35a' opacity='0.9'/>")
    out.append("</svg>")
    print("\n".join(out))
    d3 = sum(1 for v in deg.values() if v == 3)
    d4 = sum(1 for v in deg.values() if v >= 4)
    print(
        f"seed {SEED}: lines {len(LINES)} nodes {len(deg)} (T {d3}, crossings {d4}) edges {len(edges)} "
        f"blocks {kinds['block']} squares {kinds['platz']} parks {kinds['park']} "
        f"houses rows {stats[0]} terraces {stats[1]} detached {stats[2]}",
        file=sys.stderr,
    )


main()

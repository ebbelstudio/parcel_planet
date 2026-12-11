"""Scene-local probe of cobbles as real geometry (variant b), only for the
comparison renders: not the game's paving (that is engine/meshkit, owned by
the cityscape thread).

Stones are flat blocks with chamfered top edges in staggered rows, each with
a slightly varied height and one of a few palette colours; the joints are the
ground below, in a dark palette colour. Rows run straight along a direction
or in rings around a centre (`arc`)."""
import math
import random


def stones(spec):
    """Vertices, faces and face colour indices of the stones of `spec`:
    rect [x0, z0, x1, z1] (scene metres), length, pitch (row spacing), joint,
    chamfer, height, height_jitter, y, angle (row direction, degrees from +x)
    or arc [cx, cz], weights (share per colour), seed."""
    x0, z0, x1, z1 = spec["rect"]
    L, P, J = spec["length"], spec["pitch"], spec["joint"]
    ch, h0, hj, y = spec.get("chamfer", 0.02), spec.get("height", 0.05), spec.get("height_jitter", 0.012), spec.get("y", 0.0)
    w = spec["weights"]
    rnd = random.Random(spec.get("seed", 1))
    verts, faces, cols = [], [], []

    def pick():
        r, acc = rnd.random() * sum(w), 0.0
        for i, s in enumerate(w):
            acc += s
            if r <= acc:
                return i
        return len(w) - 1

    def add(corners_top, corners_bot, ci):
        # corners in scene (x, z); Blender (x, -z, y)
        h = y + h0 + rnd.uniform(-hj, hj)
        b = len(verts)
        verts.extend((x, -z, h) for x, z in corners_top)
        verts.extend((x, -z, y) for x, z in corners_bot)
        faces.append((b, b + 1, b + 2, b + 3))
        cols.append(ci)
        for i in range(4):
            j = (i + 1) % 4
            faces.append((b + 4 + i, b + 4 + j, b + j, b + i))
            cols.append(ci)

    def inside(x, z):
        return x0 <= x <= x1 and z0 <= z <= z1

    if spec.get("arc"):
        cx, cz = spec["arc"]
        r_max = max(math.hypot(px - cx, pz - cz) for px in (x0, x1) for pz in (z0, z1))
        r = P / 2.0
        row = 0
        while r < r_max:
            n = max(3, int(2 * math.pi * r / L))
            da = 2 * math.pi / n
            off = 0.5 * da * (row % 2)
            for k in range(n):
                a0, a1 = off + k * da, off + (k + 1) * da
                ri, ro = r - P / 2 + J / 2, r + P / 2 - J / 2
                g0, g1 = a0 + J / 2 / r, a1 - J / 2 / r
                mid = (cx + r * math.cos((a0 + a1) / 2), cz + r * math.sin((a0 + a1) / 2))
                if not inside(*mid):
                    continue
                bot = [(cx + rr * math.cos(g), cz + rr * math.sin(g)) for rr, g in ((ri, g0), (ri, g1), (ro, g1), (ro, g0))]
                ci, ri2, ro2 = ch / r, ri + ch, ro - ch
                top = [(cx + rr * math.cos(g), cz + rr * math.sin(g)) for rr, g in ((ri2, g0 + ci), (ri2, g1 - ci), (ro2, g1 - ci), (ro2, g0 + ci))]
                add(top, bot, pick())
            r += P
            row += 1
        return verts, faces, cols

    a = math.radians(spec.get("angle", 0.0))
    ux, uz = math.cos(a), math.sin(a)
    vx, vz = -uz, ux
    span = math.hypot(x1 - x0, z1 - z0)
    ox, oz = (x0 + x1) / 2, (z0 + z1) / 2
    rows = int(span / P) + 2
    per = int(span / L) + 2
    for i in range(-rows, rows):
        shift = 0.5 * L * (i % 2) + rnd.uniform(-0.05, 0.05) * L
        for k in range(-per, per):
            s0, s1 = k * L + shift + J / 2, (k + 1) * L + shift - J / 2
            t0, t1 = i * P + J / 2, (i + 1) * P - J / 2
            p = lambda s, t: (ox + s * ux + t * vx, oz + s * uz + t * vz)
            if not inside(*p((s0 + s1) / 2, (t0 + t1) / 2)):
                continue
            bot = [p(s0, t0), p(s1, t0), p(s1, t1), p(s0, t1)]
            top = [p(s0 + ch, t0 + ch), p(s1 - ch, t0 + ch), p(s1 - ch, t1 - ch), p(s0 + ch, t1 - ch)]
            add(top, bot, pick())
    return verts, faces, cols

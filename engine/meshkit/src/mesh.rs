//! Flat-shaded low-poly mesh data without an engine.
//!
//! Every triangle owns its three vertices, so normals are flat and every face
//! has exactly one palette colour, as the art style demands. Colours are
//! palette indices; [`Mesh::linear_colors`] turns them into linear RGBA for
//! the engine. Sockets are named attachment points (`socket_*`), like the
//! empty nodes of the Meshy models.

use crate::kit::Palette;

pub type V3 = [f32; 3];

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn scale(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub fn len(a: V3) -> f32 {
    dot(a, a).sqrt()
}
pub fn norm(a: V3) -> V3 {
    let l = len(a);
    if l > 1e-12 { scale(a, 1.0 / l) } else { [0.0, 1.0, 0.0] }
}
pub fn lerp(a: V3, b: V3, t: f32) -> V3 {
    add(a, scale(sub(b, a), t))
}
/// Rotates about +Y (yaw, radians; positive turns +Z towards +X).
pub fn rot_y(p: V3, yaw: f32) -> V3 {
    let (s, c) = yaw.sin_cos();
    [p[0] * c + p[2] * s, p[1], -p[0] * s + p[2] * c]
}

/// A named attachment point.
#[derive(Clone, Debug, PartialEq)]
pub struct Socket {
    pub name: String,
    pub pos: V3,
    /// Outward direction of the face the socket sits on.
    pub normal: V3,
}

/// Placement of a part: scale, then yaw about +Y, then translate.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub at: V3,
    pub yaw: f32,
    pub scale: V3,
}

impl Default for Place {
    fn default() -> Self {
        Self { at: [0.0; 3], yaw: 0.0, scale: [1.0; 3] }
    }
}

impl Place {
    pub fn at(at: V3) -> Self {
        Self { at, ..Self::default() }
    }
    pub fn yaw(mut self, yaw: f32) -> Self {
        self.yaw = yaw;
        self
    }
    pub fn scaled(mut self, s: V3) -> Self {
        self.scale = s;
        self
    }
    pub fn apply(&self, p: V3) -> V3 {
        let s = [p[0] * self.scale[0], p[1] * self.scale[1], p[2] * self.scale[2]];
        add(rot_y(s, self.yaw), self.at)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub positions: Vec<V3>,
    pub normals: Vec<V3>,
    /// Palette index per vertex (the same for all three vertices of a face).
    pub colors: Vec<u8>,
    /// Pattern per vertex (`pattern::Pattern::id`, the same for all three
    /// vertices of a face), 0 = a plain face.
    pub patterns: Vec<u8>,
    /// Where each vertex lies on its pattern, in metres; [0, 0] on plain faces.
    pub uvs: Vec<[f32; 2]>,
    /// Brightness per vertex, 1.0 = the colour as it is; lower values darken
    /// a corner softly (under a cornice, in a reveal, at the foot of a
    /// wall). Empty while no vertex is shaded; read it with `shade`.
    pub shades: Vec<f32>,
    pub sockets: Vec<Socket>,
}

/// Axis-aligned bounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: V3,
    pub max: V3,
}

impl Bounds {
    pub fn size(&self) -> V3 {
        sub(self.max, self.min)
    }
}

impl Mesh {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn triangle_count(&self) -> usize {
        self.positions.len() / 3
    }

    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    /// One triangle, counter-clockwise seen from outside. Degenerate
    /// triangles are dropped.
    pub fn tri(&mut self, a: V3, b: V3, c: V3, color: u8) {
        let n = cross(sub(b, a), sub(c, a));
        if len(n) < 1e-9 {
            return;
        }
        let n = norm(n);
        self.positions.extend([a, b, c]);
        self.normals.extend([n, n, n]);
        self.colors.extend([color; 3]);
        self.patterns.extend([0; 3]);
        self.uvs.extend([[0.0; 2]; 3]);
        if !self.shades.is_empty() {
            self.shades.extend([1.0; 3]);
        }
    }

    /// One triangle that carries `pattern`, with each corner's place on it
    /// in metres.
    pub fn tri_patterned(&mut self, p: [V3; 3], color: u8, pattern: crate::pattern::Pattern, uv: [[f32; 2]; 3]) {
        let start = self.positions.len();
        self.tri(p[0], p[1], p[2], color);
        if self.positions.len() > start {
            self.patterns[start..].fill(pattern.id());
            self.uvs[start..].copy_from_slice(&uv);
        }
    }

    /// Gives every face added since `start` (a vertex count taken before
    /// they were built) the pattern `pattern`; `uv` places a vertex on it
    /// in metres from its position and normal.
    pub fn set_pattern(&mut self, start: usize, pattern: crate::pattern::Pattern, uv: impl Fn(V3, V3) -> [f32; 2]) {
        for i in start..self.positions.len() {
            self.patterns[i] = pattern.id();
            self.uvs[i] = uv(self.positions[i], self.normals[i]);
        }
    }

    /// Brightness of vertex `i` (1.0 unless shaded).
    pub fn shade(&self, i: usize) -> f32 {
        self.shades.get(i).copied().unwrap_or(1.0)
    }

    /// Shades every vertex added since `start` (a vertex count taken before
    /// they were built): `shade` gives a vertex's brightness from its
    /// position and normal, 1.0 = unchanged. The brightness runs smoothly
    /// across each face between its corners.
    pub fn set_shade(&mut self, start: usize, shade: impl Fn(V3, V3) -> f32) {
        self.shades.resize(self.positions.len(), 1.0);
        for i in start..self.positions.len() {
            self.shades[i] = shade(self.positions[i], self.normals[i]);
        }
    }

    /// True when any vertex is shaded.
    pub fn has_shades(&self) -> bool {
        self.shades.iter().any(|&s| s != 1.0)
    }

    /// Appends the shades of `other`, whose vertices were just appended.
    fn extend_shades(&mut self, other: &Mesh) {
        if self.shades.is_empty() && other.shades.is_empty() {
            return;
        }
        self.shades.resize(self.positions.len() - other.positions.len(), 1.0);
        self.shades.extend((0..other.positions.len()).map(|i| other.shade(i)));
    }

    /// True when any face carries a pattern.
    pub fn has_patterns(&self) -> bool {
        self.patterns.iter().any(|&p| p != 0)
    }

    /// A quad a-b-c-d, counter-clockwise seen from outside.
    pub fn quad(&mut self, a: V3, b: V3, c: V3, d: V3, color: u8) {
        self.tri(a, b, c, color);
        self.tri(a, c, d, color);
    }

    /// Box from `min` to `max`. `bottom: false` leaves out the face that
    /// stands on the ground (saves two triangles nobody sees).
    pub fn cuboid(&mut self, min: V3, max: V3, color: u8, bottom: bool) {
        self.cuboid_placed(min, max, color, bottom, &Place::default());
    }

    pub fn cuboid_placed(&mut self, min: V3, max: V3, color: u8, bottom: bool, at: &Place) {
        let c = |x: usize, y: usize, z: usize| {
            at.apply([
                if x == 0 { min[0] } else { max[0] },
                if y == 0 { min[1] } else { max[1] },
                if z == 0 { min[2] } else { max[2] },
            ])
        };
        // +Y, +Z, -Z, +X, -X, -Y
        self.quad(c(0, 1, 0), c(0, 1, 1), c(1, 1, 1), c(1, 1, 0), color);
        self.quad(c(0, 0, 1), c(1, 0, 1), c(1, 1, 1), c(0, 1, 1), color);
        self.quad(c(1, 0, 0), c(0, 0, 0), c(0, 1, 0), c(1, 1, 0), color);
        self.quad(c(1, 0, 1), c(1, 0, 0), c(1, 1, 0), c(1, 1, 1), color);
        self.quad(c(0, 0, 0), c(0, 0, 1), c(0, 1, 1), c(0, 1, 0), color);
        if bottom {
            self.quad(c(0, 0, 0), c(1, 0, 0), c(1, 0, 1), c(0, 0, 1), color);
        }
    }

    /// Box with chamfered edges of size `b`, to match the bevelled edges of
    /// the Meshy models (44 triangles instead of 12). `bottom: false` leaves
    /// out the flat face on the ground, the chamfers there stay.
    pub fn bevel_box(&mut self, min: V3, max: V3, b: f32, color: u8, bottom: bool) {
        let size = sub(max, min);
        let b = b.min(size[0] * 0.45).min(size[1] * 0.45).min(size[2] * 0.45);
        if b <= 1e-4 {
            self.cuboid(min, max, color, bottom);
            return;
        }
        let center = scale(add(min, max), 0.5);
        // corner with signs `s`, pulled in by `b` on every axis except `keep`
        let p = |s: [usize; 3], keep: usize| -> V3 {
            let mut v = [0.0; 3];
            for k in 0..3 {
                let edge = if s[k] == 1 { max[k] } else { min[k] };
                v[k] = if k == keep {
                    edge
                } else if s[k] == 1 {
                    edge - b
                } else {
                    edge + b
                };
            }
            v
        };
        for a in 0..3 {
            let (u, v) = ((a + 1) % 3, (a + 2) % 3);
            for sa in 0..2 {
                if a == 1 && sa == 0 && !bottom {
                    continue;
                }
                let corner = |su: usize, sv: usize| {
                    let mut s = [0; 3];
                    s[a] = sa;
                    s[u] = su;
                    s[v] = sv;
                    p(s, a)
                };
                self.convex_quad([corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1)], center, color);
            }
        }
        for e in 0..3 {
            let (u, v) = ((e + 1) % 3, (e + 2) % 3);
            for su in 0..2 {
                for sv in 0..2 {
                    let mut s0 = [0; 3];
                    s0[u] = su;
                    s0[v] = sv;
                    let mut s1 = s0;
                    s1[e] = 1;
                    self.convex_quad([p(s0, u), p(s1, u), p(s1, v), p(s0, v)], center, color);
                }
            }
        }
        for i in 0..8 {
            let s = [i & 1, (i >> 1) & 1, (i >> 2) & 1];
            self.convex_tri(p(s, 0), p(s, 1), p(s, 2), center, color);
        }
    }

    /// Triangle of a convex body, turned so it faces away from `center`.
    pub fn convex_tri(&mut self, a: V3, b: V3, c: V3, center: V3, color: u8) {
        let n = cross(sub(b, a), sub(c, a));
        let mid = scale(add(add(a, b), c), 1.0 / 3.0);
        if dot(n, sub(mid, center)) >= 0.0 {
            self.tri(a, b, c, color);
        } else {
            self.tri(a, c, b, color);
        }
    }

    /// Quad of a convex body (corners in order), turned to face away from `center`.
    pub fn convex_quad(&mut self, q: [V3; 4], center: V3, color: u8) {
        self.convex_tri(q[0], q[1], q[2], center, color);
        self.convex_tri(q[0], q[2], q[3], center, color);
    }

    /// Square beam of thickness `t` from `a` to `b` (poles, rails, wires, braces).
    pub fn beam(&mut self, a: V3, b: V3, t: f32, color: u8) {
        self.beam_wh(a, b, t, t, color);
    }

    /// Beam with width `w` (sideways) and height `h` (up) from `a` to `b`.
    pub fn beam_wh(&mut self, a: V3, b: V3, w: f32, h: f32, color: u8) {
        let d = norm(sub(b, a));
        let up_hint = if d[1].abs() > 0.95 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let side = norm(cross(d, up_hint));
        let up = norm(cross(side, d));
        let (sw, sh) = (scale(side, w / 2.0), scale(up, h / 2.0));
        let corner = |p: V3, i: usize| match i {
            0 => sub(sub(p, sw), sh),
            1 => sub(add(p, sw), sh),
            2 => add(add(p, sw), sh),
            _ => add(sub(p, sw), sh),
        };
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.quad(corner(a, i), corner(b, i), corner(b, j), corner(a, j), color);
        }
        self.quad(corner(b, 3), corner(b, 2), corner(b, 1), corner(b, 0), color);
        self.quad(corner(a, 0), corner(a, 1), corner(a, 2), corner(a, 3), color);
    }

    /// Upright prism with `sides` faces (low-poly cylinder or cone frustum).
    pub fn cylinder(&mut self, base: V3, r0: f32, r1: f32, h: f32, sides: usize, color: u8, cap: bool) {
        let sides = sides.max(3);
        let ring = |r: f32, y: f32, i: usize| {
            let a = std::f32::consts::TAU * i as f32 / sides as f32;
            [base[0] + r * a.cos(), base[1] + y, base[2] + r * a.sin()]
        };
        let top = [base[0], base[1] + h, base[2]];
        for i in 0..sides {
            let j = (i + 1) % sides;
            let (a, b, c, d) = (ring(r0, 0.0, i), ring(r0, 0.0, j), ring(r1, h, j), ring(r1, h, i));
            if r1 > 1e-5 {
                self.quad(a, d, c, b, color);
                if cap {
                    self.tri(top, c, d, color);
                }
            } else {
                self.tri(a, top, b, color);
            }
        }
    }

    /// Faceted ball of 80 even triangles (an icosahedron split once), its
    /// vertices pushed by `amount` (0..1): few large faces that read as a
    /// round crown.
    pub fn ico_blob(&mut self, center: V3, radii: V3, jitter: &mut crate::rng::Rng, amount: f32, color: u8) {
        let t = (1.0 + 5.0f32.sqrt()) / 2.0;
        let mut verts: Vec<V3> = [
            [-1.0, t, 0.0], [1.0, t, 0.0], [-1.0, -t, 0.0], [1.0, -t, 0.0],
            [0.0, -1.0, t], [0.0, 1.0, t], [0.0, -1.0, -t], [0.0, 1.0, -t],
            [t, 0.0, -1.0], [t, 0.0, 1.0], [-t, 0.0, -1.0], [-t, 0.0, 1.0],
        ]
        .iter()
        .map(|v| norm(*v))
        .collect();
        const FACES: [(usize, usize, usize); 20] = [
            (0, 11, 5), (0, 5, 1), (0, 1, 7), (0, 7, 10), (0, 10, 11),
            (1, 5, 9), (5, 11, 4), (11, 10, 2), (10, 7, 6), (7, 1, 8),
            (3, 9, 4), (3, 4, 2), (3, 2, 6), (3, 6, 8), (3, 8, 9),
            (4, 9, 5), (2, 4, 11), (6, 2, 10), (8, 6, 7), (9, 8, 1),
        ];
        let mut mids = std::collections::HashMap::new();
        let mut tris = Vec::with_capacity(80);
        for &(a, b, c) in &FACES {
            let mut mid = |a: usize, b: usize| -> usize {
                *mids.entry((a.min(b), a.max(b))).or_insert_with(|| {
                    verts.push(norm(lerp(verts[a], verts[b], 0.5)));
                    verts.len() - 1
                })
            };
            let (ab, bc, ca) = (mid(a, b), mid(b, c), mid(c, a));
            tris.extend([(a, ab, ca), (ab, b, bc), (ca, bc, c), (ab, bc, ca)]);
        }
        let pts: Vec<V3> = verts
            .iter()
            .map(|v| {
                let k = 1.0 + amount * jitter.range(-1.0, 1.0);
                add(center, [v[0] * radii[0] * k, v[1] * radii[1] * k, v[2] * radii[2] * k])
            })
            .collect();
        for (a, b, c) in tris {
            // (the faces above wind counter-clockwise seen from outside)
            self.tri(pts[a], pts[b], pts[c], color);
        }
    }

    /// Low-poly blob: an octahedron-based sphere with one subdivision, its
    /// vertices pushed by `jitter` (0..1) for a faceted, hand-made look.
    pub fn blob(&mut self, center: V3, radii: V3, jitter: &mut crate::rng::Rng, amount: f32, color: u8) {
        let base: [V3; 6] = [
            [1.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, -1.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 0.0, -1.0],
        ];
        let faces = [
            (2, 4, 0),
            (2, 0, 5),
            (2, 5, 1),
            (2, 1, 4),
            (3, 0, 4),
            (3, 5, 0),
            (3, 1, 5),
            (3, 4, 1),
        ];
        // shared midpoints keep the blob closed after jitter
        let mut verts: Vec<V3> = base.to_vec();
        let mut mids = std::collections::HashMap::new();
        let mut mid = |a: usize, b: usize, verts: &mut Vec<V3>| -> usize {
            let key = (a.min(b), a.max(b));
            *mids.entry(key).or_insert_with(|| {
                verts.push(norm(lerp(verts[a], verts[b], 0.5)));
                verts.len() - 1
            })
        };
        let mut tris = Vec::new();
        for &(a, b, c) in &faces {
            let ab = mid(a, b, &mut verts);
            let bc = mid(b, c, &mut verts);
            let ca = mid(c, a, &mut verts);
            tris.extend([(a, ab, ca), (ab, b, bc), (ca, bc, c), (ab, bc, ca)]);
        }
        let pts: Vec<V3> = verts
            .iter()
            .map(|v| {
                let k = 1.0 + amount * jitter.range(-1.0, 1.0);
                add(center, [v[0] * radii[0] * k, v[1] * radii[1] * k, v[2] * radii[2] * k])
            })
            .collect();
        for (a, b, c) in tris {
            self.tri(pts[a], pts[b], pts[c], color);
        }
    }

    pub fn socket(&mut self, name: &str, pos: V3, normal: V3) {
        self.sockets.push(Socket { name: name.to_string(), pos, normal });
    }

    pub fn extend(&mut self, other: &Mesh) {
        self.positions.extend_from_slice(&other.positions);
        self.normals.extend_from_slice(&other.normals);
        self.colors.extend_from_slice(&other.colors);
        self.patterns.extend_from_slice(&other.patterns);
        self.uvs.extend_from_slice(&other.uvs);
        self.extend_shades(other);
        self.sockets.extend(other.sockets.iter().cloned());
    }

    /// Appends `other` moved by `at`.
    pub fn extend_placed(&mut self, other: &Mesh, at: &Place) {
        let no_scale = Place { at: [0.0; 3], ..*at };
        for (p, n) in other.positions.iter().zip(&other.normals) {
            self.positions.push(at.apply(*p));
            // non-uniform scale: recompute normal from the transformed face below
            self.normals.push(norm(no_scale.apply(*n)));
        }
        self.colors.extend_from_slice(&other.colors);
        self.patterns.extend_from_slice(&other.patterns);
        self.uvs.extend_from_slice(&other.uvs);
        self.extend_shades(other);
        if at.scale != [1.0; 3] {
            let start = self.positions.len() - other.positions.len();
            self.refresh_normals_from(start);
        }
        for s in &other.sockets {
            self.sockets.push(Socket { name: s.name.clone(), pos: at.apply(s.pos), normal: norm(rot_y(s.normal, at.yaw)) });
        }
    }

    pub(crate) fn refresh_normals_from(&mut self, start: usize) {
        for i in (start..self.positions.len()).step_by(3) {
            let (a, b, c) = (self.positions[i], self.positions[i + 1], self.positions[i + 2]);
            let n = norm(cross(sub(b, a), sub(c, a)));
            self.normals[i..i + 3].fill(n);
        }
    }

    /// Moves every vertex (and socket) by `f`, then recomputes flat normals.
    pub fn deform(&mut self, f: impl Fn(V3) -> V3) {
        for p in &mut self.positions {
            *p = f(*p);
        }
        for s in &mut self.sockets {
            s.pos = f(s.pos);
        }
        self.refresh_normals_from(0);
    }

    /// Replaces every colour through `map` (palette index to palette index).
    pub fn recolor(&mut self, map: impl Fn(u8) -> u8) {
        for c in &mut self.colors {
            *c = map(*c);
        }
    }

    pub fn bounds(&self) -> Option<Bounds> {
        let first = *self.positions.first()?;
        let mut b = Bounds { min: first, max: first };
        for p in &self.positions {
            for k in 0..3 {
                b.min[k] = b.min[k].min(p[k]);
                b.max[k] = b.max[k].max(p[k]);
            }
        }
        Some(b)
    }

    /// Linear RGBA per vertex, ready for an engine vertex colour attribute.
    pub fn linear_colors(&self, palette: &Palette) -> Vec<[f32; 4]> {
        self.colors
            .iter()
            .enumerate()
            .map(|(i, &c)| {
                let (lin, s) = (palette.linear(c), self.shade(i));
                [lin[0] * s, lin[1] * s, lin[2] * s, lin[3]]
            })
            .collect()
    }

    pub fn socket_named(&self, name: &str) -> Option<&Socket> {
        self.sockets.iter().find(|s| s.name == name)
    }
}

/// A polyline on the ground (x, z), sampled into points with a right-hand
/// direction, the arc length and a width factor for extrusion.
#[derive(Clone, Copy, Debug)]
pub struct PathPoint {
    pub pos: V3,
    /// Unit vector pointing to the right of the travel direction, on the ground.
    pub right: V3,
    pub dist: f32,
}

/// Samples a ground polyline with corners mitred, so bands stay continuous.
/// Repeated points are dropped: they have no direction, and a band would
/// stand up on its edge there.
pub fn sample_path(points: &[[f32; 2]]) -> Vec<PathPoint> {
    let mut p3: Vec<V3> = points.iter().map(|p| [p[0], 0.0, p[1]]).collect();
    p3.dedup_by(|b, a| len(sub(*b, *a)) < 1e-4);
    if p3.len() < 2 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(p3.len());
    let mut dist = 0.0;
    for i in 0..p3.len() {
        if i > 0 {
            dist += len(sub(p3[i], p3[i - 1]));
        }
        let dir_in = if i > 0 { norm(sub(p3[i], p3[i - 1])) } else { norm(sub(p3[1.min(p3.len() - 1)], p3[0])) };
        let dir_out = if i + 1 < p3.len() { norm(sub(p3[i + 1], p3[i])) } else { dir_in };
        let r_in = norm(cross(dir_in, [0.0, 1.0, 0.0]));
        let r_out = norm(cross(dir_out, [0.0, 1.0, 0.0]));
        let mid = norm(add(r_in, r_out));
        // mitre: stretch so the band keeps its width at the corner (capped)
        let k = (1.0 / dot(mid, r_in).max(0.5)).min(2.0);
        out.push(PathPoint { pos: p3[i], right: scale(mid, k), dist });
    }
    out
}

/// Total length of a ground polyline.
pub fn path_length(points: &[[f32; 2]]) -> f32 {
    points.windows(2).map(|w| ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt()).sum()
}

/// Point and unit direction at arc length `d` along a ground polyline.
pub fn point_at(points: &[[f32; 2]], d: f32) -> (V3, V3) {
    let mut left = d.max(0.0);
    for w in points.windows(2) {
        let a = [w[0][0], 0.0, w[0][1]];
        let b = [w[1][0], 0.0, w[1][1]];
        let l = len(sub(b, a));
        // repeated points have no direction: skip them
        if l < 1e-6 {
            continue;
        }
        if left <= l {
            return (lerp(a, b, left / l), norm(sub(b, a)));
        }
        left -= l;
    }
    // past the end: the last point, heading along the last real piece
    let end = points.last().map_or([0.0; 3], |p| [p[0], 0.0, p[1]]);
    let dir = points.windows(2).rev().map(|w| [w[1][0] - w[0][0], 0.0, w[1][1] - w[0][1]]).find(|d| len(*d) >= 1e-6).map_or([1.0, 0.0, 0.0], norm);
    (end, dir)
}

/// A band of a cross-section: from offset `x0` to `x1` (metres right of the
/// centre line) at height `y`, in palette colour `color`.
#[derive(Clone, Copy, Debug)]
pub struct Band {
    pub x0: f32,
    pub x1: f32,
    pub y: f32,
    pub color: u8,
}

/// Extrudes a cross-section of bands along a sampled path. Vertical walls
/// close every step between neighbouring bands and drop the outer edges to
/// the ground. `width_at(dist)` scales the offsets (for width transitions).
pub fn extrude(mesh: &mut Mesh, path: &[PathPoint], bands: &[Band], width_at: &dyn Fn(f32) -> f32) {
    for w in path.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (ka, kb) = (width_at(a.dist), width_at(b.dist));
        let at = |p: &PathPoint, k: f32, x: f32, y: f32| add(add(p.pos, scale(p.right, x * k)), [0.0, y, 0.0]);
        for band in bands {
            // top face, wound so it faces up
            mesh.quad(
                at(&a, ka, band.x0, band.y),
                at(&a, ka, band.x1, band.y),
                at(&b, kb, band.x1, band.y),
                at(&b, kb, band.x0, band.y),
                band.color,
            );
        }
        // walls between bands of different height
        for pair in bands.windows(2) {
            let (l, r) = (pair[0], pair[1]);
            if (l.y - r.y).abs() < 1e-4 {
                continue;
            }
            let x = r.x0;
            let (lo, hi, color) = if l.y > r.y { (r.y, l.y, l.color) } else { (l.y, r.y, r.color) };
            let (p0, p1, p2, p3) = (at(&a, ka, x, lo), at(&b, kb, x, lo), at(&b, kb, x, hi), at(&a, ka, x, hi));
            if l.y > r.y {
                mesh.quad(p0, p1, p2, p3, color); // faces right
            } else {
                mesh.quad(p1, p0, p3, p2, color); // faces left
            }
        }
        // outer edges down to the ground
        if let (Some(first), Some(last)) = (bands.first(), bands.last()) {
            let (x, y) = (first.x0, first.y);
            mesh.quad(at(&b, kb, x, 0.0), at(&a, ka, x, 0.0), at(&a, ka, x, y), at(&b, kb, x, y), first.color);
            let (x, y) = (last.x1, last.y);
            mesh.quad(at(&a, ka, x, 0.0), at(&b, kb, x, 0.0), at(&b, kb, x, y), at(&a, ka, x, y), last.color);
        }
    }
}

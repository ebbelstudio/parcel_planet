//! Tileable patterns made by code: small pictures of brightness that repeat
//! without a seam and are multiplied with a face's palette colour, so that
//! cobbles, paving slabs, bricks or roof tiles need no geometry. A face
//! carries its pattern beside its colour (`Mesh::set_pattern`) with its
//! place on the tile in metres ([`uv`] for faces that need no direction of
//! their own).
//!
//! A tile holds one brightness per pixel, 1.0 = the face's own colour, and
//! for stones with a relief a height, from which a normal map follows.
//! Far away a pattern fades into its mean ([`Tile::mean`]), which is also
//! the tone a plain far version of a patterned face should have.

use crate::kit::Kit;
use crate::mesh::{cross, dot, norm, V3};

/// The patterns. The number is what a mesh stores per vertex; 0 is a plain
/// face. New patterns are added at the end and never renumbered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Pattern {
    /// Cobbles in offset rows at true size, the stones of different
    /// lengths (kept for close-up scenes; the game lays `CobbleRowsLarge`).
    CobbleRows = 1,
    /// Small cobbles laid in arcs.
    CobbleArcs = 2,
    /// Large paving slabs of a sidewalk, every other row shifted.
    Slabs = 3,
    /// Brick wall in stretcher bond, the joints lighter than the bricks.
    Brick = 4,
    /// Rows of roof tiles, faint.
    RoofTiles = 5,
    /// Slate: small plates with round corners, fainter still.
    Slate = 6,
    /// Window glass: lighter at the top, one tile per pane.
    Glass = 7,
    /// Large cobbles in rows, each stone in a closed dark joint: the
    /// overdrawn look of the street reference, which the game uses.
    CobbleRowsLarge = 8,
}

impl Pattern {
    pub const ALL: [Pattern; 8] = [
        Pattern::CobbleRows,
        Pattern::CobbleArcs,
        Pattern::Slabs,
        Pattern::Brick,
        Pattern::RoofTiles,
        Pattern::Slate,
        Pattern::Glass,
        Pattern::CobbleRowsLarge,
    ];

    pub fn id(self) -> u8 {
        self as u8
    }

    pub fn from_id(id: u8) -> Option<Pattern> {
        Pattern::ALL.into_iter().find(|p| p.id() == id)
    }

    /// Key of the pattern's values in the kit (`pattern.<key>.*`).
    pub fn key(self) -> &'static str {
        match self {
            Pattern::CobbleRows => "cobble_rows",
            Pattern::CobbleArcs => "cobble_arcs",
            Pattern::Slabs => "slabs",
            Pattern::Brick => "brick",
            Pattern::RoofTiles => "roof_tiles",
            Pattern::Slate => "slate",
            Pattern::Glass => "glass",
            Pattern::CobbleRowsLarge => "cobble_rows_large",
        }
    }
}

/// One tile: `px` by `px` pixels covering `size_m` by `size_m` metres.
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub px: usize,
    pub size_m: f32,
    /// Brightness per pixel in linear light, row by row, 1.0 = unchanged.
    pub light: Vec<f32>,
    /// The brightest value a pixel may have, at least 1.0. Pictures hold
    /// `light / gain`; whoever shows them multiplies the colour by `gain`,
    /// so a pattern may also lighten its face (pale joints of a brick wall).
    pub gain: f32,
    /// Height per pixel in metres (0 = the face, joints lie below it);
    /// empty when the pattern is flat.
    pub height: Vec<f32>,
}

impl Tile {
    /// Mean brightness: what the pattern looks like from afar.
    pub fn mean(&self) -> f32 {
        self.light.iter().sum::<f32>() / self.light.len().max(1) as f32
    }

    /// The tile as sRGB-encoded bytes of `light / gain`, one per pixel (for
    /// picture files).
    pub fn srgb_bytes(&self) -> Vec<u8> {
        self.light
            .iter()
            .map(|v| {
                let v = (v / self.gain).clamp(0.0, 1.0);
                let s = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
                (s * 255.0).round() as u8
            })
            .collect()
    }

    /// The tile's relief as a tangent-space normal map, three bytes per
    /// pixel (x along u, y against v as glTF wants it, z out of the face);
    /// `None` when the pattern is flat.
    pub fn normal_bytes(&self) -> Option<Vec<u8>> {
        if self.height.is_empty() {
            return None;
        }
        let px = self.px;
        let step = self.size_m / px as f32;
        let h = |x: usize, y: usize| self.height[(y % px) * px + x % px];
        let byte = |v: f32| ((v * 0.5 + 0.5) * 255.0).round() as u8;
        let mut out = Vec::with_capacity(px * px * 3);
        for y in 0..px {
            for x in 0..px {
                let du = (h(x + 1, y) - h(x + px - 1, y)) / (2.0 * step);
                let dv = (h(x, y + 1) - h(x, y + px - 1)) / (2.0 * step);
                let n = norm([-du, dv, 1.0]);
                out.extend([byte(n[0]), byte(n[1]), byte(n[2])]);
            }
        }
        Some(out)
    }

    /// The tile halved again and again down to one pixel (each level the
    /// mean of four pixels of the one before), the tile itself first. The
    /// relief flattens with every level, so it fades with distance.
    pub fn mips(&self) -> Vec<Tile> {
        let mut out = vec![self.clone()];
        while out[out.len() - 1].px > 1 {
            let last = &out[out.len() - 1];
            let px = last.px / 2;
            let halve = |of: &[f32]| -> Vec<f32> {
                let at = |x: usize, y: usize| of[y * last.px + x];
                (0..px * px)
                    .map(|i| {
                        let (x, y) = (i % px * 2, i / px * 2);
                        (at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1)) / 4.0
                    })
                    .collect()
            };
            let height = if last.height.is_empty() { Vec::new() } else { halve(&last.height) };
            out.push(Tile { px, size_m: last.size_m, light: halve(&last.light), gain: last.gain, height });
        }
        out
    }
}

fn hash(a: i64, b: i64, salt: u64) -> u64 {
    let mut h = (a as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (b as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f) ^ salt.wrapping_mul(0x1656_67b1_9e37_79f9);
    h ^= h >> 33;
    h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
    h ^ (h >> 29)
}

/// A number in 0..1 that depends only on its arguments.
fn rand(a: i64, b: i64, salt: u64) -> f32 {
    (hash(a, b, salt) >> 40) as f32 / (1u64 << 24) as f32
}

/// The tile of `pattern`, drawn from the kit's values `pattern.<key>.*`.
///
/// Every pattern has `tile_m` (its size) and may set `px` (pixels a side,
/// else `pattern.px`). A pattern with `gradient_top` is a plain gradient
/// down to `gradient_bottom`. All others are stones in rows:
///
/// - `rows` rows (an even number) of `across` stones each; `len_jitter`
///   makes the stones of a row differ in length by up to that share;
///   each row is shifted against the one before by `shift_min` to
///   `shift_max` of a stone (half a stone if left out);
/// - `joint_m` wide joints between the rows with brightness `joint`, of
///   which only `dash_min` to `dash_max` of each stone's length is that
///   dark and the rest `joint_pale` (all of it if left out);
///   `cross_joint_m` wide joints within a row with brightness
///   `cross_joint` (both like the row joints if left out);
/// - corners rounded by `round_m`; a `bevel_m` wide edge that darkens by
///   `bevel_dark` towards the joint;
/// - stones in the tones `shade_0`, `shade_1`, ... picked per stone, each
///   varied by up to `shade_jitter`;
/// - relief: joints lie `depth_m` below the face, the outer `edge_m` of a
///   stone falls off towards them, and each stone tilts by up to `tilt`
///   (rise per metre); flat when `depth_m` is left out;
/// - `arc_rows`, `arcs`: the rows bow by that many rows, that many times
///   across the tile.
pub fn tile(kit: &Kit, pattern: Pattern) -> Tile {
    let key = pattern.key();
    let opt = |name: &str| kit.try_num(&format!("pattern.{key}.{name}"));
    let num = |name: &str| kit.num(&format!("pattern.{key}.{name}"));
    let px = opt("px").unwrap_or_else(|| kit.num("pattern.px")) as usize;
    let size_m = num("tile_m");
    if let Some(top) = opt("gradient_top") {
        let bottom = num("gradient_bottom");
        let light = (0..px * px).map(|i| top + (bottom - top) * ((i / px) as f32 + 0.5) / px as f32).collect();
        let gain = top.max(bottom).max(1.0);
        return Tile { px, size_m, light, gain, height: Vec::new() };
    }
    let salt = u64::from(pattern.id());
    let per_m = px as f32 / size_m;
    let (across, rows) = (num("across").max(1.0) as i64, num("rows").max(1.0) as i64);
    let joint = num("joint");
    let joint_w = num("joint_m") * per_m;
    let cross_w = opt("cross_joint_m").map_or(joint_w, |m| m * per_m);
    let cross_joint = opt("cross_joint").unwrap_or(joint);
    let joint_pale = opt("joint_pale").unwrap_or(joint);
    let (dash_min, dash_max) = (opt("dash_min").unwrap_or(1.0), opt("dash_max").unwrap_or(1.0));
    let round = opt("round_m").unwrap_or(0.0) * per_m;
    let (bevel, bevel_dark) = (opt("bevel_m").unwrap_or(0.0) * per_m, opt("bevel_dark").unwrap_or(0.0));
    let shades: Vec<f32> = (0..).map_while(|i| opt(&format!("shade_{i}"))).collect();
    let shade_jitter = opt("shade_jitter").unwrap_or(0.0);
    let depth = opt("depth_m");
    let (edge, tilt) = (opt("edge_m").unwrap_or(0.0) * per_m, opt("tilt").unwrap_or(0.0));
    let (shift_min, shift_max) = (opt("shift_min").unwrap_or(0.5), opt("shift_max").unwrap_or(0.5));
    let len_jitter = opt("len_jitter").unwrap_or(0.0);
    let sl = px as f32 / rows as f32;
    let mean_len = px as f32 / across as f32;
    let arc = opt("arc_rows").unwrap_or(0.0) * sl;
    let arcs = opt("arcs").unwrap_or(1.0).max(1.0);
    // per row: where each stone starts (in pixels, rising, the first in 0..px)
    let mut shift = 0.0;
    let starts: Vec<Vec<f32>> = (0..rows)
        .map(|r| {
            let weights: Vec<f32> = (0..across).map(|i| 1.0 + len_jitter * (2.0 * rand(r, i, salt) - 1.0)).collect();
            let total: f32 = weights.iter().sum();
            shift = (shift + mean_len * (shift_min + (shift_max - shift_min) * rand(r, -1, salt))).rem_euclid(mean_len);
            let mut at = shift;
            weights
                .iter()
                .map(|w| {
                    let start = at;
                    at += w / total * px as f32;
                    start
                })
                .collect()
        })
        .collect();
    let mut light = Vec::with_capacity(px * px);
    let mut height = Vec::with_capacity(if depth.is_some() { px * px } else { 0 });
    for y in 0..px {
        for x in 0..px {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // in arcs a row bows up and down across the tile
            let bow = if arc > 0.0 {
                let t = (fx / px as f32 * arcs).fract();
                arc * (1.0 - (2.0 * t - 1.0).powi(2))
            } else {
                0.0
            };
            let v = fy + bow;
            let row = (v / sl).floor() as i64;
            let r = row.rem_euclid(rows);
            let dv = v - row as f32 * sl;
            // the stone of this row under the pixel (the row wraps round)
            let row_starts = &starts[r as usize];
            let u = if fx < row_starts[0] { fx + px as f32 } else { fx };
            let i = row_starts.partition_point(|s| *s <= u) - 1;
            let end = row_starts.get(i + 1).copied().unwrap_or(row_starts[0] + px as f32);
            let (du, len) = (u - row_starts[i], end - row_starts[i]);
            // the stone's face inside its joints, with rounded corners
            let (ex, ey) = ((du - cross_w).min(len - du), (dv - joint_w).min(sl - dv));
            let in_corner = ex < round && ey < round && (round - ex).hypot(round - ey) > round;
            let stone = i as i64;
            let (value, h) = if ey < 0.0 || in_corner {
                // only part of the joint along a stone is dark
                let dash = dash_min + (dash_max - dash_min) * rand(r, stone, salt + 1);
                let from = (1.0 - dash) * rand(r, stone, salt + 2);
                let t = du / len;
                (if t >= from && t <= from + dash { joint } else { joint_pale }, 0.0)
            } else if ex < 0.0 {
                (cross_joint, 0.0)
            } else {
                let e = if ex < round && ey < round { round - (round - ex).hypot(round - ey) } else { ex.min(ey) };
                let tone = if shades.is_empty() { 1.0 } else { shades[(hash(r, stone, salt) % shades.len() as u64) as usize] };
                let tone = tone * (1.0 + shade_jitter * (2.0 * rand(r, stone, salt + 3) - 1.0));
                let tone = if e < bevel { tone + (joint - tone) * bevel_dark * (1.0 - e / bevel) } else { tone };
                // the face: up from the joint over the rounded edge, then tilted
                let rise = if edge > 0.0 && e < edge { 1.0 - (1.0 - e / edge).powi(2) } else { 1.0 };
                let lean = tilt * ((2.0 * rand(r, stone, salt + 4) - 1.0) * (du - len / 2.0) + (2.0 * rand(r, stone, salt + 5) - 1.0) * (dv - sl / 2.0)) / per_m;
                (tone, rise * (depth.unwrap_or(0.0) + lean))
            };
            light.push(value);
            if let Some(depth) = depth {
                height.push(h - depth);
            }
        }
    }
    let gain = light.iter().fold(1.0f32, |a, &v| a.max(v));
    Tile { px, size_m, light, gain, height }
}

/// Where a point of a face lies on its pattern, in metres: flat faces by
/// their place on the ground, walls and roofs along the face and up it.
pub fn uv(p: V3, normal: V3) -> [f32; 2] {
    if normal[1].abs() > 0.9 {
        return [p[0], p[2]];
    }
    let along = norm(cross([0.0, 1.0, 0.0], normal));
    let up = cross(normal, along);
    [dot(p, along), -dot(p, up)]
}

/// The tile as a PNG file (grey, 8 bit, sRGB), for models written to disk.
pub fn png(tile: &Tile) -> Vec<u8> {
    png_bytes(tile.px, &tile.srgb_bytes(), 1)
}

/// The tile's normal map as a PNG file (RGB, 8 bit); `None` when flat.
pub fn normal_png(tile: &Tile) -> Option<Vec<u8>> {
    tile.normal_bytes().map(|rgb| png_bytes(tile.px, &rgb, 3))
}

/// A square picture of `px` pixels a side with `channels` bytes per pixel
/// (1 = grey, 3 = RGB) as an uncompressed PNG file.
fn png_bytes(px: usize, pixels: &[u8], channels: usize) -> Vec<u8> {
    fn crc(bytes: &[u8]) -> u32 {
        let mut c = 0xffff_ffffu32;
        for &b in bytes {
            c ^= u32::from(b);
            for _ in 0..8 {
                c = if c & 1 == 1 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            }
        }
        !c
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc(&body).to_be_bytes());
    }
    // every row starts with its filter byte (0 = none)
    let mut raw = Vec::with_capacity(px * (px * channels + 1));
    for row in pixels.chunks(px * channels) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    // zlib stream of stored blocks (no compression)
    let mut z = vec![0x78, 0x01];
    let mut blocks = raw.chunks(65_535).peekable();
    while let Some(block) = blocks.next() {
        z.push(u8::from(blocks.peek().is_none()));
        z.extend_from_slice(&(block.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(block.len() as u16)).to_le_bytes());
        z.extend_from_slice(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &v in &raw {
        a = (a + u32::from(v)) % 65_521;
        b = (b + a) % 65_521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let mut head = Vec::new();
    head.extend_from_slice(&(px as u32).to_be_bytes());
    head.extend_from_slice(&(px as u32).to_be_bytes());
    head.extend_from_slice(&[8, if channels == 3 { 2 } else { 0 }, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &head);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

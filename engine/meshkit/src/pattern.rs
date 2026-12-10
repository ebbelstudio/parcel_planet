//! Tileable patterns made by code: small pictures of brightness that repeat
//! without a seam and are multiplied with a face's palette colour, so that
//! cobbles, paving slabs, bricks or roof tiles need no geometry. A face
//! carries its pattern beside its colour (`Mesh::set_pattern`) with its
//! place on the tile in metres ([`uv`] for faces that need no direction of
//! their own).
//!
//! A tile holds one brightness per pixel, 1.0 = the face's own colour.
//! Far away a pattern fades into its mean ([`Tile::mean`]), which is also
//! the tone a plain far version of a patterned face should have.

use crate::kit::Kit;
use crate::mesh::{cross, dot, norm, V3};

/// The patterns. The number is what a mesh stores per vertex; 0 is a plain
/// face. New patterns are added at the end and never renumbered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Pattern {
    /// Small cobbles in straight rows, every other row shifted by half a stone.
    CobbleRows = 1,
    /// Small cobbles laid in arcs.
    CobbleArcs = 2,
    /// Large paving slabs of a sidewalk, every other row shifted.
    Slabs = 3,
}

impl Pattern {
    pub const ALL: [Pattern; 3] = [Pattern::CobbleRows, Pattern::CobbleArcs, Pattern::Slabs];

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
}

impl Tile {
    /// Mean brightness: what the pattern looks like from afar.
    pub fn mean(&self) -> f32 {
        self.light.iter().sum::<f32>() / self.light.len().max(1) as f32
    }

    /// The tile as bytes of linear brightness (255 = 1.0), one per pixel.
    pub fn linear_bytes(&self) -> Vec<u8> {
        self.light.iter().map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8).collect()
    }

    /// The tile as sRGB-encoded bytes, one per pixel (for picture files).
    pub fn srgb_bytes(&self) -> Vec<u8> {
        self.light
            .iter()
            .map(|v| {
                let v = v.clamp(0.0, 1.0);
                let s = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
                (s * 255.0).round() as u8
            })
            .collect()
    }

    /// The tile halved again and again down to one pixel (each level the
    /// mean of four pixels of the one before), the tile itself first.
    pub fn mips(&self) -> Vec<Tile> {
        let mut out = vec![self.clone()];
        while out[out.len() - 1].px > 1 {
            let last = &out[out.len() - 1];
            let px = last.px / 2;
            let at = |x: usize, y: usize| last.light[y * last.px + x];
            let light = (0..px * px)
                .map(|i| {
                    let (x, y) = (i % px * 2, i / px * 2);
                    (at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1)) / 4.0
                })
                .collect();
            out.push(Tile { px, size_m: last.size_m, light });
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

/// The tile of `pattern`, drawn from the kit's values: `pattern.px` pixels
/// a side; per pattern its size in metres (`tile_m`), how many stones it
/// holds (`across` in a row, `rows`), the joint's width (`joint_px`) and brightness (`joint` between the rows,
/// `cross_joint` between the stones of a row, the same if left out), how far the
/// stones' corners are rounded (`round_px`), and
/// the brightness of the stones (`pattern.<key>.shades`, picked per stone).
pub fn tile(kit: &Kit, pattern: Pattern) -> Tile {
    let key = pattern.key();
    let num = |name: &str| kit.num(&format!("pattern.{key}.{name}"));
    let px = kit.num("pattern.px") as usize;
    let size_m = num("tile_m");
    // stones across a row and rows per tile: whole numbers, so it tiles
    let (across, rows) = (num("across").max(1.0) as i64, num("rows").max(1.0) as i64);
    let (joint_px, joint) = (num("joint_px"), num("joint"));
    let shades: Vec<f32> = (0..).map_while(|i| kit.try_num(&format!("pattern.{key}.shade_{i}"))).collect();
    let (sw, sl) = (px as f32 / across as f32, px as f32 / rows as f32);
    let arc = if pattern == Pattern::CobbleArcs { num("arc_rows") * sl } else { 0.0 };
    let arcs = num_or(kit, key, "arcs", 1.0).max(1.0);
    let round = num_or(kit, key, "round_px", 0.0);
    let cross_joint = num_or(kit, key, "cross_joint", joint);
    let mut light = Vec::with_capacity(px * px);
    for y in 0..px {
        for x in 0..px {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // in arcs a row bows up and down across the tile, a whole
            // number of times, by a whole number of rows
            let bow = if arc > 0.0 {
                let t = (fx / px as f32 * arcs).fract();
                arc * (1.0 - (2.0 * t - 1.0).powi(2))
            } else {
                0.0
            };
            let v = fy + bow;
            let row = (v / sl).floor() as i64;
            // every other row is shifted by half a stone
            let u = fx + if row.rem_euclid(2) == 1 { sw / 2.0 } else { 0.0 };
            let col = (u / sw).floor() as i64;
            let (du, dv) = (u - col as f32 * sw, v - row as f32 * sl);
            // the stone's face inside its joints, with rounded corners
            let (w, h) = (sw - joint_px, sl - joint_px);
            let (ex, ey) = ((du - joint_px).min(w - (du - joint_px)), (dv - joint_px).min(h - (dv - joint_px)));
            let in_corner = ex < round && ey < round && (round - ex).hypot(round - ey) > round;
            let value = if ey < 0.0 || in_corner {
                joint
            } else if ex < 0.0 {
                cross_joint
            } else if shades.is_empty() {
                1.0
            } else {
                shades[(hash(col.rem_euclid(across), row.rem_euclid(rows), pattern.id().into()) % shades.len() as u64) as usize]
            };
            light.push(value);
        }
    }
    Tile { px, size_m, light }
}

fn num_or(kit: &Kit, key: &str, name: &str, or: f32) -> f32 {
    kit.try_num(&format!("pattern.{key}.{name}")).unwrap_or(or)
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
    let px = tile.px;
    let grey = tile.srgb_bytes();
    // every row starts with its filter byte (0 = none)
    let mut raw = Vec::with_capacity(px * (px + 1));
    for row in grey.chunks(px) {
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
    head.extend_from_slice(&[8, 0, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &head);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

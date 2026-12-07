//! Flowers, ground cover and fields.
//!
//! - Ground cover as instances (grass tufts, clover, pebbles, flowers), so
//!   the engine draws thousands with one mesh each. Flowers are not built
//!   here: the asset pipeline makes them procedurally (`nat_flower_*`, one
//!   model tinted per instance through its `petal` material); cover only
//!   says where a flower stands and which petal colour it gets.
//! - Fields of wheat, corn and vegetables in four growth stages, fallow land
//!   with furrows only.

use crate::kit::Kit;
use crate::mesh::{Mesh, V3, add};
use crate::rng::{Rng, noise2};

/// A double-sided flat leaf or petal from `base` to `tip`, `w` wide at the middle.
fn leaf(mesh: &mut Mesh, base: V3, tip: V3, side: V3, w: f32, color: u8) {
    let mid = crate::mesh::lerp(base, tip, 0.45);
    let (l, r) = (
        add(mid, crate::mesh::scale(side, -w / 2.0)),
        add(mid, crate::mesh::scale(side, w / 2.0)),
    );
    mesh.tri(base, r, tip, color);
    mesh.tri(base, tip, l, color);
    mesh.tri(base, tip, r, color);
    mesh.tri(base, l, tip, color);
}

/// Grass tuft: three to four leaning blades.
pub fn tuft(mesh: &mut Mesh, at: V3, h: f32, rng: &mut Rng, color: u8) {
    let n = 3 + rng.below(2);
    for i in 0..n {
        let a = std::f32::consts::TAU * (i as f32 + rng.range(0.0, 0.5)) / n as f32;
        let (s, c) = a.sin_cos();
        let lean = h * rng.range(0.2, 0.45);
        let tip = add(at, [c * lean, h * rng.range(0.75, 1.0), s * lean]);
        leaf(
            mesh,
            add(at, [c * 0.03, 0.0, s * 0.03]),
            tip,
            [-s, 0.0, c],
            h * 0.22,
            color,
        );
    }
}

/// Pieces of ground cover, each one instanced mesh.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CoverPiece {
    Grass,
    DryGrass,
    Clover,
    Pebble,
    Flower,
}

impl CoverPiece {
    pub const ALL: [CoverPiece; 5] = [
        CoverPiece::Grass,
        CoverPiece::DryGrass,
        CoverPiece::Clover,
        CoverPiece::Pebble,
        CoverPiece::Flower,
    ];

    pub fn key(self) -> &'static str {
        match self {
            CoverPiece::Grass => "grass",
            CoverPiece::DryGrass => "dry_grass",
            CoverPiece::Clover => "clover",
            CoverPiece::Pebble => "pebble",
            CoverPiece::Flower => "flower",
        }
    }
}

/// Ground types that carry cover (the terrain's soil types).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ground {
    Meadow,
    Dry,
    Forest,
    Beach,
    Rock,
}

impl Ground {
    pub const ALL: [Ground; 5] = [
        Ground::Meadow,
        Ground::Dry,
        Ground::Forest,
        Ground::Beach,
        Ground::Rock,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Ground::Meadow => "meadow",
            Ground::Dry => "dry",
            Ground::Forest => "forest",
            Ground::Beach => "beach",
            Ground::Rock => "rock",
        }
    }
}

/// One placed cover piece; the engine draws it with the piece's mesh.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoverInstance {
    pub piece: CoverPiece,
    pub pos: V3,
    pub yaw: f32,
    pub scale: f32,
    /// Palette colour for pieces that vary (flowers), else the piece's own.
    pub color: u8,
}

/// Mesh of one cover piece at unit scale. Variant `v` (0..4) gives a few
/// shapes per piece so instanced cover does not look stamped. Flowers have
/// no mesh here: draw [`FLOWER_ASSET`] with the instance colour on `petal`.
pub fn cover_mesh(kit: &Kit, seed: u64, piece: CoverPiece, v: u64) -> Option<Mesh> {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "cover", &[piece as u64, v]);
    match piece {
        CoverPiece::Grass => tuft(&mut m, [0.0; 3], 0.3, &mut rng, kit.color("cover.grass")),
        CoverPiece::DryGrass => tuft(
            &mut m,
            [0.0; 3],
            0.25,
            &mut rng,
            kit.color("cover.dry_grass"),
        ),
        CoverPiece::Clover => {
            for i in 0..3 {
                let a = std::f32::consts::TAU * i as f32 / 3.0;
                let c = [a.cos() * 0.06, 0.03, a.sin() * 0.06];
                m.cylinder(c, 0.06, 0.05, 0.02, 5, kit.color("cover.clover"), true);
            }
        }
        CoverPiece::Pebble => m.blob(
            [0.0, 0.02, 0.0],
            [0.08, 0.05, 0.06],
            &mut rng,
            0.25,
            kit.color("cover.pebble"),
        ),
        CoverPiece::Flower => return None,
    }
    Some(m)
}

/// Model that stands for [`CoverPiece::Flower`] (asset pipeline, tinted per instance).
pub const FLOWER_ASSET: &str = "nat_flower_daisy_a";

/// Cover for the rectangle (x0, z0)-(x1, z1) of ground type `ground`.
/// Jittered grid, so neighbouring rectangles join without gaps or seams; the
/// same rectangle always gets the same cover.
pub fn scatter_cover(
    kit: &Kit,
    seed: u64,
    ground: Ground,
    x0: f32,
    z0: f32,
    x1: f32,
    z1: f32,
) -> Vec<CoverInstance> {
    let cell = kit.num("cover.cell");
    let flowers = kit.colors("cover.flower_colors");
    let mut out = Vec::new();
    let (ix0, iz0) = ((x0 / cell).floor() as i64, (z0 / cell).floor() as i64);
    let (ix1, iz1) = ((x1 / cell).ceil() as i64, (z1 / cell).ceil() as i64);
    let densities: Vec<(CoverPiece, f32)> = CoverPiece::ALL
        .iter()
        .map(|&p| (p, kit.num(&format!("cover.{}.{}", ground.key(), p.key()))))
        .filter(|&(_, d)| d > 0.0)
        .collect();
    let gseed = crate::rng::mix(seed ^ crate::rng::key(ground.key()));
    for ix in ix0..ix1 {
        for iz in iz0..iz1 {
            // one stream per cell: independent of the asked rectangle
            let mut rng =
                Rng::for_object(seed, "cover_cell", &[ground as u64, ix as u64, iz as u64]);
            for &(piece, density) in &densities {
                // density per square metre; clumps follow a noise field
                let expect = density * cell * cell;
                let x = (ix as f32 + rng.unit()) * cell;
                let z = (iz as f32 + rng.unit()) * cell;
                let clump = noise2(gseed ^ piece as u64, x, z, kit.num("cover.clump")) * 2.0;
                // draw every value before deciding, so the stream never
                // depends on the asked rectangle (no seams between tiles)
                let keep = rng.chance(expect * clump);
                let color = if piece == CoverPiece::Flower {
                    *rng.pick(flowers)
                } else {
                    kit.color(&format!("cover.{}", piece.key()))
                };
                let (yaw, scale) = (rng.range(0.0, std::f32::consts::TAU), rng.range(0.7, 1.3));
                if !keep || x < x0 || x >= x1 || z < z0 || z >= z1 {
                    continue;
                }
                out.push(CoverInstance {
                    piece,
                    pos: [x, 0.0, z],
                    yaw,
                    scale,
                    color,
                });
            }
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Crop {
    Wheat,
    Corn,
    Vegetables,
    Fallow,
}

impl Crop {
    pub const ALL: [Crop; 4] = [Crop::Wheat, Crop::Corn, Crop::Vegetables, Crop::Fallow];

    pub fn key(self) -> &'static str {
        match self {
            Crop::Wheat => "wheat",
            Crop::Corn => "corn",
            Crop::Vegetables => "vegetables",
            Crop::Fallow => "fallow",
        }
    }
}

/// A field of `w` x `d` metres centred on the origin, rows along +Z.
/// `growth` 0 (just sown) to 3 (ripe).
pub fn field(kit: &Kit, seed: u64, crop: Crop, w: f32, d: f32, growth: u8, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "field", &[crop as u64, key]);
    let growth = growth.min(3);
    let base_h = kit.num("field.soil_height");
    m.cuboid(
        [-w / 2.0, 0.0, -d / 2.0],
        [w / 2.0, base_h, d / 2.0],
        kit.color("field.soil"),
        false,
    );
    let row = kit.num(&format!("field.{}.row_spacing", crop.key()));
    let rows = (w / row).floor().max(1.0) as usize;
    let x_start = -(rows as f32 - 1.0) * row / 2.0;
    let margin = kit.num("field.margin");
    let (z0, z1) = (-d / 2.0 + margin, d / 2.0 - margin);
    let furrow_c = kit.color("field.furrow");
    let stage = f32::from(growth) / 3.0;
    let crop_c = kit.colors(&format!("field.{}.stages", crop.key()))[usize::from(growth)];
    let seg = kit.num("field.segment");
    for r in 0..rows {
        let x = x_start + r as f32 * row;
        // furrow ridge: a low triangular prism
        let fw = row * 0.35;
        let fh = kit.num("field.furrow_height");
        let (y0, y1) = (base_h, base_h + fh);
        m.quad(
            [x - fw, y0, z1],
            [x, y1, z1],
            [x, y1, z0],
            [x - fw, y0, z0],
            furrow_c,
        );
        m.quad(
            [x + fw, y0, z0],
            [x, y1, z0],
            [x, y1, z1],
            [x + fw, y0, z1],
            furrow_c,
        );
        let top = y1;
        match crop {
            Crop::Fallow => {}
            Crop::Wheat | Crop::Corn => {
                let h_full = kit.num(&format!("field.{}.height", crop.key()));
                let h = h_full * (0.15 + 0.85 * stage);
                let half_w = row * if crop == Crop::Wheat { 0.42 } else { 0.3 };
                let n = ((z1 - z0) / seg).ceil().max(1.0) as usize;
                for i in 0..n {
                    let (za, zb) = (
                        z0 + (z1 - z0) * i as f32 / n as f32,
                        z0 + (z1 - z0) * (i + 1) as f32 / n as f32,
                    );
                    let hh = h * rng.range(0.85, 1.1);
                    let mut part = Mesh::new();
                    part.cuboid(
                        [x - half_w, top, za],
                        [x + half_w, top + hh, zb],
                        crop_c,
                        false,
                    );
                    m.extend(&part);
                    if crop == Crop::Corn && growth == 3 && rng.chance(0.5) {
                        // tassels on ripe corn
                        let zc = (za + zb) / 2.0;
                        m.cylinder(
                            [x, top + hh, zc],
                            0.12,
                            0.0,
                            0.35,
                            4,
                            kit.color("field.corn.tassel"),
                            false,
                        );
                    }
                }
            }
            Crop::Vegetables => {
                let spacing = kit.num("field.vegetables.plant_spacing");
                let n = ((z1 - z0) / spacing).floor().max(1.0) as usize;
                let size = kit.num("field.vegetables.size") * (0.3 + 0.7 * stage);
                for i in 0..n {
                    let z = z0 + spacing * (i as f32 + 0.5) + rng.range(-0.1, 0.1);
                    m.cylinder(
                        [x, top - 0.02, z],
                        size * 0.3,
                        size,
                        size * 0.8,
                        5,
                        crop_c,
                        true,
                    );
                }
            }
        }
    }
    m
}

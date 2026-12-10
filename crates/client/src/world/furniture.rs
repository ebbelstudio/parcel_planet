//! Street furniture along the sidewalks: benches, bins, post boxes, planters,
//! bike racks and advertising columns in a loose rhythm, poster boards on
//! the main roads. Which piece stands where follows from a hash of the
//! street and the place, so a city always looks the same. Advertising
//! columns and poster boards are kept apart (`Advert`): their posters are
//! advertising space that firms can take over later.
//!
//! Places are in the scene plane (x, z); a piece faces the carriageway with
//! its +Z side.

use super::style::FurnitureStyle;
use bevy::prelude::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    /// A Meshy prop by model id.
    Model(String),
    Rack,
    Column,
    Billboard,
    /// Utility cabinet, grey or green (`true`).
    Cabinet(bool),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub piece: Piece,
    pub at: Vec2,
    pub yaw: f32,
    /// Poster colour pick (index into the kit's `street.posters`).
    pub pick: u64,
}

/// Advertising space in the city view: a column or poster board whose
/// poster a firm may rent later (design: advertising as a mechanic).
#[derive(Component, Clone, Debug)]
pub struct Advert {
    pub id: u32,
    pub board: bool,
}

/// A street's sidewalk as the furniture sees it.
pub struct Side<'a> {
    /// Centre line of the drawn street, scene plane.
    pub line: &'a [[f32; 2]],
    pub half_road: f32,
    pub half_width: f32,
    pub main: bool,
    /// Distances along the line where lamps stand (kept free).
    pub lamps: &'a [f32],
    pub key: u64,
}

fn hash(seed: u64, key: u64, i: u64) -> u64 {
    let mut h = seed ^ key.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ i.wrapping_mul(0xc2b2_ae3d_27d4_eb4f);
    h ^= h >> 33;
    h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
    h ^ (h >> 29)
}

/// Point, unit direction and right-hand side (x, z) at arc length `d`.
fn frame_at(line: &[[f32; 2]], d: f32) -> (Vec2, Vec2, Vec2) {
    let (p, dir) = procgen::mesh::point_at(line, d);
    let dir = Vec2::new(dir[0], dir[2]);
    (Vec2::new(p[0], p[2]), dir, Vec2::new(-dir.y, dir.x))
}

/// The pieces along one street.
pub fn along(style: &FurnitureStyle, seed: u64, side: &Side) -> Vec<Item> {
    let mut out = Vec::new();
    let walk = side.half_width - side.half_road;
    if walk < style.min_sidewalk_m || side.line.len() < 2 {
        return out;
    }
    let total = procgen::mesh::path_length(side.line);
    let clear = |d: f32, gap: f32| side.lamps.iter().all(|l| (l - d).abs() > gap);
    let weights: u64 = style.pieces.iter().map(|p| u64::from(p.1)).sum();
    let mut boards = Vec::new();
    if side.main && walk >= style.billboard_sidewalk_m {
        let mut d = style.billboard_spacing_m / 2.0;
        let mut i = 0;
        while d < total - style.end_clear_m {
            if d > style.end_clear_m && clear(d, style.billboard_clear_m) {
                let s = if hash(seed, side.key, 1000 + i).is_multiple_of(2) { 1.0 } else { -1.0 };
                let (p, _, right) = frame_at(side.line, d);
                let facing = -right * s;
                let at = p + right * s * (side.half_width - style.billboard_back_m);
                out.push(Item { piece: Piece::Billboard, at, yaw: facing.x.atan2(facing.y), pick: hash(seed, side.key, 2000 + i) });
                boards.push(d);
            }
            d += style.billboard_spacing_m;
            i += 1;
        }
    }
    // utility cabinets near the corners, at the back of the sidewalk
    if walk >= style.cabinet_sidewalk_m && total > 2.0 * style.cabinet_from_end_m {
        for (n, (d, s)) in [(style.cabinet_from_end_m, 1.0f32), (total - style.cabinet_from_end_m, -1.0)].into_iter().enumerate() {
            let h = hash(seed, side.key, 3000 + n as u64);
            if (h >> 8) % 100 < u64::from(style.cabinet_percent) && clear(d, style.lamp_clear_m) {
                let (p, _, right) = frame_at(side.line, d);
                let facing = -right * s;
                let at = p + right * s * (side.half_width - style.cabinet_back_m);
                out.push(Item { piece: Piece::Cabinet(h.is_multiple_of(2)), at, yaw: facing.x.atan2(facing.y), pick: h >> 16 });
            }
        }
    }
    // trees: an avenue on a main road, single trees on other streets
    let (trees, spacing) = if side.main { (&style.avenue_trees, style.avenue_spacing_m) } else { (&style.street_trees, style.street_tree_spacing_m) };
    let mut tree_at = Vec::new();
    let usable = total - 2.0 * style.end_clear_m;
    if walk >= style.tree_sidewalk_m && !trees.is_empty() && spacing > 0.0 && usable >= 0.0 {
        // an even row centred on the street, so a short street gets its tree too
        let count = (usable / spacing).floor() as u64 + 1;
        let mut d = style.end_clear_m + (usable - (count - 1) as f32 * spacing) / 2.0;
        for i in 0..count {
            if clear(d, style.lamp_clear_m) && boards.iter().all(|b| (b - d).abs() > style.billboard_clear_m) {
                let h = hash(seed, side.key, 5000 + i);
                let (p, _, right) = frame_at(side.line, d);
                // both sides of an avenue, changing sides elsewhere
                let sides: &[f32] = if side.main { &[1.0, -1.0] } else if i.is_multiple_of(2) { &[1.0] } else { &[-1.0] };
                for (k, s) in sides.iter().enumerate() {
                    let at = p + right * *s * (side.half_road + style.curb_clear_m);
                    let tree = trees[((h >> (8 + 8 * k)) % trees.len() as u64) as usize].clone();
                    out.push(Item { piece: Piece::Model(style.tree_grate.clone()), at, yaw: 0.0, pick: 0 });
                    out.push(Item { piece: Piece::Model(tree), at, yaw: (h >> 24) as f32 * 0.37, pick: h >> 8 });
                }
                tree_at.push(d);
            }
            d += spacing;
        }
    }
    let cabinets: Vec<Vec2> = out.iter().filter(|i| matches!(i.piece, Piece::Cabinet(_))).map(|i| i.at).collect();
    if weights == 0 {
        return out;
    }
    let mut d = style.spacing_m / 2.0;
    let mut i = 0u64;
    while d < total - style.end_clear_m {
        let h = hash(seed, side.key, i);
        let near_cabinet = cabinets.iter().any(|c| c.distance(frame_at(side.line, d).0) < style.lamp_clear_m + side.half_width);
        let free = clear(d, style.lamp_clear_m) && tree_at.iter().all(|t: &f32| (t - d).abs() > style.tree_clear_m) && boards.iter().all(|b| (b - d).abs() > style.billboard_clear_m) && !near_cabinet;
        if d > style.end_clear_m && free && (h >> 40) % 100 < u64::from(style.fill_percent) {
            let mut pick = h % weights;
            let name = style
                .pieces
                .iter()
                .find(|p| {
                    let w = u64::from(p.1);
                    if pick < w {
                        true
                    } else {
                        pick -= w;
                        false
                    }
                })
                .map(|p| p.0.as_str())
                .unwrap_or_default();
            let piece = match name {
                "bike_rack" => Piece::Rack,
                "ad_column" => Piece::Column,
                "" => Piece::Rack,
                m => Piece::Model(m.to_owned()),
            };
            let s = if (h >> 20).is_multiple_of(2) { 1.0 } else { -1.0 };
            let (p, dir, right) = frame_at(side.line, d);
            let facing = -right * s;
            let at = p + right * s * (side.half_road + style.curb_clear_m);
            // racks stand along the curb, the rest faces the street
            let yaw = if piece == Piece::Rack { dir.x.atan2(dir.y) } else { facing.x.atan2(facing.y) };
            // bicycles lean in some of a rack's stands, across the curb
            if piece == Piece::Rack && !style.rack_bikes.is_empty() {
                let n = f32::from(style.rack_stands);
                for k in 0..u64::from(style.rack_stands) {
                    let hk = hash(seed, side.key, 7000 + i * 16 + k);
                    if hk % 100 < u64::from(style.rack_bike_percent) {
                        let along = (k as f32 - (n - 1.0) / 2.0) * style.rack_step_m;
                        let bike = style.rack_bikes[((hk >> 8) % style.rack_bikes.len() as u64) as usize].clone();
                        let turn = if (hk >> 16).is_multiple_of(2) { facing } else { -facing };
                        out.push(Item { piece: Piece::Model(bike), at: at + dir * along, yaw: turn.x.atan2(turn.y), pick: hk >> 24 });
                    }
                }
            }
            out.push(Item { piece, at, yaw, pick: h >> 8 });
        }
        d += style.spacing_m;
        i += 1;
    }
    out
}

/// What stands before a shop `width` metres wide: model, place along the
/// front from its middle (to the right seen from the street is negative
/// x of the house), distance out from the wall, and turn against the
/// wall's outward direction.
pub fn shop_front(style: &super::style::ShopFrontStyle, seed: u64, key: u64, width: f32) -> Vec<(String, f32, f32, f32)> {
    let mut out = Vec::new();
    let roll = |n: u64| hash(seed, key, 9000 + n);
    let wide = width >= style.min_front_m;
    let side = if roll(0).is_multiple_of(2) { 1.0 } else { -1.0 };
    if wide && roll(1) % 100 < u64::from(style.cafe_percent) {
        let x = side * width / 4.0;
        out.push((style.cafe_table.clone(), x, style.cafe_out_m, 0.0));
        for s in [-1.0f32, 1.0] {
            // the chairs face the table
            out.push((style.cafe_chair.clone(), x + s * style.chair_apart_m, style.cafe_out_m, -s * std::f32::consts::FRAC_PI_2));
        }
    }
    if wide && roll(2) % 100 < u64::from(style.board_percent) {
        out.push((style.board.clone(), -side * width / 4.0, style.board_out_m, 0.0));
    }
    if !style.plants.is_empty() && roll(3) % 100 < u64::from(style.plant_percent) {
        for (n, s) in [-1.0f32, 1.0].into_iter().enumerate() {
            let plant = style.plants[((roll(4 + n as u64) >> 8) % style.plants.len() as u64) as usize].clone();
            out.push((plant, s * (width / 2.0 - style.plant_from_end_m), style.plant_out_m, 0.0));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shops_get_tables_boards_and_plants_within_their_front() {
        let style = crate::world::style::WorldStyle::builtin().unwrap().furniture.shop_front;
        let (mut tables, mut chairs, mut boards, mut plants) = (0, 0, 0, 0);
        for key in 0..200 {
            let items = shop_front(&style, 7, key, 8.0);
            assert_eq!(items, shop_front(&style, 7, key, 8.0));
            for (model, x, out, _) in &items {
                assert!(x.abs() <= 4.0 && *out > 0.0 && *out <= 1.0, "{model} at {x}, {out}");
                tables += usize::from(*model == style.cafe_table);
                chairs += usize::from(*model == style.cafe_chair);
                boards += usize::from(*model == style.board);
                plants += usize::from(style.plants.contains(model));
            }
            // a narrow front has room for plants only
            assert!(shop_front(&style, 7, key, 3.0).iter().all(|i| style.plants.contains(&i.0)));
        }
        assert!(tables > 30 && chairs == 2 * tables && boards > 50 && plants > 150, "{tables} {chairs} {boards} {plants}");
    }

    #[test]
    fn furniture_stands_on_the_sidewalk_clear_of_lamps_and_ends() {
        let style = crate::world::style::WorldStyle::builtin().unwrap().furniture;
        let line = [[0.0, 0.0], [0.0, 200.0]];
        let lamps: Vec<f32> = (0..9).map(|k| 2.0 + 25.0 * k as f32).collect();
        let side = Side { line: &line, half_road: 2.6, half_width: 4.5, main: true, lamps: &lamps, key: 3 };
        let items = along(&style, 7, &side);
        assert!(items.len() > 5, "{}", items.len());
        assert!(items.iter().any(|i| i.piece == Piece::Billboard));
        // bicycles stand at the racks only
        let racks: Vec<Vec2> = items.iter().filter(|i| i.piece == Piece::Rack).map(|i| i.at).collect();
        for b in items.iter().filter(|i| matches!(&i.piece, Piece::Model(m) if style.rack_bikes.contains(m))) {
            assert!(racks.iter().any(|r| r.distance(b.at) < 2.0), "{b:?}");
        }
        // an avenue: trees on both sides, a grate under each
        let trees: Vec<&Item> = items.iter().filter(|i| matches!(&i.piece, Piece::Model(m) if style.avenue_trees.contains(m))).collect();
        let grates = items.iter().filter(|i| i.piece == Piece::Model(style.tree_grate.clone())).count();
        assert!(trees.len() >= 20 && trees.len() == grates, "{} trees, {grates} grates", trees.len());
        assert!(trees.iter().any(|t| t.at.x > 0.0) && trees.iter().any(|t| t.at.x < 0.0));
        for i in &items {
            // beside the carriageway, inside the house line
            assert!(i.at.x.abs() > 2.6 && i.at.x.abs() < 4.5, "{i:?}");
            assert!(i.at.y > style.end_clear_m && i.at.y < 200.0 - style.end_clear_m);
            assert!(lamps.iter().all(|l| (l - i.at.y).abs() > style.lamp_clear_m.min(style.billboard_clear_m) - 1e-3));
        }
        // the same street gives the same pieces; a lane's narrow walk none
        assert_eq!(items, along(&style, 7, &side));
        let lane = Side { half_road: 2.0, half_width: 3.0, ..side };
        assert!(along(&style, 7, &lane).is_empty());
    }
}

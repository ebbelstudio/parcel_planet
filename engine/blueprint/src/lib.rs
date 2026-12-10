//! Blueprints on the planet grid, after Dyson Sphere Program
//! (docs/konzepte/bauraster.md, Stufe 7).
//!
//! A blueprint counts cells, not metres, so it fits into every band of the
//! grid (a band stretches cells by at most ±5 %). It has one or more areas,
//! each a rectangle of whole cells; area 0 is the anchor with its south-west
//! corner at (0, 0). Parts lie in metres (half cells) from that corner, with
//! a quarter turn and a mirror flag.
//!
//! An area in another band than the anchor keeps its columns in its own band
//! (`band_cols`). Such a blueprint is pasted only at the row it was copied
//! from (`anchor_row`), as in DSP; a blueprint in one band fits anywhere
//! within one band.
//!
//! The crate knows no game: part kinds are plain names, checked against the
//! game's parts by its user. Exchange is RON text with a version and a
//! checksum ([`Blueprint::to_text`], [`Blueprint::from_text`]).

#![deny(clippy::float_arithmetic)]

use grid::{GridPos, GridRect, PlanetGrid, RectProblem, Step};
use serde::{Deserialize, Serialize};

/// Format version written into every blueprint. Version 2 adds the hull
/// of a building (`shell`), outdoor areas (`yards`) and the floor and level
/// of a part; version 1 texts read and write unchanged.
pub const VERSION: u32 = 2;

/// Oldest version that still reads.
pub const MIN_VERSION: u32 = 1;

fn is_zero(v: &u8) -> bool {
    *v == 0
}

/// A rectangle in whole metres: south-west corner and size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RectM {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl RectM {
    fn overlaps(&self, o: &RectM) -> bool {
        self.x < o.x + o.w && o.x < self.x + self.w && self.y < o.y + o.h && o.y < self.y + self.h
    }

    fn contains(&self, o: &RectM) -> bool {
        o.x >= self.x
            && o.y >= self.y
            && o.x + o.w <= self.x + self.w
            && o.y + o.h <= self.y + self.h
    }
}

/// One area: whole cells, placed in cells from the anchor area.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Area {
    pub id: u16,
    #[serde(default)]
    pub parent: Option<u16>,
    /// Columns of the band the area was copied in.
    pub band_cols: u32,
    /// South-west corner in cells east and north of the anchor's corner.
    pub at: (i32, i32),
    /// Width and height in cells.
    pub size: (u32, u32),
}

/// One part.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    /// The area it stands in.
    pub area: u16,
    /// Part name, for Parcel Planet an id from `content/grid_parts/`.
    pub kind: String,
    /// South-west corner of its footprint in metres from the anchor's corner.
    pub at_m: (i32, i32),
    /// Footprint in metres before its turn (east–west, north–south).
    pub size_m: (u32, u32),
    /// Quarter turns counter-clockwise, 0 to 3.
    #[serde(default)]
    pub rot: u8,
    /// Mirrored east–west before the turn.
    #[serde(default)]
    pub mirror: bool,
    /// 1-m cells of a line (belts), south-west corners in metres.
    #[serde(default)]
    pub path: Vec<(i32, i32)>,
    /// Floor of the building it stands on (version 2).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub floor: u8,
    /// Level of parts inside the floor (version 2).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub level: u8,
}

/// An outdoor area: yard, parking, drive, fence (version 2).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct YardItem {
    /// Kind name, checked by the game.
    pub kind: String,
    /// Rectangle in metres from the anchor's corner.
    pub rect: RectM,
}

impl Item {
    /// The footprint in metres.
    pub fn rect(&self) -> RectM {
        let (w, h) = (self.size_m.0 as i32, self.size_m.1 as i32);
        let (w, h) = if self.rot % 2 == 1 { (h, w) } else { (w, h) };
        RectM {
            x: self.at_m.0,
            y: self.at_m.1,
            w,
            h,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blueprint {
    pub version: u32,
    pub name: String,
    /// Row of the anchor's south-west corner when it was copied; a blueprint
    /// over a seam is pasted only there.
    #[serde(default)]
    pub anchor_row: Option<i32>,
    pub areas: Vec<Area>,
    #[serde(default)]
    pub items: Vec<Item>,
    /// Hull of the building: walls, floors, rooms, openings, in metres from
    /// the anchor's corner (version 2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shell: Option<buildkit::ShellData>,
    /// Outdoor areas (version 2).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub yards: Vec<YardItem>,
    /// FNV-1a over the text with `check: 0`.
    #[serde(default)]
    pub check: u32,
}

/// What is wrong inside a blueprint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "problem")]
pub enum Problem {
    Version {
        found: u32,
    },
    NoAreas,
    /// Area 0 is not at (0, 0).
    Anchor,
    AreaId {
        area: usize,
    },
    AreaParent {
        area: usize,
    },
    AreaSize {
        area: usize,
    },
    AreasOverlap {
        a: usize,
        b: usize,
    },
    ItemArea {
        item: usize,
    },
    ItemTurn {
        item: usize,
    },
    ItemSize {
        item: usize,
    },
    /// Footprint or path outside its area.
    ItemOutside {
        item: usize,
    },
    ItemsOverlap {
        a: usize,
        b: usize,
    },
}

/// Why a blueprint cannot be read from text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextError {
    Syntax(String),
    Checksum { stored: u32, computed: u32 },
    Invalid(Vec<Problem>),
}

impl std::fmt::Display for TextError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TextError::Syntax(e) => write!(f, "not a blueprint: {e}"),
            TextError::Checksum { stored, computed } => {
                write!(f, "checksum {stored:#010x} does not match {computed:#010x}")
            }
            TextError::Invalid(p) => write!(f, "invalid blueprint: {p:?}"),
        }
    }
}

/// Why a placed area or part cannot be built.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "problem")]
pub enum PlaceProblem {
    /// The area crosses the seam at the southern edge of this row.
    Seam {
        area: usize,
        row: i32,
    },
    Ice {
        area: usize,
    },
    OffPlanet {
        area: usize,
    },
    /// Wider than its band.
    Size {
        area: usize,
    },
    /// The blueprint spans bands and is pasted away from the row it was
    /// copied at, or an area lies in a band with other columns.
    Band {
        area: usize,
    },
}

/// A blueprint placed on the grid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placement {
    /// South-west corner of the anchor area, on a cell edge.
    pub anchor: GridPos,
    pub areas: Vec<GridRect>,
    /// Footprint of each part.
    pub items: Vec<GridRect>,
    pub problems: Vec<PlaceProblem>,
}

impl Placement {
    pub fn ok(&self) -> bool {
        self.problems.is_empty()
    }
}

fn fnv1a(bytes: &[u8]) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in bytes {
        h ^= u32::from(*b);
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

/// A point turned `rot` quarter turns counter-clockwise after mirroring
/// east–west.
fn turn((x, y): (i32, i32), rot: u8, mirror: bool) -> (i32, i32) {
    let mut p = if mirror { (-x, y) } else { (x, y) };
    for _ in 0..rot % 4 {
        p = (-p.1, p.0);
    }
    p
}

fn turn_rect(r: RectM, rot: u8, mirror: bool) -> RectM {
    let a = turn((r.x, r.y), rot, mirror);
    let b = turn((r.x + r.w, r.y + r.h), rot, mirror);
    RectM {
        x: a.0.min(b.0),
        y: a.1.min(b.1),
        w: (a.0 - b.0).abs(),
        h: (a.1 - b.1).abs(),
    }
}

impl Blueprint {
    /// An empty blueprint of one area, e.g. a standard parcel.
    pub fn parcel(name: &str, cols: u32, rows: u32, band_cols: u32) -> Blueprint {
        let mut b = Blueprint {
            version: VERSION,
            name: name.into(),
            anchor_row: None,
            areas: vec![Area {
                id: 0,
                parent: None,
                band_cols,
                at: (0, 0),
                size: (cols, rows),
            }],
            items: Vec::new(),
            shell: None,
            yards: Vec::new(),
            check: 0,
        };
        b.check = b.checksum();
        b
    }

    /// Size of a cell in metres: grid decimetres per row over ten.
    fn area_rect(&self, a: &Area, cell_m: i32) -> RectM {
        RectM {
            x: a.at.0 * cell_m,
            y: a.at.1 * cell_m,
            w: a.size.0 as i32 * cell_m,
            h: a.size.1 as i32 * cell_m,
        }
    }

    /// Whether all areas lie in bands of the same width.
    pub fn one_band(&self) -> bool {
        self.areas
            .windows(2)
            .all(|w| w[0].band_cols == w[1].band_cols)
    }

    /// Everything wrong inside the blueprint, for a grid with cells of
    /// `cell_m` metres.
    pub fn problems(&self, cell_m: i32) -> Vec<Problem> {
        let mut out = Vec::new();
        if !(MIN_VERSION..=VERSION).contains(&self.version)
            || (self.version < 2 && (self.shell.is_some() || !self.yards.is_empty()))
        {
            out.push(Problem::Version {
                found: self.version,
            });
        }
        if self.areas.is_empty() {
            out.push(Problem::NoAreas);
            return out;
        }
        if self.areas[0].at != (0, 0) {
            out.push(Problem::Anchor);
        }
        let ids: Vec<u16> = self.areas.iter().map(|a| a.id).collect();
        let rects: Vec<RectM> = self
            .areas
            .iter()
            .map(|a| self.area_rect(a, cell_m))
            .collect();
        for (i, a) in self.areas.iter().enumerate() {
            if ids[..i].contains(&a.id) {
                out.push(Problem::AreaId { area: i });
            }
            if a.parent.is_some_and(|p| p == a.id || !ids.contains(&p)) {
                out.push(Problem::AreaParent { area: i });
            }
            if a.size.0 == 0 || a.size.1 == 0 || a.band_cols == 0 {
                out.push(Problem::AreaSize { area: i });
            }
            for j in 0..i {
                if rects[j].overlaps(&rects[i]) {
                    out.push(Problem::AreasOverlap { a: j, b: i });
                }
            }
        }
        let mut placed: Vec<(usize, RectM)> = Vec::new();
        for (i, it) in self.items.iter().enumerate() {
            let Some(k) = ids.iter().position(|&id| id == it.area) else {
                out.push(Problem::ItemArea { item: i });
                continue;
            };
            if it.rot > 3 {
                out.push(Problem::ItemTurn { item: i });
            }
            if it.size_m.0 == 0 || it.size_m.1 == 0 {
                out.push(Problem::ItemSize { item: i });
                continue;
            }
            let r = it.rect();
            let inside = rects[k].contains(&r)
                && it
                    .path
                    .iter()
                    .all(|&(x, y)| rects[k].contains(&RectM { x, y, w: 1, h: 1 }));
            if !inside {
                out.push(Problem::ItemOutside { item: i });
            }
            // Parts on other floors or levels of a building stack above each other.
            for (j, o) in &placed {
                let other = &self.items[*j];
                if (other.floor, other.level) == (it.floor, it.level) && o.overlaps(&r) {
                    out.push(Problem::ItemsOverlap { a: *j, b: i });
                }
            }
            placed.push((i, r));
        }
        out
    }

    /// The blueprint turned `rot` quarter turns counter-clockwise after
    /// mirroring east–west, about the anchor; the anchor area's south-west
    /// corner stays at (0, 0). Blueprints over several bands only mirror.
    pub fn turned(&self, rot: u8, mirror: bool, cell_m: i32) -> Option<Blueprint> {
        let rot = rot % 4;
        if rot != 0 && !self.one_band() {
            return None;
        }
        let first = self.areas.first()?;
        let anchor = turn_rect(self.area_rect(first, cell_m), rot, mirror);
        let shift = |r: RectM| RectM {
            x: r.x - anchor.x,
            y: r.y - anchor.y,
            ..r
        };
        let mut b = self.clone();
        for (a, src) in b.areas.iter_mut().zip(&self.areas) {
            let r = shift(turn_rect(self.area_rect(src, cell_m), rot, mirror));
            a.at = (r.x / cell_m, r.y / cell_m);
            a.size = ((r.w / cell_m) as u32, (r.h / cell_m) as u32);
        }
        for (it, src) in b.items.iter_mut().zip(&self.items) {
            let r = shift(turn_rect(src.rect(), rot, mirror));
            it.at_m = (r.x, r.y);
            it.mirror = src.mirror != mirror;
            let own = if mirror {
                (4 - src.rot % 4) % 4
            } else {
                src.rot % 4
            };
            it.rot = (own + rot) % 4;
            it.path = src
                .path
                .iter()
                .map(|&(x, y)| {
                    let c = shift(turn_rect(RectM { x, y, w: 1, h: 1 }, rot, mirror));
                    (c.x, c.y)
                })
                .collect();
        }
        for (y, src) in b.yards.iter_mut().zip(&self.yards) {
            y.rect = shift(turn_rect(src.rect, rot, mirror));
        }
        b.shell = self
            .shell
            .as_ref()
            .map(|s| s.transformed(rot, mirror, (-anchor.x, -anchor.y)));
        b.check = b.checksum();
        Some(b)
    }

    pub fn checksum(&self) -> u32 {
        let mut c = self.clone();
        c.check = 0;
        fnv1a(ron::to_string(&c).unwrap_or_default().as_bytes())
    }

    /// RON text with the checksum filled in.
    pub fn to_text(&self) -> String {
        let mut c = self.clone();
        c.check = c.checksum();
        let cfg = ron::ser::PrettyConfig::new()
            .depth_limit(3)
            .struct_names(true);
        ron::ser::to_string_pretty(&c, cfg).unwrap_or_default()
    }

    /// Reads a blueprint and checks version, checksum and consistency.
    pub fn from_text(text: &str, cell_m: i32) -> Result<Blueprint, TextError> {
        let b: Blueprint = ron::from_str(text).map_err(|e| TextError::Syntax(e.to_string()))?;
        let computed = b.checksum();
        if b.check != computed {
            return Err(TextError::Checksum {
                stored: b.check,
                computed,
            });
        }
        let p = b.problems(cell_m);
        if !p.is_empty() {
            return Err(TextError::Invalid(p));
        }
        Ok(b)
    }

    /// The blueprint with the anchor's south-west corner near `at`
    /// (snapped to a cell edge): areas and parts on the grid, and what
    /// keeps it from being built there.
    pub fn place(&self, g: &PlanetGrid, at: GridPos) -> Placement {
        let anchor = g.snap(at, Step::Cell);
        let cd = g.row_dm();
        let row0 = g.row_of(anchor);
        let mut problems = Vec::new();
        let spans_bands = !self.one_band();
        let moved = spans_bands && self.anchor_row != Some(row0);
        let mut areas = Vec::new();
        for (i, a) in self.areas.iter().enumerate() {
            let y_dm = anchor.y_dm + a.at.1 * cd;
            let row = y_dm.div_euclid(cd);
            // The anchor's longitude in this area's band, then its columns.
            let x0 = g
                .snap(
                    GridPos {
                        x_dm: g.transfer_x(anchor.x_dm, row0, row),
                        y_dm,
                    },
                    Step::Cell,
                )
                .x_dm;
            let rect = GridRect {
                at: g.wrap(GridPos {
                    x_dm: x0 + a.at.0 * cd,
                    y_dm,
                }),
                w_dm: a.size.0 as i32 * cd,
                h_dm: a.size.1 as i32 * cd,
            };
            if moved || (spans_bands && g.cols_of_row(row) != a.band_cols) {
                problems.push(PlaceProblem::Band { area: i });
            }
            if let Err(e) = g.check_rect(rect) {
                problems.push(match e {
                    RectProblem::Seam(row) => PlaceProblem::Seam { area: i, row },
                    RectProblem::Ice => PlaceProblem::Ice { area: i },
                    RectProblem::OffPlanet => PlaceProblem::OffPlanet { area: i },
                    RectProblem::Size => PlaceProblem::Size { area: i },
                });
            }
            areas.push(rect);
        }
        let items = self
            .items
            .iter()
            .map(|it| {
                let k = self.areas.iter().position(|a| a.id == it.area).unwrap_or(0);
                let a = &self.areas[k];
                let r = it.rect();
                // Metres within the area, so parts follow their area's band.
                let (dx, dy) = (r.x - a.at.0 * cd / 10, r.y - a.at.1 * cd / 10);
                GridRect {
                    at: g.offset(areas[k].at, dx * 10, dy * 10),
                    w_dm: r.w * 10,
                    h_dm: r.h * 10,
                }
            })
            .collect();
        Placement {
            anchor,
            areas,
            items,
            problems,
        }
    }
}

#[cfg(test)]
mod tests;

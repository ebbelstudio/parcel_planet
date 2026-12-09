//! Queries that put the cities on the globe: where each city's origin lies
//! on the building grid, local points to the globe and back, and the ground
//! of the whole planet as tiles in levels of detail.

use crate::game::Game;
use crate::query::{QueryError, arg_i64, arg_u64};
use planet::globe::{MAX_LEVEL, biome_letter, tile_dirs};
use planet::site::ChartPos;
use planet::{UNIT, V3};
use serde_json::{Value, json};

/// A direction of length `UNIT` in millionths.
fn millionths(d: V3) -> [i64; 3] {
    d.map(|v| v * 1_000_000 / UNIT)
}

fn invalid(name: &str, message: &str) -> QueryError {
    QueryError::InvalidArgument {
        name: name.into(),
        message: message.into(),
    }
}

/// Convex hull of points, counter-clockwise from the lowest left one.
fn hull(mut pts: Vec<(i64, i64)>) -> Vec<(i64, i64)> {
    pts.sort_unstable();
    pts.dedup();
    if pts.len() < 3 {
        return pts;
    }
    let turn = |o: (i64, i64), a: (i64, i64), b: (i64, i64)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    let mut out: Vec<(i64, i64)> = Vec::with_capacity(pts.len() + 1);
    for pass in 0..2 {
        let start = out.len();
        let add = |p: (i64, i64), out: &mut Vec<(i64, i64)>| {
            while out.len() >= start + 2 && turn(out[out.len() - 2], out[out.len() - 1], p) <= 0 {
                out.pop();
            }
            out.push(p);
        };
        if pass == 0 {
            pts.iter().for_each(|&p| add(p, &mut out));
        } else {
            pts.iter().rev().for_each(|&p| add(p, &mut out));
        }
        out.pop();
    }
    out
}

impl Game {
    /// Where the chart of every city lies on the globe, and the ground the
    /// city covers on it.
    pub(crate) fn q_charts(&self) -> Value {
        let land = &self.land;
        let charts: Vec<Value> = self
            .state
            .cities
            .iter()
            .map(|c| {
                let i = c.id.index();
                let fine = &land.charts[i];
                let st = &self.state.streets[i];
                let mut built = vec![false; st.nodes.len()];
                for s in st.segments.iter().filter(|s| s.built) {
                    built[s.a as usize] = true;
                    built[s.b as usize] = true;
                }
                let at = |k: usize| (i64::from(st.nodes[k].x_dm), i64::from(st.nodes[k].y_dm));
                let reach = |keep: &dyn Fn(usize) -> bool| {
                    (0..st.nodes.len())
                        .filter(|&k| keep(k))
                        .map(|k| {
                            let (x, y) = at(k);
                            (x * x + y * y).isqrt()
                        })
                        .max()
                        .unwrap_or(0)
                };
                let outline = hull((0..st.nodes.len()).filter(|&k| built[k]).map(at).collect());
                let g = &land.grid;
                let origin = fine.chart.origin;
                let row = g.row_of(origin);
                let (south, north) = land.seam_rows(i as u8);
                json!({
                    "city": c.id,
                    "face": i,
                    "origin": {"x_dm": origin.x_dm, "y_dm": origin.y_dm},
                    "band": g.band_of_row(row).0,
                    "row": row,
                    "col": g.col_of(origin),
                    "rows_to_seam": {"south": south, "north": north},
                    "row_factor_ppm": g.row_factor_ppm(row),
                    "lat_udeg": g.lat_udeg(origin),
                    "lon_udeg": g.lon_udeg(origin),
                    "time_zone": g.time_zone(origin),
                    "point_mm": g.point_mm(origin, 0),
                    "half_m": fine.params.half_m,
                    "footprint": {
                        "radius_dm": reach(&|k| built[k]),
                        "planned_radius_dm": reach(&|_| true),
                        "outline": outline.iter().map(|p| [p.0, p.1]).collect::<Vec<_>>(),
                        "outline_grid": outline.iter().map(|p| {
                            let at = fine.chart.grid_pos(ChartPos {
                                x_dm: p.0 as i32,
                                y_dm: p.1 as i32,
                            });
                            [at.x_dm, at.y_dm]
                        }).collect::<Vec<_>>(),
                    },
                })
            })
            .collect();
        json!({
            "radius_m": land.grid.params().radius_m,
            "blend_m": land.blend_dm / 10,
            "charts": charts,
        })
    }

    /// A local point of a city on the globe, or a point of the globe as a
    /// local point of the city it belongs to, with the ground there.
    pub(crate) fn q_locate(&self, args: &Value) -> Result<Value, QueryError> {
        let land = &self.land;
        let g = &land.grid;
        let mut asked = None;
        let at = if args.get("city").is_some_and(|c| !c.is_null()) {
            let city = arg_u64(args, "city")?;
            let fine = land.charts.get(city as usize).ok_or(QueryError::NotFound {
                kind: "city",
                id: city,
            })?;
            let half = fine.params.half_m * 10;
            let coord = |name: &str| {
                let v = arg_i64(args, name)?;
                if v.abs() > half {
                    return Err(invalid(name, "outside the ground of the city"));
                }
                Ok(v as i32)
            };
            let p = ChartPos {
                x_dm: coord("x_dm")?,
                y_dm: coord("y_dm")?,
            };
            asked = Some((city as usize, p));
            fine.chart.grid_pos(p)
        } else {
            let pos = args
                .get("point_mm")
                .and_then(Value::as_array)
                .filter(|a| a.len() == 3)
                .and_then(|a| a.iter().map(Value::as_i64).collect::<Option<Vec<i64>>>())
                .ok_or_else(|| {
                    invalid(
                        "point_mm",
                        "city with x_dm and y_dm, or point_mm as [x, y, z]",
                    )
                })?;
            let limit = 4_000 * i64::from(g.params().radius_m);
            if pos.iter().all(|&v| v == 0) || pos.iter().any(|v| v.abs() > limit) {
                return Err(invalid(
                    "point_mm",
                    "a point within four radii of the centre, not the centre",
                ));
            }
            g.locate_mm([pos[0], pos[1], pos[2]])
        };
        let sea = g.point_mm(at, 0);
        let dir = planet::cube::normalize(sea);
        let mut near = Vec::new();
        let terrain = self.terrain();
        let (sample, ground) = match asked {
            Some(_) => terrain.dress_globe(land.ground_on(dir, asked, &mut near)),
            None => terrain.globe_sample(dir, &mut near),
        };
        let world = &land.world;
        let cell = ground.cell as usize;
        let country = match world.country[cell] {
            planet::generate::NO_COUNTRY => None,
            pc => self.planet_countries()[usize::from(pc)],
        };
        Ok(json!({
            "grid": {"x_dm": at.x_dm, "y_dm": at.y_dm},
            "dir": millionths(dir),
            "point_mm": sea,
            "surface_mm": g.point_mm(at, i64::from(sample.height_dm) * 100),
            "height_dm": sample.height_dm,
            "water_dm": sample.water_dm,
            "ground": sample.ground.as_str(),
            "biome": crate::land::biome_name(world.biome[cell]),
            "country": country,
            "chart": ground.chart.map(|(city, p, share)| json!({
                "city": self.state.cities[city].id,
                "x_dm": p.x_dm,
                "y_dm": p.y_dm,
                "inside": i64::from(p.x_dm.abs().max(p.y_dm.abs()))
                    <= land.charts[city].params.half_m * 10,
                "share_permille": share,
            })),
        }))
    }

    /// Ground of the planet on one tile of a cube face.
    pub(crate) fn q_tile(&self, args: &Value) -> Result<Value, QueryError> {
        let face = arg_u64(args, "face")?;
        if face >= 6 {
            return Err(invalid("face", "cube face 0 to 5"));
        }
        let level = arg_u64(args, "level")?;
        if level > u64::from(MAX_LEVEL) {
            return Err(invalid("level", &format!("0 to {MAX_LEVEL}")));
        }
        let level = level as u32;
        let tile = |name: &str| {
            let v = arg_u64(args, name)?;
            if v >= 1 << level {
                return Err(invalid(name, "0 to 2^level - 1"));
            }
            Ok(v as u32)
        };
        let (tx, ty) = (tile("x")?, tile("y")?);
        let n = match args.get("n") {
            None | Some(Value::Null) => 32,
            Some(_) => arg_u64(args, "n")?,
        };
        if !(2..=64).contains(&n) || !n.is_power_of_two() {
            return Err(invalid("n", "2, 4, 8, 16, 32 or 64 steps per tile edge"));
        }
        let n = n as u32;
        let dirs = tile_dirs(face as usize, level, tx, ty, n);
        let terrain = self.terrain();
        let world = &self.land.world;
        let mut near = Vec::new();
        let mut cities: Vec<u16> = Vec::new();
        let (mut heights, mut waters) = (Vec::new(), Vec::new());
        let (mut grounds, mut biomes) = (Vec::new(), Vec::new());
        for row in dirs.chunks((n + 1) as usize) {
            let (mut h, mut w) = (Vec::new(), Vec::new());
            let (mut g, mut b) = (String::new(), String::new());
            for &dir in row {
                let (sample, at) = terrain.globe_sample(dir, &mut near);
                h.push(sample.height_dm);
                w.push(sample.water_dm);
                g.push(sample.ground.letter());
                b.push(biome_letter(world.biome[at.cell as usize]));
                if let Some((city, _, _)) = at.chart {
                    let id = self.state.cities[city].id.0;
                    if !cities.contains(&id) {
                        cities.push(id);
                    }
                }
            }
            heights.push(h);
            waters.push(w);
            grounds.push(g);
            biomes.push(b);
        }
        cities.sort_unstable();
        let (normal, u, v) = planet::cube::face_axes(face as usize);
        let den = i64::from(n) << level;
        let from = |t: u32| 2 * i64::from(t) * i64::from(n) - den;
        let mut out = json!({
            "face": face, "level": level, "x": tx, "y": ty, "n": n,
            "radius_m": self.land.grid.params().radius_m,
            "axes": {"normal": normal, "u": u, "v": v},
            "span": {
                "u": [from(tx), from(tx + 1)],
                "v": [from(ty), from(ty + 1)],
                "of": den,
            },
            "height_dm": heights,
            "water_dm": waters,
            "ground": grounds,
            "biome": biomes,
            "cities": cities,
        });
        if args.get("dirs").and_then(Value::as_bool).unwrap_or(false) {
            out["dirs"] = json!(
                dirs.chunks((n + 1) as usize)
                    .map(|row| row.iter().map(|&d| millionths(d)).collect::<Vec<_>>())
                    .collect::<Vec<_>>()
            );
        }
        Ok(out)
    }
}

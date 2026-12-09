//! Queries on the global building grid (`grid.info`, `grid.cell`;
//! docs/konzepte/bauraster.md).

use crate::game::Game;
use crate::query::QueryError;
use grid::{GridPos, GridRect, PlanetGrid, RectProblem, Step};
use serde_json::{Value, json};

fn int(args: &Value, name: &str) -> Result<Option<i64>, QueryError> {
    match args.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_i64()
            .map(Some)
            .ok_or_else(|| QueryError::InvalidArgument {
                name: name.into(),
                message: "expected an integer".into(),
            }),
    }
}

fn i32_arg(args: &Value, name: &str) -> Result<Option<i32>, QueryError> {
    int(args, name)?
        .map(|v| {
            i32::try_from(v).map_err(|_| QueryError::InvalidArgument {
                name: name.into(),
                message: "out of range".into(),
            })
        })
        .transpose()
}

fn bad(name: &str, message: &str) -> QueryError {
    QueryError::InvalidArgument {
        name: name.into(),
        message: message.into(),
    }
}

/// A grid position from the arguments: `x_dm`/`y_dm`, `row`/`col`,
/// `lat_udeg`/`lon_udeg` or `point_mm` (a point in space).
fn position(g: &PlanetGrid, args: &Value) -> Result<GridPos, QueryError> {
    let dm = g.row_dm();
    let p = if let Some(y_dm) = i32_arg(args, "y_dm")? {
        GridPos {
            x_dm: i32_arg(args, "x_dm")?.unwrap_or(0),
            y_dm,
        }
    } else if let Some(row) = i32_arg(args, "row")? {
        let col = i32_arg(args, "col")?.unwrap_or(0);
        GridPos {
            x_dm: col
                .checked_mul(dm)
                .ok_or_else(|| bad("col", "out of range"))?,
            y_dm: row
                .checked_mul(dm)
                .ok_or_else(|| bad("row", "out of range"))?,
        }
    } else if let Some(lat) = int(args, "lat_udeg")? {
        g.at_udeg(lat, int(args, "lon_udeg")?.unwrap_or(0))
    } else if let Some(v) = args.get("point_mm").and_then(Value::as_array) {
        let c: Vec<i64> = v.iter().filter_map(Value::as_i64).collect();
        let [x, y, z] = <[i64; 3]>::try_from(c).map_err(|_| bad("point_mm", "three integers"))?;
        g.locate_mm([x, y, z])
    } else {
        return Err(bad(
            "y_dm",
            "give y_dm (and x_dm), row (and col), lat_udeg (and lon_udeg) or point_mm",
        ));
    };
    let (lo, hi) = g.rows();
    if !(lo..hi).contains(&g.row_of(p)) {
        return Err(bad("y_dm", "beyond a pole"));
    }
    Ok(g.wrap(p))
}

fn pos(p: GridPos) -> Value {
    json!({ "x_dm": p.x_dm, "y_dm": p.y_dm })
}

fn problem(r: Result<(), RectProblem>) -> Value {
    match r {
        Ok(()) => Value::Null,
        Err(RectProblem::Size) => json!("size"),
        Err(RectProblem::Seam(row)) => json!({ "seam": row }),
        Err(RectProblem::Ice) => json!("ice"),
        Err(RectProblem::OffPlanet) => json!("off_planet"),
    }
}

impl Game {
    pub(crate) fn q_grid_info(&self) -> Value {
        let g = &self.land.grid;
        let p = g.params();
        let bands: Vec<Value> = g
            .band_ids()
            .map(|id| {
                let b = g.band(id);
                let (lo, hi) = g.band_rows(id);
                let at = |row: i32| {
                    g.lat_udeg(GridPos {
                        x_dm: 0,
                        y_dm: row * g.row_dm(),
                    })
                };
                json!({
                    "band": id.0,
                    "rows": [lo, hi],
                    "lat_udeg": [at(lo), at(hi)],
                    "cols": b.cols,
                    // Cell width at the first and last row, per million of the module.
                    "factor_ppm": [g.row_factor_ppm(lo), g.row_factor_ppm(hi - 1)],
                    "ice": b.ice,
                })
            })
            .collect();
        json!({
            "radius_m": p.radius_m,
            "rows_per_quarter": p.rows_per_quarter,
            "module_m": p.module_m,
            "tolerance_permille": p.tolerance_permille,
            "col_multiple": p.col_multiple,
            "meridians": p.meridians,
            "seam_rows": p.seam_rows,
            "ice_row": p.ice_row,
            "steps_dm": Step::ALL.iter().map(|s| json!({ "step": s.as_str(), "dm": g.step_dm(*s) })).collect::<Vec<_>>(),
            "seams": g.seams(),
            "bands": bands,
        })
    }

    /// One position on the grid: band, cell, real size, seams, meridians,
    /// snapped points; with `w_dm` and `h_dm` also whether a rectangle
    /// there can be built on.
    pub(crate) fn q_grid_cell(&self, args: &Value) -> Result<Value, QueryError> {
        let g = &self.land.grid;
        let p = position(g, args)?;
        let row = g.row_of(p);
        let id = g.band_of_row(row);
        let (south, north) = g.rows_to_seams(row);
        let snapped: serde_json::Map<String, Value> = Step::ALL
            .iter()
            .map(|s| (s.as_str().to_string(), pos(g.snap(p, *s))))
            .collect();
        let factor = g.row_factor_ppm(row);
        let mut out = json!({
            "pos": pos(p),
            "row": row,
            "col": g.col_of(p),
            "band": id.0,
            "cols": g.band(id).cols,
            "buildable": g.buildable_row(row),
            "factor_ppm": factor,
            "cell_mm": [g.east_mm(row, i64::from(g.row_dm())), i64::from(g.params().module_m) * 1000],
            "rows_to_seam": { "south": south, "north": north },
            "lat_udeg": g.lat_udeg(p),
            "lon_udeg": g.lon_udeg(p),
            "time_zone": g.time_zone(p),
            "meridian": g.meridian_at(p),
            "point_mm": g.point_mm(p, 0),
            "snap": snapped,
        });
        if let (Some(w_dm), Some(h_dm)) = (i32_arg(args, "w_dm")?, i32_arg(args, "h_dm")?) {
            out["rect"] = problem(g.check_rect(GridRect { at: p, w_dm, h_dm }));
            out["rect_ok"] = json!(out["rect"].is_null());
        }
        Ok(out)
    }
}

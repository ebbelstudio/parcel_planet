//! Queries on blueprints (`blueprint.parcels`, `blueprint.from_lot`,
//! `blueprint.check`; docs/konzepte/bauraster.md, stage 7). The format lives
//! in the `blueprint` crate; this file ties it to lots, cities and parts.

use crate::game::Game;
use crate::query::QueryError;
use blueprint::{Area, Blueprint, PlaceProblem, Problem, TextError};
use grid::GridPos;
use protocol::{FirmId, LotRect};
use serde_json::{Value, json};

/// The most cells of all areas `blueprint.check` compares with the lots.
const MAX_CHECK_CELLS: u64 = 1 << 20;

fn invalid(name: &str, message: &str) -> QueryError {
    QueryError::InvalidArgument {
        name: name.into(),
        message: message.into(),
    }
}

fn int(args: &Value, name: &str) -> Result<i32, QueryError> {
    args.get(name)
        .and_then(Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .ok_or_else(|| invalid(name, "expected an integer"))
}

fn problem_json(p: &Problem) -> Value {
    serde_json::to_value(p).unwrap_or(Value::Null)
}

fn place_json(p: &PlaceProblem) -> Value {
    serde_json::to_value(p).unwrap_or(Value::Null)
}

impl Game {
    fn cell_m(&self) -> i32 {
        self.land.grid.row_dm() / 10
    }

    pub(crate) fn q_blueprint_parcels(&self) -> Value {
        let c = self.cell_m();
        json!({
            "cell_m": c,
            "parcels": self.content.standard_plots.values().map(|p| json!({
                "id": p.id, "name_key": p.name_key, "cols": p.cols, "rows": p.rows,
                "w_m": p.cols as i64 * i64::from(c), "h_m": p.rows as i64 * i64::from(c),
                "blueprint": Blueprint::parcel(&p.id, p.cols, p.rows, self.land.grid.cols_of_row(0)).to_text(),
            })).collect::<Vec<_>>(),
        })
    }

    /// Blueprints of a firm's bought lots (or of one with `lot`): one area
    /// per rectangle, anchored at the south-west corner of all of them.
    /// Parts follow once firms place them. Only the owner sees them.
    pub(crate) fn q_blueprint_lots(
        &self,
        viewer: Option<FirmId>,
        args: &Value,
    ) -> Result<Value, QueryError> {
        let firm = self.firm_arg(args)?;
        if viewer.is_some_and(|v| v != firm) {
            return Err(QueryError::NotVisible(viewer.map_or(0, |v| v.0)));
        }
        let only = args.get("lot").and_then(Value::as_u64);
        let name = args.get("name").and_then(Value::as_str).unwrap_or("lot");
        let lots: Vec<Value> = self
            .state
            .lots
            .iter()
            .filter(|l| l.owner == firm && only.is_none_or(|id| u64::from(l.id.0) == id))
            .map(|l| self.lot_blueprint(l, name))
            .collect();
        if let (Some(id), true) = (only, lots.is_empty()) {
            return Err(QueryError::NotFound { kind: "lot", id });
        }
        Ok(json!({ "firm": firm, "lots": lots }))
    }

    fn lot_blueprint(&self, lot: &crate::estate::Lot, name: &str) -> Value {
        let g = &self.land.grid;
        let c = self.cell_m();
        let origin = self.land.origin(lot.city.0 as u8);
        let x0 = lot.rects.iter().map(|r| r.x_m).min().unwrap_or(0);
        let y0 = lot.rects.iter().map(|r| r.y_m).min().unwrap_or(0);
        let areas: Vec<Area> = lot
            .rects
            .iter()
            .enumerate()
            .map(|(i, r)| Area {
                id: i as u16,
                parent: None,
                band_cols: g.cols_of_row(g.row_of(g.offset(origin, r.x_m * 10, r.y_m * 10))),
                at: ((r.x_m - x0) / c, (r.y_m - y0) / c),
                size: (r.w_m / c as u32, r.h_m / c as u32),
            })
            .collect();
        let anchor = g.offset(origin, x0 * 10, y0 * 10);
        let mut b = Blueprint {
            version: blueprint::VERSION,
            name: name.into(),
            anchor_row: None,
            areas,
            items: Vec::new(),
            shell: None,
            yards: Vec::new(),
            check: 0,
        };
        if !b.one_band() {
            b.anchor_row = Some(g.row_of(anchor));
        }
        b.check = b.checksum();
        json!({
            "lot": lot.id, "city": lot.city, "x_m": x0, "y_m": y0,
            "problems": b.problems(c).iter().map(problem_json).collect::<Vec<_>>(),
            "blueprint": b.to_text(),
        })
    }

    /// Check a blueprint at a place in a city: text, own rules, grid (seams,
    /// ice), parts and, with a firm, whether it lies on that firm's lots.
    pub(crate) fn q_blueprint_check(
        &self,
        viewer: Option<FirmId>,
        args: &Value,
    ) -> Result<Value, QueryError> {
        let c = self.cell_m();
        let text = args
            .get("blueprint")
            .and_then(Value::as_str)
            .ok_or_else(|| invalid("blueprint", "expected the blueprint text"))?;
        let city =
            args.get("city")
                .and_then(Value::as_u64)
                .filter(|&v| v < self.state.cities.len() as u64)
                .ok_or_else(|| invalid("city", "expected the id of a city"))? as usize;
        let (x_m, y_m) = (int(args, "x_m")?, int(args, "y_m")?);
        let rot = args.get("rot").and_then(Value::as_u64).unwrap_or(0);
        if rot > 3 {
            return Err(invalid("rot", "quarter turns 0 to 3"));
        }
        let mirror = args.get("mirror").and_then(Value::as_bool).unwrap_or(false);
        let firm = match (viewer, args.get("firm").and_then(Value::as_u64)) {
            (Some(v), _) => Some(v),
            (None, Some(f)) => Some(self.existing_firm(f)?),
            (None, None) => None,
        };
        let b = match Blueprint::from_text(text, c) {
            Ok(b) => b,
            Err(e) => {
                let (kind, problems) = match e {
                    TextError::Syntax(_) => ("syntax", Vec::new()),
                    TextError::Checksum { .. } => ("checksum", Vec::new()),
                    TextError::Invalid(p) => ("invalid", p),
                };
                return Ok(json!({
                    "ok": false, "text": kind,
                    "problems": problems.iter().map(problem_json).collect::<Vec<_>>(),
                }));
            }
        };
        let Some(b) = b.turned(rot as u8, mirror, c) else {
            return Ok(json!({ "ok": false, "text": "ok", "turn": "multi_band" }));
        };
        let g = &self.land.grid;
        let origin = self.land.origin(city as u8);
        let at = g.offset(origin, x_m * 10, y_m * 10);
        let placed = b.place(g, at);
        let (dx, dy) = g.delta(origin, placed.anchor);
        let (ax, ay) = (dx / 10, dy / 10);
        // Parts: known and of their size.
        let mut parts = Vec::new();
        for (i, it) in b.items.iter().enumerate() {
            let known = self
                .content
                .grid_parts
                .values()
                .find(|p| p.id.as_str() == it.kind);
            let problem = match known {
                None => Some("unknown"),
                Some(p) if p.size_cells != it.size_m => Some("size"),
                Some(_) => None,
            };
            if let Some(problem) = problem {
                parts.push(json!({ "item": i, "kind": it.kind, "problem": problem }));
            }
        }
        // Lots: every cell of every area on a lot of the firm in this city.
        let mut off_lot = 0u64;
        if let Some(f) = firm {
            let cells: u64 = b
                .areas
                .iter()
                .map(|a| u64::from(a.size.0) * u64::from(a.size.1))
                .sum();
            if cells > MAX_CHECK_CELLS {
                return Err(invalid("blueprint", "too large to check against lots"));
            }
            let rects: Vec<&LotRect> = self
                .state
                .lots
                .iter()
                .filter(|l| l.owner == f && usize::from(l.city.0) == city)
                .flat_map(|l| l.rects.iter())
                .collect();
            for a in &b.areas {
                for cy in 0..a.size.1 as i32 {
                    for cx in 0..a.size.0 as i32 {
                        let (x, y) = (ax + (a.at.0 + cx) * c, ay + (a.at.1 + cy) * c);
                        let on = rects.iter().any(|r| {
                            x >= r.x_m
                                && y >= r.y_m
                                && x + c <= r.x_m + r.w_m as i32
                                && y + c <= r.y_m + r.h_m as i32
                        });
                        off_lot += u64::from(!on);
                    }
                }
            }
        }
        let ok = placed.ok() && parts.is_empty() && off_lot == 0;
        let rect = |r: &grid::GridRect| {
            let p: GridPos = r.at;
            json!({ "x_dm": p.x_dm, "y_dm": p.y_dm, "w_dm": r.w_dm, "h_dm": r.h_dm })
        };
        Ok(json!({
            "ok": ok,
            "text": "ok",
            "name": b.name,
            "anchor": { "x_m": ax, "y_m": ay, "x_dm": placed.anchor.x_dm, "y_dm": placed.anchor.y_dm },
            "grid": placed.problems.iter().map(place_json).collect::<Vec<_>>(),
            "parts": parts,
            "firm": firm,
            "cells_off_lot": off_lot,
            "areas": placed.areas.iter().map(rect).collect::<Vec<_>>(),
            "items": placed.items.iter().map(rect).collect::<Vec<_>>(),
        }))
    }
}

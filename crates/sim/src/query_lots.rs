//! Queries of the lot tool: `lot.preview` and `firm.lots`.

use crate::estate::{self, Survey};
use crate::game::Game;
use crate::query::QueryError;
use protocol::{CityId, Command, FirmId, LotFrame, LotRect};
use serde_json::{Value, json};

fn invalid(name: &str, message: &str) -> QueryError {
    QueryError::InvalidArgument {
        name: name.into(),
        message: message.into(),
    }
}

/// Most drags a preview takes: one more than a lot may have, so the
/// answer can still say the shape is wrong.
const MAX_DRAGS: usize = 32;

fn rect_json(frame: &LotFrame, r: &LotRect) -> Value {
    let c = estate::corners(frame, r);
    json!({
        "u_m": r.u_m, "v_m": r.v_m, "len_m": r.len_m, "wid_m": r.wid_m,
        "corners_dm": c.iter().map(|p| [p.0, p.1]).collect::<Vec<_>>(),
    })
}

fn survey_json(s: &Survey) -> Value {
    json!({
        "ok": s.ok(),
        "area_m2": s.area_m2,
        "country": s.country,
        "price_cents": s.ground_cents,
        "levelling_cents": s.levelling_cents,
        "rise_dm": s.rise_dm,
        "road_m": s.road_m,
        "shore_m": s.shore_m,
        "problem_count": s.problem_count,
        "problems": s.spots.iter().map(|p| json!({
            "kind": p.problem, "x_dm": p.at.0, "y_dm": p.at.1,
        })).collect::<Vec<_>>(),
        "sites": s.sites.iter().map(|f| json!({
            "site": f.site, "name_key": f.name_key, "ok": f.missing.is_empty(), "missing": f.missing,
        })).collect::<Vec<_>>(),
    })
}

impl Game {
    pub(crate) fn q_lot_preview(
        &self,
        viewer: Option<FirmId>,
        args: &Value,
    ) -> Result<Value, QueryError> {
        let firm = match viewer {
            Some(v) => v,
            None => self.existing_firm(
                args.get("firm")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| invalid("firm", "expected a firm id or a viewer"))?,
            )?,
        };
        let city = args
            .get("city")
            .and_then(Value::as_u64)
            .filter(|&c| c < self.state.cities.len() as u64)
            .ok_or_else(|| invalid("city", "expected the id of a city"))? as usize;
        let drags = args
            .get("drags")
            .and_then(Value::as_array)
            .filter(|d| !d.is_empty() && d.len() <= MAX_DRAGS)
            .ok_or_else(|| invalid("drags", "expected 1 to 32 drags [x0, y0, x1, y1] in whole metres"))?
            .iter()
            .map(|d| {
                let v: Vec<i64> = d
                    .as_array()
                    .map(|a| a.iter().filter_map(Value::as_i64).collect())
                    .unwrap_or_default();
                match v[..] {
                    [x0, y0, x1, y1] => Ok(((x0, y0), (x1, y1))),
                    _ => Err(invalid("drags", "each drag is [x0, y0, x1, y1] in metres")),
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        let turn = args.get("turn").and_then(Value::as_i64).unwrap_or(0);
        let fine = args.get("fine").and_then(Value::as_bool).unwrap_or(false);
        let deg = args.get("deg").and_then(Value::as_i64);
        let (frame, rects) = self.lot_layout(city, &drags, turn, deg, fine);
        let survey = self.survey_lot(firm, city, &frame, &rects);
        let command = Command::LotBuy {
            city: CityId(city as u16),
            frame,
            rects: rects.clone(),
        };
        let mut out = survey_json(&survey);
        out["firm"] = json!(firm);
        out["city"] = json!(city);
        out["frame"] = json!(frame);
        out["rects"] = json!(rects.iter().map(|r| rect_json(&frame, r)).collect::<Vec<_>>());
        out["command"] = json!(command);
        Ok(out)
    }

    pub(crate) fn q_firm_lots(&self, firm: FirmId) -> Value {
        let lots: Vec<Value> = self
            .state
            .lots
            .iter()
            .filter(|l| l.owner == firm)
            .map(|l| {
                json!({
                    "lot": l.id, "city": l.city, "country": l.country, "frame": l.frame,
                    "rects": l.rects.iter().map(|r| rect_json(&l.frame, r)).collect::<Vec<_>>(),
                    "area_m2": l.area_m2, "price_cents": l.price.0, "bought_tick": l.bought,
                })
            })
            .collect();
        json!({"firm": firm, "lots": lots})
    }
}

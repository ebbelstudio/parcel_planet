//! What a build session costs: the draft compared with the state before the
//! session (decisions 82, 84, 85 in `docs/specs/sendungskette-abnahme/rueckfragen.md`).
//!
//! - Walls cost their face (real length, a diagonal step is 1.414 m, times
//!   the floor height) at the wall kind's price per m². A higher floor pays
//!   the extra face of its walls that stood before; a lower floor gives
//!   nothing back.
//! - A room pays its area at the price of its kind. A room that keeps its
//!   kind pays only for area it gained; a new kind pays the full area.
//! - Openings pay their width at the opening kind's price per metre.
//! - Parts pay their price when new; parts that stood before the session
//!   give back a share of it when removed (`balance/build.ron`).
//! - Yards pay their area or, for fences and barriers, their length.
//! - Inside the session everything is a draft: undoing an action brings
//!   the cost back to where it was. What stood before the session gives
//!   nothing back when it is torn down.
//!
//! All sums in whole hundredths: faces in cm², areas in half m², prices
//! applied once per kind, so the same building costs the same whichever way
//! it was drawn within one session.

use super::model::BuiltSite;
use buildkit::DIAGONAL_STEP_MM;
use content::ContentSet;
use protocol::{Cents, GridPartId};
use std::collections::BTreeMap;

/// One unit step of a wall: floor, its two raster ends (sorted).
type Step = (u8, (i32, i32), (i32, i32));

/// Unit steps of all walls with kind, length in mm and height in dm.
fn steps(site: &BuiltSite) -> BTreeMap<Step, (&str, u64, u64)> {
    let mut out = BTreeMap::new();
    for (f, fd) in site.shell.floors.iter().enumerate() {
        for w in &fd.walls {
            let (dx, dy) = ((w.b.0 - w.a.0).signum(), (w.b.1 - w.a.1).signum());
            let n = (w.b.0 - w.a.0).abs().max((w.b.1 - w.a.1).abs());
            let len = if dx != 0 && dy != 0 { DIAGONAL_STEP_MM } else { 1000 };
            let mut p = w.a;
            for _ in 0..n {
                let q = (p.0 + dx, p.1 + dy);
                let key = (f as u8, p.min(q), p.max(q));
                out.insert(key, (w.kind.as_str(), len, u64::from(fd.height_dm)));
                p = q;
            }
        }
    }
    out
}

/// Cost of `now` over `base` (`None`: the site is new in this session).
pub fn draft_cost(content: &ContentSet, base: Option<&BuiltSite>, now: &BuiltSite) -> Cents {
    let b = &content.building;
    let base_steps = base.map(steps).unwrap_or_default();
    // wall faces in cm² per wall kind
    let mut faces: BTreeMap<&str, u64> = BTreeMap::new();
    for (key, (kind, len, h)) in steps(now) {
        let paid = match base_steps.get(&key) {
            Some((k, _, bh)) if *k == kind => *bh,
            _ => 0,
        };
        *faces.entry(kind).or_default() += len * h.saturating_sub(paid);
    }
    let mut total: i64 = 0;
    for (kind, face) in faces {
        let price = b.walls.get(kind).map_or(0, |w| w.cost_cents_per_m2);
        total += face as i64 * price / 10_000;
    }

    // room areas in half m² per room kind
    let base_rooms = base.map(|s| room_kinds(content, s)).unwrap_or_default();
    let mut areas: BTreeMap<String, u64> = BTreeMap::new();
    for (local, (kind, area)) in room_kinds(content, now) {
        let Some(kind) = kind else { continue };
        let paid = match base_rooms.get(&local) {
            Some((Some(k), a)) if *k == kind => *a,
            _ => 0,
        };
        *areas.entry(kind).or_default() += area.saturating_sub(paid);
    }
    for (kind, half) in areas {
        let price = b.rooms.get(&kind).map_or(0, |r| r.cost_cents_per_m2);
        total += half as i64 * price / 2;
    }

    // openings: new ones pay their width
    let no_openings = Vec::new();
    let base_open = base.map_or(&no_openings, |s| &s.shell.openings);
    for o in &now.shell.openings {
        let old = base_open
            .iter()
            .any(|p| p.kind == o.kind && p.floor == o.floor && p.a == o.a && p.b == o.b);
        if !old {
            let width = ((o.b.0 - o.a.0) + (o.b.1 - o.a.1)).unsigned_abs() as i64;
            let price = b.openings.get(&o.kind).map_or(0, |k| k.cost_cents_per_m);
            total += width * price;
        }
    }

    total += part_cost(content, base, now);
    total += yard_cost(content, base, now);
    Cents(total)
}

/// Parts: a part new in the session pays its price; a part that stood
/// before and is gone gives back `part_refund_permille` of its price
/// (decision 85). Moving and turning are free.
fn part_cost(content: &ContentSet, base: Option<&BuiltSite>, now: &BuiltSite) -> i64 {
    let price = |kind: &str| {
        GridPartId::new(kind)
            .ok()
            .and_then(|id| content.grid_parts.get(&id))
            .map_or(0, |p| p.price_cents)
    };
    let same = |a: &buildkit::Part, b: Option<&buildkit::Part>| b.is_some_and(|b| b.kind == a.kind);
    let mut total = 0;
    for p in now.parts.iter() {
        if !same(p, base.and_then(|s| s.parts.get(p.id))) {
            total += price(&p.kind);
        }
    }
    let refund = i64::from(content.chain.build.balance.part_refund_permille);
    for p in base.into_iter().flat_map(|s| s.parts.iter()) {
        if !same(p, now.parts.get(p.id)) {
            total -= price(&p.kind) * refund / 1000;
        }
    }
    total
}

/// Kind and area (half m²) of every room, by its id inside the shell.
fn room_kinds(content: &ContentSet, site: &BuiltSite) -> BTreeMap<u32, (Option<String>, u64)> {
    site.shell(&content.build_kit())
        .rooms()
        .map(|r| (r.id.0, (r.kind.clone(), r.area_half_m2)))
        .collect()
}

/// Yards: a new area pays its m², a new line its long side in metres.
/// Removing what stood before gives nothing back (decision 85).
fn yard_cost(content: &ContentSet, base: Option<&BuiltSite>, now: &BuiltSite) -> i64 {
    use content::chain::blueprints::YardShape;
    let mut total = 0;
    for (id, y) in &now.yards {
        if base.and_then(|s| s.yards.get(id)).is_some_and(|b| b == y) {
            continue;
        }
        let Some(d) = content.chain.build.yards.get(&y.kind) else { continue };
        let (w, h) = (i64::from(y.rect.w), i64::from(y.rect.h));
        total += match d.shape {
            YardShape::Area => w * h * d.cost_cents_per_m2,
            YardShape::Line => w.max(h) * d.cost_cents_per_m,
        };
    }
    total
}

//! Loading and checking the data of free building.

use super::{Ctx, is_valid_text_key};
use crate::ContentSet;
use crate::building::{BuildData, BuildRules, WallCatalog};
use protocol::ids::is_valid_content_id;

pub(super) fn read(ctx: &mut Ctx<'_>) -> BuildData {
    let rooms = ctx.read_entries("content/rooms");
    let rooms = ctx.index("room_kind", rooms, |r: &crate::building::RoomKindDef| r.id.clone());
    let (walls, openings) = match ctx.read_single::<WallCatalog>("content/walls/walls.ron") {
        Some((c, src)) => {
            let w = c.walls.into_iter().map(|w| (w, src)).collect();
            let o = c.openings.into_iter().map(|o| (o, src)).collect();
            (
                ctx.index("wall_kind", w, |w: &crate::building::WallKindDef| w.id.clone()),
                ctx.index("opening_kind", o, |o: &crate::building::OpeningKindDef| o.id.clone()),
            )
        }
        None => Default::default(),
    };
    let rules = ctx
        .read_single::<BuildRules>("content/walls/rules.ron")
        .map(|(r, _)| r)
        .unwrap_or_default();
    BuildData {
        rooms,
        walls,
        openings,
        rules,
    }
}

pub(super) fn validate(ctx: &mut Ctx<'_>, c: &ContentSet) {
    let b = &c.building;
    for r in b.rooms.values() {
        let id = r.id.as_str();
        if !is_valid_text_key(&r.name_key) {
            ctx.entry_error("room_kind", id, "name_key", "text key must use a-z, 0-9 and - only");
        }
        if !is_valid_content_id(&r.style) {
            ctx.entry_error("room_kind", id, "style", "style must use a-z, 0-9 and _ only");
        }
        if r.cost_cents_per_m2 <= 0 {
            ctx.entry_error("room_kind", id, "cost_cents_per_m2", "must be greater than 0");
        }
        for p in &r.allowed_parts {
            if !c.grid_parts.contains_key(p) {
                ctx.entry_error("room_kind", id, "allowed_parts", format!("unknown grid part {p}"));
            }
        }
    }
    for w in b.walls.values() {
        if !is_valid_text_key(&w.name_key) {
            ctx.entry_error("wall_kind", &w.id, "name_key", "text key must use a-z, 0-9 and - only");
        }
        if w.cost_cents_per_m2 <= 0 {
            ctx.entry_error("wall_kind", &w.id, "cost_cents_per_m2", "must be greater than 0");
        }
    }
    for o in b.openings.values() {
        let id = o.id.as_str();
        if !is_valid_text_key(&o.name_key) {
            ctx.entry_error("opening_kind", id, "name_key", "text key must use a-z, 0-9 and - only");
        }
        if o.cost_cents_per_m <= 0 {
            ctx.entry_error("opening_kind", id, "cost_cents_per_m", "must be greater than 0");
        }
        if o.width_m == 0 {
            ctx.entry_error("opening_kind", id, "width_m", "must be at least 1");
        }
        if o.needs_dock && o.dock_depth_m == 0 {
            ctx.entry_error("opening_kind", id, "dock_depth_m", "a gate with a dock needs its depth");
        }
        if o.see_through && (o.walkable || o.drivable) {
            ctx.entry_error("opening_kind", id, "see_through", "windows are neither walked nor driven through");
        }
    }
    if b.walls.is_empty() {
        ctx.entry_error("wall_kind", "walls", "walls", "needs at least one wall kind");
    }
    let r = &b.rules;
    let mut err = |field: &str, msg: &str| ctx.entry_error("build_rules", "rules", field, msg);
    if r.raster_m != 1 {
        err("raster_m", "free building knows only a 1 m raster");
    }
    if r.max_floors == 0 {
        err("max_floors", "needs at least one floor");
    }
    if r.floor_height_step_m == 0
        || r.min_floor_height_m == 0
        || r.min_floor_height_m > r.default_floor_height_m
        || r.default_floor_height_m > r.max_floor_height_m
        || !(r.default_floor_height_m - r.min_floor_height_m).is_multiple_of(r.floor_height_step_m.max(1))
    {
        err(
            "default_floor_height_m",
            "needs 0 < min <= default <= max and the default on a step",
        );
    }
    if r.level_height_dm == 0 {
        err("level_height_dm", "must be greater than 0");
    }
}

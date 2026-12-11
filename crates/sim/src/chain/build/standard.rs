//! The standard blueprints of `content/blueprints/` as buildings: hull,
//! parts and yards, built in code so they always fit the current data.
//! Their text lies in `content/blueprints/plans/<id>.ron`; the test
//! `standard_plans_match_their_files` compares both and writes the files
//! again with `PP_WRITE_PLANS=1`.
//!
//! The site's south edge (y = 0) faces the street: yards lie there, the
//! building behind them, its doors in its south wall.

use super::autofit;
use super::model::{BuiltSite, Ids, YardItem};
use buildkit::{Cell, Kit, PartSize, Place, Rect, Shell};
use content::ContentSet;
use protocol::{CityId, FirmId, GridPartId, YardId, YardKindId};
use std::collections::BTreeMap;

/// A building under construction in code; every step must fit.
struct Plan<'a> {
    content: &'a ContentSet,
    kit: &'a Kit,
    shell: Shell,
    site: BuiltSite,
}

impl<'a> Plan<'a> {
    fn new(content: &'a ContentSet, kit: &'a Kit, w: i32, d: i32) -> Self {
        let shell = Shell::new(kit, vec![Rect::new(0, 0, w, d)]);
        let site = BuiltSite {
            firm: FirmId(0),
            city: CityId(0),
            lot: None,
            origin: (0, 0),
            shell: shell.to_data(),
            walls: BTreeMap::new(),
            rooms: BTreeMap::new(),
            openings: BTreeMap::new(),
            parts: buildkit::Parts::new(),
            yards: BTreeMap::new(),
        };
        Plan { content, kit, shell, site }
    }

    fn floor_height(mut self, m: u16) -> Self {
        self.shell.set_floor_height(self.kit, 0, m * 10).expect("floor height");
        self
    }

    /// Four exterior walls around a rectangle, the room given its kind.
    fn room(mut self, (x, y, w, d): (i32, i32, i32, i32), kind: &str) -> Self {
        let c = [(x, y), (x + w, y), (x + w, y + d), (x, y + d)];
        for i in 0..4 {
            self.shell.add_wall(self.kit, 0, c[i], c[(i + 1) % 4], "exterior").expect("wall");
        }
        let seed = (i64::from(2 * x + w) * 32, i64::from(2 * y + d) * 32);
        let Place::Room(id) = self.shell.place_at_seed(0, seed) else { panic!("room at {seed:?}") };
        self.shell.set_room_kind(self.kit, id, Some(kind)).expect("room kind");
        self
    }

    /// An opening in the wall from `a` to `b`, `at` metres from `a`.
    fn opening(mut self, a: (i32, i32), b: (i32, i32), at: u32, kind: &str) -> Self {
        self.shell.add_opening(self.kit, 0, (a, b), at, kind).expect("opening");
        self
    }

    fn part(mut self, kind: &str, at: (i32, i32), turns: u8) -> Self {
        let def = &self.content.grid_parts[&GridPartId::new(kind).expect("part id")];
        let size = PartSize { w: def.size_cells.0 as u16, d: def.size_cells.1 as u16, levels: def.levels as u8 };
        let cell = Cell { floor: 0, level: 0, at };
        self.site.parts.place(&self.shell, self.kit, kind, cell, turns, size).unwrap_or_else(|e| panic!("{kind} at {at:?}: {e:?}"));
        self
    }

    fn yard(mut self, kind: &str, (x, y, w, h): (i32, i32, i32, i32)) -> Self {
        let id = YardId(self.site.yards.len() as u32);
        let item = YardItem { kind: YardKindId::new(kind).expect("yard id"), rect: Rect::new(x, y, w, h) };
        self.site.yards.insert(id, item);
        self
    }

    /// Counters and shelves in the counter room, as `site.auto_fit` does.
    fn auto_fit(mut self) -> Self {
        self.store();
        let room = autofit::pick_room(&self.shell, None).expect("a room");
        autofit::fit(self.content, self.kit, &mut self.site, room).expect("fits");
        self
    }

    fn store(&mut self) {
        let parts = std::mem::take(&mut self.site.parts);
        self.site.store(&self.shell, &mut Ids::default());
        self.site.parts = parts;
    }

    fn done(mut self) -> BuiltSite {
        self.store();
        self.site
    }
}

/// The building of a standard blueprint, or `None` for an unknown id.
pub fn build(content: &ContentSet, kit: &Kit, id: &str) -> Option<BuiltSite> {
    let p = |w, d| Plan::new(content, kit, w, d);
    let site = match id {
        // A small shop: one counter room with its door to the street.
        "post_shop" => p(8, 6).room((0, 0, 8, 6), "counter_room").opening((0, 0), (8, 0), 3, "door").auto_fit().done(),
        "post_office" => p(16, 12)
            .room((0, 0, 16, 12), "counter_room")
            .opening((0, 0), (16, 0), 7, "door")
            .opening((0, 0), (16, 0), 2, "shop_window")
            .opening((0, 0), (16, 0), 11, "shop_window")
            .auto_fit()
            .done(),
        // Depot: store at the back, parking for the vans in front.
        "state_post_small" => {
            let mut p = p(24, 16).room((0, 6, 24, 10), "storage").opening((0, 6), (24, 6), 10, "roller_door");
            for x in [2, 5, 8, 14, 17, 20] {
                p = p.part("shelf", (x, 14), 0);
            }
            p.yard("parking", (0, 0, 24, 6)).done()
        }
        // Sorting depot: unloading, scanner and one high sorter in a hall.
        "state_post_medium" => p(48, 32)
            .room((0, 8, 48, 24), "hall")
            .floor_height(6)
            .opening((0, 8), (48, 8), 2, "roller_door")
            .opening((0, 8), (48, 8), 40, "roller_door")
            .part("telescopic_unloader", (3, 10), 0)
            .part("belt_straight", (3, 14), 0)
            .part("scanner_basic", (3, 15), 0)
            .part("chute_sorter", (12, 12), 0)
            .part("shelf", (40, 29), 0)
            .part("shelf", (43, 29), 0)
            .yard("parking", (0, 0, 48, 8))
            .done(),
        "state_post_large" => p(96, 64)
            .room((0, 16, 96, 48), "hall")
            .floor_height(6)
            .opening((0, 16), (96, 16), 2, "roller_door")
            .opening((0, 16), (96, 16), 8, "roller_door")
            .opening((0, 16), (96, 16), 88, "roller_door")
            .part("telescopic_unloader", (3, 18), 0)
            .part("telescopic_unloader", (9, 18), 0)
            .part("scanner_tunnel", (5, 24), 0)
            .part("chute_sorter", (20, 20), 0)
            .part("chute_sorter", (30, 20), 0)
            .part("chute_sorter", (40, 20), 0)
            .part("manual_check", (5, 30), 0)
            .yard("parking", (0, 0, 96, 16))
            .done(),
        // Freight terminal: container area to the street, store behind it.
        "terminal" => p(96, 64)
            .room((0, 40, 96, 24), "hall")
            .opening((0, 40), (96, 40), 4, "roller_door")
            .opening((0, 40), (96, 40), 88, "roller_door")
            .yard("container_area", (0, 0, 96, 40))
            .done(),
        // Exchange office abroad: counters to the street, containers beside.
        "foreign_post_office" => p(32, 24)
            .room((0, 8, 32, 16), "counter_room")
            .opening((0, 8), (32, 8), 15, "door")
            .auto_fit()
            .yard("container_area", (0, 0, 32, 8))
            .done(),
        _ => return None,
    };
    Some(site)
}

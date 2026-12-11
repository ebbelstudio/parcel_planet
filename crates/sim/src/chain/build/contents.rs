//! What stands in a built site, counted for the roles of track B
//! (`site::Contents`, table "Rollen aus dem Inhalt"). Counted again after
//! every change; never stored here.

use super::model::BuiltSite;
use buildkit::{Kit, Place};
use content::chain::blueprints::YardUse;
use content::{ContentSet, GridRole};
use protocol::GridPartId;

/// The same fields as `site::Contents` of track B, without the delivery
/// vehicles (they come from the fleet).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub counters: u16,
    pub customer_door: bool,
    pub store_cells: u32,
    pub lockers: u16,
    pub mailboxes: u16,
    pub unload: bool,
    pub scanner: bool,
    pub targets: u16,
    pub loading: bool,
    pub transshipment: bool,
    pub fleet: bool,
    pub letter_line: bool,
}

fn add16(a: &mut u16, n: u32) {
    *a = a.saturating_add(n.min(u32::from(u16::MAX)) as u16);
}

/// Counts parts, doors and yards of a site.
pub fn tally(content: &ContentSet, kit: &Kit, site: &BuiltSite) -> Tally {
    let shell = site.shell(kit);
    let mut t = Tally::default();
    let (mut parking, mut vehicle_service) = (false, false);
    let mut counter_rooms = Vec::new();
    for p in site.parts.iter() {
        let Some(def) = GridPartId::new(p.kind.as_str()).ok().and_then(|id| content.grid_parts.get(&id)) else {
            continue;
        };
        match def.role {
            GridRole::Counter => {
                add16(&mut t.counters, 1);
                let r = p.rect();
                if let Place::Room(id) = shell.place_at(p.cell.floor, (r.x * 10 + r.w * 5, r.y * 10 + r.h * 5)) {
                    counter_rooms.push((p.cell.floor, id));
                }
            }
            // TODO(spur B): store cells per shelf once the field is in the data.
            GridRole::Shelf => t.store_cells = t.store_cells.saturating_add(1),
            GridRole::LockerModule => add16(&mut t.lockers, 1),
            GridRole::Mailbox => add16(&mut t.mailboxes, 1),
            GridRole::Unload => t.unload = true,
            GridRole::Scanner => t.scanner = true,
            GridRole::ChuteSorter | GridRole::LetterSorter => add16(&mut t.targets, def.chutes),
            GridRole::LetterLine => t.letter_line = true,
            GridRole::QuayCrane | GridRole::GantryCrane | GridRole::ContainerLoader => t.transshipment = true,
            GridRole::FuelPump | GridRole::Charger | GridRole::ServiceBay => vehicle_service = true,
            _ => {}
        }
    }
    for y in site.yards.values() {
        let Some(def) = content.chain.build.yards.get(&y.kind) else { continue };
        match def.purpose {
            YardUse::Parking => parking = true,
            YardUse::ContainerSpot | YardUse::RailSiding => t.transshipment = true,
            _ => {}
        }
    }
    // A loading gate, or a parking space for loading at the door.
    let gate = shell.openings().any(|o| kit.opening(&o.kind).is_some_and(|k| k.needs_dock));
    t.loading = gate || parking;
    // Decision 88: a parking space and one of pump, charger, service bay.
    t.fleet = parking && vehicle_service;
    // A walkable door from outside into a room with a counter.
    t.customer_door = counter_rooms.iter().any(|&(floor, room)| {
        shell.connections(kit, floor).iter().any(|c| {
            let walk = shell.opening(c.opening).and_then(|o| kit.opening(&o.kind)).is_some_and(|k| k.walkable);
            walk && ((c.a == Place::Outside && c.b == Place::Room(room)) || (c.b == Place::Outside && c.a == Place::Room(room)))
        })
    });
    // A rented shop: its door is the shop door (K-77).
    if shell.locked() && t.counters > 0 {
        t.customer_door = true;
    }
    t
}

impl Tally {
    /// As the contents of track B's register; the delivery vehicles come
    /// from the fleet and are left at zero here.
    pub fn into_contents(self) -> crate::chain::site::Contents {
        crate::chain::site::Contents {
            counters: self.counters,
            customer_door: self.customer_door,
            store_cells: self.store_cells,
            lockers: self.lockers,
            mailboxes: self.mailboxes,
            unload: self.unload,
            scanner: self.scanner,
            targets: self.targets,
            loading: self.loading,
            delivery_vehicles: 0,
            transshipment: self.transshipment,
            fleet: self.fleet,
            letter_line: self.letter_line,
        }
    }
}

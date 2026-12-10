//! J-59 to J-77: the check of a shell.

use crate::common::*;
use buildkit::*;
use serde::Deserialize;

const SOUTH: (Pt, Pt) = ((0, 0), (6, 0));
const EAST: (Pt, Pt) = ((6, 0), (6, 4));

fn check(s: &Shell, input: &CheckInput) -> Vec<ProblemCode> {
    codes(&s.check(&kit(), input))
}

fn none() -> CheckInput {
    CheckInput::default()
}

fn spot(floor: u8, at: PtDm) -> CheckInput {
    CheckInput {
        spots: vec![Spot { floor, at }],
        ..CheckInput::default()
    }
}

#[test]
fn j59_room_without_door() {
    let mut s = build(&g1());
    let p = s.check(&kit(), &none());
    assert_eq!(codes(&p), vec![ProblemCode::RoomWithoutDoor]);
    assert_eq!(p[0].room, Some(s.rooms().next().unwrap().id));
    s.add_opening(&kit(), 0, SOUTH, 2, "door").unwrap();
    assert!(check(&s, &none()).is_empty());
}

#[test]
fn j60_windows_are_no_doors() {
    let mut s = build(&g1());
    s.add_opening(&kit(), 0, SOUTH, 0, "window").unwrap();
    s.add_opening(&kit(), 0, SOUTH, 3, "shop_window").unwrap();
    assert_eq!(check(&s, &none()), vec![ProblemCode::RoomWithoutDoor]);
    let mut s = build(&g1());
    s.add_opening(&kit(), 0, EAST, 0, "roller_door").unwrap();
    assert!(check(&s, &none()).is_empty());
}

#[test]
fn j61_room_in_room_reached_only_through_the_hall() {
    let mut s = build(&g6());
    s.add_opening(&kit(), 0, ((3, 3), (6, 3)), 1, "door").unwrap();
    assert!(check(&s, &none()).is_empty());
    assert_eq!(check(&s, &spot(0, (45, 40))), vec![ProblemCode::SpotUnreachable]);
    s.add_opening(&kit(), 0, ((0, 0), (10, 0)), 1, "door").unwrap();
    assert!(check(&s, &spot(0, (45, 40))).is_empty());
}

#[test]
fn j62_closed_partition() {
    let mut s = build(&g7());
    s.add_opening(&kit(), 0, SOUTH, 1, "door").unwrap();
    let mut got = check(&s, &spot(0, (45, 20)));
    got.sort();
    assert_eq!(got, vec![ProblemCode::RoomWithoutDoor, ProblemCode::SpotUnreachable]);
    s.add_opening(&kit(), 0, ((3, 0), (3, 4)), 1, "door").unwrap();
    assert!(check(&s, &spot(0, (45, 20))).is_empty());
}

#[test]
fn j63_stairs() {
    let mut s = g9();
    s.add_opening(&kit(), 0, SOUTH, 2, "door").unwrap();
    s.add_wall(&kit(), 1, (3, 0), (3, 4), "interior").unwrap();
    s.add_opening(&kit(), 1, ((3, 0), (3, 4)), 1, "door").unwrap();
    let mut input = spot(1, (20, 20));
    assert_eq!(check(&s, &input), vec![ProblemCode::SpotUnreachable]);
    input.links.push(Link { at: (15, 30), from: 0, to: 1 });
    assert!(check(&s, &input).is_empty());
}

#[test]
fn j64_stairs_reach_only_their_floors() {
    let k = kit();
    let mut s = g9();
    s.add_floor(&k).unwrap();
    walls_on(&mut s, 2, &g1());
    s.add_opening(&k, 0, SOUTH, 2, "door").unwrap();
    for f in [1, 2] {
        s.add_wall(&k, f, (3, 0), (3, 4), "interior").unwrap();
        s.add_opening(&k, f, ((3, 0), (3, 4)), 1, "door").unwrap();
    }
    let mut input = spot(2, (20, 20));
    input.links.push(Link { at: (15, 30), from: 0, to: 1 });
    assert_eq!(check(&s, &input), vec![ProblemCode::SpotUnreachable]);
    input.links[0].to = 2;
    assert!(check(&s, &input).is_empty());
}

#[test]
fn j65_spots_outside() {
    let s = empty();
    assert!(check(&s, &spot(0, (200, 200))).is_empty());
    assert_eq!(check(&s, &spot(0, (500, 500))), vec![ProblemCode::SpotOutsideSite]);
    let s = build(&g1());
    let p = s.check(&kit(), &spot(0, (30, 20)));
    assert!(codes(&p).contains(&ProblemCode::SpotUnreachable));
    assert_eq!(check(&s, &spot(0, (30, 0))), vec![ProblemCode::RoomWithoutDoor, ProblemCode::SpotOnWall]);
}

fn gate() -> Shell {
    let mut s = build(&g1());
    s.add_opening(&kit(), 0, EAST, 0, "loading_gate").unwrap();
    s
}

fn yard(kind: &str, x: i32, w: i32, drivable: bool) -> Yard {
    Yard {
        kind: kind.into(),
        rect: Rect::new(x, 0, w, 4),
        drivable,
    }
}

#[test]
fn j66_gate_without_dock() {
    let s = gate();
    let p = s.check(&kit(), &none());
    assert_eq!(codes(&p), vec![ProblemCode::GateWithoutDock]);
    assert_eq!(p[0].opening, Some(OpeningId(0)));
}

#[test]
fn j67_gate_without_access() {
    let input = CheckInput {
        yards: vec![yard("yard", 6, 12, true)],
        ..none()
    };
    assert_eq!(check(&gate(), &input), vec![ProblemCode::GateWithoutAccess]);
}

#[test]
fn j68_gate_with_dock_and_access() {
    let mut input = CheckInput {
        yards: vec![yard("yard", 6, 12, true), yard("drive", 18, 22, true)],
        access: vec![(40, 2)],
        ..none()
    };
    assert!(check(&gate(), &input).is_empty());
    input.yards[1] = yard("drive", 19, 21, true);
    assert_eq!(check(&gate(), &input), vec![ProblemCode::GateWithoutAccess]);
    // A yard that is not drivable does not count.
    input.yards = vec![yard("yard", 6, 12, false), yard("drive", 18, 22, true)];
    assert_eq!(check(&gate(), &input), vec![ProblemCode::GateWithoutDock]);
}

#[test]
fn j69_dock_too_shallow() {
    let input = CheckInput {
        yards: vec![yard("yard", 6, 9, true), yard("drive", 15, 25, false)],
        access: vec![(15, 2)],
        ..none()
    };
    assert_eq!(check(&gate(), &input), vec![ProblemCode::GateWithoutDock]);
}

#[test]
fn j70_gate_in_an_inner_wall() {
    let mut s = build(&g7());
    s.add_opening(&kit(), 0, ((3, 0), (3, 4)), 0, "loading_gate").unwrap();
    s.add_opening(&kit(), 0, SOUTH, 1, "door").unwrap();
    assert_eq!(check(&s, &none()), vec![ProblemCode::GateNotOutside]);
}

fn part(name: &str, rect: Rect) -> CheckInput {
    CheckInput {
        parts: vec![PartPlacement {
            name: name.into(),
            floor: 0,
            rect,
        }],
        ..none()
    }
}

#[test]
fn j71_parts_need_a_suitable_room() {
    let mut s = build(&g1());
    s.add_opening(&kit(), 0, SOUTH, 2, "door").unwrap();
    let id = s.rooms().next().unwrap().id;
    s.set_room_kind(&kit(), id, Some("office")).unwrap();
    let p = s.check(&kit(), &part("belt_straight", Rect::new(1, 1, 2, 1)));
    assert_eq!(codes(&p), vec![ProblemCode::PartInUnsuitableRoom]);
    assert_eq!((p[0].room, p[0].index), (Some(id), Some(0)));
    assert!(check(&s, &part("desk", Rect::new(1, 1, 2, 1))).is_empty());
}

#[test]
fn j72_part_across_a_wall() {
    let mut s = build(&g7());
    s.add_opening(&kit(), 0, SOUTH, 1, "door").unwrap();
    s.add_opening(&kit(), 0, ((3, 0), (3, 4)), 3, "door").unwrap();
    assert_eq!(check(&s, &part("desk", Rect::new(2, 1, 2, 1))), vec![ProblemCode::PartAcrossWall]);
    // Along a wall is fine.
    let p = check(&s, &part("desk", Rect::new(3, 1, 2, 1)));
    assert!(!p.contains(&ProblemCode::PartAcrossWall));
}

#[test]
fn j73_room_without_kind() {
    let mut s = build(&g1());
    s.add_opening(&kit(), 0, SOUTH, 2, "door").unwrap();
    assert_eq!(check(&s, &part("belt_straight", Rect::new(1, 1, 2, 1))), vec![ProblemCode::RoomWithoutKind]);
}

#[test]
fn j74_open_wall_ends_are_hints() {
    let p = build(&g5()).check(&kit(), &none());
    assert_eq!(codes(&p), vec![ProblemCode::WallOpenEnd; 2]);
    assert!(p.iter().all(|p| p.level == Level::Hint));
    let mut s = build(&g8());
    s.add_opening(&kit(), 0, ((0, 4), (6, 4)), 0, "door").unwrap();
    let p = s.check(&kit(), &none());
    assert_eq!(codes(&p), vec![ProblemCode::WallOpenEnd]);
    assert_eq!(p[0].at, Some((30, 20)));
}

#[test]
fn room_too_small_from_data() {
    let mut k = kit();
    k.rooms[2].min_area_m2 = 30;
    let mut s = build(&g1());
    s.add_opening(&k, 0, SOUTH, 2, "door").unwrap();
    let id = s.rooms().next().unwrap().id;
    s.set_room_kind(&k, id, Some("office")).unwrap();
    assert_eq!(codes(&s.check(&k, &none())), vec![ProblemCode::RoomTooSmall]);
}

#[test]
fn j76_check_changes_nothing() {
    let s = gate();
    let before = s.to_ron();
    let input = spot(0, (30, 20));
    let a = s.check(&kit(), &input);
    let b = s.check(&kit(), &input);
    assert_eq!(a, b);
    assert_eq!(s.to_ron(), before);
}

/// A floor plan written as data, for larger tests.
#[derive(Deserialize)]
pub struct Plan {
    pub site: Vec<Rect>,
    pub heights_dm: Vec<u16>,
    pub walls: Vec<(u8, Pt, Pt, String)>,
    pub openings: Vec<(u8, Pt, Pt, u32, String)>,
    pub kinds: Vec<(u8, PtDm, String)>,
    pub input: CheckInput,
    pub areas: Vec<(u8, PtDm, u64)>,
}

pub fn sample_site() -> (Plan, Shell) {
    let text = include_str!("../plans/sample_site.ron");
    let plan: Plan = ron::from_str(text).expect("sample_site.ron");
    let k = kit();
    let mut s = Shell::new(&k, plan.site.clone());
    for (f, h) in plan.heights_dm.iter().enumerate() {
        if f > 0 {
            s.add_floor(&k).unwrap();
        }
        s.set_floor_height(&k, f as u8, *h).unwrap();
    }
    for (f, a, b, kind) in &plan.walls {
        s.add_wall(&k, *f, *a, *b, kind).unwrap_or_else(|e| panic!("wall {a:?} {b:?}: {e}"));
    }
    for (f, a, b, off, kind) in &plan.openings {
        s.add_opening(&k, *f, (*a, *b), *off, kind).unwrap_or_else(|e| panic!("opening {a:?} {b:?}: {e}"));
    }
    for (f, at, kind) in &plan.kinds {
        let id = room_id(&s, *f, *at);
        s.set_room_kind(&k, id, Some(kind)).unwrap();
    }
    (plan, s)
}

#[test]
fn j77_sample_site_is_clean() {
    let (plan, s) = sample_site();
    assert_eq!(s.check(&kit(), &plan.input), vec![]);
    for (f, at, area) in &plan.areas {
        assert_eq!(s.room(room_id(&s, *f, *at)).unwrap().area_half_m2, area * 2, "room at {at:?}");
    }
    assert_eq!(plan.input.spots.len(), 6);
    assert_eq!(plan.input.parts.len(), 8);
    assert_eq!(s.floor_count(), 2);
    assert_eq!(s.rooms().count(), 5);
}

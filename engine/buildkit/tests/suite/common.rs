//! Test kit, floor plans G1 to G9 and helpers.

use buildkit::*;

pub fn rules() -> Rules {
    Rules {
        max_floors: 4,
        min_floor_height_m: 3,
        max_floor_height_m: 12,
        floor_height_step_m: 1,
        default_floor_height_m: 3,
        level_height_dm: 25,
        max_total_height_m: 0,
    }
}

fn opening(id: &str, width_m: u8, walkable: bool, drivable: bool, needs_dock: bool) -> OpeningKind {
    OpeningKind {
        id: id.into(),
        width_m,
        walkable,
        drivable,
        needs_dock,
        dock_depth_m: if needs_dock { 10 } else { 0 },
    }
}

fn room(id: &str, parts: &[&str]) -> RoomKind {
    RoomKind {
        id: id.into(),
        allowed_parts: parts.iter().map(|p| p.to_string()).collect(),
        min_area_m2: 0,
    }
}

pub fn kit() -> Kit {
    Kit {
        rules: rules(),
        wall_kinds: vec!["exterior".into(), "interior".into(), "glass".into()],
        openings: vec![
            opening("door", 1, true, false, false),
            opening("window", 2, false, false, false),
            opening("roller_door", 3, true, true, false),
            opening("loading_gate", 3, true, false, true),
            opening("shop_window", 2, false, false, false),
        ],
        rooms: vec![
            room("hall", &["belt_straight", "scanner_basic", "telescopic_unloader", "diverter"]),
            room("storage", &["shelf"]),
            room("office", &["desk"]),
            room("break_room", &["table"]),
        ],
    }
}

pub fn site() -> Vec<Rect> {
    vec![Rect::new(0, 0, 40, 40)]
}

pub fn empty() -> Shell {
    Shell::new(&kit(), site())
}

/// Walls of a closed loop through the points.
pub fn ring(pts: &[Pt]) -> Vec<(Pt, Pt)> {
    (0..pts.len()).map(|i| (pts[i], pts[(i + 1) % pts.len()])).collect()
}

pub fn walls_on(s: &mut Shell, floor: u8, walls: &[(Pt, Pt)]) {
    let k = kit();
    for &(a, b) in walls {
        s.add_wall(&k, floor, a, b, "exterior").unwrap_or_else(|e| panic!("wall {a:?}->{b:?}: {e}"));
    }
}

pub fn build(walls: &[(Pt, Pt)]) -> Shell {
    let mut s = empty();
    walls_on(&mut s, 0, walls);
    s
}

pub fn g1() -> Vec<(Pt, Pt)> {
    ring(&[(0, 0), (6, 0), (6, 4), (0, 4)])
}
pub fn g2() -> Vec<(Pt, Pt)> {
    ring(&[(0, 0), (6, 0), (6, 3), (3, 3), (3, 6), (0, 6)])
}
pub fn g3() -> Vec<(Pt, Pt)> {
    ring(&[(0, 0), (6, 0), (6, 2), (4, 4), (0, 4)])
}
pub fn g4() -> Vec<(Pt, Pt)> {
    ring(&[(0, 0), (3, 0), (0, 3)])
}
pub fn g5() -> Vec<(Pt, Pt)> {
    vec![((0, 0), (6, 0)), ((6, 0), (6, 4)), ((6, 4), (0, 4))]
}
pub fn g6() -> Vec<(Pt, Pt)> {
    let mut w = ring(&[(0, 0), (10, 0), (10, 8), (0, 8)]);
    w.extend(ring(&[(3, 3), (6, 3), (6, 5), (3, 5)]));
    w
}
pub fn g7() -> Vec<(Pt, Pt)> {
    let mut w = g1();
    w.push(((3, 0), (3, 4)));
    w
}
pub fn g8() -> Vec<(Pt, Pt)> {
    let mut w = g1();
    w.push(((3, 0), (3, 2)));
    w
}
/// G1 on the ground floor and on floor 1.
pub fn g9() -> Shell {
    let mut s = build(&g1());
    s.add_floor(&kit()).unwrap();
    walls_on(&mut s, 1, &g1());
    s
}

/// Areas of all rooms in m² times two, in room order.
pub fn areas(s: &Shell) -> Vec<u64> {
    s.rooms().map(|r| r.area_half_m2).collect()
}

/// Runs an action that must be refused with `code` and change nothing.
pub fn refused<T: std::fmt::Debug>(
    s: &mut Shell,
    code: RejectCode,
    act: impl FnOnce(&mut Shell) -> Result<T, RejectCode>,
) {
    let before = s.hash();
    let text = s.to_ron();
    assert_eq!(act(s).unwrap_err(), code);
    assert_eq!(s.hash(), before, "a refused action changed the shell");
    assert_eq!(s.to_ron(), text);
}

pub fn codes(p: &[Problem]) -> Vec<ProblemCode> {
    p.iter().map(|p| p.problem).collect()
}

pub fn room_id(s: &Shell, floor: u8, at: PtDm) -> RoomId {
    match s.place_at(floor, at) {
        Place::Room(id) => id,
        other => panic!("no room at {at:?}: {other:?}"),
    }
}

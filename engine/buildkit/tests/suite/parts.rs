//! Parts on the building grid (Spur K, K-23 and K-75 in the engine).

use crate::common::*;
use buildkit::*;

fn size(w: u16, d: u16, levels: u8) -> PartSize {
    PartSize { w, d, levels }
}

fn cell(floor: u8, level: u8, at: (i32, i32)) -> Cell {
    Cell { floor, level, at }
}

#[test]
fn overlap_is_refused_per_level() {
    let (kit, shell) = (kit(), empty());
    let mut b = Parts::new();
    let a = b.place(&shell, &kit, "shelf", cell(0, 0, (2, 2)), 0, size(2, 1, 1)).unwrap();
    assert_eq!(b.at(0, 0, (3, 2)), Some(a));
    let e = b.place(&shell, &kit, "shelf", cell(0, 0, (3, 2)), 0, size(1, 1, 1));
    assert_eq!(e, Err(PartReject::Overlap));
    assert_eq!(b.len(), 1, "a refusal changes nothing");
}

#[test]
fn levels_follow_the_floor_height() {
    let kit = kit();
    let mut shell = empty();
    let mut b = Parts::new();
    // 3 m floor: one level of 2.5 m.
    let e = b.place(&shell, &kit, "belt_straight", cell(0, 1, (5, 5)), 0, size(1, 1, 1));
    assert_eq!(e, Err(PartReject::Level));
    shell.set_floor_height(&kit, 0, 60).unwrap();
    b.place(&shell, &kit, "belt_straight", cell(0, 1, (5, 5)), 0, size(1, 1, 1)).unwrap();
    // A two-level part from level 1 would need a third level.
    let e = b.place(&shell, &kit, "spiral", cell(0, 1, (8, 8)), 0, size(3, 3, 2));
    assert_eq!(e, Err(PartReject::Level));
    // Below the belt on level 0 is free.
    b.place(&shell, &kit, "belt_straight", cell(0, 0, (5, 5)), 0, size(1, 1, 1)).unwrap();
    assert_eq!(b.place(&shell, &kit, "x", cell(1, 0, (0, 0)), 0, size(1, 1, 1)), Err(PartReject::NoFloor));
}

#[test]
fn outside_the_site_is_refused() {
    let (kit, shell) = (kit(), empty());
    let mut b = Parts::new();
    let e = b.place(&shell, &kit, "shelf", cell(0, 0, (39, 0)), 0, size(2, 1, 1));
    assert_eq!(e, Err(PartReject::Outside));
    // Turned, the same part fits along the edge.
    b.place(&shell, &kit, "shelf", cell(0, 0, (39, 0)), 1, size(2, 1, 1)).unwrap();
}

#[test]
fn rotate_and_move_keep_the_board_consistent() {
    let (kit, shell) = (kit(), empty());
    let mut b = Parts::new();
    let a = b.place(&shell, &kit, "desk", cell(0, 0, (0, 0)), 0, size(3, 1, 1)).unwrap();
    let c = b.place(&shell, &kit, "desk", cell(0, 0, (0, 2)), 0, size(1, 1, 1)).unwrap();
    // Turning a would reach (0, 2).
    assert_eq!(b.rotate(&shell, &kit, a), Err(PartReject::Overlap));
    b.move_to(&shell, &kit, c, cell(0, 0, (5, 5))).unwrap();
    b.rotate(&shell, &kit, a).unwrap();
    assert_eq!(b.get(a).unwrap().rect(), Rect::new(0, 0, 1, 3));
    assert_eq!(b.at(0, 0, (1, 0)), None);
    assert_eq!(b.at(0, 0, (0, 2)), Some(a));
    assert_eq!(b.remove(c).unwrap().id, c);
    assert_eq!(b.at(0, 0, (5, 5)), None);
    assert_eq!(b.remove(c), Err(PartReject::NotFound));
}

#[test]
fn ids_are_never_given_twice_and_survive_a_round_trip() {
    let (kit, shell) = (kit(), empty());
    let mut b = Parts::new();
    let a = b.place(&shell, &kit, "shelf", cell(0, 0, (1, 1)), 0, size(1, 1, 1)).unwrap();
    b.remove(a).unwrap();
    let c = b.place(&shell, &kit, "shelf", cell(0, 0, (1, 1)), 2, size(1, 2, 1)).unwrap();
    assert_ne!(a, c);
    let text = ron::to_string(&b).unwrap();
    let back: Parts = ron::from_str(&text).unwrap();
    assert_eq!(back, b);
    assert_eq!(back.at(0, 0, (1, 1)), Some(c));
    assert_eq!(back.next_id(), b.next_id());
}

#[test]
fn transform_matches_the_shell_transform() {
    let (kit, shell) = (kit(), empty());
    let mut b = Parts::new();
    b.place(&shell, &kit, "desk", cell(0, 0, (2, 1)), 0, size(3, 1, 1)).unwrap();
    for turns in 0..4 {
        for mirror in [false, true] {
            let t = b.transformed(turns, mirror, (0, 0));
            let p = t.iter().next().unwrap();
            // The footprint is the image of the old one under the same motion as ShellData::transformed.
            let d = ShellData { site: vec![Rect::new(2, 1, 3, 1)], ..empty().to_data() };
            let want = d.transformed(turns, mirror, (0, 0)).site[0];
            assert_eq!(p.rect(), want, "turns {turns} mirror {mirror}");
        }
    }
}

#[test]
fn parts_feed_the_check() {
    let kit = kit();
    let mut shell = build(&ring(&[(0, 0), (10, 0), (10, 10), (0, 10)]));
    let room = shell.rooms_on(0)[0].id;
    shell.set_room_kind(&kit, room, Some("office")).unwrap();
    let mut b = Parts::new();
    b.place(&shell, &kit, "shelf", cell(0, 0, (2, 2)), 0, size(1, 1, 1)).unwrap();
    let mut input = CheckInput::default();
    b.add_to(&mut input);
    let found = shell.check(&kit, &input);
    assert!(found.iter().any(|p| p.problem == ProblemCode::PartInUnsuitableRoom));
}

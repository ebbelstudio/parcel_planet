//! J-16 to J-36: rooms from closed wall loops.

use crate::common::*;
use buildkit::*;

#[test]
fn j16_rectangle() {
    let s = build(&g1());
    let r: Vec<_> = s.rooms().collect();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].area_half_m2, 48);
    assert_eq!(r[0].perimeter_mm, 20_000);
    assert_eq!(r[0].outline, vec![(0, 0), (6, 0), (6, 4), (0, 4)]);
}

#[test]
fn j17_l_shape() {
    let s = build(&g2());
    let r: Vec<_> = s.rooms().collect();
    assert_eq!(r.len(), 1);
    assert_eq!((r[0].area_half_m2, r[0].perimeter_mm, r[0].outline.len()), (54, 24_000, 6));
}

#[test]
fn j18_cut_corner() {
    let s = build(&g3());
    let r: Vec<_> = s.rooms().collect();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].area_half_m2, 44);
    assert_eq!(r[0].outline, vec![(0, 0), (6, 0), (6, 2), (4, 4), (0, 4)]);
}

#[test]
fn j19_triangle() {
    assert_eq!(areas(&build(&g4())), vec![9]);
}

#[test]
fn j20_open_loop_closes() {
    let mut s = build(&g5());
    assert_eq!(s.rooms().count(), 0);
    s.add_wall(&kit(), 0, (0, 4), (0, 0), "exterior").unwrap();
    assert_eq!(areas(&s), vec![48]);
}

#[test]
fn j21_room_in_room() {
    let s = build(&g6());
    let mut a = areas(&s);
    a.sort();
    assert_eq!(a, vec![12, 148]);
    let outer = s.room(room_id(&s, 0, (10, 10))).unwrap();
    assert_eq!(outer.holes, vec![vec![(3, 3), (3, 5), (6, 5), (6, 3)]]);
    assert_eq!(a.iter().sum::<u64>(), 160);
}

#[test]
fn j22_partition_borders_both_rooms() {
    let s = build(&g7());
    assert_eq!(areas(&s), vec![24, 24]);
    let (l, r) = s.wall_sides(0, (3, 0), (3, 4)).unwrap();
    assert!(matches!(l, Place::Room(_)) && matches!(r, Place::Room(_)) && l != r);
    let (l, r) = s.wall_sides(0, (0, 0), (3, 0)).unwrap();
    assert!(matches!(l, Place::Room(_)));
    assert_eq!(r, Place::Outside);
}

#[test]
fn j23_removing_the_partition_joins() {
    let mut s = build(&g7());
    s.remove_wall(0, (3, 0), (3, 4)).unwrap();
    assert_eq!(areas(&s), vec![48]);
}

#[test]
fn j24_stub_does_not_divide() {
    let mut s = build(&g8());
    assert_eq!(areas(&s), vec![48]);
    s.add_wall(&kit(), 0, (3, 2), (3, 4), "exterior").unwrap();
    assert_eq!(areas(&s), vec![24, 24]);
}

#[test]
fn j25_shared_wall() {
    let mut w = g1();
    w.extend([((6, 0), (10, 0)), ((10, 0), (10, 4)), ((10, 4), (6, 4))]);
    let mut s = build(&w);
    s.add_wall(&kit(), 0, (6, 4), (6, 0), "exterior").unwrap_err();
    assert_eq!(areas(&s), vec![48, 32]);
    assert_eq!(s.walls(0).len(), 7);
}

#[test]
fn j26_rooms_touching_in_a_corner() {
    let mut w = g1();
    w.extend(ring(&[(6, 4), (9, 4), (9, 7), (6, 7)]));
    let s = build(&w);
    assert_eq!(areas(&s), vec![48, 18]);
}

#[test]
fn j27_cross() {
    let mut w = ring(&[(0, 0), (6, 0), (6, 6), (0, 6)]);
    w.extend([((3, 0), (3, 6)), ((0, 3), (6, 3))]);
    assert_eq!(areas(&build(&w)), vec![18, 18, 18, 18]);
}

#[test]
fn j28_diamond_of_diagonals() {
    let s = build(&ring(&[(2, 0), (4, 2), (2, 4), (0, 2)]));
    assert_eq!(areas(&s), vec![16]);
}

type RoomShape = (u8, Vec<Pt>, Vec<Vec<Pt>>, u64);

#[test]
fn j29_order_of_walls_does_not_matter() {
    for plan in [g6(), g7()] {
        let reference = build(&plan);
        let shape = |s: &Shell| -> Vec<RoomShape> {
            s.rooms().map(|r| (r.floor, r.outline.clone(), r.holes.clone(), r.area_half_m2)).collect()
        };
        let mut rng = det::Xoshiro::new(29);
        for _ in 0..20 {
            let mut w = plan.clone();
            rng.shuffle(&mut w);
            let w: Vec<_> = w.into_iter().map(|(a, b)| if rng.below(2) == 0 { (a, b) } else { (b, a) }).collect();
            assert_eq!(shape(&build(&w)), shape(&reference));
        }
    }
}

#[test]
fn j31_room_keeps_its_id() {
    let mut s = build(&g1());
    let id = s.rooms().next().unwrap().id;
    s.set_room_kind(&kit(), id, Some("hall")).unwrap();
    s.add_wall(&kit(), 0, (10, 10), (12, 10), "exterior").unwrap();
    s.remove_wall(0, (10, 10), (12, 10)).unwrap();
    let r = s.rooms().next().unwrap();
    assert_eq!((r.id, r.kind.as_deref()), (id, Some("hall")));
}

#[test]
fn j32_split_keeps_id_where_the_first_corner_is() {
    let mut s = build(&g1());
    let id = s.rooms().next().unwrap().id;
    s.set_room_kind(&kit(), id, Some("storage")).unwrap();
    let ch = s.add_wall(&kit(), 0, (3, 0), (3, 4), "interior").unwrap();
    let left = s.room(room_id(&s, 0, (10, 10))).unwrap();
    let right = s.room(room_id(&s, 0, (50, 10))).unwrap();
    assert_eq!((left.id, left.kind.as_deref()), (id, Some("storage")));
    assert_ne!(right.id, id);
    assert_eq!(right.kind, None);
    assert_eq!(ch.rooms_changed, vec![id]);
    assert_eq!(ch.rooms_added, vec![right.id]);
}

#[test]
fn j33_join_keeps_the_room_with_the_first_corner() {
    let mut s = build(&g7());
    let (l, r) = (room_id(&s, 0, (10, 10)), room_id(&s, 0, (50, 10)));
    s.set_room_kind(&kit(), l, Some("storage")).unwrap();
    s.set_room_kind(&kit(), r, Some("office")).unwrap();
    let ch = s.remove_wall(0, (3, 0), (3, 4)).unwrap();
    let room = s.rooms().next().unwrap();
    assert_eq!((room.id, room.kind.as_deref()), (l, Some("storage")));
    assert_eq!(ch.rooms_removed, vec![r]);
    // The removed id never comes back.
    s.add_wall(&kit(), 0, (3, 0), (3, 4), "interior").unwrap();
    assert!(s.rooms().all(|x| x.id != r));
}

#[test]
fn j34_room_kind() {
    let mut s = build(&g1());
    let id = s.rooms().next().unwrap().id;
    s.set_room_kind(&kit(), id, Some("hall")).unwrap();
    refused(&mut s, RejectCode::RoomUnknownKind, |s| s.set_room_kind(&kit(), id, Some("xyz")));
    refused(&mut s, RejectCode::RoomNotFound, |s| s.set_room_kind(&kit(), RoomId(99), Some("hall")));
}

#[test]
fn j35_place_at() {
    let s = build(&g6());
    let inner = s.rooms().find(|r| r.area_half_m2 == 12).unwrap().id;
    let outer = s.rooms().find(|r| r.area_half_m2 == 148).unwrap().id;
    assert_eq!(s.place_at(0, (45, 40)), Place::Room(inner));
    assert_eq!(s.place_at(0, (10, 10)), Place::Room(outer));
    assert_eq!(s.place_at(0, (200, 200)), Place::Outside);
    // Exactly on a wall.
    assert_eq!(s.place_at(0, (30, 40)), Place::Wall);
    assert_eq!(s.place_at(0, (0, 0)), Place::Wall);
}

#[test]
fn j36_quantities() {
    let mut s = build(&g1());
    s.add_wall(&kit(), 0, (3, 0), (3, 4), "interior").unwrap();
    let (l, r) = (room_id(&s, 0, (10, 10)), room_id(&s, 0, (50, 10)));
    s.set_room_kind(&kit(), l, Some("storage")).unwrap();
    s.set_room_kind(&kit(), r, Some("office")).unwrap();
    let q = s.quantities();
    let area: u64 = q.rooms.iter().filter(|t| t.kind.is_some()).map(|t| t.area_half_m2).sum();
    assert_eq!(area, 48);
    let len: u64 = q.walls.iter().map(|t| t.length_mm).sum();
    assert_eq!(len, 24_000);
    let inner: u64 = q.walls.iter().filter(|t| t.kind == "interior").map(|t| t.straight_m).sum();
    assert_eq!(inner, 4);
    assert!(q.openings.is_empty());
}

/// Wall amounts follow real length (diagonal step 1.414 m) and floor height,
/// so a high-bay warehouse pays for its tall walls.
#[test]
fn j36_wall_face_follows_length_and_height() {
    let mut s = build(&g3());
    let walls = |s: &Shell| s.quantities().walls;
    let len: u64 = walls(&s).iter().map(|t| t.length_mm).sum();
    let diag: u64 = walls(&s).iter().map(|t| t.diagonal_steps).sum();
    let straight: u64 = walls(&s).iter().map(|t| t.straight_m).sum();
    assert!(diag > 0);
    assert_eq!(len, straight * 1000 + diag * DIAGONAL_STEP_MM);
    let face = |s: &Shell| -> u64 { walls(s).iter().map(|t| t.face_cm2).sum() };
    assert_eq!(face(&s), len * 30);
    s.set_floor_height(&kit(), 0, 120).unwrap();
    assert_eq!(face(&s), len * 120);
    assert!(walls(&s).iter().all(|t| t.height_dm == 120));
}

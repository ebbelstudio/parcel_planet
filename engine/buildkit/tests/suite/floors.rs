//! J-37 to J-48: floors, heights and outlines.

use crate::common::*;
use buildkit::*;

#[test]
fn j37_new_shell_has_a_ground_floor() {
    let s = empty();
    assert_eq!((s.floor_count(), s.floor_height_dm(0)), (1, Some(30)));
}

#[test]
fn j38_at_most_four_floors() {
    let mut s = empty();
    for f in 1..4 {
        assert_eq!(s.add_floor(&kit()).unwrap(), f);
    }
    assert!((0..4).all(|f| s.floor_height_dm(f) == Some(30)));
    refused(&mut s, RejectCode::FloorLimit, |s| s.add_floor(&kit()));
}

#[test]
fn j39_floor_heights() {
    let mut s = empty();
    for h in [30, 60, 120] {
        s.set_floor_height(&kit(), 0, h).unwrap();
    }
    refused(&mut s, RejectCode::FloorHeightOutOfRange, |s| s.set_floor_height(&kit(), 0, 20));
    refused(&mut s, RejectCode::FloorHeightOutOfRange, |s| s.set_floor_height(&kit(), 0, 130));
    refused(&mut s, RejectCode::FloorHeightOffStep, |s| s.set_floor_height(&kit(), 0, 35));
}

#[test]
fn j40_floor_bases() {
    let k = kit();
    let mut s = empty();
    s.add_floor(&k).unwrap();
    s.add_floor(&k).unwrap();
    s.set_floor_height(&k, 0, 60).unwrap();
    let bases = |s: &Shell| (0..3).map(|f| s.floor_base_dm(f).unwrap()).collect::<Vec<_>>();
    assert_eq!((bases(&s), s.total_height_dm()), (vec![0, 60, 90], 120));
    s.set_floor_height(&k, 0, 120).unwrap();
    assert_eq!((bases(&s), s.total_height_dm()), (vec![0, 120, 150], 180));
}

#[test]
fn j41_levels_of_parts() {
    let k = kit();
    for (m, n) in [(3, 1), (5, 2), (6, 2), (7, 2), (8, 3), (10, 4), (12, 4)] {
        assert_eq!(k.levels(m * 10).len(), n, "{m} m");
    }
    assert_eq!(k.levels(120), vec![0, 25, 50, 75]);
}

#[test]
fn j42_rooms_per_floor() {
    let s = g9();
    assert_eq!(s.rooms_on(0).len(), 1);
    assert_eq!(s.rooms_on(1).len(), 1);
    assert!(s.rooms_on(0).iter().all(|r| r.floor == 0 && r.area_half_m2 == 48));
    assert!(s.rooms_on(1).iter().all(|r| r.floor == 1 && r.area_half_m2 == 48));
    assert_ne!(s.rooms_on(0)[0].id, s.rooms_on(1)[0].id);
}

#[test]
fn j43_missing_floor() {
    let mut s = empty();
    refused(&mut s, RejectCode::FloorNotFound, |s| s.add_wall(&kit(), 1, (0, 0), (2, 0), "exterior"));
}

#[test]
fn j44_upper_walls_stand_on_the_floor_below() {
    let mut s = build(&g1());
    s.add_floor(&kit()).unwrap();
    refused(&mut s, RejectCode::WallUnsupported, |s| s.add_wall(&kit(), 1, (0, 0), (8, 0), "exterior"));
    s.add_wall(&kit(), 1, (0, 0), (6, 0), "exterior").unwrap();
    // Inside the room below is fine too.
    s.add_wall(&kit(), 1, (3, 0), (3, 4), "interior").unwrap();
}

#[test]
fn j45_walls_that_carry_a_floor_stay() {
    let mut s = g9();
    refused(&mut s, RejectCode::WallSupportsFloorAbove, |s| s.remove_wall(0, (0, 0), (6, 0)));
}

#[test]
fn j46_removing_floors() {
    let mut s = g9();
    refused(&mut s, RejectCode::FloorNotEmpty, |s| s.remove_floor(1));
    for (a, b) in g1() {
        s.remove_wall(1, a, b).unwrap();
    }
    s.remove_floor(1).unwrap();
    refused(&mut s, RejectCode::FloorIsGround, |s| s.remove_floor(0));
    s.add_floor(&kit()).unwrap();
    s.add_floor(&kit()).unwrap();
    refused(&mut s, RejectCode::FloorNotTop, |s| s.remove_floor(1));
    refused(&mut s, RejectCode::FloorNotFound, |s| s.remove_floor(7));
}

#[test]
fn j47_rented_shell_is_locked() {
    let k = kit();
    let mut s = build(&g1());
    s.add_opening(&k, 0, ((0, 0), (6, 0)), 2, "door").unwrap();
    s.set_max_floors(&k, 1);
    s.set_locked(true);
    refused(&mut s, RejectCode::ShellLocked, |s| s.add_wall(&k, 0, (3, 0), (3, 4), "interior"));
    refused(&mut s, RejectCode::ShellLocked, |s| s.remove_wall(0, (0, 0), (6, 0)));
    refused(&mut s, RejectCode::ShellLocked, |s| s.add_opening(&k, 0, ((0, 4), (6, 4)), 1, "door"));
    refused(&mut s, RejectCode::ShellLocked, |s| s.add_floor(&k));
    refused(&mut s, RejectCode::ShellLocked, |s| s.set_floor_height(&k, 0, 40));
    refused(&mut s, RejectCode::ShellLocked, |s| s.remove_opening(OpeningId(0)));
    assert_eq!(areas(&s), vec![48]);
    assert!(s.check(&k, &CheckInput::default()).is_empty());
    // The kind of a rented room is still the player's choice.
    let id = s.rooms().next().unwrap().id;
    s.set_room_kind(&k, id, Some("office")).unwrap();
    s.set_locked(false);
    refused(&mut s, RejectCode::FloorLimit, |s| s.add_floor(&k));
}

#[test]
fn j48_outlines() {
    assert_eq!(build(&g2()).outline(0), vec![vec![(0, 0), (6, 0), (6, 3), (3, 3), (3, 6), (0, 6)]]);
    assert_eq!(build(&g6()).outline(0), vec![vec![(0, 0), (10, 0), (10, 8), (0, 8)]]);
    let mut w = g1();
    w.extend(ring(&[(10, 10), (14, 10), (14, 13), (10, 13)]));
    assert_eq!(build(&w).outline(0).len(), 2);
    assert!(build(&g5()).outline(0).is_empty());
    // Two rooms touching in a corner give two outlines.
    let mut w = g1();
    w.extend(ring(&[(6, 4), (9, 4), (9, 7), (6, 7)]));
    assert_eq!(build(&w).outline(0).len(), 2);
}

#[test]
fn total_height_limit_from_rules() {
    let mut k = kit();
    k.rules.max_total_height_m = 9;
    let mut s = Shell::new(&k, site());
    s.add_floor(&k).unwrap();
    s.add_floor(&k).unwrap();
    refused(&mut s, RejectCode::ShellTooTall, |s| s.set_floor_height(&k, 0, 40));
    refused(&mut s, RejectCode::ShellTooTall, |s| s.add_floor(&k));
}

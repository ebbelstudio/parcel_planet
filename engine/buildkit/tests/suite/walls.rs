//! J-01 to J-15: walls on the raster.

use crate::common::*;
use buildkit::*;

#[test]
fn j01_one_wall() {
    let s = build(&[((0, 0), (6, 0))]);
    let w = s.walls(0);
    assert_eq!(w.len(), 1);
    assert_eq!((w[0].a, w[0].b, w[0].length_mm), ((0, 0), (6, 0), 6000));
}

#[test]
fn j02_eight_directions() {
    let ends = [(13, 10), (13, 13), (10, 13), (7, 13), (7, 10), (7, 7), (10, 7), (13, 7)];
    let mut s = empty();
    for e in ends {
        s.add_wall(&kit(), 0, (10, 10), e, "exterior").unwrap();
    }
    assert_eq!(s.walls(0).len(), 8);
}

#[test]
fn j03_bad_angles_are_refused() {
    let mut s = empty();
    refused(&mut s, RejectCode::WallBadAngle, |s| s.add_wall(&kit(), 0, (0, 0), (3, 1), "exterior"));
    refused(&mut s, RejectCode::WallBadAngle, |s| s.add_wall(&kit(), 0, (0, 0), (5, 2), "exterior"));
    assert!(s.walls(0).is_empty());
}

#[test]
fn j04_zero_length() {
    let mut s = empty();
    refused(&mut s, RejectCode::WallZeroLength, |s| s.add_wall(&kit(), 0, (2, 2), (2, 2), "exterior"));
}

#[test]
fn j05_points_off_the_metre_raster() {
    let mut s = empty();
    refused(&mut s, RejectCode::WallOffGrid, |s| s.add_wall_dm(&kit(), 0, (0, 0), (25, 0), "exterior"));
    s.add_wall_dm(&kit(), 0, (0, 0), (30, 0), "exterior").unwrap();
    assert_eq!(s.walls(0)[0].b, (3, 0));
}

#[test]
fn j06_snap_end() {
    assert_eq!(snap_end((0, 0), (54, 3)), (5, 0));
    assert_eq!(snap_end((0, 0), (42, 39)), (4, 4));
    assert_eq!(snap_end((0, 0), (2, 76)), (0, 8));
    // Half a step rounds away from the start.
    assert_eq!(snap_end((0, 0), (-36, -34)), (-4, -4));
    let mut rng = det::Xoshiro::new(6);
    for _ in 0..10_000 {
        let start = (rng.below(41) as i32 - 20, rng.below(41) as i32 - 20);
        let p = (rng.below(801) as i32 - 400, rng.below(801) as i32 - 400);
        let e = snap_end(start, p);
        let (dx, dy) = (e.0 - start.0, e.1 - start.1);
        assert!(dx == 0 || dy == 0 || dx.abs() == dy.abs(), "{start:?} {p:?} -> {e:?}");
        assert_eq!(snap_end(start, p), e);
    }
}

#[test]
fn j07_site_edge() {
    let mut s = empty();
    refused(&mut s, RejectCode::WallOutsideSite, |s| s.add_wall(&kit(), 0, (38, 0), (42, 0), "exterior"));
    s.add_wall(&kit(), 0, (0, 0), (40, 0), "exterior").unwrap();
}

#[test]
fn j08_l_shaped_site() {
    let mut s = Shell::new(&kit(), vec![Rect::new(0, 0, 20, 20), Rect::new(20, 0, 20, 10)]);
    refused(&mut s, RejectCode::WallOutsideSite, |s| s.add_wall(&kit(), 0, (25, 5), (25, 15), "exterior"));
    s.add_wall(&kit(), 0, (15, 5), (30, 5), "exterior").unwrap();
}

#[test]
fn j09_duplicate_and_overlap() {
    let mut s = build(&[((0, 0), (6, 0))]);
    refused(&mut s, RejectCode::WallDuplicate, |s| s.add_wall(&kit(), 0, (2, 0), (4, 0), "exterior"));
    s.add_wall(&kit(), 0, (4, 0), (9, 0), "exterior").unwrap();
    let w = s.walls(0);
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].length_mm, 9000);
}

#[test]
fn j10_crossing_makes_a_node() {
    let s = build(&[((0, 2), (6, 2)), ((3, 0), (3, 4))]);
    let mut l: Vec<u64> = s.walls(0).iter().map(|w| w.length_mm / 1000).collect();
    l.sort();
    assert_eq!(l, vec![2, 2, 3, 3]);
}

#[test]
fn j11_diagonals_cross_only_on_raster_points() {
    let mut s = build(&[((0, 0), (1, 1))]);
    refused(&mut s, RejectCode::WallCrossingOffGrid, |s| s.add_wall(&kit(), 0, (1, 0), (0, 1), "exterior"));
    let mut s = build(&[((0, 0), (2, 2))]);
    s.add_wall(&kit(), 0, (2, 0), (0, 2), "exterior").unwrap();
    assert_eq!(s.walls(0).len(), 4);
}

#[test]
fn j12_unknown_wall_kind() {
    let mut s = empty();
    refused(&mut s, RejectCode::WallUnknownKind, |s| s.add_wall(&kit(), 0, (0, 0), (2, 0), "paper"));
    s.add_wall(&kit(), 0, (0, 0), (2, 0), "glass").unwrap();
    assert_eq!(s.walls(0)[0].kind, "glass");
}

#[test]
fn j13_remove_a_wall() {
    let mut s = build(&g1());
    s.remove_wall(0, (0, 0), (6, 0)).unwrap();
    assert_eq!(s.walls(0).len(), 3);
    assert_eq!(s.rooms().count(), 0);
    refused(&mut s, RejectCode::WallNotFound, |s| s.remove_wall(0, (0, 0), (6, 0)));
}

#[test]
fn j14_remove_part_of_a_wall() {
    let mut s = build(&g1());
    s.remove_wall(0, (2, 0), (4, 0)).unwrap();
    let south: Vec<_> = s.walls(0).into_iter().filter(|w| w.a.1 == 0 && w.b.1 == 0).collect();
    assert_eq!(south.len(), 2);
    assert!(south.iter().all(|w| w.length_mm == 2000));
    assert_eq!(s.rooms().count(), 0);
}

#[test]
fn j15_lengths_of_straight_and_diagonal_walls() {
    let s = build(&g3());
    let w = s.walls(0);
    let straight: u64 = w.iter().filter(|w| w.a.0 == w.b.0 || w.a.1 == w.b.1).map(|w| w.length_mm).sum();
    let diag: Vec<_> = w.iter().filter(|w| w.a.0 != w.b.0 && w.a.1 != w.b.1).collect();
    assert_eq!(straight, 16_000);
    assert_eq!(diag.len(), 1);
    assert_eq!(diag[0].length_mm, 2 * DIAGONAL_STEP_MM);
    assert_eq!(diag[0].length_mm, 2828);
}

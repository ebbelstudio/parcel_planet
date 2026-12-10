//! J-49 to J-58: openings in walls.

use crate::common::*;
use buildkit::*;

const SOUTH: (Pt, Pt) = ((0, 0), (6, 0));
const EAST: (Pt, Pt) = ((6, 0), (6, 4));

#[test]
fn j49_door() {
    let mut s = build(&g1());
    let id = s.add_opening(&kit(), 0, SOUTH, 2, "door").unwrap();
    let o = s.opening(id).unwrap();
    assert_eq!((o.a, o.b), ((2, 0), (3, 0)));
    let room = s.rooms().next().unwrap().id;
    let c = s.connections(&kit(), 0);
    assert_eq!(c.len(), 1);
    assert_eq!((c[0].a, c[0].b), (Place::Outside, Place::Room(room)));
}

#[test]
fn j50_opening_must_fit() {
    let mut s = build(&g1());
    refused(&mut s, RejectCode::OpeningDoesNotFit, |s| s.add_opening(&kit(), 0, EAST, 2, "roller_door"));
    s.add_opening(&kit(), 0, EAST, 1, "roller_door").unwrap();
    // Measured from the first point given.
    let mut s = build(&g1());
    let id = s.add_opening(&kit(), 0, ((6, 4), (6, 0)), 0, "roller_door").unwrap();
    assert_eq!((s.opening(id).unwrap().a, s.opening(id).unwrap().b), ((6, 1), (6, 4)));
}

#[test]
fn j51_openings_do_not_overlap() {
    let mut s = build(&g1());
    s.add_opening(&kit(), 0, SOUTH, 2, "door").unwrap();
    refused(&mut s, RejectCode::OpeningOverlap, |s| s.add_opening(&kit(), 0, SOUTH, 1, "window"));
    s.add_opening(&kit(), 0, SOUTH, 3, "window").unwrap();
}

#[test]
fn j52_opening_across_a_node() {
    let mut s = build(&g7());
    refused(&mut s, RejectCode::OpeningAcrossNode, |s| s.add_opening(&kit(), 0, SOUTH, 2, "window"));
}

#[test]
fn j53_walls_meet_openings_only_at_their_edge() {
    let mut s = build(&g1());
    s.add_opening(&kit(), 0, SOUTH, 2, "door").unwrap();
    s.add_wall(&kit(), 0, (3, 0), (3, 4), "interior").unwrap();
    let mut s = build(&g1());
    s.add_opening(&kit(), 0, SOUTH, 2, "window").unwrap();
    refused(&mut s, RejectCode::WallThroughOpening, |s| s.add_wall(&kit(), 0, (3, 0), (3, 4), "interior"));
    refused(&mut s, RejectCode::WallThroughOpening, |s| s.add_wall(&kit(), 0, (3, 0), (3, 2), "interior"));
}

#[test]
fn j54_openings_go_with_their_wall() {
    let mut s = build(&g1());
    let id = s.add_opening(&kit(), 0, SOUTH, 2, "door").unwrap();
    let ch = s.remove_wall(0, (0, 0), (6, 0)).unwrap();
    assert_eq!(ch.openings_removed, vec![id]);
    assert_eq!(s.openings().count(), 0);
}

#[test]
fn j55_unknown_things() {
    let mut s = build(&g1());
    refused(&mut s, RejectCode::OpeningUnknownKind, |s| s.add_opening(&kit(), 0, SOUTH, 2, "hatch"));
    refused(&mut s, RejectCode::WallNotFound, |s| s.add_opening(&kit(), 0, ((0, 10), (6, 10)), 2, "door"));
    refused(&mut s, RejectCode::OpeningNotFound, |s| s.remove_opening(OpeningId(5)));
}

#[test]
fn j56_no_openings_in_diagonal_walls() {
    let mut s = build(&g3());
    refused(&mut s, RejectCode::OpeningOnDiagonal, |s| s.add_opening(&kit(), 0, ((6, 2), (4, 4)), 0, "door"));
}

#[test]
fn j57_neighbours() {
    let mut s = build(&g7());
    let k = kit();
    let d1 = s.add_opening(&k, 0, ((3, 0), (3, 4)), 1, "door").unwrap();
    let d2 = s.add_opening(&k, 0, SOUTH, 1, "door").unwrap();
    s.add_opening(&k, 0, ((3, 4), (6, 4)), 0, "window").unwrap();
    let (l, r) = (room_id(&s, 0, (10, 10)), room_id(&s, 0, (50, 10)));
    let mut c: Vec<_> = s.connections(&k, 0).into_iter().map(|c| (c.opening, c.a, c.b)).collect();
    c.sort();
    assert_eq!(c, vec![(d1, Place::Room(l), Place::Room(r)), (d2, Place::Outside, Place::Room(l))]);
}

#[test]
fn j58_no_doors_into_the_air() {
    let k = kit();
    let mut s = g9();
    s.add_opening(&k, 0, SOUTH, 2, "door").unwrap();
    refused(&mut s, RejectCode::OpeningAboveGround, |s| s.add_opening(&k, 1, SOUTH, 2, "door"));
    refused(&mut s, RejectCode::OpeningAboveGround, |s| s.add_opening(&k, 1, SOUTH, 2, "loading_gate"));
    s.add_opening(&k, 1, SOUTH, 4, "window").unwrap();
    s.add_wall(&k, 1, (3, 0), (3, 4), "interior").unwrap();
    s.add_opening(&k, 1, ((3, 0), (3, 4)), 1, "door").unwrap();
}

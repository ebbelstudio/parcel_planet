//! J-78 to J-83: exchange, turning, blueprints.

use crate::checks::sample_site;
use crate::common::*;
use buildkit::*;

#[test]
fn j78_ron_and_json_round_trip() {
    let (_, s) = sample_site();
    let k = kit();
    let back = Shell::from_ron(&k, &s.to_ron()).unwrap();
    assert_eq!(back.to_ron(), s.to_ron());
    let json = serde_json::to_string(&s.to_data()).unwrap();
    let data: ShellData = serde_json::from_str(&json).unwrap();
    let back = Shell::from_data(&k, &data).unwrap();
    assert_eq!(back.to_data(), s.to_data());
    let rooms = |s: &Shell| s.rooms().cloned().collect::<Vec<_>>();
    assert_eq!(rooms(&back), rooms(&s));
}

#[test]
fn j79_same_shell_same_text_in_any_order() {
    let mut a = build(&g1());
    a.add_wall(&kit(), 0, (3, 0), (3, 4), "exterior").unwrap();
    let mut w: Vec<_> = g1().into_iter().map(|(a, b)| (b, a)).collect();
    w.reverse();
    let mut b = build(&[((3, 4), (3, 0))]);
    walls_on(&mut b, 0, &w);
    assert_eq!(a.to_ron(), b.to_ron());
    assert_eq!(a.hash(), b.hash());
}

#[test]
fn j80_invalid_data_is_refused() {
    let mut data = build(&g1()).to_data();
    data.floors[0].walls.push(WallData {
        a: (0, 0),
        b: (3, 1),
        kind: "exterior".into(),
    });
    data.openings.push(OpeningData {
        id: OpeningId(0),
        kind: "door".into(),
        floor: 0,
        a: (20, 20),
        b: (21, 20),
    });
    let floor = data.floors[0].clone();
    data.floors.extend(std::iter::repeat_n(FloorData { walls: vec![], ..floor }, 4));
    let err = Shell::from_data(&kit(), &data).unwrap_err();
    for c in [RejectCode::WallBadAngle, RejectCode::WallNotFound, RejectCode::FloorLimit] {
        assert!(err.contains(&c), "{c} missing in {err:?}");
    }
    let mut data = build(&g1()).to_data();
    data.version = 99;
    assert_eq!(Shell::from_data(&kit(), &data).unwrap_err(), vec![RejectCode::DataVersion]);
}

#[test]
fn j81_turning_and_mirroring() {
    let k = kit();
    for (plan, area) in [(g2(), 54), (g3(), 44)] {
        let mut s = Shell::new(&k, vec![Rect::new(-50, -50, 100, 100)]);
        walls_on(&mut s, 0, &plan);
        let id = s.rooms().next().unwrap().id;
        s.set_room_kind(&k, id, Some("hall")).unwrap();
        let data = s.to_data();
        for mirror in [false, true] {
            for turns in 1..4 {
                let t = Shell::from_data(&k, &data.transformed(turns, mirror, (0, 0))).unwrap();
                let r: Vec<_> = t.rooms().collect();
                assert_eq!(r.len(), 1);
                assert_eq!((r[0].area_half_m2, r[0].id, r[0].kind.as_deref()), (area, id, Some("hall")));
            }
        }
        let mut d = data.clone();
        for _ in 0..4 {
            d = d.transformed(1, false, (0, 0));
        }
        assert_eq!(d, data);
    }
}

#[test]
fn j82_moving() {
    let k = kit();
    let mut s = build(&g6());
    let inner = room_id(&s, 0, (45, 40));
    s.set_room_kind(&k, inner, Some("office")).unwrap();
    let m = Shell::from_data(&k, &s.to_data().transformed(0, false, (7, -3))).unwrap();
    let key = |s: &Shell| s.rooms().map(|r| (r.id, r.kind.clone(), r.area_half_m2)).collect::<Vec<_>>();
    assert_eq!(key(&m), key(&s));
    assert_eq!(m.place_at(0, (115, 10)), Place::Room(inner));
}

#[test]
fn j83_fit_on_a_smaller_site() {
    let s = build(&g6());
    let before = s.hash();
    let p = s.fit_problems(&[Rect::new(0, 0, 8, 8)]);
    assert!(!p.is_empty());
    assert!(p.iter().all(|p| p.problem == ProblemCode::WallOutsideSite));
    let walls: Vec<_> = p.iter().filter_map(|p| p.wall).collect();
    assert!(walls.contains(&((10, 0), (10, 8))));
    assert!(!walls.iter().any(|w| *w == ((3, 3), (6, 3))));
    assert_eq!(s.hash(), before);
    assert!(s.fit_problems(&site()).is_empty());
}

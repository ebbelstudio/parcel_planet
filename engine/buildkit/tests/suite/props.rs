//! J-30, J-92 to J-96: properties over many fixed random plans.

use crate::common::*;
use buildkit::*;
use det::Xoshiro;

fn random_point(rng: &mut Xoshiro, size: u64) -> Pt {
    (rng.below(size + 1) as i32, rng.below(size + 1) as i32)
}

fn random_wall(rng: &mut Xoshiro, size: u64) -> (Pt, Pt) {
    let a = random_point(rng, size);
    let d = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)][rng.below(8) as usize];
    let n = 1 + rng.below(6) as i32;
    (a, (a.0 + d.0 * n, a.1 + d.1 * n))
}

fn area2(p: &[Pt]) -> i64 {
    (0..p.len())
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            a.0 as i64 * b.1 as i64 - b.0 as i64 * a.1 as i64
        })
        .sum()
}

#[test]
fn j30_room_areas_add_up() {
    let k = kit();
    let mut rng = Xoshiro::new(30);
    for plan in 0..200 {
        let mut s = Shell::new(&k, vec![Rect::new(0, 0, 14, 14)]);
        let want = 5 + rng.below(36);
        let mut placed = 0;
        while placed < want {
            let (a, b) = random_wall(&mut rng, 14);
            if s.add_wall(&k, 0, a, b, "exterior").is_ok() {
                placed += 1;
            }
        }
        let rooms: u64 = s.rooms().map(|r| r.area_half_m2).sum();
        let outlines: i64 = s.outline(0).iter().map(|o| area2(o)).sum();
        assert_eq!(rooms as i64, outlines, "plan {plan}: {}", s.to_ron());
        assert!(s.rooms().all(|r| r.area_half_m2 > 0));
        for w in s.walls(0) {
            let (l, r) = s.wall_sides(0, w.a, w.b).unwrap();
            assert_ne!(l, Place::Wall);
            assert_ne!(r, Place::Wall);
        }
    }
}

/// 1,000 fixed actions of every kind.
fn run_actions(seed: u64, invalid: bool) -> Shell {
    let k = kit();
    let mut rng = Xoshiro::new(seed);
    let mut s = Shell::new(&k, vec![Rect::new(0, 0, 20, 20)]);
    let kinds = ["exterior", "interior", "glass"];
    let openings = ["door", "window", "roller_door", "loading_gate", "shop_window"];
    let rooms = ["hall", "storage", "office", "break_room"];
    for _ in 0..1000 {
        let floor = rng.below(s.floor_count() as u64 + 1) as u8;
        let before = s.hash();
        let result: Result<(), RejectCode> = match rng.below(10) {
            0..=3 => {
                let (a, b) = random_wall(&mut rng, 20);
                s.add_wall(&k, floor, a, b, kinds[rng.below(3) as usize]).map(|_| ())
            }
            4 => {
                let (a, b) = random_wall(&mut rng, 20);
                s.remove_wall(floor, a, b).map(|_| ())
            }
            5 => {
                let walls = s.walls(floor);
                match walls.get(rng.below(walls.len() as u64 + 1) as usize) {
                    Some(w) => s
                        .add_opening(&k, floor, (w.a, w.b), rng.below(4) as u32, openings[rng.below(5) as usize])
                        .map(|_| ()),
                    None => s.remove_opening(OpeningId(rng.below(50) as u32)),
                }
            }
            6 => {
                let ids: Vec<RoomId> = s.rooms().map(|r| r.id).collect();
                let id = ids.get(rng.below(ids.len() as u64 + 1) as usize).copied().unwrap_or(RoomId(999));
                s.set_room_kind(&k, id, Some(rooms[rng.below(4) as usize]))
            }
            7 => s.add_floor(&k).map(|_| ()),
            8 => s.remove_floor(s.floor_count().saturating_sub(1)),
            _ => s.set_floor_height(&k, floor, 30 + 10 * rng.below(10) as u16),
        };
        if result.is_err() {
            assert_eq!(s.hash(), before, "refused action changed the shell: {result:?}");
        }
        if invalid {
            let far = |rng: &mut Xoshiro| (rng.below(2_000_001) as i32 - 1_000_000, rng.below(2_000_001) as i32 - 1_000_000);
            let before = s.hash();
            let r = match rng.below(6) {
                0 => s.add_wall(&k, 255, (0, 0), (1, 0), "exterior").map(|_| ()),
                1 => {
                    let (a, b) = (far(&mut rng), far(&mut rng));
                    s.add_wall(&k, 0, a, b, "exterior").map(|_| ())
                }
                2 => {
                    let a = far(&mut rng);
                    s.add_wall(&k, 0, a, (a.0 + 1_000_000, a.1 + 1_000_000), "exterior").map(|_| ())
                }
                3 => s.add_opening(&k, 0, ((i32::MIN, 0), (i32::MAX, 0)), u32::MAX, "door").map(|_| ()),
                4 => s.set_room_kind(&k, RoomId(u32::MAX), Some("hall")),
                _ => s.remove_wall(200, (i32::MIN, i32::MIN), (i32::MAX, i32::MAX)).map(|_| ()),
            };
            assert!(r.is_err());
            assert_eq!(s.hash(), before);
        }
    }
    s
}

#[test]
fn j92_same_actions_same_shell() {
    let a = run_actions(92, false);
    let b = run_actions(92, false);
    assert_eq!(a.hash(), b.hash());
    let k = kit();
    let input = CheckInput::default();
    assert_eq!(a.check(&k, &input), b.check(&k, &input));
    assert_eq!(a.rooms().collect::<Vec<_>>(), b.rooms().collect::<Vec<_>>());
    assert!(a.rooms().count() > 0, "the run should build rooms");
    assert_eq!(a.hash(), GOLDEN, "hash of the fixed run changed: {:#x}", a.hash());
}

/// Hash of `run_actions(92)`. Changes only on purpose.
const GOLDEN: u64 = 0x7fa1_837f_53ff_3a56;

#[test]
fn j94_invalid_actions_never_panic() {
    let s = run_actions(94, true);
    assert!(s.walls(0).len() < 10_000);
}

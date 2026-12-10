//! J-95, J-96: a large site is fast and small.

use crate::common::*;
use buildkit::*;
use std::time::Instant;

/// 4 floors, each 27 x 3 rooms of 3 x 3 m with four stubs, a door
/// and windows: about 2,000 walls, 324 rooms, 400 and more openings.
/// Written as data, so the build is one room search per floor.
pub fn large() -> Shell {
    let (cols, rows) = (27, 3);
    let wall = |a: Pt, b: Pt, kind: &str| WallData { a, b, kind: kind.into() };
    let mut floors = Vec::new();
    let mut openings = Vec::new();
    let mut opening = |floor: u8, a: Pt, b: Pt, kind: &str| {
        let id = OpeningId(openings.len() as u32);
        openings.push(OpeningData { id, kind: kind.into(), floor, a, b });
    };
    for f in 0..4u8 {
        let mut walls = Vec::new();
        for y in 0..=rows {
            walls.push(wall((0, y * 3), (cols * 3, y * 3), "exterior"));
        }
        for x in 0..=cols {
            walls.push(wall((x * 3, 0), (x * 3, rows * 3), "interior"));
        }
        for x in 0..cols {
            for y in 0..rows {
                let (x0, y0) = (x * 3, y * 3);
                walls.push(wall((x0, y0), (x0 + 1, y0 + 1), "glass"));
                walls.push(wall((x0 + 3, y0 + 3), (x0 + 2, y0 + 2), "glass"));
                walls.push(wall((x0 + 3, y0), (x0 + 2, y0 + 1), "glass"));
                walls.push(wall((x0, y0 + 3), (x0 + 1, y0 + 2), "glass"));
                opening(f, (x0, y0 + 1), (x0, y0 + 3), "window");
                if f == 0 || y > 0 {
                    opening(f, (x0 + 1, y0), (x0 + 2, y0), "door");
                }
            }
            if f == 0 {
                opening(f, (x * 3, 9), (x * 3 + 2, 9), "window");
            }
        }
        floors.push(FloorData { height_dm: 30, walls });
    }
    let next_opening = openings.len() as u32;
    let data = ShellData {
        version: VERSION,
        site: vec![Rect::new(0, 0, 84, 12)],
        locked: false,
        max_floors: 4,
        floors,
        openings,
        rooms: Vec::new(),
        next_room: 0,
        next_opening,
    };
    Shell::from_data(&kit(), &data).expect("large site")
}

#[test]
fn j95_j96_large_site() {
    let k = kit();
    let s = large();
    let walls: usize = (0..4).map(|f| s.walls(f).len()).sum();
    assert!(walls >= 2000, "{walls} walls");
    assert_eq!(s.rooms().count(), 324);
    assert!(s.openings().count() >= 400);
    let data = s.to_data();
    let input = CheckInput::default();
    let runs = if cfg!(debug_assertions) { 2 } else { 100 };

    let t = Instant::now();
    for _ in 0..runs {
        let b = Shell::from_data(&k, &data).unwrap();
        std::hint::black_box(b.check(&k, &input));
    }
    let full = t.elapsed() / runs;

    let t = Instant::now();
    for i in 0..runs {
        let mut b = s.clone();
        let x = 3 * (i as i32 % 25);
        b.add_wall(&k, 0, (x, 1), (x + 1, 1), "glass").unwrap_or_default();
        std::hint::black_box(&b);
    }
    let one = t.elapsed() / runs;

    let bytes = s.to_ron().len();
    println!(
        "large site: {walls} walls, {} rooms, {} openings; rooms and check {full:?}, one wall {one:?}, {bytes} bytes",
        s.rooms().count(),
        s.openings().count()
    );
    assert!(bytes < 2 * 1024 * 1024);
    if !cfg!(debug_assertions) {
        assert!(full.as_millis() <= 20, "rooms and check took {full:?}");
        assert!(one.as_micros() <= 2000, "one wall took {one:?}");
    }
}

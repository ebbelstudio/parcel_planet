//! The street net of generated towns on the building grid of the planet.

use content::ContentSet;
use protocol::*;
use serde_json::json;
use sim::Game;
use sim::town::{BlockKind, CityStreets, RoadClass, RoadSegment, RoadUse};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

fn content() -> Arc<ContentSet> {
    static CONTENT: OnceLock<Arc<ContentSet>> = OnceLock::new();
    CONTENT
        .get_or_init(|| {
            Arc::new(
                ContentSet::load_repo_default()
                    .expect("valid content")
                    .content,
            )
        })
        .clone()
}

fn game() -> &'static Game {
    static GAME: OnceLock<Game> = OnceLock::new();
    GAME.get_or_init(|| {
        let mut s = GameSettings::new(5, SetupId::new("small_test").unwrap());
        s.cities = Some(4);
        s.citizens = Some(60_000);
        Game::new(s, content()).expect("game starts").0
    })
}

fn at(st: &CityStreets, n: u32) -> (i64, i64) {
    let n = st.nodes[n as usize];
    (i64::from(n.x_dm), i64::from(n.y_dm))
}

/// Every street runs along a row or a column of the grid and takes up
/// whole cells: both its edges lie on cell lines
/// (docs/konzepte/bauraster.md). The only other streets are diagonals at
/// 45 degrees.
#[test]
fn streets_run_along_the_grid_in_whole_cells() {
    let g = game();
    let sg = &g.worldgen().streets;
    let cell = 20;
    for st in &g.state().streets {
        assert!(st.segments.len() > 50, "a town has streets");
        for s in &st.segments {
            let (a, b) = (at(st, s.a), at(st, s.b));
            let (dx, dy) = ((a.0 - b.0).abs(), (a.1 - b.1).abs());
            // A diagonal street runs through the corners of cells.
            if dx == dy && dx > 0 {
                continue;
            }
            assert!(
                (dx == 0) != (dy == 0),
                "street from {a:?} to {b:?} runs neither along a row nor a column"
            );
            let half = i64::from(CityStreets::width_dm(sg, s.class)) / 2;
            let axis = if a.0 == b.0 { a.0 } else { a.1 };
            assert_eq!(
                (axis - half).rem_euclid(cell),
                0,
                "edge of the street from {a:?} to {b:?} off the cell lines"
            );
        }
    }
}

/// Streets that end on the same street meet exactly opposite each other
/// or at least a large block apart, and most junctions are T-junctions.
/// Only main roads end blind, where they leave the town.
#[test]
fn junctions_keep_apart_and_only_main_roads_end_blind() {
    let g = game();
    let apart = i64::from(g.worldgen().streets.junction_apart_m) * 10;
    for st in &g.state().streets {
        let mut arms: Vec<Vec<RoadClass>> = vec![Vec::new(); st.nodes.len()];
        for s in &st.segments {
            arms[s.a as usize].push(s.class);
            arms[s.b as usize].push(s.class);
        }
        let (mut tees, mut crossings) = (0, 0);
        // Junctions on every grid line: (column?, coordinate) to places.
        let mut lines: BTreeMap<(bool, i64), Vec<i64>> = BTreeMap::new();
        for (n, a) in arms.iter().enumerate() {
            let p = at(st, n as u32);
            match a.len() {
                1 => assert_eq!(a[0], RoadClass::Main, "a street ends blind at {p:?}"),
                3 => tees += 1,
                4 => crossings += 1,
                _ => {}
            }
            if a.len() >= 3 {
                lines.entry((true, p.0)).or_default().push(p.1);
                lines.entry((false, p.1)).or_default().push(p.0);
            }
        }
        // Junctions on one line that a street joins.
        for s in &st.segments {
            let (a, b) = (at(st, s.a), at(st, s.b));
            if arms[s.a as usize].len() >= 3 && arms[s.b as usize].len() >= 3 {
                let len = (a.0 - b.0).abs() + (a.1 - b.1).abs();
                assert!(len >= apart, "junctions {a:?} and {b:?} are {len} dm apart");
            }
        }
        assert!(
            tees > 3 * crossings,
            "{tees} T-junctions, {crossings} crossings"
        );
        assert!(lines.len() > 10);
    }
}

/// The land between the streets is a rectangle of the grid for most
/// blocks and made of such rectangles for nearly all of them (a block
/// around a bend or beside a block it was joined with), and its depth is
/// a whole number of double cells, so two rows of plots back to back
/// are equally deep.
#[test]
fn blocks_are_rectangles_of_whole_cells() {
    let g = game();
    let sg = &g.worldgen().streets;
    let widest = i64::from(CityStreets::width_dm(sg, RoadClass::Main));
    for st in &g.state().streets {
        let (mut all, mut rect) = (0, 0);
        let mut depths: Vec<i64> = Vec::new();
        for b in st.blocks.iter().filter(|b| b.kind != BlockKind::Market) {
            all += 1;
            let mut o: Vec<(i64, i64)> = Vec::new();
            for (i, &p) in b.outline.iter().enumerate() {
                let k = b.outline.len();
                let (a, c) = (b.outline[(i + k - 1) % k], b.outline[(i + 1) % k]);
                let straight = (a.0 == p.0 && p.0 == c.0) || (a.1 == p.1 && p.1 == c.1);
                if !straight {
                    o.push((i64::from(p.0), i64::from(p.1)));
                }
            }
            if o.len() != 4 {
                continue;
            }
            rect += 1;
            let w = o.iter().map(|p| p.0).max().unwrap() - o.iter().map(|p| p.0).min().unwrap();
            let h = o.iter().map(|p| p.1).max().unwrap() - o.iter().map(|p| p.1).min().unwrap();
            depths.push(w.min(h));
        }
        assert!(
            rect * 100 >= all * 65,
            "{rect} of {all} blocks are rectangles"
        );
        let parts = st
            .blocks
            .iter()
            .filter(|b| b.kind != BlockKind::Market && !b.cells.is_empty())
            .count();
        assert!(
            parts * 100 >= all * 90,
            "{parts} of {all} blocks are made of rectangles of cells"
        );
        for b in &st.blocks {
            for (i, c) in b.cells.iter().enumerate() {
                let r = c.rect;
                assert!(r.w_dm >= 160 && r.h_dm >= 160, "part {r:?} is a scrap");
                assert!(
                    b.cells[..i].iter().all(|o| {
                        let o = o.rect;
                        o.x_dm + o.w_dm <= r.x_dm
                            || r.x_dm + r.w_dm <= o.x_dm
                            || o.y_dm + o.h_dm <= r.y_dm
                            || r.y_dm + r.h_dm <= o.y_dm
                    }),
                    "parts of a block overlap at {r:?}"
                );
            }
        }
        depths.sort_unstable();
        // Axis to axis: the building land and at most a main road.
        let (lo, hi) = (depths[depths.len() / 10], depths[depths.len() * 9 / 10]);
        assert!(lo >= 400, "shallow blocks: {lo} dm");
        assert!(hi <= 2000 + widest, "deep blocks: {hi} dm");
    }
}

/// Larger towns can have diagonal streets (docs/konzepte/bauraster.md):
/// from a corner of the market at 45 degrees through a quarter. The
/// streets of the quarter end on it like a herringbone, well apart, and
/// the blocks beside it are rectangles of cells with one corner cut off.
#[test]
fn diagonals_cut_corners_off_rectangles_of_cells() {
    let mut c = (*content()).clone();
    for w in c.worldgen.values_mut() {
        w.streets.net.diagonal_min_population = 15_000;
        w.streets.net.diagonals = (1, 2);
    }
    let mut s = GameSettings::new(5, SetupId::new("small_test").unwrap());
    s.cities = Some(4);
    s.citizens = Some(60_000);
    let g = Game::new(s, Arc::new(c)).expect("game starts").0;
    let apart = i64::from(g.worldgen().streets.junction_apart_m) * 10;
    let (mut slanted, mut cut_blocks, mut opened) = (0, 0, 0);
    let mut longest = 0;
    let square_cut = g.worldgen().streets.net.square_cut_m as i32 / 2 * 2 * 10;
    for st in &g.state().streets {
        let mut arms = vec![0; st.nodes.len()];
        for s in &st.segments {
            arms[s.a as usize] += 1;
            arms[s.b as usize] += 1;
        }
        for s in &st.segments {
            let (a, b) = (at(st, s.a), at(st, s.b));
            let (dx, dy) = ((a.0 - b.0).abs(), (a.1 - b.1).abs());
            assert!(
                dx == 0 || dy == 0 || dx == dy,
                "street from {a:?} to {b:?} runs at an odd angle"
            );
            if dx == dy {
                slanted += 1;
                assert_eq!(s.class, RoadClass::Street);
                // Junctions along the diagonal keep apart.
                if arms[s.a as usize] >= 3 && arms[s.b as usize] >= 3 {
                    assert!(
                        2 * dx * dx >= apart * apart,
                        "junctions {a:?} and {b:?} on a diagonal are too close"
                    );
                }
            }
            if arms[s.a as usize] == 1 || arms[s.b as usize] == 1 {
                assert_eq!(
                    s.class,
                    RoadClass::Main,
                    "a street ends blind at {a:?} or {b:?}"
                );
            }
        }
        // Nearly every block beside a diagonal is a rectangle of cells
        // with a cut corner, however many streets end on its slant.
        let beside: Vec<_> = st
            .blocks
            .iter()
            // (a canal or a railway line between its quays is no land)
            .filter(|b| !matches!(b.kind, BlockKind::Water | BlockKind::Rails))
            .filter(|b| {
                let k = b.outline.len();
                (0..k).any(|i| {
                    let (p, q) = (b.outline[i], b.outline[(i + 1) % k]);
                    p.0 != q.0 && (p.0 - q.0).abs() == (p.1 - q.1).abs()
                })
            })
            .collect();
        let whole = beside.iter().filter(|b| b.cell.is_some()).count();
        assert!(
            whole * 10 >= beside.len() * 9,
            "{whole} of {} blocks beside a diagonal are cut rectangles",
            beside.len()
        );
        for cell in st.blocks.iter().filter_map(|b| b.cell.as_ref()) {
            let cuts: Vec<usize> = (0..4).filter(|&k| cell.cut[k] > 0).collect();
            if cuts.is_empty() {
                assert!(cell.diagonals.iter().all(Option::is_none));
                continue;
            }
            assert_eq!(cuts.len(), 1, "one corner is cut off: {cell:?}");
            let k = cuts[0];
            let leg = i32::from(cell.cut[k]);
            assert_eq!(leg % 20, 0, "legs in whole cells: {cell:?}");
            // At the corner of the market or of a small square the cut
            // is short and no street runs along it.
            if cell.diagonals[k].is_none() {
                assert_eq!(leg, square_cut, "{cell:?}");
                opened += 1;
                continue;
            }
            cut_blocks += 1;
            longest = longest.max(leg);
            assert!(leg <= cell.rect.w_dm.min(cell.rect.h_dm), "{cell:?}");
            // A trapezoid keeps a side along its upper street.
            assert!(cell.rect.w_dm.max(cell.rect.h_dm) - leg >= 300, "{cell:?}");
            let side = cell.diagonals[k].expect("the street at the cut");
            assert_eq!(side.class, RoadClass::Street);
        }
    }
    assert!(slanted >= 8, "{slanted} stretches of diagonal streets");
    assert!(cut_blocks >= 8, "{cut_blocks} blocks with a corner cut off");
    println!("{opened} corners cut off at the market and the squares");
    // A band at a diagonal is split into rows even where the streets
    // from the other side leave few places free: no triangle as deep as
    // a whole band is left, with a middle no plot reaches (was up to 388 m).
    println!("longest leg cut off at a diagonal: {longest} dm");
    assert!(longest <= 1200, "a block loses {longest} dm to a diagonal");
    assert!(opened >= 4, "{opened} corners open up a market or a square");
}

/// Keith, 09.12.2026: towns are not built in blocks only. Outside the
/// core some lanes end in a square to turn in, with a footpath on to the
/// street behind, and some streets turn a corner where a street between
/// two blocks was left out. All of it stays on the grid.
#[test]
fn the_net_is_loosened_up_outside_the_core() {
    let g = game();
    let (mut paths, mut bends, mut streets) = (0, 0, 0);
    for st in &g.state().streets {
        let at = |i: u32| at(st, i);
        let mut arms: Vec<Vec<&RoadSegment>> = vec![Vec::new(); st.nodes.len()];
        for s in &st.segments {
            arms[s.a as usize].push(s);
            arms[s.b as usize].push(s);
            let (a, b) = (at(s.a), at(s.b));
            assert!(
                s.usage != RoadUse::Footpath || (a.0 == b.0) != (a.1 == b.1),
                "footpath from {a:?} to {b:?} off the grid"
            );
        }
        streets += st.segments.len();
        for (n, arms) in arms.iter().enumerate() {
            let path: Vec<_> = arms
                .iter()
                .filter(|s| s.usage == RoadUse::Footpath)
                .collect();
            if path.len() == 1 && arms.len() == 2 {
                // The end of a cul-de-sac: lane and path in one line.
                let other = |s: &RoadSegment| at(if s.a as usize == n { s.b } else { s.a });
                let (p, q, o) = (other(arms[0]), other(arms[1]), at(n as u32));
                assert!(
                    (p.0 == o.0 && q.0 == o.0) || (p.1 == o.1 && q.1 == o.1),
                    "footpath leaves the cul-de-sac at {o:?} round a corner"
                );
                assert!(arms.iter().all(|s| s.class == RoadClass::Lane));
                paths += 1;
            } else if arms.len() == 2 {
                let other = |s: &RoadSegment| at(if s.a as usize == n { s.b } else { s.a });
                let (p, q, o) = (other(arms[0]), other(arms[1]), at(n as u32));
                if (p.0 == o.0) != (q.0 == o.0) && (p.1 == o.1) != (q.1 == o.1) {
                    bends += 1;
                }
            }
        }
    }
    println!("{paths} culs-de-sac with a footpath, {bends} bends, {streets} segments");
    assert!(paths >= 6, "{paths} culs-de-sac in four towns");
    assert!(bends >= 120, "{bends} streets turn a corner in four towns");
}

/// A town that reaches a seam of the building grid ends there: no
/// building land lies across the seam, no street runs beyond it, and the
/// seam itself is a street (docs/konzepte/bauraster.md).
#[test]
fn a_street_runs_along_a_seam_and_no_land_lies_across_it() {
    // Towns large enough that one of them reaches a seam.
    let mut s = GameSettings::new(5, SetupId::new("small_test").unwrap());
    s.cities = Some(4);
    s.citizens = Some(100_000);
    let g = Game::new(s, content()).expect("game starts").0;
    let row = i64::from(g.worldgen().build_grid.module_m) * 10;
    let charts = g.query("world.charts", &json!({})).unwrap();
    let mut along = 0;
    for (i, st) in g.state().streets.iter().enumerate() {
        let seam = &charts["charts"][i]["rows_to_seam"];
        let south = -seam["south"].as_i64().unwrap() * row;
        let north = (seam["north"].as_i64().unwrap() + 1) * row;
        // No street ends blind on a seam: it meets the street along it.
        let mut arms = vec![0; st.nodes.len()];
        for s in &st.segments {
            arms[s.a as usize] += 1;
            arms[s.b as usize] += 1;
        }
        for (n, &k) in arms.iter().enumerate() {
            let q = at(st, n as u32);
            assert!(
                k != 1 || (q.1 != south && q.1 != north),
                "city {i}: a street ends blind on a seam at {q:?}"
            );
        }
        for r in st
            .blocks
            .iter()
            .flat_map(|b| b.cells.iter().map(|c| c.rect))
        {
            let (y0, y1) = (i64::from(r.y_dm), i64::from(r.y_dm + r.h_dm));
            assert!(
                south < y0 && y1 < north,
                "city {i}: land from {y0} to {y1} at a seam ({south}, {north})"
            );
        }
        for s in &st.segments {
            let (a, b) = (at(st, s.a), at(st, s.b));
            assert!(
                south <= a.1.min(b.1) && a.1.max(b.1) <= north,
                "city {i}: street from {a:?} to {b:?} beyond a seam ({south}, {north})"
            );
            if a.1 == b.1 && (a.1 == south || a.1 == north) {
                assert_eq!(s.class, RoadClass::Street);
                along += 1;
            }
        }
    }
    println!("{along} stretches of street along a seam");
    assert!(along > 0, "no town reaches a seam");
}

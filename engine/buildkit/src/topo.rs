//! Rooms from walls: the faces of the planar graph of unit steps.
//!
//! Every half step (point, direction) lies on exactly one boundary cycle;
//! walking with the face on the left, the next step at a point is the
//! first one clockwise from the way back. Counter-clockwise cycles (area
//! above 0) bound a room; every connected group of walls has one outer
//! cycle (area 0 or below). A group that lies inside a room is a hole of
//! that room.

use crate::Pt;
use crate::geom::{self, SEED_SCALE, StepKey, add, area2, bbox, winding};
use std::collections::BTreeMap;

/// A room as found, before it gets its id.
#[derive(Clone, Debug)]
pub(crate) struct RoomGeo {
    pub outline: Vec<Pt>,
    pub holes: Vec<Vec<Pt>>,
    pub area_half_m2: u64,
    pub perimeter_mm: u64,
    /// A point inside, near the first corner, in 1/64 m.
    pub seed: (i64, i64),
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Topo {
    pub verts: Vec<Pt>,
    pub masks: Vec<u8>,
    /// Cycle of each half step, `verts.len() * 8`.
    he_cycle: Vec<u32>,
    /// Room on the left of each cycle; `None` is outside.
    cycle_room: Vec<Option<u32>>,
    pub rooms: Vec<RoomGeo>,
    /// Outer outlines of the wall groups not inside a room, counter-clockwise.
    pub outlines: Vec<Vec<Pt>>,
}

impl Topo {
    pub fn vert(&self, p: Pt) -> Option<usize> {
        self.verts.binary_search_by(|q| (q.1, q.0).cmp(&(p.1, p.0))).ok()
    }

    pub fn mask(&self, p: Pt) -> u8 {
        self.vert(p).map_or(0, |i| self.masks[i])
    }

    /// Room (index in `rooms`) on the left of the half step from `p` in
    /// direction `d`, `None` for outside. The step must exist.
    pub fn left_of(&self, p: Pt, d: u8) -> Option<u32> {
        let i = self.vert(p)?;
        let c = self.he_cycle[i * 8 + d as usize];
        self.cycle_room.get(c as usize).copied().flatten()
    }

    pub fn build(steps: &BTreeMap<StepKey, u16>) -> Topo {
        let mut verts: Vec<Pt> = Vec::with_capacity(steps.len() + 4);
        for &(p, d) in steps.keys() {
            verts.push(p);
            verts.push(add(p, d));
        }
        verts.sort_by_key(|p| (p.1, p.0));
        verts.dedup();
        let mut t = Topo {
            masks: vec![0; verts.len()],
            he_cycle: vec![u32::MAX; verts.len() * 8],
            verts,
            ..Topo::default()
        };
        for &(p, d) in steps.keys() {
            let a = t.vert(p).unwrap_or_default();
            let b = t.vert(add(p, d)).unwrap_or_default();
            t.masks[a] |= 1 << d;
            t.masks[b] |= 1 << (d + 4);
        }

        // Boundary cycles.
        let mut cycles: Vec<Vec<Pt>> = Vec::new();
        for vi in 0..t.verts.len() {
            for d in 0..8u8 {
                if t.masks[vi] & (1 << d) == 0 || t.he_cycle[vi * 8 + d as usize] != u32::MAX {
                    continue;
                }
                let id = cycles.len() as u32;
                let mut cyc = Vec::new();
                let (mut ci, mut cd) = (vi, d);
                loop {
                    t.he_cycle[ci * 8 + cd as usize] = id;
                    cyc.push(t.verts[ci]);
                    let q = add(t.verts[ci], cd);
                    let qi = t.vert(q).unwrap_or_default();
                    let back = (cd + 4) % 8;
                    let m = t.masks[qi];
                    let nd = (1..=8u8)
                        .map(|k| (back + 8 - k % 8) % 8)
                        .find(|&nd| m & (1 << nd) != 0)
                        .unwrap_or(back);
                    ci = qi;
                    cd = nd;
                    if ci == vi && cd == d {
                        break;
                    }
                }
                cycles.push(cyc);
            }
        }
        let areas: Vec<i64> = cycles.iter().map(|c| area2(c)).collect();

        // Connected groups of walls.
        let mut parent: Vec<usize> = (0..t.verts.len()).collect();
        fn find(p: &mut [usize], mut x: usize) -> usize {
            while p[x] != x {
                p[x] = p[p[x]];
                x = p[x];
            }
            x
        }
        for &(p, d) in steps.keys() {
            let a = t.vert(p).unwrap_or_default();
            let b = t.vert(add(p, d)).unwrap_or_default();
            let (ra, rb) = (find(&mut parent, a), find(&mut parent, b));
            if ra != rb {
                parent[ra.max(rb)] = ra.min(rb);
            }
        }
        let comp_of = |parent: &mut Vec<usize>, p: Pt, t: &Topo| -> usize {
            let i = t.vert(p).unwrap_or_default();
            find(parent, i)
        };
        let cycle_comp: Vec<usize> = cycles.iter().map(|c| comp_of(&mut parent, c[0], &t)).collect();

        // Room cycles with their boxes, and the outer cycle of each group.
        let positive: Vec<usize> = (0..cycles.len()).filter(|&c| areas[c] > 0).collect();
        let boxes: Vec<(Pt, Pt)> = positive.iter().map(|&c| bbox(&cycles[c])).collect();
        let mut outer: BTreeMap<usize, usize> = BTreeMap::new();
        for c in 0..cycles.len() {
            if areas[c] <= 0 {
                outer.entry(cycle_comp[c]).or_insert(c);
            }
        }
        // Innermost room cycle of another group around each group.
        let mut enclosing: BTreeMap<usize, usize> = BTreeMap::new();
        for (&comp, &oc) in &outer {
            let p = cycles[oc][0];
            let mut best: Option<(i64, usize)> = None;
            for (k, &pc) in positive.iter().enumerate() {
                if cycle_comp[pc] == comp {
                    continue;
                }
                let (lo, hi) = boxes[k];
                if p.0 < lo.0 || p.0 > hi.0 || p.1 < lo.1 || p.1 > hi.1 {
                    continue;
                }
                if winding(&cycles[pc], 1, (p.0 as i64, p.1 as i64)) != 0
                    && best.is_none_or(|(a, _)| areas[pc] < a)
                {
                    best = Some((areas[pc], pc));
                }
            }
            if let Some((_, pc)) = best {
                enclosing.insert(comp, pc);
            }
        }

        // Rooms, sorted by their outline.
        let mut rooms: Vec<(RoomGeo, usize)> = positive
            .iter()
            .map(|&pc| {
                let outline = geom::simplify(&cycles[pc]);
                let holes: Vec<Vec<Pt>> = enclosing
                    .iter()
                    .filter(|(_, e)| **e == pc)
                    .map(|(comp, _)| geom::simplify(&cycles[outer[comp]]))
                    .filter(|h| h.len() >= 3)
                    .collect();
                let hole_area: i64 = holes.iter().map(|h| area2(h).abs()).sum();
                let perimeter_mm = geom::perimeter_mm(&outline)
                    + holes.iter().map(|h| geom::perimeter_mm(h)).sum::<u64>();
                let seed = seed_of(&outline);
                (
                    RoomGeo {
                        area_half_m2: (areas[pc] - hole_area).max(0) as u64,
                        outline,
                        holes,
                        perimeter_mm,
                        seed,
                    },
                    pc,
                )
            })
            .collect();
        rooms.sort_by(|a, b| {
            let ka: Vec<(i32, i32)> = a.0.outline.iter().map(|p| (p.1, p.0)).collect();
            let kb: Vec<(i32, i32)> = b.0.outline.iter().map(|p| (p.1, p.0)).collect();
            ka.cmp(&kb)
        });
        let mut room_of_cycle: BTreeMap<usize, u32> = BTreeMap::new();
        for (i, (_, pc)) in rooms.iter().enumerate() {
            room_of_cycle.insert(*pc, i as u32);
        }
        t.cycle_room = (0..cycles.len())
            .map(|c| {
                if areas[c] > 0 {
                    room_of_cycle.get(&c).copied()
                } else {
                    enclosing
                        .get(&cycle_comp[c])
                        .and_then(|pc| room_of_cycle.get(pc).copied())
                }
            })
            .collect();
        t.rooms = rooms.into_iter().map(|(r, _)| r).collect();

        // Outlines of the groups that stand free.
        let mut outlines = Vec::new();
        for (comp, &oc) in &outer {
            if enclosing.contains_key(comp) || areas[oc] == 0 {
                continue;
            }
            let mut s = geom::simplify(&cycles[oc]);
            s.reverse();
            for mut lp in geom::split_pinches(&s) {
                if area2(&lp) > 0 {
                    if let Some(i) = lp.iter().enumerate().min_by_key(|(_, p)| (p.1, p.0)).map(|(i, _)| i) {
                        lp.rotate_left(i);
                    }
                    outlines.push(lp);
                }
            }
        }
        outlines.sort_by_key(|o| o.iter().map(|p| (p.1, p.0)).collect::<Vec<_>>());
        t.outlines = outlines;
        t
    }
}

/// A point inside a counter-clockwise outline, 1/64 m from no wall: near
/// the first corner, turned about 7° left of the first edge. Walls run
/// only at multiples of 45° through raster points, so none passes there.
pub(crate) fn seed_of(outline: &[Pt]) -> (i64, i64) {
    let (Some(&c), Some(&n)) = (outline.first(), outline.get(1)) else {
        return (0, 0);
    };
    let v = ((n.0 - c.0).signum() as i64, (n.1 - c.1).signum() as i64);
    (
        c.0 as i64 * SEED_SCALE + 8 * v.0 - v.1,
        c.1 as i64 * SEED_SCALE + 8 * v.1 + v.0,
    )
}

/// Is the point (1/`scale` m) inside the room (not on a wall)?
pub(crate) fn room_contains(room: &RoomGeo, scale: i64, p: (i64, i64)) -> bool {
    winding(&room.outline, scale, p) != 0 && room.holes.iter().all(|h| winding(h, scale, p) == 0)
}

/// Is the point (1/`scale` m) on a unit step?
pub(crate) fn on_wall(steps: &BTreeMap<StepKey, u16>, topo: &Topo, scale: i64, p: (i64, i64)) -> bool {
    let (cx, cy) = (p.0.div_euclid(scale), p.1.div_euclid(scale));
    let (lx, ly) = (p.0.rem_euclid(scale), p.1.rem_euclid(scale));
    let (Ok(cx), Ok(cy)) = (i32::try_from(cx), i32::try_from(cy)) else {
        return false;
    };
    let has = |k: StepKey| steps.contains_key(&k);
    match (lx == 0, ly == 0) {
        (true, true) => topo.mask((cx, cy)) != 0,
        (true, false) => has(((cx, cy), 2)) || (lx == ly && has(((cx, cy), 1))),
        (false, true) => has(((cx, cy), 0)) || (lx + ly == scale && has(((cx + 1, cy), 3))),
        (false, false) => {
            (lx == ly && has(((cx, cy), 1))) || (lx + ly == scale && has(((cx + 1, cy), 3)))
        }
    }
}


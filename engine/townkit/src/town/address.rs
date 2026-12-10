//! Street names and house numbers (Keith 09.12.2026): a street is a chain
//! of segments of one class that runs on through its junctions without a
//! sharp turn; it gets a language-neutral name from the city's syllables,
//! unique in its city. Houses are numbered along the street from its first
//! end: odd on the left, even on the right. Every plot has its number,
//! built on or not, so numbers never change while a town grows.
//!
//! Derived from the streets when a game is assembled, never saved.
//! Integer only: decimetres, squared lengths, `isqrt`.

use super::{CityStreets, RoadClass};
use crate::rng::roll_below;
use std::collections::HashSet;

/// A named street of a city.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Street {
    pub name: String,
    pub class: RoadClass,
    /// Segments from the first end to the last, each with whether it runs
    /// from `a` to `b` along the street.
    pub segments: Vec<(u32, bool)>,
}

/// Addresses of one city.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Addresses {
    pub streets: Vec<Street>,
    /// Street of each segment.
    pub street_of: Vec<u32>,
    /// Street and house number of each plot.
    pub plot: Vec<(u32, u32)>,
}

/// Stream of the street name rolls, apart from every other stream.
const STREET_STREAM: u64 = 0x5354_5245;
/// A street runs on through a junction when it turns less than 45°.
const MAX_TURN_COS2_NUM: i128 = 1;
const MAX_TURN_COS2_DEN: i128 = 2;

impl Addresses {
    pub fn build(st: &CityStreets, seed: u64, syllables: &[String], parts: (u8, u8)) -> Addresses {
        let n = st.segments.len();
        let node = |i: u32| {
            let p = st.nodes[i as usize];
            (i64::from(p.x_dm), i64::from(p.y_dm))
        };
        let mut at: Vec<Vec<u32>> = vec![Vec::new(); st.nodes.len()];
        for (i, s) in st.segments.iter().enumerate() {
            at[s.a as usize].push(i as u32);
            at[s.b as usize].push(i as u32);
        }
        let mut street_of = vec![u32::MAX; n];
        let mut streets = Vec::new();
        // the segment that goes on from `seg` at node `via`, straightest first
        let next = |seg: u32, via: u32, street_of: &[u32]| -> Option<u32> {
            let s = &st.segments[seg as usize];
            let from = if s.a == via { s.b } else { s.a };
            let (p, q) = (node(from), node(via));
            let d1 = (q.0 - p.0, q.1 - p.1);
            let l1 = i128::from(d1.0 * d1.0 + d1.1 * d1.1);
            let mut best: Option<(u32, i128, i128)> = None;
            for &c in &at[via as usize] {
                let t = &st.segments[c as usize];
                if c == seg || street_of[c as usize] != u32::MAX || t.class != s.class {
                    continue;
                }
                let to = node(if t.a == via { t.b } else { t.a });
                let d2 = (to.0 - q.0, to.1 - q.1);
                let dot = i128::from(d1.0 * d2.0 + d1.1 * d2.1);
                let l2 = i128::from(d2.0 * d2.0 + d2.1 * d2.1);
                // cos² of the turn = dot² / (l1 l2), at least 1/2
                if dot <= 0 || dot * dot * MAX_TURN_COS2_DEN < MAX_TURN_COS2_NUM * l1 * l2 {
                    continue;
                }
                // straightest: largest dot² / l2
                if best.is_none_or(|(_, bd, bl)| dot * dot * bl > bd * bd * l2) {
                    best = Some((c, dot, l2));
                }
            }
            best.map(|b| b.0)
        };
        let mut names = HashSet::new();
        for start in 0..n as u32 {
            if street_of[start as usize] != u32::MAX {
                continue;
            }
            let id = streets.len() as u32;
            street_of[start as usize] = id;
            let s0 = &st.segments[start as usize];
            let mut chain = std::collections::VecDeque::from([(start, true)]);
            // on from b, then back from a
            for forward in [true, false] {
                let (mut seg, mut via) = (start, if forward { s0.b } else { s0.a });
                while let Some(c) = next(seg, via, &street_of) {
                    street_of[c as usize] = id;
                    let t = &st.segments[c as usize];
                    let along = t.a == via; // runs away from `via`
                    let far = if along { t.b } else { t.a };
                    if forward {
                        chain.push_back((c, along));
                    } else {
                        chain.push_front((c, !along));
                    }
                    (seg, via) = (c, far);
                }
            }
            let name = (0..64u64)
                .map(|attempt| roll_name(seed, u64::from(st.city), u64::from(id), attempt, syllables, parts))
                .find(|n| !names.contains(n))
                .unwrap_or_else(|| roll_name(seed, u64::from(st.city), u64::from(id), 0, syllables, parts));
            names.insert(name.clone());
            streets.push(Street { name, class: s0.class, segments: chain.into_iter().collect() });
        }
        // house numbers: position along the street, side of the street
        let mut sides: Vec<[Vec<(i64, u32)>; 2]> = vec![[Vec::new(), Vec::new()]; streets.len()];
        let mut start_of = vec![0i64; n];
        for street in &streets {
            let mut run = 0i64;
            for &(seg, _) in &street.segments {
                start_of[seg as usize] = run;
                let s = &st.segments[seg as usize];
                let (a, b) = (node(s.a), node(s.b));
                run += ((a.0 - b.0).pow(2) + (a.1 - b.1).pow(2)).unsigned_abs().isqrt() as i64;
            }
        }
        let fwd_of: Vec<bool> = {
            let mut v = vec![true; n];
            for street in &streets {
                for &(seg, fwd) in &street.segments {
                    v[seg as usize] = fwd;
                }
            }
            v
        };
        for (pi, p) in st.plots.iter().enumerate() {
            let seg = p.segment as usize;
            if seg >= n {
                continue;
            }
            let s = &st.segments[seg];
            let (mut a, mut b) = (node(s.a), node(s.b));
            if !fwd_of[seg] {
                std::mem::swap(&mut a, &mut b);
            }
            let d = (b.0 - a.0, b.1 - a.1);
            let len = ((d.0 * d.0 + d.1 * d.1).unsigned_abs().isqrt() as i64).max(1);
            let r = (i64::from(p.x_dm) - a.0, i64::from(p.y_dm) - a.1);
            let along = (r.0 * d.0 + r.1 * d.1) / len;
            let left = d.0 * r.1 - d.1 * r.0 > 0;
            sides[street_of[seg] as usize][usize::from(!left)].push((start_of[seg] + along, pi as u32));
        }
        let mut plot = vec![(u32::MAX, 0u32); st.plots.len()];
        for (street, sides) in sides.iter_mut().enumerate() {
            for (side, list) in sides.iter_mut().enumerate() {
                list.sort_unstable();
                for (k, &(_, pi)) in list.iter().enumerate() {
                    // left odd 1, 3, 5 …; right even 2, 4, 6 …
                    plot[pi as usize] = (street as u32, 2 * k as u32 + 1 + side as u32);
                }
            }
        }
        Addresses { streets, street_of, plot }
    }

    /// Street and house number of a plot.
    pub fn of_plot(&self, plot: u32) -> Option<(&Street, u32)> {
        let &(s, n) = self.plot.get(plot as usize)?;
        Some((self.streets.get(s as usize)?, n))
    }
}

fn roll_name(seed: u64, city: u64, street: u64, attempt: u64, syllables: &[String], (min, max): (u8, u8)) -> String {
    let key = street | (attempt << 32);
    let span = u64::from(max.saturating_sub(min)) + 1;
    let count = u64::from(min) + roll_below(seed, STREET_STREAM ^ city, key, 0, span);
    let mut name = String::new();
    for k in 0..count {
        name.push_str(&syllables[roll_below(seed, STREET_STREAM ^ city, key, 1 + k, syllables.len() as u64) as usize]);
    }
    let mut chars = name.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::town::{RoadNode, RoadSegment, RoadUse};

    fn seg(a: u32, b: u32, class: RoadClass) -> RoadSegment {
        RoadSegment { a, b, class, usage: RoadUse::default(), bridge: false, stage: 0, built: true }
    }

    #[test]
    fn straight_runs_are_one_street_and_corners_split() {
        // 0 - 1 - 2 straight east, 1 - 3 north (a side street), 2 - 4 a
        // right angle north: the main run 0-1-2 is one street.
        let st = CityStreets {
            city: 0,
            face: 0,
            square: None,
            centre_radius_dm: 0,
            canals: vec![],
            rails: vec![],
            parks: vec![],
            nodes: vec![
                RoadNode { x_dm: 0, y_dm: 0 },
                RoadNode { x_dm: 1000, y_dm: 0 },
                RoadNode { x_dm: 2000, y_dm: 50 },
                RoadNode { x_dm: 1000, y_dm: 1000 },
                RoadNode { x_dm: 2000, y_dm: 1050 },
            ],
            segments: vec![seg(0, 1, RoadClass::Street), seg(1, 2, RoadClass::Street), seg(1, 3, RoadClass::Street), seg(2, 4, RoadClass::Street)],
            blocks: vec![],
            plots: vec![],
        };
        let syl: Vec<String> = ["ka", "lo", "ver", "ta", "mi"].iter().map(|s| s.to_string()).collect();
        let a = Addresses::build(&st, 7, &syl, (2, 3));
        assert_eq!(a.street_of[0], a.street_of[1]);
        assert_ne!(a.street_of[0], a.street_of[2]);
        assert_ne!(a.street_of[1], a.street_of[3]);
        let names: HashSet<&String> = a.streets.iter().map(|s| &s.name).collect();
        assert_eq!(names.len(), a.streets.len(), "names are unique in a city");
        assert_eq!(a, Addresses::build(&st, 7, &syl, (2, 3)), "same seed, same names");
    }
}

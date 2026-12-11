//! Packing boxes into a cell grid: the cargo space of a van, a roll cage, a
//! container. Every box is a whole number of cells long, wide and high; a
//! box may be turned (all six axis orders), never tilted. Boxes never
//! overlap and never stick out.
//!
//! Engine crate: no game knowledge and no dependency on game crates
//! (guard: `crates/guards/tests/workspace.rs`). Integers only; the same
//! boxes in the same order always land in the same cells.
//!
//! Rule of `Space::place`: the box goes to the lowest free position, ordered
//! by level (`z`, bottom first), then row (`y`, front first), then cell
//! (`x`, left first), in the first of its orientations that reaches that
//! position (`orientations`). The game decides the order of the boxes.

#![deny(clippy::float_arithmetic)]

use serde::{Deserialize, Serialize};

/// Size of a box or a space in cells: `x` along the rows, `y` across,
/// `z` up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Dims {
    pub x: u8,
    pub y: u8,
    pub z: u8,
}

impl Dims {
    pub const fn new(x: u8, y: u8, z: u8) -> Self {
        Self { x, y, z }
    }

    /// Number of cells.
    pub const fn volume(self) -> u32 {
        self.x as u32 * self.y as u32 * self.z as u32
    }

    /// A box without a cell in some direction (a flat letter).
    pub const fn is_empty(self) -> bool {
        self.x == 0 || self.y == 0 || self.z == 0
    }
}

/// A box in a space: its lowest corner and its size as placed (turned).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Placed {
    pub at: [u8; 3],
    pub size: Dims,
}

/// The distinct orientations of a box, in a fixed order: as given first,
/// then the other axis orders. A cube has one, a box with two equal sides
/// three, any other box six.
pub fn orientations(d: Dims) -> Vec<Dims> {
    let all = [
        Dims::new(d.x, d.y, d.z),
        Dims::new(d.y, d.x, d.z),
        Dims::new(d.x, d.z, d.y),
        Dims::new(d.z, d.x, d.y),
        Dims::new(d.y, d.z, d.x),
        Dims::new(d.z, d.y, d.x),
    ];
    let mut out: Vec<Dims> = Vec::with_capacity(6);
    for o in all {
        if !out.contains(&o) {
            out.push(o);
        }
    }
    out
}

/// A cell grid with its occupied cells. Rows run along `x` and are kept as
/// bit masks, so a space is at most `MAX_X` cells long.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Space {
    dims: Dims,
    /// One mask per row, index `z * dims.y + y`; bit `x` set = occupied.
    rows: Vec<u64>,
    used: u32,
}

/// Mask of `len` cells starting at `x`.
#[inline]
fn run(x: u8, len: u8) -> u64 {
    let ones = if len >= 64 { u64::MAX } else { (1u64 << len) - 1 };
    ones << x
}

impl Space {
    /// Longest row a space can have.
    pub const MAX_X: u8 = 64;

    /// An empty space. Panics if it is longer than `MAX_X`.
    pub fn new(dims: Dims) -> Self {
        assert!(dims.x <= Self::MAX_X, "a space is at most {} cells long", Self::MAX_X);
        Self {
            dims,
            rows: vec![0; usize::from(dims.y) * usize::from(dims.z)],
            used: 0,
        }
    }

    pub fn dims(&self) -> Dims {
        self.dims
    }

    pub fn used_cells(&self) -> u32 {
        self.used
    }

    pub fn free_cells(&self) -> u32 {
        self.dims.volume() - self.used
    }

    #[inline]
    fn row(&self, y: u8, z: u8) -> usize {
        usize::from(z) * usize::from(self.dims.y) + usize::from(y)
    }

    /// Whether `size` fits at `at`: inside the space and on free cells only.
    pub fn fits(&self, at: [u8; 3], size: Dims) -> bool {
        if size.is_empty() {
            return false;
        }
        let [x, y, z] = at;
        if u16::from(x) + u16::from(size.x) > u16::from(self.dims.x)
            || u16::from(y) + u16::from(size.y) > u16::from(self.dims.y)
            || u16::from(z) + u16::from(size.z) > u16::from(self.dims.z)
        {
            return false;
        }
        let m = run(x, size.x);
        (z..z + size.z).all(|zz| (y..y + size.y).all(|yy| self.rows[self.row(yy, zz)] & m == 0))
    }

    /// Put a box at a given place. Returns false (and changes nothing) if it
    /// does not fit there.
    pub fn put(&mut self, p: Placed) -> bool {
        if !self.fits(p.at, p.size) {
            return false;
        }
        self.mark(p, true);
        true
    }

    /// Take a placed box out again. Panics if its cells are not occupied.
    pub fn take(&mut self, p: Placed) {
        let m = run(p.at[0], p.size.x);
        for z in p.at[2]..p.at[2] + p.size.z {
            for y in p.at[1]..p.at[1] + p.size.y {
                let r = self.row(y, z);
                assert!(self.rows[r] & m == m, "taking a box that is not there");
            }
        }
        self.mark(p, false);
    }

    fn mark(&mut self, p: Placed, set: bool) {
        let m = run(p.at[0], p.size.x);
        for z in p.at[2]..p.at[2] + p.size.z {
            for y in p.at[1]..p.at[1] + p.size.y {
                let r = self.row(y, z);
                if set {
                    self.rows[r] |= m;
                } else {
                    self.rows[r] &= !m;
                }
            }
        }
        if set {
            self.used += p.size.volume();
        } else {
            self.used -= p.size.volume();
        }
    }

    /// First free position of one orientation, in `(z, y, x)` order.
    fn first_fit(&self, s: Dims) -> Option<[u8; 3]> {
        let d = self.dims;
        if s.is_empty() || s.x > d.x || s.y > d.y || s.z > d.z {
            return None;
        }
        // positions where a run of `s.x` free cells starts, in a row union
        let last_x = d.x - s.x;
        let starts_mask = run(0, last_x + 1);
        for z in 0..=d.z - s.z {
            for y in 0..=d.y - s.y {
                let mut union = 0u64;
                for zz in z..z + s.z {
                    for yy in y..y + s.y {
                        union |= self.rows[self.row(yy, zz)];
                    }
                }
                let free = !union;
                let mut starts = free & starts_mask;
                for k in 1..s.x {
                    starts &= free >> k;
                }
                if starts != 0 {
                    return Some([starts.trailing_zeros() as u8, y, z]);
                }
            }
        }
        None
    }

    /// Place a box at the lowest free position (see the crate rule). Returns
    /// where it went, or `None` if it fits nowhere; then nothing changes.
    pub fn place(&mut self, size: Dims) -> Option<Placed> {
        if size.volume() > self.free_cells() {
            return None;
        }
        let mut best: Option<Placed> = None;
        for o in orientations(size) {
            if let Some(at) = self.first_fit(o) {
                let key = [at[2], at[1], at[0]];
                if best.is_none_or(|b| key < [b.at[2], b.at[1], b.at[0]]) {
                    best = Some(Placed { at, size: o });
                }
            }
        }
        let p = best?;
        self.mark(p, true);
        Some(p)
    }
}

/// Pack boxes in the given order into an empty space. Each entry is where
/// the box went or `None` if it did not fit; later boxes may still fit into
/// gaps.
pub fn pack(dims: Dims, boxes: &[Dims]) -> Vec<Option<Placed>> {
    let mut space = Space::new(dims);
    boxes.iter().map(|b| space.place(*b)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlap(a: &Placed, b: &Placed) -> bool {
        (0..3).all(|i| {
            let (sa, sb) = (
                [a.size.x, a.size.y, a.size.z][i],
                [b.size.x, b.size.y, b.size.z][i],
            );
            a.at[i] < b.at[i] + sb && b.at[i] < a.at[i] + sa
        })
    }

    fn check(dims: Dims, placed: &[Placed]) {
        for (i, p) in placed.iter().enumerate() {
            assert!(u16::from(p.at[0]) + u16::from(p.size.x) <= u16::from(dims.x));
            assert!(u16::from(p.at[1]) + u16::from(p.size.y) <= u16::from(dims.y));
            assert!(u16::from(p.at[2]) + u16::from(p.size.z) <= u16::from(dims.z));
            for q in &placed[i + 1..] {
                assert!(!overlap(p, q), "{p:?} overlaps {q:?}");
            }
        }
    }

    #[test]
    fn orientations_are_distinct_and_start_as_given() {
        assert_eq!(orientations(Dims::new(2, 2, 2)), vec![Dims::new(2, 2, 2)]);
        assert_eq!(orientations(Dims::new(4, 2, 2)).len(), 3);
        let o = orientations(Dims::new(1, 2, 3));
        assert_eq!(o.len(), 6);
        assert_eq!(o[0], Dims::new(1, 2, 3));
    }

    #[test]
    fn exact_fill_leaves_no_gap_and_one_more_does_not_fit() {
        let dims = Dims::new(8, 4, 4);
        let boxes = vec![Dims::new(4, 2, 2); 8];
        let r = pack(dims, &boxes);
        assert!(r.iter().all(Option::is_some));
        let mut s = Space::new(dims);
        for b in &boxes {
            s.place(*b).unwrap();
        }
        assert_eq!(s.free_cells(), 0);
        assert_eq!(s.place(Dims::new(1, 1, 1)), None);
    }

    #[test]
    fn too_many_boxes_never_overlap_or_stick_out() {
        let dims = Dims::new(24, 12, 4);
        for list in [
            vec![Dims::new(4, 4, 4); 30],
            [Dims::new(2, 1, 2), Dims::new(4, 2, 4), Dims::new(2, 2, 2), Dims::new(4, 4, 4)].repeat(20),
            [Dims::new(4, 2, 2), Dims::new(2, 1, 2)].repeat(100),
        ] {
            let r = pack(dims, &list);
            let placed: Vec<Placed> = r.iter().flatten().copied().collect();
            assert!(placed.len() < list.len(), "the lists are bigger than the space");
            let used: u32 = placed.iter().map(|p| p.size.volume()).sum();
            assert!(used <= dims.volume());
            check(dims, &placed);
        }
    }

    #[test]
    fn a_box_turns_to_fit() {
        let mut s = Space::new(Dims::new(2, 8, 1));
        let p = s.place(Dims::new(8, 2, 1)).expect("turned");
        assert_eq!(p.size, Dims::new(2, 8, 1));
        assert_eq!(s.place(Dims::new(1, 1, 2)), None, "never sticks out at the top");
    }

    #[test]
    fn take_frees_the_cells() {
        let mut s = Space::new(Dims::new(4, 4, 1));
        let p = s.place(Dims::new(4, 4, 1)).unwrap();
        assert_eq!(s.place(Dims::new(1, 1, 1)), None);
        s.take(p);
        assert_eq!(s.free_cells(), 16);
        assert!(s.put(p));
        assert!(!s.put(p), "the same cells twice");
    }

    #[test]
    fn same_boxes_same_cells() {
        let dims = Dims::new(24, 12, 4);
        let list = [Dims::new(2, 1, 2), Dims::new(4, 4, 4), Dims::new(4, 2, 2)].repeat(30);
        assert_eq!(pack(dims, &list), pack(dims, &list));
    }

    #[test]
    fn longest_space_uses_all_64_cells() {
        let mut s = Space::new(Dims::new(64, 1, 1));
        let p = s.place(Dims::new(64, 1, 1)).unwrap();
        assert_eq!(p.at, [0, 0, 0]);
        assert_eq!(s.free_cells(), 0);
    }
}

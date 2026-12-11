//! Delivery districts and the order of stops (C-01, C-03 to C-05, C-28).
//!
//! A site splits the addresses it serves into as many districts as it has
//! delivery vehicles: sorted by the compass angle from the site, then cut
//! into slices of nearly equal size, so each district is one piece of cake
//! around the site. Inside a district the dispatcher drives to the nearest
//! open address next. Everything is integer and ordered by building id on
//! ties, so the same addresses always give the same districts and tours.
//!
//! Open (spur-c.md, "Noch auszuarbeiten"): districts by quarters of the
//! postal code once track A gives every address a quarter, and a command
//! to change them by hand.

use protocol::BuildingId;

/// An address on the chart of its city, in metres.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Address {
    pub building: BuildingId,
    pub x_m: i32,
    pub y_m: i32,
}

/// Split `addresses` around `(cx, cy)` into `n` districts (district 0 to
/// n-1). Each address is in exactly one district; with at least `n`
/// addresses no district is empty. Returns the district of each address in
/// the input order.
pub fn split(cx: i32, cy: i32, addresses: &[Address], n: u16) -> Vec<u16> {
    let n = usize::from(n.max(1));
    let mut order: Vec<(i64, BuildingId, usize)> = addresses
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let angle = det::trig::angle_of(i64::from(a.x_m - cx), i64::from(a.y_m - cy));
            (angle, a.building, i)
        })
        .collect();
    order.sort_unstable();
    let mut out = vec![0u16; addresses.len()];
    let len = order.len();
    for (rank, (_, _, i)) in order.into_iter().enumerate() {
        out[i] = (rank * n / len.max(1)) as u16;
    }
    out
}

fn dist2(ax: i32, ay: i32, bx: i32, by: i32) -> i64 {
    let (dx, dy) = (i64::from(ax - bx), i64::from(ay - by));
    dx * dx + dy * dy
}

/// The order of stops: from the site always to the nearest address not yet
/// visited (ties by building id). Returns the addresses in driving order.
pub fn order(cx: i32, cy: i32, stops: &[Address]) -> Vec<BuildingId> {
    let mut left: Vec<Address> = stops.to_vec();
    left.sort_unstable_by_key(|a| a.building);
    left.dedup_by_key(|a| a.building);
    let mut out = Vec::with_capacity(left.len());
    let (mut x, mut y) = (cx, cy);
    while !left.is_empty() {
        let (k, _) = left
            .iter()
            .enumerate()
            .min_by_key(|(_, a)| (dist2(x, y, a.x_m, a.y_m), a.building))
            .expect("not empty");
        let a = left.remove(k);
        out.push(a.building);
        (x, y) = (a.x_m, a.y_m);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(n: i32) -> Vec<Address> {
        let mut v = Vec::new();
        for i in 0..n {
            for j in 0..n {
                v.push(Address {
                    building: BuildingId((i * n + j) as u32),
                    x_m: i * 20 - n * 10,
                    y_m: j * 20 - n * 10,
                });
            }
        }
        v
    }

    /// C-03: every address in exactly one district, none empty.
    #[test]
    fn every_address_in_one_district_none_empty() {
        let a = grid(10);
        for n in [1u16, 2, 3, 7] {
            let d = split(0, 0, &a, n);
            assert_eq!(d.len(), a.len());
            for k in 0..n {
                assert!(d.contains(&k), "district {k} of {n} is empty");
            }
            assert!(d.iter().all(|&k| k < n));
        }
    }

    /// C-05: same input, same districts and same order.
    #[test]
    fn same_addresses_same_tour() {
        let a = grid(8);
        assert_eq!(split(3, -4, &a, 3), split(3, -4, &a, 3));
        assert_eq!(order(3, -4, &a), order(3, -4, &a));
    }

    /// C-04: an address with several shipments is one stop.
    #[test]
    fn one_stop_per_address() {
        let mut a = grid(3);
        a.push(a[4]);
        a.push(a[4]);
        let o = order(0, 0, &a);
        assert_eq!(o.len(), 9);
    }

    #[test]
    fn nearest_first() {
        let a = vec![
            Address { building: BuildingId(1), x_m: 100, y_m: 0 },
            Address { building: BuildingId(2), x_m: 10, y_m: 0 },
            Address { building: BuildingId(3), x_m: 50, y_m: 0 },
        ];
        assert_eq!(order(0, 0, &a), vec![BuildingId(2), BuildingId(3), BuildingId(1)]);
    }
}

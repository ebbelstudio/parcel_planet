//! Where parcels sit: tiers to sizes and the stack on a doorstep.

use bevy::prelude::*;
use procgen::cargo::ParcelTier;

/// What a shipment of a tier looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Look {
    Letter,
    Parcel(ParcelTier),
}

impl Look {
    /// The look of a tier id of `content/parcels/tiers`; `None` for an unknown one.
    pub fn of(tier: &str) -> Option<Self> {
        if tier == "letter" {
            return Some(Look::Letter);
        }
        ParcelTier::ALL.into_iter().find(|t| t.key() == tier).map(Look::Parcel)
    }
}

/// Offsets of parcels on a doorstep, in the door's frame: x along the front
/// (right of the door seen from outside), y up from the ground, z out from the
/// door to the parcel's centre. `sizes` are width, height, depth; the result
/// keeps their order. The biggest stand on the ground side by side, `per_row`
/// of them, the smaller ones go on top of the column they fall into, so a
/// bigger parcel is never on a smaller one (the tiers shrink in every edge).
pub fn doorstep_stack(sizes: &[[f32; 3]], out_m: f32, gap_m: f32, per_row: usize) -> Vec<Vec3> {
    let per_row = per_row.max(1);
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    let volume = |s: &[f32; 3]| s[0] * s[1] * s[2];
    order.sort_by(|&a, &b| volume(&sizes[b]).total_cmp(&volume(&sizes[a])).then(a.cmp(&b)));
    // the ground row: widths side by side, centred on the door
    let ground: Vec<usize> = order.iter().copied().take(per_row).collect();
    let row_w: f32 = ground.iter().map(|&i| sizes[i][0]).sum::<f32>() + gap_m * ground.len().saturating_sub(1) as f32;
    let mut column_x = Vec::with_capacity(ground.len());
    let mut x = -row_w / 2.0;
    for &i in &ground {
        column_x.push(x + sizes[i][0] / 2.0);
        x += sizes[i][0] + gap_m;
    }
    let mut height = vec![0.0f32; ground.len()];
    let mut out = vec![Vec3::ZERO; sizes.len()];
    for (k, &i) in order.iter().enumerate() {
        let col = k % ground.len().max(1);
        let [_, h, d] = sizes[i];
        out[i] = Vec3::new(column_x[col], height[col], out_m + d / 2.0);
        height[col] += h;
    }
    out
}

/// Places of a queue in the door's frame (x right seen from outside, z out):
/// the first stands `first_m` in front of the door, every next one
/// `spacing_m` further out; past `max_straight` places the line turns along
/// the front to the right, so a long queue stays on the sidewalk and never
/// runs into the house.
// drawn once site.info names the queue (asked of track 0)
#[allow(dead_code)]
pub fn queue_line(count: usize, first_m: f32, spacing_m: f32, max_straight: usize) -> Vec<Vec3> {
    let straight = max_straight.max(1);
    (0..count)
        .map(|i| {
            if i < straight {
                Vec3::new(0.0, 0.0, first_m + spacing_m * i as f32)
            } else {
                let along = (i - straight + 1) as f32;
                Vec3::new(spacing_m * along, 0.0, first_m + spacing_m * (straight - 1) as f32)
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kit() -> procgen::Kit {
        procgen::Kit::load(&std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).expect("procgen kit")
    }

    /// N-07: the tier sizes are the values of procgen.ron and grow from XS to XL.
    #[test]
    fn tier_sizes_come_from_the_kit_and_grow() {
        let kit = kit();
        let mut last = [0.0f32; 3];
        for t in ParcelTier::ALL {
            let s = t.size(&kit);
            let k = t.key();
            assert_eq!(s, [kit.num(&format!("parcel.{k}.w")), kit.num(&format!("parcel.{k}.h")), kit.num(&format!("parcel.{k}.d"))]);
            assert!(s.iter().zip(last).all(|(a, b)| *a >= b), "{k} smaller than the tier before");
            last = s;
        }
        assert_eq!(Look::of("letter"), Some(Look::Letter));
        assert_eq!(Look::of("xl"), Some(Look::Parcel(ParcelTier::Xl)));
        assert_eq!(Look::of("pallet"), None);
    }

    /// N-30: parcels on one doorstep do not run into each other, the bigger below.
    #[test]
    fn parcels_on_a_doorstep_stack_without_overlap() {
        let kit = kit();
        let tiers = [ParcelTier::S, ParcelTier::Xl, ParcelTier::Xs, ParcelTier::M, ParcelTier::L];
        let sizes: Vec<[f32; 3]> = tiers.iter().map(|t| t.size(&kit)).collect();
        let at = doorstep_stack(&sizes, 0.35, 0.04, 2);
        let boxes: Vec<(Vec3, Vec3)> = at
            .iter()
            .zip(&sizes)
            .map(|(p, s)| (Vec3::new(p.x - s[0] / 2.0, p.y, p.z - s[2] / 2.0), Vec3::new(p.x + s[0] / 2.0, p.y + s[1], p.z + s[2] / 2.0)))
            .collect();
        for (i, a) in boxes.iter().enumerate() {
            assert!(a.0.z >= 0.35 - 1e-5, "parcel {i} reaches into the door");
            for b in &boxes[i + 1..] {
                let overlap = (0..3).all(|k| a.0[k] < b.1[k] - 1e-5 && b.0[k] < a.1[k] - 1e-5);
                assert!(!overlap, "{a:?} and {b:?} overlap");
            }
        }
        // everything above the ground rests on a bigger parcel of its column
        for (i, p) in at.iter().enumerate() {
            if p.y > 0.0 {
                let below = at.iter().enumerate().find(|(j, q)| *j != i && (q.x - p.x).abs() < 1e-5 && (q.y + sizes[*j][1] - p.y).abs() < 1e-5);
                let (j, _) = below.expect("rests on something");
                assert!(sizes[j][0] >= sizes[i][0] && sizes[j][2] >= sizes[i][2], "{i} on smaller {j}");
            }
        }
        assert!(doorstep_stack(&[], 0.35, 0.04, 2).is_empty());
    }

    /// N-13, N-14: queue places keep their spacing, never overlap and stay out of the house.
    #[test]
    fn a_queue_keeps_its_spacing_and_stays_in_front_of_the_door() {
        for count in [0, 5, 15] {
            let line = queue_line(count, 1.0, 0.8, 6);
            assert_eq!(line.len(), count);
            for w in line.windows(2) {
                assert!((w[0].distance(w[1]) - 0.8).abs() < 1e-4, "{w:?}");
            }
            for (i, a) in line.iter().enumerate() {
                assert!(a.z >= 1.0 - 1e-5, "place {i} inside the house");
                assert!(line[i + 1..].iter().all(|b| a.distance(*b) >= 0.8 - 1e-4));
            }
        }
    }
}

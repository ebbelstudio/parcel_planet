//! Painted bays on a yard or hall floor: roll cage place, container place,
//! van and truck places and the dock bay in front of a dock gate. Lines lie
//! flat `road.paint_lift` above the height the caller gives and stay inside
//! the bay's rectangle; bays in a row share their dividing lines.

use crate::kit::Kit;
use crate::mesh::Mesh;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bay {
    RollCage,
    Container,
    Van,
    Truck,
    Dock,
}

impl Bay {
    pub const ALL: [Bay; 5] = [Bay::RollCage, Bay::Container, Bay::Van, Bay::Truck, Bay::Dock];

    pub fn key(self) -> &'static str {
        match self {
            Bay::RollCage => "roll_cage",
            Bay::Container => "container",
            Bay::Van => "vehicle_van",
            Bay::Truck => "vehicle_truck",
            Bay::Dock => "dock",
        }
    }

    /// Width (x) and length (z) in metres, from `chain.bay_<key>_w` and `_l`.
    pub fn size(self, kit: &Kit) -> [f32; 2] {
        [kit.num(&format!("chain.bay_{}_w", self.key())), kit.num(&format!("chain.bay_{}_l", self.key()))]
    }

    fn color(self, kit: &Kit) -> u8 {
        kit.color(if self == Bay::Container { "chain.bay_frame" } else { "chain.bay_line" })
    }
}

/// One bay centred on the origin, `y` the floor height under it.
pub fn bay(kit: &Kit, kind: Bay, y: f32) -> Mesh {
    bay_row(kit, kind, 1, y)
}

/// `n` bays side by side along +X, the row centred on the origin; the lines
/// between neighbours are drawn once.
pub fn bay_row(kit: &Kit, kind: Bay, n: usize, y: f32) -> Mesh {
    let mut m = Mesh::new();
    let [w, l] = kind.size(kit);
    let n = n.max(1);
    let (lw, c) = (kit.num("chain.bay_line"), kind.color(kit));
    let y = y + kit.num("road.paint_lift");
    let (x0, x1, z0, z1) = (-w * n as f32 / 2.0, w * n as f32 / 2.0, -l / 2.0, l / 2.0);
    let mut rect = |a: f32, b: f32, za: f32, zb: f32| {
        m.quad([a, y, za], [a, y, zb], [b, y, zb], [b, y, za], c);
    };
    rect(x0, x1, z0, z0 + lw);
    rect(x0, x1, z1 - lw, z1);
    for i in 0..=n {
        let x = (x0 + w * i as f32).clamp(x0 + lw / 2.0, x1 - lw / 2.0);
        rect(x - lw / 2.0, x + lw / 2.0, z0 + lw, z1 - lw);
    }
    m
}

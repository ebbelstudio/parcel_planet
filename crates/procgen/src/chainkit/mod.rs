//! Pieces of the shipment chain built from code (track M of the chain
//! plan): openings for walls (door, window, roll gate, dock gate with ramp,
//! shopfront), the dressing that shows a firm (awning, partner sign, flag at
//! the gate) and the painted bays of a yard. The counter, shelf, letter box,
//! letter tray and letter line are in [`crate::post`].
//!
//! Firm colour: faces in a firm's colour use the colour slot `firm_primary`
//! (or `firm_secondary`), never a palette colour, so one mesh serves every
//! firm: the GLB names the material `firm_primary`, and the view recolours
//! the slot ([`crate::kit::Palette::slot`], `Mesh::recolor`). Logos and
//! lettering are never geometry or texture; a `socket_logo_*` or
//! `socket_sign` marks the flat face a decal goes on.
//!
//! Units metres, +Y up, front +Z, pivot bottom centre. An opening stands on
//! the floor of its storey (y = 0) with the outer wall face at z = 0; the
//! wall itself (and the hole in it) belongs to the shell.

mod bays;
mod dressing;
mod openings;

pub use bays::{bay, bay_row, Bay};
pub use dressing::{awning, firm_flag, partner_sign};
pub use openings::{dock_gate, door, roll_gate, roll_gate_curtain, shopfront, window, Opening};

use crate::kit::Kit;
use crate::mesh::Mesh;
use crate::rng::Rng;

/// Every piece of this module once, for the gallery (ids `pg_shell_*`,
/// `pg_firm_*`, `pg_slot_*`).
pub fn gallery(kit: &Kit, mut add: impl FnMut(String, &dyn Fn() -> Mesh)) {
    add("pg_shell_door".into(), &|| door(kit).merged(0.0));
    add("pg_shell_door_open".into(), &|| door(kit).merged(1.0));
    add("pg_shell_window".into(), &|| window(kit).merged(0.0));
    add("pg_shell_roll_gate".into(), &|| roll_gate(kit).merged(0.0));
    add("pg_shell_roll_gate_open".into(), &|| roll_gate(kit).merged(0.7));
    add("pg_shell_dock_gate".into(), &|| dock_gate(kit).merged(0.0));
    add("pg_shell_shopfront".into(), &|| shopfront(kit).merged(0.0));
    add("pg_firm_awning".into(), &|| grounded(awning(kit, kit.num("chain.shop_w"))));
    add("pg_firm_partner_sign".into(), &|| grounded(partner_sign(kit)));
    add("pg_firm_flag".into(), &|| firm_flag(kit, 0.6, 1.0));
    for b in Bay::ALL {
        add(format!("pg_slot_{}", b.key()), &|| bay(kit, b, 0.0));
    }
}

/// A wall-mounted piece moved up to stand on y = 0, for the gallery.
fn grounded(mut m: Mesh) -> Mesh {
    let lift = m.bounds().map_or(0.0, |b| -b.min[1]);
    m.deform(|p| [p[0], p[1] + lift, p[2]]);
    m
}

/// sRGB tone of the state post of state `state`: each state post shows its
/// own yellow (Keith, 10.12.2026). The tones lie evenly between the hue and
/// lightness spreads around the role `chain.state_post` (data
/// `chain.state_tones`, `chain.state_hue_spread` in degrees,
/// `chain.state_light_spread`); which tone a state gets follows from the
/// world seed and the state, so neighbours seldom share one. The view puts
/// it into the slot `firm_primary` of everything the state post owns.
pub fn state_post_tone(kit: &Kit, seed: u64, state: u64) -> [u8; 3] {
    let tones = kit.num("chain.state_tones").max(1.0) as usize;
    // a shuffled order of the tones for this world, state i takes tone order[i]
    let mut order: Vec<usize> = (0..tones).collect();
    let mut rng = Rng::for_object(seed, "state_post_tone", &[]);
    for i in (1..order.len()).rev() {
        order.swap(i, rng.below(i + 1));
    }
    let i = order[(state as usize) % tones];
    let f = if tones == 1 { 0.5 } else { i as f32 / (tones - 1) as f32 };
    let [r, g, b] = kit.palette.srgb[usize::from(kit.palette.resolve(kit.color("chain.state_post")))];
    let (h, s, l) = rgb_to_hsl([r, g, b]);
    let hue = h + (f - 0.5) * 2.0 * kit.num("chain.state_hue_spread");
    // the lightness walks the other way round, so tones differ in two ways
    let light = (l + (0.5 - f) * 2.0 * kit.num("chain.state_light_spread")).clamp(0.0, 1.0);
    hsl_to_rgb(hue, s, light)
}

fn rgb_to_hsl([r, g, b]: [u8; 3]) -> (f32, f32, f32) {
    let (r, g, b) = (f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) / 2.0;
    let d = max - min;
    if d < 1e-6 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, s, l)
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> [u8; 3] {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (hp.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let q = |v: f32| ((v + m).clamp(0.0, 1.0) * 255.0).round() as u8;
    [q(r), q(g), q(b)]
}

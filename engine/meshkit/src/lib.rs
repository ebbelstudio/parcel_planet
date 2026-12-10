//! Procedural low-poly mesh kit (engine crate, no game knowledge).
//!
//! Low-poly pieces built from code wherever shape follows rules: roads and
//! markings, boundaries, poles and lamps, track, fields, ground cover,
//! rivers and bridges, town details, building sites and decay, terminal and
//! airport ground works, clouds, smoke, rain, sea and ship motion. Games add
//! their own pieces on top (Parcel Planet: `crates/procgen`).
//!
//! Rules:
//! - Engine-free: plain mesh data ([`mesh::Mesh`]), the view turns it into
//!   engine meshes. Visual only, never game state.
//! - Deterministic: every object draws its randomness from (world seed,
//!   kind, keys) ([`rng::Rng::for_object`]).
//! - Palette colours and shape values from data ([`kit::Kit`]: by default
//!   `assets/pipeline/palette.json` and `assets/pipeline/procgen.ron` under
//!   the asset root).
//! - Units metres, +Y up, front +Z, pivot bottom centre.

// Geometry builders take positions, sizes and colours as plain arguments;
// bundling them into structs would only hide what a call draws.
#![allow(clippy::too_many_arguments)]

pub mod glb;
pub mod infra;
pub mod kit;
pub mod linear;
pub mod mesh;
pub mod nature;
pub mod pattern;
pub mod paving;
pub mod rng;
pub mod roads;
pub mod sea;
pub mod site;
pub mod sky;
pub mod town;
pub mod water;

pub use kit::Kit;
pub use mesh::Mesh;

//! Procedural world elements of Parcel Planet.
//!
//! The generic part (mesh, glTF, palette kit, roads, town details, nature,
//! water, sea, sky, sites and decay, infrastructure) is the engine crate
//! `meshkit`, re-exported here; this crate adds the game's own pieces:
//! parcels and containers, conveyors, border posts, buildings, halls, estates.
//!
//! Low-poly pieces built from code instead of Meshy models wherever shape
//! follows rules: roads, boundaries, poles and lamps, track, fields, ground
//! cover, rivers and bridges, sorting-centre conveyors, building sites and decay overlays, parcels and
//! containers, terminal and airport ground works, clouds, smoke, rain, sea
//! and ship motion; and whole houses and shops, detached or in rows
//! ([`building`]) and halls for trade and industry ([`industry`]).
//!
//! Rules:
//! - Engine-free: plain mesh data ([`mesh::Mesh`]), the view turns it into
//!   engine meshes. Visual only, never game state; weather values come from
//!   the simulation (`weather.at`, `weather.storms`).
//! - Deterministic: every object draws its randomness from (world seed,
//!   kind, keys) ([`rng::Rng::for_object`]).
//! - Palette colours and shape values from data ([`kit::Kit`]:
//!   `assets/pipeline/palette.json`, `assets/pipeline/procgen.ron`).
//! - Units metres, +Y up, front +Z, pivot bottom centre, as for all models.
//!
//! In the view (Bevy), one mesh becomes one engine mesh with vertex colours
//! and a single shared material (base colour white, roughness 0.85):
//!
//! ```text
//! let mut m = bevy::mesh::Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
//! m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pg.positions.clone());
//! m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, pg.normals.clone());
//! m.insert_attribute(Mesh::ATTRIBUTE_COLOR, pg.linear_colors(&kit.palette));
//! ```
//!
//! Instanced pieces (ground cover, clouds, smoke puffs, rain streaks) are
//! built once and drawn many times from the instance lists.

// Geometry builders take positions, sizes and colours as plain arguments;
// bundling them into structs would only hide what a call draws.
#![allow(clippy::too_many_arguments)]

pub mod apron;
pub mod border;
pub mod building;
pub mod cargo;
pub mod chainkit;
pub mod estate;
pub mod conveyor;
pub mod freight;
pub mod gallery;
pub mod handheld;
pub mod industry;
pub mod post;
pub mod paving_ring;
pub mod railyard;
pub mod street;
pub mod transit;

// The generic kit lives in the engine crate meshkit; its modules keep their
// old paths here, so `procgen::mesh` and `crate::kit` still work.
pub use meshkit::{Kit, Mesh, glb, infra, kit, linear, mesh, nature, pattern, paving, rng, roads, sea, site, sky, town, water};

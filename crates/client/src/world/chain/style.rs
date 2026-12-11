//! Display values of the shipment chain view, from `crates/client/chain-style.ron`.

use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ChainStyle {
    pub classes: Classes,
    pub refresh_s: f32,
    pub doorstep: Doorstep,
    pub queue: Queue,
    pub figure: FigureSpot,
    pub letter: Letter,
    pub clips: Clips,
    pub follow_distance_m: Follow,
    pub pip: Pip,
    pub hop: Hop,
    pub roughness: f32,
    /// Radius of the ring at a selected shipment, metres.
    pub ring_m: f32,
}

/// Classes of the view-range table (`world-style.ron`) per kind of picture.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Classes {
    pub parcels: String,
    pub letters: String,
}

/// The line of citizens waiting at a counter, in front of the site's door.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Queue {
    /// First place in front of the door, metres.
    pub first_m: f32,
    /// Distance between two places, metres.
    pub spacing_m: f32,
    /// Places straight out before the line turns along the front.
    pub max_straight: usize,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Doorstep {
    /// Front edge of the first parcel to the door, metres.
    pub out_m: f32,
    /// Gap between parcels side by side, metres.
    pub gap_m: f32,
    /// Parcels standing side by side before the next goes on top.
    pub per_row: usize,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FigureSpot {
    pub out_m: f32,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Letter {
    pub thickness_m: f32,
    pub color: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Clips {
    pub carry_walk: String,
    pub carry_stand: String,
    /// A letter held in one hand while standing.
    pub letter_stand: String,
    pub empty_walk: String,
    pub empty_stand: String,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Follow {
    pub carry: f32,
    pub drive: f32,
    pub sea: f32,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Pip {
    pub width_px: u32,
    pub height_px: u32,
    pub fps: u32,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Hop {
    pub seconds: f32,
    pub height_m: f32,
}

impl ChainStyle {
    pub const SOURCE: &'static str = include_str!("../../../chain-style.ron");

    /// The built-in values, checked against the clip table and the view ranges.
    pub fn builtin(ranges: &viewrange::ViewRanges) -> Result<Self, String> {
        let style: Self = ron::from_str(Self::SOURCE).map_err(|e| format!("chain-style.ron: {e}"))?;
        style.check(ranges)?;
        Ok(style)
    }

    pub fn check(&self, ranges: &viewrange::ViewRanges) -> Result<(), String> {
        for class in [&self.classes.parcels, &self.classes.letters] {
            if !ranges.classes.contains_key(class) {
                return Err(format!("chain-style.ron: unknown view class {class}"));
            }
        }
        for clip in [&self.clips.carry_walk, &self.clips.carry_stand, &self.clips.letter_stand, &self.clips.empty_walk, &self.clips.empty_stand] {
            if super::clip(clip).is_none() {
                return Err(format!("chain-style.ron: unknown clip {clip}"));
            }
        }
        if self.doorstep.per_row == 0 || self.refresh_s <= 0.0 || self.queue.spacing_m <= 0.0 || self.queue.max_straight == 0 {
            return Err("chain-style.ron: per_row, refresh_s, queue spacing and max_straight must be above 0".into());
        }
        Ok(())
    }
}

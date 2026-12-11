//! Track B (Spur B), section S1, S2: sites, roles, rent of counters and shops, firm brand.
//!
//! Owned by track B. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).

use super::{Cx, Out, not_implemented, stub};
use crate::game::Game;
use crate::invariants::InvariantViolation;
use crate::query::QueryError;
use protocol::FirmId;
use protocol::chain::{BrandStyle, RentKind, Shift, SiteInfoView};
use protocol::{BuildingId, EventId, Reject, SiteId, Tick};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Save format of this track's state. Raise it by one whenever
/// `SiteState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 0;

/// State of track B. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteState {
    /// How each firm shows itself (`firm.set_brand`).
    pub brands: BTreeMap<FirmId, Brand>,
}

/// Brand of a firm: colour only or colour with logo, colour as 0xRRGGBB.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Brand {
    pub style: BrandStyle,
    pub color_rgb: u32,
}

/// Every tick.
pub(crate) fn step(_g: &mut Game, _tick: Tick, _out: &mut Out) {}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

/// Self-checks of this track (codes in `crate::invariants::RULES`).
pub(crate) fn check(_g: &Game, _out: &mut Vec<InvariantViolation>) {}

/// `site.rent`.
pub(crate) fn cmd_site_rent(
    _g: &mut Game,
    _cx: &mut Cx,
    _building: BuildingId,
    _kind: RentKind,
) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `site.close`.
pub(crate) fn cmd_site_close(_g: &mut Game, _cx: &mut Cx, _site: SiteId) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `site.set_hours`.
pub(crate) fn cmd_site_set_hours(
    _g: &mut Game,
    _cx: &mut Cx,
    _site: SiteId,
    _hours: &[Shift],
) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `firm.set_brand`.
pub(crate) fn cmd_firm_set_brand(
    _g: &mut Game,
    _cx: &mut Cx,
    _style: BrandStyle,
    _color_rgb: u32,
) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `query.site.info`.
pub(crate) fn query_site_info(_g: &Game, args: &Value) -> Result<Value, QueryError> {
    stub::<SiteInfoView>(args, &["site"])
}

// Events of this track: `site.rented`, `site.closed`, `firm.brand_changed`.

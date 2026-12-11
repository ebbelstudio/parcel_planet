//! Track C: tours and delivery at the door (`balance/delivery.ron`).
//!
//! Units: times in milliseconds of street time (on the clock they take
//! `street_slowdown` times longer, like everything on the street), minutes
//! of the local clock for the cut-off, chances in permille, money in cents,
//! loyalty as a whole number between `loyalty.min` and `loyalty.max`.

use crate::ContentSet;
use crate::load::Ctx;
use protocol::ids::{AddOnId, ParcelTierId};
use protocol::units::Cents;
use serde::{Deserialize, Serialize};

pub const FILE: &str = "balance/delivery.ron";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeliveryBalance {
    /// Local minute after midnight when the dispatcher closes the day's
    /// tours; what arrives later goes with the next day's tour.
    pub tour_cutoff_minute: u16,
    /// Factor from street time to game time for the work at a stop, smaller
    /// than `street_slowdown` (Keith 10.12.2026, question 29).
    pub stop_slowdown: u32,
    /// Times of the steps of a stop and of loading.
    pub times: StopTimes,
    /// What a driver carries in one walk from the vehicle to the door.
    pub carry: CarryLimit,
    /// Letters in one letter crate; a crate takes the place of a parcel
    /// of tier `letter_crate_tier`.
    pub letters_per_crate: u32,
    pub letter_crate_tier: ParcelTierId,
    /// Add-on that makes a shipment a valuable: handed over only in
    /// person, never left on the doorstep.
    pub valuable_add_on: AddOnId,
    /// Theft from the doorstep.
    pub theft: TheftBalance,
    /// Rain on parcels left outside.
    pub rain: RainBalance,
    /// Refunds of the service to the sender.
    pub refund: RefundBalance,
    /// Loyalty of recipients and senders.
    pub loyalty: LoyaltyBalance,
    /// Days a valuable waits at the counter for its recipient, then it
    /// goes back to the sender (Keith 10.12.2026, question 20).
    pub pickup_days: u32,
    /// Days a business or locker is planned in again before the shipment
    /// goes back (Keith 10.12.2026, question 33).
    pub retry_days: u32,
}

/// Only for a file that failed to load; the errors are reported.
impl Default for DeliveryBalance {
    fn default() -> Self {
        Self {
            tour_cutoff_minute: 0,
            stop_slowdown: 0,
            times: StopTimes::default(),
            carry: CarryLimit::default(),
            letters_per_crate: 0,
            letter_crate_tier: ParcelTierId::new("m").expect("valid id"),
            valuable_add_on: AddOnId::new("valuable").expect("valid id"),
            theft: TheftBalance::default(),
            rain: RainBalance::default(),
            refund: RefundBalance::default(),
            loyalty: LoyaltyBalance::default(),
            pickup_days: 0,
            retry_days: 0,
        }
    }
}

/// Step times of a stop, in milliseconds of street time.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StopTimes {
    /// Opening or closing the rear or side door of the vehicle.
    pub cargo_door_ms: u32,
    /// Finding the shipments of a stop in the cargo space.
    pub search_ms: u32,
    /// Extra search when the cargo space is not sorted in tour order.
    pub search_unsorted_ms: u32,
    /// Loading one shipment at the site in the morning or at a pickup.
    pub load_ms_per_parcel: u32,
    /// Ringing at a door.
    pub ring_ms: u32,
    /// Waiting at a door until it opens or the driver gives up.
    pub door_wait_ms: u32,
    /// Handing one parcel over at the door.
    pub hand_over_ms: u32,
    /// Putting one parcel on the doorstep.
    pub drop_ms: u32,
    /// Putting the letters of a stop into the house mailbox.
    pub mailbox_ms: u32,
    /// Handing parcels over at a ramp, per parcel.
    pub ramp_ms_per_parcel: u32,
    /// Moving a whole roll cage over a ramp.
    pub rollcage_move_ms: u32,
    /// Putting one parcel into a locker compartment or taking it out.
    pub locker_ms_per_parcel: u32,
    /// Handing one shipment over at a counter or taking it there.
    pub counter_ms_per_parcel: u32,
    /// Emptying a mailbox at the street.
    pub postbox_empty_ms: u32,
    /// Walking speed of a driver carrying parcels.
    pub carry_walk_dm_per_s: u32,
    /// Way from the parking space to the door, one direction, until the
    /// tour parks on the real parking strip (`parken.md`).
    pub curb_walk_dm: u32,
}

/// What one walk can carry: up to this volume in 125 mm cells and this
/// weight. A single parcel above the volume is carried alone.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CarryLimit {
    pub cells: u32,
    pub grams: u32,
}

/// Theft from the doorstep: chance of one passer-by for one parcel, by the
/// passer-by's wealth class (poor, middle, wealthy); a poor passer-by
/// without work uses `poor_jobless_permille`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TheftBalance {
    pub poor_jobless_permille: u32,
    pub class_permille: [u32; 3],
    /// How close to the doorstep a passer-by must come.
    pub reach_dm: u32,
}

/// Rain spoils a parcel on the doorstep after it rained at least
/// `min_precipitation` (0 to 3, `weather.at`) for `after_minutes`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RainBalance {
    pub min_precipitation: u8,
    pub after_minutes: u32,
}

/// Refund to the sender: postage back plus a flat amount by tier; more
/// for valuables. A rain damage pays `damage_permille` of that.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RefundBalance {
    pub flat: Vec<TierCents>,
    pub valuable_extra: Cents,
    pub damage_permille: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TierCents {
    pub tier: ParcelTierId,
    pub cents: Cents,
}

/// Loyalty: range, start value and the change after a delivery.
///
/// Change = time part + kind part. Time part: `time_weight * (expected -
/// actual) / expected`, at most `time_weight` up and `time_cap` down.
/// Kind part: one value per way of delivery and per condition.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoyaltyBalance {
    pub min: i32,
    pub max: i32,
    pub start: i32,
    pub time_weight: i32,
    pub time_cap: i32,
    /// Expected time from acceptance to delivery by distance: same city,
    /// same country, abroad.
    pub expected_minutes: [u32; 3],
    pub handed_over: i32,
    pub mailbox: i32,
    pub ramp: i32,
    pub pickup_point: i32,
    pub doorstep_taken_in: i32,
    pub damaged: i32,
    pub stolen: i32,
}

pub(crate) fn load(ctx: &mut Ctx<'_>) -> DeliveryBalance {
    ctx.read_single(FILE).map(|(v, _)| v).unwrap_or_default()
}

pub(crate) fn validate(ctx: &mut Ctx<'_>, c: &ContentSet) {
    let d = &c.chain.delivery;
    if d.tour_cutoff_minute >= 24 * 60 {
        ctx.file_error(FILE, "tour_cutoff_minute", "a minute of the day is below 1440");
    }
    let t = &d.times;
    for (field, v) in [
        ("times.cargo_door_ms", t.cargo_door_ms),
        ("times.search_ms", t.search_ms),
        ("times.search_unsorted_ms", t.search_unsorted_ms),
        ("times.load_ms_per_parcel", t.load_ms_per_parcel),
        ("times.ring_ms", t.ring_ms),
        ("stop_slowdown", d.stop_slowdown),
        ("times.door_wait_ms", t.door_wait_ms),
        ("times.hand_over_ms", t.hand_over_ms),
        ("times.drop_ms", t.drop_ms),
        ("times.mailbox_ms", t.mailbox_ms),
        ("times.ramp_ms_per_parcel", t.ramp_ms_per_parcel),
        ("times.rollcage_move_ms", t.rollcage_move_ms),
        ("times.locker_ms_per_parcel", t.locker_ms_per_parcel),
        ("times.counter_ms_per_parcel", t.counter_ms_per_parcel),
        ("times.postbox_empty_ms", t.postbox_empty_ms),
        ("times.carry_walk_dm_per_s", t.carry_walk_dm_per_s),
        ("times.curb_walk_dm", t.curb_walk_dm),
        ("carry.cells", d.carry.cells),
        ("carry.grams", d.carry.grams),
        ("letters_per_crate", d.letters_per_crate),
        ("rain.after_minutes", d.rain.after_minutes),
        ("pickup_days", d.pickup_days),
        ("retry_days", d.retry_days),
    ] {
        if v == 0 {
            ctx.file_error(FILE, field, "must be greater than 0");
        }
    }
    let th = &d.theft;
    for (field, v) in [
        ("theft.poor_jobless_permille", th.poor_jobless_permille),
        ("theft.class_permille[0]", th.class_permille[0]),
        ("theft.class_permille[1]", th.class_permille[1]),
        ("theft.class_permille[2]", th.class_permille[2]),
        ("refund.damage_permille", d.refund.damage_permille),
    ] {
        if v > 1000 {
            ctx.file_error(FILE, field, "a permille is at most 1000");
        }
    }
    if d.rain.min_precipitation == 0 || d.rain.min_precipitation > 3 {
        ctx.file_error(FILE, "rain.min_precipitation", "precipitation is 1 to 3");
    }
    let l = &d.loyalty;
    if !(l.min < l.max && l.min <= l.start && l.start <= l.max) {
        ctx.file_error(FILE, "loyalty", "min < max and start between them");
    }
    if l.time_weight < 0 || l.time_cap < 0 {
        ctx.file_error(FILE, "loyalty", "time_weight and time_cap are not negative");
    }
    if l.expected_minutes.contains(&0) {
        ctx.file_error(FILE, "loyalty.expected_minutes", "must be greater than 0");
    }
    // handed over >= doorstep taken in >= damaged > stolen (C-72)
    if !(l.handed_over >= l.doorstep_taken_in
        && l.doorstep_taken_in >= l.damaged
        && l.damaged > l.stolen)
    {
        ctx.file_error(
            FILE,
            "loyalty",
            "handed_over >= doorstep_taken_in >= damaged > stolen",
        );
    }
    if !c.parcel_tiers.contains_key(&d.letter_crate_tier) {
        let tier = &d.letter_crate_tier;
        ctx.file_error(FILE, "letter_crate_tier", format!("unknown parcel tier {tier}"));
    }
    if !c.add_ons.contains_key(&d.valuable_add_on) {
        ctx.file_error(FILE, "valuable_add_on", format!("unknown add-on {}", d.valuable_add_on));
    }
    for f in &d.refund.flat {
        if !c.parcel_tiers.contains_key(&f.tier) {
            ctx.file_error(FILE, "refund.flat", format!("unknown parcel tier {}", f.tier));
        }
        if f.cents < Cents::ZERO {
            ctx.file_error(FILE, "refund.flat", "a refund is not negative");
        }
    }
    for tier in c.parcel_tiers.keys() {
        if !d.refund.flat.iter().any(|f| &f.tier == tier) {
            ctx.file_error(FILE, "refund.flat", format!("no refund for tier {tier}"));
        }
    }
}

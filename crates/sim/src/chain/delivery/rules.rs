//! The rules at the door as pure functions: who may steal and whether they
//! do, when rain spoils a parcel, how much the service refunds, how loyalty
//! changes (C-58 to C-63, C-67 to C-72). The state and the events are in
//! `delivery.rs`.

use content::chain::delivery::{LoyaltyBalance, RefundBalance, TheftBalance};
use protocol::{CitizenId, ParcelId, Tick, units::Cents};

/// Stream of the theft rolls, apart from every other stream.
const THEFT_STREAM: u64 = 0x0054_4845_4654; // "THEFT"

/// A parcel on a doorstep and the people who never steal it (Keith
/// 10.12.2026, question 31: residents of the house, sender, recipient,
/// driver of the tour).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OnDoorstep {
    pub parcel: ParcelId,
    pub building: u32,
    pub sender: Option<CitizenId>,
    pub recipient: Option<CitizenId>,
    pub driver: Option<CitizenId>,
}

/// A citizen passing by: who, where they live, wealth class, with or
/// without work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Passer {
    pub citizen: CitizenId,
    pub home: u32,
    pub class: u8,
    pub jobless: bool,
}

/// Whether this passer-by may steal at all.
pub fn may_steal(p: &Passer, d: &OnDoorstep) -> bool {
    p.home != d.building
        && Some(p.citizen) != d.sender
        && Some(p.citizen) != d.recipient
        && Some(p.citizen) != d.driver
}

/// Chance in permille that this passer-by steals a parcel.
pub fn theft_permille(t: &TheftBalance, class: u8, jobless: bool) -> u32 {
    if class == 0 && jobless {
        t.poor_jobless_permille
    } else {
        t.class_permille[usize::from(class.min(2))]
    }
}

/// The fixed roll of one citizen at one parcel: the same pair always gives
/// the same answer, however often they pass (C-60).
pub fn steals(seed: u64, t: &TheftBalance, p: &Passer, d: &OnDoorstep) -> bool {
    may_steal(p, d)
        && det::roll_below(seed, THEFT_STREAM, u64::from(p.citizen.0), d.parcel.0, 1000)
            < u64::from(theft_permille(t, p.class, p.jobless))
}

/// First tick at which a parcel left at `dropped` has been in the rain for
/// `after_ticks`, looking at most `horizon_ticks` ahead in steps of
/// `step_ticks`; `rain_at(tick)` tells whether it rains hard enough then.
/// `None`: no damage within the horizon.
pub fn rain_damage_tick(
    dropped: Tick,
    after_ticks: u64,
    step_ticks: u64,
    horizon_ticks: u64,
    mut rain_at: impl FnMut(Tick) -> bool,
) -> Option<Tick> {
    let step = step_ticks.max(1);
    let mut wet_since: Option<u64> = None;
    let mut t = dropped.0;
    while t <= dropped.0 + horizon_ticks {
        if rain_at(Tick(t)) {
            let since = *wet_since.get_or_insert(t);
            if t - since >= after_ticks {
                return Some(Tick(t));
            }
        } else {
            wet_since = None;
        }
        t += step;
    }
    None
}

/// Refund to the sender for a lost parcel: postage back plus the flat amount
/// of its tier, more for a valuable; for damage `damage_permille` of that
/// (Keith 10.12.2026, question 30).
pub fn refund(r: &RefundBalance, tier: &protocol::ids::ParcelTierId, postage: Cents, valuable: bool, damaged_only: bool) -> Cents {
    let flat = r.flat.iter().find(|f| &f.tier == tier).map_or(Cents::ZERO, |f| f.cents);
    let extra = if valuable { r.valuable_extra } else { Cents::ZERO };
    let full = postage.0 + flat.0 + extra.0;
    Cents(if damaged_only { full * i64::from(r.damage_permille) / 1000 } else { full })
}

/// How far a shipment travelled: same city, same country, abroad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Distance {
    City = 0,
    Country = 1,
    Abroad = 2,
}

/// How a shipment ended for the recipient.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    HandedOver,
    Mailbox,
    Ramp,
    PickupPoint,
    DoorstepTakenIn,
    Damaged,
    Stolen,
}

/// Change of loyalty after a shipment: time part plus kind part.
/// `expected_ticks` from `expected_minutes` of the distance.
pub fn loyalty_change(l: &LoyaltyBalance, expected_ticks: u64, actual_ticks: u64, ending: Ending) -> i32 {
    let e = i64::try_from(expected_ticks.max(1)).unwrap_or(i64::MAX);
    let a = i64::try_from(actual_ticks).unwrap_or(i64::MAX);
    let w = i64::from(l.time_weight);
    let time = (w * (e - a) / e).clamp(-i64::from(l.time_cap), w) as i32;
    let kind = match ending {
        Ending::HandedOver => l.handed_over,
        Ending::Mailbox => l.mailbox,
        Ending::Ramp => l.ramp,
        Ending::PickupPoint => l.pickup_point,
        Ending::DoorstepTakenIn => l.doorstep_taken_in,
        Ending::Damaged => l.damaged,
        Ending::Stolen => l.stolen,
    };
    time + kind
}

/// A loyalty value after a change, kept inside its range.
pub fn loyalty_apply(l: &LoyaltyBalance, old: i32, change: i32) -> i32 {
    old.saturating_add(change).clamp(l.min, l.max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use content::chain::delivery::DeliveryBalance;

    fn bal() -> DeliveryBalance {
        crate::chain::tour::test_content().chain.delivery.clone()
    }

    fn doorstep(parcel: u64) -> OnDoorstep {
        OnDoorstep {
            parcel: ParcelId(parcel),
            building: 7,
            sender: Some(CitizenId(1)),
            recipient: Some(CitizenId(2)),
            driver: Some(CitizenId(3)),
        }
    }

    fn passer(c: u32, class: u8, jobless: bool) -> Passer {
        Passer { citizen: CitizenId(c), home: 99, class, jobless }
    }

    /// C-62: residents, sender, recipient and driver never steal.
    #[test]
    fn some_never_steal() {
        let mut t = bal().theft;
        t.poor_jobless_permille = 1000;
        let d = doorstep(5);
        for c in 1..=3 {
            assert!(!steals(1, &t, &passer(c, 0, true), &d));
        }
        let neighbour = Passer { home: 7, ..passer(10, 0, true) };
        assert!(!steals(1, &t, &neighbour, &d));
        assert!(steals(1, &t, &passer(10, 0, true), &d));
    }

    /// C-60: the roll depends only on seed, citizen and parcel.
    #[test]
    fn roll_is_fixed_per_pair() {
        let t = bal().theft;
        for i in 0..1000u32 {
            let p = passer(100 + i, 0, true);
            let d = doorstep(u64::from(i) * 7);
            let first = steals(42, &t, &p, &d);
            assert_eq!(first, steals(42, &t, &p, &d));
        }
    }

    /// C-61: share of hits per class within 1 percentage point of the data.
    #[test]
    fn share_follows_the_data() {
        let t = bal().theft;
        for (class, jobless) in [(0u8, true), (0, false), (1, false), (2, false)] {
            let want = theft_permille(&t, class, jobless);
            let hits = (0..10_000u32)
                .filter(|&i| steals(9, &t, &passer(100 + i, class, jobless), &doorstep(u64::from(i))))
                .count() as u32;
            let got = hits / 10; // permille
            assert!(got.abs_diff(want) <= 10, "class {class} jobless {jobless}: {got} vs {want}");
            if want == 0 {
                assert_eq!(hits, 0);
            }
        }
    }

    /// C-67, C-68: damage only after long enough rain, never earlier.
    #[test]
    fn rain_needs_time() {
        let always = |_| true;
        assert_eq!(rain_damage_tick(Tick(100), 12, 1, 100, always), Some(Tick(112)));
        assert_eq!(rain_damage_tick(Tick(100), 12, 1, 100, |_| false), None);
        // dry spell in the middle starts the count again
        let spell = |t: Tick| !(105..107).contains(&t.0);
        assert_eq!(rain_damage_tick(Tick(100), 12, 1, 100, spell), Some(Tick(119)));
        // shorter than the horizon
        assert_eq!(rain_damage_tick(Tick(100), 12, 1, 5, always), None);
    }

    /// C-63, C-69: refund is postage plus flat, more for valuables, less
    /// for damage.
    #[test]
    fn refund_amounts() {
        let r = bal().refund;
        let m = protocol::ids::ParcelTierId::new("m").unwrap();
        let flat = r.flat.iter().find(|f| f.tier == m).unwrap().cents;
        let lost = refund(&r, &m, Cents(450), false, false);
        assert_eq!(lost, Cents(450 + flat.0));
        assert_eq!(refund(&r, &m, Cents(450), true, false), Cents(lost.0 + r.valuable_extra.0));
        assert!(refund(&r, &m, Cents(450), false, true) < lost);
    }

    /// C-71: half the time up, equal none, double down.
    #[test]
    fn loyalty_follows_the_time() {
        let mut l = bal().loyalty;
        l.handed_over = 0;
        let e = 1000;
        assert!(loyalty_change(&l, e, e / 2, Ending::HandedOver) > 0);
        assert_eq!(loyalty_change(&l, e, e, Ending::HandedOver), 0);
        assert!(loyalty_change(&l, e, 2 * e, Ending::HandedOver) < 0);
        assert_eq!(loyalty_change(&l, e, 100 * e, Ending::HandedOver), -l.time_cap);
    }

    /// C-72: same time, handed over >= doorstep >= damaged > stolen.
    #[test]
    fn loyalty_follows_the_ending() {
        let l = bal().loyalty;
        for actual in [500, 1000, 3000] {
            let c = |e| loyalty_change(&l, 1000, actual, e);
            assert!(c(Ending::HandedOver) >= c(Ending::DoorstepTakenIn));
            assert!(c(Ending::DoorstepTakenIn) >= c(Ending::Damaged));
            assert!(c(Ending::Damaged) > c(Ending::Stolen));
        }
    }

    /// C-74: loyalty stays in its range.
    #[test]
    fn loyalty_stays_in_range() {
        let l = bal().loyalty;
        assert_eq!(loyalty_apply(&l, l.max, 50), l.max);
        assert_eq!(loyalty_apply(&l, l.min, -50), l.min);
        assert_eq!(loyalty_apply(&l, 0, 3), 3);
    }
}

//! Customs and what a firm may do in a country.
//!
//! Customs is a waiting time and a fee per shipment that fall due once, on
//! entering the destination country. A truck clears at the road crossing;
//! rail, ship and plane clear at the station, harbour or airport they
//! arrive at. Passing through a country that is not the destination costs
//! only a short check. Within one country there is never customs.
//!
//! What a firm may do abroad follows from its licence there: passing
//! through and handling are always allowed, picking up and delivering only
//! with a licence. Without one the shipment is handed over to the state
//! post at the foreign post office; where the state post is gone there is
//! no delivery route.
//!
//! All values come from `balance/customs.ron`. The trust levels of the
//! concept join `Standing` when trust is simulated.

use crate::license::Licensing;
use crate::rng::roll_below;
use content::CustomsBalance;
use protocol::ids::{CountryId, FirmId, ParcelTierId};
use serde::{Deserialize, Serialize};

/// Stream of the stateless roll for a country's rate.
const RATE_STREAM: u64 = 0x43_55_53_54;

/// Means of long-distance transport. Each has its own kind of customs
/// post: road crossing, station, harbour, airport.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Road,
    Rail,
    Sea,
    Air,
}

impl Mode {
    pub const ALL: [Mode; 4] = [Mode::Road, Mode::Rail, Mode::Sea, Mode::Air];

    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Road => "road",
            Mode::Rail => "rail",
            Mode::Sea => "sea",
            Mode::Air => "air",
        }
    }

    pub fn parse(s: &str) -> Option<Mode> {
        Mode::ALL.into_iter().find(|m| m.as_str() == s)
    }

    /// Clearance at this mode's post without a queue.
    pub fn clearance_minutes(self, b: &CustomsBalance) -> u32 {
        match self {
            Mode::Road => b.road_minutes,
            Mode::Rail => b.rail_minutes,
            Mode::Sea => b.sea_minutes,
            Mode::Air => b.air_minutes,
        }
    }

    /// Shipments per hour the public lane of this mode's post clears.
    pub fn per_hour(self, b: &CustomsBalance) -> u32 {
        match self {
            Mode::Road => b.road_per_hour,
            Mode::Rail => b.rail_per_hour,
            Mode::Sea => b.sea_per_hour,
            Mode::Air => b.air_per_hour,
        }
    }
}

/// A country's own rate on the fees, in permille. A pure function of the
/// world seed, so it is not part of the save game.
pub fn rate_permille(b: &CustomsBalance, seed: u64, country: CountryId) -> u32 {
    let span = u64::from(b.country_rate_max_permille - b.country_rate_min_permille) + 1;
    b.country_rate_min_permille
        + roll_below(seed, RATE_STREAM, u64::from(country.0), 0, span) as u32
}

/// Fee for one shipment of `tier` entering `country`; `None` for a tier
/// without a fee (content-check rules that out).
pub fn fee_cents(
    b: &CustomsBalance,
    seed: u64,
    country: CountryId,
    tier: &ParcelTierId,
) -> Option<i64> {
    let base = b.fee_cents.iter().find(|(t, _)| t == tier)?.1;
    let rate = i64::from(rate_permille(b, seed, country));
    Some(((base * rate + 500) / 1000).max(1))
}

/// What happens to a shipment at a border.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    /// Short check on entering a country that is not the destination.
    TransitCheck,
    /// Clearance on entering the destination country.
    Clearance,
}

/// One customs step on the way of a shipment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    /// Country entered.
    pub country: CountryId,
    pub kind: StepKind,
    /// Minutes without a queue.
    pub minutes: u32,
    pub fee_cents: i64,
}

/// Customs steps of one shipment along `path`: the countries it passes in
/// order, origin first, destination last. `known` says whether the firm is
/// a known shipper in the destination country (`Rights::known_shipper`).
///
/// The shipment clears once, on first entering the destination country.
/// Every entry into another foreign country is a transit check. Coming
/// back into the country of origin is free, so a domestic shipment never
/// pays, whatever its way.
pub fn plan(
    b: &CustomsBalance,
    seed: u64,
    path: &[CountryId],
    mode: Mode,
    tier: &ParcelTierId,
    known: bool,
) -> Vec<Step> {
    let (Some(&origin), Some(&dest)) = (path.first(), path.last()) else {
        return Vec::new();
    };
    let mut steps = Vec::new();
    let mut cleared = origin == dest;
    for pair in path.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        if from == to || to == origin {
            continue;
        }
        if to != dest {
            steps.push(Step {
                country: to,
                kind: StepKind::TransitCheck,
                minutes: b.transit_check_minutes,
                fee_cents: 0,
            });
        } else if !cleared {
            cleared = true;
            let base = mode.clearance_minutes(b);
            steps.push(Step {
                country: to,
                kind: StepKind::Clearance,
                minutes: if known {
                    (base * b.trusted_time_permille).div_ceil(1000)
                } else {
                    base
                },
                fee_cents: fee_cents(b, seed, to, tier).unwrap_or(0),
            });
        }
    }
    steps
}

/// How a firm stands in a country.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    /// The firm's home country.
    Home,
    /// Abroad with an active licence.
    Licensed,
    /// Abroad, the licence was revoked.
    Revoked,
    /// Abroad without a licence.
    Foreign,
}

/// How a shipment reaches its recipient in a country.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Delivery {
    /// The firm picks up and delivers itself.
    Own,
    /// Handover to the state post at the foreign post office.
    Handover,
    /// Nobody delivers: orders into this country are refused.
    NoRoute,
}

/// What a firm may do in a country.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rights {
    pub standing: Standing,
    /// Driving, sailing and flying through.
    pub transit: bool,
    /// Handling at harbours, stations and airports through the public lane.
    pub handling: bool,
    /// Owning freight terminals with a customs lane of their own.
    pub own_terminal: bool,
    /// Cleared in the shorter time of a known shipper.
    pub known_shipper: bool,
    pub delivery: Delivery,
}

/// Rights of `firm` (home country `home`) in `country`.
pub fn rights(licensing: &Licensing, firm: FirmId, home: CountryId, country: CountryId) -> Rights {
    let standing = if country == home {
        Standing::Home
    } else {
        match licensing.get(firm, country) {
            Some(l) if l.active => Standing::Licensed,
            Some(l) if l.revocations > 0 => Standing::Revoked,
            _ => Standing::Foreign,
        }
    };
    let established = matches!(standing, Standing::Home | Standing::Licensed);
    Rights {
        standing,
        transit: true,
        handling: true,
        own_terminal: established,
        known_shipper: established,
        delivery: if established {
            Delivery::Own
        } else if licensing.open.contains(&country) {
            // the state post is gone and with it the foreign post office
            Delivery::NoRoute
        } else {
            Delivery::Handover
        },
    }
}

/// Shipments of one firm that arrived at a lane together.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Batch {
    pub firm: FirmId,
    pub shipments: u32,
    /// Minute of arrival, for the waiting time.
    pub since_minute: u64,
}

/// Shipments of a firm that left a lane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Released {
    pub firm: FirmId,
    pub shipments: u32,
    pub waited_minutes: u64,
}

/// A customs lane with a throughput. The public lane is shared: every
/// waiting firm gets the same share of the throughput, so one firm with a
/// mountain of parcels cannot block the others. Within a firm the oldest
/// shipments leave first. Nothing is ever dropped.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lane {
    /// In order of arrival.
    pub waiting: Vec<Batch>,
    /// Throughput not yet used, in sixtieths of a shipment.
    pub credit: u32,
}

impl Lane {
    pub fn arrive(&mut self, firm: FirmId, shipments: u32, minute: u64) {
        if shipments > 0 {
            self.waiting.push(Batch {
                firm,
                shipments,
                since_minute: minute,
            });
        }
    }

    pub fn waiting_shipments(&self) -> u64 {
        self.waiting.iter().map(|b| u64::from(b.shipments)).sum()
    }

    /// Minutes until a shipment of `firm` arriving now is through, if
    /// nobody else arrives: the firm's own backlog and one equal share for
    /// every other firm, capped by what that firm has waiting.
    pub fn expected_wait_minutes(&self, firm: FirmId, per_hour: u32) -> u64 {
        let own: u64 = self.of(firm) + 1;
        let ahead: u64 = self
            .firms()
            .into_iter()
            .filter(|&f| f != firm)
            .map(|f| self.of(f).min(own))
            .sum();
        ((own + ahead) * 60).div_ceil(u64::from(per_hour.max(1)))
    }

    fn of(&self, firm: FirmId) -> u64 {
        self.waiting
            .iter()
            .filter(|b| b.firm == firm)
            .map(|b| u64::from(b.shipments))
            .sum()
    }

    /// Waiting firms in order of their first arrival.
    fn firms(&self) -> Vec<FirmId> {
        let mut firms = Vec::new();
        for b in &self.waiting {
            if !firms.contains(&b.firm) {
                firms.push(b.firm);
            }
        }
        firms
    }

    /// Clear for `minutes` ending at minute `now` with `per_hour`
    /// shipments per hour. Unused throughput is not saved up while the
    /// lane is empty.
    pub fn advance(&mut self, per_hour: u32, minutes: u32, now: u64) -> Vec<Released> {
        if self.waiting.is_empty() {
            self.credit = 0;
            return Vec::new();
        }
        let total = u64::from(self.credit) + u64::from(per_hour) * u64::from(minutes);
        let mut capacity = total / 60;
        self.credit = (total % 60) as u32;
        let mut out: Vec<Released> = Vec::new();
        while capacity > 0 && !self.waiting.is_empty() {
            let firms = self.firms();
            let share = (capacity / firms.len() as u64).max(1);
            for firm in firms {
                let mut left = share.min(capacity);
                capacity -= left;
                for b in self.waiting.iter_mut().filter(|b| b.firm == firm) {
                    let take = u64::from(b.shipments).min(left) as u32;
                    if take == 0 {
                        continue;
                    }
                    b.shipments -= take;
                    left -= u64::from(take);
                    out.push(Released {
                        firm,
                        shipments: take,
                        waited_minutes: now.saturating_sub(b.since_minute),
                    });
                }
                // what a firm did not need goes back to the others
                capacity += left;
                if capacity == 0 {
                    break;
                }
            }
            self.waiting.retain(|b| b.shipments > 0);
        }
        if self.waiting.is_empty() {
            self.credit = 0;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bal() -> CustomsBalance {
        CustomsBalance {
            road_minutes: 60,
            rail_minutes: 120,
            sea_minutes: 240,
            air_minutes: 120,
            transit_check_minutes: 10,
            trusted_time_permille: 500,
            road_per_hour: 120,
            rail_per_hour: 240,
            sea_per_hour: 400,
            air_per_hour: 160,
            fee_cents: vec![
                (ParcelTierId("letter".into()), 10),
                (ParcelTierId("m".into()), 90),
            ],
            country_rate_min_permille: 800,
            country_rate_max_permille: 1300,
            inspect_permille: 50,
        }
    }

    fn m() -> ParcelTierId {
        ParcelTierId("m".into())
    }

    const A: CountryId = CountryId(0);
    const B: CountryId = CountryId(1);
    const C: CountryId = CountryId(2);

    #[test]
    fn a_shipment_through_a_third_country_pays_once() {
        let b = bal();
        let steps = plan(&b, 7, &[A, B, C], Mode::Road, &m(), false);
        assert_eq!(steps.len(), 2);
        assert_eq!(
            (steps[0].country, steps[0].kind),
            (B, StepKind::TransitCheck)
        );
        assert_eq!((steps[0].minutes, steps[0].fee_cents), (10, 0));
        assert_eq!((steps[1].country, steps[1].kind), (C, StepKind::Clearance));
        assert_eq!(steps[1].minutes, 60);
        assert_eq!(Some(steps[1].fee_cents), fee_cents(&b, 7, C, &m()));
        // A detour that touches the destination twice still pays once.
        let detour = plan(&b, 7, &[A, C, B, C], Mode::Road, &m(), false);
        let fees: i64 = detour.iter().map(|s| s.fee_cents).sum();
        assert_eq!(fees, steps[1].fee_cents);
        assert_eq!(
            detour
                .iter()
                .filter(|s| s.kind == StepKind::Clearance)
                .count(),
            1
        );
    }

    #[test]
    fn domestic_shipments_never_pay_even_across_a_neighbour() {
        let b = bal();
        assert!(plan(&b, 7, &[A], Mode::Sea, &m(), false).is_empty());
        assert!(plan(&b, 7, &[A, A], Mode::Sea, &m(), false).is_empty());
        let via = plan(&b, 7, &[A, B, A], Mode::Road, &m(), false);
        assert_eq!(via.len(), 1);
        assert_eq!((via[0].kind, via[0].fee_cents), (StepKind::TransitCheck, 0));
    }

    #[test]
    fn known_shippers_clear_in_half_the_time_and_every_mode_has_its_post() {
        let b = bal();
        for (mode, minutes) in [
            (Mode::Road, 60),
            (Mode::Rail, 120),
            (Mode::Sea, 240),
            (Mode::Air, 120),
        ] {
            assert_eq!(plan(&b, 1, &[A, B], mode, &m(), false)[0].minutes, minutes);
            assert_eq!(
                plan(&b, 1, &[A, B], mode, &m(), true)[0].minutes,
                minutes / 2
            );
            assert_eq!(Mode::parse(mode.as_str()), Some(mode));
        }
    }

    #[test]
    fn every_country_has_its_own_rate_inside_the_range_and_letters_are_cheapest() {
        let b = bal();
        let rates: Vec<u32> = (0..6)
            .map(|c| rate_permille(&b, 42, CountryId(c)))
            .collect();
        assert!(rates.iter().all(|r| (800..=1300).contains(r)), "{rates:?}");
        assert!(rates.iter().any(|r| *r != rates[0]), "{rates:?}");
        assert_eq!(rates[3], rate_permille(&b, 42, CountryId(3)));
        let letter = ParcelTierId("letter".into());
        for c in 0..6 {
            let c = CountryId(c);
            assert!(fee_cents(&b, 42, c, &letter) < fee_cents(&b, 42, c, &m()));
        }
        assert_eq!(fee_cents(&b, 42, A, &ParcelTierId("nope".into())), None);
    }

    #[test]
    fn rights_follow_home_licence_and_state_post() {
        let lb = content::LicenseBalance {
            base_price_cents: 1000,
            surcharge_permille_per_revocation: 500,
            fee_cents: 10,
            fee_interval_days: 7,
            missed_fees_to_revoke: 1,
            warnings_to_revoke: 3,
            warning_days: 90,
            lockout_days: 30,
        };
        let f = FirmId(0);
        let mut l = Licensing::default();
        l.open.insert(C);
        assert_eq!(rights(&l, f, A, A).delivery, Delivery::Own);
        // State post still there: pass through, hand over.
        let r = rights(&l, f, A, B);
        assert_eq!(
            (r.standing, r.delivery),
            (Standing::Foreign, Delivery::Handover)
        );
        assert!(r.transit && r.handling && !r.own_terminal && !r.known_shipper);
        // State post gone: no way without a licence, own delivery with one.
        assert_eq!(rights(&l, f, A, C).delivery, Delivery::NoRoute);
        l.grant(&lb, f, C, 0);
        let r = rights(&l, f, A, C);
        assert_eq!(
            (r.standing, r.delivery),
            (Standing::Licensed, Delivery::Own)
        );
        assert!(r.own_terminal && r.known_shipper);
        // Revoked: still passing through and handling, no delivery.
        l.day(&lb, 7, |_, _| false);
        let r = rights(&l, f, A, C);
        assert_eq!(
            (r.standing, r.delivery),
            (Standing::Revoked, Delivery::NoRoute)
        );
        assert!(r.transit && r.handling && !r.own_terminal);
    }

    #[test]
    fn one_firm_cannot_block_the_public_lane_and_nothing_gets_lost() {
        let (big, small) = (FirmId(0), FirmId(1));
        let mut lane = Lane::default();
        lane.arrive(big, 10_000, 0);
        lane.arrive(small, 30, 5);
        assert!(lane.expected_wait_minutes(small, 120) <= 31);
        // 120 per hour for 30 minutes: 60 shipments, half for each firm.
        let out = lane.advance(120, 30, 30);
        let of = |f| {
            out.iter()
                .filter(|r| r.firm == f)
                .map(|r| r.shipments)
                .sum::<u32>()
        };
        assert_eq!((of(big), of(small)), (30, 30));
        assert_eq!(
            out.iter().find(|r| r.firm == small).unwrap().waited_minutes,
            25
        );
        // Now the big firm has the lane to itself.
        let out = lane.advance(120, 60, 90);
        assert_eq!(
            out,
            vec![Released {
                firm: big,
                shipments: 120,
                waited_minutes: 90
            }]
        );
        assert_eq!(lane.waiting_shipments(), 10_030 - 180);
        // Until it is empty every shipment comes out exactly once.
        let mut released = 180;
        let mut now = 90;
        while lane.waiting_shipments() > 0 {
            now += 600;
            released += lane
                .advance(120, 600, now)
                .iter()
                .map(|r| r.shipments)
                .sum::<u32>();
        }
        assert_eq!(released, 10_030);
    }

    #[test]
    fn slow_lanes_keep_their_fraction_but_an_empty_lane_saves_nothing() {
        let mut lane = Lane::default();
        // 7 per hour, minute by minute: one shipment every 60 / 7 minutes.
        lane.arrive(FirmId(0), 7, 0);
        let mut done = 0;
        for minute in 1..=60 {
            done += lane.advance(7, 1, minute).len();
        }
        assert_eq!(done, 7);
        // Idle hours do not pile up throughput for the next arrival.
        assert!(lane.advance(7, 600, 660).is_empty());
        lane.arrive(FirmId(0), 5, 660);
        assert!(lane.advance(7, 1, 661).is_empty());
    }
}

//! Company value, delivery statistics and the score behind the firm ranking.
//!
//! score = value points + (delivered + counted in transit) points x pace
//!
//! - value points: company value (balance sheet equity) / `value_cents_per_point`.
//! - delivered: shipments delivered within the last `window_days` game days.
//! - in transit: shipments accepted and not yet delivered; at most as many count
//!   as were delivered within the window (no points for hoarding parcels).
//! - pace: expected / actual delivery time of the window, clamped, in permille.
//!   The expected time of a shipment grows with its distance, so a firm on long
//!   routes is not ranked below a firm on short ones.
//!
//! Weights in `balance/ranking.ron`. Integer arithmetic only.

use content::{EconomyBalance, RankingBalance};
use serde::{Deserialize, Serialize};

/// Deliveries of one game day.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayStats {
    pub day: u32,
    pub delivered: u32,
    pub distance_m: u64,
    /// Sum of the actual delivery times (acceptance to hand-over).
    pub seconds: u64,
    /// Sum of the expected delivery times for the same shipments.
    pub expected_seconds: u64,
}

/// Delivery statistics of a firm. Kept by the shipment system; part of the
/// saved state.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirmStats {
    pub delivered_total: u64,
    pub in_transit: u32,
    /// Ring of the last days, index = day % len. A slot holds an older day
    /// until a delivery of a newer day overwrites it.
    pub days: Vec<DayStats>,
}

/// Sums over the sliding window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct WindowStats {
    pub delivered: u64,
    pub distance_m: u64,
    pub seconds: u64,
    pub expected_seconds: u64,
}

impl WindowStats {
    /// Average delivery time in minutes, `None` without deliveries.
    pub fn avg_minutes(&self) -> Option<u64> {
        (self.delivered > 0).then(|| self.seconds / 60 / self.delivered)
    }

    /// Average delivery time per kilometre of distance, in seconds.
    pub fn seconds_per_km(&self) -> Option<u64> {
        (self.distance_m > 0).then(|| self.seconds * 1000 / self.distance_m)
    }
}

impl FirmStats {
    pub fn new(window_days: u32) -> Self {
        Self {
            days: vec![DayStats::default(); window_days as usize],
            ..Self::default()
        }
    }

    /// A shipment was taken on.
    pub fn accepted(&mut self) {
        self.in_transit += 1;
    }

    /// A shipment was handed over on `day` after `seconds`, over `distance_m`.
    pub fn delivered(&mut self, r: &RankingBalance, day: u32, distance_m: u64, seconds: u64) {
        self.in_transit = self.in_transit.saturating_sub(1);
        self.delivered_total += 1;
        if self.days.is_empty() {
            return;
        }
        let len = self.days.len();
        let slot = &mut self.days[day as usize % len];
        if slot.day != day || slot.delivered == 0 {
            *slot = DayStats {
                day,
                ..DayStats::default()
            };
        }
        slot.delivered += 1;
        slot.distance_m += distance_m;
        slot.seconds += seconds;
        slot.expected_seconds += expected_seconds(r, distance_m);
    }

    /// Sums of the days `today - len + 1 ..= today`.
    pub fn window(&self, today: u32) -> WindowStats {
        let len = self.days.len() as u32;
        let first = today.saturating_add(1).saturating_sub(len);
        self.days
            .iter()
            .filter(|d| d.delivered > 0 && d.day >= first && d.day <= today)
            .fold(WindowStats::default(), |mut w, d| {
                w.delivered += u64::from(d.delivered);
                w.distance_m += d.distance_m;
                w.seconds += d.seconds;
                w.expected_seconds += d.expected_seconds;
                w
            })
    }
}

/// Expected delivery time: base time plus the distance at the reference speed.
pub fn expected_seconds(r: &RankingBalance, distance_m: u64) -> u64 {
    u64::from(r.expected_base_minutes) * 60
        + distance_m * 3600 / (u64::from(r.expected_speed_kmh) * 1000)
}

/// Pace in permille: expected / actual time of the window, clamped.
/// 1000 (neutral) without deliveries.
pub fn pace_permille(r: &RankingBalance, w: &WindowStats) -> u32 {
    if w.delivered == 0 {
        return 1000;
    }
    let pace = (w.expected_seconds * 1000)
        .checked_div(w.seconds.max(1))
        .unwrap_or(u64::MAX);
    pace.clamp(
        u64::from(r.pace_min_permille),
        u64::from(r.pace_max_permille),
    ) as u32
}

/// Book value of a vehicle: linear write-off down to the residual value.
pub fn vehicle_value(e: &EconomyBalance, price_cents: i64, age_days: u64) -> i64 {
    let writeoff = u64::from(e.vehicle_writeoff_days.max(1));
    let residual = u64::from(e.vehicle_residual_permille.min(1000));
    let left = 1000u64.saturating_sub(age_days.min(writeoff) * 1000 / writeoff);
    let permille = left.max(residual) as i64;
    price_cents * permille / 1000
}

/// The score of a firm, with its parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Score {
    pub total: i64,
    pub value_points: i64,
    pub delivered_points: i64,
    pub in_transit_points: i64,
    /// Shipments in transit that count (at most `delivered` of the window).
    pub counted_in_transit: u64,
    pub pace_permille: u32,
}

pub fn score(r: &RankingBalance, value_cents: i64, window: &WindowStats, in_transit: u32) -> Score {
    let value_points = value_cents.div_euclid(r.value_cents_per_point.max(1));
    let pace = pace_permille(r, window);
    let counted = u64::from(in_transit).min(window.delivered);
    let pace_of = |points: i64| points * i64::from(pace) / 1000;
    let delivered_points = pace_of(window.delivered as i64 * r.delivered_points);
    let in_transit_points = pace_of(counted as i64 * r.in_transit_points);
    Score {
        total: value_points + delivered_points + in_transit_points,
        value_points,
        delivered_points,
        in_transit_points,
        counted_in_transit: counted,
        pace_permille: pace,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn balance() -> RankingBalance {
        RankingBalance {
            value_cents_per_point: 10_000,
            delivered_points: 10,
            in_transit_points: 5,
            window_days: 30,
            expected_base_minutes: 240,
            expected_speed_kmh: 30,
            pace_min_permille: 500,
            pace_max_permille: 1500,
        }
    }

    fn economy() -> EconomyBalance {
        EconomyBalance {
            favoured_industry_bonus_permille: 0,
            vehicle_writeoff_days: 1000,
            vehicle_residual_permille: 100,
        }
    }

    #[test]
    fn value_alone_without_deliveries() {
        let s = score(&balance(), 5_000_000, &WindowStats::default(), 0);
        assert_eq!((s.total, s.value_points, s.pace_permille), (500, 500, 1000));
    }

    #[test]
    fn negative_value_rounds_down() {
        assert_eq!(score(&balance(), -1, &WindowStats::default(), 0).total, -1);
    }

    #[test]
    fn hoarding_parcels_earns_nothing() {
        let s = score(&balance(), 0, &WindowStats::default(), 500);
        assert_eq!((s.total, s.counted_in_transit), (0, 0));
    }

    #[test]
    fn in_transit_counts_up_to_delivered() {
        let r = balance();
        let mut st = FirmStats::new(r.window_days);
        for _ in 0..10 {
            st.accepted();
        }
        // 4 delivered exactly on time: pace 1000.
        for _ in 0..4 {
            st.delivered(&r, 3, 30_000, expected_seconds(&r, 30_000));
        }
        let w = st.window(3);
        let s = score(&r, 0, &w, st.in_transit);
        assert_eq!(st.in_transit, 6);
        assert_eq!(s.counted_in_transit, 4);
        assert_eq!((s.delivered_points, s.in_transit_points), (40, 20));
    }

    #[test]
    fn pace_follows_distance_and_is_clamped() {
        let r = balance();
        // 30 km at 30 km/h plus 4 h = 5 h expected.
        assert_eq!(expected_seconds(&r, 30_000), 5 * 3600);
        let mut fast = FirmStats::new(30);
        fast.delivered(&r, 0, 30_000, 4 * 3600);
        assert_eq!(pace_permille(&r, &fast.window(0)), 1250);
        let mut long = FirmStats::new(30);
        // A long route delivered on time is as good as a short one.
        long.delivered(&r, 0, 300_000, expected_seconds(&r, 300_000));
        assert_eq!(pace_permille(&r, &long.window(0)), 1000);
        let mut slow = FirmStats::new(30);
        slow.delivered(&r, 0, 0, 100 * 3600);
        assert_eq!(pace_permille(&r, &slow.window(0)), 500);
        let mut instant = FirmStats::new(30);
        instant.delivered(&r, 0, 0, 0);
        assert_eq!(pace_permille(&r, &instant.window(0)), 1500);
    }

    #[test]
    fn window_forgets_old_days() {
        let r = balance();
        let mut st = FirmStats::new(30);
        st.delivered(&r, 0, 1000, 600);
        st.delivered(&r, 29, 1000, 600);
        assert_eq!(st.window(29).delivered, 2);
        assert_eq!(st.window(30).delivered, 1);
        // Day 30 reuses the slot of day 0.
        st.delivered(&r, 30, 1000, 600);
        assert_eq!(st.window(30).delivered, 2);
        assert_eq!(st.window(100).delivered, 0);
        assert_eq!(st.delivered_total, 3);
        let w = st.window(30);
        assert_eq!((w.avg_minutes(), w.seconds_per_km()), (Some(10), Some(600)));
    }

    #[test]
    fn vehicles_lose_value_down_to_residual() {
        let e = economy();
        assert_eq!(vehicle_value(&e, 1_000_000, 0), 1_000_000);
        assert_eq!(vehicle_value(&e, 1_000_000, 500), 500_000);
        assert_eq!(vehicle_value(&e, 1_000_000, 950), 100_000);
        assert_eq!(vehicle_value(&e, 1_000_000, 10_000), 100_000);
    }
}

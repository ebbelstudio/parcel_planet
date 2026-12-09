//! Local time of the cities: the sun travels round the planet once a game
//! day (Keith, 07.12.2026). The planet turns about its z axis like the
//! Earth, west to east, so a city further east sees the sun earlier.
//!
//! The time zones are the strips between the meridians of the building
//! grid (docs/konzepte/bauraster.md): every city has the time of the zone
//! its origin lies in. World time is the time of the first city's zone.
//! Nothing here is saved: it follows from the planet.

use crate::clock::{Clock, GameTime};
use crate::land::Land;
use protocol::Tick;

/// Minutes a place in time zone `zone` is ahead of world time in zone
/// `zero`, with `zones` zones round the planet, rounded to `step` minutes:
/// -720..=720.
pub fn offset_minutes(zone: u32, zero: u32, zones: u32, step: u32) -> i32 {
    let zones = zones.max(1) as i32;
    let rel = (zone as i32 - zero as i32 + zones / 2).rem_euclid(zones) - zones / 2;
    let minutes = rel * 1440 / zones;
    let step = step.max(1) as i32;
    (minutes + minutes.signum() * step / 2) / step * step
}

/// Offsets of all cities of the game, in minutes ahead of world time.
/// Also returns the longitude of the middle of the zone world time runs
/// on (that of the first city), in whole degrees east.
pub fn city_offsets(land: &Land, step: u32) -> (i32, Vec<i32>) {
    let zones = land.grid.params().meridians;
    let zone = |face: usize| land.grid.time_zone(land.origin(face as u8));
    if land.towns.is_empty() {
        return (0, Vec::new());
    }
    let zero = zone(0);
    let offsets = (0..land.towns.len())
        .map(|face| offset_minutes(zone(face), zero, zones, step))
        .collect();
    let zero_deg = ((2 * zero + 1) * 180 / zones.max(1)) as i32;
    (zero_deg, offsets)
}

/// World time and local time of the cities.
#[derive(Clone, Debug, Default)]
pub struct LocalTime {
    /// Ticks each city is ahead of world time (negative: behind).
    offset_ticks: Vec<i64>,
    offset_minutes: Vec<i32>,
    ticks_per_day: i64,
    /// Longitude of the meridian of world time in the planet frame.
    zero_deg: i32,
}

impl LocalTime {
    pub fn new(clock: &Clock, zero_deg: i32, offsets_minutes: Vec<i32>) -> Self {
        let spt = clock.seconds_per_tick as i64;
        LocalTime {
            offset_ticks: offsets_minutes
                .iter()
                .map(|&m| i64::from(m) * 60 / spt)
                .collect(),
            offset_minutes: offsets_minutes,
            ticks_per_day: clock.ticks_per_day as i64,
            zero_deg,
        }
    }

    pub fn offset_minutes(&self, city: usize) -> i32 {
        self.offset_minutes.get(city).copied().unwrap_or(0)
    }

    fn offset(&self, city: usize) -> i64 {
        self.offset_ticks.get(city).copied().unwrap_or(0)
    }

    /// The city's day at `tick`. Day 0 begins at local midnight; a city
    /// behind world time still has day 0 before its midnight comes (the
    /// evening before the game began counts as day 0 too).
    pub fn day(&self, city: usize, tick: Tick) -> u64 {
        (tick.0 as i64 + self.offset(city))
            .div_euclid(self.ticks_per_day)
            .max(0) as u64
    }

    /// World tick of a local day and minute in a city. Times before the
    /// start of the game come out as tick 0.
    pub fn at(&self, clock: &Clock, city: usize, day: u64, minute_of_day: u64) -> Tick {
        let local = clock.at(day, minute_of_day).0 as i64;
        Tick((local - self.offset(city)).max(0) as u64)
    }

    /// Local clock time of a city at a world tick.
    pub fn time(&self, clock: &Clock, city: usize, tick: Tick) -> GameTime {
        let local = tick.0 as i64 + self.offset(city);
        let t = clock.time(Tick(local.rem_euclid(self.ticks_per_day) as u64));
        let day = local.div_euclid(self.ticks_per_day).max(0) as u64;
        GameTime {
            day: day as u32,
            weekday: clock.weekday(day),
            ..t
        }
    }

    /// Longitude under the noon sun at a world tick, in whole degrees
    /// -180..180 relative to the zero meridian: at world noon it is 0, and
    /// it moves 15 degrees west every hour.
    pub fn sun_longitude_deg(&self, tick: Tick) -> i32 {
        let minute = (tick.0 as i64 % self.ticks_per_day) * 1440 / self.ticks_per_day;
        let deg = (720 - minute) / 4;
        ((deg + 540).rem_euclid(360) - 180) as i32
    }

    /// Direction to the sun in the planet frame, a unit vector in
    /// millionths. The sun stands over the equator (no seasons yet).
    pub fn sun_dir(&self, tick: Tick) -> [i64; 3] {
        let lon = i64::from(self.zero_deg + self.sun_longitude_deg(tick));
        // trig::dir takes compass degrees and gives (sin, cos) × 1024.
        let (sin, cos) = crate::trig::dir(lon);
        [cos * 1_000_000 / 1024, sin * 1_000_000 / 1024, 0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn east_is_ahead_and_zones_are_whole_hours() {
        assert_eq!(offset_minutes(6, 0, 24, 60), 360);
        assert_eq!(offset_minutes(18, 0, 24, 60), -360);
        assert_eq!(offset_minutes(3, 3, 24, 60), 0);
        assert_eq!(offset_minutes(4, 3, 24, 60), 60);
        assert_eq!(offset_minutes(2, 3, 24, 60), -60);
        // Relative to the zone of world time, across the date line.
        assert_eq!(offset_minutes(1, 19, 24, 60), 360);
        // Coarser clocks round the zone's time.
        assert_eq!(offset_minutes(1, 0, 24, 120), 120);
        assert_eq!(offset_minutes(5, 0, 12, 60), 600);
    }

    #[test]
    fn local_days_and_times_follow_the_offset() {
        let clock = Clock::new(&content::TimeBalance {
            seconds_per_tick: 10,
            days_per_week: 7,
            workdays: vec![0, 1, 2, 3, 4],
            speeds_ticks_per_second: vec![12, 24, 36],
            day_start_hour: 0,
            time_zone_step_minutes: 60,
        });
        let lt = LocalTime::new(&clock, 90, vec![0, 360, -360]);
        let noon = clock.at(0, 12 * 60);
        assert_eq!(lt.time(&clock, 0, noon).hour, 12);
        assert_eq!(lt.time(&clock, 1, noon).hour, 18);
        assert_eq!(lt.time(&clock, 2, noon).hour, 6);
        // 20:00 world time: day 1 has begun six hours east.
        let evening = clock.at(0, 20 * 60);
        assert_eq!(lt.day(1, evening), 1);
        assert_eq!(lt.day(2, evening), 0);
        // Local 08:00 of day 1 east is world 02:00 of day 1.
        assert_eq!(lt.at(&clock, 1, 1, 8 * 60), clock.at(1, 2 * 60));
        assert_eq!(lt.at(&clock, 2, 1, 8 * 60), clock.at(1, 14 * 60));
        // The sun stands over the zero meridian at world noon, over the
        // city six hours west at world 18:00.
        assert_eq!(lt.sun_longitude_deg(noon), 0);
        assert_eq!(lt.sun_longitude_deg(clock.at(0, 18 * 60)), -90);
        // In the planet frame the zero meridian lies at 90 degrees (+y).
        let d = lt.sun_dir(noon);
        assert!(d[0].abs() < 1000 && d[1] > 999_000 && d[2] == 0, "{d:?}");
        let d = lt.sun_dir(clock.at(0, 18 * 60));
        assert!(d[0] > 999_000 && d[1].abs() < 1000, "{d:?}");
    }
}

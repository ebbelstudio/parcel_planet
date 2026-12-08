//! Local time of the cities: the sun travels round the planet once a game
//! day (Keith, 07.12.2026). The planet turns about its z axis like the
//! Earth, west to east, so a city further east sees the sun earlier.
//!
//! World time is the local time at the zero meridian, which runs through
//! the first city of the game. Every city runs on the sun time of its
//! longitude, rounded to `time_zone_step_minutes`. Nothing here is saved:
//! it follows from the planet.

use crate::clock::{Clock, GameTime};
use crate::land::Land;
use planet::V3;
use planet::chart::compass_deg;
use protocol::Tick;

/// Longitude of a direction in whole degrees, -180..180, counted
/// eastwards from +x about the z axis.
pub fn longitude_deg(dir: V3) -> i32 {
    // compass_deg measures from its second axis towards its first: from +x
    // towards +y here, which is eastwards about +z.
    let deg = i32::from(compass_deg(dir[1], dir[0]));
    if deg >= 180 { deg - 360 } else { deg }
}

/// Minutes a place at `lon_deg` is ahead of world time at `zero_deg`,
/// rounded to `step` minutes: -720..=720.
pub fn offset_minutes(lon_deg: i32, zero_deg: i32, step: u32) -> i32 {
    let rel = (lon_deg - zero_deg + 540).rem_euclid(360) - 180;
    // One degree is four minutes of sun time.
    let minutes = rel * 4;
    let step = step.max(1) as i32;
    (minutes + minutes.signum() * step / 2) / step * step
}

/// Offsets of all cities of the game, in minutes ahead of world time.
/// Also returns the longitude of the zero meridian (the first city).
pub fn city_offsets(land: &Land, step: u32) -> (i32, Vec<i32>) {
    let lon = |town: u16| {
        let cell = land.world.cities[usize::from(town)].cell as usize;
        longitude_deg(land.world.grid.dirs[cell])
    };
    let Some(&first) = land.towns.first() else {
        return (0, Vec::new());
    };
    let zero = lon(first);
    let offsets = land
        .towns
        .iter()
        .map(|&t| offset_minutes(lon(t), zero, step))
        .collect();
    (zero, offsets)
}

/// World time and local time of the cities.
#[derive(Clone, Debug, Default)]
pub struct LocalTime {
    /// Ticks each city is ahead of world time (negative: behind).
    offset_ticks: Vec<i64>,
    offset_minutes: Vec<i32>,
    ticks_per_day: i64,
    /// Longitude of the zero meridian in the planet frame.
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
    use planet::UNIT;

    #[test]
    fn east_is_ahead_and_zones_are_whole_hours() {
        assert_eq!(longitude_deg([UNIT, 0, 0]), 0);
        assert_eq!(longitude_deg([0, UNIT, 0]), 90);
        assert_eq!(longitude_deg([0, -UNIT, 0]), -90);
        assert_eq!(offset_minutes(90, 0, 60), 360);
        assert_eq!(offset_minutes(-90, 0, 60), -360);
        // 7 degrees are 28 minutes: the same zone; 8 degrees are 32 minutes.
        assert_eq!(offset_minutes(7, 0, 60), 0);
        assert_eq!(offset_minutes(8, 0, 60), 60);
        assert_eq!(offset_minutes(-8, 0, 60), -60);
        // Relative to the zero meridian, across the date line.
        assert_eq!(offset_minutes(-170, 100, 60), 360);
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

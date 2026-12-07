//! Game time derived from `balance/time.ron`.

use content::TimeBalance;
use protocol::Tick;
use serde::Serialize;

/// Conversion between ticks and game time.
#[derive(Clone, Debug, Serialize)]
pub struct Clock {
    pub seconds_per_tick: u64,
    pub ticks_per_day: u64,
    pub days_per_week: u64,
    pub workdays: Vec<u8>,
    pub day_start_tick: u64,
}

/// Game time of a tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct GameTime {
    pub day: u32,
    pub weekday: u8,
    pub hour: u8,
    pub minute: u8,
}

impl Clock {
    pub fn new(t: &TimeBalance) -> Self {
        let spt = u64::from(t.seconds_per_tick);
        let ticks_per_day = 86_400 / spt;
        Self {
            seconds_per_tick: spt,
            ticks_per_day,
            days_per_week: u64::from(t.days_per_week),
            workdays: t.workdays.clone(),
            day_start_tick: u64::from(t.day_start_hour) * 3600 / spt,
        }
    }

    pub fn day(&self, tick: Tick) -> u64 {
        tick.0 / self.ticks_per_day
    }

    pub fn weekday(&self, day: u64) -> u8 {
        (day % self.days_per_week) as u8
    }

    pub fn is_workday(&self, day: u64) -> bool {
        self.workdays.contains(&self.weekday(day))
    }

    /// Ticks for a duration in minutes, rounded up, at least 1.
    pub fn minutes_to_ticks(&self, minutes: u64) -> u64 {
        (minutes * 60).div_ceil(self.seconds_per_tick).max(1)
    }

    /// First tick of a day plus a minute offset.
    pub fn at(&self, day: u64, minute_of_day: u64) -> Tick {
        Tick(day * self.ticks_per_day + minute_of_day * 60 / self.seconds_per_tick)
    }

    pub fn is_day_start(&self, tick: Tick) -> bool {
        tick.0 % self.ticks_per_day == self.day_start_tick
    }

    pub fn time(&self, tick: Tick) -> GameTime {
        let day = self.day(tick);
        let secs = (tick.0 % self.ticks_per_day) * self.seconds_per_tick;
        GameTime {
            day: day as u32,
            weekday: self.weekday(day),
            hour: (secs / 3600) as u8,
            minute: (secs % 3600 / 60) as u8,
        }
    }
}

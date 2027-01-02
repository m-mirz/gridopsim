//! The calendar: every month has the same few days, and a year starts with the gas delivery.

use serde::Serialize;

use crate::data::{Month, TimeData};

const HOUR: u64 = 3600;
/// In seconds.
pub const DAY: u64 = 24 * HOUR;
const MONTHS: u32 = 12;

/// A moment, without its seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Date {
    /// From 1, each starting with a delivery.
    pub year: u32,
    /// 1 to 12.
    pub month: u32,
    /// Of the days played, from 1.
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
}

/// Moments are seconds since the start of the game.
impl TimeData {
    /// The seconds in a year as it is played.
    pub fn year(&self) -> u64 {
        DAY * u64::from(self.days_per_month * MONTHS)
    }

    /// How many days each day played stands for.
    pub fn days_per_day(&self) -> f64 {
        365.0 / f64::from(self.days_per_month * MONTHS)
    }

    /// The next moment that planning ticks come to.
    pub fn next_planning(&self, now: u64) -> u64 {
        let tick = self.planning.tick_seconds;
        now - now % tick + tick
    }

    pub fn start_of(&self, Month { year, month }: Month) -> u64 {
        let of_year = (month + MONTHS - self.first_month) % MONTHS;
        u64::from(year - 1) * self.year() + u64::from(of_year * self.days_per_month) * DAY
    }

    pub fn date(&self, now: u64) -> Date {
        let of_year = now % self.year();
        let day = (of_year / DAY) as u32;
        let of_day = of_year % DAY;
        Date {
            year: (now / self.year()) as u32 + 1,
            month: (self.first_month - 1 + day / self.days_per_month) % MONTHS + 1,
            day: day % self.days_per_month + 1,
            hour: (of_day / HOUR) as u32,
            minute: (of_day % HOUR / 60) as u32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DAY;
    use crate::Data;
    use crate::data::Month;

    #[test]
    fn a_year_is_24_days_from_october_to_september() {
        let time = Data::standard().time;
        assert_eq!(time.year(), 24 * DAY);
        let date = |quarter: u64| {
            let d = time.date(quarter * 900);
            (d.year, d.month, d.day, d.hour, d.minute)
        };
        assert_eq!(date(0), (1, 10, 1, 0, 0));
        assert_eq!(date(97), (1, 10, 2, 0, 15));
        assert_eq!(date(6 * 96), (1, 1, 1, 0, 0));
        assert_eq!(date(24 * 96 - 1), (1, 9, 2, 23, 45));
        assert_eq!(date(24 * 96), (2, 10, 1, 0, 0));
    }

    #[test]
    fn a_month_starts_on_its_first_day_at_midnight() {
        let time = Data::standard().time;
        for (year, month) in [(1, 10), (1, 12), (1, 1), (2, 9), (3, 10)] {
            let d = time.date(time.start_of(Month { year, month }));
            let is = (d.year, d.month, d.day, d.hour, d.minute);
            assert_eq!(is, (year, month, 1, 0, 0));
        }
    }
}

//! The calendar: every month has the same few days, and a year starts with the gas delivery.

use serde::Serialize;

use crate::data::{Month, TimeData};

const HOURS_PER_DAY: u32 = 24;
const MONTHS: u32 = 12;

/// A tick as a date.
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

impl TimeData {
    pub fn ticks_per_day(&self) -> u64 {
        u64::from(HOURS_PER_DAY * 60 / self.tick_minutes)
    }

    pub fn ticks_per_year(&self) -> u64 {
        self.ticks_per_day() * u64::from(self.days_per_month * MONTHS)
    }

    pub fn hours_per_tick(&self) -> f64 {
        f64::from(self.tick_minutes) / 60.0
    }

    /// The first tick of a month.
    pub fn start_of(&self, Month { year, month }: Month) -> u64 {
        let of_year = (month + MONTHS - self.first_month) % MONTHS;
        u64::from(year - 1) * self.ticks_per_year()
            + u64::from(of_year * self.days_per_month) * self.ticks_per_day()
    }

    pub fn date(&self, tick: u64) -> Date {
        let of_year = tick % self.ticks_per_year();
        let day = (of_year / self.ticks_per_day()) as u32;
        let minutes = (of_year % self.ticks_per_day()) as u32 * self.tick_minutes;
        Date {
            year: (tick / self.ticks_per_year()) as u32 + 1,
            month: (self.first_month - 1 + day / self.days_per_month) % MONTHS + 1,
            day: day % self.days_per_month + 1,
            hour: minutes / 60,
            minute: minutes % 60,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Data;
    use crate::data::Month;

    #[test]
    fn a_year_is_24_days_from_october_to_september() {
        let time = Data::standard().time;
        assert_eq!(time.ticks_per_year(), 24 * 96);
        let date = |tick| {
            let d = time.date(tick);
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

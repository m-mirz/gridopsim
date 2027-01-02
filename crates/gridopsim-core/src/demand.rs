//! What consumers want: a curve over the day that changes with the season, on a size that grows.

use std::f64::consts::TAU;

use crate::data::{ConsumerData, Data, Profile, TimeData};

/// Where the year is coldest, in months from the start of January.
const MIDWINTER: f64 = 0.5;

impl ConsumerData {
    /// What it wants at a tick, MW, if it appeared at the tick `since`.
    pub fn demand_mw(&self, data: &Data, since: u64, tick: u64) -> f64 {
        let years = (tick - since) as f64 / data.time.ticks_per_year() as f64;
        let size = self.peak_mw * (1.0 + self.growth_per_year).powf(years);
        size * data.profiles[&self.profile].at(&data.time, tick)
    }

    /// The most it wants in the game year of a tick, MW, counted from when it appeared.
    pub fn peak_of_year_mw(&self, data: &Data, since: u64, tick: u64) -> f64 {
        let year = data.time.ticks_per_year();
        let start = tick - tick % year;
        (start.max(since)..start + year)
            .map(|tick| self.demand_mw(data, since, tick))
            .fold(0.0, f64::max)
    }
}

impl Profile {
    /// The share of the yearly peak at a tick.
    fn at(&self, time: &TimeData, tick: u64) -> f64 {
        let winter = time.winter(tick);
        let hours = (tick % time.ticks_per_day()) as f64 * time.hours_per_tick();
        let (hour, within) = (hours as usize, hours.fract());
        let of_day =
            |day: &[f64; 24]| day[hour % 24] * (1.0 - within) + day[(hour + 1) % 24] * within;
        winter * of_day(&self.winter) + (1.0 - winter) * of_day(&self.summer)
    }
}

impl TimeData {
    /// How much of winter there is at a tick: 1 in the middle of January, 0 in the middle of July.
    fn winter(&self, tick: u64) -> f64 {
        let year = self.ticks_per_year();
        let months = f64::from(self.first_month - 1) + 12.0 * (tick % year) as f64 / year as f64;
        (1.0 + (TAU * (months - MIDWINTER) / 12.0).cos()) / 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn town(data: &Data) -> ConsumerData {
        data.sites[1].consumer.clone().unwrap()
    }

    /// Ticks since the start of the first October.
    fn at(month: u64, day: u64, hour: u64) -> u64 {
        ((month * 2 + day) * 24 + hour) * 4
    }

    #[test]
    fn a_town_wants_most_on_a_january_evening() {
        let data = Data::standard();
        let mut town = town(&data);
        town.growth_per_year = 0.0;
        let want = |tick| town.demand_mw(&data, 0, tick);
        let evening = want(at(3, 0, 18));
        assert!((evening - town.peak_mw).abs() < 0.01 * town.peak_mw);
        assert!(want(at(3, 0, 4)) < 0.5 * evening);
        assert!(want(at(9, 0, 18)) < 0.7 * evening);
        assert!((town.peak_of_year_mw(&data, 0, 0) - evening).abs() < 0.01 * evening);
    }

    #[test]
    fn a_consumer_grows_by_its_rate_each_year() {
        let data = Data::standard();
        let town = town(&data);
        let year = data.time.ticks_per_year();
        let grown = 1.0 + town.growth_per_year;
        let share = town.demand_mw(&data, 0, 100 + year) / town.demand_mw(&data, 0, 100);
        assert!((share - grown).abs() < 1e-9);
        let peaks = [0, year].map(|tick| town.peak_of_year_mw(&data, 0, tick));
        assert!((peaks[1] / peaks[0] - grown).abs() < 1e-9);
    }

    /// No step at midnight, at the turn of a month or of a year.
    #[test]
    fn demand_has_no_jumps() {
        let data = Data::standard();
        for consumer in data.sites.iter().filter_map(|s| s.consumer.as_ref()) {
            for tick in 0..2 * data.time.ticks_per_year() {
                let step =
                    consumer.demand_mw(&data, 0, tick + 1) - consumer.demand_mw(&data, 0, tick);
                assert!(step.abs() < 0.1 * consumer.peak_mw, "{step} MW at {tick}");
            }
        }
    }
}

//! One game: the world, what the grid does, and the only two ways to change either.

use std::collections::{BTreeMap, VecDeque};

use serde::Serialize;

use crate::command::{Command, Quote, Refusal};
use crate::data::{Data, Pace};
use crate::island::Point;
use crate::physics::{Cause, LineFlow, Physics, Solution};
use crate::protection::{heat_after, minutes_left};
use crate::snapshot::{Snapshot, Supply};
use crate::time::DAY;
use crate::world::{Id, World};

pub struct Game {
    pub(crate) data: Data,
    pub(crate) world: World,
    pub(crate) solution: Solution,
    pub(crate) events: VecDeque<Event>,
    physics: Physics,
    /// By substation with a low voltage or line overloaded of late: when it last was.
    strained: BTreeMap<Id, u64>,
    events_so_far: u32,
}

/// Something the player is told.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Event {
    /// Counts up through the game.
    pub id: u32,
    /// When, in seconds since the start.
    pub at: u64,
    pub tone: Tone,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    Good,
    Info,
    Warning,
    Alarm,
}

/// How many events are kept.
const EVENTS: usize = 50;
/// How long a low voltage or an overload has to be away to be news when it is back. Longer than a day,
/// as the same hours bring it back every day.
const QUIET: u64 = 2 * DAY;
pub(crate) const MWH_PER_GWH: f64 = 1000.0;

fn overloaded(flow: &LineFlow) -> bool {
    flow.loading > 1.0
}

impl Game {
    pub fn new(data: Data, seed: u64) -> Self {
        let world = World::new(&data, seed);
        let mut game = Self {
            data,
            world,
            solution: Solution::default(),
            events: VecDeque::new(),
            physics: Physics::default(),
            strained: BTreeMap::new(),
            events_so_far: 0,
        };
        game.deliver();
        game.solve();
        game
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    pub fn data(&self) -> &Data {
        &self.data
    }

    pub fn solution(&self) -> &Solution {
        &self.solution
    }

    pub fn events(&self) -> impl Iterator<Item = &Event> {
        self.events.iter()
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot::of(self)
    }

    /// Does what the player asks, and solves the grid again at once.
    pub fn apply(&mut self, command: Command) -> Result<(), Refusal> {
        command.check(&self.world, &self.data)?;
        command.run(&mut self.world, &self.data);
        // The player has to hear whether it helped.
        self.strained.clear();
        self.solve();
        Ok(())
    }

    pub fn quote(&self, command: &Command) -> Quote {
        command.quote(&self.world, &self.data)
    }

    /// What there is to say of a line not finished yet.
    pub fn quote_route(&self, from: Id, over: &[Point]) -> Quote {
        Quote::of_route(&self.world, &self.data, from, over)
    }

    /// Whether a line is overloaded: there is little time to act, so the clock runs slowly.
    pub fn incident(&self) -> bool {
        self.solution.lines.values().any(overloaded)
    }

    /// How the clock runs now.
    fn pace(&self) -> Pace {
        match self.incident() {
            true => self.data.time.incident,
            false => self.data.time.planning,
        }
    }

    /// When the tick that runs now ends. Planning ticks keep to the quarters of an hour.
    fn next_tick(&self) -> u64 {
        match self.incident() {
            true => self.world.now + self.data.time.incident.tick_seconds,
            false => self.data.time.next_planning(self.world.now),
        }
    }

    /// Seconds of play at normal speed that the tick that runs now takes.
    pub fn seconds_to_tick(&self) -> f64 {
        (self.next_tick() - self.world.now) as f64 / self.pace().speed
    }

    /// Lets one tick pass with the grid as it is, and solves it again for the next.
    pub fn tick(&mut self) {
        let next = self.next_tick();
        let seconds = next - self.world.now;
        self.count_energy(seconds as f64 / 3600.0);
        self.world.now = next;
        self.heat_lines(seconds as f64 / 60.0);
        if next.is_multiple_of(self.data.time.year()) {
            self.deliver();
        }
        for name in self.world.finish() {
            // Whether it helps is news.
            self.strained.clear();
            self.tell(Tone::Good, format!("{name} is in service"));
        }
        self.world.update_demand(&self.data);
        for id in self.world.add_sites(&self.data) {
            let consumer = &self.world.consumers[&id];
            let (name, peak) = (&consumer.data.name, consumer.data.peak_mw);
            self.tell(
                Tone::Info,
                format!("{name} wants a connection, for up to {peak:.0} MW"),
            );
        }
        self.solve();
    }

    /// Warms and cools the lines by what they carried, and trips those that are too hot.
    fn heat_lines(&mut self, minutes: f64) {
        let mut trips = Vec::new();
        for (&id, line) in &mut self.world.lines {
            let loading = self.solution.lines.get(&id).map_or(0.0, |f| f.loading);
            let time_constant = self.data.line_types[&line.line_type].thermal_minutes;
            line.heat = heat_after(line.heat, loading, minutes, time_constant);
            if loading > 1.0 && line.heat >= 1.0 {
                trips.push((id, loading));
            }
        }
        for (id, loading) in trips {
            self.world.trip(id, loading);
            // What this does to the others is news.
            self.strained.clear();
            let name = self.world.line_name(&self.world.lines[&id]);
            let percent = loading * 100.0;
            self.tell(
                Tone::Alarm,
                format!("{name} tripped: too hot at {percent:.0} % of its rating"),
            );
        }
    }

    /// Minutes until a line trips, if its loading stays. `None` if it is not overloaded.
    pub fn minutes_to_trip(&self, id: Id) -> Option<f64> {
        let line = self.world.lines.get(&id)?;
        let loading = self.solution.lines.get(&id)?.loading;
        let time_constant = self.data.line_types[&line.line_type].thermal_minutes;
        minutes_left(line.heat, loading, time_constant)
    }

    /// A year's delivery, a share of a full one, GWh. Years count from 1.
    pub(crate) fn delivery_gwh(&self, year: u32) -> f64 {
        let share = self.data.gas.deliveries.get(year as usize - 1);
        share.map_or(0.0, |share| share * self.data.gas.delivery_gwh)
    }

    fn deliver(&mut self) {
        let year = self.data.time.date(self.world.now).year;
        let gwh = self.delivery_gwh(year);
        self.world.gas_mwh += gwh * MWH_PER_GWH;
        if gwh > 0.0 {
            self.tell(Tone::Good, format!("Gas delivery: {gwh:.1} GWh"));
        } else {
            self.tell(Tone::Warning, "No gas delivery this year".into());
        }
    }

    /// What gas the plants burn, MW.
    pub(crate) fn gas_burn_mw(&self) -> f64 {
        (self.solution.plants.iter())
            .map(|(id, [p, _])| p.max(0.0) / self.world.plants[id].data.efficiency)
            .sum()
    }

    /// What the consumers will get at a later moment, MW, each the share of its demand that it gets now.
    fn expected_served(&self) -> impl Fn(u64) -> f64 {
        let shares: Vec<_> = (self.solution.consumers.iter())
            .map(|(id, served)| {
                let of = &self.world.consumers[id];
                (of, f64::from(served.feeders) / f64::from(of.data.feeders))
            })
            .collect();
        move |at| {
            let served = (shares.iter())
                .map(|(of, share)| share * of.data.demand_mw(&self.data, of.since, at));
            served.sum()
        }
    }

    /// The grid fee for energy, million euros.
    fn fee_meur(&self, mwh: f64) -> f64 {
        mwh * self.data.time.days_per_day() * self.data.money.fee_eur_per_mwh / 1e6
    }

    /// What the next month earns, million euros, if the consumers supplied now stay so.
    pub(crate) fn income_forecast(&self) -> f64 {
        let time = &self.data.time;
        let served_at = self.expected_served();
        let hours = time.planning.tick_seconds as f64 / 3600.0;
        let end = self.world.now + u64::from(time.days_per_month) * DAY;
        let ticks = (self.world.now..end).step_by(time.planning.tick_seconds as usize);
        self.fee_meur(ticks.map(|at| served_at(at) * hours).sum())
    }

    /// What is left of the stock at the end of the year, MWh, and when it is empty, if it is before.
    /// Each consumer keeps the share of its demand that it gets now, and the losses go with the
    /// square of the power.
    pub(crate) fn gas_forecast(&self) -> (f64, Option<u64>) {
        let time = &self.data.time;
        let start = self.world.now;
        let end = start - start % time.year() + time.year();
        let burn = self.gas_burn_mw();
        let served_at = self.expected_served();
        let now = served_at(start);
        let mut left = self.world.gas_mwh;
        if now <= 0.0 || burn <= 0.0 {
            return (left, None);
        }
        let losses = self.solution.losses_mw / now;
        let mut at = start;
        while at < end {
            let next = time.next_planning(at);
            let hours = (next - at) as f64 / 3600.0;
            let of_now = served_at(at) / now;
            left -= burn * of_now * (1.0 + losses * of_now) / (1.0 + losses) * hours;
            if left <= 0.0 {
                return (0.0, Some(next));
            }
            at = next;
        }
        (left, None)
    }

    /// The energy of the tick that passes, and the money for it. The last one before the stock is empty is served in full.
    fn count_energy(&mut self, hours: f64) {
        let burnt = (self.gas_burn_mw() * hours).min(self.world.gas_mwh);
        let had_gas = self.world.gas_mwh > 0.0;
        self.world.gas_mwh -= burnt;
        self.world.energy.gas_burnt_mwh += burnt;
        self.world.energy.losses_mwh += self.solution.losses_mw * hours;
        let served: f64 = self.solution.consumers.values().map(|s| s.mw).sum();
        let fee = self.fee_meur(served * hours);
        self.world.money.balance += fee;
        self.world.money.earned += fee;
        for (id, consumer) in &self.world.consumers {
            let served = self.solution.consumers.get(id).map_or(0.0, |s| s.mw);
            self.world.energy.served_mwh += served * hours;
            if consumer.connected {
                self.world.energy.not_served_mwh += (consumer.demand_mw - served) * hours;
            }
        }
        if had_gas && self.world.gas_mwh <= 0.0 {
            self.tell(Tone::Alarm, "Out of gas: the gas plants stop".into());
        }
    }

    fn solve(&mut self) {
        let solution = self.physics.solve(&self.world, &self.data);
        let before = std::mem::replace(&mut self.solution, solution);

        let mut news = Vec::new();
        for (id, consumer) in &mut self.world.consumers {
            let was = Supply::of(consumer, before.consumers.get(id).copied());
            let gets = self.solution.consumers.get(id).copied();
            consumer.connected |= gets.is_some_and(|s| s.feeders > 0);
            let is = Supply::of(consumer, gets);
            let name = &consumer.data.name;
            if was == is {
                continue;
            }
            let why = match self.solution.shed.get(id) {
                Some(Cause::Capacity) => ": the plants cannot cover it",
                Some(Cause::Undervoltage) => ": undervoltage",
                Some(Cause::Collapse) => ": the voltage would collapse",
                None => "",
            };
            news.push(match is {
                Supply::Waiting => continue,
                Supply::Full if was == Supply::Waiting => {
                    (Tone::Good, format!("{name} is connected"))
                }
                Supply::Full => (Tone::Good, format!("{name} has full supply again")),
                Supply::Part => (Tone::Warning, format!("{name} is partly cut off{why}")),
                Supply::Dark => (Tone::Alarm, format!("{name} is without power{why}")),
            });
        }
        let now = self.world.now;
        self.strained.retain(|_, last| now - *last <= QUIET);
        let low = self.data.physics.low_voltage_pu;
        for (id, &voltage) in &self.solution.voltages {
            if voltage >= low {
                continue;
            }
            let known = self.strained.insert(*id, now).is_some();
            if !known && !before.voltages.get(id).is_some_and(|v| *v < low) {
                let name = &self.world.substations[id].name;
                let text = format!("{name}: voltage is low, {voltage:.2} pu");
                news.push((Tone::Warning, text));
            }
        }
        for (id, flow) in &self.solution.lines {
            if !overloaded(flow) {
                continue;
            }
            let known = self.strained.insert(*id, now).is_some();
            if !known && !before.lines.get(id).is_some_and(overloaded) {
                let name = self.world.line_name(&self.world.lines[id]);
                let percent = flow.loading * 100.0;
                let minutes = self.minutes_to_trip(*id).unwrap_or_default().ceil();
                news.push((
                    Tone::Alarm,
                    format!("{name} is overloaded, {percent:.0} %: trips in {minutes:.0} min"),
                ));
            }
        }
        for (tone, text) in news {
            self.tell(tone, text);
        }
    }

    fn tell(&mut self, tone: Tone, text: String) {
        self.events_so_far += 1;
        self.events.push_back(Event {
            id: self.events_so_far,
            at: self.world.now,
            tone,
            text,
        });
        if self.events.len() > EVENTS {
            self.events.pop_front();
        }
    }
}

//! One game: the world, what the grid does, and the only two ways to change either.

use std::collections::{BTreeMap, VecDeque};

use serde::Serialize;

use crate::command::{Command, Quote, Refusal};
use crate::data::Data;
use crate::island::Point;
use crate::physics::{Cause, Physics, Solution};
use crate::snapshot::{Snapshot, Supply};
use crate::world::{Id, World};

pub struct Game {
    pub(crate) data: Data,
    pub(crate) world: World,
    pub(crate) solution: Solution,
    pub(crate) events: VecDeque<Event>,
    physics: Physics,
    /// By substation with a low voltage or line overloaded of late: the last tick it was.
    strained: BTreeMap<Id, u64>,
    events_so_far: u32,
}

/// Something the player is told.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Event {
    /// Counts up through the game.
    pub id: u32,
    pub tick: u64,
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
const QUIET_DAYS: u64 = 2;
pub(crate) const MWH_PER_GWH: f64 = 1000.0;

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
        Quote::of_route(&self.world, from, over)
    }

    /// Lets one tick pass with the grid as it is, and solves it again for the next.
    pub fn tick(&mut self) {
        self.count_energy();
        self.world.tick += 1;
        if self
            .world
            .tick
            .is_multiple_of(self.data.time.ticks_per_year())
        {
            self.deliver();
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

    /// A year's delivery, a share of a full one, GWh. Years count from 1.
    pub(crate) fn delivery_gwh(&self, year: u32) -> f64 {
        let share = self.data.gas.deliveries.get(year as usize - 1);
        share.map_or(0.0, |share| share * self.data.gas.delivery_gwh)
    }

    fn deliver(&mut self) {
        let year = self.data.time.date(self.world.tick).year;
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

    /// What is left of the stock at the end of the year, MWh, and the tick at which it is empty, if it is
    /// before. Each consumer keeps the share of its demand that it gets now, and the losses go with the
    /// square of the power.
    pub(crate) fn gas_forecast(&self) -> (f64, Option<u64>) {
        let time = &self.data.time;
        let year = time.ticks_per_year();
        let end = self.world.tick - self.world.tick % year + year;
        let burn = self.gas_burn_mw();
        let shares: Vec<_> = (self.solution.consumers.iter())
            .map(|(id, served)| {
                let of = &self.world.consumers[id];
                (of, f64::from(served.feeders) / f64::from(of.data.feeders))
            })
            .collect();
        let served_at = |tick| -> f64 {
            let served = (shares.iter())
                .map(|(of, share)| share * of.data.demand_mw(&self.data, of.since, tick));
            served.sum()
        };
        let now = served_at(self.world.tick);
        let mut left = self.world.gas_mwh;
        if now <= 0.0 || burn <= 0.0 {
            return (left, None);
        }
        let losses = self.solution.losses_mw / now;
        for tick in self.world.tick..end {
            let of_now = served_at(tick) / now;
            left -=
                burn * of_now * (1.0 + losses * of_now) / (1.0 + losses) * time.hours_per_tick();
            if left <= 0.0 {
                return (0.0, Some(tick + 1));
            }
        }
        (left, None)
    }

    /// The energy of the tick that passes. The last one before the stock is empty is served in full.
    fn count_energy(&mut self) {
        let hours = self.data.time.hours_per_tick();
        let burnt = (self.gas_burn_mw() * hours).min(self.world.gas_mwh);
        let had_gas = self.world.gas_mwh > 0.0;
        self.world.gas_mwh -= burnt;
        self.world.energy.gas_burnt_mwh += burnt;
        self.world.energy.losses_mwh += self.solution.losses_mw * hours;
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
        let now = self.world.tick;
        let quiet = QUIET_DAYS * self.data.time.ticks_per_day();
        self.strained.retain(|_, last| now - *last <= quiet);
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
            let over = |flow: &crate::physics::LineFlow| flow.loading > 1.0;
            if !over(flow) {
                continue;
            }
            let known = self.strained.insert(*id, now).is_some();
            if !known && !before.lines.get(id).is_some_and(over) {
                let name = self.world.line_name(&self.world.lines[id]);
                let percent = flow.loading * 100.0;
                news.push((
                    Tone::Warning,
                    format!("{name} is overloaded: {percent:.0} % of its rating"),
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
            tick: self.world.tick,
            tone,
            text,
        });
        if self.events.len() > EVENTS {
            self.events.pop_front();
        }
    }
}

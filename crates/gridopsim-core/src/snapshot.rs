//! All that a view needs of a game at one moment. Every view shows the same one.

use serde::Serialize;

use crate::data::ConsumerKind;
use crate::game::{Event, Game};
use crate::island::Point;
use crate::physics::{Cause, LineFlow};
use crate::time::Date;
use crate::world::{Consumer, Energy, Id};

#[derive(Clone, Debug, Serialize)]
pub struct Snapshot {
    pub tick: u64,
    pub date: Date,
    pub gas: Gas,
    pub balance: Balance,
    pub energy: Energy,
    pub substations: Vec<SubstationView>,
    pub lines: Vec<LineView>,
    pub events: Vec<Event>,
    /// How many power flows the last change took.
    pub solves: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Gas {
    pub stock_gwh: f64,
    /// What the plants burn now, MW.
    pub burn_mw: f64,
    /// How long the stock lasts at that. `None` if nothing is burnt.
    pub days_left: Option<f64>,
    /// When it is empty at that, deliveries aside.
    pub empty_on: Option<Date>,
    /// A full delivery, GWh.
    pub full_gwh: f64,
    pub days_to_delivery: f64,
    /// Those still to come, GWh, the next one first.
    pub deliveries_gwh: Vec<f64>,
}

/// MW over the whole island.
#[derive(Clone, Debug, Serialize)]
pub struct Balance {
    pub production: f64,
    /// What the plants that run could produce.
    pub capacity: f64,
    /// Of the consumers connected.
    pub demand: f64,
    pub served: f64,
    pub losses: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct SubstationView {
    pub id: Id,
    pub name: String,
    pub at: Point,
    pub kv: f64,
    pub own: bool,
    /// Per unit. `None` without a voltage.
    pub voltage: Option<f64>,
    /// Whether that is low enough for a warning.
    pub low_voltage: bool,
    pub lines: Vec<Id>,
    pub plants: Vec<PlantView>,
    pub consumers: Vec<ConsumerView>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PlantView {
    pub id: Id,
    pub name: String,
    pub p_max: f64,
    pub efficiency: f64,
    /// MW and Mvar.
    pub p: f64,
    pub q: f64,
    pub runs: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct ConsumerView {
    pub id: Id,
    pub name: String,
    pub kind: ConsumerKind,
    pub demand: f64,
    pub served: f64,
    /// All it has, and those that are closed and have supply.
    pub feeders: u32,
    pub feeders_on: u32,
    pub supply: Supply,
    /// Why it gets less than it wants, if it is connected to a plant that runs.
    pub cause: Option<Cause>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Supply {
    /// Never supplied so far.
    Waiting,
    Full,
    Part,
    Dark,
}

impl Supply {
    /// Of a consumer that gets this many MW.
    pub(crate) fn of(consumer: &Consumer, served: Option<f64>) -> Self {
        match served {
            _ if !consumer.connected => Supply::Waiting,
            Some(p) if p >= consumer.data.p_mw => Supply::Full,
            Some(p) if p > 0.0 => Supply::Part,
            _ => Supply::Dark,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct LineView {
    pub id: Id,
    pub name: String,
    pub from: Id,
    pub to: Id,
    /// From one substation to the other.
    pub route: Vec<Point>,
    pub circuit: u32,
    pub kv: f64,
    pub conductor: String,
    pub length_km: f64,
    pub rating_a: f64,
    /// Whether the breaker at each end is closed.
    pub closed: [bool; 2],
    /// `None` without a voltage.
    pub flow: Option<FlowView>,
}

#[derive(Clone, Debug, Serialize)]
pub struct FlowView {
    pub p: [f64; 2],
    pub q: [f64; 2],
    pub amps: f64,
    pub loading: f64,
    pub losses: f64,
}

impl From<&LineFlow> for FlowView {
    fn from(flow: &LineFlow) -> Self {
        Self {
            p: flow.p,
            q: flow.q,
            amps: flow.amps,
            loading: flow.loading,
            losses: flow.p[0] + flow.p[1],
        }
    }
}

impl Snapshot {
    pub(crate) fn of(game: &Game) -> Self {
        let (data, world, solution) = (&game.data, &game.world, &game.solution);
        let time = &data.time;
        let date = time.date(world.tick);

        let burn_mw = game.gas_burn_mw();
        let to_delivery = time.ticks_per_year() - world.tick % time.ticks_per_year();
        let days_left = (burn_mw > 0.0).then_some(world.gas_mwh / burn_mw / 24.0);
        let ticks_left = days_left.map(|days| (days * time.ticks_per_day() as f64) as u64);
        let gas = Gas {
            stock_gwh: world.gas_mwh / 1000.0,
            burn_mw,
            days_left,
            empty_on: ticks_left.map(|ticks| time.date(world.tick + ticks)),
            full_gwh: data.gas.delivery_gwh,
            days_to_delivery: to_delivery as f64 / time.ticks_per_day() as f64,
            deliveries_gwh: (date.year + 1..=data.gas.deliveries.len() as u32)
                .map(|year| game.delivery_gwh(year))
                .collect(),
        };

        let connected = world.consumers.values().filter(|c| c.connected);
        let balance = Balance {
            production: solution.plants.values().map(|[p, _]| p).sum(),
            capacity: (solution.plants.keys())
                .map(|id| world.plants[id].data.p_max_mw)
                .sum(),
            demand: connected.map(|c| c.data.p_mw).sum(),
            served: solution.consumers.values().sum(),
            losses: solution.losses_mw,
        };

        let substations = (world.substations.iter())
            .map(|(&id, s)| SubstationView {
                id,
                name: s.name.clone(),
                at: s.at,
                kv: data.levels[&s.level].kv,
                own: s.own,
                voltage: solution.voltages.get(&id).copied(),
                low_voltage: (solution.voltages.get(&id))
                    .is_some_and(|v| *v < data.physics.low_voltage_pu),
                lines: world.lines_at(id),
                plants: (world.plants.iter().filter(|(_, p)| p.substation == id))
                    .map(|(&id, plant)| {
                        let output = solution.plants.get(&id);
                        let [p, q] = output.copied().unwrap_or_default();
                        PlantView {
                            id,
                            name: plant.data.name.clone(),
                            p_max: plant.data.p_max_mw,
                            efficiency: plant.data.efficiency,
                            p,
                            q,
                            runs: output.is_some(),
                        }
                    })
                    .collect(),
                consumers: (world.consumers.iter().filter(|(_, c)| c.substation == id))
                    .map(|(&id, consumer)| {
                        let served = solution.consumers.get(&id).copied();
                        ConsumerView {
                            id,
                            name: consumer.data.name.clone(),
                            kind: consumer.data.kind,
                            demand: consumer.data.p_mw,
                            served: served.unwrap_or(0.0),
                            feeders: consumer.data.feeders,
                            feeders_on: served.map_or(0, |p| {
                                let each = consumer.data.p_mw / f64::from(consumer.data.feeders);
                                (p / each).round() as u32
                            }),
                            supply: Supply::of(consumer, served),
                            cause: solution.shed.get(&id).copied(),
                        }
                    })
                    .collect(),
            })
            .collect();

        let lines = (world.lines.iter())
            .map(|(&id, line)| {
                let [from, to] = line.ends.map(|e| e.substation);
                let of = &data.line_types[&line.line_type];
                let closed = |e: crate::world::LineEnd| {
                    world.bay(e.substation, e.bay).is_some_and(|b| b.breaker)
                };
                LineView {
                    id,
                    name: world.line_name(line),
                    from,
                    to,
                    route: world.route(from, &line.bends, to),
                    circuit: line.circuit,
                    kv: data.levels[&world.substations[&from].level].kv,
                    conductor: of.name.clone(),
                    length_km: line.length_km,
                    rating_a: of.rating_a,
                    closed: line.ends.map(closed),
                    flow: solution.lines.get(&id).map(FlowView::from),
                }
            })
            .collect();

        Self {
            tick: world.tick,
            date,
            gas,
            balance,
            energy: world.energy,
            substations,
            lines,
            events: game.events.iter().cloned().collect(),
            solves: solution.solves,
        }
    }
}

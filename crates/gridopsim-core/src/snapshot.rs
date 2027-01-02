//! All that a view needs of a game at one moment. Every view shows the same one.

use serde::Serialize;

use crate::data::{ConsumerKind, TimeData};
use crate::game::{Event, Game, MWH_PER_GWH};
use crate::island::Point;
use crate::physics::{Cause, LineFlow, Served};
use crate::time::Date;
use crate::world::{Consumer, Energy, Id, Money, Works};

#[derive(Clone, Debug, Serialize)]
pub struct Snapshot {
    /// Seconds since the start.
    pub now: u64,
    pub date: Date,
    /// Whether a line is overloaded, and the clock slow.
    pub incident: bool,
    pub gas: Gas,
    pub balance: Balance,
    pub energy: Energy,
    pub money: MoneyView,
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
    /// What is left at the end of the year, before a delivery, if the consumers supplied now stay so.
    pub left_gwh: f64,
    /// When the stock is empty, if that is sooner.
    pub empty_on: Option<Date>,
    /// A full delivery, GWh.
    pub full_gwh: f64,
    /// Those still to come, GWh, the next one first.
    pub deliveries_gwh: Vec<f64>,
}

/// Million euros.
#[derive(Clone, Debug, Serialize)]
pub struct MoneyView {
    #[serde(flatten)]
    pub so_far: Money,
    /// In the next month, if the consumers supplied now stay so.
    pub income_per_month: f64,
}

/// Something being built.
#[derive(Clone, Debug, Serialize)]
pub struct WorksView {
    pub ready_on: Date,
    /// The share that is built.
    pub built: f64,
    /// What is given back if it is given up now, million euros.
    pub refund: f64,
}

impl WorksView {
    fn of(works: &Works, now: u64, time: &TimeData) -> Self {
        let refund = works.refund(now);
        Self {
            ready_on: time.date(works.ready),
            built: (now - works.start) as f64 / (works.ready - works.start) as f64,
            refund,
        }
    }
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
    /// Until it is ready.
    pub works: Option<WorksView>,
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
    /// The most it wants this year.
    pub peak: f64,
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
    /// Of a consumer that gets this.
    pub(crate) fn of(consumer: &Consumer, served: Option<Served>) -> Self {
        match served {
            _ if !consumer.connected => Supply::Waiting,
            Some(s) if s.feeders == consumer.data.feeders => Supply::Full,
            Some(s) if s.feeders > 0 => Supply::Part,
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
    /// Until it is ready.
    pub works: Option<WorksView>,
    /// The loading its protection opened it at, if it is open since.
    pub tripped: Option<f64>,
    /// The conductor's temperature rise as a share of the permissible one.
    pub heat: f64,
    /// If it is overloaded, and its loading stays.
    pub minutes_to_trip: Option<f64>,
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
        let date = time.date(world.now);

        let burn_mw = game.gas_burn_mw();
        let (left_mwh, empty_at) = game.gas_forecast();
        let gas = Gas {
            stock_gwh: world.gas_mwh / MWH_PER_GWH,
            burn_mw,
            left_gwh: left_mwh / MWH_PER_GWH,
            empty_on: empty_at.map(|at| time.date(at)),
            full_gwh: data.gas.delivery_gwh,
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
            demand: connected.map(|c| c.demand_mw).sum(),
            served: solution.consumers.values().map(|s| s.mw).sum(),
            losses: solution.losses_mw,
        };

        let works =
            |works: &Option<Works>| works.as_ref().map(|w| WorksView::of(w, world.now, time));
        let substations = (world.substations.iter())
            .map(|(&id, s)| SubstationView {
                id,
                name: s.name.clone(),
                at: s.at,
                kv: data.levels[&s.level].kv,
                own: s.own,
                works: works(&s.works),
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
                            demand: consumer.demand_mw,
                            peak: consumer.peak_mw,
                            served: served.map_or(0.0, |s| s.mw),
                            feeders: consumer.data.feeders,
                            feeders_on: served.map_or(0, |s| s.feeders),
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
                    works: works(&line.works),
                    tripped: line.tripped,
                    heat: line.heat,
                    minutes_to_trip: game.minutes_to_trip(id),
                    flow: solution.lines.get(&id).map(FlowView::from),
                }
            })
            .collect();

        Self {
            now: world.now,
            date,
            incident: game.incident(),
            gas,
            balance,
            energy: world.energy,
            money: MoneyView {
                so_far: world.money,
                income_per_month: game.income_forecast(),
            },
            substations,
            lines,
            events: game.events.iter().cloned().collect(),
            solves: solution.solves,
        }
    }
}

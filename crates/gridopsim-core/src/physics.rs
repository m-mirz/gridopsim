//! The balance of each island of the grid, and its AC power flow.
//!
//! gridoxide's model is made from the world, and made anew when what is connected changes. In between,
//! only powers change in it, so that the solver keeps its factorization.
//!
//! Each island with a running plant is balanced before it is solved: its plants share consumption and
//! losses by their capacity, and where they cannot cover both, load is shed by priority. The losses
//! are those of the solution before, corrected until they fit. An island whose power flow has no
//! solution, or only one with voltages far too low, sheds load too, and is dark if nothing
//! helps. Load is shed a feeder at a time, so there is mostly a little more shed than has to be. So the answer is always a solved grid.

use std::collections::BTreeMap;
use std::f64::consts::PI;

use gridoxide_core::model::{self, Generator, Load, Model, Node, PowerFlow, Switch};
use gridoxide_core::powerflow::PowerFlowOptions;

use serde::Serialize;

use crate::data::Data;
use crate::world::{Bay, BayKind, Id, World};

/// How often the losses are corrected for one load. Each time leaves a few per cent of the error.
const CORRECTIONS: u32 = 8;

/// Why load is shed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Cause {
    /// The plants cannot cover it.
    Capacity,
    /// The grid could carry it only with a voltage too low for the consumers.
    Undervoltage,
    /// The grid cannot carry it: the power flow has no solution.
    Collapse,
}

/// What the grid does at one moment.
#[derive(Clone, Debug, Default)]
pub struct Solution {
    /// By substation, where it has a voltage: per unit of its level's.
    pub voltages: BTreeMap<Id, f64>,
    /// By line, where it has a voltage.
    pub lines: BTreeMap<Id, LineFlow>,
    /// By plant that runs: what it feeds in, MW and Mvar.
    pub plants: BTreeMap<Id, [f64; 2]>,
    /// By consumer in an island with a running plant.
    pub consumers: BTreeMap<Id, Served>,
    /// By consumer that gets less than it wants from an island with a running plant.
    pub shed: BTreeMap<Id, Cause>,
    pub losses_mw: f64,
    /// How many power flows it took.
    pub solves: u32,
    /// What gridoxide said to a model it did not take: a mistake in this module.
    pub error: Option<String>,
}

/// What a consumer gets.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Served {
    pub mw: f64,
    /// How many of its feeders are closed.
    pub feeders: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineFlow {
    /// Into the line at each end, MW and Mvar.
    pub p: [f64; 2],
    pub q: [f64; 2],
    /// At the end with more.
    pub amps: f64,
    /// Of its rating: 1 is full.
    pub loading: f64,
}

#[derive(Default)]
pub struct Physics {
    model: Model,
    /// Of what connections the model is.
    of: Option<u64>,
    islands: Vec<Island>,
}

/// A part of the grid that closed switches and lines hold together, if it has a plant.
struct Island {
    /// Largest first: the first that runs has the angle reference.
    plants: Vec<Id>,
    /// Those shed last first.
    consumers: Vec<Id>,
    losses_mw: f64,
}

/// An island on its way to a solution.
struct Attempt {
    island: usize,
    capacity: f64,
    /// The reference first.
    plants: Vec<Id>,
    /// The feeders of all its consumers, and how many of them to open.
    feeders: u32,
    open: u32,
    /// No fewer than this can be open, as far as is known.
    least: u32,
    /// The fewest open that worked.
    worked: Option<u32>,
    /// How many more to open next, while none has worked. It doubles, and the fewest that do are
    /// then found by halving: the same as opening one at a time, with fewer power flows.
    stride: u32,
    /// Why not all can be, if the grid is the reason.
    cause: Option<Cause>,
    corrections: u32,
    served: Vec<(Id, Served)>,
    scheduled: f64,
    dark: bool,
}

fn busbar(substation: Id, i: usize) -> String {
    format!("s{substation}.{i}")
}
/// On the busbars' side of a bay's breaker.
fn inner(bay: Id) -> String {
    format!("b{bay}.in")
}
/// On the other side of the breaker.
fn outer(bay: Id) -> String {
    format!("b{bay}.out")
}
/// Where the feeder is connected.
fn feeder(bay: Id) -> String {
    format!("b{bay}")
}

/// A bay's switches as id, ends, and whether they are closed.
fn switches(substation: Id, bay: &Bay) -> Vec<(String, String, String, bool)> {
    let id = bay.id;
    let mut all = vec![(format!("b{id}.q0"), inner(id), outer(id), bay.breaker)];
    for (i, &closed) in bay.busbar_disconnectors.iter().enumerate() {
        // A coupler's second busbar is beyond its breaker.
        let side = match (bay.kind, i) {
            (BayKind::Coupler, 1) => outer(id),
            _ => inner(id),
        };
        all.push((
            format!("b{id}.q{}", i + 1),
            busbar(substation, i),
            side,
            closed,
        ));
    }
    if bay.kind != BayKind::Coupler {
        all.push((
            format!("b{id}.q9"),
            outer(id),
            feeder(id),
            bay.feeder_disconnector,
        ));
    }
    all
}

/// The model of the grid as the world has it, without any power yet.
fn model_of(world: &World, data: &Data) -> Model {
    let mut model = Model::new(100.0);
    for (&id, substation) in &world.substations {
        let kv = data.levels[&substation.level].kv;
        for i in 0..substation.busbars {
            model.nodes.insert(busbar(id, i), Node::new(kv));
        }
        for bay in &substation.bays {
            model.nodes.insert(inner(bay.id), Node::new(kv));
            model.nodes.insert(outer(bay.id), Node::new(kv));
            if bay.kind != BayKind::Coupler {
                model.nodes.insert(feeder(bay.id), Node::new(kv));
            }
            for (switch, from, to, closed) in switches(id, bay) {
                let open = !closed;
                let name = None;
                model.switches.insert(
                    switch,
                    Switch {
                        name,
                        from,
                        to,
                        open,
                    },
                );
            }
        }
    }
    for (id, line) in &world.lines {
        let of = &data.line_types[&line.line_type];
        let [from, to] = line.ends.map(|e| feeder(e.bay));
        let km = line.length_km;
        let mut element = model::Line::new(from, to, of.r_ohm_per_km * km, of.x_ohm_per_km * km);
        element.b = 2.0 * PI * data.physics.frequency_hz * of.c_nf_per_km * 1e-9 * km;
        element.rating_a = [Some(of.rating_a); 2];
        model.lines.insert(id.to_string(), element);
    }
    for (id, plant) in &world.plants {
        let kv = data.levels[&world.substations[&plant.substation].level].kv;
        let mut generator = Generator::new(feeder(plant.bay), 0.0, 0.0);
        generator.voltage = Some(kv * data.physics.plant_voltage_pu);
        generator.p_max = Some(plant.data.p_max_mw);
        generator.in_service = false;
        model.generators.insert(id.to_string(), generator);
    }
    for (id, consumer) in &world.consumers {
        let mut load = Load::new(feeder(consumer.bay), 0.0, 0.0);
        load.in_service = false;
        model.loads.insert(id.to_string(), load);
    }
    model
}

/// The islands with a plant, found over closed switches and lines.
fn islands_of(world: &World, model: &Model) -> Vec<Island> {
    let mut parent: Vec<usize> = (0..model.nodes.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let at = |node: &str| model.nodes.position(node).expect("a node of the model");
    let joined = (model.switches.iter())
        .filter(|(_, s)| !s.open)
        .map(|(_, s)| (&s.from, &s.to))
        .chain(model.lines.iter().map(|(_, l)| (&l.from, &l.to)));
    for (a, b) in joined {
        let (a, b) = (root(&mut parent, at(a)), root(&mut parent, at(b)));
        parent[a] = b;
    }
    let mut islands: BTreeMap<usize, Island> = BTreeMap::new();
    for (&id, plant) in &world.plants {
        let island = islands.entry(root(&mut parent, at(&feeder(plant.bay))));
        let island = island.or_insert_with(|| Island {
            plants: Vec::new(),
            consumers: Vec::new(),
            losses_mw: 0.0,
        });
        island.plants.push(id);
    }
    for (&id, consumer) in &world.consumers {
        if let Some(island) = islands.get_mut(&root(&mut parent, at(&feeder(consumer.bay)))) {
            island.consumers.push(id);
        }
    }
    let mut islands: Vec<Island> = islands.into_values().collect();
    for island in &mut islands {
        let size = |id: &Id| world.plants[id].data.p_max_mw;
        island.plants.sort_by(|a, b| size(b).total_cmp(&size(a)));
        let priority = |id: &Id| world.consumers[id].data.priority;
        island.consumers.sort_by_key(priority);
    }
    islands
}

impl Attempt {
    /// What each consumer gets with this many feeders open: those shed first lose theirs first.
    fn serve(&self, world: &World, island: &Island) -> Vec<(Id, Served)> {
        let mut open = self.open;
        let served = island.consumers.iter().rev().map(|id| {
            let consumer = &world.consumers[id];
            let all = consumer.data.feeders;
            let here = open.min(all);
            open -= here;
            let feeders = all - here;
            let mw = match here {
                0 => consumer.demand_mw,
                _ => consumer.demand_mw * f64::from(feeders) / f64::from(all),
            };
            (*id, Served { mw, feeders })
        });
        served.collect()
    }

    /// Opens feeders until the plants cover the rest and these losses.
    fn schedule(&mut self, world: &World, island: &Island) {
        loop {
            self.served = self.serve(world, island);
            let served: f64 = self.served.iter().map(|(_, s)| s.mw).sum();
            self.scheduled = served + island.losses_mw;
            if self.scheduled <= self.capacity || self.open == self.feeders {
                return;
            }
            self.open += 1;
            self.least = self.open;
        }
    }

    /// The grid cannot do it with this many open: tries more, or gives up.
    fn fails(&mut self, island: &mut Island, cause: Cause) {
        // What stands in the way of the whole demand is what the player is told.
        self.cause.get_or_insert(cause);
        self.corrections = 0;
        island.losses_mw = 0.0;
        self.least = self.least.max(self.open + 1);
        self.dark = self.least > self.feeders;
        self.open = match self.worked {
            Some(worked) if worked > self.open => self.least.midpoint(worked),
            _ => {
                self.worked = None;
                self.stride *= 2;
                (self.open + self.stride / 2).min(self.feeders)
            }
        };
    }

    /// The grid can do it with this many open. Whether fewer would not do.
    fn works(&mut self) -> bool {
        self.worked = Some(self.open);
        if self.open <= self.least {
            return true;
        }
        self.open = self.least.midpoint(self.open);
        self.corrections = 0;
        false
    }
}

impl Physics {
    /// Balances and solves the grid as the world has it now.
    pub fn solve(&mut self, world: &World, data: &Data) -> Solution {
        if self.of != Some(world.connections()) {
            self.model = model_of(world, data);
            self.islands = islands_of(world, &self.model);
            self.of = Some(world.connections());
        }
        let mut solves = 0;
        let mut error = None;
        let mut attempts: Vec<Attempt> = (self.islands.iter().enumerate())
            .map(|(island, of)| {
                let runs = world.gas_mwh > 0.0;
                let size = |id: &Id| world.plants[id].data.p_max_mw;
                Attempt {
                    island,
                    capacity: of.plants.iter().map(size).sum(),
                    plants: of.plants.clone(),
                    feeders: (of.consumers.iter())
                        .map(|id| world.consumers[id].data.feeders)
                        .sum(),
                    open: 0,
                    least: 0,
                    worked: None,
                    stride: 1,
                    cause: None,
                    corrections: 0,
                    served: Vec::new(),
                    scheduled: 0.0,
                    dark: !runs,
                }
            })
            .collect();

        // Ends: each round either settles, or some island sheds, goes dark or corrects its losses,
        // or narrows down how many feeders to open, each of which it does only so often.
        let flow = loop {
            for attempt in attempts.iter_mut().filter(|a| !a.dark) {
                attempt.schedule(world, &self.islands[attempt.island]);
            }
            if attempts.iter().all(|a| a.dark) {
                self.set(world, &attempts, None);
                break None;
            }
            self.set(world, &attempts, None);
            solves += 1;
            let flow = match self.model.power_flow(PowerFlowOptions::default()) {
                Ok(flow) if flow.converged => flow,
                Ok(_) => {
                    // An island without a solution can keep the others from theirs, so each is
                    // asked by itself which one it is.
                    let live: Vec<usize> =
                        (0..attempts.len()).filter(|&i| !attempts[i].dark).collect();
                    let mut failed = Vec::new();
                    for &i in &live {
                        if live.len() > 1 {
                            self.set(world, &attempts, Some(i));
                            solves += 1;
                            let alone = self.model.power_flow(PowerFlowOptions::default());
                            if alone.is_ok_and(|flow| flow.converged) {
                                continue;
                            }
                        }
                        failed.push(i);
                    }
                    // Each alone has one, but not all together: numbers only, so all shed.
                    let failed = if failed.is_empty() { live } else { failed };
                    for i in failed {
                        let island = attempts[i].island;
                        attempts[i].fails(&mut self.islands[island], Cause::Collapse);
                    }
                    continue;
                }
                Err(e) => {
                    error = Some(e.to_string());
                    attempts.iter_mut().for_each(|a| a.dark = true);
                    continue;
                }
            };
            let mut settled = true;
            for attempt in attempts.iter_mut().filter(|a| !a.dark) {
                let island = &mut self.islands[attempt.island];
                let enough = attempt.served.iter().all(|(id, _)| {
                    let node = feeder(world.consumers[id].bay);
                    let voltage = flow.voltages.get(&node).map_or(0.0, |v| v.pu);
                    voltage >= data.physics.shed_below_pu
                });
                if !enough {
                    attempt.fails(island, Cause::Undervoltage);
                    settled = false;
                    continue;
                }
                // What the reference had to add to its schedule is what the losses were wrong by.
                let total: f64 = (attempt.plants.iter())
                    .filter_map(|id| flow.generators.get(&id.to_string()))
                    .map(|g| g.p)
                    .sum();
                let wrong = total - attempt.scheduled;
                if wrong.abs() > data.physics.loss_tolerance_mw && attempt.corrections < CORRECTIONS
                {
                    island.losses_mw = (island.losses_mw + wrong).max(0.0);
                    attempt.corrections += 1;
                    settled = false;
                } else if !attempt.works() {
                    settled = false;
                }
            }
            if settled {
                break Some(flow);
            }
        };
        let mut solution = flow.map_or_else(Solution::default, |flow| read(world, data, &flow));
        for attempt in attempts.iter().filter(|a| !a.dark) {
            solution.consumers.extend(attempt.served.iter().copied());
        }
        for attempt in &attempts {
            let cause = match attempt.cause {
                Some(cause) => cause,
                // No plant runs.
                None if attempt.dark => continue,
                None => Cause::Capacity,
            };
            for id in &self.islands[attempt.island].consumers {
                let gets = solution.consumers.get(id).copied().unwrap_or_default();
                if gets.feeders < world.consumers[id].data.feeders {
                    solution.shed.insert(*id, cause);
                }
            }
        }
        solution.solves = solves;
        solution.error = error;
        solution
    }

    /// Writes the schedules into the model: of all islands, or of `only` one, the others dark.
    fn set(&mut self, world: &World, attempts: &[Attempt], only: Option<usize>) {
        for (i, attempt) in attempts.iter().enumerate() {
            let on = !attempt.dark && only.is_none_or(|o| o == i);
            for (place, id) in attempt.plants.iter().enumerate() {
                let plant = &world.plants[id];
                let node = feeder(plant.bay);
                let reference = (on && place == 0).then_some(0.0);
                // The nodes decide the buses, so they are touched only for a change.
                if (self.model.nodes.get(&node)).is_some_and(|n| n.reference != reference) {
                    self.model.nodes.get_mut(&node).expect("found").reference = reference;
                }
                let generator = self.model.generators.get_mut(&id.to_string());
                let generator = generator.expect("a generator per plant");
                generator.in_service = on;
                generator.p = (attempt.scheduled * plant.data.p_max_mw / attempt.capacity).into();
            }
            for (id, served) in &attempt.served {
                let load = self.model.loads.get_mut(&id.to_string());
                let load = load.expect("a load per consumer");
                let power_factor = world.consumers[id].data.power_factor;
                load.in_service = on;
                load.p = served.mw.into();
                load.q = (served.mw * power_factor.acos().tan()).into();
            }
        }
    }
}

fn read(world: &World, data: &Data, flow: &PowerFlow<f64>) -> Solution {
    let mut solution = Solution::default();
    for (&id, substation) in &world.substations {
        let busbars = (0..substation.busbars).filter_map(|i| flow.voltages.get(&busbar(id, i)));
        if let Some(voltage) = busbars.map(|v| v.pu).reduce(f64::max) {
            solution.voltages.insert(id, voltage);
        }
    }
    for (&id, line) in &world.lines {
        let Some(ends) = flow.lines.get(&id.to_string()) else {
            continue;
        };
        let kv = (line.ends).map(|e| flow.voltages.get(&feeder(e.bay)).map(|v| v.kv));
        let [Some(kv_from), Some(kv_to)] = kv else {
            continue;
        };
        // MVA over √3·kV is kA.
        let amps = |f: &model::Flow<f64>, kv: f64| 1000.0 * f.p.hypot(f.q) / (3f64.sqrt() * kv);
        let amps = amps(&ends[0], kv_from).max(amps(&ends[1], kv_to));
        let [p, q] = [ends.map(|f| f.p), ends.map(|f| f.q)];
        let loading = amps / data.line_types[&line.line_type].rating_a;
        let flow = LineFlow {
            p,
            q,
            amps,
            loading,
        };
        solution.lines.insert(id, flow);
        solution.losses_mw += p[0] + p[1];
    }
    for &id in world.plants.keys() {
        if let Some(g) = flow.generators.get(&id.to_string()) {
            solution.plants.insert(id, [g.p, g.q]);
        }
    }
    solution
}

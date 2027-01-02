//! What there is in the game, apart from the physics: who owns what, where, and how it is switched.
//!
//! Every change to how the grid is connected goes through a method here that counts it, so that
//! [`Physics`](crate::physics::Physics) knows when to make its model anew.

use std::collections::BTreeMap;
use std::f64::consts::TAU;

use serde::Serialize;

use crate::data::{ConsumerData, Data, PlantData, Site};
use crate::island::{Island, Point, distance};
use crate::rng::Rng;
use crate::time::DAY;

/// Of a substation, bay, line, plant or consumer: never given twice in a game.
pub type Id = u32;

#[derive(Clone, Debug)]
pub struct World {
    pub island: Island,
    pub substations: BTreeMap<Id, Substation>,
    pub lines: BTreeMap<Id, Line>,
    pub plants: BTreeMap<Id, Plant>,
    pub consumers: BTreeMap<Id, Consumer>,
    /// Seconds since the start.
    pub now: u64,
    /// In stock, MWh of gas.
    pub gas_mwh: f64,
    /// MWh over the whole game.
    pub energy: Energy,
    pub money: Money,
    next_id: Id,
    names_given: usize,
    connections: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Energy {
    pub served_mwh: f64,
    /// What consumers wanted and did not get since they were first supplied.
    pub not_served_mwh: f64,
    pub losses_mwh: f64,
    pub gas_burnt_mwh: f64,
}

/// Million euros.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Money {
    pub balance: f64,
    /// Over the whole game.
    pub earned: f64,
    /// Over the whole game, less what was given back.
    pub spent: f64,
}

/// What building something costs and how long it takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Price {
    pub meur: f64,
    pub seconds: u64,
}

/// Something being built.
#[derive(Clone, Copy, Debug)]
pub struct Works {
    pub start: u64,
    pub ready: u64,
    pub meur: f64,
}

impl Works {
    /// What is given back if it is given up: the share not built yet.
    pub fn refund(&self, now: u64) -> f64 {
        let left = self.ready.saturating_sub(now) as f64;
        self.meur * left / (self.ready - self.start) as f64
    }
}

#[derive(Clone, Debug)]
pub struct Substation {
    pub name: String,
    pub at: Point,
    /// Its voltage level, a key of [`Data::levels`].
    pub level: String,
    pub busbars: usize,
    pub bays: Vec<Bay>,
    /// Whether the player built it, and may remove it.
    pub own: bool,
    /// Until it is ready.
    pub works: Option<Works>,
}

/// What connects to the busbars: a disconnector to each of them, a breaker, and then a disconnector
/// to what the bay is for. A coupler's breaker is between its two busbar disconnectors instead.
#[derive(Clone, Debug)]
pub struct Bay {
    pub id: Id,
    pub kind: BayKind,
    /// Whether it is closed, as the disconnectors below.
    pub breaker: bool,
    pub busbar_disconnectors: Vec<bool>,
    /// The one to the feeder. A coupler has none, and does not read it.
    pub feeder_disconnector: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BayKind {
    Coupler,
    Line(Id),
    Plant(Id),
    Consumer(Id),
}

/// One circuit.
#[derive(Clone, Debug)]
pub struct Line {
    pub ends: [LineEnd; 2],
    /// Where it turns on its way.
    pub bends: Vec<Point>,
    pub length_km: f64,
    /// A key of [`Data::line_types`].
    pub line_type: String,
    /// From 1, among those between the same substations.
    pub circuit: u32,
    /// Of its conductor, see [`protection`](crate::protection).
    pub heat: f64,
    /// The loading its protection opened it at, if it was not closed since.
    pub tripped: Option<f64>,
    /// Until it is ready. Its breakers are open and stay so.
    pub works: Option<Works>,
}

#[derive(Clone, Copy, Debug)]
pub struct LineEnd {
    pub substation: Id,
    pub bay: Id,
}

#[derive(Clone, Debug)]
pub struct Plant {
    pub substation: Id,
    pub bay: Id,
    pub data: PlantData,
}

#[derive(Clone, Debug)]
pub struct Consumer {
    pub substation: Id,
    pub bay: Id,
    pub data: ConsumerData,
    /// When it appeared.
    pub since: u64,
    /// What it wants now, and the most it wants this year, MW.
    pub demand_mw: f64,
    pub peak_mw: f64,
    /// Whether it was ever supplied: what it lacks counts from then on.
    pub connected: bool,
}

impl World {
    /// The island with its first sites, nothing connected, and the first delivery in stock.
    pub fn new(data: &Data, seed: u64) -> Self {
        let mut world = Self {
            island: Island::new(&data.island, &mut Rng::new(seed)),
            substations: BTreeMap::new(),
            lines: BTreeMap::new(),
            plants: BTreeMap::new(),
            consumers: BTreeMap::new(),
            now: 0,
            gas_mwh: 0.0,
            energy: Energy::default(),
            money: Money {
                balance: data.money.start_meur,
                ..Money::default()
            },
            next_id: 1,
            names_given: 0,
            connections: 0,
        };
        world.add_sites(data);
        world
    }

    /// Adds the sites that appear at this moment, and returns their consumers.
    pub(crate) fn add_sites(&mut self, data: &Data) -> Vec<Id> {
        let appears = |site: &Site| site.appears.map_or(0, |month| data.time.start_of(month));
        let now = self.now;
        (data.sites.iter())
            .filter(|site| appears(site) == now)
            .filter_map(|site| self.add_site(data, site))
            .collect()
    }

    /// Whether no other substation is too close.
    pub fn has_room(&self, data: &Data, at: Point) -> bool {
        let near = data.substation.min_distance_km;
        (self.substations.values()).all(|s| distance(s.at, at) >= near)
    }

    /// The free place nearest to one on land, searched in rings around it. The place itself if the
    /// island has none.
    fn free_place(&self, data: &Data, wanted: Point) -> Point {
        const DIRECTIONS: u32 = 16;
        let step = data.substation.min_distance_km / 2.0;
        let rings = (2.0 * data.island.radius_km / step) as u32;
        let around = (1..=rings).flat_map(|ring| {
            (0..DIRECTIONS).map(move |i| {
                let (sin, cos) = (TAU * f64::from(i) / f64::from(DIRECTIONS)).sin_cos();
                let r = f64::from(ring) * step;
                [wanted[0] + r * cos, wanted[1] + r * sin]
            })
        });
        std::iter::once(wanted)
            .chain(around)
            .find(|&at| self.island.is_land(at) && self.has_room(data, at))
            .unwrap_or(wanted)
    }

    /// Returns its consumer, if it has one.
    fn add_site(&mut self, data: &Data, site: &Site) -> Option<Id> {
        let wanted = self.island.place(site.bearing_deg, site.from_centre);
        let at = self.free_place(data, wanted);
        let substation = self.add_substation(data, site.name.clone(), at, &site.level, false);
        if let Some(plant) = &site.plant {
            let id = self.id();
            let bay = self.add_bay(substation, BayKind::Plant(id));
            let data = plant.clone();
            self.plants.insert(
                id,
                Plant {
                    substation,
                    bay,
                    data,
                },
            );
        }
        let of = site.consumer.as_ref()?;
        let id = self.id();
        let bay = self.add_bay(substation, BayKind::Consumer(id));
        let consumer = Consumer {
            substation,
            bay,
            data: of.clone(),
            since: self.now,
            demand_mw: of.demand_mw(data, self.now, self.now),
            peak_mw: of.peak_of_year_mw(data, self.now, self.now),
            connected: false,
        };
        self.consumers.insert(id, consumer);
        Some(id)
    }

    /// Sets what the consumers want to that of this moment.
    pub(crate) fn update_demand(&mut self, data: &Data) {
        let new_year = self.now.is_multiple_of(data.time.year());
        for consumer in self.consumers.values_mut() {
            consumer.demand_mw = consumer.data.demand_mw(data, consumer.since, self.now);
            if new_year {
                let (of, since) = (&consumer.data, consumer.since);
                consumer.peak_mw = of.peak_of_year_mw(data, since, self.now);
            }
        }
    }

    fn id(&mut self) -> Id {
        self.next_id += 1;
        self.next_id - 1
    }

    /// Differs after every change to how the grid is connected.
    pub fn connections(&self) -> u64 {
        self.connections
    }

    /// The player's: named from the list, then numbered.
    pub fn build_substation(&mut self, data: &Data, at: Point) -> Id {
        let given = self.names_given;
        self.names_given += 1;
        let name = (data.substation_names.get(given))
            .cloned()
            .unwrap_or_else(|| format!("Substation {}", given + 1));
        let price = Self::substation_price(data);
        let id = self.add_substation(data, name, at, &data.substation.level, true);
        let works = self.start(price, 0);
        self.substations.get_mut(&id).expect("just added").works = works;
        id
    }

    pub fn substation_price(data: &Data) -> Price {
        Price {
            meur: data.substation.cost_meur,
            seconds: seconds_of(data.building.substation_days),
        }
    }

    /// Of a line from a substation.
    pub fn line_price(&self, data: &Data, from: Id, km: f64) -> Price {
        let line_type = data.line_type_at(&self.substations[&from].level);
        let building = &data.building;
        Price {
            meur: km * line_type.cost_meur_per_km + 2.0 * data.substation.bay_cost_meur,
            seconds: seconds_of(building.line_days + km / building.line_km_per_day),
        }
    }

    /// Pays for something, which is ready no sooner than `after`. `None` if that is at once.
    fn start(&mut self, price: Price, after: u64) -> Option<Works> {
        self.money.balance -= price.meur;
        self.money.spent += price.meur;
        let ready = after.max(self.now + price.seconds);
        (ready > self.now).then_some(Works {
            start: self.now,
            ready,
            meur: price.meur,
        })
    }

    fn give_up(&mut self, works: Option<Works>) {
        let refund = works.map_or(0.0, |works| works.refund(self.now));
        self.money.balance += refund;
        self.money.spent -= refund;
    }

    /// Takes into service what is ready by now, and returns the names.
    pub(crate) fn finish(&mut self) -> Vec<String> {
        let now = self.now;
        let ready = |works: &Option<Works>| works.is_some_and(|w| w.ready <= now);
        let mut names = Vec::new();
        for substation in self.substations.values_mut() {
            if ready(&substation.works) {
                substation.works = None;
                names.push(substation.name.clone());
            }
        }
        let lines: Vec<Id> = (self.lines.iter())
            .filter(|(_, line)| ready(&line.works))
            .map(|(id, _)| *id)
            .collect();
        for id in lines {
            self.lines.get_mut(&id).expect("found").works = None;
            self.switch_line(id, true);
            names.push(self.line_name(&self.lines[&id]));
        }
        names
    }

    fn add_substation(
        &mut self,
        data: &Data,
        name: String,
        at: Point,
        level: &str,
        own: bool,
    ) -> Id {
        let id = self.id();
        let busbars = data.substation.busbars;
        let substation = Substation {
            name,
            at,
            level: level.to_string(),
            busbars,
            bays: Vec::new(),
            own,
            works: None,
        };
        self.substations.insert(id, substation);
        if busbars == 2 {
            self.add_bay(id, BayKind::Coupler);
        }
        self.connections += 1;
        id
    }

    /// Adds a bay with its breaker closed. Feeders take turns between the busbars.
    fn add_bay(&mut self, substation: Id, kind: BayKind) -> Id {
        let id = self.id();
        let substation = (self.substations.get_mut(&substation)).expect("a bay's substation");
        let feeders = (substation.bays.iter()).filter(|b| b.kind != BayKind::Coupler);
        let busbar = feeders.count() % substation.busbars;
        let on = |i| kind == BayKind::Coupler || i == busbar;
        substation.bays.push(Bay {
            id,
            kind,
            breaker: true,
            busbar_disconnectors: (0..substation.busbars).map(on).collect(),
            feeder_disconnector: true,
        });
        self.connections += 1;
        id
    }

    /// The way of a line, from the one substation over its bends to the other.
    pub fn route(&self, from: Id, bends: &[Point], to: Id) -> Vec<Point> {
        let mut route = vec![self.substations[&from].at];
        route.extend_from_slice(bends);
        route.push(self.substations[&to].at);
        route
    }

    pub fn build_line(&mut self, data: &Data, from: Id, bends: Vec<Point>, to: Id) -> Id {
        let id = self.id();
        let length_km = length(&self.route(from, &bends, to));
        let taken: Vec<u32> = self.between(from, to).map(|l| l.circuit).collect();
        let circuit = (1..).find(|c| !taken.contains(c)).expect("a free number");
        let ends = [from, to].map(|substation| LineEnd {
            substation,
            bay: self.add_bay(substation, BayKind::Line(id)),
        });
        let price = self.line_price(data, from, length_km);
        let after = [from, to].map(|id| self.substations[&id].works.map_or(0, |w| w.ready));
        let works = self.start(price, after[0].max(after[1]));
        let line = Line {
            ends,
            bends,
            length_km,
            line_type: data.levels[&self.substations[&from].level].line.clone(),
            circuit,
            heat: 0.0,
            tripped: None,
            works,
        };
        self.lines.insert(id, line);
        if works.is_some() {
            self.switch_line(id, false);
        }
        self.connections += 1;
        id
    }

    fn between(&self, a: Id, b: Id) -> impl Iterator<Item = &Line> {
        self.lines.values().filter(move |l| {
            let ends = l.ends.map(|e| e.substation);
            ends == [a, b] || ends == [b, a]
        })
    }

    /// `Eastvale – Norrholm`, with the circuit's number from the second on.
    pub fn line_name(&self, line: &Line) -> String {
        let [a, b] = line
            .ends
            .map(|e| self.substations[&e.substation].name.as_str());
        match line.circuit {
            1 => format!("{a} – {b}"),
            n => format!("{a} – {b} {n}"),
        }
    }

    pub fn remove_line(&mut self, id: Id) {
        let Some(line) = self.lines.remove(&id) else {
            return;
        };
        self.give_up(line.works);
        for end in line.ends {
            if let Some(substation) = self.substations.get_mut(&end.substation) {
                substation.bays.retain(|bay| bay.id != end.bay);
            }
        }
        self.connections += 1;
    }

    /// Removes a substation with the lines to it.
    pub fn remove_substation(&mut self, id: Id) {
        for line in self.lines_at(id) {
            self.remove_line(line);
        }
        let works = self.substations.remove(&id).and_then(|s| s.works);
        self.give_up(works);
        self.connections += 1;
    }

    pub fn lines_at(&self, substation: Id) -> Vec<Id> {
        let at = |l: &Line| l.ends.iter().any(|e| e.substation == substation);
        (self.lines.iter().filter(|(_, l)| at(l)))
            .map(|(id, _)| *id)
            .collect()
    }

    pub fn bay(&self, substation: Id, bay: Id) -> Option<&Bay> {
        let bays = &self.substations.get(&substation)?.bays;
        bays.iter().find(|b| b.id == bay)
    }

    /// Opens or closes the breakers at both ends.
    pub fn switch_line(&mut self, id: Id, closed: bool) {
        for end in self.lines[&id].ends {
            self.set_breaker(end.substation, end.bay, closed);
        }
    }

    /// What a line's protection does.
    pub(crate) fn trip(&mut self, id: Id, loading: f64) {
        self.switch_line(id, false);
        if let Some(line) = self.lines.get_mut(&id) {
            line.tripped = Some(loading);
        }
    }

    /// Whether there is such a bay.
    pub fn set_breaker(&mut self, substation: Id, bay: Id, closed: bool) -> bool {
        let Some(bay) = (self.substations.get_mut(&substation))
            .and_then(|s| s.bays.iter_mut().find(|b| b.id == bay))
        else {
            return false;
        };
        if bay.breaker != closed {
            bay.breaker = closed;
            self.connections += 1;
            if let (BayKind::Line(id), true) = (bay.kind, closed)
                && let Some(line) = self.lines.get_mut(&id)
            {
                line.tripped = None;
            }
        }
        true
    }
}

fn seconds_of(days: f64) -> u64 {
    (days * DAY as f64).round() as u64
}

pub fn length(route: &[Point]) -> f64 {
    route.windows(2).map(|w| distance(w[0], w[1])).sum()
}

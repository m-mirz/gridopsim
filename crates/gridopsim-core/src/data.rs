//! The game's numbers, all from one file: `data/game.json`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Data {
    pub time: TimeData,
    pub gas: GasData,
    pub money: MoneyData,
    pub building: BuildingData,
    pub physics: PhysicsData,
    /// Voltage levels by name.
    pub levels: BTreeMap<String, Level>,
    pub line_types: BTreeMap<String, LineType>,
    /// How demand runs over day and year, by name.
    pub profiles: BTreeMap<String, Profile>,
    pub substation: SubstationData,
    pub island: IslandData,
    /// The substations of others, each with the plant or consumer at it.
    pub sites: Vec<Site>,
    /// Names for the player's substations, in the order they are given out.
    pub substation_names: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimeData {
    pub planning: Pace,
    /// While a line is overloaded.
    pub incident: Pace,
    /// How many days of each month are played.
    pub days_per_month: u32,
    /// The month the game starts in, 1 to 12. Gas is delivered at its start, every year.
    pub first_month: u32,
}

/// How the clock runs. An incident's tick has to go into a planning one without a rest.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pace {
    /// Of game time.
    pub tick_seconds: u64,
    /// Seconds of game time in one of play, at normal speed.
    pub speed: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GasData {
    /// A full delivery, GWh of gas.
    pub delivery_gwh: f64,
    /// Each year's share of a full delivery. None after the last.
    pub deliveries: Vec<f64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoneyData {
    /// Million euros at the start.
    pub start_meur: f64,
    /// The grid fee for what consumers get. A day played earns what the days it stands for would.
    pub fee_eur_per_mwh: f64,
}

/// How long building takes, in days as they are played.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildingData {
    /// For any line, and then for its length.
    pub line_days: f64,
    pub line_km_per_day: f64,
    pub substation_days: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhysicsData {
    pub frequency_hz: f64,
    /// What plants hold at their busbar, per unit of the level's voltage.
    pub plant_voltage_pu: f64,
    /// Below this, the player is warned.
    pub low_voltage_pu: f64,
    /// An island where a consumer's voltage would be lower than this sheds load, as undervoltage
    /// relays do.
    pub shed_below_pu: f64,
    /// How closely the plants' schedule has to match consumption and losses.
    pub loss_tolerance_mw: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Level {
    pub kv: f64,
    /// The type of the lines built at this level, a key of [`Data::line_types`].
    pub line: String,
}

/// An overhead line's values per circuit and kilometre.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LineType {
    pub name: String,
    pub r_ohm_per_km: f64,
    pub x_ohm_per_km: f64,
    pub c_nf_per_km: f64,
    /// The current it may carry for good.
    pub rating_a: f64,
    /// The time constant at which its conductor warms and cools.
    pub thermal_minutes: f64,
    pub cost_meur_per_km: f64,
}

/// Demand over a day in midwinter and one in midsummer, as shares of the yearly peak at each full hour.
/// The days between are a mix of the two.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub winter: [f64; 24],
    pub summer: [f64; 24],
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubstationData {
    /// The level the player's substations are at.
    pub level: String,
    /// Busbars per substation, joined by a coupler where there are two.
    pub busbars: usize,
    /// How far substations have to be apart.
    pub min_distance_km: f64,
    /// Without the bays for its lines.
    pub cost_meur: f64,
    /// A line has one at each end.
    pub bay_cost_meur: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IslandData {
    pub radius_km: f64,
    /// Corners of the coast.
    pub vertices: usize,
    /// How far the coast leaves a circle, as a share of the radius.
    pub roughness: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Site {
    pub name: String,
    pub level: String,
    /// From the island's centre, clockwise from north.
    pub bearing_deg: f64,
    /// 0 is the centre, 1 is the coast. If the player has built there, it gets the nearest free place.
    pub from_centre: f64,
    /// At the start of the game if not given.
    pub appears: Option<Month>,
    pub plant: Option<PlantData>,
    pub consumer: Option<ConsumerData>,
}

/// The start of a month.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Month {
    /// Of the game, from 1.
    pub year: u32,
    /// Of the calendar, 1 to 12.
    pub month: u32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlantData {
    pub name: String,
    pub p_max_mw: f64,
    /// Electricity out per gas in.
    pub efficiency: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConsumerKind {
    Town,
    Factory,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConsumerData {
    pub kind: ConsumerKind,
    pub name: String,
    /// The most it wants in a year, at its size when it appears.
    pub peak_mw: f64,
    /// A share of its size, compounding.
    pub growth_per_year: f64,
    /// A key of [`Data::profiles`].
    pub profile: String,
    /// Inductive.
    pub power_factor: f64,
    /// The 20 kV feeders it is supplied by, of equal load. Load is shed by opening them.
    pub feeders: u32,
    /// 1 is shed last.
    pub priority: u32,
}

impl Data {
    /// The game's own numbers.
    pub fn standard() -> Self {
        serde_json::from_str(include_str!("../data/game.json")).expect("data/game.json is valid")
    }

    pub fn line_type_at(&self, level: &str) -> &LineType {
        &self.line_types[&self.levels[level].line]
    }
}

//! What the player can do, and when it is refused.

use serde::{Deserialize, Serialize};

use crate::data::Data;
use crate::island::{Point, distance};
use crate::world::{Id, World, length};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    BuildSubstation {
        at: Point,
    },
    /// One circuit, turning at `bends`.
    BuildLine {
        from: Id,
        to: Id,
        #[serde(default)]
        bends: Vec<Point>,
    },
    RemoveLine {
        id: Id,
    },
    /// Also removes the lines to it.
    RemoveSubstation {
        id: Id,
    },
    /// Opens or closes the breakers at both ends.
    SwitchLine {
        id: Id,
        closed: bool,
    },
    SetBreaker {
        substation: Id,
        bay: Id,
        closed: bool,
    },
}

/// Why a command was not done. Nothing has changed then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// It names something that is not there.
    Unknown,
    AtSea,
    CrossesSea,
    TooClose,
    SameSubstation,
    OtherLevel,
    TooManyBends,
    NotYours,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Refusal::Unknown => "It is no longer there",
            Refusal::AtSea => "A substation needs land",
            Refusal::CrossesSea => "An overhead line cannot cross the sea",
            Refusal::TooClose => "Too close to another substation",
            Refusal::SameSubstation => "A line needs two substations",
            Refusal::OtherLevel => "The substations have different voltage levels",
            Refusal::TooManyBends => "Too many bends",
            Refusal::NotYours => "It belongs to somebody else",
        })
    }
}

/// What a command would do, asked before it is given.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Quote {
    /// Of the line, or what there is of it.
    pub length_km: Option<f64>,
    /// Why it would be refused.
    pub refusal: Option<String>,
}

const MOST_BENDS: usize = 50;

fn over_land(world: &World, route: &[Point]) -> Result<(), Refusal> {
    let sea = route.iter().any(|p| !world.island.is_land(*p))
        || (route.windows(2)).any(|w| world.island.crosses_sea(w[0], w[1]));
    if sea {
        Err(Refusal::CrossesSea)
    } else {
        Ok(())
    }
}

impl Quote {
    /// Of a line that so far goes from a substation over these places.
    pub fn of_route(world: &World, from: Id, over: &[Point]) -> Self {
        let Some(start) = world.substations.get(&from) else {
            let refusal = Some(Refusal::Unknown.to_string());
            return Self {
                length_km: None,
                refusal,
            };
        };
        let route: Vec<Point> = std::iter::once(start.at)
            .chain(over.iter().copied())
            .collect();
        Self {
            length_km: Some(length(&route)),
            refusal: over_land(world, &route).err().map(|r| r.to_string()),
        }
    }
}

impl Command {
    /// Whether it can be done in this world.
    pub fn check(&self, world: &World, data: &Data) -> Result<(), Refusal> {
        let line = |id: &Id| world.lines.get(id).ok_or(Refusal::Unknown);
        let substation = |id: &Id| world.substations.get(id).ok_or(Refusal::Unknown);
        match self {
            Command::BuildSubstation { at } => {
                if !world.island.is_land(*at) {
                    return Err(Refusal::AtSea);
                }
                let near = data.substation.min_distance_km;
                let mut others = world.substations.values();
                match others.any(|s| distance(s.at, *at) < near) {
                    true => Err(Refusal::TooClose),
                    false => Ok(()),
                }
            }
            Command::BuildLine { from, to, bends } => {
                let (a, b) = (substation(from)?, substation(to)?);
                if from == to {
                    return Err(Refusal::SameSubstation);
                }
                if a.level != b.level {
                    return Err(Refusal::OtherLevel);
                }
                if bends.len() > MOST_BENDS {
                    return Err(Refusal::TooManyBends);
                }
                over_land(world, &world.route(*from, bends, *to))
            }
            Command::RemoveLine { id } | Command::SwitchLine { id, .. } => line(id).map(|_| ()),
            Command::RemoveSubstation { id } => match substation(id)?.own {
                true => Ok(()),
                false => Err(Refusal::NotYours),
            },
            Command::SetBreaker {
                substation, bay, ..
            } => match world.bay(*substation, *bay) {
                Some(_) => Ok(()),
                None => Err(Refusal::Unknown),
            },
        }
    }

    pub fn quote(&self, world: &World, data: &Data) -> Quote {
        let known = |id: &Id| world.substations.contains_key(id);
        let length_km = match self {
            Command::BuildLine { from, to, bends } if known(from) && known(to) => {
                Some(length(&world.route(*from, bends, *to)))
            }
            _ => None,
        };
        let refusal = self.check(world, data).err().map(|r| r.to_string());
        Quote { length_km, refusal }
    }

    /// Does what [`check`](Self::check) allowed.
    pub(crate) fn run(self, world: &mut World, data: &Data) {
        match self {
            Command::BuildSubstation { at } => {
                world.build_substation(data, at);
            }
            Command::BuildLine { from, to, bends } => {
                world.build_line(data, from, bends, to);
            }
            Command::RemoveLine { id } => world.remove_line(id),
            Command::RemoveSubstation { id } => world.remove_substation(id),
            Command::SwitchLine { id, closed } => {
                for end in world.lines[&id].ends {
                    world.set_breaker(end.substation, end.bay, closed);
                }
            }
            Command::SetBreaker {
                substation,
                bay,
                closed,
            } => {
                world.set_breaker(substation, bay, closed);
            }
        }
    }
}

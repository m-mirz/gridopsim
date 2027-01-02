//! Whole games, without a screen.

use gridopsim_core::data::Month;
use gridopsim_core::physics::Cause;
use gridopsim_core::rng::Rng;
use gridopsim_core::snapshot::Supply;
use gridopsim_core::world::Id;
use gridopsim_core::{Command, Data, Game, Refusal, Snapshot};

/// As long as nothing is overloaded.
const TICKS_PER_DAY: u64 = 96;
const TICKS_PER_YEAR: u64 = 24 * TICKS_PER_DAY;

/// Whatever is built is there at once, and costs nothing.
fn free_and_at_once(data: &mut Data) {
    for line_type in data.line_types.values_mut() {
        line_type.cost_meur_per_km = 0.0;
    }
    (data.substation.cost_meur, data.substation.bay_cost_meur) = (0.0, 0.0);
    data.building.line_days = 0.0;
    data.building.line_km_per_day = f64::INFINITY;
    data.building.substation_days = 0.0;
}

/// The game's numbers, but for what building takes.
fn building_aside() -> Data {
    let mut data = Data::standard();
    free_and_at_once(&mut data);
    data
}

/// The same without the consumers that appear later.
fn only_the_first() -> Data {
    let mut data = Data::standard();
    data.sites.retain(|site| site.appears.is_none());
    free_and_at_once(&mut data);
    data
}

/// The game's numbers, but only the first consumers, which always want their peak.
fn steady() -> Data {
    let mut data = only_the_first();
    for profile in data.profiles.values_mut() {
        (profile.winter, profile.summer) = ([1.0; 24], [1.0; 24]);
    }
    for consumer in data.sites.iter_mut().filter_map(|s| s.consumer.as_mut()) {
        consumer.growth_per_year = 0.0;
    }
    data
}

fn game() -> Game {
    Game::new(steady(), 1)
}

fn at(game: &Game, name: &str) -> Id {
    let snapshot = game.snapshot();
    let found = snapshot.substations.iter().find(|s| s.name == name);
    found.unwrap_or_else(|| panic!("no {name}")).id
}

fn line(from: Id, to: Id) -> Command {
    let bends = Vec::new();
    Command::BuildLine { from, to, bends }
}

/// The plant, the town and the factory.
fn sites(game: &Game) -> [Id; 3] {
    ["Port Meridian", "Eastvale", "Norrholm"].map(|name| at(game, name))
}

fn supplies(snapshot: &Snapshot) -> Vec<Supply> {
    let consumers = snapshot.substations.iter().flat_map(|s| &s.consumers);
    consumers.map(|c| c.supply).collect()
}

/// What has to hold for any grid whatsoever.
fn check(game: &Game) {
    let s = game.snapshot();
    assert_eq!(game.solution().error, None);
    let b = &s.balance;
    let off = b.production - b.served - b.losses;
    assert!(off.abs() < 0.05, "out of balance by {off} MW: {b:?}");
    assert!(b.production <= b.capacity + 0.05, "{b:?}");
    assert!(s.gas.stock_gwh >= 0.0);
    for v in s.substations.iter().filter_map(|s| s.voltage) {
        assert!(v.is_finite() && v > 0.5 && v < 1.5, "{v} per unit");
    }
    for c in s.substations.iter().flat_map(|s| &s.consumers) {
        assert!((0.0..=c.demand).contains(&c.served), "{c:?}");
    }
}

#[test]
fn a_line_to_each_consumer_supplies_both() {
    let mut game = game();
    let [plant, town, factory] = sites(&game);
    assert_eq!(supplies(&game.snapshot()), [Supply::Waiting; 2]);
    assert_eq!(game.snapshot().balance.production, 0.0);

    game.apply(line(plant, town)).unwrap();
    assert_eq!(supplies(&game.snapshot()), [Supply::Full, Supply::Waiting]);
    game.apply(line(plant, factory)).unwrap();
    let snapshot = game.snapshot();
    assert_eq!(supplies(&snapshot), [Supply::Full; 2]);
    assert_eq!(snapshot.balance.served, 100.0);
    assert!(snapshot.balance.losses > 0.5 && snapshot.balance.losses < 10.0);
    check(&game);
}

/// Against the textbook: the voltage at the end of a short line by hand.
#[test]
fn losses_and_current_are_those_of_the_conductor() {
    let mut game = game();
    let [plant, town, _] = sites(&game);
    game.apply(line(plant, town)).unwrap();
    let snapshot = game.snapshot();
    let (line, flow) = (&snapshot.lines[0], snapshot.lines[0].flow.as_ref().unwrap());
    // 60 MW at a power factor of 0.97, at the voltage solved: 3·I²·R, the charging current aside.
    let voltage = snapshot.substations.iter().find(|s| s.id == town);
    let kv = 110.0 * voltage.unwrap().voltage.unwrap();
    let amps = 60e3 / 0.97 / (3f64.sqrt() * kv);
    let losses = 3.0 * amps * amps * 0.1095 * line.length_km / 1e6;
    assert!(
        (flow.amps - amps).abs() < 0.03 * amps,
        "{} A, {amps} A",
        flow.amps
    );
    assert!((flow.losses - losses).abs() < 0.05 * losses);
    assert!((flow.loading - flow.amps / 680.0).abs() < 1e-12);
}

#[test]
fn an_open_line_leaves_the_town_dark_and_its_energy_counts() {
    let mut game = game();
    let [plant, town, _] = sites(&game);
    game.apply(line(plant, town)).unwrap();
    let id = game.snapshot().lines[0].id;
    game.apply(Command::SwitchLine { id, closed: false })
        .unwrap();
    assert_eq!(supplies(&game.snapshot())[0], Supply::Dark);
    assert!(game.snapshot().lines[0].flow.is_none());
    (0..4).for_each(|_| game.tick());
    // An hour of the town, but not of the factory, which was never connected.
    assert!((game.snapshot().energy.not_served_mwh - 60.0).abs() < 1e-9);
    game.apply(Command::SwitchLine { id, closed: true })
        .unwrap();
    assert_eq!(supplies(&game.snapshot())[0], Supply::Full);
    check(&game);
}

#[test]
fn a_line_open_at_one_end_draws_only_its_charging_power() {
    let mut game = game();
    let [plant, town, _] = sites(&game);
    game.apply(line(plant, town)).unwrap();
    let (&id, of) = game.world().lines.iter().next().unwrap();
    let end = of.ends[1];
    let open = Command::SetBreaker {
        substation: end.substation,
        bay: end.bay,
        closed: false,
    };
    game.apply(open).unwrap();
    let flow = game.solution().lines[&id];
    // 110 kV at 1.05 per unit and 2.89 µS/km.
    let charging = 115.5f64.powi(2) * 2.89e-6 * game.world().lines[&id].length_km;
    assert!((flow.q[0] + charging).abs() < 0.02 * charging, "{flow:?}");
    assert!(flow.p[0].abs() < 0.01 && flow.p[1].abs() < 1e-6);
    assert_eq!(supplies(&game.snapshot())[0], Supply::Dark);
    check(&game);
}

#[test]
fn parallel_circuits_share_the_flow_and_are_numbered() {
    let mut game = game();
    let [plant, town, _] = sites(&game);
    game.apply(line(plant, town)).unwrap();
    let one = game.snapshot().balance.losses;
    game.apply(line(town, plant)).unwrap();
    let snapshot = game.snapshot();
    // Half, and a little less, as the voltage at the town is higher.
    let share = snapshot.balance.losses / one;
    assert!(share > 0.4 && share < 0.5, "{share}");
    assert_eq!(
        snapshot.lines.iter().map(|l| l.circuit).collect::<Vec<_>>(),
        [1, 2]
    );
    game.apply(Command::RemoveLine {
        id: snapshot.lines[0].id,
    })
    .unwrap();
    game.apply(line(plant, town)).unwrap();
    let circuits: Vec<u32> = game.snapshot().lines.iter().map(|l| l.circuit).collect();
    assert_eq!(circuits, [2, 1]);
}

#[test]
fn the_gas_runs_out_and_the_next_delivery_brings_the_lights_back() {
    let mut game = game();
    let [plant, town, factory] = sites(&game);
    game.apply(line(plant, town)).unwrap();
    game.apply(line(plant, factory)).unwrap();
    let forecast = game.snapshot().gas.empty_on.unwrap();
    let year = TICKS_PER_YEAR;
    let mut empty = None;
    for _ in 0..year {
        game.tick();
        if empty.is_none() && game.snapshot().gas.stock_gwh == 0.0 {
            empty = Some(game.snapshot().date);
            assert_eq!(supplies(&game.snapshot()), [Supply::Dark; 2]);
        }
    }
    let empty = empty.expect("a full delivery does not last a year");
    assert_eq!(empty, forecast);
    let snapshot = game.snapshot();
    assert_eq!((snapshot.date.year, snapshot.date.month), (2, 10));
    assert_eq!(supplies(&snapshot), [Supply::Full; 2]);
    assert!((snapshot.gas.stock_gwh - 71.25).abs() < 1e-9);
    check(&game);
}

#[test]
fn deliveries_end_after_the_last_year() {
    let mut game = game();
    for _ in 0..6 * TICKS_PER_YEAR {
        game.tick();
    }
    let gas = game.snapshot().gas;
    assert!((gas.stock_gwh - 95.0 * 2.5).abs() < 1e-9);
    assert!(gas.deliveries_gwh.is_empty());
}

#[test]
fn what_a_plant_cannot_cover_is_shed_by_priority() {
    let mut data = steady();
    data.sites[0].plant.as_mut().unwrap().p_max_mw = 80.0;
    let mut game = Game::new(data, 1);
    let [plant, town, factory] = sites(&game);
    game.apply(line(plant, town)).unwrap();
    game.apply(line(plant, factory)).unwrap();
    let snapshot = game.snapshot();
    // The town is shed last.
    assert_eq!(supplies(&snapshot), [Supply::Full, Supply::Part]);
    let causes: Vec<Cause> = game.solution().shed.values().copied().collect();
    assert_eq!(causes, [Cause::Capacity]);
    // One more of the factory's feeders, 10 MW each, would be too much with the losses.
    assert_eq!(snapshot.balance.served, 70.0);
    check(&game);
}

/// Far more than a line can carry: no solution of the power flow, so load goes until there is one.
#[test]
fn a_grid_without_a_solution_sheds_load() {
    let mut data = steady();
    data.sites[0].plant.as_mut().unwrap().p_max_mw = 5000.0;
    data.sites[1].consumer.as_mut().unwrap().peak_mw = 800.0;
    let mut game = Game::new(data, 1);
    let [plant, town, _] = sites(&game);
    game.apply(line(plant, town)).unwrap();
    let snapshot = game.snapshot();
    assert_eq!(supplies(&snapshot)[0], Supply::Part);
    assert!(snapshot.balance.served > 50.0 && snapshot.balance.served < 400.0);
    assert!(game.solution().solves < 100);
    let causes: Vec<Cause> = game.solution().shed.values().copied().collect();
    assert_eq!(causes, [Cause::Collapse]);
    let events: Vec<&str> = game.events().map(|e| e.text.as_str()).collect();
    assert!(events.contains(&"Eastvale is partly cut off: the voltage would collapse"));
    check(&game);
}

/// Both consumers on one circuit: with the longer way first, the far end's voltage gets too low. The
/// power flow has a solution all the same, so it is no collapse, and one feeder of the factory is enough.
#[test]
fn a_long_way_first_ends_in_undervoltage() {
    let chain = |order: fn([Id; 3]) -> [Id; 3]| {
        let mut game = game();
        let [a, b, c] = order(sites(&game));
        game.apply(line(a, b)).unwrap();
        game.apply(line(b, c)).unwrap();
        check(&game);
        game
    };
    let town_first = chain(|[plant, town, factory]| [plant, town, factory]);
    let causes: Vec<Cause> = town_first.solution().shed.values().copied().collect();
    assert_eq!(causes, [Cause::Undervoltage]);
    let factory = at(&town_first, "Norrholm");
    let voltage = town_first.solution().voltages[&factory];
    assert!((0.84..0.86).contains(&voltage), "{voltage}");
    assert_eq!(town_first.snapshot().balance.served, 90.0);

    let factory_first = chain(|[plant, town, factory]| [plant, factory, town]);
    assert!(factory_first.solution().shed.is_empty());
    let events: Vec<&str> = factory_first.events().map(|e| e.text.as_str()).collect();
    assert!(
        events.contains(&"Eastvale: voltage is low, 0.85 pu"),
        "{events:?}"
    );
}

/// However the number of feeders to open is searched for, one fewer must not do.
#[test]
fn no_feeder_is_opened_that_need_not_be() {
    let served = |feeders: u32, peak_mw: f64| {
        let mut data = steady();
        data.sites[0].plant.as_mut().unwrap().p_max_mw = 5000.0;
        let town = data.sites[1].consumer.as_mut().unwrap();
        (town.peak_mw, town.feeders) = (peak_mw, feeders);
        let mut game = Game::new(data, 1);
        let [plant, town, _] = sites(&game);
        game.apply(line(plant, town)).unwrap();
        check(&game);
        game.snapshot().balance.served
    };
    for feeders in 1..=24 {
        let gets = served(feeders, 400.0);
        let each = 400.0 / f64::from(feeders);
        // The same town without the feeders shed is served in full, and with one more it is not.
        if gets > 0.0 {
            assert_eq!(served(1, gets), gets, "{feeders} feeders");
        }
        assert_eq!(served(1, gets + each), 0.0, "{feeders} feeders");
    }
}

/// The island with no solution must not take the other one down.
#[test]
fn an_island_that_collapses_leaves_the_other_alone() {
    let mut data = steady();
    let mut second = data.sites[0].clone();
    second.name = "Second".into();
    second.bearing_deg = 300.0;
    data.sites.push(second);
    data.sites[0].plant.as_mut().unwrap().p_max_mw = 5000.0;
    data.sites[1].consumer.as_mut().unwrap().peak_mw = 3000.0;
    let mut game = Game::new(data, 1);
    let [plant, town, factory] = sites(&game);
    let second = at(&game, "Second");
    game.apply(line(second, factory)).unwrap();
    game.apply(line(plant, town)).unwrap();
    assert_eq!(supplies(&game.snapshot())[1], Supply::Full);
    assert_ne!(supplies(&game.snapshot())[0], Supply::Full);
    check(&game);
}

#[test]
fn plants_share_the_load_by_capacity() {
    let mut data = steady();
    let mut second = data.sites[0].clone();
    second.name = "Second".into();
    second.bearing_deg = 300.0;
    second.plant.as_mut().unwrap().p_max_mw = 75.0;
    data.sites.push(second);
    let mut game = Game::new(data, 1);
    let [plant, town, _] = sites(&game);
    let second = at(&game, "Second");
    game.apply(line(plant, town)).unwrap();
    game.apply(line(second, town)).unwrap();
    let outputs: Vec<f64> = game.solution().plants.values().map(|[p, _]| *p).collect();
    assert!((outputs[0] - 2.0 * outputs[1]).abs() < 0.05, "{outputs:?}");
    check(&game);
}

#[test]
fn commands_that_make_no_sense_are_refused_and_change_nothing() {
    let mut game = game();
    let [plant, town, _] = sites(&game);
    let before = serde_json::to_string(&game.snapshot()).unwrap();
    let near = game.world().substations[&town].at;
    let bends = vec![[90.0, 0.0]];
    let refused = [
        (Command::BuildSubstation { at: [90.0, 0.0] }, Refusal::AtSea),
        (
            Command::BuildSubstation {
                at: [f64::NAN, 0.0],
            },
            Refusal::AtSea,
        ),
        (Command::BuildSubstation { at: near }, Refusal::TooClose),
        (line(town, town), Refusal::SameSubstation),
        (line(town, 999), Refusal::Unknown),
        (
            Command::BuildLine {
                from: plant,
                to: town,
                bends,
            },
            Refusal::CrossesSea,
        ),
        (Command::RemoveSubstation { id: town }, Refusal::NotYours),
        (Command::RemoveLine { id: town }, Refusal::Unknown),
    ];
    for (command, why) in refused {
        assert!(game.quote(&command).refusal.is_some());
        assert_eq!(game.apply(command), Err(why));
    }
    assert_eq!(serde_json::to_string(&game.snapshot()).unwrap(), before);
}

#[test]
fn a_substation_goes_with_its_lines() {
    let mut game = game();
    let [plant, town, factory] = sites(&game);
    game.apply(Command::BuildSubstation { at: [0.0, 0.0] })
        .unwrap();
    let hub = at(&game, "Ashby");
    for to in [plant, town, factory] {
        game.apply(line(hub, to)).unwrap();
    }
    assert_eq!(supplies(&game.snapshot()), [Supply::Full; 2]);
    game.apply(Command::RemoveSubstation { id: hub }).unwrap();
    assert!(game.snapshot().lines.is_empty());
    assert_eq!(supplies(&game.snapshot()), [Supply::Dark; 2]);
    check(&game);
}

/// Something a player might do, or not, at random.
fn random_command(game: &Game, rng: &mut Rng) -> Command {
    let snapshot = game.snapshot();
    let mut pick = |n: usize| (rng.unit() * n as f64) as usize;
    let substation = &snapshot.substations[pick(snapshot.substations.len())];
    let other = snapshot.substations[pick(snapshot.substations.len())].id;
    let lines = &snapshot.lines;
    match pick(10) {
        0 | 1 => Command::BuildSubstation {
            at: [pick(100) as f64 - 50.0, pick(100) as f64 - 50.0],
        },
        2 if !lines.is_empty() => Command::RemoveLine {
            id: lines[pick(lines.len())].id,
        },
        3 if pick(4) == 0 => Command::RemoveSubstation { id: substation.id },
        4 | 5 if !lines.is_empty() => Command::SwitchLine {
            id: lines[pick(lines.len())].id,
            closed: pick(3) > 0,
        },
        6 | 7 => {
            let bays = &game.world().substations[&substation.id].bays;
            match bays.len() {
                0 => line(substation.id, other),
                n => Command::SetBreaker {
                    substation: substation.id,
                    bay: bays[pick(n)].id,
                    closed: pick(3) > 0,
                },
            }
        }
        _ => line(substation.id, other),
    }
}

/// Any grid a player can make has a solution or is dark, balances, and never stops the game. The
/// same commands make the same game.
#[test]
fn random_games_hold_together_and_repeat() {
    let play = |seed: u64| {
        let mut rng = Rng::new(seed);
        let mut data = match seed % 2 {
            0 => building_aside(),
            _ => Data::standard(),
        };
        data.money.start_meur = 1e4;
        // Now and then more than one line can carry.
        for site in &mut data.sites {
            if let Some(consumer) = &mut site.consumer {
                consumer.peak_mw *= rng.between(0.5, 6.0);
            }
        }
        data.sites[0].plant.as_mut().unwrap().p_max_mw = rng.between(50.0, 900.0);
        let mut game = Game::new(data, seed);
        for _ in 0..80 {
            let command = random_command(&game, &mut rng);
            let _ = game.apply(command);
            check(&game);
            game.tick();
            check(&game);
        }
        serde_json::to_string(&game.snapshot()).unwrap()
    };
    for seed in 0..6 {
        assert_eq!(play(seed), play(seed), "seed {seed}");
    }
}

/// With demand as it is in the game, and both consumers supplied all along.
#[test]
fn a_year_of_changing_demand_is_as_forecast_and_makes_no_noise() {
    let mut game = Game::new(only_the_first(), 1);
    let [plant, town, factory] = sites(&game);
    for to in [town, factory] {
        game.apply(line(plant, to)).unwrap();
        game.apply(line(plant, to)).unwrap();
    }
    let peak = |game: &Game| {
        game.world()
            .consumers
            .values()
            .map(|c| c.peak_mw)
            .sum::<f64>()
    };
    let (first_peak, events) = (peak(&game), game.events().count());
    let forecast = game.snapshot().gas;
    assert_eq!(forecast.empty_on, None);
    let mut served = Vec::new();
    for _ in 1..TICKS_PER_YEAR {
        game.tick();
        check(&game);
        assert_eq!(supplies(&game.snapshot()), [Supply::Full; 2]);
        served.push(game.snapshot().balance.served);
    }
    let most = served.iter().copied().fold(0.0, f64::max);
    let least = served.iter().copied().fold(f64::MAX, f64::min);
    assert!(most <= first_peak && most > 0.95 * first_peak, "{most} MW");
    assert!(least < 0.6 * most, "{least} MW, {most} MW");
    assert_eq!(game.events().count(), events);
    let left = game.snapshot().gas.stock_gwh;
    assert!(
        (left - forecast.left_gwh).abs() < 1.0,
        "{left} GWh, {forecast:?}"
    );
    assert_eq!(game.snapshot().energy.not_served_mwh, 0.0);
    game.tick();
    assert!(peak(&game) > 1.02 * first_peak);
}

fn run_to(game: &mut Game, year: u32, month: u32) {
    let then = (game.data().time).start_of(Month { year, month });
    while game.world().now < then {
        game.tick();
    }
}

#[test]
fn a_new_consumer_appears_asks_and_waits() {
    let mut game = Game::new(building_aside(), 1);
    run_to(&mut game, 1, 11);
    assert_eq!(game.snapshot().substations.len(), 3);
    run_to(&mut game, 1, 12);
    let texts: Vec<&str> = game.events().map(|e| e.text.as_str()).collect();
    assert!(texts.contains(&"Westhaven wants a connection, for up to 12 MW"));
    assert_eq!(supplies(&game.snapshot()), [Supply::Waiting; 3]);
    let of = game.world().consumers.values().last().unwrap();
    assert!(of.peak_mw > 11.9 && of.peak_mw < 12.5, "{}", of.peak_mw);

    let (plant, new) = (at(&game, "Port Meridian"), at(&game, "Westhaven"));
    game.apply(line(plant, new)).unwrap();
    assert_eq!(supplies(&game.snapshot())[2], Supply::Full);
    check(&game);
    // All of them, in the end, and each once.
    run_to(&mut game, 6, 10);
    let snapshot = game.snapshot();
    assert_eq!(snapshot.substations.len(), game.data().sites.len());
}

/// Where the player has built, a new consumer gets the nearest place left.
#[test]
fn a_new_consumer_keeps_its_distance_from_what_was_built() {
    for seed in 0..20 {
        let appears = |built: Option<[f64; 2]>| {
            let mut game = Game::new(building_aside(), seed);
            if let Some(at) = built {
                game.apply(Command::BuildSubstation { at }).unwrap();
            }
            run_to(&mut game, 1, 12);
            let id = at(&game, "Westhaven");
            (game.world().substations[&id].at, game)
        };
        let (place, _) = appears(None);
        let (other, game) = appears(Some(place));
        assert!(game.world().island.is_land(other));
        let moved = gridopsim_core::island::distance(place, other);
        let least = game.data().substation.min_distance_km;
        assert!((least..2.0 * least).contains(&moved), "{moved} km");
    }
}

/// The first winter is for learning: the gas lasts for everyone, even with a single circuit to each.
#[test]
fn the_first_delivery_lasts_a_year_for_everyone() {
    let mut game = Game::new(building_aside(), 1);
    let plant = at(&game, "Port Meridian");
    let mut connected = 0;
    for _ in 1..TICKS_PER_YEAR {
        let all: Vec<Id> = (game.world().consumers.values())
            .map(|c| c.substation)
            .collect();
        for &to in &all[connected..] {
            game.apply(line(plant, to)).unwrap();
        }
        connected = all.len();
        game.tick();
    }
    let snapshot = game.snapshot();
    assert_eq!(supplies(&snapshot), [Supply::Full; 4]);
    assert_eq!(snapshot.energy.not_served_mwh, 0.0);
    assert!((0.5..10.0).contains(&snapshot.gas.stock_gwh));
}

/// Both consumers on one circuit, where every day's peak brings the voltage down again.
#[test]
fn a_strain_that_comes_back_every_day_is_told_once() {
    let mut game = Game::new(only_the_first(), 1);
    let [plant, town, factory] = sites(&game);
    game.apply(line(plant, town)).unwrap();
    game.apply(line(town, factory)).unwrap();
    let warnings = |game: &Game| {
        let text = "Eastvale: voltage is low";
        game.events().filter(|e| e.text.starts_with(text)).count()
    };
    let low = game.data().physics.low_voltage_pu;
    let mut days_low = 0;
    for _ in 0..10 {
        let mut lowest = f64::MAX;
        for _ in 0..TICKS_PER_DAY {
            game.tick();
            lowest = lowest.min(game.solution().voltages[&town]);
        }
        days_low += u32::from(lowest < low);
    }
    assert_eq!(days_low, 10);
    assert_eq!(warnings(&game), 1);

    // After a change to the grid that does not help, it is told again.
    game.apply(Command::BuildSubstation { at: [0.0, 0.0] })
        .unwrap();
    (0..TICKS_PER_DAY).for_each(|_| game.tick());
    assert_eq!(warnings(&game), 2);
}

/// A town near the plant on two circuits, each of which could not carry it alone.
fn two_circuits() -> (Game, [Id; 2]) {
    let mut data = steady();
    data.sites[0].plant.as_mut().unwrap().p_max_mw = 400.0;
    let (bearing_deg, from_centre) = (data.sites[0].bearing_deg, 0.6);
    let town = &mut data.sites[1];
    (town.bearing_deg, town.from_centre) = (bearing_deg, from_centre);
    town.consumer.as_mut().unwrap().peak_mw = 160.0;
    let mut game = Game::new(data, 1);
    let [plant, town, _] = sites(&game);
    game.apply(line(plant, town)).unwrap();
    game.apply(line(plant, town)).unwrap();
    (0..8).for_each(|_| game.tick());
    let lines: Vec<Id> = game.world().lines.keys().copied().collect();
    (game, [lines[0], lines[1]])
}

#[test]
fn an_overloaded_line_slows_the_clock_and_trips_in_time() {
    let (mut game, [first, second]) = two_circuits();
    assert!(!game.incident());
    assert_eq!(game.seconds_to_tick(), 1.25);
    // After two hours at the same load, its heat is the square of that.
    let (heat, loading) = (
        game.world().lines[&second].heat,
        game.solution().lines[&second].loading,
    );
    assert!((heat - loading * loading).abs() < 0.001);

    game.apply(Command::SwitchLine {
        id: first,
        closed: false,
    })
    .unwrap();
    assert!(game.incident());
    assert_eq!(game.seconds_to_tick(), 1.0);
    let left = game.minutes_to_trip(second).unwrap();
    assert!(left > 1.0 && left < 15.0, "{left} min");
    let start = game.world().now;
    while game.incident() {
        game.tick();
        check(&game);
    }
    let took = (game.world().now - start) as f64 / 60.0;
    assert!(
        (left..left + 0.2501).contains(&took),
        "{took} of {left} min"
    );
    let of = &game.snapshot().lines[1];
    assert!(of.tripped.unwrap() > 1.0 && of.closed == [false; 2] && of.flow.is_none());
    assert_eq!(game.snapshot().lines[0].tripped, None);
    assert_eq!(supplies(&game.snapshot())[0], Supply::Dark);
    let last: Vec<&str> = game.events().map(|e| e.text.as_str()).collect();
    let last = &last[last.len() - 3..];
    assert!(last[0].contains("is overloaded, 1"), "{last:?}");
    assert!(last[1].starts_with("Port Meridian – Eastvale 2 tripped: too hot at 1"));
    assert_eq!(last[2], "Eastvale is without power");

    // Ticks are whole quarters of an hour again.
    game.tick();
    assert_eq!(game.world().now % 900, 0);
}

#[test]
fn help_in_time_keeps_a_line_in_service() {
    let (mut game, [first, second]) = two_circuits();
    let switch = |closed| Command::SwitchLine { id: first, closed };
    game.apply(switch(false)).unwrap();
    (0..8).for_each(|_| game.tick());
    let hot = game.world().lines[&second].heat;
    game.apply(switch(true)).unwrap();
    assert!(!game.incident());
    (0..8).for_each(|_| game.tick());
    assert!(game.world().lines[&second].heat < hot);
    assert_eq!(supplies(&game.snapshot())[0], Supply::Full);
}

/// Closed again at once, it is still hot, and has hardly any time.
#[test]
fn a_tripped_line_stays_hot_for_a_while() {
    let (mut game, [first, second]) = two_circuits();
    let switch = |id, closed| Command::SwitchLine { id, closed };
    game.apply(switch(first, false)).unwrap();
    while game.incident() {
        game.tick();
    }
    game.apply(switch(second, true)).unwrap();
    assert_eq!(game.world().lines[&second].tripped, None);
    assert!(game.minutes_to_trip(second).unwrap() < 0.1);
    game.tick();
    assert!(game.world().lines[&second].tripped.is_some());
    // Both together carry it.
    game.apply(switch(first, true)).unwrap();
    game.apply(switch(second, true)).unwrap();
    assert!(!game.incident());
    assert_eq!(supplies(&game.snapshot())[0], Supply::Full);
}

fn passes(game: &mut Game, days: f64) {
    let end = game.world().now + (days * 86_400.0) as u64;
    while game.world().now < end {
        game.tick();
    }
}

#[test]
fn a_line_costs_money_and_serves_when_it_is_ready() {
    let mut game = Game::new(Data::standard(), 1);
    let [plant, town, _] = sites(&game);
    let start = game.snapshot().money.so_far.balance;
    let quote = game.quote(&line(plant, town));
    let (km, cost, days) = (
        quote.length_km.unwrap(),
        quote.cost_meur.unwrap(),
        quote.days.unwrap(),
    );
    assert!((cost - (0.4 * km + 2.0)).abs() < 1e-9);
    assert!((days - (0.25 + km / 80.0)).abs() < 1e-3);
    game.apply(line(plant, town)).unwrap();
    assert!((game.snapshot().money.so_far.balance - (start - cost)).abs() < 1e-9);

    let id = game.snapshot().lines[0].id;
    let switch = Command::SwitchLine { id, closed: true };
    assert_eq!(game.apply(switch.clone()), Err(Refusal::Unfinished));
    passes(&mut game, days - 0.05);
    let snapshot = game.snapshot();
    assert_eq!(supplies(&snapshot)[0], Supply::Waiting);
    assert!(snapshot.lines[0].works.as_ref().unwrap().built > 0.9);
    passes(&mut game, 0.07);
    let snapshot = game.snapshot();
    assert_eq!(supplies(&snapshot)[0], Supply::Full);
    assert!(snapshot.lines[0].works.is_none());
    let texts: Vec<&str> = game.events().map(|e| e.text.as_str()).collect();
    assert!(texts.contains(&"Port Meridian – Eastvale is in service"));
    game.apply(switch).unwrap();
}

/// A month's income is as forecast, and is the fee for the days the two played stand for.
#[test]
fn what_is_served_earns_the_grid_fee() {
    let mut game = game();
    let [plant, town, _] = sites(&game);
    game.apply(line(plant, town)).unwrap();
    let forecast = game.snapshot().money.income_per_month;
    passes(&mut game, 2.0);
    let money = game.snapshot().money.so_far;
    // 60 MW for 365/12 days at 40 euros per MWh.
    assert!((money.earned - 60.0 * 24.0 * 365.0 / 12.0 * 40.0 / 1e6).abs() < 1e-9);
    assert!((money.earned - forecast).abs() < 1e-9);
}

#[test]
fn nothing_is_built_without_the_money() {
    let mut data = Data::standard();
    data.money.start_meur = 10.0;
    let mut game = Game::new(data, 1);
    let [plant, town, _] = sites(&game);
    assert_eq!(game.apply(line(plant, town)), Err(Refusal::NoMoney));
    assert_eq!(game.snapshot().money.so_far.balance, 10.0);
    let at = [0.0, 0.0];
    game.apply(Command::BuildSubstation { at }).unwrap();
    assert_eq!(game.snapshot().money.so_far.balance, 4.0);
}

/// Given up at once, all of the money is back. Later, that for what is not built. Once built, none.
#[test]
fn giving_up_what_is_being_built_returns_the_rest() {
    let mut game = Game::new(Data::standard(), 1);
    let [plant, town, _] = sites(&game);
    let balance = |game: &Game| game.snapshot().money.so_far.balance;
    let start = balance(&game);
    let build = |game: &mut Game| {
        game.apply(line(plant, town)).unwrap();
        (game.snapshot().lines[0].id, start - balance(game))
    };
    let (id, _) = build(&mut game);
    game.apply(Command::RemoveLine { id }).unwrap();
    assert!((balance(&game) - start).abs() < 1e-9);

    let (id, cost) = build(&mut game);
    passes(&mut game, 0.5);
    let refund = game.snapshot().lines[0].works.as_ref().unwrap().refund;
    assert!(refund > 0.3 * cost && refund < 0.7 * cost);
    game.apply(Command::RemoveLine { id }).unwrap();
    assert!((balance(&game) - (start - cost + refund)).abs() < 1e-9);
}

/// The line is as far as the substation at its end, and both are given up together.
#[test]
fn a_line_to_a_substation_waits_for_it() {
    let mut data = Data::standard();
    data.building.substation_days = 3.0;
    let mut game = Game::new(data, 1);
    let [plant, ..] = sites(&game);
    let start = game.snapshot().money.so_far.balance;
    game.apply(Command::BuildSubstation { at: [0.0, 0.0] })
        .unwrap();
    let hub = at(&game, "Ashby");
    game.apply(line(plant, hub)).unwrap();
    passes(&mut game, 2.9);
    assert!(game.snapshot().lines[0].works.is_some());
    let mut other = Game::new(game.data().clone(), 1);
    other
        .apply(Command::BuildSubstation { at: [0.0, 0.0] })
        .unwrap();
    let hub_there = at(&other, "Ashby");
    other.apply(line(plant, hub_there)).unwrap();
    other
        .apply(Command::RemoveSubstation { id: hub_there })
        .unwrap();
    assert!((other.snapshot().money.so_far.balance - start).abs() < 1e-9);
    passes(&mut game, 0.2);
    let snapshot = game.snapshot();
    assert!(snapshot.lines[0].works.is_none() && snapshot.lines[0].flow.is_some());
}

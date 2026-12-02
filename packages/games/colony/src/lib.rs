//! The dwarf colony: dwarves that grow thirsty, hungry and tired, and see
//! to the worst need past its limit by walking to water, a mushroom or a
//! free bed; otherwise they mine the nearest rock they can reach. Mined
//! rock opens the cave and now and then turns up a mushroom.
//!
//! The colony decides; the shared systems do the rest (D-70). Its two
//! systems:
//!
//! - `needs` raises each dwarf's thirst, hunger and tiredness, and lowers
//!   them while it drinks, eats or sleeps.
//! - `tasks` picks each dwarf's task and where it heads, mines rock and
//!   eats mushrooms, and keeps the colony's numbers.
//!
//! The shared `walk` moves the dwarves to where `tasks` sends them,
//! `place` draws everything and `readout` shows the numbers. Settings
//! of `tasks`: the cave's `width` and `height`; its border cannot be
//! mined.
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

/// The game's own component types, generated from `data/schemas`.
pub mod components {
    include!(concat!(env!("OUT_DIR"), "/components.rs"));
}

use antwika_abi::command_words::PluginCommand;
use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SchemaEntry, SystemEntry};
use antwika_abi::kernel::{CpuKernel, Kernel, run_kernel};
use antwika_abi::{ABI_VERSION, export_plugin};
use antwika_domain::rng::random_u32;
use antwika_domain::storage::ColumnRef;
use common_components::grid::{Grid, beside, reached};
use common_components::rules::{entity, split, value_mut};
use common_components::{Destination, Food, Number, Position, Solid, Tile, Walker, Wall};
use components::{Bed, Colony, Dwarf, Needs, Water};

/// Tasks.
const MINE: u32 = 0;
const DRINK: u32 = 1;
const EAT: u32 = 2;
const SLEEP: u32 = 3;

/// Ticks to mine a tile and to eat.
const DIG: u32 = 45;
const MEAL: u32 = 60;
/// When a need sends a dwarf off, and how fast drinking and sleep help.
const THIRSTY: u32 = 1200;
const HUNGRY: u32 = 1500;
const TIRED: u32 = 2400;
const SIP: u32 = 25;
const REST: u32 = 5;
/// One mined tile in this many turns up a mushroom.
const MUSHROOM_ODDS: u32 = 12;

/// The needs kernel.
pub struct SeeToNeeds;

impl CpuKernel for SeeToNeeds {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let tick = kernel.tick();
        let dwarves = kernel.read(0);
        let [needs] = kernel.writes() else {
            return Err(1);
        };
        for (slot, value) in needs.entries() {
            let mut need = Needs::read(value);
            let dwarf = dwarves.get(slot).map_or(Dwarf::default(), Dwarf::read);
            need.thirst = need.thirst.saturating_add(1);
            need.hunger = need
                .hunger
                .saturating_add(u32::from(tick.is_multiple_of(2)));
            need.tiredness = need.tiredness.saturating_add(1);
            match dwarf.task {
                DRINK if dwarf.working => need.thirst = need.thirst.saturating_sub(SIP),
                EAT if dwarf.working && dwarf.progress >= MEAL => need.hunger = 0,
                SLEEP if dwarf.working => need.tiredness = need.tiredness.saturating_sub(REST),
                _ => {}
            }
            need.write(value);
        }
        Ok(())
    }
}

/// The tasks kernel.
pub struct Tasks;

/// Where the entities of `slots` are, by their Tile.
fn tiles_of(slots: &[u32], tiles: ColumnRef<'_>) -> Vec<(u32, (i32, i32))> {
    slots
        .iter()
        .filter_map(|&slot| {
            let tile = Tile::read(tiles.get(slot)?);
            Some((slot, (tile.x, tile.y)))
        })
        .collect()
}

/// The task a need past its limit calls for, the worst first, if any.
fn called_for(need: &Needs, food: bool) -> Option<u32> {
    [
        (DRINK, need.thirst, THIRSTY),
        (EAT, need.hunger, HUNGRY),
        (SLEEP, need.tiredness, TIRED),
    ]
    .into_iter()
    .filter(|&(task, value, limit)| value >= limit && (task != EAT || food))
    .max_by_key(|&(_, value, limit)| value.saturating_mul(100).checked_div(limit))
    .map(|(task, ..)| task)
}

impl CpuKernel for Tasks {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let setting = |key, default| i32::try_from(kernel.setting(key, default)).unwrap_or(0);
        let (width, height) = (setting("width", 40), setting("height", 30));
        let (needs, walkers, solids, tiles) = (
            kernel.read(0),
            kernel.read(1),
            kernel.read(2),
            kernel.read(3),
        );
        let (rocks, waters, beds, foods) = (
            kernel.read(4),
            kernel.read(5),
            kernel.read(6),
            kernel.read(7),
        );
        let generations = kernel.generations();
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let mut grid = Grid::new(width, height);
        for (_, tile) in tiles_of(solids.slots, tiles) {
            grid.set_blocked(tile, true);
        }
        let mut rock = tiles_of(rocks.slots, tiles);
        let pools = tiles_of(waters.slots, tiles);
        let bed_at = tiles_of(beds.slots, tiles);
        let mut mushrooms = tiles_of(foods.slots, tiles);
        let [dwarves, destinations, colonies, numbers] = kernel.writes() else {
            return Err(1);
        };
        let Some(state) = colonies.values.get_mut(..Colony::WORDS) else {
            return Ok(());
        };
        let mut colony = Colony::read(state);
        let mut commands = Vec::new();
        // Mushrooms turned up this tick: they exist from the next.
        let mut fresh = 0u64;
        let inner = |(x, y): (i32, i32)| {
            x > 0 && y > 0 && x < width.saturating_sub(1) && y < height.saturating_sub(1)
        };
        // Where every dwarf is headed, so two do not pick the same tile.
        let mut claimed: Vec<(u32, (i32, i32))> = destinations
            .slots
            .iter()
            .zip(destinations.values.chunks(Destination::WORDS))
            .map(|(&slot, words)| (slot, Destination::read(words)))
            .filter(|(_, destination)| destination.set)
            .map(|(slot, destination)| (slot, (destination.x, destination.y)))
            .collect();
        for (slot, value) in dwarves.entries() {
            let (Some(walker), Some(target_words)) = (
                walkers.get(slot).map(Walker::read),
                value_mut(destinations, slot),
            ) else {
                continue;
            };
            let need = needs.get(slot).map_or(Needs::default(), Needs::read);
            let mut dwarf = Dwarf::read(value);
            let mut target = Destination::read(target_words);
            let here = (walker.x, walker.y);
            let stop = |dwarf: &mut Dwarf, target: &mut Destination, task: u32| {
                *dwarf = Dwarf {
                    task,
                    progress: 0,
                    working: false,
                };
                target.set = false;
            };
            // The worst need past its limit takes over from mining.
            if dwarf.task == MINE {
                called_for(&need, !mushrooms.is_empty())
                    .into_iter()
                    .for_each(|task| stop(&mut dwarf, &mut target, task));
            }
            let at = (target.x, target.y);
            let taken = |tile: (i32, i32)| {
                claimed
                    .iter()
                    .any(|&(other, claim)| other != slot && claim == tile)
            };
            // A target that went away, or none yet: the nearest free one.
            let gone = match dwarf.task {
                MINE => !rock.iter().any(|(_, tile)| *tile == at),
                EAT => !mushrooms.iter().any(|(_, tile)| *tile == at),
                _ => !target.set,
            };
            if gone {
                let free = |tiles: &[(u32, (i32, i32))], tile: (i32, i32)| {
                    tiles.iter().any(|(_, at)| *at == tile) && !taken(tile)
                };
                let found = match dwarf.task {
                    MINE => grid
                        .route(here, |stand| {
                            rock.iter().any(|(_, tile)| {
                                inner(*tile) && beside(*tile, stand) && !taken(*tile)
                            })
                        })
                        .and_then(|(_, stand)| {
                            rock.iter()
                                .map(|(_, tile)| *tile)
                                .find(|tile| inner(*tile) && beside(*tile, stand) && !taken(*tile))
                        }),
                    DRINK => pools.first().map(|(_, pool)| *pool),
                    EAT => grid
                        .route(here, |tile| free(&mushrooms, tile))
                        .map(|(_, tile)| tile),
                    _ => grid
                        .route(here, |tile| free(&bed_at, tile))
                        .map(|(_, tile)| tile),
                };
                target = found.map_or(Destination::default(), |(x, y)| Destination {
                    x,
                    y,
                    set: true,
                });
                dwarf.progress = 0;
            }
            let at = (target.x, target.y);
            dwarf.working = target.set && reached(&grid, here, at);
            if dwarf.working {
                dwarf.progress = dwarf.progress.saturating_add(1);
            }
            match dwarf.task {
                MINE if dwarf.progress >= DIG => {
                    for (mined, tile) in rock.extract_if(.., |(_, tile)| *tile == at) {
                        commands.push(PluginCommand::Despawn(entity(generations, mined)));
                        colony.mined = colony.mined.saturating_add(1);
                        if random_u32(seed, tick, mined, 0).is_multiple_of(MUSHROOM_ODDS) {
                            fresh = fresh.saturating_add(1);
                            commands.push(PluginCommand::Spawn(vec![
                                (SPAWN_FOOD, vec![]),
                                (
                                    SPAWN_TILE,
                                    Tile {
                                        x: tile.0,
                                        y: tile.1,
                                    }
                                    .to_words(),
                                ),
                                (
                                    SPAWN_POSITION,
                                    Position {
                                        x: tile.0,
                                        y: tile.1,
                                    }
                                    .to_words(),
                                ),
                            ]));
                        }
                    }
                    stop(&mut dwarf, &mut target, MINE);
                }
                DRINK if need.thirst == 0 => stop(&mut dwarf, &mut target, MINE),
                EAT if need.hunger == 0 => {
                    for (eaten, _) in mushrooms.extract_if(.., |(_, tile)| *tile == at) {
                        commands.push(PluginCommand::Despawn(entity(generations, eaten)));
                    }
                    stop(&mut dwarf, &mut target, MINE);
                }
                SLEEP if need.tiredness == 0 => stop(&mut dwarf, &mut target, MINE),
                _ => {}
            }
            claimed.retain(|(other, _)| *other != slot);
            if target.set {
                claimed.push((slot, (target.x, target.y)));
            }
            dwarf.write(value);
            target.write(target_words);
        }
        colony.write(state);
        let shown = [
            u64::from(colony.mined),
            u64::try_from(mushrooms.len())
                .unwrap_or(0)
                .saturating_add(fresh),
        ];
        for (_, value) in numbers.entries() {
            let mut number = Number::read(value);
            (number.low, number.high) = split(
                shown
                    .get(usize::try_from(number.source).unwrap_or(usize::MAX))
                    .copied()
                    .unwrap_or(0),
            );
            number.write(value);
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

/// The components `tasks` spawns mushrooms with, by their place after
/// its writes.
const SPAWN_FOOD: u32 = 4;
const SPAWN_TILE: u32 = 5;
const SPAWN_POSITION: u32 = 6;

static NEEDS_READS: [FfiStr; 1] = [FfiStr::new(Dwarf::NAME)];
static NEEDS_WRITES: [FfiStr; 1] = [FfiStr::new(Needs::NAME)];
static TASKS_READS: [FfiStr; 8] = [
    FfiStr::new(Needs::NAME),
    FfiStr::new(Walker::NAME),
    FfiStr::new(Solid::NAME),
    FfiStr::new(Tile::NAME),
    FfiStr::new(Wall::NAME),
    FfiStr::new(Water::NAME),
    FfiStr::new(Bed::NAME),
    FfiStr::new(Food::NAME),
];
static TASKS_WRITES: [FfiStr; 4] = [
    FfiStr::new(Dwarf::NAME),
    FfiStr::new(Destination::NAME),
    FfiStr::new(Colony::NAME),
    FfiStr::new(Number::NAME),
];
static TASKS_SPAWNS: [FfiStr; 3] = [
    FfiStr::new(Food::NAME),
    FfiStr::new(Tile::NAME),
    FfiStr::new(Position::NAME),
];
static SCHEMAS: [SchemaEntry; 13] = [
    Dwarf::SCHEMA,
    Needs::SCHEMA,
    Colony::SCHEMA,
    Water::SCHEMA,
    Bed::SCHEMA,
    Walker::SCHEMA,
    Destination::SCHEMA,
    Solid::SCHEMA,
    Tile::SCHEMA,
    Wall::SCHEMA,
    Food::SCHEMA,
    Number::SCHEMA,
    Position::SCHEMA,
];
static SYSTEMS: [SystemEntry; 2] = [
    SystemEntry {
        name: FfiStr::new("needs"),
        reads: FfiSlice::new(&NEEDS_READS),
        writes: FfiSlice::new(&NEEDS_WRITES),
        spawns: FfiSlice::new(&[]),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<SeeToNeeds>,
    },
    SystemEntry {
        name: FfiStr::new("tasks"),
        reads: FfiSlice::new(&TASKS_READS),
        writes: FfiSlice::new(&TASKS_WRITES),
        spawns: FfiSlice::new(&TASKS_SPAWNS),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<Tasks>,
    },
];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("game_colony"),
    version: FfiStr::new(env!("CARGO_PKG_VERSION")),
    schemas: FfiSlice::new(&SCHEMAS),
    systems: FfiSlice::new(&SYSTEMS),
});

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use antwika_host_static::load_alone;
    use antwika_ports::system::System;
    use antwika_test_kit::{column, empty, run_system};
    use std::collections::BTreeMap;
    use std::sync::Arc;

    fn system(index: usize) -> Arc<dyn System> {
        load_alone(descriptor).unwrap().systems.remove(index)
    }

    #[test]
    fn fail_without_their_written_columns_and_tasks_wait_for_a_colony() {
        for index in 0..2 {
            assert!(run_system(system(index).as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        }
        let mut writes = empty(&[
            Dwarf::WORDS,
            Destination::WORDS,
            Colony::WORDS,
            Number::WORDS,
        ]);
        let reads: Vec<_> = (0..8).map(|_| column(0, &[])).collect();
        run_system(system(1).as_ref(), &reads, &mut writes, 0, &BTreeMap::new()).unwrap();
    }

    #[test]
    fn the_worst_need_past_its_limit_calls_unless_there_is_no_food() {
        let need = |thirst, hunger, tiredness| Needs {
            thirst,
            hunger,
            tiredness,
        };
        assert_eq!(called_for(&need(0, 0, 0), true), None);
        assert_eq!(called_for(&need(THIRSTY, HUNGRY * 2, 0), true), Some(EAT));
        assert_eq!(
            called_for(&need(THIRSTY, HUNGRY * 2, 0), false),
            Some(DRINK)
        );
    }

    #[test]
    fn dwarves_without_a_walker_or_destination_are_left_alone() {
        let colony = Colony { mined: 0 }.to_words();
        let dwarf = Dwarf::default().to_words();
        let reads: Vec<_> = (0..8).map(|_| column(0, &[])).collect();
        let mut writes = [
            column(Dwarf::WORDS as u32, &[(0, &dwarf)]),
            column(Destination::WORDS as u32, &[]),
            column(Colony::WORDS as u32, &[(1, &colony)]),
            column(Number::WORDS as u32, &[]),
        ];
        run_system(system(1).as_ref(), &reads, &mut writes, 2, &BTreeMap::new()).unwrap();
        assert_eq!(writes[0].get(0).unwrap(), &dwarf[..]);
    }
}

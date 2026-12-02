//! The dwarf colony: dwarves that grow thirsty, hungry and tired, and see
//! to the worst need past its limit by walking to water, a mushroom or a
//! free bed; otherwise they mine the nearest rock they can reach. Mined
//! rock opens the cave and now and then turns up a mushroom. Dwarves walk
//! the shortest way over open ground, one tile every few ticks. Settings:
//! the cave's `width` and `height`; its border cannot be mined.
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

use antwika_abi::command_words::PluginCommand;
use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SchemaEntry, SystemEntry};
use antwika_abi::kernel::{CpuKernel, Kernel, run_kernel};
use antwika_abi::{ABI_VERSION, export_plugin};
use antwika_domain::entity::Entity;
use antwika_domain::rng::random_u32;
use arcade_components::rules::{show, value_mut};
use arcade_components::{Bed, Colony, Dwarf, Food, Position, Readout, Wall, Water};
use std::collections::VecDeque;

/// The colony kernel.
pub struct DwarfColony;

/// Tasks.
const MINE: u32 = 0;
const DRINK: u32 = 1;
const EAT: u32 = 2;
const SLEEP: u32 = 3;

/// Ticks per step, to mine a tile, and to eat.
const STEP: u32 = 4;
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

/// Write positions, in `WRITES` order.
const POSITION: u32 = 1;
const FOOD: u32 = 3;

/// The cave as a grid of tiles.
struct Cave {
    width: i32,
    height: i32,
    blocked: Vec<bool>,
}

impl Cave {
    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let inside = (0..self.width).contains(&x) && (0..self.height).contains(&y);
        inside.then(|| usize::try_from(y.saturating_mul(self.width).saturating_add(x)).unwrap_or(0))
    }

    /// The first step from `from` toward the nearest open tile `goal`
    /// accepts, and that tile; `None` when none can be reached. A dwarf
    /// already at a goal stays.
    fn route(
        &self,
        from: (i32, i32),
        goal: impl Fn(i32, i32) -> bool,
    ) -> Option<((i32, i32), (i32, i32))> {
        let start = self.index(from.0, from.1)?;
        let mut came: Vec<Option<usize>> = vec![None; self.blocked.len()];
        came[start] = Some(start);
        let mut queue = VecDeque::from([from]);
        while let Some((x, y)) = queue.pop_front() {
            if goal(x, y) {
                // Walk back to the tile after the start.
                let mut at = self.index(x, y)?;
                while let Some(previous) = came[at].filter(|&previous| previous != start) {
                    at = previous;
                }
                let width = usize::try_from(self.width).ok()?;
                let first = if (x, y) == from {
                    from
                } else {
                    (
                        i32::try_from(at.checked_rem(width)?).ok()?,
                        i32::try_from(at.checked_div(width)?).ok()?,
                    )
                };
                return Some((first, (x, y)));
            }
            for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
                let (nx, ny) = (x.saturating_add(dx), y.saturating_add(dy));
                let Some(next) = self
                    .index(nx, ny)
                    .filter(|&next| !self.blocked[next] && came[next].is_none())
                else {
                    continue;
                };
                came[next] = self.index(x, y);
                queue.push_back((nx, ny));
            }
        }
        None
    }
}

fn beside(a: (i32, i32), b: (i32, i32)) -> bool {
    a.0.abs_diff(b.0).saturating_add(a.1.abs_diff(b.1)) == 1
}

impl CpuKernel for DwarfColony {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let width = i32::try_from(kernel.setting("width", 40)).unwrap_or(40);
        let height = i32::try_from(kernel.setting("height", 30)).unwrap_or(30);
        let (water, beds) = (kernel.read(0), kernel.read(1));
        let generations = kernel.generations();
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let entity = |slot: u32| {
            Entity::new(
                slot,
                generations
                    .get(usize::try_from(slot).unwrap_or(usize::MAX))
                    .copied()
                    .unwrap_or(0),
            )
        };
        let mut commands = Vec::new();
        let [dwarves, positions, walls, food, colonies, readouts] = kernel.writes() else {
            return Err(1);
        };
        let Some(state) = colonies.values.get_mut(..Colony::WORDS) else {
            return Ok(());
        };
        let mut colony = Colony::read(state);
        let place = |slot: u32, positions: &mut antwika_abi::kernel::WriteColumn<'_>| {
            value_mut(positions, slot).map(|words| Position::read(words))
        };
        let mut cave = Cave {
            width,
            height,
            blocked: vec![false; usize::try_from(width.saturating_mul(height)).unwrap_or(0)],
        };
        // Rock in the cave: slot, tile and place in the grid.
        let mut rock: Vec<(u32, (i32, i32), usize)> = walls
            .slots
            .iter()
            .filter_map(|&slot| {
                let at = place(slot, positions)?;
                Some((slot, (at.x, at.y), cave.index(at.x, at.y)?))
            })
            .collect();
        let pools: Vec<(i32, i32)> = water
            .slots
            .iter()
            .filter_map(|&slot| place(slot, positions).map(|at| (at.x, at.y)))
            .collect();
        let bed_at: Vec<(i32, i32)> = beds
            .slots
            .iter()
            .filter_map(|&slot| place(slot, positions).map(|at| (at.x, at.y)))
            .collect();
        let mut mushrooms: Vec<(u32, (i32, i32))> = food
            .slots
            .iter()
            .filter_map(|&slot| Some((slot, place(slot, positions).map(|at| (at.x, at.y))?)))
            .collect();
        let blocked: Vec<usize> = rock
            .iter()
            .map(|(_, _, index)| *index)
            .chain(pools.iter().filter_map(|&(x, y)| cave.index(x, y)))
            .collect();
        for index in blocked {
            cave.blocked[index] = true;
        }
        // Where every dwarf is headed, so two do not pick the same tile.
        let mut claimed: Vec<(u32, (i32, i32))> = Vec::new();
        for (slot, value) in dwarves.entries() {
            let dwarf = Dwarf::read(value);
            if dwarf.target_x >= 0 {
                claimed.push((slot, (dwarf.target_x, dwarf.target_y)));
            }
        }
        for (slot, value) in dwarves.entries() {
            let Some(at) = place(slot, positions) else {
                continue;
            };
            let mut dwarf = Dwarf::read(value);
            let mut here = (at.x, at.y);
            dwarf.thirst = dwarf.thirst.saturating_add(1);
            dwarf.hunger = dwarf
                .hunger
                .saturating_add(u32::from(tick.is_multiple_of(2)));
            dwarf.tiredness = dwarf.tiredness.saturating_add(1);
            // The worst need past its limit takes over from mining.
            if dwarf.task == MINE {
                let needs = [
                    (DRINK, dwarf.thirst, THIRSTY),
                    (EAT, dwarf.hunger, HUNGRY),
                    (SLEEP, dwarf.tiredness, TIRED),
                ];
                let worst = needs
                    .iter()
                    .filter(|(_, need, limit)| need >= limit)
                    .max_by_key(|(_, need, limit)| need.saturating_mul(100).checked_div(*limit));
                if let Some(&(task, _, _)) =
                    worst.filter(|(task, ..)| *task != EAT || !mushrooms.is_empty())
                {
                    dwarf = Dwarf {
                        task,
                        target_x: -1,
                        target_y: -1,
                        progress: 0,
                        ..dwarf
                    };
                }
            }
            let target = (dwarf.target_x, dwarf.target_y);
            let taken = |tile: (i32, i32)| {
                claimed
                    .iter()
                    .any(|&(other, claim)| other != slot && claim == tile)
            };
            // A target that went away, or none yet: look for the nearest.
            let gone = match dwarf.task {
                MINE => !rock.iter().any(|(_, tile, _)| *tile == target),
                EAT => !mushrooms.iter().any(|(_, tile)| *tile == target),
                _ => dwarf.target_x < 0,
            };
            if gone {
                let inner = |(x, y): (i32, i32)| {
                    x > 0 && y > 0 && x < width.saturating_sub(1) && y < height.saturating_sub(1)
                };
                let found = match dwarf.task {
                    MINE => cave
                        .route(here, |x, y| {
                            rock.iter().any(|(_, tile, _)| {
                                inner(*tile) && beside(*tile, (x, y)) && !taken(*tile)
                            })
                        })
                        .and_then(|(_, stand)| {
                            rock.iter()
                                .map(|(_, tile, _)| *tile)
                                .find(|tile| inner(*tile) && beside(*tile, stand) && !taken(*tile))
                        }),
                    DRINK => cave
                        .route(here, |x, y| pools.iter().any(|pool| beside(*pool, (x, y))))
                        .map(|(_, stand)| stand),
                    EAT => cave
                        .route(here, |x, y| {
                            mushrooms
                                .iter()
                                .any(|(_, tile)| *tile == (x, y) && !taken(*tile))
                        })
                        .map(|(_, stand)| stand),
                    _ => cave
                        .route(here, |x, y| bed_at.contains(&(x, y)) && !taken((x, y)))
                        .map(|(_, stand)| stand),
                };
                let (target_x, target_y) = found.unwrap_or((-1, -1));
                dwarf = Dwarf {
                    target_x,
                    target_y,
                    progress: 0,
                    ..dwarf
                };
            }
            let target = (dwarf.target_x, dwarf.target_y);
            let arrived = match dwarf.task {
                MINE => beside(target, here),
                _ => target == here,
            } && dwarf.target_x >= 0;
            if !arrived {
                // Walk, a step every few ticks, the shortest way.
                dwarf.wait = dwarf.wait.saturating_sub(1);
                let goal = |x: i32, y: i32| {
                    if dwarf.task == MINE {
                        beside(target, (x, y))
                    } else {
                        (x, y) == target
                    }
                };
                if dwarf.wait == 0 && dwarf.target_x >= 0 {
                    dwarf.wait = STEP;
                    // The cave only opens up, so a target found stays in reach.
                    here = cave.route(here, goal).map_or(here, |(step, _)| step);
                }
            } else {
                dwarf.progress = dwarf.progress.saturating_add(1);
                match dwarf.task {
                    MINE if dwarf.progress >= DIG => {
                        for (wall, tile, index) in
                            rock.extract_if(.., |(_, tile, _)| *tile == target)
                        {
                            commands.push(PluginCommand::Despawn(entity(wall)));
                            cave.blocked[index] = false;
                            colony.mined = colony.mined.saturating_add(1);
                            if random_u32(seed, tick, wall, 0).is_multiple_of(MUSHROOM_ODDS) {
                                let mut words = [0; Position::WORDS];
                                Position {
                                    x: tile.0,
                                    y: tile.1,
                                }
                                .write(&mut words);
                                commands.push(PluginCommand::Spawn(vec![
                                    (FOOD, vec![]),
                                    (POSITION, words.to_vec()),
                                ]));
                            }
                        }
                        (dwarf.target_x, dwarf.target_y, dwarf.progress) = (-1, -1, 0);
                    }
                    DRINK => {
                        dwarf.thirst = dwarf.thirst.saturating_sub(SIP);
                        if dwarf.thirst == 0 {
                            dwarf = Dwarf {
                                task: MINE,
                                target_x: -1,
                                target_y: -1,
                                progress: 0,
                                ..dwarf
                            };
                        }
                    }
                    EAT if dwarf.progress >= MEAL => {
                        for (eaten, _) in mushrooms.extract_if(.., |(_, tile)| *tile == target) {
                            commands.push(PluginCommand::Despawn(entity(eaten)));
                        }
                        dwarf = Dwarf {
                            task: MINE,
                            target_x: -1,
                            target_y: -1,
                            progress: 0,
                            hunger: 0,
                            ..dwarf
                        };
                    }
                    SLEEP => {
                        dwarf.tiredness = dwarf.tiredness.saturating_sub(REST);
                        if dwarf.tiredness == 0 {
                            dwarf = Dwarf {
                                task: MINE,
                                target_x: -1,
                                target_y: -1,
                                progress: 0,
                                ..dwarf
                            };
                        }
                    }
                    _ => {}
                }
            }
            claimed.retain(|(other, _)| *other != slot);
            if dwarf.target_x >= 0 {
                claimed.push((slot, (dwarf.target_x, dwarf.target_y)));
            }
            dwarf.write(value);
            // Found above, so always there.
            value_mut(positions, slot).into_iter().for_each(|words| {
                Position {
                    x: here.0,
                    y: here.1,
                }
                .write(words)
            });
        }
        colony.write(state);
        let shown = [
            u64::from(colony.mined),
            u64::try_from(mushrooms.len()).unwrap_or(0),
        ];
        show(
            readouts,
            |slot| place(slot, positions).map(|at| at.x),
            |source| {
                shown
                    .get(usize::try_from(source).unwrap_or(usize::MAX))
                    .copied()
                    .unwrap_or(0)
            },
        );
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

static READS: [FfiStr; 2] = [FfiStr::new(Water::NAME), FfiStr::new(Bed::NAME)];
static WRITES: [FfiStr; 6] = [
    FfiStr::new(Dwarf::NAME),
    FfiStr::new(Position::NAME),
    FfiStr::new(Wall::NAME),
    FfiStr::new(Food::NAME),
    FfiStr::new(Colony::NAME),
    FfiStr::new(Readout::NAME),
];
static SCHEMAS: [SchemaEntry; 8] = [
    Water::SCHEMA,
    Bed::SCHEMA,
    Dwarf::SCHEMA,
    Position::SCHEMA,
    Wall::SCHEMA,
    Food::SCHEMA,
    Colony::SCHEMA,
    Readout::SCHEMA,
];
static SYSTEMS: [SystemEntry; 1] = [SystemEntry {
    name: FfiStr::new("colony"),
    reads: FfiSlice::new(&READS),
    writes: FfiSlice::new(&WRITES),
    wgsl: FfiStr::EMPTY,
    cpu: run_kernel::<DwarfColony>,
}];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("arcade_colony"),
    version: FfiStr::new(env!("CARGO_PKG_VERSION")),
    schemas: FfiSlice::new(&SCHEMAS),
    systems: FfiSlice::new(&SYSTEMS),
});

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use antwika_abi::host::load_descriptor;
    use antwika_domain::schema::SchemaHash;
    use antwika_ports::system::System;
    use antwika_test_kit::{column, run_system};
    use std::collections::BTreeMap;
    use std::sync::Arc;

    fn system() -> Arc<dyn System> {
        let schemas: BTreeMap<String, SchemaHash> = SCHEMAS
            .iter()
            // SAFETY: static strings.
            .map(|entry| {
                (
                    unsafe { entry.component.as_str() }.unwrap().to_string(),
                    SchemaHash(entry.hash),
                )
            })
            .collect();
        // SAFETY: the descriptor is static.
        let plugin = unsafe { load_descriptor(descriptor(), &schemas, None) }.unwrap();
        Arc::clone(&plugin.systems[0])
    }

    fn columns(
        colony: &[(u32, &[u32])],
        dwarves: &[(u32, &[u32])],
        positions: &[(u32, &[u32])],
    ) -> [antwika_domain::storage::SparseSet; 6] {
        [
            column(Dwarf::WORDS as u32, dwarves),
            column(Position::WORDS as u32, positions),
            column(0, &[]),
            column(0, &[]),
            column(Colony::WORDS as u32, colony),
            column(Readout::WORDS as u32, &[]),
        ]
    }

    #[test]
    fn fails_without_its_written_columns() {
        assert!(
            run_system(
                system().as_ref(),
                &[column(0, &[]), column(0, &[])],
                &mut [],
                0,
                &BTreeMap::new()
            )
            .is_err()
        );
    }

    #[test]
    fn waits_without_a_colony() {
        let mut writes = columns(&[], &[], &[]);
        assert!(
            run_system(
                system().as_ref(),
                &[column(0, &[]), column(0, &[])],
                &mut writes,
                0,
                &BTreeMap::new()
            )
            .is_ok()
        );
    }

    #[test]
    fn idles_with_nothing_to_mine_and_skips_dwarves_nowhere() {
        // Dwarf 0 stands in a 3 by 3 cave with no rock; dwarf 1 has no place.
        let dwarf = [
            0,
            (-1i32).cast_unsigned(),
            (-1i32).cast_unsigned(),
            0,
            0,
            0,
            0,
            0,
        ];
        let mut writes = columns(&[(2, &[0])], &[(0, &dwarf), (1, &dwarf)], &[(0, &[1, 1])]);
        let config = BTreeMap::from([("width".to_string(), 3), ("height".to_string(), 3)]);
        run_system(
            system().as_ref(),
            &[column(0, &[]), column(0, &[])],
            &mut writes,
            3,
            &config,
        )
        .unwrap();
        assert_eq!(
            writes[0].get(0).unwrap()[1],
            (-1i32).cast_unsigned(),
            "no target"
        );
        assert_eq!(writes[1].get(0), Some(&[1, 1][..]));
        assert_eq!(writes[0].get(1).unwrap()[5], 0, "left as it was");
    }
}

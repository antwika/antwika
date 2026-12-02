//! Charting the ground for walkers going far (D-85).
//!
//! Each chunk's gates and hops are kept as Hop entities, with a Charted
//! one saying from what ground they were worked out. A chunk is charted
//! again only when that ground changes: the chunk itself, the four beside
//! it on its level, whose edges its gates face, and the chunks above and
//! below, whose stairs come down or go up into it. A world with no chunks
//! has no chart, and its walkers search the whole of it.

use antwika_abi::command_words::PluginCommand;
use antwika_abi::kernel::{CpuKernel, Kernel};
use common_components::nav::{gates, hops};
use common_components::rules::entity;
use common_components::terrain::{Spot, Terrain, chunk_of};
use common_components::{Charted, Hop};
use std::collections::BTreeMap;

/// Adds words to an FNV-1a sum.
fn sum(mut stamp: u32, words: impl IntoIterator<Item = u32>) -> u32 {
    for word in words {
        for byte in word.to_le_bytes() {
            stamp = (stamp ^ u32::from(byte)).wrapping_mul(0x0100_0193);
        }
    }
    stamp
}

/// The stamp of the ground a chunk's chart is worked out from.
fn stamp(terrain: &Terrain, (cx, cy, z): Spot) -> u32 {
    let near = [
        (cx, cy, z),
        (cx, cy.saturating_sub(1), z),
        (cx.saturating_add(1), cy, z),
        (cx, cy.saturating_add(1), z),
        (cx.saturating_sub(1), cy, z),
        (cx, cy, z.saturating_sub(1)),
        (cx, cy, z.saturating_add(1)),
    ];
    near.into_iter().fold(0x811c_9dc5, |stamp, chunk| {
        let things = terrain.things_in(chunk);
        let stamp = sum(stamp, [terrain.version(chunk).unwrap_or(u32::MAX)]);
        sum(
            stamp,
            things
                .into_iter()
                .flat_map(|(x, y, z)| [x, y, z].map(i32::cast_unsigned)),
        )
    })
}

/// The chart kernel. Settings: `budget`, how many chunks it may chart in
/// a tick, so that a vast new world is charted over many.
pub struct Chart;

impl CpuKernel for Chart {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let budget = usize::try_from(kernel.setting("budget", 64)).unwrap_or(0);
        let generations = kernel.generations();
        let stairs = kernel.read(4);
        let terrain = Terrain::new(
            kernel.read(0),
            kernel.read(1).slots,
            kernel.read(2),
            kernel.read(3),
            stairs.slots,
            (0, 0),
        );
        let [hop_column, charted_column] = kernel.writes() else {
            return Err(1);
        };
        // The hops each chunk has now.
        let mut held: BTreeMap<Spot, Vec<u32>> = BTreeMap::new();
        for (slot, words) in hop_column.entries() {
            let hop = Hop::read(words);
            held.entry(chunk_of((hop.x, hop.y, hop.z)))
                .or_default()
                .push(slot);
        }
        let mut commands = Vec::new();
        let mut charted: BTreeMap<Spot, u32> = BTreeMap::new();
        let mut left = budget;
        for (slot, words) in charted_column.entries() {
            let mut chart = Charted::read(words);
            let chunk = (chart.cx, chart.cy, chart.z);
            charted.insert(chunk, slot);
            if terrain.version(chunk).is_none() {
                // Its ground is gone, and with it its chart.
                commands.push(PluginCommand::Despawn(entity(generations, slot)));
                continue;
            }
            let now = stamp(&terrain, chunk);
            if now != chart.stamp && left > 0 {
                left = left.saturating_sub(1);
                chart.stamp = now;
                chart.write(words);
                commands.extend(chart_of(&terrain, chunk, held.get(&chunk), generations));
            }
        }
        for chunk in terrain.chunks() {
            if left == 0 || charted.contains_key(&chunk) {
                continue;
            }
            left = left.saturating_sub(1);
            let (cx, cy, z) = chunk;
            let chart = Charted {
                cx,
                cy,
                z,
                stamp: stamp(&terrain, chunk),
            };
            commands.push(PluginCommand::Spawn(vec![(1, chart.to_words())]));
            commands.extend(chart_of(&terrain, chunk, held.get(&chunk), generations));
        }
        // Hops of chunks that are gone.
        for (chunk, slots) in &held {
            if terrain.version(*chunk).is_none() {
                commands.extend(
                    slots
                        .iter()
                        .map(|&slot| PluginCommand::Despawn(entity(generations, slot))),
                );
            }
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

/// What charting a chunk again takes: its old hops gone and its new ones
/// made.
fn chart_of(
    terrain: &Terrain,
    chunk: Spot,
    old: Option<&Vec<u32>>,
    generations: &[u32],
) -> Vec<PluginCommand> {
    let gates = gates(terrain, chunk);
    old.into_iter()
        .flatten()
        .map(|&slot| PluginCommand::Despawn(entity(generations, slot)))
        .chain(
            hops(terrain, chunk, &gates)
                .into_iter()
                .map(|((x, y, z), (tx, ty, tz), cost)| {
                    let hop = Hop {
                        x,
                        y,
                        z,
                        tx,
                        ty,
                        tz,
                        cost,
                    };
                    PluginCommand::Spawn(vec![(0, hop.to_words())])
                }),
        )
        .collect()
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use crate::testing::system;
    use antwika_domain::command::Command;
    use antwika_test_kit::{column, run_system};
    use common_components::{Chunk, Size, Solid, Tile};

    fn chunk(cx: i32, version: u32, rows: [u32; 16]) -> Vec<u32> {
        let mut words = Chunk {
            cx,
            version,
            ..Chunk::default()
        }
        .to_words();
        words[4..20].copy_from_slice(&rows);
        words
    }

    /// Two chunks side by side, open but for their top and bottom rows.
    fn reads(version: u32) -> Vec<antwika_domain::storage::SparseSet> {
        let mut rows = [0; 16];
        rows[0] = 0xffff;
        rows[15] = 0xffff;
        vec![
            column(
                Chunk::WORDS as u32,
                &[(0, &chunk(0, 0, rows)), (1, &chunk(1, version, rows))],
            ),
            column(Solid::WORDS as u32, &[(50, &[])]),
            column(Tile::WORDS as u32, &[(50, &Tile::at(4, 4).to_words())]),
            column(Size::WORDS as u32, &[]),
            column(0, &[]),
        ]
    }

    fn spawned(commands: &[Command], component: u32) -> Vec<Vec<u32>> {
        commands
            .iter()
            .filter_map(|command| match command {
                Command::Spawn(parts) if parts[0].0 == component => Some(parts[0].1.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn charts_new_chunks_within_budget_and_again_only_when_ground_changes() {
        let system = system("chart");
        assert!(run_system(system.as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        let mut writes = vec![
            column(Hop::WORDS as u32, &[]),
            column(Charted::WORDS as u32, &[]),
        ];
        let one = BTreeMap::from([("budget".to_string(), 1)]);
        let commands = run_system(system.as_ref(), &reads(0), &mut writes, 9, &one).unwrap();
        let charts = spawned(&commands, 1);
        assert_eq!(charts.len(), 1, "one chunk a tick");
        let hops: Vec<Hop> = spawned(&commands, 0).iter().map(|w| Hop::read(w)).collect();
        // The gate in the middle of the shared edge hops across.
        assert!(
            hops.iter()
                .any(|hop| (hop.x, hop.tx, hop.cost) == (15, 16, 10)),
            "{hops:?}"
        );
        // Charted already, with its hops: nothing to do until the
        // neighbour changes.
        let hop_words: Vec<(u32, Vec<u32>)> = spawned(&commands, 0)
            .into_iter()
            .enumerate()
            .map(|(i, words)| (10 + i as u32, words))
            .collect();
        let hop_column = |hops: &[(u32, Vec<u32>)]| {
            let entries: Vec<(u32, &[u32])> = hops
                .iter()
                .map(|(slot, words)| (*slot, words.as_slice()))
                .collect();
            column(Hop::WORDS as u32, &entries)
        };
        let both = BTreeMap::from([("budget".to_string(), 2)]);
        let mut writes = vec![
            hop_column(&hop_words),
            column(Charted::WORDS as u32, &[(5, &charts[0])]),
        ];
        let commands = run_system(system.as_ref(), &reads(0), &mut writes, 40, &both).unwrap();
        assert_eq!(spawned(&commands, 1).len(), 1, "only the other chunk");
        assert!(!commands.iter().any(|c| matches!(c, Command::Despawn(_))));
        // The neighbour's ground changed: charted again, old hops gone.
        let commands = run_system(system.as_ref(), &reads(1), &mut writes, 40, &both).unwrap();
        let gone = commands
            .iter()
            .filter(|c| matches!(c, Command::Despawn(_)))
            .count();
        assert_eq!(gone, hop_words.len());
        assert_ne!(
            Charted::read(writes[1].get(5).unwrap()).stamp,
            Charted::read(&charts[0]).stamp
        );
        // A chunk whose ground is gone loses its chart and hops.
        let mut writes = vec![
            hop_column(&hop_words),
            column(
                Charted::WORDS as u32,
                &[(
                    5,
                    &Charted {
                        cx: 7,
                        ..Charted::read(&charts[0])
                    }
                    .to_words(),
                )],
            ),
        ];
        let moved: Vec<(u32, Vec<u32>)> = hop_words
            .iter()
            .map(|(slot, words)| {
                (
                    *slot,
                    Hop {
                        x: 7 * 16,
                        ..Hop::read(words)
                    }
                    .to_words(),
                )
            })
            .collect();
        writes[0] = hop_column(&moved);
        let commands = run_system(
            system.as_ref(),
            &reads(0),
            &mut writes,
            40,
            &BTreeMap::new(),
        )
        .unwrap();
        let gone = commands
            .iter()
            .filter(|c| matches!(c, Command::Despawn(_)))
            .count();
        assert_eq!(gone, 1 + moved.len());
    }
}

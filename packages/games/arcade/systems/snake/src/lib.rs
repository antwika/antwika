//! The snake system: every `period` ticks the snake moves one tile in the
//! direction of the arrow held (never straight back), leaving a body
//! segment behind and dropping its oldest ones to keep its length. Food
//! makes it a tile longer and moves to a random free tile; a wall or its
//! own body starts it over. Settings: the field's `width` and `height`,
//! and the `period`.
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
use arcade_components::rules::{held, is_held, value_mut};
use arcade_components::{Food, Held, Position, Segment, SnakeHead};
use std::collections::BTreeSet;

/// The snake kernel.
pub struct Snake;

/// Directions by input bit: left, right, up, down.
const STEPS: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
const START_LENGTH: u32 = 3;

fn setting(kernel: &Kernel<'_>, key: &str, default: i32) -> i32 {
    i32::try_from(kernel.setting(key, i64::from(default))).unwrap_or(default)
}

impl CpuKernel for Snake {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let (width, height) = (setting(kernel, "width", 40), setting(kernel, "height", 30));
        let period = u64::try_from(setting(kernel, "period", 6))
            .unwrap_or(1)
            .max(1);
        if !kernel.tick().is_multiple_of(period) {
            return Ok(());
        }
        let (keys, food) = (held(kernel.read(0)), kernel.read(1));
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
        {
            let [heads, positions, segments] = kernel.writes() else {
                return Err(1);
            };
            // The body, oldest first.
            let mut body: Vec<(u32, u32, Position)> = Vec::new();
            let orders: Vec<(u32, u32)> = segments
                .slots
                .iter()
                .zip(segments.values.chunks(Segment::WORDS))
                .map(|(&slot, words)| (slot, Segment::read(words).order))
                .collect();
            for (slot, order) in orders {
                let Some(value) = value_mut(positions, slot) else {
                    continue;
                };
                body.push((order, slot, Position::read(value)));
            }
            body.sort_unstable_by_key(|segment| segment.0);
            for (slot, value) in heads.entries() {
                let mut head = SnakeHead::read(value);
                let Some(position) = value_mut(positions, slot) else {
                    continue;
                };
                let mut at = Position::read(position);
                let turn = (0..4u32)
                    .find(|&bit| is_held(keys, bit))
                    .filter(|&bit| bit ^ 1 != head.dir || head.length <= 1);
                head.dir = turn.unwrap_or(head.dir).min(3);
                let (dx, dy) = STEPS[usize::try_from(head.dir).unwrap_or(0)];
                let next = Position {
                    x: at.x.saturating_add(dx),
                    y: at.y.saturating_add(dy),
                };
                let wall = next.x < 1
                    || next.y < 1
                    || next.x >= width.saturating_sub(1)
                    || next.y >= height.saturating_sub(1);
                if wall || body.iter().any(|(_, _, part)| *part == next) {
                    commands.extend(
                        body.iter()
                            .map(|(_, part, _)| PluginCommand::Despawn(entity(*part))),
                    );
                    head = SnakeHead {
                        dir: 1,
                        length: START_LENGTH,
                        steps: 0,
                    };
                    at = Position {
                        x: width / 2,
                        y: height / 2,
                    };
                } else {
                    let mut segment = [0; Segment::WORDS];
                    Segment { order: head.steps }.write(&mut segment);
                    let mut behind = [0; Position::WORDS];
                    at.write(&mut behind);
                    commands.push(PluginCommand::Spawn(vec![
                        (1, behind.to_vec()),
                        (2, segment.to_vec()),
                    ]));
                    head.steps = head.steps.saturating_add(1);
                    let left = at;
                    at = next;
                    for (food_slot, _) in food.slots.iter().zip(0..) {
                        let Some(place) = value_mut(positions, *food_slot) else {
                            continue;
                        };
                        if Position::read(place) != at {
                            continue;
                        }
                        head.length = head.length.saturating_add(1);
                        let taken: BTreeSet<(i32, i32)> = body
                            .iter()
                            .map(|(_, _, p)| (p.x, p.y))
                            .chain([(at.x, at.y), (left.x, left.y)])
                            .collect();
                        if let Some(free) = free_tile(&taken, (width, height), |attempt| {
                            random_u32(seed, tick, *food_slot, attempt)
                        }) {
                            free.write(place);
                        }
                    }
                    // Keep `length` tiles: the head and `length - 1` segments.
                    let keep = usize::try_from(head.length.saturating_sub(1)).unwrap_or(0);
                    let surplus = body.len().saturating_add(1).saturating_sub(keep);
                    commands.extend(
                        body.iter()
                            .take(surplus)
                            .map(|(_, part, _)| PluginCommand::Despawn(entity(*part))),
                    );
                }
                head.write(value);
                // Found above, so always there.
                value_mut(positions, slot)
                    .into_iter()
                    .for_each(|position| at.write(position));
            }
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

/// A random free tile inside the walls, trying a few times.
fn free_tile(
    taken: &BTreeSet<(i32, i32)>,
    (width, height): (i32, i32),
    random: impl Fn(u32) -> u32,
) -> Option<Position> {
    let inner = |value: u32, size: i32| {
        let span = u32::try_from(size.saturating_sub(2)).unwrap_or(1).max(1);
        i32::try_from(value.checked_rem(span).unwrap_or(0))
            .unwrap_or(0)
            .saturating_add(1)
    };
    (0..32)
        .map(|attempt| Position {
            x: inner(random(attempt), width),
            y: inner(random(attempt) >> 16, height),
        })
        .find(|at| !taken.contains(&(at.x, at.y)))
}

static READS: [FfiStr; 2] = [FfiStr::new(Held::NAME), FfiStr::new(Food::NAME)];
static WRITES: [FfiStr; 3] = [
    FfiStr::new(SnakeHead::NAME),
    FfiStr::new(Position::NAME),
    FfiStr::new(Segment::NAME),
];
static SCHEMAS: [SchemaEntry; 5] = [
    Held::SCHEMA,
    Food::SCHEMA,
    SnakeHead::SCHEMA,
    Position::SCHEMA,
    Segment::SCHEMA,
];
static SYSTEMS: [SystemEntry; 1] = [SystemEntry {
    name: FfiStr::new("snake"),
    reads: FfiSlice::new(&READS),
    writes: FfiSlice::new(&WRITES),
    wgsl: FfiStr::EMPTY,
    cpu: run_kernel::<Snake>,
}];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("arcade_snake"),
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

    /// A component's words.
    fn words(len: usize, write: impl FnOnce(&mut [u32])) -> Vec<u32> {
        let mut words = vec![0; len];
        write(&mut words);
        words
    }

    #[test]
    fn fails_without_its_written_columns() {
        assert!(run_system(system().as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
    }

    #[test]
    fn skips_parts_without_positions_and_food_with_nowhere_to_go() {
        let head = words(SnakeHead::WORDS, |w| {
            SnakeHead {
                dir: 1,
                length: 3,
                steps: 0,
            }
            .write(w)
        });
        let segment = words(Segment::WORDS, |w| Segment { order: 0 }.write(w));
        // A 5 by 3 field has three free tiles; the snake at 0 fills them
        // as it eats the food at 2. Head 1, segment 3 and food 4 have no
        // position.
        let reads = [column(1, &[]), column(0, &[(2, &[]), (4, &[])])];
        let mut writes = [
            column(SnakeHead::WORDS as u32, &[(0, &head[..]), (1, &head[..])]),
            column(
                Position::WORDS as u32,
                &[(0, &[2, 1]), (2, &[3, 1]), (5, &[1, 1])],
            ),
            column(
                Segment::WORDS as u32,
                &[(3, &segment[..]), (5, &segment[..])],
            ),
        ];
        let config = BTreeMap::from([("width".to_string(), 5), ("height".to_string(), 3)]);
        run_system(system().as_ref(), &reads, &mut writes, 6, &config).unwrap();
        assert_eq!(writes[0].get(0).unwrap()[1], 4, "ate");
        assert_eq!(writes[1].get(2).unwrap(), &[3, 1], "the food stays");
    }
}

//! The breakout system: the paddle moves while its keys are held, the
//! ball bounces off walls, the paddle and bricks, a brick it hits breaks,
//! a fresh wall of bricks comes when the last one breaks, and a ball lost
//! past the paddle is served again from it. Settings: the field's `width`
//! and `height`, and the wall's `columns`, `rows`, `left`, `top`, `step`
//! and `brick_width`.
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
use antwika_domain::entity::Entity;
use antwika_domain::fixed_point::Fx;
use antwika_domain::rng::random_u32;
use common_components::rules::{fx, held, move_paddle, reflect, value_mut};
use common_components::{Ball, Held, Paddle, Position};
use components::Brick;

/// The breakout kernel.
pub struct Breakout;

/// Half a tile a tick: the ball's speed up the screen.
const SPEED: Fx = Fx::from_bits(1 << 15);

fn setting(kernel: &Kernel<'_>, key: &str, default: i32) -> i32 {
    i32::try_from(kernel.setting(key, i64::from(default))).unwrap_or(default)
}

impl CpuKernel for Breakout {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let (width, height) = (setting(kernel, "width", 48), setting(kernel, "height", 36));
        let layout = [
            setting(kernel, "columns", 11),
            setting(kernel, "rows", 6),
            setting(kernel, "left", 2),
            setting(kernel, "top", 3),
            setting(kernel, "step", 4),
            setting(kernel, "brick_width", 3),
        ];
        let (keys, paddles) = (held(kernel.read(0)), kernel.read(1));
        let generations = kernel.generations();
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let mut commands = Vec::new();
        {
            let [balls, positions, bricks] = kernel.writes() else {
                return Err(1);
            };
            let mut bat = None;
            for (&slot, words) in paddles
                .slots
                .iter()
                .zip(paddles.values.chunks(Paddle::WORDS.max(1)))
            {
                let paddle = Paddle::read(words);
                let Some(value) = value_mut(positions, slot) else {
                    continue;
                };
                let mut at = Position::read(value);
                move_paddle(&paddle, &mut at, keys, tick);
                at.write(value);
                bat = Some((at, i32::try_from(paddle.length).unwrap_or(1)));
            }
            let mut wall: Vec<(u32, Position, i32)> = Vec::new();
            let widths: Vec<(u32, u32)> = bricks
                .slots
                .iter()
                .zip(bricks.values.chunks(Brick::WORDS))
                .map(|(&slot, words)| (slot, Brick::read(words).width))
                .collect();
            for (slot, width) in widths {
                let Some(value) = value_mut(positions, slot) else {
                    continue;
                };
                wall.push((
                    slot,
                    Position::read(value),
                    i32::try_from(width).unwrap_or(1),
                ));
            }
            let mut broken = 0u32;
            for (slot, value) in balls.entries() {
                let mut ball = Ball::read(value);
                ball.x = ball.x.saturating_add(ball.vx);
                ball.y = ball.y.saturating_add(ball.vy);
                bounce_walls(&mut ball, width);
                let (column, row) = (ball.x.floor(), ball.y.floor());
                if let Some((at, length)) = &bat
                    && ball.vy > Fx::ZERO
                    && row == at.y
                    && column >= at.x
                    && column < at.x.saturating_add(*length)
                {
                    ball.vy = ball.vy.saturating_neg();
                    ball.y = fx(at.y.saturating_sub(1));
                    let offset = column
                        .saturating_sub(at.x)
                        .saturating_mul(2)
                        .saturating_sub(length.saturating_sub(1));
                    ball.vx = Fx::from_bits(offset.saturating_mul(1 << 13))
                        .clamp(SPEED.saturating_neg(), SPEED);
                }
                let hit = wall.iter().position(|(_, brick, width)| {
                    row == brick.y && column >= brick.x && column < brick.x.saturating_add(*width)
                });
                if let Some(hit) = hit {
                    let (brick, _, _) = wall.remove(hit);
                    let generation = generations
                        .get(usize::try_from(brick).unwrap_or(usize::MAX))
                        .copied()
                        .unwrap_or(0);
                    commands.push(PluginCommand::Despawn(Entity::new(brick, generation)));
                    ball.vy = ball.vy.saturating_neg();
                    broken = broken.saturating_add(1);
                }
                if row >= height {
                    serve(&mut ball, bat.as_ref(), random_u32(seed, tick, slot, 0));
                }
                ball.write(value);
                if let Some(value) = value_mut(positions, slot) {
                    Position {
                        x: ball.x.floor(),
                        y: ball.y.floor(),
                    }
                    .write(value);
                }
            }
            if broken > 0 && wall.is_empty() {
                commands.extend(new_wall(layout));
            }
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

fn bounce_walls(ball: &mut Ball, width: i32) {
    reflect(
        &mut ball.x,
        &mut ball.vx,
        fx(1),
        fx(width.saturating_sub(1)),
    );
    // No bottom: a ball below the paddle is lost.
    reflect(&mut ball.y, &mut ball.vy, fx(1), Fx::MAX);
}

/// Puts the ball just above the paddle, moving up at a random slant.
fn serve(ball: &mut Ball, bat: Option<&(Position, i32)>, random: u32) {
    let (at, length) = bat.map_or((Position { x: 1, y: 2 }, 1), |(at, length)| (*at, *length));
    ball.x = fx(at.x.saturating_add(length / 2));
    ball.y = fx(at.y.saturating_sub(1));
    ball.vy = SPEED.saturating_neg();
    let slant = Fx::from_bits(
        i32::try_from(random % (1 << 14))
            .unwrap_or(0)
            .saturating_add(1 << 12),
    );
    ball.vx = if random & (1 << 20) == 0 {
        slant
    } else {
        slant.saturating_neg()
    };
}

/// Spawns a wall of bricks: `columns` by `rows` from `left`, `top`, a
/// brick every `step` tiles, each `brick_width` wide.
fn new_wall([columns, rows, left, top, step, brick_width]: [i32; 6]) -> Vec<PluginCommand> {
    let mut commands = Vec::new();
    for row in 0..rows {
        for column in 0..columns {
            let at = Position {
                x: left.saturating_add(column.saturating_mul(step)),
                y: top.saturating_add(row),
            };
            let brick = Brick {
                width: u32::try_from(brick_width).unwrap_or(1),
            };
            commands.push(PluginCommand::Spawn(vec![
                (1, at.to_words()),
                (2, brick.to_words()),
            ]));
        }
    }
    commands
}

static READS: [FfiStr; 2] = [FfiStr::new(Held::NAME), FfiStr::new(Paddle::NAME)];
static WRITES: [FfiStr; 3] = [
    FfiStr::new(Ball::NAME),
    FfiStr::new(Position::NAME),
    FfiStr::new(Brick::NAME),
];
static SCHEMAS: [SchemaEntry; 5] = [
    Held::SCHEMA,
    Paddle::SCHEMA,
    Ball::SCHEMA,
    Position::SCHEMA,
    Brick::SCHEMA,
];
static SYSTEMS: [SystemEntry; 1] = [SystemEntry {
    name: FfiStr::new("breakout"),
    reads: FfiSlice::new(&READS),
    writes: FfiSlice::new(&WRITES),
    spawns: FfiSlice::new(&[]),
    wgsl: FfiStr::EMPTY,
    cpu: run_kernel::<Breakout>,
}];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("game_breakout"),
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
    use antwika_test_kit::{column, run_system};
    use std::collections::BTreeMap;
    use std::sync::Arc;

    fn system() -> Arc<dyn System> {
        load_alone(descriptor).unwrap().systems.remove(0)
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
    fn plays_on_without_positions() {
        let q = |n: i32| Fx::from_bits(n * (1 << 14));
        let paddle = words(Paddle::WORDS, |w| {
            Paddle {
                axis: 1,
                length: 7,
                minus: 0,
                plus: 1,
                min: 1,
                max: 40,
            }
            .write(w)
        });
        let brick = words(Brick::WORDS, |w| Brick { width: 3 }.write(w));
        // Slot 1 hits the left wall, slot 2 the top; the paddle at 0 and
        // the brick at 3 have no position.
        let reads = [
            column(1, &[]),
            column(Paddle::WORDS as u32, &[(0, &paddle[..])]),
        ];
        let left = words(Ball::WORDS, |w| {
            Ball {
                x: q(5),
                y: q(80),
                vx: q(-2),
                vy: q(-2),
            }
            .write(w)
        });
        let top = words(Ball::WORDS, |w| {
            Ball {
                x: q(80),
                y: q(5),
                vx: q(1),
                vy: q(-2),
            }
            .write(w)
        });
        let mut writes = [
            column(Ball::WORDS as u32, &[(1, &left[..]), (2, &top[..])]),
            column(Position::WORDS as u32, &[(1, &[0, 0])]),
            column(Brick::WORDS as u32, &[(3, &brick[..])]),
        ];
        let commands =
            run_system(system().as_ref(), &reads, &mut writes, 4, &BTreeMap::new()).unwrap();
        assert!(commands.is_empty());
        assert!(
            writes[0].get(1).unwrap()[2].cast_signed() > 0,
            "bounced off the left wall"
        );
        assert!(
            writes[0].get(2).unwrap()[3].cast_signed() > 0,
            "bounced off the top"
        );
    }
}

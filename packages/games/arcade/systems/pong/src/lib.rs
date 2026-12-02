//! The pong system: paddles move while their keys are held, the ball
//! bounces off the walls and the paddles, and a ball past a paddle scores
//! for the other side, marks the point and serves again. Settings: the
//! field's `width` and `height`.
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

use antwika_abi::command_words::PluginCommand;
use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SchemaEntry, SystemEntry};
use antwika_abi::kernel::{CpuKernel, Kernel, run_kernel};
use antwika_abi::{ABI_VERSION, export_plugin};
use antwika_domain::fixed_point::Fx;
use antwika_domain::rng::random_u32;
use arcade_components::rules::{fx, held, move_paddle, value_mut};
use arcade_components::{Ball, Held, Paddle, Point, Position, Score};

/// The pong kernel.
pub struct Pong;

/// Half a tile a tick: the serve's speed across.
const SPEED: Fx = Fx::from_bits(1 << 15);

/// A paddle as the ball sees it: column, top row and length.
struct Bat {
    x: i32,
    y: i32,
    length: i32,
}

impl CpuKernel for Pong {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let width = i32::try_from(kernel.setting("width", 64)).unwrap_or(64);
        let height = i32::try_from(kernel.setting("height", 32)).unwrap_or(32);
        let (keys, paddles) = (held(kernel.read(0)), kernel.read(1));
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let mut commands = Vec::new();
        {
            let [balls, positions, scores, _points] = kernel.writes() else {
                return Err(1);
            };
            let mut bats = Vec::new();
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
                bats.push(Bat {
                    x: at.x,
                    y: at.y,
                    length: i32::try_from(paddle.length).unwrap_or(1),
                });
            }
            for (slot, value) in balls.entries() {
                let mut ball = Ball::read(value);
                let scored = step(
                    &mut ball,
                    &bats,
                    (width, height),
                    random_u32(seed, tick, slot, 0),
                );
                ball.write(value);
                if let Some(value) = value_mut(positions, slot) {
                    Position {
                        x: ball.x.floor(),
                        y: ball.y.floor(),
                    }
                    .write(value);
                }
                let Some(left) = scored else { continue };
                if let Some(value) = scores.values.get_mut(..Score::WORDS) {
                    let mut score = Score::read(value);
                    let count = if left {
                        &mut score.left
                    } else {
                        &mut score.right
                    };
                    *count = count.saturating_add(1);
                    let points = i32::try_from(*count).unwrap_or(i32::MAX);
                    score.write(value);
                    let half = width / 2;
                    let x = if left {
                        half.saturating_sub(points.saturating_mul(2))
                    } else {
                        half.saturating_add(points.saturating_mul(2))
                    };
                    let mut at = [0; Position::WORDS];
                    Position { x, y: 1 }.write(&mut at);
                    commands.push(PluginCommand::Spawn(vec![(1, at.to_vec()), (3, vec![])]));
                }
            }
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

/// Moves the ball one tick: walls, paddles, and the goals. Returns which
/// side scored, `true` for the left player, after serving again.
fn step(ball: &mut Ball, bats: &[Bat], (width, height): (i32, i32), random: u32) -> Option<bool> {
    ball.x = ball.x.saturating_add(ball.vx);
    ball.y = ball.y.saturating_add(ball.vy);
    let (top, bottom) = (fx(1), fx(height.saturating_sub(1)));
    if ball.y < top {
        ball.y = top.saturating_add(top.saturating_sub(ball.y));
        ball.vy = ball.vy.saturating_neg();
    } else if ball.y >= bottom {
        ball.y = bottom
            .saturating_sub(ball.y.saturating_sub(bottom))
            .saturating_sub(Fx::from_bits(1));
        ball.vy = ball.vy.saturating_neg();
    }
    let (column, row) = (ball.x.floor(), ball.y.floor());
    for bat in bats {
        let toward =
            (bat.x < width / 2 && ball.vx < Fx::ZERO) || (bat.x >= width / 2 && ball.vx > Fx::ZERO);
        let within = row >= bat.y && row < bat.y.saturating_add(bat.length);
        if toward && within && column == bat.x {
            ball.vx = ball.vx.saturating_neg();
            ball.x = fx(if ball.vx > Fx::ZERO {
                bat.x.saturating_add(1)
            } else {
                bat.x.saturating_sub(1)
            });
            // Off center, the ball leaves at a steeper angle.
            let offset = row
                .saturating_sub(bat.y)
                .saturating_mul(2)
                .saturating_sub(bat.length.saturating_sub(1));
            ball.vy = Fx::from_bits(offset.saturating_mul(1 << 12))
                .saturating_add(ball.vy)
                .clamp(fx(-1).saturating_div(fx(2)), SPEED);
        }
    }
    let scored = if column < 0 {
        Some(false)
    } else if column >= width {
        Some(true)
    } else {
        None
    }?;
    // Serve from the middle toward the side that just lost the point.
    ball.x = fx(width / 2);
    ball.y = fx(height / 2);
    ball.vx = if scored {
        SPEED
    } else {
        SPEED.saturating_neg()
    };
    let slope = Fx::from_bits(
        i32::try_from(random % (1 << 14))
            .unwrap_or(0)
            .saturating_add(1 << 12),
    );
    ball.vy = if random & (1 << 20) == 0 {
        slope
    } else {
        slope.saturating_neg()
    };
    Some(scored)
}

static READS: [FfiStr; 2] = [FfiStr::new(Held::NAME), FfiStr::new(Paddle::NAME)];
static WRITES: [FfiStr; 4] = [
    FfiStr::new(Ball::NAME),
    FfiStr::new(Position::NAME),
    FfiStr::new(Score::NAME),
    FfiStr::new(Point::NAME),
];
static SCHEMAS: [SchemaEntry; 6] = [
    Held::SCHEMA,
    Paddle::SCHEMA,
    Ball::SCHEMA,
    Position::SCHEMA,
    Score::SCHEMA,
    Point::SCHEMA,
];
static SYSTEMS: [SystemEntry; 1] = [SystemEntry {
    name: FfiStr::new("pong"),
    reads: FfiSlice::new(&READS),
    writes: FfiSlice::new(&WRITES),
    wgsl: FfiStr::EMPTY,
    cpu: run_kernel::<Pong>,
}];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("arcade_pong"),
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

    fn ball(x: i32, y: i32, vx: i32, vy: i32) -> Vec<u32> {
        // In quarters of a tile.
        let q = |n: i32| Fx::from_bits(n * (1 << 14));
        words(Ball::WORDS, |w| {
            Ball {
                x: q(x),
                y: q(y),
                vx: q(vx),
                vy: q(vy),
            }
            .write(w)
        })
    }

    #[test]
    fn plays_on_without_positions_or_a_score() {
        let paddle = words(Paddle::WORDS, |w| {
            Paddle {
                axis: 0,
                length: 5,
                minus: 0,
                plus: 1,
                min: 1,
                max: 26,
            }
            .write(w)
        });
        // Slot 1 is past the right goal, slot 2 at the bottom wall, slot 3
        // just right of the left paddle at slot 4.
        let reads = [
            column(1, &[]),
            column(Paddle::WORDS as u32, &[(0, &paddle[..]), (4, &paddle[..])]),
        ];
        let at = words(Position::WORDS, |w| Position { x: 2, y: 13 }.write(w));
        let mut writes = [
            column(
                Ball::WORDS as u32,
                &[
                    (1, &ball(255, 60, 2, 0)[..]),
                    (2, &ball(40, 123, 1, 2)[..]),
                    (3, &ball(13, 60, -2, 0)[..]),
                ],
            ),
            column(
                Position::WORDS as u32,
                &[(2, &[0, 0]), (3, &[0, 0]), (4, &at[..])],
            ),
            column(Score::WORDS as u32, &[]),
            column(0, &[]),
        ];
        let commands =
            run_system(system().as_ref(), &reads, &mut writes, 5, &BTreeMap::new()).unwrap();
        // Served again from the middle, with no score to count it in.
        assert_eq!(
            writes[0].get(1).unwrap()[0],
            fx(32).to_bits().cast_unsigned()
        );
        assert!(commands.is_empty());
        let bottom = writes[0].get(2).unwrap().to_vec();
        assert!(bottom[3].cast_signed() < 0, "bounced off the bottom");
        let bat = writes[0].get(3).unwrap().to_vec();
        assert_eq!(
            (bat[0], bat[2].cast_signed() > 0),
            (fx(3).to_bits().cast_unsigned(), true)
        );
    }
}

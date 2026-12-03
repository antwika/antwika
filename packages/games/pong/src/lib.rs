//! Pong: two paddles, a ball and the score. The shared systems do the
//! moving (D-70): `paddles` moves each paddle while its keys are held,
//! and `physics` moves the ball, which bounces off the walls and the
//! paddles, all solid. The game's `pong` system keeps the rest: a ball
//! hit off the middle of a paddle leaves at a steeper angle, a Kick
//! (D-71); a ball past a paddle scores for the other side, marks the
//! point, and a new one is served toward the side that lost it.
//! Settings: the field's `width` and `height`.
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
use antwika_domain::fixed_point::Fx;
use antwika_domain::rng::random_u32;
use common_components::rules::{entity, fx, value_mut};
use common_components::{Ball, Body, Bouncy, Contact, Kick, Paddle, Position, Tile, Velocity};
use components::{Point, Score};

/// The pong kernel.
pub struct Pong;

/// Half a tile a tick: the serve's speed across.
const SPEED: Fx = Fx::from_bits(1 << 15);
/// How much steeper a ball leaves per tile off a paddle's middle, and
/// the steepest.
const SPIN: i32 = 1 << 12;

/// Write positions, then the components `pong` serves a ball with.
const KICK: u32 = PongWrites::kick;
const POINT_S: u32 = PongWrites::point;
const TILE_S: u32 = PongWrites::tile;
const POSITION_S: u32 = PongWrites::position;
const BALL_S: u32 = PongWrites::ball;
const BODY_S: u32 = PongWrites::body;
const VELOCITY_S: u32 = PongWrites::velocity;
const CONTACT_S: u32 = PongWrites::contact;
const BOUNCY_S: u32 = PongWrites::bouncy;

/// A ball from the middle toward the side that just lost the point.
fn serve((width, height): (i32, i32), left_lost: bool, random: u32) -> Vec<(u32, Vec<u32>)> {
    let half = Fx::from_bits(1 << 15);
    let body = Body {
        x: fx(width / 2).saturating_sub(half),
        y: fx(height / 2).saturating_sub(half),
        w: Fx::ONE,
        h: Fx::ONE,
    };
    let slope = Fx::from_bits(
        i32::try_from(random % (1 << 14))
            .unwrap_or(0)
            .saturating_add(1 << 12),
    );
    let velocity = Velocity {
        vx: if left_lost {
            SPEED.saturating_neg()
        } else {
            SPEED
        },
        vy: if random & (1 << 20) == 0 {
            slope
        } else {
            slope.saturating_neg()
        },
    };
    vec![
        (KICK, Kick::default().to_words()),
        (BALL_S, vec![]),
        (BODY_S, body.to_words()),
        (VELOCITY_S, velocity.to_words()),
        (CONTACT_S, Contact::default().to_words()),
        (BOUNCY_S, vec![]),
        (POSITION_S, Position::at(width / 2, height / 2).to_words()),
    ]
}

antwika_abi::reads! {
    /// The components `pong` reads.
    pub struct PongReads {
        ball: crate::Ball,
        body: crate::Body,
        velocity: crate::Velocity,
        contact: crate::Contact,
        paddle: crate::Paddle,
        tile: crate::Tile,
    }
}

antwika_abi::writes! {
    /// The components `pong` writes, and those it spawns with.
    pub struct PongWrites {
        score: crate::Score,
        kick: crate::Kick,
    }
    spawns {
        point: crate::Point,
        tile: crate::Tile,
        position: crate::Position,
        ball: crate::Ball,
        body: crate::Body,
        velocity: crate::Velocity,
        contact: crate::Contact,
        bouncy: crate::Bouncy,
    }
}

impl CpuKernel for Pong {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = PongReads::of(kernel);
        let width = i32::try_from(kernel.setting("width", 64)).unwrap_or(64);
        let height = i32::try_from(kernel.setting("height", 32)).unwrap_or(32);
        let (balls, bodies, velocities, contacts) = (
            reading.ball,
            reading.body,
            reading.velocity,
            reading.contact,
        );
        let (paddles, tiles) = (reading.paddle, reading.tile);
        let generations = kernel.generations();
        let (tick, seed) = (kernel.tick(), kernel.seed());
        // Each paddle's column, top row and length.
        let bats: Vec<(i32, i32, i32)> = paddles
            .slots
            .iter()
            .zip(paddles.values.chunks(Paddle::WORDS))
            .filter_map(|(&slot, words)| {
                let tile = Tile::read(tiles.get(slot)?);
                let length = i32::try_from(Paddle::read(words).length).unwrap_or(1);
                Some((tile.x, tile.y, length))
            })
            .collect();
        let Some(PongWrites {
            score: scores,
            kick: kicks,
            ..
        }) = PongWrites::of(kernel)
        else {
            return Err(1);
        };
        let mut commands = Vec::new();
        for &slot in balls.slots {
            let body = bodies.get(slot).map_or(Body::default(), Body::read);
            let velocity = velocities
                .get(slot)
                .map_or(Velocity::default(), Velocity::read);
            let contact = contacts.get(slot).map_or(Contact::default(), Contact::read);
            let row = body.y.saturating_add(Fx::from_bits(1 << 15)).floor();
            // Off a paddle's middle, the ball leaves at a steeper angle.
            let hit = bats.iter().find(|(x, y, length)| {
                contact.side
                    && contact.column == *x
                    && (*y..y.saturating_add(*length)).contains(&row)
            });
            hit.into_iter().for_each(|&(_, y, length)| {
                let offset = row
                    .saturating_sub(y)
                    .saturating_mul(2)
                    .saturating_sub(length.saturating_sub(1));
                let steeper = velocity
                    .vy
                    .saturating_add(Fx::from_bits(offset.saturating_mul(SPIN)))
                    .clamp(SPEED.saturating_neg(), SPEED);
                value_mut(kicks, slot).into_iter().for_each(|words| {
                    Kick {
                        x: Fx::ZERO,
                        y: steeper.saturating_sub(velocity.vy),
                    }
                    .write(words);
                });
            });
            let column = body.x.floor();
            if (0..width).contains(&column) {
                continue;
            }
            // Past a paddle: a point, and a new ball.
            let left_scored = column >= width;
            scores
                .values
                .get_mut(..Score::WORDS)
                .into_iter()
                .for_each(|value| {
                    let mut score = Score::read(value);
                    let count = if left_scored {
                        &mut score.left
                    } else {
                        &mut score.right
                    };
                    *count = count.saturating_add(1);
                    let points = i32::try_from(*count).unwrap_or(i32::MAX);
                    score.write(value);
                    let half = width / 2;
                    let x = if left_scored {
                        half.saturating_sub(points.saturating_mul(2))
                    } else {
                        half.saturating_add(points.saturating_mul(2))
                    };
                    commands.push(PluginCommand::Spawn(vec![
                        (POINT_S, vec![]),
                        (TILE_S, Tile::at(x, 1).to_words()),
                        (POSITION_S, Position::at(x, 1).to_words()),
                    ]));
                });
            commands.push(PluginCommand::Despawn(entity(generations, slot)));
            let mut ball = serve(
                (width, height),
                !left_scored,
                random_u32(seed, tick, slot, 0),
            );
            ball.sort_by_key(|(at, _)| *at);
            commands.push(PluginCommand::Spawn(ball));
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

static SCHEMAS: [SchemaEntry; 11] = [
    Ball::SCHEMA,
    Body::SCHEMA,
    Velocity::SCHEMA,
    Contact::SCHEMA,
    Paddle::SCHEMA,
    Tile::SCHEMA,
    Score::SCHEMA,
    Kick::SCHEMA,
    Point::SCHEMA,
    Position::SCHEMA,
    Bouncy::SCHEMA,
];
static SYSTEMS: [SystemEntry; 1] = [SystemEntry {
    name: FfiStr::new("pong"),
    reads: FfiSlice::new(&PongReads::NAMES),
    writes: FfiSlice::new(&PongWrites::NAMES),
    spawns: FfiSlice::new(&PongWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Pong>,
}];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("game_pong"),
    version: FfiStr::new(env!("CARGO_PKG_VERSION")),
    schemas: FfiSlice::new(&SCHEMAS),
    systems: FfiSlice::new(&SYSTEMS),
});

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use antwika_host_static::load_alone;
    use antwika_test_kit::{column, empty, run_system};
    use std::collections::BTreeMap;

    #[test]
    fn fails_without_its_written_columns_and_serves_either_way() {
        let system = load_alone(descriptor).unwrap().systems.remove(0);
        assert!(run_system(system.as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        let reads: Vec<_> = (0..6).map(|_| column(0, &[])).collect();
        let mut writes = empty(&[Score::WORDS, Kick::WORDS]);
        run_system(system.as_ref(), &reads, &mut writes, 0, &BTreeMap::new()).unwrap();
        let velocity = |serve: Vec<(u32, Vec<u32>)>| {
            Velocity::read(
                &serve
                    .into_iter()
                    .find(|(at, _)| *at == VELOCITY_S)
                    .unwrap()
                    .1,
            )
        };
        assert!(velocity(serve((64, 32), true, 0)).vx < Fx::ZERO);
        let right = velocity(serve((64, 32), false, 1 << 20));
        assert!(right.vx > Fx::ZERO && right.vy < Fx::ZERO);
    }
}

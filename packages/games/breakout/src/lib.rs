//! Breakout: a paddle, a ball and a wall of bricks. The shared systems do
//! the moving (D-70): `paddles` moves the paddle while its keys are held,
//! and `physics` moves the ball, which bounces off the walls, the paddle
//! and the bricks, all solid. The game's `breakout` system keeps the
//! rest: a brick the ball hits breaks; off the paddle's middle the ball
//! leaves at a slant, a Kick (D-71); a fresh wall comes when the last
//! brick breaks; and a ball lost past the paddle is served again above
//! it. Settings: the field's `width` and `height`, and the wall's
//! `columns`, `rows`, `left`, `top`, `step` and `brick_width`.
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
use common_components::grid::covered;
use common_components::rules::{entity, fx, value_mut};
use common_components::{
    Ball, Body, Bouncy, Contact, Kick, Paddle, Position, Size, Solid, Tile, Velocity,
};
use components::Brick;
use std::collections::BTreeSet;

/// The breakout kernel.
pub struct Breakout;

/// Half a tile a tick: the ball's speed up the screen.
const SPEED: Fx = Fx::from_bits(1 << 15);
/// How much the ball slants per tile off the paddle's middle.
const SLANT: i32 = 1 << 13;

/// Write positions, then the components `breakout` spawns with.
const KICK: u32 = BreakoutWrites::kick;
const BALL_S: u32 = BreakoutWrites::ball;
const BODY_S: u32 = BreakoutWrites::body;
const VELOCITY_S: u32 = BreakoutWrites::velocity;
const CONTACT_S: u32 = BreakoutWrites::contact;
const BOUNCY_S: u32 = BreakoutWrites::bouncy;
const POSITION_S: u32 = BreakoutWrites::position;
const BRICK_S: u32 = BreakoutWrites::brick;
const TILE_S: u32 = BreakoutWrites::tile;
const SOLID_S: u32 = BreakoutWrites::solid;
const SIZE_S: u32 = BreakoutWrites::size;

fn setting(kernel: &Kernel<'_>, key: &str, default: i32) -> i32 {
    i32::try_from(kernel.setting(key, i64::from(default))).unwrap_or(default)
}

/// A ball just above the paddle, moving up at a random slant.
fn serve((at, length): (Tile, i32), random: u32) -> Vec<(u32, Vec<u32>)> {
    let x = at.x.saturating_add(length / 2);
    let y = at.y.saturating_sub(1);
    let slant = Fx::from_bits(
        i32::try_from(random % (1 << 14))
            .unwrap_or(0)
            .saturating_add(1 << 12),
    );
    let velocity = Velocity {
        vx: if random & (1 << 20) == 0 {
            slant
        } else {
            slant.saturating_neg()
        },
        vy: SPEED.saturating_neg(),
    };
    let body = Body {
        x: fx(x),
        y: fx(y),
        w: Fx::ONE,
        h: Fx::ONE,
    };
    vec![
        (KICK, Kick::default().to_words()),
        (BALL_S, vec![]),
        (BODY_S, body.to_words()),
        (VELOCITY_S, velocity.to_words()),
        (CONTACT_S, Contact::default().to_words()),
        (BOUNCY_S, vec![]),
        (POSITION_S, Position::at(x, y).to_words()),
    ]
}

/// A wall of bricks: `columns` by `rows` from `left`, `top`, a brick
/// every `step` tiles, each `brick_width` wide.
fn new_wall([columns, rows, left, top, step, brick_width]: [i32; 6]) -> Vec<PluginCommand> {
    let mut commands = Vec::new();
    for row in 0..rows {
        for column in 0..columns {
            let (x, y) = (
                left.saturating_add(column.saturating_mul(step)),
                top.saturating_add(row),
            );
            let size = Size {
                w: u32::try_from(brick_width).unwrap_or(1),
                h: 1,
            };
            commands.push(PluginCommand::Spawn(vec![
                (POSITION_S, Position::at(x, y).to_words()),
                (BRICK_S, vec![]),
                (TILE_S, Tile::at(x, y).to_words()),
                (SOLID_S, vec![]),
                (SIZE_S, size.to_words()),
            ]));
        }
    }
    commands
}

antwika_abi::reads! {
    /// The components `breakout` reads.
    pub struct BreakoutReads {
        ball: crate::Ball,
        body: crate::Body,
        velocity: crate::Velocity,
        contact: crate::Contact,
        paddle: crate::Paddle,
        tile: crate::Tile,
        brick: crate::Brick,
        size: crate::Size,
    }
}

antwika_abi::writes! {
    /// The components `breakout` writes, and those it spawns with.
    pub struct BreakoutWrites {
        kick: crate::Kick,
    }
    spawns {
        ball: crate::Ball,
        body: crate::Body,
        velocity: crate::Velocity,
        contact: crate::Contact,
        bouncy: crate::Bouncy,
        position: crate::Position,
        brick: crate::Brick,
        tile: crate::Tile,
        solid: crate::Solid,
        size: crate::Size,
    }
}

impl CpuKernel for Breakout {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = BreakoutReads::of(kernel);
        let height = setting(kernel, "height", 36);
        let layout = [
            setting(kernel, "columns", 11),
            setting(kernel, "rows", 6),
            setting(kernel, "left", 2),
            setting(kernel, "top", 3),
            setting(kernel, "step", 4),
            setting(kernel, "brick_width", 3),
        ];
        let (balls, bodies, velocities, contacts) = (
            reading.ball,
            reading.body,
            reading.velocity,
            reading.contact,
        );
        let (paddles, tiles, bricks, sizes) =
            (reading.paddle, reading.tile, reading.brick, reading.size);
        let generations = kernel.generations();
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let bat = paddles
            .slots
            .iter()
            .zip(paddles.values.chunks(Paddle::WORDS))
            .find_map(|(&slot, words)| {
                let tile = Tile::read(tiles.get(slot)?);
                Some((tile, i32::try_from(Paddle::read(words).length).unwrap_or(1)))
            })
            .unwrap_or((Tile::at(1, 2), 1));
        let Some(BreakoutWrites { kick: kicks, .. }) = BreakoutWrites::of(kernel) else {
            return Err(1);
        };
        let mut wall: Vec<(u32, BTreeSet<(i32, i32)>)> = bricks
            .slots
            .iter()
            .map(|&slot| (slot, covered(&[slot], tiles, sizes).into_iter().collect()))
            .collect();
        let mut commands = Vec::new();
        let mut broken = 0u32;
        for &slot in balls.slots {
            let body = bodies.get(slot).map_or(Body::default(), Body::read);
            let velocity = velocities
                .get(slot)
                .map_or(Velocity::default(), Velocity::read);
            let contact = contacts.get(slot).map_or(Contact::default(), Contact::read);
            let (column, row) = (body.x.floor(), body.y.floor());
            // The tiles the ball ran into: beside it, or above or below.
            let mut struck: Vec<(i32, i32)> = Vec::new();
            if contact.side {
                struck.push((contact.column, row));
            }
            if contact.floor || contact.ceiling {
                struck.push((column, contact.row));
            }
            for (brick, _) in wall.extract_if(.., |(_, covers)| {
                struck.iter().any(|tile| covers.contains(tile))
            }) {
                commands.push(PluginCommand::Despawn(entity(generations, brick)));
                broken = broken.saturating_add(1);
            }
            // Off the paddle's middle, the ball leaves at a slant.
            let (at, length) = bat;
            if contact.floor
                && contact.row == at.y
                && (at.x..at.x.saturating_add(length)).contains(&column)
            {
                let offset = column
                    .saturating_sub(at.x)
                    .saturating_mul(2)
                    .saturating_sub(length.saturating_sub(1));
                let slant = Fx::from_bits(offset.saturating_mul(SLANT))
                    .clamp(SPEED.saturating_neg(), SPEED);
                value_mut(kicks, slot).into_iter().for_each(|words| {
                    Kick {
                        x: slant.saturating_sub(velocity.vx),
                        y: Fx::ZERO,
                    }
                    .write(words);
                });
            }
            // Lost past the paddle: served again.
            if row >= height {
                commands.push(PluginCommand::Despawn(entity(generations, slot)));
                let mut ball = serve(bat, random_u32(seed, tick, slot, 0));
                ball.sort_by_key(|(at, _)| *at);
                commands.push(PluginCommand::Spawn(ball));
            }
        }
        if broken > 0 && wall.is_empty() {
            commands.extend(new_wall(layout));
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

static SCHEMAS: [SchemaEntry; 12] = [
    Ball::SCHEMA,
    Body::SCHEMA,
    Velocity::SCHEMA,
    Contact::SCHEMA,
    Paddle::SCHEMA,
    Tile::SCHEMA,
    Brick::SCHEMA,
    Size::SCHEMA,
    Kick::SCHEMA,
    Bouncy::SCHEMA,
    Position::SCHEMA,
    Solid::SCHEMA,
];
static SYSTEMS: [SystemEntry; 1] = [SystemEntry {
    name: FfiStr::new("breakout"),
    reads: FfiSlice::new(&BreakoutReads::NAMES),
    writes: FfiSlice::new(&BreakoutWrites::NAMES),
    spawns: FfiSlice::new(&BreakoutWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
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
    use antwika_test_kit::{column, empty, run_system};
    use std::collections::BTreeMap;

    #[test]
    fn fails_without_its_written_columns_and_serves_above_the_paddle() {
        let system = load_alone(descriptor).unwrap().systems.remove(0);
        assert!(run_system(system.as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        let reads: Vec<_> = (0..8).map(|_| column(0, &[])).collect();
        let mut writes = empty(&[Kick::WORDS]);
        run_system(system.as_ref(), &reads, &mut writes, 0, &BTreeMap::new()).unwrap();
        let velocity = |random| {
            let ball = serve((Tile::at(4, 9), 3), random);
            Velocity::read(
                &ball
                    .into_iter()
                    .find(|(at, _)| *at == VELOCITY_S)
                    .unwrap()
                    .1,
            )
        };
        assert!(velocity(0).vx > Fx::ZERO && velocity(1 << 20).vx < Fx::ZERO);
        assert_eq!(new_wall([2, 1, 0, 0, 3, 2]).len(), 2);
    }
}

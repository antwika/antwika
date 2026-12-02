//! The platformer: a hero runs and jumps through a level wider than the
//! view. Coins and crates with a coin in them are there for the taking;
//! beetles walk the level and hurt the hero unless stomped from above;
//! falling off the level hurts too. A hurt hero loses a life and the
//! level starts over; with no lives left, so does the game. Touching the
//! goal clears the level, which starts over with the coins kept.
//!
//! The game's one system, `play`, decides (D-70): it drives the hero
//! from the keys and the beetles by their rules through their Motors,
//! and keeps coins, crates, lives and the score. The shared systems do
//! the rest: `physics` moves the bodies, `camera` follows the hero,
//! `place` draws everything where the view shows it and `readout` the
//! numbers. Input kinds: 0 left, 1 right, 2 jump. Settings of `play`:
//! the `view`'s width in tiles.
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
use antwika_abi::kernel::{CpuKernel, Kernel, WriteColumn, run_kernel};
use antwika_abi::{ABI_VERSION, export_plugin};
use antwika_domain::fixed_point::Fx;
use antwika_domain::storage::ColumnRef;
use common_components::rules::{entity, held, is_held, split, value_mut};
use common_components::{
    Body, Contact, Follow, Gravity, Held, Hide, Motor, Number, Position, Scrolls, Solid, Tile,
    Velocity, View,
};
use components::{Block, Coin, Crawler, Goal, Hero, Platformer, Start};
use std::collections::BTreeMap;
use std::ops::RangeInclusive;

/// The platformer's kernel.
pub struct Play;

/// Phases.
const PLAYING: u32 = 0;
const HURT: u32 = 1;
const CLEARED: u32 = 2;
/// Beetle states.
const ASLEEP: u32 = 0;
const WALKING: u32 = 1;
const SQUASHED: u32 = 2;
/// Block kinds that change.
const CRATE: u32 = 3;
const SPENT: u32 = 4;
/// What starts where.
const HERO: u32 = 0;

const LIVES: u32 = 3;
/// Ticks hurt, cheering, and a squashed beetle stays.
const HURT_TICKS: u32 = 60;
const CLEAR_TICKS: u32 = 120;
const SQUASH_TICKS: u32 = 30;
/// Below this row a body has fallen off the level.
const BOTTOM: i32 = 18;

/// Speeds in tiles a tick, and sizes in tiles, as fixed point.
const ACCEL: Fx = Fx::from_bits(819);
const FRICTION: Fx = Fx::from_bits(1311);
const MAX_RUN: Fx = Fx::from_bits(9830);
const GRAVITY: Fx = Fx::from_bits(1573);
const MAX_FALL: Fx = Fx::from_bits(29491);
const JUMP: Fx = Fx::from_bits(27525);
/// A jump let go of early rises no faster than this.
const CUT: Fx = Fx::from_bits(7864);
const BOUNCE: Fx = Fx::from_bits(19661);
const CRAWL: Fx = Fx::from_bits(2294);
const HERO_SIZE: (Fx, Fx) = (Fx::from_bits(49152), Fx::from_bits(61440));
const CRAWLER_SIZE: (Fx, Fx) = (Fx::from_bits(57344), Fx::from_bits(49152));
const HALF: Fx = Fx::from_bits(1 << 15);
const EPSILON: Fx = Fx::from_bits(1);

/// Write positions, in `WRITES` order, then the components `play` only
/// spawns with, in `SPAWNS` order.
const HERO_W: u32 = 0;
const CRAWLER_W: u32 = 1;
const MOTOR_W: u32 = 2;
const BODY_S: u32 = 8;
const VELOCITY_S: u32 = 9;
const CONTACT_S: u32 = 10;
const GRAVITY_S: u32 = 11;
const POSITION_S: u32 = 12;
const SCROLLS_S: u32 = 13;
const FOLLOW_S: u32 = 14;

/// The tiles a span from `from`, `size` long, covers.
fn span(from: Fx, size: Fx) -> RangeInclusive<i32> {
    from.floor()..=from.saturating_add(size).saturating_sub(EPSILON).floor()
}

/// Whether two bodies overlap.
fn overlap(a: &Body, b: &Body) -> bool {
    a.x < b.x.saturating_add(b.w)
        && b.x < a.x.saturating_add(a.w)
        && a.y < b.y.saturating_add(b.h)
        && b.y < a.y.saturating_add(a.h)
}

/// A tile as a body.
fn tile_body((x, y): (i32, i32)) -> Body {
    Body {
        x: Fx::from_int(x),
        y: Fx::from_int(y),
        w: Fx::ONE,
        h: Fx::ONE,
    }
}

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

/// What makes a body that moves: standing on the floor of `tile`.
fn mover(tile: (i32, i32), (w, h): (Fx, Fx)) -> Vec<(u32, Vec<u32>)> {
    let body = Body {
        x: Fx::from_int(tile.0),
        y: Fx::from_int(tile.1.saturating_add(1)).saturating_sub(h),
        w,
        h,
    };
    vec![
        (MOTOR_W, Motor::default().to_words()),
        (BODY_S, body.to_words()),
        (VELOCITY_S, Velocity::default().to_words()),
        (CONTACT_S, Contact::default().to_words()),
        (
            GRAVITY_S,
            Gravity {
                pull: GRAVITY,
                max: MAX_FALL,
            }
            .to_words(),
        ),
        (
            POSITION_S,
            Position {
                x: tile.0,
                y: tile.1,
            }
            .to_words(),
        ),
        (SCROLLS_S, vec![]),
    ]
}

/// The hero's motor for the keys held: running, and a jump on a fresh
/// press, cut short when let go.
fn drive(hero: &mut Hero, keys: u32) -> Motor {
    let (left, right, jump) = (is_held(keys, 0), is_held(keys, 1), is_held(keys, 2));
    let goal = match (left, right) {
        (true, false) => MAX_RUN.saturating_neg(),
        (false, true) => MAX_RUN,
        _ => Fx::ZERO,
    };
    if goal != Fx::ZERO {
        hero.facing = u32::from(left);
    }
    let fresh = jump && hero.jumping == 0;
    hero.jumping = u32::from(jump);
    Motor {
        goal,
        accel: if goal == Fx::ZERO { FRICTION } else { ACCEL },
        jump: if fresh { JUMP } else { Fx::ZERO },
        cut: if jump { Fx::ZERO } else { CUT },
        launch: Fx::ZERO,
    }
}

/// A motor that stops at once.
fn halt() -> Motor {
    Motor {
        accel: Fx::ONE,
        ..Motor::default()
    }
}

/// What `play` sees of a moving thing; empty, it is nowhere and touches
/// nothing.
#[derive(Default)]
struct Mover {
    body: Body,
    velocity: Velocity,
    contact: Contact,
}

impl CpuKernel for Play {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let view_width = i32::try_from(kernel.setting("view", 32)).unwrap_or(32);
        let keys = held(kernel.read(0));
        let (bodies, velocities, contacts) = (kernel.read(1), kernel.read(2), kernel.read(3));
        let (tiles, solids, goals, starts) = (
            kernel.read(4),
            kernel.read(5),
            kernel.read(6),
            kernel.read(7),
        );
        let view = kernel
            .read(8)
            .value_at(0)
            .map_or(View::default(), View::read);
        let generations = kernel.generations();
        let tick = kernel.tick();
        let mover_at = |slot: u32| {
            Some(Mover {
                body: Body::read(bodies.get(slot)?),
                velocity: Velocity::read(velocities.get(slot)?),
                contact: Contact::read(contacts.get(slot)?),
            })
        };
        let solid: BTreeMap<(i32, i32), u32> = tiles_of(solids.slots, tiles)
            .into_iter()
            .map(|(slot, tile)| (tile, slot))
            .collect();
        let is_solid = |tile: (i32, i32)| solid.contains_key(&tile);
        let goal_tiles: Vec<(i32, i32)> = tiles_of(goals.slots, tiles)
            .into_iter()
            .map(|(_, tile)| tile)
            .collect();
        let start_tiles: Vec<(u32, (i32, i32))> = tiles_of(starts.slots, tiles)
            .into_iter()
            .map(|(slot, tile)| (starts.get(slot).map_or(HERO, |w| Start::read(w).kind), tile))
            .collect();
        let [
            heroes,
            crawlers,
            motors,
            coins,
            blocks,
            hides,
            games,
            numbers,
        ] = kernel.writes()
        else {
            return Err(1);
        };
        let Some(state) = games.values.get_mut(..Platformer::WORDS) else {
            return Ok(());
        };
        let mut game = Platformer::read(state);
        let mut commands = Vec::new();
        let set_motor = |motors: &mut WriteColumn<'_>, slot: u32, motor: Motor| {
            value_mut(motors, slot)
                .into_iter()
                .for_each(|words| motor.write(words));
        };
        let mut reset = game.started == 0;
        if reset {
            game = Platformer {
                started: 1,
                lives: LIVES,
                ..game
            };
        }

        let hero_slot = heroes.slots.first().copied();
        let hero_at = hero_slot.and_then(mover_at);
        if game.phase == PLAYING && !reset {
            let mut hurt = false;
            let mut launch = false;
            {
                let (slot, hero) = (hero_slot.unwrap_or(u32::MAX), hero_at.unwrap_or_default());
                let body = &hero.body;
                hurt |= body.y > Fx::from_int(BOTTOM);
                // Crates hit from below give up their coin.
                if hero.contact.ceiling {
                    for column in span(body.x, body.w) {
                        let words = solid
                            .get(&(column, hero.contact.row))
                            .and_then(|&block| value_mut(blocks, block));
                        words.into_iter().for_each(|words| {
                            let mut block = Block::read(words);
                            if block.kind == CRATE {
                                block.kind = SPENT;
                                game.coins = game.coins.saturating_add(1);
                                block.write(words);
                            }
                        });
                    }
                }
                for (coin_slot, value) in coins.entries() {
                    let mut coin = Coin::read(value);
                    let tile = tiles.get(coin_slot).map(Tile::read).unwrap_or_default();
                    if coin.taken == 0 && overlap(body, &tile_body((tile.x, tile.y))) {
                        coin.taken = 1;
                        game.coins = game.coins.saturating_add(1);
                        coin.write(value);
                        value_mut(hides, coin_slot)
                            .into_iter()
                            .for_each(|words| Hide { hidden: true }.write(words));
                    }
                }
                for (crawler_slot, value) in crawlers.entries() {
                    let mut crawler = Crawler::read(value);
                    let beetle = mover_at(crawler_slot).unwrap_or_default();
                    let mut motor = halt();
                    match crawler.state {
                        ASLEEP if beetle.body.x.floor() <= view.x.saturating_add(view_width) => {
                            crawler.state = WALKING;
                        }
                        WALKING => {
                            // Turn at walls, and at ledges.
                            let ahead = if crawler.dir == 1 {
                                beetle.body.x.saturating_add(beetle.body.w)
                            } else {
                                beetle.body.x.saturating_sub(EPSILON)
                            }
                            .floor();
                            let below = beetle.body.y.saturating_add(beetle.body.h).floor();
                            let ledge = beetle.contact.floor && !is_solid((ahead, below));
                            if beetle.contact.side || ledge {
                                crawler.dir ^= 1;
                            }
                            motor = Motor {
                                goal: if crawler.dir == 1 {
                                    CRAWL
                                } else {
                                    CRAWL.saturating_neg()
                                },
                                accel: CRAWL.saturating_mul(Fx::from_int(2)),
                                ..Motor::default()
                            };
                            if beetle.body.y > Fx::from_int(BOTTOM) {
                                commands.push(PluginCommand::Despawn(entity(
                                    generations,
                                    crawler_slot,
                                )));
                            } else if overlap(body, &beetle.body) {
                                // From above while falling: a stomp.
                                let was = body
                                    .y
                                    .saturating_add(body.h)
                                    .saturating_sub(hero.velocity.vy);
                                if hero.velocity.vy > Fx::ZERO
                                    && was <= beetle.body.y.saturating_add(HALF)
                                {
                                    crawler.state = SQUASHED;
                                    crawler.timer = SQUASH_TICKS;
                                    launch = true;
                                } else {
                                    hurt = true;
                                }
                            }
                        }
                        SQUASHED => {
                            crawler.timer = crawler.timer.saturating_sub(1);
                            if crawler.timer == 0 {
                                commands.push(PluginCommand::Despawn(entity(
                                    generations,
                                    crawler_slot,
                                )));
                            }
                        }
                        _ => {}
                    }
                    crawler.look = if crawler.state == SQUASHED {
                        2
                    } else {
                        u32::from((tick / 10) % 2 == 1)
                    };
                    crawler.write(value);
                    set_motor(motors, crawler_slot, motor);
                }
                if goal_tiles
                    .iter()
                    .any(|&tile| overlap(body, &tile_body(tile)))
                {
                    game.phase = CLEARED;
                    game.timer = CLEAR_TICKS;
                }
                if hurt {
                    game.phase = HURT;
                    game.timer = HURT_TICKS;
                }
                value_mut(heroes, slot).into_iter().for_each(|words| {
                    let mut hero = Hero::read(words);
                    let mut motor = drive(&mut hero, keys);
                    if launch {
                        motor.launch = BOUNCE;
                    }
                    hero.write(words);
                    set_motor(motors, slot, motor);
                });
            }
        } else if !reset {
            // Hurt or cheering: everything stops, then the level starts
            // over.
            let moving: Vec<u32> = motors.slots.to_vec();
            for slot in moving {
                set_motor(motors, slot, halt());
            }
            game.timer = game.timer.saturating_sub(1);
            if game.timer == 0 {
                if game.phase == HURT {
                    game.lives = game.lives.saturating_sub(1);
                } else {
                    game.clears = game.clears.saturating_add(1);
                    game.banked = game.coins;
                }
                reset = true;
            }
        }

        if reset {
            // The level as it began; with no lives left, the game too.
            game = if game.lives == 0 {
                Platformer {
                    lives: LIVES,
                    coins: 0,
                    banked: 0,
                    clears: 0,
                    ..game
                }
            } else {
                Platformer {
                    coins: game.banked,
                    ..game
                }
            };
            (game.phase, game.timer) = (PLAYING, 0);
            commands.extend(
                heroes
                    .slots
                    .iter()
                    .chain(crawlers.slots.iter())
                    .map(|&slot| PluginCommand::Despawn(entity(generations, slot))),
            );
            for &(kind, tile) in &start_tiles {
                let mut parts = if kind == HERO {
                    let mut parts = mover(tile, HERO_SIZE);
                    parts.extend([
                        (
                            HERO_W,
                            Hero {
                                jumping: 1,
                                ..Hero::default()
                            }
                            .to_words(),
                        ),
                        (FOLLOW_S, vec![]),
                    ]);
                    parts
                } else {
                    let mut parts = mover(tile, CRAWLER_SIZE);
                    parts.push((CRAWLER_W, Crawler::default().to_words()));
                    parts
                };
                parts.sort_by_key(|(at, _)| *at);
                commands.push(PluginCommand::Spawn(parts));
            }
            for (_, value) in coins.entries() {
                Coin { taken: 0 }.write(value);
            }
            for (_, value) in hides.entries() {
                Hide { hidden: false }.write(value);
            }
            for (_, value) in blocks.entries() {
                if Block::read(value).kind == SPENT {
                    Block { kind: CRATE }.write(value);
                }
            }
        }

        // How the hero is drawn.
        for (slot, value) in heroes.entries() {
            let mut hero = Hero::read(value);
            let (floor, moving) = mover_at(slot).map_or((true, false), |hero| {
                (hero.contact.floor, hero.velocity.vx != Fx::ZERO)
            });
            hero.pose = match game.phase {
                HURT => 6,
                CLEARED => 7,
                _ if !floor => hero.facing.saturating_add(4),
                _ if moving && (tick / 8) % 2 == 1 => hero.facing.saturating_add(2),
                _ => hero.facing,
            };
            hero.write(value);
        }
        game.write(state);
        let shown = [game.coins, game.lives, game.clears];
        for (_, value) in numbers.entries() {
            let mut number = Number::read(value);
            let shows = shown
                .get(usize::try_from(number.source).unwrap_or(usize::MAX))
                .copied()
                .unwrap_or(0);
            (number.low, number.high) = split(u64::from(shows));
            number.write(value);
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

static READS: [FfiStr; 9] = [
    FfiStr::new(Held::NAME),
    FfiStr::new(Body::NAME),
    FfiStr::new(Velocity::NAME),
    FfiStr::new(Contact::NAME),
    FfiStr::new(Tile::NAME),
    FfiStr::new(Solid::NAME),
    FfiStr::new(Goal::NAME),
    FfiStr::new(Start::NAME),
    FfiStr::new(View::NAME),
];
static WRITES: [FfiStr; 8] = [
    FfiStr::new(Hero::NAME),
    FfiStr::new(Crawler::NAME),
    FfiStr::new(Motor::NAME),
    FfiStr::new(Coin::NAME),
    FfiStr::new(Block::NAME),
    FfiStr::new(Hide::NAME),
    FfiStr::new(Platformer::NAME),
    FfiStr::new(Number::NAME),
];
static SPAWNS: [FfiStr; 7] = [
    FfiStr::new(Body::NAME),
    FfiStr::new(Velocity::NAME),
    FfiStr::new(Contact::NAME),
    FfiStr::new(Gravity::NAME),
    FfiStr::new(Position::NAME),
    FfiStr::new(Scrolls::NAME),
    FfiStr::new(Follow::NAME),
];
static SCHEMAS: [SchemaEntry; 21] = [
    Held::SCHEMA,
    Body::SCHEMA,
    Velocity::SCHEMA,
    Contact::SCHEMA,
    Tile::SCHEMA,
    Solid::SCHEMA,
    Goal::SCHEMA,
    Start::SCHEMA,
    View::SCHEMA,
    Hero::SCHEMA,
    Crawler::SCHEMA,
    Motor::SCHEMA,
    Coin::SCHEMA,
    Block::SCHEMA,
    Hide::SCHEMA,
    Platformer::SCHEMA,
    Number::SCHEMA,
    Gravity::SCHEMA,
    Position::SCHEMA,
    Scrolls::SCHEMA,
    Follow::SCHEMA,
];
static SYSTEMS: [SystemEntry; 1] = [SystemEntry {
    name: FfiStr::new("play"),
    reads: FfiSlice::new(&READS),
    writes: FfiSlice::new(&WRITES),
    spawns: FfiSlice::new(&SPAWNS),
    wgsl: FfiStr::EMPTY,
    cpu: run_kernel::<Play>,
}];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("game_platformer"),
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
    use std::sync::Arc;

    fn system() -> Arc<dyn System> {
        load_alone(descriptor).unwrap().systems.remove(0)
    }

    #[test]
    fn fails_without_its_written_columns_and_waits_for_a_game() {
        assert!(run_system(system().as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        let mut writes = empty(&[
            Hero::WORDS,
            Crawler::WORDS,
            Motor::WORDS,
            Coin::WORDS,
            Block::WORDS,
            Hide::WORDS,
            Platformer::WORDS,
            Number::WORDS,
        ]);
        let reads: Vec<_> = (0..9).map(|_| column(0, &[])).collect();
        run_system(system().as_ref(), &reads, &mut writes, 0, &BTreeMap::new()).unwrap();
    }

    #[test]
    fn keys_drive_the_hero_and_overlaps_are_strict() {
        let mut hero = Hero::default();
        let motor = drive(&mut hero, 0b101);
        assert_eq!(
            (motor.goal, motor.jump, hero.facing),
            (MAX_RUN.saturating_neg(), JUMP, 1)
        );
        let motor = drive(&mut hero, 0b110);
        assert_eq!(
            (motor.goal, motor.jump, motor.cut),
            (MAX_RUN, Fx::ZERO, Fx::ZERO)
        );
        let motor = drive(&mut hero, 0b011);
        assert_eq!(
            (motor.goal, motor.accel, motor.cut),
            (Fx::ZERO, FRICTION, CUT)
        );
        assert!(overlap(&tile_body((0, 0)), &tile_body((0, 0))));
        assert!(!overlap(&tile_body((0, 0)), &tile_body((1, 0))));
    }
}

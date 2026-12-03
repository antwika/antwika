//! Castle defense. Enemies come in waves from the edges and walk to the
//! castle; each that reaches it costs the castle hit points. The player
//! moves a cursor and builds towers, which shoot bolts at the nearest
//! enemy in range; a kill pays gold, and so does time. When the castle
//! falls, the game starts over.
//!
//! The shared systems do the moving (D-70): `walk` leads the enemies to
//! the castle the shortest way round the towers and the castle, which
//! are solid, and `physics` flies the bolts, which `defense` steers at
//! their targets through their Motors; `place` draws everything and
//! `readout` the numbers. Input kinds: 0 to 3 the cursor left, right, up
//! and down, 4 build. Settings: the field's `width` and `height`; the top
//! row is for the readouts.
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
use common_components::grid::beside;
use common_components::rules::{arrow, entity, fx, presses, split, value_mut};
use common_components::{
    Body, Cursor, Destination, Motor, Number, Position, Solid, Tile, Velocity, Walker,
};
use components::{Bolt, Castle, Defense, Enemy, Tower};

/// The castle defense kernel.
pub struct CastleDefense;

/// Where everything starts, and starts again when the castle falls.
const START: Defense = Defense {
    gold: 50,
    wave: 0,
    to_spawn: 0,
    timer: 120,
};
const CASTLE_HP: u32 = 20;
/// A bolt flies half a tile a tick.
const BOLT_SPEED: Fx = Fx::from_bits(1 << 15);
/// Towers shoot this far, squared, and this often.
const RANGE_SQUARED: i32 = 36;
const RELOAD: u32 = 40;
/// Ticks between two enemies of a wave, and between waves.
const SPAWN_GAP: u32 = 30;
const WAVE_GAP: u32 = 180;

/// Write positions as declared, then the components `defense`
/// only spawns with, as declared.
const TOWER: u32 = CastleDefenseWrites::tower;
const ENEMY: u32 = CastleDefenseWrites::enemy;
const BOLT: u32 = CastleDefenseWrites::bolt;
const TILE: u32 = CastleDefenseWrites::tile;
const MOTOR: u32 = CastleDefenseWrites::motor;
const SOLID_S: u32 = CastleDefenseWrites::solid;
const POSITION_S: u32 = CastleDefenseWrites::position;
const WALKER_S: u32 = CastleDefenseWrites::walker;
const DESTINATION_S: u32 = CastleDefenseWrites::destination;
const BODY_S: u32 = CastleDefenseWrites::body;
const VELOCITY_S: u32 = CastleDefenseWrites::velocity;

/// An enemy kind's ticks per step, damage to the castle, and bounty.
fn kind(kind: u32) -> (u32, u32, u32) {
    if kind == 0 { (10, 1, 3) } else { (16, 3, 8) }
}

/// The price of the next tower.
fn price(towers: usize) -> u32 {
    u32::try_from(towers)
        .unwrap_or(u32::MAX)
        .saturating_mul(5)
        .saturating_add(20)
}

antwika_abi::reads! {
    /// The components `defense` reads.
    pub struct CastleDefenseReads {
        walker: crate::Walker,
        body: crate::Body,
    }
}

antwika_abi::writes! {
    /// The components `defense` writes, and those it spawns with.
    pub struct CastleDefenseWrites {
        castle: crate::Castle,
        tower: crate::Tower,
        enemy: crate::Enemy,
        bolt: crate::Bolt,
        defense: crate::Defense,
        cursor: crate::Cursor,
        tile: crate::Tile,
        motor: crate::Motor,
        number: crate::Number,
    }
    spawns {
        solid: crate::Solid,
        position: crate::Position,
        walker: crate::Walker,
        destination: crate::Destination,
        body: crate::Body,
        velocity: crate::Velocity,
    }
}

impl CpuKernel for CastleDefense {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = CastleDefenseReads::of(kernel);
        let width = i32::try_from(kernel.setting("width", 40)).unwrap_or(40);
        let height = i32::try_from(kernel.setting("height", 30)).unwrap_or(30);
        let presses = presses(kernel);
        let (walkers, bodies) = (reading.walker, reading.body);
        let generations = kernel.generations();
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let mut commands = Vec::new();
        let Some(CastleDefenseWrites {
            castle: castles,
            tower: towers,
            enemy: enemies,
            bolt: bolts,
            defense: defenses,
            cursor: cursors,
            tile: tiles,
            motor: motors,
            number: numbers,
            ..
        }) = CastleDefenseWrites::of(kernel)
        else {
            return Err(1);
        };
        let (Some(state), Some(&castle_slot), Some(castle_words)) = (
            defenses.values.get_mut(..Defense::WORDS),
            castles.slots.first(),
            castles.values.get_mut(..Castle::WORDS),
        ) else {
            return Ok(());
        };
        let mut defense = Defense::read(state);
        let mut castle = Castle::read(castle_words);
        let tile_of = |tiles: &mut antwika_abi::kernel::WriteColumn<'_>, slot| {
            value_mut(tiles, slot).map(|words| Tile::read(words))
        };
        let keep = tile_of(tiles, castle_slot).unwrap_or(Tile::at(width / 2, height / 2));
        let in_keep = |x: i32, y: i32| {
            (keep.x..keep.x.saturating_add(2)).contains(&x)
                && (keep.y..keep.y.saturating_add(2)).contains(&y)
        };
        let mut tower_at: Vec<(u32, Tile)> = towers
            .slots
            .iter()
            .filter_map(|&slot| Some((slot, tile_of(tiles, slot)?)))
            .collect();

        // The cursor and building.
        let cursor_slots: Vec<u32> = cursors.slots.to_vec();
        for (slot, value) in cursor_slots
            .into_iter()
            .zip(cursors.values.chunks_mut(Cursor::WORDS))
        {
            let mut cursor_at = tile_of(tiles, slot).unwrap_or(keep);
            for &press in &presses {
                let (dx, dy) = arrow(press).unwrap_or_default();
                cursor_at.x = cursor_at
                    .x
                    .saturating_add(dx)
                    .clamp(0, width.saturating_sub(1));
                cursor_at.y = cursor_at
                    .y
                    .saturating_add(dy)
                    .clamp(1, height.saturating_sub(1));
                let taken = in_keep(cursor_at.x, cursor_at.y)
                    || tower_at.iter().any(|(_, tower)| *tower == cursor_at);
                let cost = price(tower_at.len());
                if press == 4 && !taken && defense.gold >= cost {
                    defense.gold = defense.gold.saturating_sub(cost);
                    // Built this tick: taken, and counted in the next price.
                    tower_at.push((u32::MAX, cursor_at));
                    let (x, y) = (cursor_at.x, cursor_at.y);
                    commands.push(PluginCommand::Spawn(vec![
                        (TOWER, Tower { cooldown: 0 }.to_words()),
                        (TILE, cursor_at.to_words()),
                        (SOLID_S, vec![]),
                        (POSITION_S, Position::at(x, y).to_words()),
                    ]));
                }
            }
            value_mut(tiles, slot)
                .into_iter()
                .for_each(|words| cursor_at.write(words));
            let over_tower = tower_at.iter().any(|(_, tower)| *tower == cursor_at);
            let state = if over_tower || in_keep(cursor_at.x, cursor_at.y) {
                1
            } else if defense.gold < price(tower_at.len()) {
                2
            } else {
                0
            };
            Cursor { state }.write(value);
        }

        // Enemies that reached the castle hurt it and are gone. Slot,
        // tile, hit points and kind of the rest.
        let mut alive: Vec<(u32, Tile, u32, u32)> = Vec::new();
        for (slot, value) in enemies.entries() {
            let enemy = Enemy::read(value);
            let walker = walkers.get(slot).map_or(Walker::default(), Walker::read);
            let at = (walker.x, walker.y);
            let arrived = (0..2).any(|dy| {
                (0..2).any(|dx| beside(at, (keep.x.saturating_add(dx), keep.y.saturating_add(dy))))
            });
            if arrived {
                castle.hp = castle.hp.saturating_sub(kind(enemy.kind).1);
                commands.push(PluginCommand::Despawn(entity(generations, slot)));
                continue;
            }
            alive.push((slot, Tile::at(at.0, at.1), enemy.hp, enemy.kind));
        }

        // Towers shoot at the nearest enemy in range.
        for (slot, value) in towers.entries() {
            let mut tower = Tower::read(value);
            tower.cooldown = tower.cooldown.saturating_sub(1);
            let from = tower_at
                .iter()
                .find(|(tower_slot, _)| *tower_slot == slot)
                .map_or(keep, |(_, at)| *at);
            let distance = |to: &Tile| {
                let (dx, dy) = (to.x.saturating_sub(from.x), to.y.saturating_sub(from.y));
                dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy))
            };
            let target = alive
                .iter()
                .filter(|(_, to, _, _)| distance(to) <= RANGE_SQUARED)
                .min_by_key(|(_, to, _, _)| distance(to));
            if let (0, Some((target, _, _, _))) = (tower.cooldown, target) {
                tower.cooldown = RELOAD;
                let bolt = Bolt {
                    target: entity(generations, *target),
                };
                let body = Body {
                    x: fx(from.x),
                    y: fx(from.y),
                    w: Fx::ZERO,
                    h: Fx::ZERO,
                };
                let at = Position::at(from.x, from.y);
                commands.push(PluginCommand::Spawn(vec![
                    (BOLT, bolt.to_words()),
                    (MOTOR, Motor::default().to_words()),
                    (POSITION_S, at.to_words()),
                    (BODY_S, body.to_words()),
                    (VELOCITY_S, Velocity::default().to_words()),
                ]));
            }
            tower.write(value);
        }

        // Bolts fly at their targets; a hit hurts, a kill pays.
        for (slot, value) in bolts.entries() {
            let bolt = Bolt::read(value);
            let body = bodies.get(slot).map_or(Body::default(), Body::read);
            let target = alive
                .iter_mut()
                .find(|(enemy, _, hp, _)| *hp > 0 && entity(generations, *enemy) == bolt.target);
            let Some((enemy, to, hp, kind_of)) = target else {
                commands.push(PluginCommand::Despawn(entity(generations, slot)));
                continue;
            };
            let (dx, dy) = (
                fx(to.x).saturating_sub(body.x),
                fx(to.y).saturating_sub(body.y),
            );
            let far = dx.max(dx.saturating_neg()).max(dy).max(dy.saturating_neg());
            if far <= BOLT_SPEED {
                *hp = hp.saturating_sub(1);
                commands.push(PluginCommand::Despawn(entity(generations, slot)));
                if *hp == 0 {
                    defense.gold = defense.gold.saturating_add(kind(*kind_of).2);
                    commands.push(PluginCommand::Despawn(entity(generations, *enemy)));
                }
                continue;
            }
            let motor = Motor {
                goal: dx.saturating_mul(BOLT_SPEED).saturating_div(far),
                goal_y: dy.saturating_mul(BOLT_SPEED).saturating_div(far),
                accel: Fx::ONE,
                ..Motor::default()
            };
            value_mut(motors, slot)
                .into_iter()
                .for_each(|words| motor.write(words));
        }

        // Hits taken this tick.
        for (slot, value) in enemies.entries() {
            alive
                .iter()
                .find(|(enemy, ..)| *enemy == slot)
                .into_iter()
                .for_each(|&(_, _, hp, _)| {
                    let mut enemy = Enemy::read(value);
                    enemy.hp = hp;
                    enemy.write(value);
                });
        }

        // Waves, and gold for holding out.
        let remaining = alive.iter().filter(|(_, _, hp, _)| *hp > 0).count();
        if defense.timer > 0 {
            defense.timer = defense.timer.saturating_sub(1);
        } else if defense.to_spawn > 0 {
            defense.to_spawn = defense.to_spawn.saturating_sub(1);
            defense.timer = SPAWN_GAP;
            let random = random_u32(seed, tick, 0, 0);
            let (orc, side, along) = (
                defense.wave >= 3 && random.is_multiple_of(4),
                random / 4 % 4,
                random / 16,
            );
            let span = |size: i32| {
                i32::try_from(
                    along
                        .checked_rem(u32::try_from(size).unwrap_or(1))
                        .unwrap_or(0),
                )
                .unwrap_or(0)
            };
            let (x, y) = match side {
                0 => (0, span(height.saturating_sub(1)).saturating_add(1)),
                1 => (
                    width.saturating_sub(1),
                    span(height.saturating_sub(1)).saturating_add(1),
                ),
                2 => (span(width), 1),
                _ => (span(width), height.saturating_sub(1)),
            };
            let wave = defense.wave;
            let hp = if orc {
                wave.saturating_div(2).saturating_add(6)
            } else {
                wave.saturating_div(3).saturating_add(2)
            };
            let period = kind(u32::from(orc)).0;
            let enemy = Enemy {
                kind: u32::from(orc),
                hp,
            };
            let walker = Walker {
                x,
                y,
                period,
                wait: period,
                ..Walker::default()
            };
            let goal = Destination::to(keep.x, keep.y);
            commands.push(PluginCommand::Spawn(vec![
                (ENEMY, enemy.to_words()),
                (POSITION_S, Position::at(x, y).to_words()),
                (WALKER_S, walker.to_words()),
                (DESTINATION_S, goal.to_words()),
            ]));
        } else if remaining == 0 {
            defense.wave = defense.wave.saturating_add(1);
            defense.to_spawn = defense.wave.saturating_mul(2).saturating_add(4);
            defense.timer = WAVE_GAP;
        }
        if tick.is_multiple_of(60) {
            defense.gold = defense.gold.saturating_add(1);
        }

        // The castle falls: everything starts over.
        if castle.hp == 0 {
            let fallen = enemies
                .slots
                .iter()
                .chain(towers.slots.iter())
                .chain(bolts.slots.iter());
            commands.extend(fallen.map(|&slot| PluginCommand::Despawn(entity(generations, slot))));
            castle.hp = CASTLE_HP;
            defense = START;
        }
        castle.write(castle_words);
        defense.write(state);
        let shown = [castle.hp, defense.gold, defense.wave, price(tower_at.len())];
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

static SCHEMAS: [SchemaEntry; 15] = [
    Castle::SCHEMA,
    Tower::SCHEMA,
    Enemy::SCHEMA,
    Bolt::SCHEMA,
    Defense::SCHEMA,
    Cursor::SCHEMA,
    Tile::SCHEMA,
    Motor::SCHEMA,
    Number::SCHEMA,
    Solid::SCHEMA,
    Position::SCHEMA,
    Walker::SCHEMA,
    Destination::SCHEMA,
    Body::SCHEMA,
    Velocity::SCHEMA,
];
static SYSTEMS: [SystemEntry; 1] = [SystemEntry {
    name: FfiStr::new("defense"),
    reads: FfiSlice::new(&CastleDefenseReads::NAMES),
    writes: FfiSlice::new(&CastleDefenseWrites::NAMES),
    spawns: FfiSlice::new(&CastleDefenseWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<CastleDefense>,
}];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("game_defense"),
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
    fn fails_without_its_written_columns_and_waits_for_a_castle() {
        let system = load_alone(descriptor).unwrap().systems.remove(0);
        let reads = [
            column(Walker::WORDS as u32, &[]),
            column(Body::WORDS as u32, &[]),
        ];
        assert!(run_system(system.as_ref(), &reads, &mut [], 0, &BTreeMap::new()).is_err());
        let mut writes = empty(&[
            Castle::WORDS,
            Tower::WORDS,
            Enemy::WORDS,
            Bolt::WORDS,
            Defense::WORDS,
            Cursor::WORDS,
            Tile::WORDS,
            Motor::WORDS,
            Number::WORDS,
        ]);
        run_system(system.as_ref(), &reads, &mut writes, 0, &BTreeMap::new()).unwrap();
        assert_eq!(price(2), 30);
    }
}

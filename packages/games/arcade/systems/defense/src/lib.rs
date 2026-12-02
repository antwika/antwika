//! The castle defense system. Enemies come in waves from the edges and
//! march on the castle; each that reaches it costs the castle hit points.
//! The player moves a cursor and builds towers, which shoot bolts at the
//! nearest enemy in range; a kill pays gold, and so does time. When the
//! castle falls, the game starts over. Input kinds: 0 to 3 the cursor
//! left, right, up and down, 4 build. Settings: the field's `width` and
//! `height`; the top row is for the readouts.
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

use antwika_abi::command_words::PluginCommand;
use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SchemaEntry, SystemEntry};
use antwika_abi::kernel::{CpuKernel, Kernel, WriteColumn, run_kernel};
use antwika_abi::{ABI_VERSION, export_plugin};
use antwika_domain::entity::Entity;
use antwika_domain::fixed_point::Fx;
use antwika_domain::rng::random_u32;
use arcade_components::rules::{fx, show, value_mut};
use arcade_components::{Bolt, Castle, Cursor, Defense, Enemy, Position, Readout, Tower};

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

/// Write positions, in `WRITES` order.
const ENEMY: u32 = 2;
const BOLT: u32 = 3;
const TOWER: u32 = 1;
const POSITION: u32 = 7;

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

fn words<T>(value: &T, write: fn(&T, &mut [u32]), count: usize) -> Vec<u32> {
    let mut words = vec![0; count];
    write(value, &mut words);
    words
}

impl CpuKernel for CastleDefense {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let width = i32::try_from(kernel.setting("width", 40)).unwrap_or(40);
        let height = i32::try_from(kernel.setting("height", 30)).unwrap_or(30);
        let presses: Vec<u32> = kernel
            .inputs()
            .filter(|(_, words)| words.first() == Some(&1))
            .map(|(kind, _)| kind)
            .collect();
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
        let [
            castles,
            towers,
            enemies,
            bolts,
            defenses,
            cursors,
            readouts,
            positions,
        ] = kernel.writes()
        else {
            return Err(1);
        };
        let at = |positions: &mut WriteColumn<'_>, slot| {
            value_mut(positions, slot).map(|words| Position::read(words))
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
        let keep = at(positions, castle_slot).unwrap_or(Position {
            x: width / 2,
            y: height / 2,
        });
        let in_keep = |x: i32, y: i32| {
            (keep.x..keep.x.saturating_add(2)).contains(&x)
                && (keep.y..keep.y.saturating_add(2)).contains(&y)
        };
        let mut tower_at: Vec<(u32, Position)> = towers
            .slots
            .iter()
            .filter_map(|&slot| Some((slot, at(positions, slot)?)))
            .collect();

        // The cursor and building.
        for (slot, value) in cursors.entries() {
            let Some(place) = value_mut(positions, slot) else {
                continue;
            };
            let mut cursor_at = Position::read(place);
            for &press in &presses {
                let (dx, dy) = match press {
                    0 => (-1, 0),
                    1 => (1, 0),
                    2 => (0, -1),
                    3 => (0, 1),
                    _ => (0, 0),
                };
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
                    commands.push(PluginCommand::Spawn(vec![
                        (
                            TOWER,
                            words(&Tower { cooldown: 0 }, Tower::write, Tower::WORDS),
                        ),
                        (
                            POSITION,
                            words(&cursor_at, Position::write, Position::WORDS),
                        ),
                    ]));
                }
            }
            cursor_at.write(place);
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

        // Enemies march; those that reach the castle hurt it and are gone.
        // Slot, place, hit points and kind.
        let mut alive: Vec<(u32, Position, u32, u32)> = Vec::new();
        for (slot, value) in enemies.entries() {
            let mut enemy = Enemy::read(value);
            let Some(place) = value_mut(positions, slot) else {
                continue;
            };
            let mut now = Position::read(place);
            let (period, damage, _) = kind(enemy.kind);
            enemy.wait = enemy.wait.saturating_sub(1);
            if enemy.wait == 0 {
                enemy.wait = period;
                let goal = Position {
                    x: keep.x.saturating_add(i32::from(now.x > keep.x)),
                    y: keep.y.saturating_add(i32::from(now.y > keep.y)),
                };
                let (dx, dy) = (goal.x.saturating_sub(now.x), goal.y.saturating_sub(now.y));
                if dx.abs() >= dy.abs() {
                    now.x = now.x.saturating_add(dx.signum())
                } else {
                    now.y = now.y.saturating_add(dy.signum())
                }
                if in_keep(now.x, now.y) {
                    castle.hp = castle.hp.saturating_sub(damage);
                    commands.push(PluginCommand::Despawn(entity(slot)));
                    continue;
                }
                now.write(place);
            }
            enemy.write(value);
            alive.push((slot, now, enemy.hp, enemy.kind));
        }

        // Towers shoot at the nearest enemy in range.
        for (slot, value) in towers.entries() {
            let mut tower = Tower::read(value);
            tower.cooldown = tower.cooldown.saturating_sub(1);
            let Some(from) = tower_at
                .iter()
                .find(|(tower_slot, _)| *tower_slot == slot)
                .map(|(_, at)| *at)
            else {
                continue;
            };
            let distance = |to: &Position| {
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
                    target: entity(*target),
                    x: fx(from.x),
                    y: fx(from.y),
                };
                commands.push(PluginCommand::Spawn(vec![
                    (BOLT, words(&bolt, Bolt::write, Bolt::WORDS)),
                    (POSITION, words(&from, Position::write, Position::WORDS)),
                ]));
            }
            tower.write(value);
        }

        // Bolts fly at their targets; a hit hurts, a kill pays.
        for (slot, value) in bolts.entries() {
            let mut bolt = Bolt::read(value);
            let target = alive
                .iter_mut()
                .find(|(enemy, _, hp, _)| *hp > 0 && entity(*enemy) == bolt.target);
            let Some((enemy, to, hp, kind_of)) = target else {
                commands.push(PluginCommand::Despawn(entity(slot)));
                continue;
            };
            let (dx, dy) = (
                fx(to.x).saturating_sub(bolt.x),
                fx(to.y).saturating_sub(bolt.y),
            );
            let far = dx.max(dx.saturating_neg()).max(dy).max(dy.saturating_neg());
            if far <= BOLT_SPEED {
                *hp = hp.saturating_sub(1);
                commands.push(PluginCommand::Despawn(entity(slot)));
                if *hp == 0 {
                    defense.gold = defense.gold.saturating_add(kind(*kind_of).2);
                    commands.push(PluginCommand::Despawn(entity(*enemy)));
                }
                continue;
            }
            bolt.x = bolt
                .x
                .saturating_add(dx.saturating_mul(BOLT_SPEED).saturating_div(far));
            bolt.y = bolt
                .y
                .saturating_add(dy.saturating_mul(BOLT_SPEED).saturating_div(far));
            bolt.write(value);
            if let Some(place) = value_mut(positions, slot) {
                Position {
                    x: bolt.x.floor(),
                    y: bolt.y.floor(),
                }
                .write(place);
            }
        }

        // Hits taken this tick.
        for (slot, value) in enemies.entries() {
            let Some(&(_, _, hp, _)) = alive.iter().find(|(enemy, ..)| *enemy == slot) else {
                continue;
            };
            let mut enemy = Enemy::read(value);
            enemy.hp = hp;
            enemy.write(value);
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
            let start = match side {
                0 => Position {
                    x: 0,
                    y: span(height.saturating_sub(1)).saturating_add(1),
                },
                1 => Position {
                    x: width.saturating_sub(1),
                    y: span(height.saturating_sub(1)).saturating_add(1),
                },
                2 => Position {
                    x: span(width),
                    y: 1,
                },
                _ => Position {
                    x: span(width),
                    y: height.saturating_sub(1),
                },
            };
            let wave = defense.wave;
            let hp = if orc {
                wave.saturating_div(2).saturating_add(6)
            } else {
                wave.saturating_div(3).saturating_add(2)
            };
            let enemy = Enemy {
                kind: u32::from(orc),
                hp,
                wait: kind(u32::from(orc)).0,
            };
            commands.push(PluginCommand::Spawn(vec![
                (ENEMY, words(&enemy, Enemy::write, Enemy::WORDS)),
                (POSITION, words(&start, Position::write, Position::WORDS)),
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
            commands.extend(fallen.map(|&slot| PluginCommand::Despawn(entity(slot))));
            castle.hp = CASTLE_HP;
            defense = START;
        }
        castle.write(castle_words);
        defense.write(state);
        let shown = [castle.hp, defense.gold, defense.wave, price(tower_at.len())];
        show(
            readouts,
            |slot| at(positions, slot).map(|place| place.x),
            |source| {
                u64::from(
                    shown
                        .get(usize::try_from(source).unwrap_or(usize::MAX))
                        .copied()
                        .unwrap_or(0),
                )
            },
        );
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

static WRITES: [FfiStr; 8] = [
    FfiStr::new(Castle::NAME),
    FfiStr::new(Tower::NAME),
    FfiStr::new(Enemy::NAME),
    FfiStr::new(Bolt::NAME),
    FfiStr::new(Defense::NAME),
    FfiStr::new(Cursor::NAME),
    FfiStr::new(Readout::NAME),
    FfiStr::new(Position::NAME),
];
static SCHEMAS: [SchemaEntry; 8] = [
    Castle::SCHEMA,
    Tower::SCHEMA,
    Enemy::SCHEMA,
    Bolt::SCHEMA,
    Defense::SCHEMA,
    Cursor::SCHEMA,
    Readout::SCHEMA,
    Position::SCHEMA,
];
static SYSTEMS: [SystemEntry; 1] = [SystemEntry {
    name: FfiStr::new("defense"),
    reads: FfiSlice::new(&[]),
    writes: FfiSlice::new(&WRITES),
    wgsl: FfiStr::EMPTY,
    cpu: run_kernel::<CastleDefense>,
}];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("arcade_defense"),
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

    #[test]
    fn fails_without_its_written_columns() {
        assert!(
            run_system(
                system().as_ref(),
                &[column(Position::WORDS as u32, &[])],
                &mut [],
                0,
                &BTreeMap::new()
            )
            .is_err()
        );
    }

    #[test]
    fn waits_without_a_castle() {
        let mut writes: Vec<_> = [
            Castle::WORDS,
            Tower::WORDS,
            Enemy::WORDS,
            Bolt::WORDS,
            Defense::WORDS,
            Cursor::WORDS,
            Readout::WORDS,
            Position::WORDS,
        ]
        .iter()
        .map(|&words| column(words as u32, &[]))
        .collect();
        assert!(run_system(system().as_ref(), &[], &mut writes, 0, &BTreeMap::new()).is_ok());
    }

    #[test]
    fn plays_on_without_positions() {
        let bolt = |target: Entity| {
            let mut words = [0; Bolt::WORDS];
            Bolt {
                target,
                x: Fx::ZERO,
                y: Fx::ZERO,
            }
            .write(&mut words);
            words
        };
        let (dead, alive) = (bolt(Entity::new(9, 0)), bolt(Entity::new(8, 0)));
        // Castle 0, cursor 2, enemy 3, tower 4, bolt 7 and readout 6 have
        // no position; bolt 5 aims at nothing; bolt 7 at enemy 8.
        let mut writes = [
            column(Castle::WORDS as u32, &[(0, &[5])]),
            column(Tower::WORDS as u32, &[(4, &[0])]),
            column(Enemy::WORDS as u32, &[(3, &[0, 2, 1]), (8, &[0, 2, 9])]),
            column(Bolt::WORDS as u32, &[(5, &dead), (7, &alive)]),
            column(Defense::WORDS as u32, &[(1, &[0, 1, 0, 9])]),
            column(Cursor::WORDS as u32, &[(2, &[0])]),
            column(Readout::WORDS as u32, &[(6, &[0, 0])]),
            column(Position::WORDS as u32, &[(8, &[5, 5])]),
        ];
        let commands =
            run_system(system().as_ref(), &[], &mut writes, 10, &BTreeMap::new()).unwrap();
        assert!(
            commands.contains(&antwika_domain::command::Command::Despawn(Entity::new(
                5, 0
            )))
        );
        assert_ne!(writes[3].get(7).unwrap()[2], 0, "bolt 7 moved");
    }
}

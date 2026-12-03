//! The race: cars on a top-down track, the player's and three rivals'.
//! After the start lights, cars speed up, steer in 16 directions, slow
//! down on the grass and bounce off the barriers; the rest is tarmac. Rivals steer for the
//! next waypoint of the racing line, ease off in turns, and back off a
//! barrier they run into. A lap counts
//! when a car has passed every waypoint and crossed the finish line;
//! after the race's laps, a car finishes and coasts to a stop. Once the
//! player finishes, the race starts over. Input kinds: 0 and 1 steer left
//! and right, 2 speeds up, 3 brakes and backs up.
//!
//! The shared systems do the moving (D-70): a car is a Body that
//! `physics` moves at the speed and heading the race asks of its Motor,
//! stopping it against the barriers, which are solid tiles; the race
//! bounces it back off what it ran into. A car's Tile is where it starts,
//! and the race starts over by putting new cars there. `place` draws
//! everything and `readout` the time, lap and place.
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
use antwika_domain::storage::ColumnRef;
use common_components::rules::{entity, held, is_held, split, toward, value_mut};
use common_components::{Body, Contact, Held, Motor, Number, Position, Tile, Velocity, Wall};
use components::{Car, Ground, Lamp, Race, Waypoint};
use std::cmp::Reverse;
use std::collections::BTreeSet;

/// The race kernel.
pub struct Racing;

/// Phases.
const COUNTDOWN: u32 = 0;
const RACING: u32 = 1;
const OVER: u32 = 2;
/// The ground that does not slow a car down.
const FINISH: u32 = 1;
/// Ticks between start lights, before the race starts over, and between
/// two steering steps.
const LIGHT: u32 = 60;
const END: u32 = 300;
const STEER: u32 = 4;
const BACK_OFF: u32 = 30;

/// Speeds in tiles a tick, as fixed point.
const ACCEL: Fx = Fx::from_bits(262);
const BRAKE: Fx = Fx::from_bits(524);
const DRAG: Fx = Fx::from_bits(131);
const REVERSE: Fx = Fx::from_bits(-3932);
const GRASS: Fx = Fx::from_bits(5243);
const GRASS_DRAG: Fx = Fx::from_bits(655);
const CORNER: Fx = Fx::from_bits(7864);
/// Top speed by driver: the player's, then the rivals'.
const TOP: [Fx; 4] = [
    Fx::from_bits(15073),
    Fx::from_bits(14090),
    Fx::from_bits(13435),
    Fx::from_bits(12780),
];
/// A car is a point: a body this small always covers one tile.
const POINT: Fx = Fx::from_bits(1);
/// Physics gives a car its asked-for speed at once.
const GRIP: Fx = Fx::ONE;
/// Write positions as declared, then the components the race
/// only spawns with, as declared.
const CAR: u32 = RacingWrites::car;
const MOTOR: u32 = RacingWrites::motor;
const TILE_S: u32 = RacingWrites::tile;
const BODY_S: u32 = RacingWrites::body;
const VELOCITY_S: u32 = RacingWrites::velocity;
const CONTACT_S: u32 = RacingWrites::contact;
const POSITION_S: u32 = RacingWrites::position;
/// A waypoint is passed within this distance, squared, in tiles.
const NEAR: i64 = 9;
/// The cosine of each heading, as fixed point bits; the sine is four
/// headings back.
const COS: [i32; 16] = [
    65536, 60547, 46341, 25080, 0, -25080, -46341, -60547, -65536, -60547, -46341, -25080, 0,
    25080, 46341, 60547,
];

/// A heading's direction, as fixed point.
fn unit(heading: u32) -> (Fx, Fx) {
    let at = |index: u32| {
        Fx::from_bits(
            COS.get(usize::try_from(index % 16).unwrap_or(0))
                .copied()
                .unwrap_or(0),
        )
    };
    (at(heading), at(heading.saturating_add(12)))
}

/// The heading that points most nearly along `(dx, dy)`.
fn heading_to(dx: Fx, dy: Fx) -> u32 {
    (0..16)
        .max_by_key(|&heading| {
            let (cos, sin) = unit(heading);
            i64::from(cos.to_bits())
                .saturating_mul(i64::from(dx.to_bits()))
                .saturating_add(i64::from(sin.to_bits()).saturating_mul(i64::from(dy.to_bits())))
        })
        .unwrap_or(0)
}

/// Steps from `from` to `to` the shorter way round: -1, 0 or 1, and how
/// many steps it is.
fn turn(from: u32, to: u32) -> (i32, u32) {
    let ahead = to.wrapping_sub(from) % 16;
    match ahead {
        0 => (0, 0),
        1..=8 => (1, ahead),
        _ => (-1, 16u32.saturating_sub(ahead)),
    }
}

/// The squared distance between two points, in whole tiles.
fn distance(a: (Fx, Fx), b: (Fx, Fx)) -> i64 {
    let dx = i64::from(a.0.saturating_sub(b.0).floor());
    let dy = i64::from(a.1.saturating_sub(b.1).floor());
    dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy))
}

/// The middle of a tile.
fn middle((x, y): (i32, i32)) -> (Fx, Fx) {
    let half = Fx::from_bits(1 << 15);
    (
        Fx::from_int(x).saturating_add(half),
        Fx::from_int(y).saturating_add(half),
    )
}

/// Whether a move from tile `from` to tile `to` runs into a barrier: one
/// on `to`, or across a corner, on either tile beside it.
fn blocked(from: (i32, i32), to: (i32, i32), wall: &BTreeSet<(i32, i32)>) -> bool {
    [to, (to.0, from.1), (from.0, to.1)]
        .iter()
        .any(|tile| wall.contains(tile))
}

/// Whether a car at `from` can go `heading` for a few tiles without
/// running into a barrier.
fn clear(from: (Fx, Fx), heading: u32, wall: &BTreeSet<(i32, i32)>) -> bool {
    let (cos, sin) = unit(heading);
    let mut tile = (from.0.floor(), from.1.floor());
    (1..=10).all(|quarters| {
        let along = Fx::from_bits(quarters << 14);
        let next = (
            from.0.saturating_add(cos.saturating_mul(along)).floor(),
            from.1.saturating_add(sin.saturating_mul(along)).floor(),
        );
        let free = !blocked(tile, next, wall);
        tile = next;
        free
    })
}

/// What a car's driver does this tick: steering -1, 0 or 1, and the
/// speed it aims for. Rivals head for the next waypoint, or as near
/// that way as is clear of barriers.
fn drive(
    car: &Car,
    at: (Fx, Fx),
    keys: u32,
    line: &[(Fx, Fx)],
    wall: &BTreeSet<(i32, i32)>,
    racing: bool,
) -> (i32, Fx) {
    let top = TOP
        .get(usize::try_from(car.driver).unwrap_or(0))
        .copied()
        .unwrap_or(CORNER);
    if !racing || car.place > 0 {
        return (0, Fx::ZERO);
    }
    if car.driver == 0 {
        let steer = i32::from(is_held(keys, 1)).saturating_sub(i32::from(is_held(keys, 0)));
        let goal = if is_held(keys, 2) {
            top
        } else if is_held(keys, 3) {
            REVERSE
        } else {
            Fx::ZERO
        };
        return (steer, goal);
    }
    let target = line
        .get(usize::try_from(car.next).unwrap_or(0))
        .copied()
        .unwrap_or(at);
    let aim = heading_to(target.0.saturating_sub(at.0), target.1.saturating_sub(at.1));
    let way = [0, 15, 1, 14, 2, 13, 3]
        .into_iter()
        .map(|offset| aim.saturating_add(offset) % 16)
        .find(|&heading| clear(at, heading, wall))
        .unwrap_or(aim);
    let (steer, off) = turn(car.heading, way);
    let goal = if car.stuck > 0 {
        REVERSE
    } else if off > 1 {
        CORNER.min(top)
    } else {
        top
    };
    (steer, goal)
}

/// The tiles of the given slots.
fn tiles_of(slots: &[u32], tiles: ColumnRef<'_>) -> Vec<(u32, (i32, i32))> {
    slots
        .iter()
        .filter_map(|&slot| {
            let tile = Tile::read(tiles.get(slot)?);
            Some((slot, (tile.x, tile.y)))
        })
        .collect()
}

/// Whether a car going `heading` at `speed` was moving toward what it
/// ran into on its last move, at `at`: the barrier it bounces off.
fn into(contact: &Contact, at: (Fx, Fx), heading: u32, speed: Fx) -> bool {
    let (cos, sin) = unit(heading);
    let (across, down) = (cos.saturating_mul(speed), sin.saturating_mul(speed));
    let toward = |hit: bool, line: i32, from: Fx, way: Fx| {
        hit && way != Fx::ZERO && (line > from.floor()) == (way > Fx::ZERO)
    };
    toward(contact.side, contact.column, at.0, across)
        || toward(contact.floor || contact.ceiling, contact.row, at.1, down)
}

/// The words of a new car at the start: its middle, standing still.
fn new_car(driver: u32, next: u32, home: (i32, i32)) -> PluginCommand {
    let (x, y) = middle(home);
    let car = Car {
        speed: Fx::ZERO,
        heading: 0,
        wait: 0,
        stuck: 0,
        lap: 0,
        next,
        place: 0,
        driver,
        look: driver.min(3).saturating_mul(8),
    };
    let body = Body {
        x,
        y,
        w: POINT,
        h: POINT,
    };
    let (tile, at) = (Tile::at(home.0, home.1), Position::at(home.0, home.1));
    PluginCommand::Spawn(vec![
        (CAR, car.to_words()),
        (MOTOR, Motor::default().to_words()),
        (TILE_S, tile.to_words()),
        (BODY_S, body.to_words()),
        (VELOCITY_S, Velocity::default().to_words()),
        (CONTACT_S, Contact::default().to_words()),
        (POSITION_S, at.to_words()),
    ])
}

antwika_abi::reads! {
    /// The components `race` reads.
    pub struct RacingReads {
        held: crate::Held,
        ground: crate::Ground,
        wall: crate::Wall,
        waypoint: crate::Waypoint,
        tile: crate::Tile,
        body: crate::Body,
        contact: crate::Contact,
    }
}

antwika_abi::writes! {
    /// The components `race` writes, and those it spawns with.
    pub struct RacingWrites {
        car: crate::Car,
        race: crate::Race,
        lamp: crate::Lamp,
        motor: crate::Motor,
        number: crate::Number,
    }
    spawns {
        tile: crate::Tile,
        body: crate::Body,
        velocity: crate::Velocity,
        contact: crate::Contact,
        position: crate::Position,
    }
}

impl CpuKernel for Racing {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = RacingReads::of(kernel);
        let keys = held(reading.held);
        let (grounds, walls, waypoints) = (reading.ground, reading.wall, reading.waypoint);
        let (tiles, bodies, contacts) = (reading.tile, reading.body, reading.contact);
        let generations = kernel.generations();
        let mut commands = Vec::new();
        let Some(RacingWrites {
            car: cars,
            race: races,
            lamp: lamps,
            motor: motors,
            number: numbers,
            ..
        }) = RacingWrites::of(kernel)
        else {
            return Err(1);
        };
        let Some(state) = races.values.get_mut(..Race::WORDS) else {
            return Ok(());
        };
        let mut race = Race::read(state);
        let set = |placed: Vec<(u32, (i32, i32))>| -> BTreeSet<(i32, i32)> {
            placed.into_iter().map(|(_, at)| at).collect()
        };
        let slow: Vec<u32> = grounds
            .slots
            .iter()
            .copied()
            .filter(|&slot| {
                grounds
                    .get(slot)
                    .is_some_and(|words| Ground::read(words).kind != FINISH)
            })
            .collect();
        let turf = set(tiles_of(&slow, tiles));
        let wall = set(tiles_of(walls.slots, tiles));
        // The racing line, in order.
        let mut line: Vec<(u32, (i32, i32))> = tiles_of(waypoints.slots, tiles)
            .into_iter()
            .filter_map(|(slot, at)| Some((Waypoint::read(waypoints.get(slot)?).order, at)))
            .collect();
        line.sort_unstable();
        let line: Vec<(Fx, Fx)> = line.into_iter().map(|(_, at)| middle(at)).collect();
        let last = u32::try_from(line.len()).unwrap_or(0).saturating_sub(1);

        let mut reset = race.started == 0;
        match race.phase {
            COUNTDOWN => {
                race.timer = race.timer.saturating_add(1);
                if race.timer > LIGHT.saturating_mul(4) {
                    (race.phase, race.timer) = (RACING, 0);
                }
            }
            RACING => race.time = race.time.saturating_add(1),
            _ => {
                race.timer = race.timer.saturating_sub(1);
                reset |= race.timer == 0;
            }
        }
        if reset {
            race = Race {
                started: 1,
                phase: COUNTDOWN,
                timer: 0,
                time: 0,
                finished: 0,
                ..race
            };
            // New cars where the cars started.
            for (slot, value) in cars.entries() {
                let home = tiles.get(slot).map_or((0, 0), |words| {
                    let tile = Tile::read(words);
                    (tile.x, tile.y)
                });
                commands.push(PluginCommand::Despawn(entity(generations, slot)));
                commands.push(new_car(Car::read(value).driver, last, home));
            }
        }
        let racing = race.phase != COUNTDOWN;

        // Each car and where it is; none while new ones take their place.
        let mut all: Vec<(Car, (Fx, Fx))> = Vec::new();
        for (slot, value) in cars.entries().filter(|_| !reset) {
            let mut car = Car::read(value);
            let body = bodies.get(slot).map_or(Body::default(), Body::read);
            let at = (body.x, body.y);
            let contact = contacts.get(slot).map_or(Contact::default(), Contact::read);
            if into(&contact, at, car.heading, car.speed) {
                // Bounce back off the barrier.
                car.speed = car.speed.saturating_neg().saturating_div(Fx::from_int(2));
                if car.driver > 0 {
                    car.stuck = BACK_OFF;
                }
            }
            let (steer, goal) = drive(&car, at, keys, &line, &wall, racing);
            car.wait = car.wait.saturating_sub(1);
            car.stuck = car.stuck.saturating_sub(1);
            if steer != 0 && car.wait == 0 {
                car.heading = car.heading.wrapping_add_signed(steer) % 16;
                car.wait = STEER;
            }
            let grass = turf.contains(&(at.0.floor(), at.1.floor()));
            let by = if goal == Fx::ZERO {
                DRAG
            } else if car.speed > goal {
                BRAKE
            } else {
                ACCEL
            };
            car.speed = toward(car.speed, goal, by);
            if grass && car.speed > GRASS {
                car.speed = car.speed.saturating_sub(GRASS_DRAG).max(GRASS);
            }
            let (cos, sin) = unit(car.heading);
            let motor = Motor {
                goal: cos.saturating_mul(car.speed),
                goal_y: sin.saturating_mul(car.speed),
                accel: GRIP,
                ..Motor::default()
            };
            value_mut(motors, slot)
                .into_iter()
                .for_each(|words| motor.write(words));
            let near = line
                .get(usize::try_from(car.next).unwrap_or(0))
                .is_some_and(|&point| distance(at, point) < NEAR);
            if near && car.place == 0 && racing {
                if car.next == last && car.lap >= race.laps {
                    race.finished = race.finished.saturating_add(1);
                    car.place = race.finished;
                    if car.driver == 0 {
                        (race.phase, race.timer) = (OVER, END);
                    }
                } else if car.next == last {
                    car.lap = car.lap.saturating_add(1);
                }
                car.next = if car.next >= last {
                    0
                } else {
                    car.next.saturating_add(1)
                };
            }
            car.look = car
                .driver
                .min(3)
                .saturating_mul(8)
                .saturating_add(car.heading.saturating_add(1) / 2 % 8);
            car.write(value);
            all.push((car, at));
        }

        // Where each car is in the race: finished cars by place, then by
        // laps and waypoints passed, then by how near the next one is.
        let order = |(car, at): &(Car, (Fx, Fx))| {
            let point = line
                .get(usize::try_from(car.next).unwrap_or(0))
                .copied()
                .unwrap_or_default();
            let passed = i64::from(car.lap)
                .saturating_mul(i64::from(last.saturating_add(1)))
                .saturating_add(i64::from(car.next));
            let finished = car.place > 0;
            (
                finished,
                Reverse(car.place),
                passed,
                Reverse(distance(*at, point)),
            )
        };
        let player = all.iter().find(|(car, _)| car.driver == 0);
        let standing = player.map_or(0, |player| {
            let mine = order(player);
            let ahead = all.iter().filter(|other| order(other) > mine).count();
            u32::try_from(ahead).unwrap_or(0).saturating_add(1)
        });
        let lap = player.map_or(0, |(player, _)| player.lap.clamp(1, race.laps.max(1)));

        for (_, value) in lamps.entries() {
            let mut lamp = Lamp::read(value);
            lamp.lit = match race.phase {
                COUNTDOWN => {
                    u32::from(race.timer > LIGHT.saturating_mul(lamp.index.saturating_add(1)))
                }
                RACING if race.time < LIGHT => 2,
                _ => 0,
            };
            lamp.write(value);
        }
        race.write(state);
        let shown = [race.time / 60, lap, standing];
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

static SCHEMAS: [SchemaEntry; 14] = [
    Held::SCHEMA,
    Ground::SCHEMA,
    Wall::SCHEMA,
    Waypoint::SCHEMA,
    Tile::SCHEMA,
    Body::SCHEMA,
    Contact::SCHEMA,
    Car::SCHEMA,
    Race::SCHEMA,
    Lamp::SCHEMA,
    Motor::SCHEMA,
    Number::SCHEMA,
    Velocity::SCHEMA,
    Position::SCHEMA,
];
static SYSTEMS: [SystemEntry; 1] = [SystemEntry {
    name: FfiStr::new("race"),
    reads: FfiSlice::new(&RacingReads::NAMES),
    writes: FfiSlice::new(&RacingWrites::NAMES),
    spawns: FfiSlice::new(&RacingWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Racing>,
}];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("game_race"),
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
    use std::collections::BTreeMap;
    use std::sync::Arc;

    fn system() -> Arc<dyn System> {
        load_alone(descriptor).unwrap().systems.remove(0)
    }

    #[test]
    fn fails_without_its_written_columns_and_waits_for_a_race() {
        assert!(run_system(system().as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        let mut writes: Vec<_> = empty(&[
            Car::WORDS,
            Race::WORDS,
            Lamp::WORDS,
            Motor::WORDS,
            Number::WORDS,
        ]);
        let reads = [
            column(1, &[]),
            column(1, &[]),
            column(0, &[]),
            column(1, &[]),
            column(Tile::WORDS as u32, &[]),
            column(Body::WORDS as u32, &[]),
            column(Contact::WORDS as u32, &[]),
        ];
        run_system(system().as_ref(), &reads, &mut writes, 0, &BTreeMap::new()).unwrap();
    }

    #[test]
    fn headings_point_the_shorter_way_round() {
        assert_eq!(heading_to(Fx::ONE, Fx::ZERO), 0);
        assert_eq!(heading_to(Fx::ZERO, Fx::ONE), 4);
        assert_eq!(heading_to(Fx::ONE.saturating_neg(), Fx::ZERO), 8);
        assert_eq!(turn(0, 0), (0, 0));
        assert_eq!(turn(14, 1), (1, 3));
        assert_eq!(turn(1, 14), (-1, 3));
        assert_eq!(unit(4), (Fx::ZERO, Fx::ONE));
        assert_eq!(toward(Fx::ONE, Fx::ZERO, Fx::from_int(2)), Fx::ZERO);
    }
}

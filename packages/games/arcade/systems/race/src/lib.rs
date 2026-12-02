//! The race: cars on a top-down track, the player's and three rivals'.
//! After the start lights, cars speed up, steer in 16 directions, slow
//! down on the grass and bounce off the barriers; the rest is tarmac. Rivals steer for the
//! next waypoint of the racing line, ease off in turns, and back off a
//! barrier they run into. A lap counts
//! when a car has passed every waypoint and crossed the finish line;
//! after the race's laps, a car finishes and coasts to a stop. Once the
//! player finishes, the race starts over. Input kinds: 0 and 1 steer left
//! and right, 2 speeds up, 3 brakes and backs up.
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SchemaEntry, SystemEntry};
use antwika_abi::kernel::{CpuKernel, Kernel, run_kernel};
use antwika_abi::{ABI_VERSION, export_plugin};
use antwika_domain::fixed_point::Fx;
use antwika_domain::storage::ColumnRef;
use arcade_components::rules::{held, is_held, show, value_mut};
use arcade_components::{Car, Ground, Held, Lamp, Level, Position, Race, Readout, Wall, Waypoint};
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

/// Where the entities of a column are, those whose value `keep` accepts.
fn tiles(
    column: ColumnRef<'_>,
    keep: impl Fn(&[u32]) -> bool,
    mut at: impl FnMut(u32) -> Option<(i32, i32)>,
) -> BTreeSet<(i32, i32)> {
    column
        .slots
        .iter()
        .zip(0..)
        .filter(|&(_, index)| keep(column.value_at(index).unwrap_or_default()))
        .filter_map(|(&slot, _)| at(slot))
        .collect()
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
        .unwrap_or((car.x, car.y));
    let aim = heading_to(
        target.0.saturating_sub(car.x),
        target.1.saturating_sub(car.y),
    );
    let way = [0, 15, 1, 14, 2, 13, 3]
        .into_iter()
        .map(|offset| aim.saturating_add(offset) % 16)
        .find(|&heading| clear((car.x, car.y), heading, wall))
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

/// `value` moved toward `goal` by at most `by`.
fn toward(value: Fx, goal: Fx, by: Fx) -> Fx {
    if value < goal {
        value.saturating_add(by).min(goal)
    } else {
        value.saturating_sub(by).max(goal)
    }
}

impl CpuKernel for Racing {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let keys = held(kernel.read(0));
        let (grounds, walls, waypoints) = (kernel.read(1), kernel.read(2), kernel.read(3));
        let [cars, races, lamps, levels, positions, readouts] = kernel.writes() else {
            return Err(1);
        };
        let Some(state) = races.values.get_mut(..Race::WORDS) else {
            return Ok(());
        };
        let mut race = Race::read(state);
        let mut at = |slot| {
            value_mut(positions, slot).map(|words| {
                let at = Position::read(words);
                (at.x, at.y)
            })
        };
        let turf = tiles(grounds, |words| Ground::read(words).kind != FINISH, &mut at);
        let wall = tiles(walls, |_| true, &mut at);
        // The racing line, in order.
        let mut line: Vec<(u32, (i32, i32))> = waypoints
            .slots
            .iter()
            .zip(waypoints.values.chunks(Waypoint::WORDS))
            .filter_map(|(&slot, words)| Some((Waypoint::read(words).order, at(slot)?)))
            .collect();
        line.sort_unstable();
        let line: Vec<(Fx, Fx)> = line.into_iter().map(|(_, at)| middle(at)).collect();
        let last = u32::try_from(line.len()).unwrap_or(0).saturating_sub(1);

        let mut reset = race.started == 0;
        if reset {
            for (slot, value) in levels.entries() {
                value_mut(positions, slot).into_iter().for_each(|at| {
                    let at = Position::read(at);
                    Level { x: at.x, y: at.y }.write(value);
                });
            }
        }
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
            let homes: Vec<(u32, (i32, i32))> = levels
                .slots
                .iter()
                .zip(levels.values.chunks(Level::WORDS))
                .map(|(&slot, words)| {
                    let level = Level::read(words);
                    (slot, (level.x, level.y))
                })
                .collect();
            for (slot, value) in cars.entries() {
                let car = Car::read(value);
                let (x, y) = middle(
                    homes
                        .iter()
                        .find(|(home, _)| *home == slot)
                        .map_or((0, 0), |(_, at)| *at),
                );
                Car {
                    x,
                    y,
                    speed: Fx::ZERO,
                    heading: 0,
                    wait: 0,
                    stuck: 0,
                    lap: 0,
                    next: last,
                    place: 0,
                    driver: car.driver,
                    look: 0,
                }
                .write(value);
            }
        }
        let racing = race.phase != COUNTDOWN;

        for (_, value) in cars.entries() {
            let mut car = Car::read(value);
            let (steer, goal) = drive(&car, keys, &line, &wall, racing);
            car.wait = car.wait.saturating_sub(1);
            car.stuck = car.stuck.saturating_sub(1);
            if steer != 0 && car.wait == 0 {
                car.heading = car.heading.wrapping_add_signed(steer) % 16;
                car.wait = STEER;
            }
            let grass = turf.contains(&(car.x.floor(), car.y.floor()));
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
            let ahead = (
                car.x.saturating_add(cos.saturating_mul(car.speed)),
                car.y.saturating_add(sin.saturating_mul(car.speed)),
            );
            let (from, to) = (
                (car.x.floor(), car.y.floor()),
                (ahead.0.floor(), ahead.1.floor()),
            );
            if blocked(from, to, &wall) {
                // Bounce back off the barrier.
                car.speed = car.speed.saturating_neg().saturating_div(Fx::from_int(2));
                if car.driver > 0 {
                    car.stuck = BACK_OFF;
                }
            } else {
                (car.x, car.y) = ahead;
            }
            let near = line
                .get(usize::try_from(car.next).unwrap_or(0))
                .is_some_and(|&point| distance((car.x, car.y), point) < NEAR);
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
        }

        // Where each car is in the race: finished cars by place, then by
        // laps and waypoints passed, then by how near the next one is.
        let all: Vec<Car> = cars.entries().map(|(_, value)| Car::read(value)).collect();
        let order = |car: &Car| {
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
                Reverse(distance((car.x, car.y), point)),
            )
        };
        let player = all.iter().find(|car| car.driver == 0);
        let standing = player.map_or(0, |player| {
            let mine = order(player);
            let ahead = all.iter().filter(|other| order(other) > mine).count();
            u32::try_from(ahead).unwrap_or(0).saturating_add(1)
        });
        let lap = player.map_or(0, |player| player.lap.clamp(1, race.laps.max(1)));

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
        for (slot, value) in cars.entries() {
            let car = Car::read(value);
            value_mut(positions, slot).into_iter().for_each(|words| {
                Position {
                    x: car.x.floor(),
                    y: car.y.floor(),
                }
                .write(words);
            });
        }
        let shown = [
            u64::from(race.time / 60),
            u64::from(lap),
            u64::from(standing),
        ];
        show(
            readouts,
            |slot| value_mut(positions, slot).map(|words| Position::read(words).x),
            |source| {
                shown
                    .get(usize::try_from(source).unwrap_or(usize::MAX))
                    .copied()
                    .unwrap_or(0)
            },
        );
        Ok(())
    }
}

static READS: [FfiStr; 4] = [
    FfiStr::new(Held::NAME),
    FfiStr::new(Ground::NAME),
    FfiStr::new(Wall::NAME),
    FfiStr::new(Waypoint::NAME),
];
static WRITES: [FfiStr; 6] = [
    FfiStr::new(Car::NAME),
    FfiStr::new(Race::NAME),
    FfiStr::new(Lamp::NAME),
    FfiStr::new(Level::NAME),
    FfiStr::new(Position::NAME),
    FfiStr::new(Readout::NAME),
];
static SCHEMAS: [SchemaEntry; 10] = [
    Held::SCHEMA,
    Ground::SCHEMA,
    Wall::SCHEMA,
    Waypoint::SCHEMA,
    Car::SCHEMA,
    Race::SCHEMA,
    Lamp::SCHEMA,
    Level::SCHEMA,
    Position::SCHEMA,
    Readout::SCHEMA,
];
static SYSTEMS: [SystemEntry; 1] = [SystemEntry {
    name: FfiStr::new("race"),
    reads: FfiSlice::new(&READS),
    writes: FfiSlice::new(&WRITES),
    wgsl: FfiStr::EMPTY,
    cpu: run_kernel::<Racing>,
}];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("arcade_race"),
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
    fn fails_without_its_written_columns_and_waits_for_a_race() {
        assert!(run_system(system().as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        let mut writes: Vec<_> = [
            Car::WORDS,
            Race::WORDS,
            Lamp::WORDS,
            Level::WORDS,
            Position::WORDS,
            Readout::WORDS,
        ]
        .iter()
        .map(|&words| column(words as u32, &[]))
        .collect();
        let reads = [
            column(1, &[]),
            column(1, &[]),
            column(0, &[]),
            column(1, &[]),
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

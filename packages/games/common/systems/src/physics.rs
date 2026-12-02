//! Bodies moving and stopping against solid tiles.

use antwika_abi::kernel::{CpuKernel, Kernel};
use antwika_domain::fixed_point::Fx;
use common_components::rules::{toward, value_mut};
use common_components::{Body, Contact, Gravity, Motor, Tile, Velocity};
use std::collections::BTreeSet;
use std::ops::RangeInclusive;

/// The physics kernel.
pub struct Physics;

const EPSILON: Fx = Fx::from_bits(1);

/// The tiles a span from `from`, `size` long, covers.
#[must_use]
pub fn span(from: Fx, size: Fx) -> RangeInclusive<i32> {
    from.floor()..=from.saturating_add(size).saturating_sub(EPSILON).floor()
}

/// Moves `at` by `speed` along one axis, stopping it against the first
/// line of tiles `blocked` says is solid; returns that line.
pub fn advance(
    at: &mut Fx,
    speed: &mut Fx,
    size: Fx,
    blocked: impl Fn(i32) -> bool,
) -> Option<i32> {
    *at = at.saturating_add(*speed);
    let ahead = *speed > Fx::ZERO;
    let line = if ahead {
        at.saturating_add(size).saturating_sub(EPSILON).floor()
    } else {
        at.floor()
    };
    if *speed == Fx::ZERO || !blocked(line) {
        return None;
    }
    *at = if ahead {
        Fx::from_int(line).saturating_sub(size)
    } else {
        Fx::from_int(line.saturating_add(1))
    };
    *speed = Fx::ZERO;
    Some(line)
}

/// One tick of a body: its motor and gravity change its velocity, then
/// it moves across and up or down, stopping at solid tiles.
fn step(
    body: &mut Body,
    velocity: &mut Velocity,
    motor: &Motor,
    gravity: Option<Gravity>,
    floor: bool,
    solid: impl Fn(i32, i32) -> bool,
) -> Contact {
    // A merged motor nobody drove asks for nothing.
    velocity.vx = toward(velocity.vx, motor.goal, motor.accel.max(Fx::ZERO));
    if motor.jump > Fx::ZERO && floor {
        velocity.vy = motor.jump.saturating_neg();
    }
    if motor.launch > Fx::ZERO {
        velocity.vy = motor.launch.saturating_neg();
    }
    if motor.cut > Fx::ZERO {
        velocity.vy = velocity.vy.max(motor.cut.saturating_neg());
    }
    gravity.into_iter().for_each(|gravity| {
        velocity.vy = velocity.vy.saturating_add(gravity.pull).min(gravity.max);
    });
    let (y, h) = (body.y, body.h);
    let side = advance(&mut body.x, &mut velocity.vx, body.w, |column| {
        span(y, h).any(|row| solid(column, row))
    })
    .is_some();
    let (x, w, falling) = (body.x, body.w, velocity.vy > Fx::ZERO);
    let stop = advance(&mut body.y, &mut velocity.vy, body.h, |row| {
        span(x, w).any(|column| solid(column, row))
    });
    Contact {
        side,
        floor: falling && stop.is_some(),
        ceiling: !falling && stop.is_some(),
        row: stop.unwrap_or(0),
    }
}

impl CpuKernel for Physics {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let (motors, gravities, solids, tiles) = (
            kernel.read(0),
            kernel.read(1),
            kernel.read(2),
            kernel.read(3),
        );
        let solid: BTreeSet<(i32, i32)> = solids
            .slots
            .iter()
            .filter_map(|&slot| tiles.get(slot))
            .map(|words| {
                let tile = Tile::read(words);
                (tile.x, tile.y)
            })
            .collect();
        let [bodies, velocities, contacts] = kernel.writes() else {
            return Err(1);
        };
        for (slot, value) in bodies.entries() {
            let mut body = Body::read(value);
            let (Some(velocity_words), Some(contact_words)) =
                (value_mut(velocities, slot), value_mut(contacts, slot))
            else {
                continue;
            };
            let mut velocity = Velocity::read(velocity_words);
            let motor = motors.get(slot).map_or(Motor::default(), Motor::read);
            let gravity = gravities.get(slot).map(Gravity::read);
            let floor = Contact::read(contact_words).floor;
            let contact = step(&mut body, &mut velocity, &motor, gravity, floor, |x, y| {
                solid.contains(&(x, y))
            });
            body.write(value);
            velocity.write(velocity_words);
            contact.write(contact_words);
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use crate::testing::system;
    use antwika_test_kit::{column, run_system};
    use common_components::Solid;
    use std::collections::BTreeMap;

    const HALF: Fx = Fx::from_bits(1 << 15);

    #[test]
    fn bodies_stop_at_tiles_on_every_side() {
        let wall = |x: i32, _: i32| x == 3;
        let mut body = Body {
            x: Fx::from_int(2),
            y: Fx::ZERO,
            w: HALF,
            h: HALF,
        };
        let mut velocity = Velocity::default();
        let push = |goal| Motor {
            goal,
            accel: Fx::ONE,
            ..Motor::default()
        };
        assert!(step(&mut body, &mut velocity, &push(Fx::ONE), None, false, wall).side);
        assert_eq!(body.x, Fx::from_int(3).saturating_sub(HALF));
        body.x = Fx::from_int(4);
        let back = HALF.saturating_neg();
        assert!(step(&mut body, &mut velocity, &push(back), None, false, wall).side);
        assert_eq!(body.x, Fx::from_int(4));
        let ceiling = |_: i32, y: i32| y == 0;
        body.y = Fx::from_int(1);
        let launch = Motor {
            launch: HALF,
            ..Motor::default()
        };
        let hit = step(&mut body, &mut velocity, &launch, None, false, ceiling);
        assert!(hit.ceiling && !hit.floor && hit.row == 0);
    }

    #[test]
    fn motors_jump_from_the_floor_and_gravity_pulls_down_to_it() {
        let system = system("physics");
        assert!(run_system(system.as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        let gravity = Gravity {
            pull: Fx::from_bits(1 << 14),
            max: HALF,
        }
        .to_words();
        let jump = Motor {
            jump: HALF,
            cut: Fx::from_bits(1 << 14),
            ..Motor::default()
        }
        .to_words();
        let body = |y| {
            Body {
                x: Fx::ZERO,
                y: Fx::from_int(y),
                w: Fx::ONE,
                h: Fx::ONE,
            }
            .to_words()
        };
        let still = Velocity::default().to_words();
        let on_floor = Contact {
            floor: true,
            ..Contact::default()
        }
        .to_words();
        // A floor tile at (0, 3). Body 0 stands on it and jumps, its jump
        // cut short; 1 falls onto it; 2 has no velocity.
        let reads = [
            column(Motor::WORDS as u32, &[(0, &jump)]),
            column(Gravity::WORDS as u32, &[(0, &gravity), (1, &gravity)]),
            column(Solid::WORDS as u32, &[(9, &[])]),
            column(Tile::WORDS as u32, &[(9, &Tile { x: 0, y: 3 }.to_words())]),
        ];
        let mut writes = [
            column(
                Body::WORDS as u32,
                &[(0, &body(2)), (1, &body(2)), (2, &body(0))],
            ),
            column(Velocity::WORDS as u32, &[(0, &still), (1, &still)]),
            column(Contact::WORDS as u32, &[(0, &on_floor), (1, &on_floor)]),
        ];
        run_system(system.as_ref(), &reads, &mut writes, 10, &BTreeMap::new()).unwrap();
        let velocity = |slot| Velocity::read(writes[1].get(slot).unwrap()).vy;
        assert_eq!(velocity(0), Fx::ZERO, "cut to a quarter up, a quarter down");
        assert_eq!(velocity(1), Fx::ZERO, "stopped by the floor");
        assert!(Contact::read(writes[2].get(1).unwrap()).floor);
    }
}

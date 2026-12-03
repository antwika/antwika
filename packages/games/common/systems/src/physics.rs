//! Bodies moving and stopping against solid tiles.

use antwika_abi::kernel::{CpuKernel, Kernel};
use antwika_domain::fixed_point::Fx;
use common_components::grid::covered;
use common_components::rules::{toward, value_mut};
use common_components::{Body, Contact, Gravity, Kick, Motor, Velocity};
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

/// What acts on a body this tick.
#[derive(Clone, Copy, Debug, Default)]
struct Forces {
    motor: Motor,
    kick: Kick,
    gravity: Option<Gravity>,
    bouncy: bool,
    /// Whether it stood on something last tick.
    floor: bool,
}

/// One tick of a body: its motor, kicks and gravity change its
/// velocity, then it moves across and up or down, stopping at solid
/// tiles, or bouncing off them.
fn step(
    body: &mut Body,
    velocity: &mut Velocity,
    forces: &Forces,
    solid: impl Fn(i32, i32) -> bool,
) -> Contact {
    let motor = &forces.motor;
    // A merged motor nobody drove asks for nothing.
    let accel = motor.accel.max(Fx::ZERO);
    velocity.vx = toward(velocity.vx, motor.goal, accel);
    if forces.gravity.is_none() {
        velocity.vy = toward(velocity.vy, motor.goal_y, accel);
    }
    if motor.jump > Fx::ZERO && forces.floor {
        velocity.vy = motor.jump.saturating_neg();
    }
    if motor.launch > Fx::ZERO {
        velocity.vy = motor.launch.saturating_neg();
    }
    if motor.cut > Fx::ZERO {
        velocity.vy = velocity.vy.max(motor.cut.saturating_neg());
    }
    velocity.vx = velocity.vx.saturating_add(forces.kick.x);
    velocity.vy = velocity.vy.saturating_add(forces.kick.y);
    forces.gravity.into_iter().for_each(|gravity| {
        velocity.vy = velocity.vy.saturating_add(gravity.pull).min(gravity.max);
    });
    let (y, h, across) = (body.y, body.h, velocity.vx);
    let side = advance(&mut body.x, &mut velocity.vx, body.w, |column| {
        span(y, h).any(|row| solid(column, row))
    });
    let (x, w, down) = (body.x, body.w, velocity.vy);
    let stop = advance(&mut body.y, &mut velocity.vy, body.h, |row| {
        span(x, w).any(|column| solid(column, row))
    });
    // A bouncy body turns back the way it came.
    if forces.bouncy {
        if side.is_some() {
            velocity.vx = across.saturating_neg();
        }
        if stop.is_some() {
            velocity.vy = down.saturating_neg();
        }
    }
    Contact {
        side: side.is_some(),
        column: side.unwrap_or(0),
        floor: down > Fx::ZERO && stop.is_some(),
        ceiling: down <= Fx::ZERO && stop.is_some(),
        row: stop.unwrap_or(0),
    }
}

antwika_abi::reads! {
    /// The components `physics` reads.
    pub struct PhysicsReads {
        motor: crate::Motor,
        gravity: crate::Gravity,
        solid: crate::Solid,
        tile: crate::Tile,
        size: crate::Size,
        bouncy: crate::Bouncy,
        kick: crate::Kick,
    }
}

antwika_abi::writes! {
    /// The components `physics` writes.
    pub struct PhysicsWrites {
        body: crate::Body,
        velocity: crate::Velocity,
        contact: crate::Contact,
    }
}

impl CpuKernel for Physics {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = PhysicsReads::of(kernel);
        let (motors, gravities, solids, tiles) =
            (reading.motor, reading.gravity, reading.solid, reading.tile);
        let (sizes, bouncies, kicks) = (reading.size, reading.bouncy, reading.kick);
        let solid: BTreeSet<(i32, i32)> = covered(solids.slots, tiles, sizes).into_iter().collect();
        let Some(PhysicsWrites {
            body: bodies,
            velocity: velocities,
            contact: contacts,
            ..
        }) = PhysicsWrites::of(kernel)
        else {
            return Err(1);
        };
        for (slot, value) in bodies.entries() {
            let mut body = Body::read(value);
            let Some(velocity_words) = value_mut(velocities, slot) else {
                continue;
            };
            // A body without a Contact passes through solid tiles.
            let contact_words = value_mut(contacts, slot);
            let collides = contact_words.is_some();
            let mut velocity = Velocity::read(velocity_words);
            let forces = Forces {
                motor: motors.get(slot).map_or(Motor::default(), Motor::read),
                kick: kicks.get(slot).map_or(Kick::default(), Kick::read),
                gravity: gravities.get(slot).map(Gravity::read),
                bouncy: bouncies.get(slot).is_some(),
                floor: contact_words
                    .as_deref()
                    .is_some_and(|words| Contact::read(words).floor),
            };
            let contact = step(&mut body, &mut velocity, &forces, |x, y| {
                collides && solid.contains(&(x, y))
            });
            body.write(value);
            velocity.write(velocity_words);
            contact_words
                .into_iter()
                .for_each(|words| contact.write(words));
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
    use common_components::{Solid, Tile};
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
        let push = |goal| Forces {
            motor: Motor {
                goal,
                accel: Fx::ONE,
                ..Motor::default()
            },
            ..Forces::default()
        };
        let hit = step(&mut body, &mut velocity, &push(Fx::ONE), wall);
        assert!(hit.side && hit.column == 3);
        assert_eq!(body.x, Fx::from_int(3).saturating_sub(HALF));
        body.x = Fx::from_int(4);
        let back = HALF.saturating_neg();
        assert!(step(&mut body, &mut velocity, &push(back), wall).side);
        assert_eq!(body.x, Fx::from_int(4));
        let ceiling = |_: i32, y: i32| y == 0;
        body.y = Fx::from_int(1);
        let launch = Forces {
            motor: Motor {
                launch: HALF,
                ..Motor::default()
            },
            ..Forces::default()
        };
        let hit = step(&mut body, &mut velocity, &launch, ceiling);
        assert!(hit.ceiling && !hit.floor && hit.row == 0);
    }

    #[test]
    fn bouncy_bodies_turn_back_and_kicks_and_steering_add_speed() {
        let open = |_: i32, _: i32| false;
        let wall = |x: i32, y: i32| x == 3 || y == 3;
        let mut body = Body {
            x: Fx::from_int(2),
            y: Fx::from_int(2),
            w: HALF,
            h: HALF,
        };
        let mut velocity = Velocity {
            vx: Fx::ONE,
            vy: Fx::ONE,
        };
        let bounce = Forces {
            bouncy: true,
            ..Forces::default()
        };
        let hit = step(&mut body, &mut velocity, &bounce, wall);
        assert!(hit.side && hit.floor);
        assert_eq!(
            (velocity.vx, velocity.vy),
            (Fx::ONE.saturating_neg(), Fx::ONE.saturating_neg())
        );
        let kick = Forces {
            kick: Kick {
                x: Fx::ONE,
                y: Fx::ONE,
            },
            ..Forces::default()
        };
        step(&mut body, &mut velocity, &kick, open);
        assert_eq!((velocity.vx, velocity.vy), (Fx::ZERO, Fx::ZERO));
        let steer = Forces {
            motor: Motor {
                goal_y: HALF,
                accel: Fx::ONE,
                ..Motor::default()
            },
            ..Forces::default()
        };
        step(&mut body, &mut velocity, &steer, open);
        assert_eq!(velocity.vy, HALF, "steered down: nothing pulls it");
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
        // cut short; 1 falls onto it; 2 has no velocity; 3, without a
        // Contact, falls through it.
        let reads = [
            column(Motor::WORDS as u32, &[(0, &jump)]),
            column(
                Gravity::WORDS as u32,
                &[(0, &gravity), (1, &gravity), (3, &gravity)],
            ),
            column(Solid::WORDS as u32, &[(9, &[])]),
            column(Tile::WORDS as u32, &[(9, &Tile::at(0, 3).to_words())]),
            column(2, &[]),
            column(0, &[]),
            column(2, &[]),
        ];
        let mut writes = [
            column(
                Body::WORDS as u32,
                &[(0, &body(2)), (1, &body(2)), (2, &body(0)), (3, &body(2))],
            ),
            column(
                Velocity::WORDS as u32,
                &[(0, &still), (1, &still), (3, &still)],
            ),
            column(Contact::WORDS as u32, &[(0, &on_floor), (1, &on_floor)]),
        ];
        run_system(system.as_ref(), &reads, &mut writes, 10, &BTreeMap::new()).unwrap();
        let velocity = |slot| Velocity::read(writes[1].get(slot).unwrap()).vy;
        assert_eq!(velocity(0), Fx::ZERO, "cut to a quarter up, a quarter down");
        assert_eq!(velocity(1), Fx::ZERO, "stopped by the floor");
        assert!(Contact::read(writes[2].get(1).unwrap()).floor);
        assert_eq!(velocity(3), Fx::from_bits(1 << 14), "nothing stopped it");
    }
}

//! The hero, driven from the keys.

use super::{CLEARED, HURT, PLAYING, halt, phase};
use crate::components::Hero;
use antwika_abi::kernel::{CpuKernel, Kernel};
use antwika_domain::fixed_point::Fx;
use common_components::rules::{held, is_held, value_mut};
use common_components::{Contact, Motor, Velocity};

/// The hero kernel.
pub struct Drive;

const ACCEL: Fx = Fx::from_bits(819);
const FRICTION: Fx = Fx::from_bits(1311);
const MAX_RUN: Fx = Fx::from_bits(9830);
const JUMP: Fx = Fx::from_bits(27525);
/// A jump let go of early rises no faster than this.
const CUT: Fx = Fx::from_bits(7864);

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
        goal_y: Fx::ZERO,
    }
}

antwika_abi::reads! {
    /// The components `hero` reads.
    pub struct DriveReads {
        held: crate::Held,
        contact: crate::Contact,
        velocity: crate::Velocity,
        platformer: crate::Platformer,
    }
}

antwika_abi::writes! {
    /// The components `hero` writes.
    pub struct DriveWrites {
        hero: crate::Hero,
        motor: crate::Motor,
    }
}

impl CpuKernel for Drive {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = DriveReads::of(kernel);
        let keys = held(reading.held);
        let (contacts, velocities) = (reading.contact, reading.velocity);
        let phase = phase(reading.platformer);
        let tick = kernel.tick();
        let Some(DriveWrites {
            hero: heroes,
            motor: motors,
            ..
        }) = DriveWrites::of(kernel)
        else {
            return Err(1);
        };
        for (slot, value) in heroes.entries() {
            let mut hero = Hero::read(value);
            let motor = if phase == PLAYING {
                drive(&mut hero, keys)
            } else {
                halt()
            };
            value_mut(motors, slot)
                .into_iter()
                .for_each(|words| motor.write(words));
            let floor = contacts
                .get(slot)
                .is_none_or(|words| Contact::read(words).floor);
            let moving = velocities
                .get(slot)
                .is_some_and(|words| Velocity::read(words).vx != Fx::ZERO);
            hero.pose = match phase {
                HURT => 6,
                CLEARED => 7,
                _ if !floor => hero.facing.saturating_add(4),
                _ if moving && (tick / 8) % 2 == 1 => hero.facing.saturating_add(2),
                _ => hero.facing,
            };
            hero.write(value);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::runs_empty;

    #[test]
    fn keys_drive_the_hero() {
        runs_empty("hero", 4, &[Hero::WORDS, Motor::WORDS]);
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
    }
}

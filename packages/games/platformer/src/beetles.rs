//! The beetles: walking, turning, stomped, hurting.

use super::{BOTTOM, EPSILON, HALF, Mover, PLAYING, halt, overlap, phase, tiles_of};
use crate::components::{Crawler, Hurt};
use antwika_abi::command_words::PluginCommand;
use antwika_abi::kernel::{CpuKernel, Kernel};
use antwika_domain::fixed_point::Fx;
use common_components::rules::{entity, value_mut};
use common_components::{Motor, View};
use std::collections::BTreeSet;

/// The beetles kernel. Settings: the `view`'s width in tiles, past which
/// beetles sleep.
pub struct Beetles;

/// Beetle states.
const ASLEEP: u32 = 0;
const WALKING: u32 = 1;
const SQUASHED: u32 = 2;
/// Ticks a squashed beetle stays.
const SQUASH_TICKS: u32 = 30;
const CRAWL: Fx = Fx::from_bits(2294);
const BOUNCE: Fx = Fx::from_bits(19661);

antwika_abi::reads! {
    /// The components `beetles` reads.
    pub struct BeetlesReads {
        body: crate::Body,
        contact: crate::Contact,
        velocity: crate::Velocity,
        tile: crate::Tile,
        solid: crate::Solid,
        view: crate::View,
        platformer: crate::Platformer,
        hero: crate::Hero,
    }
}

antwika_abi::writes! {
    /// The components `beetles` writes.
    pub struct BeetlesWrites {
        crawler: crate::Crawler,
        motor: crate::Motor,
        hurt: crate::Hurt,
    }
}

impl CpuKernel for Beetles {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = BeetlesReads::of(kernel);
        let view_width = i32::try_from(kernel.setting("view", 32)).unwrap_or(32);
        let (bodies, contacts, velocities) = (reading.body, reading.contact, reading.velocity);
        let (tiles, solids) = (reading.tile, reading.solid);
        let view = kernel
            .read(5)
            .value_at(0)
            .map_or(View::default(), View::read);
        let playing = phase(reading.platformer) == PLAYING;
        let hero_slot = reading.hero.slots.first().copied().unwrap_or(u32::MAX);
        let generations = kernel.generations();
        let tick = kernel.tick();
        let mover = |slot| Mover::of(slot, bodies, velocities, contacts).unwrap_or_default();
        let solid: BTreeSet<(i32, i32)> = tiles_of(solids.slots, tiles)
            .into_iter()
            .map(|(_, tile)| tile)
            .collect();
        let hero = mover(hero_slot);
        let Some(BeetlesWrites {
            crawler: crawlers,
            motor: motors,
            hurt: hurts,
            ..
        }) = BeetlesWrites::of(kernel)
        else {
            return Err(1);
        };
        let mut commands = Vec::new();
        let mut bounce = false;
        let mut hit = false;
        for (slot, value) in crawlers.entries() {
            let mut crawler = Crawler::read(value);
            let beetle = mover(slot);
            let mut motor = halt();
            match crawler.state {
                _ if !playing => {}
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
                    let ledge = beetle.contact.floor && !solid.contains(&(ahead, below));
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
                        commands.push(PluginCommand::Despawn(entity(generations, slot)));
                    } else if overlap(&hero.body, &beetle.body) {
                        // From above while falling: a stomp.
                        let was = hero
                            .body
                            .y
                            .saturating_add(hero.body.h)
                            .saturating_sub(hero.velocity.vy);
                        if hero.velocity.vy > Fx::ZERO && was <= beetle.body.y.saturating_add(HALF)
                        {
                            crawler.state = SQUASHED;
                            crawler.timer = SQUASH_TICKS;
                            bounce = true;
                        } else {
                            hit = true;
                        }
                    }
                }
                SQUASHED => {
                    crawler.timer = crawler.timer.saturating_sub(1);
                    if crawler.timer == 0 {
                        commands.push(PluginCommand::Despawn(entity(generations, slot)));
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
            value_mut(motors, slot)
                .into_iter()
                .for_each(|words| motor.write(words));
        }
        // A stomp bounces the hero, through its motor too (D-71).
        if bounce {
            value_mut(motors, hero_slot).into_iter().for_each(|words| {
                let mut motor = Motor::read(words);
                motor.launch = BOUNCE;
                motor.write(words);
            });
        }
        value_mut(hurts, hero_slot)
            .into_iter()
            .for_each(|words| Hurt { hit }.write(words));
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::runs_empty;

    #[test]
    fn runs_without_beetles_or_a_hero() {
        runs_empty("beetles", 8, &[Crawler::WORDS, Motor::WORDS, Hurt::WORDS]);
    }
}

//! The rules: coins, crates, the goal, falling, lives and the score.

use super::{BOTTOM, CLEARED, HURT, PLAYING, overlap, span, tile_body, tiles_of};
use crate::components::{Block, Coin, Crawler, Hero, Hurt, Platformer, Start};
use antwika_abi::command_words::PluginCommand;
use antwika_abi::kernel::{CpuKernel, Kernel};
use antwika_domain::fixed_point::Fx;
use common_components::rules::{entity, split, value_mut};
use common_components::{Body, Contact, Gravity, Hide, Motor, Number, Position, Tile, Velocity};
use std::collections::BTreeMap;

/// The play kernel.
pub struct Play;

/// Block kinds that change.
const CRATE: u32 = 3;
const SPENT: u32 = 4;
/// What starts where.
const HERO: u32 = 0;
const LIVES: u32 = 3;
/// Ticks hurt and cheering.
const HURT_TICKS: u32 = 60;
const CLEAR_TICKS: u32 = 120;
const GRAVITY: Fx = Fx::from_bits(1573);
const MAX_FALL: Fx = Fx::from_bits(29491);
const HERO_SIZE: (Fx, Fx) = (Fx::from_bits(49152), Fx::from_bits(61440));
const CRAWLER_SIZE: (Fx, Fx) = (Fx::from_bits(57344), Fx::from_bits(49152));

/// The components `play` makes the hero and beetles with, by their
/// place after its five writes.
const HERO_S: u32 = PlayWrites::hero;
const CRAWLER_S: u32 = PlayWrites::crawler;
const MOTOR_S: u32 = PlayWrites::motor;
const BODY_S: u32 = PlayWrites::body;
const VELOCITY_S: u32 = PlayWrites::velocity;
const CONTACT_S: u32 = PlayWrites::contact;
const GRAVITY_S: u32 = PlayWrites::gravity;
const POSITION_S: u32 = PlayWrites::position;
const SCROLLS_S: u32 = PlayWrites::scrolls;
const FOLLOW_S: u32 = PlayWrites::follow;
const HURT_S: u32 = PlayWrites::hurt;

/// What makes a body that moves: standing on the floor of `tile`.
fn mover(tile: (i32, i32), (w, h): (Fx, Fx)) -> Vec<(u32, Vec<u32>)> {
    let body = Body {
        x: Fx::from_int(tile.0),
        y: Fx::from_int(tile.1.saturating_add(1)).saturating_sub(h),
        w,
        h,
    };
    let gravity = Gravity {
        pull: GRAVITY,
        max: MAX_FALL,
    };
    let at = Position::at(tile.0, tile.1);
    vec![
        (MOTOR_S, Motor::default().to_words()),
        (BODY_S, body.to_words()),
        (VELOCITY_S, Velocity::default().to_words()),
        (CONTACT_S, Contact::default().to_words()),
        (GRAVITY_S, gravity.to_words()),
        (POSITION_S, at.to_words()),
        (SCROLLS_S, vec![]),
    ]
}

antwika_abi::reads! {
    /// The components `play` reads.
    pub struct PlayReads {
        body: crate::Body,
        contact: crate::Contact,
        tile: crate::Tile,
        solid: crate::Solid,
        goal: crate::Goal,
        start: crate::Start,
        hurt: crate::Hurt,
        hero: crate::Hero,
        crawler: crate::Crawler,
    }
}

antwika_abi::writes! {
    /// The components `play` writes, and those it spawns with.
    pub struct PlayWrites {
        coin: crate::Coin,
        block: crate::Block,
        hide: crate::Hide,
        platformer: crate::Platformer,
        number: crate::Number,
    }
    spawns {
        hero: crate::Hero,
        crawler: crate::Crawler,
        motor: crate::Motor,
        body: crate::Body,
        velocity: crate::Velocity,
        contact: crate::Contact,
        gravity: crate::Gravity,
        position: crate::Position,
        scrolls: crate::Scrolls,
        follow: crate::Follow,
        hurt: crate::Hurt,
    }
}

impl CpuKernel for Play {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = PlayReads::of(kernel);
        let (bodies, contacts, tiles) = (reading.body, reading.contact, reading.tile);
        let (solids, goals, starts) = (reading.solid, reading.goal, reading.start);
        let (hurts, heroes, crawlers) = (reading.hurt, reading.hero, reading.crawler);
        let generations = kernel.generations();
        let solid: BTreeMap<(i32, i32), u32> = tiles_of(solids.slots, tiles)
            .into_iter()
            .map(|(slot, tile)| (tile, slot))
            .collect();
        let goal_tiles: Vec<(i32, i32)> = tiles_of(goals.slots, tiles)
            .into_iter()
            .map(|(_, tile)| tile)
            .collect();
        let start_tiles: Vec<(u32, (i32, i32))> = tiles_of(starts.slots, tiles)
            .into_iter()
            .map(|(slot, tile)| (starts.get(slot).map_or(HERO, |w| Start::read(w).kind), tile))
            .collect();
        let hero_slot = heroes.slots.first().copied().unwrap_or(u32::MAX);
        // Without a hero, a body that is nowhere and touches nothing.
        let body = bodies.get(hero_slot).map(Body::read).unwrap_or_default();
        let contact = contacts
            .get(hero_slot)
            .map(Contact::read)
            .unwrap_or_default();
        let hit = hurts
            .get(hero_slot)
            .is_some_and(|words| Hurt::read(words).hit);
        let Some(PlayWrites {
            coin: coins,
            block: blocks,
            hide: hides,
            platformer: games,
            number: numbers,
            ..
        }) = PlayWrites::of(kernel)
        else {
            return Err(1);
        };
        let Some(state) = games.values.get_mut(..Platformer::WORDS) else {
            return Ok(());
        };
        let mut game = Platformer::read(state);
        let mut commands = Vec::new();
        let mut reset = game.started == 0;
        if reset {
            game = Platformer {
                started: 1,
                lives: LIVES,
                ..game
            };
        }

        if game.phase == PLAYING && !reset {
            let body = &body;
            // Crates hit from below give up their coin.
            if contact.ceiling {
                for column in span(body.x, body.w) {
                    let words = solid
                        .get(&(column, contact.row))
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
            for (slot, value) in coins.entries() {
                let mut coin = Coin::read(value);
                let tile = tiles.get(slot).map(Tile::read).unwrap_or_default();
                if coin.taken == 0 && overlap(body, &tile_body((tile.x, tile.y))) {
                    coin.taken = 1;
                    game.coins = game.coins.saturating_add(1);
                    coin.write(value);
                    value_mut(hides, slot)
                        .into_iter()
                        .for_each(|words| Hide { hidden: true }.write(words));
                }
            }
            if goal_tiles
                .iter()
                .any(|&tile| overlap(body, &tile_body(tile)))
            {
                (game.phase, game.timer) = (CLEARED, CLEAR_TICKS);
            }
            if hit || body.y > Fx::from_int(BOTTOM) {
                (game.phase, game.timer) = (HURT, HURT_TICKS);
            }
        } else if !reset {
            // Hurt or cheering, then the level starts over.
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
                    let hero = Hero {
                        jumping: 1,
                        ..Hero::default()
                    };
                    parts.extend([
                        (HERO_S, hero.to_words()),
                        (FOLLOW_S, vec![]),
                        (HURT_S, Hurt::default().to_words()),
                    ]);
                    parts
                } else {
                    let mut parts = mover(tile, CRAWLER_SIZE);
                    parts.push((CRAWLER_S, Crawler::default().to_words()));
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::runs_empty;

    #[test]
    fn waits_for_a_game() {
        runs_empty(
            "play",
            9,
            &[
                Coin::WORDS,
                Block::WORDS,
                Hide::WORDS,
                Platformer::WORDS,
                Number::WORDS,
            ],
        );
    }
}

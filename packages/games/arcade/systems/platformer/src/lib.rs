//! The platformer: a hero runs and jumps through a level wider than the
//! view, which scrolls to keep the hero in sight. Coins and crates with a
//! coin in them are there for the taking; beetles walk the level and
//! hurt the hero unless stomped from above; falling off the level hurts
//! too. A hurt hero loses a life and the level starts over; with no lives
//! left, so does the game. Touching the goal clears the level, which
//! starts over with the coins kept. Every entity with a `Level` scrolls:
//! the system writes where the view shows it (D-65). Input kinds: 0 left,
//! 1 right, 2 jump. Settings: the `view`'s width in tiles.
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SchemaEntry, SystemEntry};
use antwika_abi::kernel::{CpuKernel, Kernel, run_kernel};
use antwika_abi::{ABI_VERSION, export_plugin};
use antwika_domain::fixed_point::Fx;
use arcade_components::rules::{held, is_held, show, value_mut};
use arcade_components::{
    Block, Coin, Crawler, Goal, Held, Hero, Level, Platformer, Position, Readout,
};
use std::collections::BTreeMap;
use std::ops::RangeInclusive;

/// The platformer kernel.
pub struct Platform;

/// Phases.
const PLAYING: u32 = 0;
const HURT: u32 = 1;
const CLEARED: u32 = 2;
/// Crawler states.
const ASLEEP: u32 = 0;
const WALKING: u32 = 1;
const SQUASHED: u32 = 2;
const GONE: u32 = 3;
/// Block kinds that change.
const CRATE: u32 = 3;
const SPENT: u32 = 4;

const LIVES: u32 = 3;
/// Ticks hurt, cheering, and a squashed beetle stays.
const HURT_TICKS: u32 = 60;
const CLEAR_TICKS: u32 = 120;
const SQUASH_TICKS: u32 = 30;
/// Below this row a body has fallen off the level.
const BOTTOM: i32 = 18;
/// Where hidden things are drawn: above the view.
const HIDDEN: i32 = -1000;

/// Speeds in tiles a tick, and sizes in tiles, as fixed point.
const ACCEL: Fx = Fx::from_bits(819);
const FRICTION: Fx = Fx::from_bits(1311);
const MAX_RUN: Fx = Fx::from_bits(9830);
const GRAVITY: Fx = Fx::from_bits(1573);
const MAX_FALL: Fx = Fx::from_bits(29491);
const JUMP: Fx = Fx::from_bits(-27525);
/// A jump let go of early rises no faster than this.
const CUT: Fx = Fx::from_bits(-7864);
const BOUNCE: Fx = Fx::from_bits(-19661);
const CRAWL: Fx = Fx::from_bits(2294);
const HERO_W: Fx = Fx::from_bits(49152);
const HERO_H: Fx = Fx::from_bits(61440);
const CRAWLER_W: Fx = Fx::from_bits(57344);
const CRAWLER_H: Fx = Fx::from_bits(49152);
const HALF: Fx = Fx::from_bits(1 << 15);
const EPSILON: Fx = Fx::from_bits(1);

/// A moving box: its left edge, top, speed and size.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Body {
    x: Fx,
    y: Fx,
    vx: Fx,
    vy: Fx,
    w: Fx,
    h: Fx,
}

impl Body {
    fn overlaps(&self, x: Fx, y: Fx, w: Fx, h: Fx) -> bool {
        self.x < x.saturating_add(w)
            && x < self.x.saturating_add(self.w)
            && self.y < y.saturating_add(h)
            && y < self.y.saturating_add(self.h)
    }

    /// The tile it is drawn on: the one under its middle.
    fn tile(&self) -> (i32, i32) {
        (
            self.x
                .saturating_add(self.w.saturating_div(Fx::from_int(2)))
                .floor(),
            self.y
                .saturating_add(self.h.saturating_div(Fx::from_int(2)))
                .floor(),
        )
    }
}

/// What a body ran into while moving.
#[derive(Debug, Default, PartialEq)]
struct Hits {
    side: bool,
    floor: bool,
    /// The row of tiles hit from below, if any.
    ceiling: Option<i32>,
}

/// The tiles a span from `from`, `size` long, covers.
fn span(from: Fx, size: Fx) -> RangeInclusive<i32> {
    from.floor()..=from.saturating_add(size).saturating_sub(EPSILON).floor()
}

/// Moves `at` by `speed` along one axis, stopping it against the first
/// line of tiles `blocked` says is solid; returns that line.
fn advance(at: &mut Fx, speed: &mut Fx, size: Fx, blocked: impl Fn(i32) -> bool) -> Option<i32> {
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

/// Moves a body across, then up or down, stopping it at solid tiles.
fn step(body: &mut Body, solid: impl Fn(i32, i32) -> bool) -> Hits {
    let (y, h) = (body.y, body.h);
    let side = advance(&mut body.x, &mut body.vx, body.w, |column| {
        span(y, h).any(|row| solid(column, row))
    })
    .is_some();
    let (x, w, falling) = (body.x, body.w, body.vy > Fx::ZERO);
    let stop = advance(&mut body.y, &mut body.vy, body.h, |row| {
        span(x, w).any(|column| solid(column, row))
    });
    Hits {
        side,
        floor: falling && stop.is_some(),
        ceiling: stop.filter(|_| !falling),
    }
}

/// `value` moved toward `goal` by at most `by`.
fn toward(value: Fx, goal: Fx, by: Fx) -> Fx {
    if value < goal {
        value.saturating_add(by).min(goal)
    } else {
        value.saturating_sub(by).max(goal)
    }
}

/// One tick of the hero's running and jumping; returns the row of tiles
/// it hit its head on, if any.
fn move_hero(hero: &mut Hero, keys: u32, solid: impl Fn(i32, i32) -> bool) -> Option<i32> {
    let (left, right, jump) = (is_held(keys, 0), is_held(keys, 1), is_held(keys, 2));
    let goal = match (left, right) {
        (true, false) => MAX_RUN.saturating_neg(),
        (false, true) => MAX_RUN,
        _ => Fx::ZERO,
    };
    if goal != Fx::ZERO {
        hero.facing = u32::from(left);
    }
    let by = if goal == Fx::ZERO { FRICTION } else { ACCEL };
    hero.vx = toward(hero.vx, goal, by);
    if jump && hero.jumping == 0 && hero.ground == 1 {
        hero.vy = JUMP;
    }
    if !jump && hero.vy < CUT {
        hero.vy = CUT;
    }
    hero.jumping = u32::from(jump);
    let mut body = Body {
        x: hero.x,
        y: hero.y,
        vx: hero.vx,
        vy: hero.vy.saturating_add(GRAVITY).min(MAX_FALL),
        w: HERO_W,
        h: HERO_H,
    };
    let hits = step(&mut body, solid);
    (hero.x, hero.y, hero.vx, hero.vy) = (body.x, body.y, body.vx, body.vy);
    hero.ground = u32::from(hits.floor);
    hits.ceiling
}

/// One tick of a walking beetle: it turns at walls and ledges.
fn crawl(crawler: &mut Crawler, solid: impl Fn(i32, i32) -> bool) {
    let going = crawler.vx;
    let mut body = Body {
        x: crawler.x,
        y: crawler.y,
        vx: going,
        vy: crawler.vy.saturating_add(GRAVITY).min(MAX_FALL),
        w: CRAWLER_W,
        h: CRAWLER_H,
    };
    let hits = step(&mut body, &solid);
    let ahead = if going > Fx::ZERO {
        body.x.saturating_add(CRAWLER_W)
    } else {
        body.x.saturating_sub(EPSILON)
    }
    .floor();
    let below = body.y.saturating_add(CRAWLER_H).floor();
    if hits.side || (hits.floor && !solid(ahead, below)) {
        body.vx = going.saturating_neg();
    }
    (crawler.x, crawler.y, crawler.vx, crawler.vy) = (body.x, body.y, body.vx, body.vy);
}

fn hero_body(hero: &Hero) -> Body {
    Body {
        x: hero.x,
        y: hero.y,
        vx: hero.vx,
        vy: hero.vy,
        w: HERO_W,
        h: HERO_H,
    }
}

fn crawler_body(crawler: &Crawler) -> Body {
    Body {
        x: crawler.x,
        y: crawler.y,
        vx: crawler.vx,
        vy: crawler.vy,
        w: CRAWLER_W,
        h: CRAWLER_H,
    }
}

/// A tile's corner as fixed point.
fn corner((x, y): (i32, i32)) -> (Fx, Fx) {
    (Fx::from_int(x), Fx::from_int(y))
}

/// Where a body of height `h` stands on the floor of its home tile.
fn standing((x, y): (i32, i32), h: Fx) -> (Fx, Fx) {
    (
        Fx::from_int(x),
        Fx::from_int(y.saturating_add(1)).saturating_sub(h),
    )
}

impl CpuKernel for Platform {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let view = i32::try_from(kernel.setting("view", 32)).unwrap_or(32);
        let keys = held(kernel.read(0));
        let goals = kernel.read(1).slots.to_vec();
        let tick = kernel.tick();
        let [
            heroes,
            crawlers,
            blocks,
            coins,
            games,
            levels,
            positions,
            readouts,
        ] = kernel.writes()
        else {
            return Err(1);
        };
        let (Some(state), Some(hero_words), Some(&hero_slot)) = (
            games.values.get_mut(..Platformer::WORDS),
            heroes.values.get_mut(..Hero::WORDS),
            heroes.slots.first(),
        ) else {
            return Ok(());
        };
        let mut game = Platformer::read(state);
        let mut hero = Hero::read(hero_words);
        let mut reset = false;
        if game.started == 0 {
            // The world file placed everything in the level.
            for (slot, value) in levels.entries() {
                value_mut(positions, slot).into_iter().for_each(|at| {
                    let at = Position::read(at);
                    Level { x: at.x, y: at.y }.write(value);
                });
            }
            game = Platformer {
                started: 1,
                lives: LIVES,
                ..game
            };
            reset = true;
        }
        let homes: BTreeMap<u32, (i32, i32)> = levels
            .slots
            .iter()
            .zip(levels.values.chunks(Level::WORDS))
            .map(|(&slot, words)| {
                let level = Level::read(words);
                (slot, (level.x, level.y))
            })
            .collect();
        let home = |slot: u32| homes.get(&slot).copied().unwrap_or((0, HIDDEN));
        let solid: BTreeMap<(i32, i32), u32> = blocks
            .slots
            .iter()
            .map(|&slot| (home(slot), slot))
            .collect();
        let width = solid
            .keys()
            .map(|&(x, _)| x.saturating_add(1))
            .max()
            .unwrap_or(view);
        let is_solid = |x: i32, y: i32| solid.contains_key(&(x, y));

        if game.phase == PLAYING && !reset {
            if let Some(row) = move_hero(&mut hero, keys, is_solid) {
                // Crates hit from below give up their coin.
                let hit: Vec<u32> = span(hero.x, HERO_W)
                    .filter_map(|column| solid.get(&(column, row)).copied())
                    .collect();
                for slot in hit {
                    value_mut(blocks, slot).into_iter().for_each(|words| {
                        let mut block = Block::read(words);
                        if block.kind == CRATE {
                            block.kind = SPENT;
                            game.coins = game.coins.saturating_add(1);
                            block.write(words);
                        }
                    });
                }
            }
            let most = Fx::from_int(width).saturating_sub(HERO_W);
            hero.x = hero.x.clamp(Fx::ZERO, most.max(Fx::ZERO));
            let mut body = hero_body(&hero);
            let mut hurt = hero.y > Fx::from_int(BOTTOM);
            for (slot, value) in coins.entries() {
                let mut coin = Coin::read(value);
                let (x, y) = corner(home(slot));
                if coin.taken == 0 && body.overlaps(x, y, Fx::ONE, Fx::ONE) {
                    coin.taken = 1;
                    game.coins = game.coins.saturating_add(1);
                    coin.write(value);
                }
            }
            for (slot, value) in crawlers.entries() {
                let mut crawler = Crawler::read(value);
                match crawler.state {
                    ASLEEP if home(slot).0 <= game.camera.saturating_add(view) => {
                        crawler.state = WALKING;
                        crawler.vx = CRAWL.saturating_neg();
                    }
                    WALKING => {
                        crawl(&mut crawler, is_solid);
                        let beetle = crawler_body(&crawler);
                        if crawler.y > Fx::from_int(BOTTOM) {
                            crawler.state = GONE;
                        } else if body.overlaps(beetle.x, beetle.y, beetle.w, beetle.h) {
                            // From above while falling: a stomp.
                            let was = body.y.saturating_add(HERO_H).saturating_sub(body.vy);
                            if body.vy > Fx::ZERO && was <= beetle.y.saturating_add(HALF) {
                                crawler.state = SQUASHED;
                                crawler.timer = SQUASH_TICKS;
                                body.vy = BOUNCE;
                                hero.vy = BOUNCE;
                            } else {
                                hurt = true;
                            }
                        }
                    }
                    SQUASHED => {
                        crawler.timer = crawler.timer.saturating_sub(1);
                        if crawler.timer == 0 {
                            crawler.state = GONE;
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
            }
            if goals.iter().any(|&slot| {
                let (x, y) = corner(home(slot));
                body.overlaps(x, y, Fx::ONE, Fx::ONE)
            }) {
                game.phase = CLEARED;
                game.timer = CLEAR_TICKS;
            }
            if hurt {
                game.phase = HURT;
                game.timer = HURT_TICKS;
            }
        } else if !reset {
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
            let (x, y) = standing(home(hero_slot), HERO_H);
            hero = Hero {
                x,
                y,
                vx: Fx::ZERO,
                vy: Fx::ZERO,
                pose: 0,
                facing: 0,
                ground: 0,
                jumping: 1,
            };
            for (slot, value) in crawlers.entries() {
                let (x, y) = standing(home(slot), CRAWLER_H);
                Crawler {
                    x,
                    y,
                    vx: Fx::ZERO,
                    vy: Fx::ZERO,
                    state: ASLEEP,
                    timer: 0,
                    look: 0,
                }
                .write(value);
            }
            for (_, value) in coins.entries() {
                Coin { taken: 0 }.write(value);
            }
            for (_, value) in blocks.entries() {
                let block = Block::read(value);
                if block.kind == SPENT {
                    Block { kind: CRATE }.write(value);
                }
            }
        }

        hero.pose = match game.phase {
            HURT => 6,
            CLEARED => 7,
            _ if hero.ground == 0 => hero.facing.saturating_add(4),
            _ if hero.vx != Fx::ZERO && (tick / 8) % 2 == 1 => hero.facing.saturating_add(2),
            _ => hero.facing,
        };
        hero.write(hero_words);
        let (hero_x, hero_y) = hero_body(&hero).tile();
        game.camera = hero_x
            .saturating_sub(view / 3)
            .min(width.saturating_sub(view))
            .max(0);
        game.write(state);

        // Everything in the level where the view shows it.
        let mut drawn: BTreeMap<u32, (i32, i32)> = BTreeMap::from([(hero_slot, (hero_x, hero_y))]);
        for (slot, value) in crawlers.entries() {
            let crawler = Crawler::read(value);
            let at = if crawler.state == GONE {
                (0, HIDDEN)
            } else {
                crawler_body(&crawler).tile()
            };
            drawn.insert(slot, at);
        }
        for (slot, value) in coins.entries() {
            if Coin::read(value).taken == 1 {
                drawn.insert(slot, (0, HIDDEN));
            }
        }
        for &slot in levels.slots {
            let (x, y) = drawn.get(&slot).copied().unwrap_or_else(|| home(slot));
            value_mut(positions, slot).into_iter().for_each(|words| {
                Position {
                    x: x.saturating_sub(game.camera),
                    y,
                }
                .write(words);
            });
        }
        let shown = [game.coins, game.lives, game.clears];
        show(
            readouts,
            |slot| value_mut(positions, slot).map(|words| Position::read(words).x),
            |source| {
                shown
                    .get(usize::try_from(source).unwrap_or(usize::MAX))
                    .map_or(0, |&number| u64::from(number))
            },
        );
        Ok(())
    }
}

static READS: [FfiStr; 2] = [FfiStr::new(Held::NAME), FfiStr::new(Goal::NAME)];
static WRITES: [FfiStr; 8] = [
    FfiStr::new(Hero::NAME),
    FfiStr::new(Crawler::NAME),
    FfiStr::new(Block::NAME),
    FfiStr::new(Coin::NAME),
    FfiStr::new(Platformer::NAME),
    FfiStr::new(Level::NAME),
    FfiStr::new(Position::NAME),
    FfiStr::new(Readout::NAME),
];
static SCHEMAS: [SchemaEntry; 10] = [
    Held::SCHEMA,
    Goal::SCHEMA,
    Hero::SCHEMA,
    Crawler::SCHEMA,
    Block::SCHEMA,
    Coin::SCHEMA,
    Platformer::SCHEMA,
    Level::SCHEMA,
    Position::SCHEMA,
    Readout::SCHEMA,
];
static SYSTEMS: [SystemEntry; 1] = [SystemEntry {
    name: FfiStr::new("platformer"),
    reads: FfiSlice::new(&READS),
    writes: FfiSlice::new(&WRITES),
    wgsl: FfiStr::EMPTY,
    cpu: run_kernel::<Platform>,
}];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("arcade_platformer"),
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
    fn fails_without_its_written_columns_and_waits_for_a_hero() {
        assert!(run_system(system().as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        let mut writes: Vec<_> = [
            Hero::WORDS,
            Crawler::WORDS,
            Block::WORDS,
            Coin::WORDS,
            Platformer::WORDS,
            Level::WORDS,
            Position::WORDS,
            Readout::WORDS,
        ]
        .iter()
        .map(|&words| column(words as u32, &[]))
        .collect();
        let reads = [column(1, &[]), column(0, &[])];
        run_system(system().as_ref(), &reads, &mut writes, 0, &BTreeMap::new()).unwrap();
    }

    #[test]
    fn bodies_stop_at_tiles_on_every_side() {
        let wall = |x: i32, _: i32| x == 3;
        let mut body = Body {
            x: Fx::from_int(2),
            y: Fx::ZERO,
            vx: HALF,
            vy: Fx::ZERO,
            w: HERO_W,
            h: HERO_H,
        };
        assert!(step(&mut body, wall).side);
        assert_eq!(
            (body.x, body.vx),
            (Fx::from_int(3).saturating_sub(HERO_W), Fx::ZERO)
        );
        body.vx = HALF.saturating_neg();
        body.x = Fx::from_int(4);
        assert!(step(&mut body, wall).side);
        assert_eq!(body.x, Fx::from_int(4));
        let ceiling = |_: i32, y: i32| y == 0;
        body.vy = HALF.saturating_neg();
        body.y = Fx::from_int(1);
        assert_eq!(step(&mut body, ceiling).ceiling, Some(0));
        assert_eq!(toward(Fx::ZERO, Fx::ONE, HALF), HALF);
        assert_eq!(toward(Fx::ONE, Fx::ZERO, Fx::from_int(2)), Fx::ZERO);
    }
}

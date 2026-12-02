//! The platformer: a hero runs and jumps through a level wider than the
//! view. Coins and crates with a coin in them are there for the taking;
//! beetles walk the level and hurt the hero unless stomped from above;
//! falling off the level hurts too. A hurt hero loses a life and the
//! level starts over; with no lives left, so does the game. Touching the
//! goal clears the level, which starts over with the coins kept.
//!
//! Three systems decide (D-70), steering the bodies through their merged
//! Motors (D-71):
//!
//! - `hero` drives the hero from the keys and picks its pose.
//! - `beetles` walks the beetles, turning at walls and ledges, squashes
//!   one stomped from above and bounces the hero off it, and marks the
//!   hero Hurt when one meets it from the side.
//! - `play` keeps coins, crates, the goal, lives and the score, and makes
//!   the hero and beetles at their Start marks when the level begins or
//!   starts over.
//!
//! The shared systems do the rest: `physics` moves the bodies, `camera`
//! follows the hero, `place` draws everything where the view shows it
//! and `readout` the numbers. Input kinds: 0 left, 1 right, 2 jump.
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

/// The game's own component types, generated from `data/schemas`.
pub mod components {
    include!(concat!(env!("OUT_DIR"), "/components.rs"));
}

mod beetles;
mod hero;
mod play;

use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SchemaEntry, SystemEntry};
use antwika_abi::kernel::run_kernel;
use antwika_abi::{ABI_VERSION, export_plugin};
use antwika_domain::fixed_point::Fx;
use antwika_domain::storage::ColumnRef;
use common_components::{
    Body, Contact, Follow, Gravity, Held, Hide, Motor, Number, Position, Scrolls, Solid, Tile,
    Velocity, View,
};
use components::{Block, Coin, Crawler, Goal, Hero, Hurt, Platformer, Start};
use std::ops::RangeInclusive;

/// Phases.
const PLAYING: u32 = 0;
const HURT: u32 = 1;
const CLEARED: u32 = 2;

/// Below this row a body has fallen off the level.
const BOTTOM: i32 = 18;
const HALF: Fx = Fx::from_bits(1 << 15);
const EPSILON: Fx = Fx::from_bits(1);

/// The tiles a span from `from`, `size` long, covers.
fn span(from: Fx, size: Fx) -> RangeInclusive<i32> {
    from.floor()..=from.saturating_add(size).saturating_sub(EPSILON).floor()
}

/// Whether two bodies overlap.
fn overlap(a: &Body, b: &Body) -> bool {
    a.x < b.x.saturating_add(b.w)
        && b.x < a.x.saturating_add(a.w)
        && a.y < b.y.saturating_add(b.h)
        && b.y < a.y.saturating_add(a.h)
}

/// A tile as a body.
fn tile_body((x, y): (i32, i32)) -> Body {
    Body {
        x: Fx::from_int(x),
        y: Fx::from_int(y),
        w: Fx::ONE,
        h: Fx::ONE,
    }
}

/// Where the entities of `slots` are, by their Tile.
fn tiles_of(slots: &[u32], tiles: ColumnRef<'_>) -> Vec<(u32, (i32, i32))> {
    slots
        .iter()
        .filter_map(|&slot| {
            let tile = Tile::read(tiles.get(slot)?);
            Some((slot, (tile.x, tile.y)))
        })
        .collect()
}

/// A motor that stops at once.
fn halt() -> Motor {
    Motor {
        accel: Fx::ONE,
        ..Motor::default()
    }
}

/// The phase of the game, from its one Platformer.
fn phase(games: ColumnRef<'_>) -> u32 {
    games
        .value_at(0)
        .map_or(PLAYING, |words| Platformer::read(words).phase)
}

/// What a system sees of a moving thing; empty, it is nowhere and
/// touches nothing.
#[derive(Default)]
struct Mover {
    body: Body,
    velocity: Velocity,
    contact: Contact,
}

impl Mover {
    fn of(
        slot: u32,
        bodies: ColumnRef<'_>,
        velocities: ColumnRef<'_>,
        contacts: ColumnRef<'_>,
    ) -> Option<Self> {
        Some(Self {
            body: Body::read(bodies.get(slot)?),
            velocity: Velocity::read(velocities.get(slot)?),
            contact: Contact::read(contacts.get(slot)?),
        })
    }
}

static HERO_READS: [FfiStr; 4] = [
    FfiStr::new(Held::NAME),
    FfiStr::new(Contact::NAME),
    FfiStr::new(Velocity::NAME),
    FfiStr::new(Platformer::NAME),
];
static HERO_WRITES: [FfiStr; 2] = [FfiStr::new(Hero::NAME), FfiStr::new(Motor::NAME)];
static BEETLES_READS: [FfiStr; 8] = [
    FfiStr::new(Body::NAME),
    FfiStr::new(Contact::NAME),
    FfiStr::new(Velocity::NAME),
    FfiStr::new(Tile::NAME),
    FfiStr::new(Solid::NAME),
    FfiStr::new(View::NAME),
    FfiStr::new(Platformer::NAME),
    FfiStr::new(Hero::NAME),
];
static BEETLES_WRITES: [FfiStr; 3] = [
    FfiStr::new(Crawler::NAME),
    FfiStr::new(Motor::NAME),
    FfiStr::new(Hurt::NAME),
];
static PLAY_READS: [FfiStr; 9] = [
    FfiStr::new(Body::NAME),
    FfiStr::new(Contact::NAME),
    FfiStr::new(Tile::NAME),
    FfiStr::new(Solid::NAME),
    FfiStr::new(Goal::NAME),
    FfiStr::new(Start::NAME),
    FfiStr::new(Hurt::NAME),
    FfiStr::new(Hero::NAME),
    FfiStr::new(Crawler::NAME),
];
static PLAY_WRITES: [FfiStr; 5] = [
    FfiStr::new(Coin::NAME),
    FfiStr::new(Block::NAME),
    FfiStr::new(Hide::NAME),
    FfiStr::new(Platformer::NAME),
    FfiStr::new(Number::NAME),
];
static PLAY_SPAWNS: [FfiStr; 11] = [
    FfiStr::new(Hero::NAME),
    FfiStr::new(Crawler::NAME),
    FfiStr::new(Motor::NAME),
    FfiStr::new(Body::NAME),
    FfiStr::new(Velocity::NAME),
    FfiStr::new(Contact::NAME),
    FfiStr::new(Gravity::NAME),
    FfiStr::new(Position::NAME),
    FfiStr::new(Scrolls::NAME),
    FfiStr::new(Follow::NAME),
    FfiStr::new(Hurt::NAME),
];
static SCHEMAS: [SchemaEntry; 22] = [
    Held::SCHEMA,
    Body::SCHEMA,
    Velocity::SCHEMA,
    Contact::SCHEMA,
    Tile::SCHEMA,
    Solid::SCHEMA,
    Goal::SCHEMA,
    Start::SCHEMA,
    View::SCHEMA,
    Hero::SCHEMA,
    Crawler::SCHEMA,
    Motor::SCHEMA,
    Coin::SCHEMA,
    Block::SCHEMA,
    Hide::SCHEMA,
    Platformer::SCHEMA,
    Number::SCHEMA,
    Gravity::SCHEMA,
    Position::SCHEMA,
    Scrolls::SCHEMA,
    Follow::SCHEMA,
    Hurt::SCHEMA,
];
static SYSTEMS: [SystemEntry; 3] = [
    SystemEntry {
        name: FfiStr::new("hero"),
        reads: FfiSlice::new(&HERO_READS),
        writes: FfiSlice::new(&HERO_WRITES),
        spawns: FfiSlice::new(&[]),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<hero::Drive>,
    },
    SystemEntry {
        name: FfiStr::new("beetles"),
        reads: FfiSlice::new(&BEETLES_READS),
        writes: FfiSlice::new(&BEETLES_WRITES),
        spawns: FfiSlice::new(&[]),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<beetles::Beetles>,
    },
    SystemEntry {
        name: FfiStr::new("play"),
        reads: FfiSlice::new(&PLAY_READS),
        writes: FfiSlice::new(&PLAY_WRITES),
        spawns: FfiSlice::new(&PLAY_SPAWNS),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<play::Play>,
    },
];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("game_platformer"),
    version: FfiStr::new(env!("CARGO_PKG_VERSION")),
    schemas: FfiSlice::new(&SCHEMAS),
    systems: FfiSlice::new(&SYSTEMS),
});

#[cfg(test)]
pub(crate) mod testing {
    use antwika_host_static::load_alone;
    use antwika_ports::system::System;
    use antwika_test_kit::{column, run_system};
    use std::collections::BTreeMap;
    use std::sync::Arc;

    /// One of the plugin's systems, by name.
    pub fn system(name: &str) -> Arc<dyn System> {
        load_alone(super::descriptor)
            .unwrap()
            .systems
            .into_iter()
            .find(|system| system.descriptor().name == name)
            .unwrap()
    }

    /// The system fails without its written columns, and runs with them
    /// empty.
    pub fn runs_empty(name: &str, reads: usize, writes: &[usize]) {
        let system = system(name);
        assert!(run_system(system.as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        let reads: Vec<_> = (0..reads).map(|_| column(0, &[])).collect();
        let mut writes = antwika_test_kit::empty(writes);
        run_system(system.as_ref(), &reads, &mut writes, 0, &BTreeMap::new()).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlaps_are_strict() {
        assert!(overlap(&tile_body((0, 0)), &tile_body((0, 0))));
        assert!(!overlap(&tile_body((0, 0)), &tile_body((1, 0))));
        assert_eq!(span(Fx::ZERO, HALF), 0..=0);
    }
}

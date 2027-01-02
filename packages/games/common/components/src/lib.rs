//! The components games share, generated from `../data/schemas`, and
//! the rules games share: entities and their places, keys, motion,
//! numbers on screen and the places a world gives its entities (D-68).
#![forbid(unsafe_code)]
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

include!(concat!(env!("OUT_DIR"), "/components.rs"));

pub mod atlas;
pub mod chronicle;
pub mod grid;
pub mod grouped;
pub mod hold;
pub mod kinds;
pub mod nav;
pub mod places;
pub mod rules;
pub mod speech;
pub mod terrain;
pub mod tileset;

impl Destination {
    /// Heading for the tile `(x, y)` on the first level.
    #[must_use]
    pub fn to(x: i32, y: i32) -> Self {
        Self {
            x,
            y,
            set: true,
            z: 0,
            hold: 0,
            aside: false,
        }
    }
}

impl Tile {
    /// The tile `(x, y)` on the first level.
    #[must_use]
    pub fn at(x: i32, y: i32) -> Self {
        Self {
            x,
            y,
            ..Self::default()
        }
    }
}

impl Position {
    /// Where hidden things are drawn: far above anything in view.
    pub const HIDDEN: i32 = -1000;

    /// A place on tile `(x, y)`, drawn on it.
    #[must_use]
    pub fn at(x: i32, y: i32) -> Self {
        Self {
            x,
            y,
            ..Self::default()
        }
    }

    /// A place out of sight, for a thing that starts put away.
    #[must_use]
    pub fn hidden() -> Self {
        Self::at(0, Self::HIDDEN)
    }
}

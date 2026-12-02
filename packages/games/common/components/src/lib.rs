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

pub mod grid;
pub mod rules;

impl Position {
    /// A place on tile `(x, y)`, drawn on it.
    #[must_use]
    pub fn at(x: i32, y: i32) -> Self {
        Self {
            x,
            y,
            ..Self::default()
        }
    }
}

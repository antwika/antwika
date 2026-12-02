//! The arcade games' components, generated from `data/schemas/*.ron`,
//! and the rules the games share.
#![forbid(unsafe_code)]
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

include!(concat!(env!("OUT_DIR"), "/components.rs"));

pub mod rules;

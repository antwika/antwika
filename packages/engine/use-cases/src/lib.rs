//! Use cases: what the engine does, written against ports only.
#![forbid(unsafe_code)]
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]
#![cfg_attr(test, allow(clippy::as_conversions, clippy::arithmetic_side_effects))]

pub mod build;
pub mod replay;
pub mod tick;
pub mod wiring;

#[cfg(test)]
pub(crate) mod fakes;

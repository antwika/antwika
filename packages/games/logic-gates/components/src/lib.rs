//! The logic-gate game's components, generated from
//! `data/schemas/*.ron`, and how a gate reads a signal.
#![forbid(unsafe_code)]
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

include!(concat!(env!("OUT_DIR"), "/components.rs"));

pub mod signal;

//! The engine's domain: pure data and pure functions, no I/O.
//!
//! Everything here is deterministic. State holds no floats, no
//! pointer-sized integers and no unordered collections, and every
//! integer operation states how it overflows.
#![forbid(unsafe_code)]
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]
#![cfg_attr(test, allow(clippy::as_conversions, clippy::arithmetic_side_effects))]

mod convert;

pub mod command;
pub mod cores;
pub mod entity;
pub mod fixed_point;
pub mod input;
pub mod rng;
pub mod schema;
pub mod snapshot;
pub mod storage;
pub mod system_config;
pub mod template;
pub mod world;

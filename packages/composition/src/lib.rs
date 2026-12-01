//! Composition (D-30): a RON file names the plugins, the data and each
//! system's placement; [`compose`] loads them and wires an instance,
//! checking every rule before tick 0.
#![forbid(unsafe_code)]

mod compose;
mod composition;
mod paths;

pub use compose::{ComposeError, Instance, compose, rewire};
pub use composition::Composition;
pub use paths::resolve;

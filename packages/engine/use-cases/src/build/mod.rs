//! Building tick 0 from templates (principle 6).
mod build_error;
mod build_world;

pub use build_error::BuildError;
pub use build_world::build_world;

#[cfg(test)]
mod tests;

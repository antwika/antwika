//! The complete simulation state of one instance.
mod apply_report;
mod world;

pub use apply_report::ApplyReport;
pub use world::{World, WorldError};

#[cfg(test)]
mod tests;

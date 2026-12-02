//! The complete simulation state of one instance.
mod apply_report;
mod lineage;
mod undo;
mod world;

pub use apply_report::ApplyReport;
pub use lineage::Lineage;
pub use undo::Undo;
pub use world::{World, WorldError};

#[cfg(test)]
mod tests;

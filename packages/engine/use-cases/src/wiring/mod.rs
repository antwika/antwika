//! Wiring an instance: matching configured systems to loaded ones and
//! checking the rules before tick 0 (D-30).
mod schedule;
mod wire;
mod wiring_error;

pub use schedule::{Schedule, ScheduledSystem};
pub use wire::wire;
pub use wiring_error::WiringError;

#[cfg(test)]
mod tests;

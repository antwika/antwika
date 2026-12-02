//! The tick (D-06): every system reads tick N and writes its own columns
//! of tick N+1; commands are applied after, in canonical order.
mod run_tick;
mod tick_error;

pub use run_tick::{run_ticks, tick};
pub use tick_error::TickError;

#[cfg(test)]
mod tests;

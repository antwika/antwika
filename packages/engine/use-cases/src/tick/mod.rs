//! The tick (D-06): every system reads tick N and writes its own columns
//! of tick N+1; commands are applied after, in canonical order.
mod run_tick;
mod tick_error;

pub use run_tick::{
    Computed, Slices, Timings, run_ticks, tick, tick_applied, tick_recorded, tick_timed,
};
pub use tick_error::TickError;

#[cfg(test)]
mod tests;

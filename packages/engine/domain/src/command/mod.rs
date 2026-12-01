//! Structural changes (D-10): spawn, despawn, insert and remove, applied
//! between ticks in canonical order.
mod command;

pub use command::{Command, canonical_order};

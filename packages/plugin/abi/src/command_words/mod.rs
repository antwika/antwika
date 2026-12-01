//! Structural commands as words, so they can cross the C boundary.
mod plugin_command;

pub use plugin_command::{PluginCommand, decode, encode};

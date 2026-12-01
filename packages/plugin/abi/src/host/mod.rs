//! The host side: checking a descriptor and running its kernels as
//! [`antwika_ports::system::System`]s.
mod load;
mod plugin_system;

pub use load::load_descriptor;
pub use plugin_system::PluginSystem;

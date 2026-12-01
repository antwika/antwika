//! The `repr(C)` descriptor a plugin exports.
mod ffi;
mod plugin_descriptor;

pub use ffi::{FfiSlice, FfiStr};
pub use plugin_descriptor::{CpuKernelFn, PluginDescriptor, SchemaEntry, SystemEntry};

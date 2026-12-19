//! The C contracts of the engine and composition plugins (D-05, D-42):
//! their function tables, and ports passed across as vtables.
mod byte_sink;
mod compute_vtable;
mod data_vtable;
mod delta;
mod manifest;
mod raw_plugin;
mod tables;

pub use byte_sink::ByteSink;
pub use compute_vtable::{ComputeVtable, VtableCompute};
pub use data_vtable::{DataVtable, VtableData};
pub use delta::{Delta, write_ticks};
pub use manifest::Manifest;
pub use raw_plugin::{RawPlugin, RawPluginHost};
pub use tables::{COMPOSITION_SYMBOL, CompositionApi, ENGINE_SYMBOL, EngineApi};

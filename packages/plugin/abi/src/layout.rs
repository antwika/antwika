//! The plugin ABI's layout, frozen (D-104): the size, alignment and
//! field offsets of every type that crosses the boundary, on 64-bit
//! targets, against `layout.txt`. A change that moves what is there
//! fails here; only fields added at the end of a type, with the ABI
//! version raised and `layout.txt` grown to match, may pass.

use crate::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SchemaEntry, SystemEntry};
use crate::kernel::{ColumnMut, ColumnView, CommandSink, ConfigEntry, InputView, KernelContext};
use crate::runtime::{ByteSink, CompositionApi, ComputeVtable, DataVtable, EngineApi};
use std::fmt::Write;
use std::mem::{align_of, offset_of, size_of};

macro_rules! layout {
    ($($name:literal $type:ty { $($field:ident),* $(,)? })*) => {{
        let mut out = String::new();
        $(
            let _ = writeln!(out, "{} size {} align {}", $name, size_of::<$type>(), align_of::<$type>());
            $(let _ = writeln!(out, "  {} {}", stringify!($field), offset_of!($type, $field));)*
        )*
        out
    }};
}

/// The layout as this build has it.
fn layout() -> String {
    layout! {
        "FfiStr" FfiStr {}
        "FfiSlice" FfiSlice<u32> {}
        "SchemaEntry" SchemaEntry { component, hash }
        "SystemEntry" SystemEntry { name, reads, writes, spawns, wgsl, split, cpu }
        "PluginDescriptor" PluginDescriptor { abi_version, name, version, schemas, systems }
        "ColumnView" ColumnView { words, slots, values, sparse }
        "ColumnMut" ColumnMut { words, slots, values, values_len, merge }
        "ConfigEntry" ConfigEntry { key, value }
        "InputView" InputView { tick, kind, words }
        "CommandSink" CommandSink { state, push }
        "KernelContext" KernelContext {
            tick, seed, lineage, frame, generations, reads, writes, config, inputs, commands,
        }
        "ByteSink" ByteSink { state, write }
        "DataVtable" DataVtable { state, read, list }
        "ComputeVtable" ComputeVtable { state, run, drop }
        "EngineApi" EngineApi {
            abi_version, create, destroy, add_plugin, clear_plugins, wire, set_compute, tick,
            snapshot, load, delta, push_input, timings, slice,
        }
        "CompositionApi" CompositionApi { abi_version, compose }
    }
}

#[test]
#[cfg(target_pointer_width = "64")]
fn the_abi_layout_is_frozen() {
    let frozen = include_str!("../layout.txt");
    let now = layout();
    assert!(
        now == frozen,
        "the ABI layout changed: only add fields at the end of a type, raise \
         ABI_VERSION, and write this to layout.txt:\n{now}"
    );
}

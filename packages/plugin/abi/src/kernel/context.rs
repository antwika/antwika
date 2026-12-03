//! The `repr(C)` context a CPU kernel is called with.

use crate::descriptor::{FfiSlice, FfiStr};
use std::ffi::c_void;

/// A read-only component column.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ColumnView {
    /// Words per value.
    pub words: u32,
    /// The owning slots, ascending.
    pub slots: FfiSlice<u32>,
    /// The values.
    pub values: FfiSlice<u32>,
    /// Slot to dense position, or `u32::MAX`.
    pub sparse: FfiSlice<u32>,
}

/// A written component column, or the chunk of it this call owns.
#[repr(C)]
#[derive(Debug)]
pub struct ColumnMut {
    /// Words per value.
    pub words: u32,
    /// The owning slots.
    pub slots: FfiSlice<u32>,
    /// The values to write, filled with tick N's values.
    pub values: *mut u32,
    /// How many words `values` holds.
    pub values_len: u32,
    /// For a merged component, how each word of a value merges; empty
    /// otherwise (D-71).
    pub merge: FfiSlice<u32>,
}

/// An integer setting.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ConfigEntry {
    /// The setting's name.
    pub key: FfiStr,
    /// Its value.
    pub value: i64,
}

/// An input event.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct InputView {
    /// The tick that sees it.
    pub tick: u64,
    /// What happened.
    pub kind: u32,
    /// Its data.
    pub words: FfiSlice<u32>,
}

/// Where a kernel sends commands.
#[repr(C)]
#[derive(Debug)]
pub struct CommandSink {
    /// The host's state.
    pub state: *mut c_void,
    /// Takes one command's words.
    pub push: unsafe extern "C" fn(state: *mut c_void, words: FfiSlice<u32>),
}

/// Everything a CPU kernel call receives.
#[repr(C)]
#[derive(Debug)]
pub struct KernelContext {
    /// The tick being computed from.
    pub tick: u64,
    /// The world's seed.
    pub seed: u64,
    /// The world's lineage (D-86).
    pub lineage: u64,
    /// This run of the tick (D-99).
    pub frame: u64,
    /// The generation of every slot.
    pub generations: FfiSlice<u32>,
    /// The read columns, in declared order.
    pub reads: FfiSlice<ColumnView>,
    /// The written columns, in declared order.
    pub writes: FfiSlice<ColumnMut>,
    /// The system's settings, sorted by key.
    pub config: FfiSlice<ConfigEntry>,
    /// This tick's input events.
    pub inputs: FfiSlice<InputView>,
    /// Where commands go.
    pub commands: CommandSink,
}

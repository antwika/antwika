//! The engine's and the composition's function tables.

use super::{ByteSink, ComputeVtable, DataVtable};
use crate::descriptor::{FfiSlice, FfiStr, PluginDescriptor};
use std::ffi::c_void;

/// The symbol an engine library exports, returning `*const EngineApi`.
pub const ENGINE_SYMBOL: &str = "antwika_engine_v1";
/// The symbol a composition library exports, returning
/// `*const CompositionApi`.
pub const COMPOSITION_SYMBOL: &str = "antwika_composition_v1";

/// The engine: instances made from snapshots, given systems, wired,
/// ticked and saved. Functions returning `u32` return `0` on success and
/// write a message to `error` otherwise.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct EngineApi {
    /// Must equal [`crate::ABI_VERSION`].
    pub abi_version: u32,
    /// A new instance at the snapshot's state, or null.
    pub create: unsafe extern "C" fn(snapshot: FfiSlice<u8>, error: ByteSink) -> *mut c_void,
    /// Frees an instance.
    pub destroy: unsafe extern "C" fn(instance: *mut c_void),
    /// Adds a plugin's systems, checking its ABI version and schemas. The
    /// caller keeps the descriptor valid until the systems are cleared.
    pub add_plugin: unsafe extern "C" fn(
        instance: *mut c_void,
        plugin: *const PluginDescriptor,
        error: ByteSink,
    ) -> u32,
    /// Removes every system; wire again before ticking.
    pub clear_plugins: unsafe extern "C" fn(instance: *mut c_void),
    /// Wires the systems the state configures (D-30).
    pub wire: unsafe extern "C" fn(instance: *mut c_void, error: ByteSink) -> u32,
    /// Gives systems placed on the GPU a GPU; the engine drops the old one.
    pub set_compute: unsafe extern "C" fn(instance: *mut c_void, compute: ComputeVtable),
    /// Runs ticks.
    pub tick: unsafe extern "C" fn(instance: *mut c_void, count: u64, error: ByteSink) -> u32,
    /// Writes the state's snapshot bytes.
    pub snapshot: unsafe extern "C" fn(instance: *const c_void, out: ByteSink),
    /// Replaces the state with a snapshot's and wires again.
    pub load:
        unsafe extern "C" fn(instance: *mut c_void, snapshot: FfiSlice<u8>, error: ByteSink) -> u32,
    /// Writes what changed since the last call, as [`super::Delta`]
    /// bytes, and starts counting changes again.
    pub delta: unsafe extern "C" fn(instance: *mut c_void, out: ByteSink),
    /// Queues an input event for the tick it names (D-13); events for past
    /// ticks are dropped.
    pub push_input:
        unsafe extern "C" fn(instance: *mut c_void, tick: u64, kind: u32, words: FfiSlice<u32>),
    /// Writes the time each system and step took since the last call, a
    /// line each, its name, a tab, its nanoseconds, a tab and its runs,
    /// and starts counting again (D-427).
    pub timings: unsafe extern "C" fn(instance: *mut c_void, out: ByteSink),
    /// Works out a piece of the next tick, one system's run, from the
    /// state as it is, which stays so until the last piece (D-462):
    /// returns `0` with more to work out, `1` once the tick is done and
    /// the state is the next tick's, and `2` after writing a message to
    /// `error`. A host that draws on the thread it ticks on calls it a
    /// few times a frame, in place of `tick`.
    pub slice: unsafe extern "C" fn(instance: *mut c_void, error: ByteSink) -> u32,
}

/// The composition: builds tick 0 and says what the instance needs.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct CompositionApi {
    /// Must equal [`crate::ABI_VERSION`].
    pub abi_version: u32,
    /// Reads the composition at `path` through `data`, and writes tick 0's
    /// snapshot to `world` and the manifest to `manifest`.
    pub compose: unsafe extern "C" fn(
        path: FfiStr,
        data: *const DataVtable,
        world: ByteSink,
        manifest: ByteSink,
        error: ByteSink,
    ) -> u32,
}

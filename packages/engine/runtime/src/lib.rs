//! The engine as a plugin (D-05, D-42). An app talks to it only through
//! [`EngineApi`]: it creates an instance from snapshot bytes, adds system
//! plugins, wires and ticks it, and reads its state back as snapshot
//! bytes. State never lives in the engine library itself, so the library
//! can be swapped between ticks: snapshot, load the new library, create
//! an instance from the snapshot (D-18).

mod engine;
mod ffi;

pub use engine::Engine;

use antwika_abi::runtime::EngineApi;

/// This library's function table.
#[must_use]
pub fn api() -> &'static EngineApi {
    &ffi::API
}

/// The entry point native hosts look up.
#[cfg(feature = "export")]
#[unsafe(no_mangle)]
pub extern "C" fn antwika_engine_v1() -> *const EngineApi {
    api()
}

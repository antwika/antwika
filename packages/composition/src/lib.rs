//! Composition (D-30): a RON file names the plugins, the data and each
//! system's placement; [`compose`] loads them and wires an instance,
//! checking every rule before tick 0.

mod compose;
mod composition;
mod ffi;
mod paths;

pub use compose::{ComposeError, Instance, compose, compose_world, rewire};
pub use composition::Composition;
pub use paths::resolve;

/// This library's function table.
#[must_use]
pub fn api() -> &'static antwika_abi::runtime::CompositionApi {
    &ffi::API
}

/// The entry point native hosts look up.
#[cfg(feature = "export")]
#[unsafe(no_mangle)]
pub extern "C" fn antwika_composition_v1() -> *const antwika_abi::runtime::CompositionApi {
    api()
}

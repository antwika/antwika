//! The plugin ABI (D-05, D-34): `repr(C)` types every plugin exports,
//! a safe kernel API for plugin authors, and the host-side adapter that
//! turns a descriptor into [`antwika_ports::system::System`]s.
//!
//! Every length crossing the boundary is a `u32`, so the layout is the
//! same on 32-bit WASM and 64-bit desktops.
#![deny(clippy::float_arithmetic)]

pub mod command_words;
pub mod descriptor;
pub mod host;
pub mod kernel;
pub mod runtime;

#[cfg(test)]
mod layout;

/// The ABI version this crate speaks. A plugin built for another
/// version is refused.
pub const ABI_VERSION: u32 = 10;

/// The symbol every native plugin exports.
pub const ENTRY_SYMBOL: &str = "antwika_plugin_v1";

/// Exports a plugin descriptor: defines `pub fn descriptor()` and, when
/// the calling crate is built with its `export` feature, the C symbol
/// [`ENTRY_SYMBOL`] that native hosts look up.
#[macro_export]
macro_rules! export_plugin {
    ($descriptor:expr) => {
        /// This plugin's descriptor.
        #[must_use]
        pub fn descriptor() -> &'static $crate::descriptor::PluginDescriptor {
            static DESCRIPTOR: $crate::descriptor::PluginDescriptor = $descriptor;
            &DESCRIPTOR
        }

        /// The entry point native hosts look up.
        #[cfg(feature = "export")]
        #[unsafe(no_mangle)]
        pub extern "C" fn antwika_plugin_v1() -> *const $crate::descriptor::PluginDescriptor {
            descriptor()
        }
    };
}

//! A plugin as the engine plugin takes it: its descriptor, and the
//! library that must stay loaded while the engine uses it.

use crate::descriptor::PluginDescriptor;
use antwika_ports::plugin_host::PluginError;
use std::any::Any;
use std::sync::Arc;

/// A loaded plugin's descriptor and what keeps it valid.
#[derive(Clone)]
pub struct RawPlugin {
    /// The plugin's descriptor.
    pub descriptor: *const PluginDescriptor,
    /// The library holding it, or `None` for one linked in.
    pub library: Option<Arc<dyn Any + Send + Sync>>,
}

// SAFETY: the descriptor is immutable data in a library `library` keeps
// loaded, or in the app itself.
unsafe impl Send for RawPlugin {}
// SAFETY: as above.
unsafe impl Sync for RawPlugin {}

/// A plugin host that hands out raw plugins for the engine plugin.
pub trait RawPluginHost {
    /// Loads a plugin's descriptor; the engine checks it.
    ///
    /// # Errors
    ///
    /// No such plugin, or a library that cannot be loaded.
    fn raw(&mut self, name: &str) -> Result<RawPlugin, PluginError>;
}

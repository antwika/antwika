//! The static plugin host (D-05): plugins compiled into the app,
//! registered by name, checked exactly like native ones.

use antwika_abi::descriptor::PluginDescriptor;
use antwika_abi::host::load_descriptor;
use antwika_abi::runtime::{RawPlugin, RawPluginHost};
use antwika_domain::schema::SchemaHash;
use antwika_ports::plugin_host::{LoadedPlugin, PluginError, PluginHost};
use std::collections::BTreeMap;

/// A function returning a compiled-in plugin's descriptor.
pub type DescriptorFn = fn() -> &'static PluginDescriptor;

/// Plugins compiled into the app.
#[derive(Clone, Debug, Default)]
pub struct StaticHost {
    plugins: BTreeMap<String, DescriptorFn>,
}

impl StaticHost {
    /// A host without plugins.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a plugin under the name compositions use.
    #[must_use]
    pub fn with(mut self, name: &str, descriptor: DescriptorFn) -> Self {
        self.plugins.insert(name.to_string(), descriptor);
        self
    }
}

impl RawPluginHost for StaticHost {
    fn raw(&mut self, name: &str) -> Result<RawPlugin, PluginError> {
        let descriptor = self
            .plugins
            .get(name)
            .ok_or_else(|| PluginError::NotFound(name.to_string()))?;
        Ok(RawPlugin {
            descriptor: descriptor(),
            library: None,
        })
    }
}

impl PluginHost for StaticHost {
    fn load(
        &mut self,
        name: &str,
        schemas: &BTreeMap<String, SchemaHash>,
    ) -> Result<LoadedPlugin, PluginError> {
        let descriptor = self
            .plugins
            .get(name)
            .ok_or_else(|| PluginError::NotFound(name.to_string()))?;
        // SAFETY: a registered descriptor is `'static` and points only at
        // `'static` data.
        unsafe { load_descriptor(descriptor(), schemas, None) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antwika_abi::descriptor::{FfiSlice, FfiStr};

    fn empty() -> &'static PluginDescriptor {
        static DESCRIPTOR: PluginDescriptor = PluginDescriptor {
            abi_version: antwika_abi::ABI_VERSION,
            name: FfiStr::new("empty"),
            version: FfiStr::new("0"),
            schemas: FfiSlice::new(&[]),
            systems: FfiSlice::new(&[]),
        };
        &DESCRIPTOR
    }

    #[test]
    fn loads_registered_plugins_by_name() {
        let mut host = StaticHost::new().with("empty", empty);
        assert_eq!(host.load("empty", &BTreeMap::new()).unwrap().name, "empty");
        assert_eq!(
            host.load("other", &BTreeMap::new()).err(),
            Some(PluginError::NotFound("other".into()))
        );
        assert!(std::ptr::eq(host.raw("empty").unwrap().descriptor, empty()));
        assert!(host.raw("other").is_err());
    }
}

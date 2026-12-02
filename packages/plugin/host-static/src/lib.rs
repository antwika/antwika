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

/// Loads a compiled-in plugin against the schemas it declares itself:
/// for a plugin's own tests, which run its systems without a
/// composition.
///
/// # Errors
///
/// A descriptor the host would refuse.
pub fn load_alone(descriptor: DescriptorFn) -> Result<LoadedPlugin, PluginError> {
    let descriptor = descriptor();
    // SAFETY: as in `StaticHost::load`, the descriptor and all it points
    // at are `'static`.
    let schemas = unsafe { descriptor.schemas.as_slice() }
        .iter()
        // SAFETY: as above.
        .filter_map(|entry| {
            Some((
                unsafe { entry.component.as_str() }?.to_string(),
                SchemaHash(entry.hash),
            ))
        })
        .collect();
    // SAFETY: as above.
    unsafe { load_descriptor(descriptor, &schemas, None) }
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
    use antwika_abi::descriptor::{FfiSlice, FfiStr, SchemaEntry};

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

    #[test]
    fn loads_a_plugin_alone_against_its_own_schemas() {
        fn one_schema() -> &'static PluginDescriptor {
            static SCHEMAS: [SchemaEntry; 1] = [SchemaEntry {
                component: FfiStr::new("A"),
                hash: [7; 32],
            }];
            static DESCRIPTOR: PluginDescriptor = PluginDescriptor {
                abi_version: antwika_abi::ABI_VERSION,
                name: FfiStr::new("one"),
                version: FfiStr::new("0"),
                schemas: FfiSlice::new(&SCHEMAS),
                systems: FfiSlice::new(&[]),
            };
            &DESCRIPTOR
        }
        assert_eq!(load_alone(one_schema).unwrap().name, "one");
        assert_eq!(load_alone(empty).unwrap().systems.len(), 0);
    }
}

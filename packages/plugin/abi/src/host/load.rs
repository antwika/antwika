//! Checks a descriptor against the instance's schemas (D-34).

use super::PluginSystem;
use crate::ABI_VERSION;
use crate::descriptor::{FfiStr, PluginDescriptor};
use antwika_domain::schema::SchemaHash;
use antwika_ports::plugin_host::{LoadedPlugin, PluginError};
use antwika_ports::system::{System, SystemDescriptor};
use std::any::Any;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Checks a plugin's ABI version and schema hashes and wraps its
/// systems. `library` is kept alive by every system.
///
/// # Errors
///
/// A wrong ABI version, a schema that differs from or is missing in
/// `schemas`, or a malformed descriptor.
///
/// # Safety
///
/// Every pointer in `descriptor` must stay valid while `library` lives,
/// or forever when it is `None`.
pub unsafe fn load_descriptor(
    descriptor: &PluginDescriptor,
    schemas: &BTreeMap<String, SchemaHash>,
    library: Option<Arc<dyn Any + Send + Sync>>,
) -> Result<LoadedPlugin, PluginError> {
    // SAFETY: the caller guarantees the descriptor's pointers.
    let text = |value: FfiStr| unsafe { value.as_str() }.map(str::to_string);
    let name = text(descriptor.name).ok_or_else(|| PluginError::Invalid {
        plugin: "?".into(),
        reason: "name is not UTF-8".into(),
    })?;
    let invalid = |reason: &str| PluginError::Invalid {
        plugin: name.clone(),
        reason: reason.into(),
    };
    if descriptor.abi_version != ABI_VERSION {
        return Err(PluginError::AbiVersion {
            plugin: name,
            found: descriptor.abi_version,
            expected: ABI_VERSION,
        });
    }
    let version = text(descriptor.version).ok_or_else(|| invalid("version is not UTF-8"))?;
    // SAFETY: as above.
    for entry in unsafe { descriptor.schemas.as_slice() } {
        let component = text(entry.component).ok_or_else(|| invalid("component is not UTF-8"))?;
        if schemas.get(&component) != Some(&SchemaHash(entry.hash)) {
            return Err(PluginError::SchemaMismatch {
                plugin: name,
                component,
            });
        }
    }
    let mut systems: Vec<Arc<dyn System>> = Vec::new();
    // SAFETY: as above.
    for entry in unsafe { descriptor.systems.as_slice() } {
        let names = |list: crate::descriptor::FfiSlice<FfiStr>| {
            // SAFETY: as above.
            unsafe { list.as_slice() }
                .iter()
                .map(|&value| text(value))
                .collect::<Option<Vec<String>>>()
        };
        let wgsl = text(entry.wgsl).ok_or_else(|| invalid("WGSL is not UTF-8"))?;
        let system = SystemDescriptor {
            name: text(entry.name).ok_or_else(|| invalid("system name is not UTF-8"))?,
            reads: names(entry.reads).ok_or_else(|| invalid("read is not UTF-8"))?,
            writes: names(entry.writes).ok_or_else(|| invalid("write is not UTF-8"))?,
            spawns: names(entry.spawns).ok_or_else(|| invalid("spawn is not UTF-8"))?,
            wgsl: (!wgsl.is_empty()).then_some(wgsl),
            split: entry.split,
        };
        systems.push(Arc::new(PluginSystem::new(system, *entry, library.clone())));
    }
    Ok(LoadedPlugin {
        name,
        version,
        systems,
    })
}

//! The plugin host port.

use crate::system::System;
use antwika_domain::schema::SchemaHash;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Why a plugin could not be loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PluginError {
    /// No plugin by that name was found.
    NotFound(String),
    /// The plugin was built for another ABI version.
    AbiVersion {
        /// The plugin.
        plugin: String,
        /// The version it was built for.
        found: u32,
        /// The version the host speaks.
        expected: u32,
    },
    /// The plugin was built against other schemas (D-34).
    SchemaMismatch {
        /// The plugin.
        plugin: String,
        /// The component whose schema differs or is missing.
        component: String,
    },
    /// The plugin's descriptor is malformed.
    Invalid {
        /// The plugin.
        plugin: String,
        /// What is wrong.
        reason: String,
    },
}

/// A loaded plugin: its name, version and systems.
#[derive(Clone)]
pub struct LoadedPlugin {
    /// The plugin's name.
    pub name: String,
    /// The plugin's version.
    pub version: String,
    /// Its systems.
    pub systems: Vec<Arc<dyn System>>,
}

/// Loads plugins by name and checks them against the instance's schemas.
pub trait PluginHost {
    /// Loads a plugin, refusing it when its ABI version or any schema
    /// hash it was built against differs from `schemas`.
    ///
    /// # Errors
    ///
    /// See [`PluginError`].
    fn load(
        &mut self,
        name: &str,
        schemas: &BTreeMap<String, SchemaHash>,
    ) -> Result<LoadedPlugin, PluginError>;
}

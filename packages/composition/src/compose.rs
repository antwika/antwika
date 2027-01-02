//! Loads and wires an instance.

use crate::{Composition, resolve};
use antwika_abi::runtime::Manifest;
use antwika_domain::schema::{ComponentSchema, SchemaHash};
use antwika_domain::system_config::SystemConfig;
use antwika_domain::template::Template;
use antwika_domain::world::World;
use antwika_ports::data_source::{DataError, DataSource};
use antwika_ports::plugin_host::{PluginError, PluginHost};
use antwika_ports::system::System;
use antwika_use_cases::build::{BuildError, build_world};
use antwika_use_cases::wiring::{Schedule, WiringError, wire};
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

/// A composed instance, ready for tick 0.
#[derive(Clone)]
pub struct Instance {
    /// The composition file's path.
    pub path: String,
    /// What it said.
    pub composition: Composition,
    /// Tick 0.
    pub world: World,
    /// The wired systems.
    pub schedule: Schedule,
    /// Every loaded system, scheduled or not.
    pub systems: Vec<Arc<dyn System>>,
    /// The loaded plugins, as `name version`.
    pub plugins: Vec<String>,
}

/// Why an instance could not be composed. Each names the file or plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ComposeError {
    /// A file could not be read.
    Data(DataError),
    /// A file is not valid.
    Parse {
        /// The file.
        path: String,
        /// What is wrong.
        reason: String,
    },
    /// A plugin was refused.
    Plugin(PluginError),
    /// The world could not be built.
    Build(BuildError),
    /// The wiring rules were broken.
    Wiring(WiringError),
}

impl fmt::Display for ComposeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Data(error) => write!(f, "{}: {}", error.path, error.reason),
            Self::Parse { path, reason } => write!(f, "{path}: {reason}"),
            Self::Plugin(error) => write!(f, "plugin: {error:?}"),
            Self::Build(error) => write!(f, "world: {error:?}"),
            Self::Wiring(error) => write!(f, "wiring: {error:?}"),
        }
    }
}

fn parse<T: DeserializeOwned>(data: &dyn DataSource, path: &str) -> Result<T, ComposeError> {
    let bytes = data.read(path).map_err(ComposeError::Data)?;
    let text = String::from_utf8(bytes).map_err(|_| ComposeError::Parse {
        path: path.to_string(),
        reason: "not UTF-8".into(),
    })?;
    ron::from_str(&text).map_err(|error| ComposeError::Parse {
        path: path.to_string(),
        reason: error.to_string(),
    })
}

fn ron_files(data: &dyn DataSource, dir: &str) -> Result<Vec<String>, ComposeError> {
    Ok(data
        .list(dir)
        .map_err(ComposeError::Data)?
        .into_iter()
        .filter(|name| name.ends_with(".ron"))
        .map(|name| format!("{dir}/{name}"))
        .collect())
}

/// The `.ron` files of every folder in `dirs`, relative to the
/// composition at `path`, folder by folder.
fn folders(
    data: &dyn DataSource,
    path: &str,
    dirs: &[String],
) -> Result<Vec<String>, ComposeError> {
    let mut files = Vec::new();
    for dir in dirs {
        files.extend(ron_files(data, &resolve(path, dir))?);
    }
    Ok(files)
}

/// Reads the composition at `path` and its schemas, templates and world,
/// and builds tick 0. Plugins are not loaded: whoever runs the instance
/// loads the ones the manifest names, and the engine checks them.
///
/// # Errors
///
/// See [`ComposeError`].
pub fn compose_world(path: &str, data: &dyn DataSource) -> Result<(World, Manifest), ComposeError> {
    let composition: Composition = parse(data, path)?;
    let mut schemas: Vec<ComponentSchema> = Vec::new();
    for file in folders(data, path, &composition.schemas)? {
        let bytes = data.read(&file).map_err(ComposeError::Data)?;
        let text = String::from_utf8_lossy(&bytes);
        let schema = antwika_schema::parse_schema(&text).map_err(|error| ComposeError::Parse {
            path: file.clone(),
            reason: error.0,
        })?;
        schemas.push(schema);
    }
    let mut templates: Vec<Template> = folders(data, path, &composition.templates)?
        .iter()
        .map(|file| parse(data, file))
        .collect::<Result<_, _>>()?;
    let world_template: Template = parse(data, &resolve(path, &composition.world))?;
    let root = world_template.name.clone();
    let of_world = world_template.settings.clone();
    let mut inputs: BTreeMap<String, u32> = BTreeMap::new();
    for map in &composition.input_maps {
        let keys: BTreeMap<String, u32> = parse(data, &resolve(path, map))?;
        inputs.extend(keys);
    }
    inputs.extend(composition.inputs.clone());
    templates.push(world_template);
    let world = build_world(
        schemas,
        &templates,
        &root,
        composition.seed,
        with_settings(data, path, &composition, &of_world)?,
    )
    .map_err(ComposeError::Build)?;
    let manifest = Manifest {
        name: composition.name.clone(),
        plugins: composition.plugins.clone(),
        appearance: composition
            .appearance
            .as_deref()
            .map(|relative| resolve(path, relative)),
        sounds: composition
            .sounds
            .as_deref()
            .map(|relative| resolve(path, relative)),
        ticks_per_second: composition.ticks_per_second,
        inputs: inputs.into_iter().collect(),
    };
    Ok((world, manifest))
}

/// The composition's systems, each given the settings of its `settings`
/// files, in order, then those `of_world`, the world's own (D-455), under
/// its own `config`.
fn with_settings(
    data: &dyn DataSource,
    path: &str,
    composition: &Composition,
    of_world: &BTreeMap<String, i64>,
) -> Result<Vec<SystemConfig>, ComposeError> {
    let mut shared: BTreeMap<String, i64> = BTreeMap::new();
    for file in &composition.settings {
        let settings: BTreeMap<String, i64> = parse(data, &resolve(path, file))?;
        shared.extend(settings);
    }
    shared.extend(of_world.clone());
    Ok(composition
        .systems
        .iter()
        .map(|system| {
            let mut config = shared.clone();
            config.extend(system.config.clone());
            SystemConfig {
                config,
                ..system.clone()
            }
        })
        .collect())
}

/// Composes an instance in one go, for tools that link the engine:
/// [`compose_world`], then loading the manifest's plugins through `host`
/// and wiring them.
///
/// # Errors
///
/// See [`ComposeError`].
pub fn compose(
    path: &str,
    data: &dyn DataSource,
    host: &mut dyn PluginHost,
) -> Result<Instance, ComposeError> {
    let composition: Composition = parse(data, path)?;
    let (world, _) = compose_world(path, data)?;
    let hashes: BTreeMap<String, SchemaHash> = world
        .schemas()
        .iter()
        .map(|schema| (schema.name.clone(), schema.hash()))
        .collect();
    let mut systems = Vec::new();
    let mut plugins = Vec::new();
    for name in &composition.plugins {
        let plugin = host.load(name, &hashes).map_err(ComposeError::Plugin)?;
        plugins.push(format!("{} {}", plugin.name, plugin.version));
        systems.extend(plugin.systems);
    }
    let schedule = wire(&world, &systems).map_err(ComposeError::Wiring)?;
    Ok(Instance {
        path: path.to_string(),
        composition,
        world,
        schedule,
        systems,
        plugins,
    })
}

/// Hot swap (D-18): loads the composition's plugins again and wires them
/// against `world`, which keeps its state. The caller swaps between ticks
/// and keeps the old schedule if this fails.
///
/// # Errors
///
/// A plugin that is refused or wiring that breaks a rule.
pub fn rewire(
    instance: &Instance,
    world: &World,
    host: &mut dyn PluginHost,
) -> Result<Schedule, ComposeError> {
    let hashes: BTreeMap<String, SchemaHash> = world
        .schemas()
        .iter()
        .map(|schema| (schema.name.clone(), schema.hash()))
        .collect();
    let mut systems = Vec::new();
    for name in &instance.composition.plugins {
        systems.extend(
            host.load(name, &hashes)
                .map_err(ComposeError::Plugin)?
                .systems,
        );
    }
    wire(world, &systems).map_err(ComposeError::Wiring)
}

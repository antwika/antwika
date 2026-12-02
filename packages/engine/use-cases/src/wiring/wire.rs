//! Checks the wiring rules and builds a schedule.

use super::schedule::DEFAULT_MIN_CHUNK;
use super::{Schedule, ScheduledSystem, WiringError};
use antwika_domain::system_config::Placement;
use antwika_domain::world::World;
use antwika_ports::system::System;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Wires the systems the world's configuration names, from the loaded
/// systems. Loaded systems the configuration does not name are not
/// scheduled.
///
/// # Errors
///
/// The first broken rule, by system name.
pub fn wire(world: &World, loaded: &[Arc<dyn System>]) -> Result<Schedule, WiringError> {
    let mut by_name: BTreeMap<&str, &Arc<dyn System>> = BTreeMap::new();
    for system in loaded {
        let name = system.descriptor().name.as_str();
        if by_name.insert(name, system).is_some() {
            return Err(WiringError::DuplicateSystem(name.to_string()));
        }
    }
    let mut writers: BTreeMap<u32, &str> = BTreeMap::new();
    let mut systems = Vec::new();
    for config in world.systems() {
        let system = *by_name
            .get(config.name.as_str())
            .ok_or_else(|| WiringError::UnknownSystem(config.name.clone()))?;
        let descriptor = system.descriptor();
        let resolve = |names: &[String]| {
            names
                .iter()
                .map(|component| {
                    world
                        .component_id(component)
                        .ok_or_else(|| WiringError::UnknownComponent {
                            system: descriptor.name.clone(),
                            component: component.clone(),
                        })
                })
                .collect::<Result<Vec<u32>, WiringError>>()
        };
        let reads = resolve(&descriptor.reads)?;
        let writes = resolve(&descriptor.writes)?;
        let commands = [writes.clone(), resolve(&descriptor.spawns)?].concat();
        for (&id, component) in writes.iter().zip(&descriptor.writes) {
            if let Some(first) = writers.insert(id, &config.name) {
                return Err(WiringError::TwoWriters {
                    component: component.clone(),
                    first: first.to_string(),
                    second: config.name.clone(),
                });
            }
        }
        if config.run_on == Placement::Gpu && descriptor.wgsl.is_none() {
            return Err(WiringError::NoGpuKernel(config.name.clone()));
        }
        systems.push(ScheduledSystem {
            system: Arc::clone(system),
            reads,
            writes,
            commands,
            config: config.clone(),
        });
    }
    Ok(Schedule {
        systems,
        schemas: world.schemas().to_vec(),
        min_chunk: DEFAULT_MIN_CHUNK,
    })
}

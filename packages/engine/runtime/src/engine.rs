//! One running instance.

use antwika_abi::descriptor::PluginDescriptor;
use antwika_abi::host::load_descriptor;
use antwika_domain::schema::SchemaHash;
use antwika_domain::snapshot::{decode, encode};
use antwika_domain::world::World;
use antwika_ports::compute::Compute;
use antwika_ports::system::System;
use antwika_use_cases::tick::tick;
use antwika_use_cases::wiring::{Schedule, wire};
use std::collections::BTreeMap;
use std::sync::Arc;

/// A world, the systems it may use, and how they are wired.
pub struct Engine {
    world: World,
    systems: Vec<Arc<dyn System>>,
    schedule: Option<Schedule>,
    compute: Option<Box<dyn Compute>>,
}

impl Engine {
    /// An instance at a snapshot's state, without systems.
    ///
    /// # Errors
    ///
    /// Bytes that are not a snapshot.
    pub fn new(snapshot: &[u8]) -> Result<Self, String> {
        let world = decode(snapshot).map_err(|error| format!("snapshot: {error:?}"))?;
        Ok(Self {
            world,
            systems: Vec::new(),
            schedule: None,
            compute: None,
        })
    }

    /// Adds a plugin's systems, refusing it when its ABI version or
    /// schemas differ (D-34). Wire again afterwards.
    ///
    /// # Errors
    ///
    /// The plugin's refusal.
    ///
    /// # Safety
    ///
    /// The descriptor must stay valid until the systems are cleared.
    pub unsafe fn add_plugin(&mut self, descriptor: &PluginDescriptor) -> Result<(), String> {
        let hashes: BTreeMap<String, SchemaHash> = self
            .world
            .schemas()
            .iter()
            .map(|schema| (schema.name.clone(), schema.hash()))
            .collect();
        // SAFETY: the caller keeps the descriptor valid.
        let plugin = unsafe { load_descriptor(descriptor, &hashes, None) }
            .map_err(|error| format!("plugin: {error:?}"))?;
        self.systems.extend(plugin.systems);
        self.schedule = None;
        Ok(())
    }

    /// Removes every system.
    pub fn clear_plugins(&mut self) {
        self.systems.clear();
        self.schedule = None;
    }

    /// Wires the systems the state configures.
    ///
    /// # Errors
    ///
    /// A broken wiring rule.
    pub fn wire(&mut self) -> Result<(), String> {
        self.schedule =
            Some(wire(&self.world, &self.systems).map_err(|error| format!("wiring: {error:?}"))?);
        Ok(())
    }

    /// Gives systems placed on the GPU a GPU.
    pub fn set_compute(&mut self, compute: Box<dyn Compute>) {
        self.compute = Some(compute);
    }

    /// Runs `count` ticks.
    ///
    /// # Errors
    ///
    /// Not wired, or a tick that fails; the state stays at the last
    /// good tick.
    pub fn tick(&mut self, count: u64) -> Result<(), String> {
        let schedule = self.schedule.as_ref().ok_or("wire the systems first")?;
        for _ in 0..count {
            tick(&mut self.world, schedule, self.compute.as_deref())
                .map_err(|error| format!("tick: {error:?}"))?;
        }
        Ok(())
    }

    /// The state, as snapshot bytes.
    #[must_use]
    pub fn snapshot(&self) -> Vec<u8> {
        encode(&self.world)
    }

    /// Replaces the state with a snapshot's and wires the systems to it;
    /// keeps the old state if either fails.
    ///
    /// # Errors
    ///
    /// Bytes that are not a snapshot, or wiring that fails for it.
    pub fn load(&mut self, snapshot: &[u8]) -> Result<(), String> {
        let world = decode(snapshot).map_err(|error| format!("snapshot: {error:?}"))?;
        let schedule = wire(&world, &self.systems).map_err(|error| format!("wiring: {error:?}"))?;
        self.world = world;
        self.schedule = Some(schedule);
        Ok(())
    }
}

//! One running instance.

use antwika_abi::descriptor::PluginDescriptor;
use antwika_abi::host::load_descriptor;
use antwika_abi::runtime::Delta;
use antwika_domain::input::InputEvent;
use antwika_domain::schema::SchemaHash;
use antwika_domain::snapshot::{decode, encode};
use antwika_domain::world::World;
use antwika_ports::compute::Compute;
use antwika_ports::system::System;
use antwika_use_cases::tick::{Timings, tick_timed};
use antwika_use_cases::wiring::{Schedule, wire};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// A world, the systems it may use, and how they are wired.
pub struct Engine {
    world: World,
    systems: Vec<Arc<dyn System>>,
    schedule: Option<Schedule>,
    /// What changed since the last [`Engine::delta`].
    changed: Changed,
    compute: Option<Box<dyn Compute>>,
    /// The time each system and step took since [`Engine::timings`]
    /// was last asked (D-427).
    timings: Timings,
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
            changed: Changed::Everything,
            timings: Timings::default(),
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
            let report = tick_timed(
                &mut self.world,
                schedule,
                self.compute.as_deref(),
                &mut self.timings,
            )
            .map_err(|error| format!("tick: {error:?}"))?;
            match &mut self.changed {
                Changed::Columns(ids) if report.applied == 0 => {
                    ids.extend(
                        schedule
                            .systems()
                            .iter()
                            .flat_map(|system| system.writes.iter().copied()),
                    );
                }
                changed => *changed = Changed::Everything,
            }
        }
        Ok(())
    }

    /// The time each system and step took since the last call, a line
    /// each: its name, a tab, its nanoseconds, a tab, its runs; and counts
    /// again from now (D-427).
    pub fn timings(&mut self) -> String {
        std::mem::take(&mut self.timings)
            .spent
            .into_iter()
            .map(|(name, (took, runs))| format!("{name}\t{}\t{runs}\n", took.as_nanos()))
            .collect()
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
        self.changed = Changed::Everything;
        Ok(())
    }

    /// Queues an input event for the tick it names.
    pub fn push_input(&mut self, event: InputEvent) {
        self.world.push_inputs([event]);
    }

    /// What changed since the last call: the values of the columns ticks
    /// wrote, or everything after a load or a structural change.
    pub fn delta(&mut self) -> Delta {
        match std::mem::replace(&mut self.changed, Changed::Columns(BTreeSet::new())) {
            Changed::Everything => Delta::Everything(encode(&self.world)),
            Changed::Columns(ids) => Delta::Values {
                tick: self.world.tick(),
                columns: ids
                    .into_iter()
                    .filter_map(|id| self.world.set(id).map(|set| (id, set.values().to_vec())))
                    .collect(),
            },
        }
    }
}

/// Changes waiting for the next delta.
enum Changed {
    Everything,
    Columns(BTreeSet<u32>),
}

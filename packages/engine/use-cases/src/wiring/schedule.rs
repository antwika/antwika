//! A wired instance's systems.

use antwika_domain::schema::ComponentSchema;
use antwika_domain::system_config::{Placement, SystemConfig, Threads};
use antwika_ports::system::System;
use std::sync::Arc;

/// A system with its components resolved to ids and its configuration.
#[derive(Clone)]
pub struct ScheduledSystem {
    /// The system.
    pub system: Arc<dyn System>,
    /// The ids of the components it reads, in declared order.
    pub reads: Vec<u32>,
    /// The ids of the components it writes, in declared order.
    pub writes: Vec<u32>,
    /// The ids its commands name components by: its writes, then the
    /// components it only spawns with (D-69).
    pub commands: Vec<u32>,
    /// For each write, how a merged component's words merge; empty for
    /// a component that is not merged (D-71).
    pub merges: Vec<Vec<u32>>,
    /// Its configuration.
    pub config: SystemConfig,
}

/// The checked systems of an instance, sorted by name.
#[derive(Clone)]
pub struct Schedule {
    pub(crate) systems: Vec<ScheduledSystem>,
    pub(crate) schemas: Vec<ComponentSchema>,
    pub(crate) min_chunk: usize,
    pub(crate) parallel_from: usize,
}

/// The smallest number of values worth a thread of its own.
pub const DEFAULT_MIN_CHUNK: usize = 4096;

/// The fewest entities a world holds for its systems to run each on a
/// thread of its own, all at once (D-126).
pub const DEFAULT_PARALLEL_FROM: usize = 1024;

impl Schedule {
    /// The scheduled systems, sorted by name.
    #[must_use]
    pub fn systems(&self) -> &[ScheduledSystem] {
        &self.systems
    }

    /// Sets the smallest chunk a CPU kernel run gets, in values. Tests
    /// use small chunks to exercise splitting.
    #[must_use]
    pub fn with_min_chunk(mut self, values: usize) -> Self {
        self.min_chunk = values.max(1);
        self
    }

    /// Sets the fewest entities for which systems run side by side.
    #[must_use]
    pub fn with_parallel_from(mut self, entities: usize) -> Self {
        self.parallel_from = entities;
        self
    }

    /// The same schedule with every system on the CPU, or every system
    /// that has a GPU kernel on the GPU, for parity runs.
    #[must_use]
    pub fn placed(mut self, placement: Placement) -> Self {
        for scheduled in &mut self.systems {
            let has_gpu = scheduled.system.descriptor().wgsl.is_some();
            scheduled.config.run_on = match placement {
                Placement::Gpu if has_gpu => Placement::Gpu,
                _ => Placement::Cpu,
            };
        }
        self
    }

    /// The same schedule with every system limited to `threads`.
    #[must_use]
    pub fn threaded(mut self, threads: Threads) -> Self {
        for scheduled in &mut self.systems {
            scheduled.config.threads = threads;
        }
        self
    }

    /// The same schedule with systems in reverse order, to prove order
    /// does not matter.
    #[must_use]
    pub fn reversed(mut self) -> Self {
        self.systems.reverse();
        self
    }
}

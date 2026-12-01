//! Computes tick N+1 from tick N.

use super::TickError;
use crate::wiring::{Schedule, ScheduledSystem};
use antwika_domain::command::Command;
use antwika_domain::storage::{ColumnRef, SparseSet};
use antwika_domain::system_config::{Placement, Threads};
use antwika_domain::world::{ApplyReport, World};
use antwika_ports::compute::Compute;
use antwika_ports::system::{ColumnWrite, KernelInput, KernelOutput};
use std::num::NonZero;
use std::thread::{Scope, ScopedJoinHandle};

/// The next world and what applying its commands did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TickOutcome {
    /// The world at tick N+1.
    pub world: World,
    /// The commands applied and rejected.
    pub report: ApplyReport,
}

type Job<'scope> = ScopedJoinHandle<'scope, Result<Vec<Command>, TickError>>;

/// Computes the next tick. Systems and chunks may run on several
/// threads; the result is the same as running them one by one in any
/// order.
///
/// # Errors
///
/// A schedule for other schemas, a failed kernel, or a GPU placement
/// without `compute`. When several kernels fail, the first in schedule
/// order is reported.
pub fn run_tick(
    world: &World,
    schedule: &Schedule,
    compute: Option<&dyn Compute>,
) -> Result<TickOutcome, TickError> {
    if schedule.schemas != world.schemas() {
        return Err(TickError::ScheduleMismatch);
    }
    let mut next = world.clone();
    let views: Vec<ColumnRef<'_>> = world.sets().iter().map(SparseSet::view).collect();
    let reads: Vec<Vec<ColumnRef<'_>>> = schedule
        .systems
        .iter()
        .map(|scheduled| {
            scheduled
                .reads
                .iter()
                .filter_map(|&id| views.get(index(id)).copied())
                .collect()
        })
        .collect();
    let mut free: Vec<Option<&mut SparseSet>> = next.sets_mut().iter_mut().map(Some).collect();
    let writes: Vec<Vec<&mut SparseSet>> = schedule
        .systems
        .iter()
        .map(|scheduled| {
            scheduled
                .writes
                .iter()
                .filter_map(|&id| free.get_mut(index(id)).and_then(Option::take))
                .collect()
        })
        .collect();
    let context = Context {
        world,
        min_chunk: schedule.min_chunk,
        compute,
    };
    let results: Vec<Result<Vec<Command>, TickError>> = std::thread::scope(|scope| {
        let pending: Vec<Vec<Pending<'_, '_>>> = schedule
            .systems
            .iter()
            .zip(&reads)
            .zip(writes)
            .map(|((scheduled, reads), writes)| context.start(scope, scheduled, reads, writes))
            .collect();
        pending.into_iter().flatten().map(Pending::finish).collect()
    });
    let mut commands = Vec::new();
    for result in results {
        commands.extend(result?);
    }
    let report = next.apply(commands);
    next.advance();
    Ok(TickOutcome {
        world: next,
        report,
    })
}

/// Runs `ticks` ticks.
///
/// # Errors
///
/// The first tick that fails.
pub fn run_ticks(
    mut world: World,
    schedule: &Schedule,
    compute: Option<&dyn Compute>,
    ticks: u64,
) -> Result<World, TickError> {
    for _ in 0..ticks {
        world = run_tick(&world, schedule, compute)?.world;
    }
    Ok(world)
}

struct Context<'w> {
    world: &'w World,
    min_chunk: usize,
    compute: Option<&'w dyn Compute>,
}

enum Pending<'scope, 'env> {
    Done(Result<Vec<Command>, TickError>),
    Running(Job<'scope>, std::marker::PhantomData<&'env ()>),
}

impl Pending<'_, '_> {
    fn finish(self) -> Result<Vec<Command>, TickError> {
        match self {
            Self::Done(result) => result,
            Self::Running(job, _) => job
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
        }
    }
}

impl<'w> Context<'w> {
    fn input<'a>(
        &self,
        scheduled: &'a ScheduledSystem,
        reads: &'a [ColumnRef<'a>],
    ) -> KernelInput<'a>
    where
        'w: 'a,
    {
        KernelInput {
            tick: self.world.tick(),
            seed: self.world.seed(),
            generations: self.world.entities().generations(),
            reads,
            write_ids: &scheduled.writes,
            config: &scheduled.config.config,
            inputs: self.world.current_inputs(),
        }
    }

    fn start<'scope, 'env>(
        &self,
        scope: &'scope Scope<'scope, 'env>,
        scheduled: &'env ScheduledSystem,
        reads: &'env [ColumnRef<'env>],
        writes: Vec<&'env mut SparseSet>,
    ) -> Vec<Pending<'scope, 'env>>
    where
        'w: 'env,
    {
        let input = self.input(scheduled, reads);
        let name = scheduled.system.descriptor().name.clone();
        if scheduled.config.run_on == Placement::Gpu {
            let result = match (self.compute, &scheduled.system.descriptor().wgsl) {
                (Some(compute), Some(wgsl)) => {
                    let mut output = KernelOutput {
                        writes: writes.into_iter().map(whole).collect(),
                        commands: Vec::new(),
                    };
                    compute
                        .run(wgsl, &input, &mut output)
                        .map(|()| output.commands)
                        .map_err(|error| TickError::Compute {
                            system: name,
                            error,
                        })
                }
                _ => Err(TickError::NoCompute(name)),
            };
            return vec![Pending::Done(result)];
        }
        let chunks = split(
            writes,
            thread_budget(scheduled.config.threads),
            self.min_chunk,
        );
        let single = chunks.len() == 1;
        chunks
            .into_iter()
            .map(|writes| {
                let system = &scheduled.system;
                let name = name.clone();
                let job = move || {
                    let mut output = KernelOutput {
                        writes,
                        commands: Vec::new(),
                    };
                    system
                        .run_cpu(&input, &mut output)
                        .map(|()| output.commands)
                        .map_err(|error| TickError::Kernel {
                            system: name,
                            error,
                        })
                };
                if single {
                    Pending::Done(job())
                } else {
                    Pending::Running(scope.spawn(job), std::marker::PhantomData)
                }
            })
            .collect()
    }
}

fn whole(set: &mut SparseSet) -> ColumnWrite<'_> {
    let words = set.words();
    let (slots, values) = set.split_mut();
    ColumnWrite {
        words,
        slots,
        values,
    }
}

/// Splits the written columns into chunks of the same slots. Columns are
/// split only when they all own the same slots, have values, and are
/// big enough to be worth it.
fn split(
    writes: Vec<&mut SparseSet>,
    threads: usize,
    min_chunk: usize,
) -> Vec<Vec<ColumnWrite<'_>>> {
    let len = writes.first().map_or(0, |set| set.len());
    let splittable = writes
        .iter()
        .all(|set| set.words() > 0 && set.slots() == writes[0].slots());
    let chunk = len.div_ceil(threads.max(1)).max(min_chunk);
    if threads <= 1 || !splittable || len <= chunk {
        return vec![writes.into_iter().map(whole).collect()];
    }
    let mut chunks: Vec<Vec<ColumnWrite<'_>>> = Vec::new();
    for set in writes {
        let words = set.words();
        let (slots, values) = set.split_mut();
        let parts = slots
            .chunks(chunk)
            .zip(values.chunks_mut(chunk.saturating_mul(index(words))));
        for (position, (slots, values)) in parts.enumerate() {
            if chunks.len() <= position {
                chunks.push(Vec::new());
            }
            chunks[position].push(ColumnWrite {
                words,
                slots,
                values,
            });
        }
    }
    chunks
}

#[cfg(target_arch = "wasm32")]
fn thread_budget(_: Threads) -> usize {
    1
}

#[cfg(not(target_arch = "wasm32"))]
fn thread_budget(threads: Threads) -> usize {
    match threads {
        Threads::Auto => std::thread::available_parallelism().map_or(1, NonZero::get),
        Threads::Count(count) => index(count).max(1),
    }
}

fn index(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

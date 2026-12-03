//! Computes tick N+1 from tick N.

use super::TickError;
use crate::wiring::{Schedule, ScheduledSystem};
use antwika_domain::command::Command;
use antwika_domain::schema::{ComponentSchema, FieldKind, Merge};
use antwika_domain::storage::{ColumnRef, SparseSet};
use antwika_domain::system_config::{Placement, Threads};
use antwika_domain::world::{ApplyReport, Undo, World};
use antwika_ports::compute::Compute;
use antwika_ports::system::{ColumnWrite, KernelInput, KernelOutput};
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::thread::{Scope, ScopedJoinHandle};

type Job<'scope> = ScopedJoinHandle<'scope, Result<Vec<Command>, TickError>>;

/// Computes the next tick in place. Systems read the frozen columns of
/// tick N and write copies of their own columns, which replace the old
/// ones only when every kernel succeeded; columns no system writes are
/// never copied. Systems and chunks may run on several threads; the
/// result is the same as running them one by one in any order.
///
/// # Errors
///
/// A schedule for other schemas, a failed kernel, a GPU placement
/// without `compute`, or a conserved field whose total the tick would
/// change (D-79). When several kernels fail, the first in schedule order
/// is reported. The world is unchanged on error.
pub fn tick(
    world: &mut World,
    schedule: &Schedule,
    compute: Option<&dyn Compute>,
) -> Result<ApplyReport, TickError> {
    if schedule.schemas != world.schemas() {
        return Err(TickError::ScheduleMismatch);
    }
    // The systems that run this tick; the others copy nothing and run
    // nothing (D-97).
    let due: Vec<bool> = schedule
        .systems
        .iter()
        .map(|scheduled| scheduled.config.runs_at(world.tick()))
        .collect();
    // Each running system's copy of its columns; a merged component's
    // starts with the values that change nothing (D-71).
    let mut columns: Vec<Vec<(u32, SparseSet)>> = schedule
        .systems
        .iter()
        .zip(&due)
        .map(|(scheduled, &due)| {
            if !due {
                return Vec::new();
            }
            scheduled
                .writes
                .iter()
                .zip(&scheduled.merges)
                .filter_map(|(&id, merge)| {
                    let mut set = world.set(id)?.clone();
                    fill_identity(&mut set, merge);
                    Some((id, set))
                })
                .collect()
        })
        .collect();
    let results: Vec<Result<Vec<Command>, TickError>> = {
        let frozen: &World = world;
        let views: Vec<ColumnRef<'_>> = frozen.sets().iter().map(SparseSet::view).collect();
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
        let writes: Vec<Vec<(&mut SparseSet, &[u32])>> = columns
            .iter_mut()
            .zip(&schedule.systems)
            .map(|(columns, scheduled)| {
                columns
                    .iter_mut()
                    .map(|(_, set)| set)
                    .zip(scheduled.merges.iter().map(Vec::as_slice))
                    .collect()
            })
            .collect();
        let context = Context {
            world: frozen,
            frame: antwika_ports::system::fresh_frame(),
            min_chunk: schedule.min_chunk,
            compute,
        };
        std::thread::scope(|scope| {
            let pending: Vec<Vec<Pending<'_, '_>>> = schedule
                .systems
                .iter()
                .zip(&reads)
                .zip(writes)
                .zip(&due)
                .filter(|(_, due)| **due)
                .map(|(((scheduled, reads), writes), _)| {
                    context.start(scope, scheduled, reads, writes)
                })
                .collect();
            pending.into_iter().flatten().map(Pending::finish).collect()
        })
    };
    let mut commands = Vec::new();
    for result in results {
        commands.extend(result?);
    }
    // What the conservation law holds to, and what the tick changed,
    // to put back should it break the law: only the storage it replaces
    // and the commands touch, never the whole world (D-96).
    let conserved = totals(world);
    let mut undo = (!conserved.is_empty()).then(Undo::default);
    let mut replace = |world: &mut World, id: u32, set: SparseSet| {
        let old = world.replace_set(id, set);
        if let (Some(undo), Some(old)) = (undo.as_mut(), old) {
            undo.keep(id, old);
        }
    };
    // A merged component's contributions, combined word by word.
    let mut contributions: BTreeMap<u32, (SparseSet, Vec<SparseSet>)> = BTreeMap::new();
    for (id, set) in columns.into_iter().flatten() {
        let merged = world
            .schemas()
            .get(index(id))
            .is_some_and(ComponentSchema::merged);
        match contributions.entry(id) {
            Entry::Occupied(mut first) if merged => first.get_mut().1.push(set),
            Entry::Vacant(first) if merged => {
                first.insert((set, Vec::new()));
            }
            _ => replace(world, id, set),
        }
    }
    // A merged component none of whose writers ran this tick holds no
    // contributions: the values that change nothing.
    let resting: BTreeMap<u32, &[u32]> = schedule
        .systems
        .iter()
        .flat_map(|scheduled| scheduled.writes.iter().zip(&scheduled.merges))
        .filter(|(id, merge)| !merge.is_empty() && !contributions.contains_key(id))
        .map(|(&id, merge)| (id, merge.as_slice()))
        .collect();
    for (id, merge) in resting {
        let mut set = world.sets()[index(id)].clone();
        fill_identity(&mut set, merge);
        replace(world, id, set);
    }
    for (id, (first, others)) in contributions {
        let codes = world.schemas()[index(id)].word_merges();
        let set = merge_sets(first, &others, &codes);
        replace(world, id, set);
    }
    let Some(mut undo) = undo else {
        let report = world.apply(commands);
        world.advance();
        return Ok(report);
    };
    let report = world.apply_keeping(commands, &mut undo);
    let broken = conserved
        .into_iter()
        .zip(totals(world))
        .find(|(was, now)| was.2 != now.2);
    if let Some(((component, field, before), (.., after))) = broken {
        world.undo(undo);
        return Err(TickError::Unconserved {
            component,
            field,
            before,
            after,
        });
    }
    world.advance();
    Ok(report)
}

/// The total over every entity of each conserved field, by component
/// and field, in schema order (D-79).
fn totals(world: &World) -> Vec<(String, String, i128)> {
    world
        .schemas()
        .iter()
        .zip(world.sets())
        .flat_map(|(schema, set)| {
            let words = usize::try_from(set.words()).unwrap_or(1).max(1);
            schema
                .conserved()
                .into_iter()
                .map(move |(field, offset, kind)| {
                    let at = usize::try_from(offset).unwrap_or(0);
                    let total = set
                        .values()
                        .chunks(words)
                        .filter_map(|value| value.get(at))
                        .map(|&word| match kind {
                            FieldKind::U32 => i128::from(word),
                            _ => i128::from(word.cast_signed()),
                        })
                        .sum();
                    (schema.name.clone(), field.to_string(), total)
                })
        })
        .collect()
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
        tick(&mut world, schedule, compute)?;
    }
    Ok(world)
}

struct Context<'w> {
    world: &'w World,
    frame: u64,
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
            lineage: self.world.lineage(),
            frame: self.frame,
            generations: self.world.entities().generations(),
            reads,
            write_ids: &scheduled.commands,
            config: &scheduled.config.config,
            inputs: self.world.current_inputs(),
        }
    }

    fn start<'scope, 'env>(
        &self,
        scope: &'scope Scope<'scope, 'env>,
        scheduled: &'env ScheduledSystem,
        reads: &'env [ColumnRef<'env>],
        writes: Vec<(&'env mut SparseSet, &'env [u32])>,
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
        let threads = if scheduled.system.descriptor().split {
            thread_budget(scheduled.config.threads)
        } else {
            1
        };
        let chunks = split(writes, threads, self.min_chunk);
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

fn whole<'a>((set, merge): (&'a mut SparseSet, &'a [u32])) -> ColumnWrite<'a> {
    let words = set.words();
    let (slots, values) = set.split_mut();
    ColumnWrite {
        words,
        slots,
        values,
        merge,
    }
}

/// The rule and kind of each word of a value, from its merge codes;
/// none for a component that is not merged, every word for one that is.
fn word_rules(codes: &[u32]) -> Vec<(Merge, FieldKind)> {
    codes
        .iter()
        .filter_map(|&code| Merge::from_word_code(code))
        .collect()
}

/// Fills a merged column with the values that change nothing; leaves
/// any other as it is.
fn fill_identity(set: &mut SparseSet, codes: &[u32]) {
    let rules = word_rules(codes);
    for (value, (merge, kind)) in set.values_mut().iter_mut().zip(rules.iter().cycle()) {
        *value = merge.identity(*kind);
    }
}

/// The contributions of every system to a merged component, combined
/// word by word. They all own the same slots: tick N's.
fn merge_sets(mut merged: SparseSet, others: &[SparseSet], codes: &[u32]) -> SparseSet {
    let rules = word_rules(codes);
    let others: Vec<&[u32]> = others.iter().map(SparseSet::values).collect();
    for ((at, value), (merge, kind)) in merged
        .values_mut()
        .iter_mut()
        .enumerate()
        .zip(rules.iter().cycle())
    {
        let all = others.iter().filter_map(|values| values.get(at)).copied();
        *value = merge.total(*kind, all.chain([*value]));
    }
    merged
}

/// Splits the written columns into chunks of the same slots. Columns are
/// split only when they all own the same slots, have values, and are
/// big enough to be worth it.
fn split<'a>(
    writes: Vec<(&'a mut SparseSet, &'a [u32])>,
    threads: usize,
    min_chunk: usize,
) -> Vec<Vec<ColumnWrite<'a>>> {
    let len = writes.first().map_or(0, |(set, _)| set.len());
    let splittable = writes
        .iter()
        .all(|(set, _)| set.words() > 0 && set.slots() == writes[0].0.slots());
    let chunk = len.div_ceil(threads.max(1)).max(min_chunk);
    if threads <= 1 || !splittable || len <= chunk {
        return vec![writes.into_iter().map(whole).collect()];
    }
    let mut chunks: Vec<Vec<ColumnWrite<'_>>> = Vec::new();
    for (set, merge) in writes {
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
                merge,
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
        Threads::Auto => std::thread::available_parallelism().map_or(1, std::num::NonZero::get),
        Threads::Count(count) => index(count).max(1),
    }
}

fn index(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

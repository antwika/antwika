//! Computes tick N+1 from tick N.

use super::TickError;
use crate::wiring::{Schedule, ScheduledSystem};
use antwika_domain::command::Command;
use antwika_domain::cores;
use antwika_domain::schema::{ComponentSchema, FieldKind, Merge};
use antwika_domain::storage::{ColumnRef, SparseSet};
use antwika_domain::system_config::{Placement, Threads};
use antwika_domain::world::{ApplyReport, Undo, World};
use antwika_ports::compute::Compute;
use antwika_ports::system::{ColumnWrite, KernelInput, KernelOutput};
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{self, Poll};
use std::time::Duration;

/// A moment to time from: the machine's clock, which the web does not
/// have but as its host lends one (D-480); without, every span is none
/// there and the systems keep the order they were given.
#[derive(Clone, Copy)]
struct Clock(
    #[cfg(not(target_arch = "wasm32"))] std::time::Instant,
    #[cfg(target_arch = "wasm32")] Duration,
);

impl Clock {
    /// Now.
    fn now() -> Self {
        Self(
            #[cfg(not(target_arch = "wasm32"))]
            std::time::Instant::now(),
            #[cfg(target_arch = "wasm32")]
            cores::machine().map_or(Duration::ZERO, cores::Machine::now),
        )
    }

    /// The time since it was taken.
    fn elapsed(self) -> Duration {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.0.elapsed()
        }
        #[cfg(target_arch = "wasm32")]
        {
            Self::now().0.saturating_sub(self.0)
        }
    }
}

/// Where the time of ticks went, by system, and by the engine's own
/// steps, in brackets: applying commands, and checking what is conserved
/// (D-126). Never part of a world's state.
#[derive(Debug, Default)]
pub struct Timings {
    /// Each name's total time, and how many runs it is of.
    pub spent: BTreeMap<String, (Duration, u64)>,
}

impl Timings {
    /// Adds a run of `name` that took `took`.
    pub fn add(&mut self, name: &str, took: Duration) {
        let entry = self.spent.entry(name.to_string()).or_default();
        entry.0 = entry.0.saturating_add(took);
        entry.1 = entry.1.saturating_add(1);
    }

    /// The names by the time they took, most first.
    #[must_use]
    pub fn ranked(&self) -> Vec<(&str, Duration, u64)> {
        let mut ranked: Vec<(&str, Duration, u64)> = self
            .spent
            .iter()
            .map(|(name, &(took, runs))| (name.as_str(), took, runs))
            .collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        ranked
    }
}

/// The fewest entities a world holds for threads that wait to lend their
/// cores (D-455): some eight hundred dwarves.
const LEND_FROM: usize = 65536;

/// A system's run, or a chunk of one, still to do.
type Job<'env> = Box<dyn FnOnce() -> Result<Vec<Command>, TickError> + Send + 'env>;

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
    timed_tick(world, schedule, compute, None, None)
}

/// [`tick`], adding the time each system and step took to `timings`.
///
/// # Errors
///
/// As [`tick`].
pub fn tick_timed(
    world: &mut World,
    schedule: &Schedule,
    compute: Option<&dyn Compute>,
    timings: &mut Timings,
) -> Result<ApplyReport, TickError> {
    let shared = Mutex::new(std::mem::take(timings));
    let result = timed_tick(world, schedule, compute, Some(&shared), None);
    *timings = shared.into_inner().unwrap_or_default();
    result
}

/// [`tick_timed`], putting in `commands` those the tick applied, as its
/// systems gave them (D-455): applied in turn to a copy of the world as
/// it was, they change which of its entities have which components as
/// the tick did. On an error they are not the tick's: it did nothing.
///
/// # Errors
///
/// As [`tick`].
pub fn tick_recorded(
    world: &mut World,
    schedule: &Schedule,
    compute: Option<&dyn Compute>,
    timings: &mut Timings,
    commands: &mut Vec<Command>,
) -> Result<ApplyReport, TickError> {
    let shared = Mutex::new(std::mem::take(timings));
    let result = timed_tick(world, schedule, compute, Some(&shared), Some(commands));
    *timings = shared.into_inner().unwrap_or_default();
    result
}

/// Adds the time since `began` to `timings` under `name`, if there are
/// any.
fn since(timings: Option<&Mutex<Timings>>, name: &str, began: Clock) {
    timings
        .into_iter()
        .flat_map(Mutex::lock)
        .for_each(|mut timings| timings.add(name, began.elapsed()));
}

/// Times `step` into `timings` under `name`, if there are any.
fn timed<T>(timings: Option<&Mutex<Timings>>, name: &str, step: impl FnOnce() -> T) -> T {
    let Some(timings) = timings else {
        return step();
    };
    let began = Clock::now();
    let result = step();
    let took = began.elapsed();
    timings
        .lock()
        .into_iter()
        .for_each(|mut timings| timings.add(name, took));
    result
}

fn timed_tick(
    world: &mut World,
    schedule: &Schedule,
    compute: Option<&dyn Compute>,
    timings: Option<&Mutex<Timings>>,
    record: Option<&mut Vec<Command>>,
) -> Result<ApplyReport, TickError> {
    let worked = at_once(computed(world, schedule, compute, timings, false))?;
    applied(world, schedule, worked, timings, record)
}

/// What the systems of a tick worked out from the world as it was, not
/// yet put into it (D-462): each system's copy of the columns it writes,
/// and the commands they gave.
pub struct Computed {
    columns: Vec<Vec<(u32, SparseSet)>>,
    commands: Vec<Command>,
}

/// A pause in a tick worked out a piece at a time (D-462): not ready
/// the first time it is asked, ready the next.
#[derive(Default)]
struct Breath(bool);

impl Future for Breath {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, _: &mut task::Context<'_>) -> Poll<()> {
        let rested = std::mem::replace(&mut self.0, true);
        if rested {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    }
}

/// `work` done at once: asked until it is ready. A tick not worked out
/// in pieces never pauses, and is ready the first time.
fn at_once<T>(work: impl Future<Output = T>) -> T {
    let mut work = std::pin::pin!(work);
    let mut asked = task::Context::from_waker(task::Waker::noop());
    loop {
        if let Poll::Ready(done) = work.as_mut().poll(&mut asked) {
            return done;
        }
    }
}

/// A tick being worked out a piece at a time (D-462): one system's run
/// each time it is stepped, from the world as it was when it began,
/// which nothing changes meanwhile. A host with one thread to draw and
/// to tick on, a page in a browser, steps it between its frames, a few
/// milliseconds each, where a whole tick at once held a frame up for
/// tens. The result is the same as the tick worked out at once.
pub struct Slices(Pin<Box<dyn Future<Output = Result<Computed, TickError>>>>);

impl Slices {
    /// Begins the tick after `world`'s, by `schedule`.
    #[must_use]
    pub fn begin(
        world: Arc<World>,
        schedule: Arc<Schedule>,
        compute: Option<Arc<dyn Compute>>,
        timings: Option<Arc<Mutex<Timings>>>,
    ) -> Self {
        Self(Box::pin(async move {
            computed(
                &world,
                &schedule,
                compute.as_deref(),
                timings.as_deref(),
                true,
            )
            .await
        }))
    }

    /// Works out its next piece. Once all are, what they came to, to be
    /// put into the world with [`tick_applied`]; it is stepped no more.
    ///
    /// # Errors
    ///
    /// As [`tick`], but for a conserved field: the world is not changed.
    pub fn step(&mut self) -> Option<Result<Computed, TickError>> {
        let mut asked = task::Context::from_waker(task::Waker::noop());
        match self.0.as_mut().poll(&mut asked) {
            Poll::Ready(worked) => Some(worked),
            Poll::Pending => None,
        }
    }
}

/// Puts into `world` what [`Slices`] worked out from it, `worked`, by
/// the same `schedule`: the tick is done. The time its steps take is
/// added to `timings`, and the commands it applied put in `commands`,
/// as [`tick_recorded`] does.
///
/// # Errors
///
/// A conserved field whose total the tick would change (D-79); the
/// world is unchanged.
pub fn tick_applied(
    world: &mut World,
    schedule: &Schedule,
    worked: Computed,
    timings: Option<&Mutex<Timings>>,
    commands: &mut Vec<Command>,
) -> Result<ApplyReport, TickError> {
    applied(world, schedule, worked, timings, Some(commands))
}

/// The first half of a tick: every system due run on `world` as it is,
/// each writing its own copy of its columns. In pieces, if `sliced`: it
/// pauses after each system's run.
async fn computed(
    world: &World,
    schedule: &Schedule,
    compute: Option<&dyn Compute>,
    timings: Option<&Mutex<Timings>>,
    sliced: bool,
) -> Result<Computed, TickError> {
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
    let copying = Clock::now();
    // Copied side by side (D-136), on as many threads as the words to
    // copy pay for (D-240).
    let copies: Vec<(&ScheduledSystem, bool)> =
        schedule.systems.iter().zip(due.iter().copied()).collect();
    let words: usize = copies
        .iter()
        .filter(|&&(_, due)| due)
        .flat_map(|(scheduled, _)| &scheduled.writes)
        .filter_map(|&id| world.set(id))
        .map(|set| {
            let view = set.view();
            view.slots
                .len()
                .saturating_add(view.values.len())
                .saturating_add(view.sparse.len())
        })
        .fold(0, usize::saturating_add);
    let mut columns: Vec<Vec<(u32, SparseSet)>> = cores::side_by_side(
        &copies,
        copy_chunk(copies.len(), words),
        |&(scheduled, due)| {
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
        },
    );
    since(timings, "(copy)", copying);
    let running = Clock::now();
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
        // A world big enough runs each system on a thread of its own, all
        // at once (D-126); the result is the same.
        let alive = frozen.entities().alive_count();
        // In a crowd, a thread waiting on what another works out lends
        // its core to that work (D-455).
        cores::lending(alive >= LEND_FROM);
        let context = Context {
            world: frozen,
            frame: antwika_ports::system::fresh_frame(),
            min_chunk: schedule.min_chunk,
            compute,
            timings,
            parallel: alive >= schedule.parallel_from && thread_budget(Threads::Auto) > 1,
            later: sliced,
        };
        let pending: Vec<Pending<'_>> = schedule
            .systems
            .iter()
            .zip(&reads)
            .zip(writes)
            .zip(&due)
            .filter(|(_, due)| **due)
            .flat_map(|(((scheduled, reads), writes), _)| context.start(scheduled, reads, writes))
            .collect();
        // What is left to run, on the machine's cores as they come free,
        // shared with the systems' own work side by side (D-135); each
        // result back in its place.
        // The dearest, as they last ran, first, so that none is left to
        // run alone at the end.
        let mut jobs: Vec<(Duration, usize, Job<'_>)> = Vec::new();
        let mut results: Vec<Option<Result<Vec<Command>, TickError>>> = Vec::new();
        for (at, pending) in pending.into_iter().enumerate() {
            match pending {
                Pending::Done(result) => results.push(Some(result)),
                Pending::Running(job, name) => {
                    jobs.push((cost(&name), at, job));
                    results.push(None);
                }
            }
        }
        jobs.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let places: Vec<usize> = jobs.iter().map(|&(_, at, _)| at).collect();
        let jobs: Vec<Job<'_>> = jobs.into_iter().map(|(_, _, job)| job).collect();
        // In pieces, one run and a pause (D-462); else all at once, on
        // the machine's cores.
        let ran = if sliced {
            let mut ran = Vec::new();
            for job in jobs {
                ran.push(job());
                Breath::default().await;
            }
            ran
        } else {
            cores::all(jobs)
        };
        for (at, result) in places.into_iter().zip(ran) {
            results[at] = Some(result);
        }
        results.into_iter().flatten().collect::<Vec<_>>()
    };
    since(timings, "(run)", running);
    let mut commands = Vec::new();
    for result in results {
        commands.extend(result?);
    }
    Ok(Computed { columns, commands })
}

/// The second half of a tick: what its systems worked out, `worked`, put
/// into `world`, their commands applied, and the tick counted.
fn applied(
    world: &mut World,
    schedule: &Schedule,
    worked: Computed,
    timings: Option<&Mutex<Timings>>,
    record: Option<&mut Vec<Command>>,
) -> Result<ApplyReport, TickError> {
    let Computed { columns, commands } = worked;
    // Kept for whoever follows the world by what changed (D-455).
    record
        .into_iter()
        .for_each(|record| record.extend(commands.iter().cloned()));
    // What the conservation law holds to, and what the tick changed,
    // to put back should it break the law: only the storage it replaces
    // and the commands touch, never the whole world (D-96).
    let conserved = timed(timings, "(conserve)", || totals(world));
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
        let report = timed(timings, "(commands)", || world.apply(commands));
        world.advance();
        return Ok(report);
    };
    let report = timed(timings, "(commands)", || {
        world.apply_keeping(commands, &mut undo)
    });
    let after = timed(timings, "(conserve)", || totals(world));
    let broken = conserved
        .into_iter()
        .zip(after)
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
    timings: Option<&'w Mutex<Timings>>,
    parallel: bool,
    /// Whether every run is left for later, none done as it is started:
    /// a tick worked out in pieces (D-462).
    later: bool,
}

enum Pending<'env> {
    Done(Result<Vec<Command>, TickError>),
    /// A run still to do, and its system's name.
    Running(Job<'env>, String),
}

/// How long each system's run, or chunk of one, last took, by its name,
/// in whatever world ran it: only the order runs start in hangs on it.
fn costs() -> &'static Mutex<BTreeMap<String, Duration>> {
    static COSTS: std::sync::OnceLock<Mutex<BTreeMap<String, Duration>>> =
        std::sync::OnceLock::new();
    COSTS.get_or_init(|| Mutex::new(BTreeMap::new()))
}

/// How long a run of the system `name` last took, or nothing.
fn cost(name: &str) -> Duration {
    costs()
        .lock()
        .ok()
        .and_then(|costs| costs.get(name).copied())
        .unwrap_or_default()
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

    fn start<'env>(
        &self,
        scheduled: &'env ScheduledSystem,
        reads: &'env [ColumnRef<'env>],
        writes: Vec<(&'env mut SparseSet, &'env [u32])>,
    ) -> Vec<Pending<'env>>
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
        // A system whose every entry is dear to work out may say, with its
        // `chunk` setting, the fewest entries worth a thread (D-133).
        let min_chunk = scheduled
            .config
            .config
            .get("chunk")
            .and_then(|&chunk| usize::try_from(chunk).ok())
            .unwrap_or(self.min_chunk);
        let chunks = split(writes, threads, min_chunk);
        let single = chunks.len() == 1;
        chunks
            .into_iter()
            .map(|writes| {
                let system = &scheduled.system;
                let name = name.clone();
                let timings = self.timings;
                let key = name.clone();
                let job = move || {
                    let mut output = KernelOutput {
                        writes,
                        commands: Vec::new(),
                    };
                    let began = Clock::now();
                    let ran = timed(timings, &name, || system.run_cpu(&input, &mut output));
                    costs()
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .insert(name.clone(), began.elapsed());
                    ran.map(|()| output.commands)
                        .map_err(|error| TickError::Kernel {
                            system: name,
                            error,
                        })
                };
                if single && !self.parallel && !self.later {
                    Pending::Done(job())
                } else {
                    Pending::Running(Box::new(job), key)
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

/// The words a thread copying written columns must copy for starting it
/// to pay (D-240). Starting one costs 20 to 30 µs, and copying is bound
/// by memory more than by threads: the colony's 700,000 words a tick took
/// 0.14 ms on one thread, 0.15 on two, and 0.19 a system to a thread.
const COPY_WORDS_A_THREAD: usize = 500_000;

/// How many of `systems` systems' columns, `words` words in all, a thread
/// copies at a time: as many threads as the words pay for, at least one.
fn copy_chunk(systems: usize, words: usize) -> usize {
    let threads = (words / COPY_WORDS_A_THREAD).clamp(1, systems.max(1));
    systems.div_ceil(threads).max(1)
}

/// The threads a system may split into: as many as the machine has
/// cores, or as it says; one on the web.
fn thread_budget(threads: Threads) -> usize {
    match threads {
        Threads::Auto => cores::cores(),
        // On the web, one, whatever it says.
        Threads::Count(_) if cores::cores() <= 1 => 1,
        Threads::Count(count) => index(count).max(1),
    }
}

fn index(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

#[cfg(test)]
mod copying {
    use super::*;

    #[test]
    fn work_done_at_once_is_asked_until_it_is_ready() {
        // D-462: work that pauses once is asked again, and comes out.
        let paused = async {
            Breath::default().await;
            7
        };
        assert_eq!(at_once(paused), 7);
    }

    #[test]
    fn written_columns_are_copied_on_as_many_threads_as_their_words_pay_for() {
        assert_eq!(copy_chunk(29, 700_000), 29, "the colony's, on one thread");
        assert_eq!(copy_chunk(29, 5 * COPY_WORDS_A_THREAD), 6, "five threads");
        assert_eq!(copy_chunk(4, 100 * COPY_WORDS_A_THREAD), 1, "a thread each");
        assert_eq!(copy_chunk(0, 0), 1);
    }
}

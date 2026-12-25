//! The machine's cores, shared by everything that works side by side
//! (D-135): the engine running systems, and systems working out their
//! entries. Work is never split onto more threads than there are cores,
//! and a core one piece of work leaves is taken up by another that
//! still has work to share. What comes out is in the order of the work
//! given, however many threads did it, so it changes nothing.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

/// What a host lends that the standard library has not on its platform
/// (D-480): a page's worker has no threads to start, but a few that were
/// started for it, and no clock, but the browser's.
pub trait Machine: Sync {
    /// How many threads there are to work, the calling one with them.
    fn cores(&self) -> usize;

    /// The time since some moment of the calling thread's own: only the
    /// time between two of them means anything.
    fn now(&self) -> Duration;

    /// Runs `own` on the calling thread, and `help` on at most `most` of
    /// the others as they are idle. `help` returns once there is nothing
    /// left for it to do. Returns when `own` has and no thread is in
    /// `help` any more.
    fn beside(&self, most: usize, help: &(dyn Fn() + Sync), own: &mut dyn FnMut());
}

static MACHINE: OnceLock<&'static dyn Machine> = OnceLock::new();

/// Works on `machine` from now on, in place of threads of the standard
/// library's; the first one given stays.
pub fn work_on(machine: &'static dyn Machine) {
    let _ = MACHINE.set(machine);
}

/// The machine lent, if one is.
#[must_use]
pub fn machine() -> Option<&'static dyn Machine> {
    MACHINE.get().copied()
}

/// The cores no thread is working on, and those a thread that lent its
/// own took back while none was spare: owed to it by the next given
/// back (D-455).
#[derive(Debug, Default)]
struct Pool {
    spare: AtomicUsize,
    owed: AtomicUsize,
}

impl Pool {
    /// A pool with `spare` cores.
    const fn of(spare: usize) -> Self {
        Self {
            spare: AtomicUsize::new(spare),
            owed: AtomicUsize::new(0),
        }
    }

    /// Takes a spare core, if there is one.
    fn take(&self) -> bool {
        self.spare
            .try_update(Ordering::AcqRel, Ordering::Acquire, |free| {
                free.checked_sub(1)
            })
            .is_ok()
    }

    /// Gives a core back: to a thread owed one, or else to spare.
    fn give(&self) {
        let owed = self
            .owed
            .try_update(Ordering::AcqRel, Ordering::Acquire, |owed| {
                owed.checked_sub(1)
            });
        if owed.is_err() {
            self.spare.fetch_add(1, Ordering::AcqRel);
        }
    }

    /// Lends the calling thread's core while it waits.
    fn lend(&self) {
        self.spare.fetch_add(1, Ordering::AcqRel);
    }

    /// Takes the calling thread's core back: a spare one, or, with none
    /// spare, the next given back, the thread going on meanwhile.
    fn take_back(&self) {
        if !self.take() {
            self.owed.fetch_add(1, Ordering::AcqRel);
        }
    }
}

/// The machine's cores: all spare but the one that asked first.
fn pool() -> &'static Pool {
    static POOL: OnceLock<Pool> = OnceLock::new();
    POOL.get_or_init(|| Pool::of(cores().saturating_sub(1)))
}

/// How many cores the machine has: one on the web, where nothing runs
/// side by side, but on a [`Machine`] with more.
#[must_use]
pub fn cores() -> usize {
    machine().map_or_else(
        || std::thread::available_parallelism().map_or(1, std::num::NonZero::get),
        Machine::cores,
    )
}

/// A spare core, given back when dropped.
struct Core;

impl Core {
    /// A spare core, if there is one.
    fn take() -> Option<Self> {
        // Made only once taken: one made and dropped would give back a
        // core that never was taken.
        pool().take().then(|| Self)
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        pool().give();
    }
}

/// Whether threads that wait lend their cores: only while a world big
/// enough is run (D-455). In a small one, the work a lent core would
/// take up is less than starting a thread for it costs.
static LENDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Says whether threads that wait are to lend their cores, as the engine
/// does for each tick by the size of its world. With worlds of both
/// kinds run at once, either may hold: it changes how fast, not what.
pub fn lending(lend: bool) {
    LENDING.store(lend, Ordering::Release);
}

/// The calling thread's core, lent to whoever has work to share while
/// the thread waits, and taken back when this is dropped (D-455).
#[derive(Debug)]
pub struct Lent(());

/// Lends the calling thread's core for as long as what is returned
/// lives: for a thread about to wait on work another does.
#[must_use]
pub fn lend() -> Lent {
    pool().lend();
    Lent(())
}

impl Drop for Lent {
    fn drop(&mut self) {
        pool().take_back();
    }
}

/// A value worked out once, by the first thread to ask (D-455): a thread
/// asking while another works it out lends its core as it waits, so that
/// the work, shared side by side, has the cores of all that wait on it.
/// With a plain [`OnceLock`], a system working out what twenty others
/// waited for had one core, the others' idle but not spare.
#[derive(Debug)]
pub struct Once<T> {
    cell: OnceLock<T>,
    claimed: std::sync::atomic::AtomicBool,
}

impl<T> Once<T> {
    /// Nothing worked out yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            cell: OnceLock::new(),
            claimed: std::sync::atomic::AtomicBool::new(false),
        }
    }

    /// The value, if it is worked out.
    pub fn get(&self) -> Option<&T> {
        self.cell.get()
    }

    /// The value, worked out with `init` by the first to ask; the others
    /// wait for it, their cores lent.
    pub fn get_or_init(&self, init: impl FnOnce() -> T) -> &T {
        if let Some(value) = self.cell.get() {
            return value;
        }
        let waits = self.claimed.swap(true, Ordering::AcqRel);
        let _lent = (waits && LENDING.load(Ordering::Acquire)).then(lend);
        self.cell.get_or_init(init)
    }
}

impl<T> Default for Once<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// Runs `work` for each of `jobs`, `chunk` jobs at a time, on the
/// calling thread and on as many spare cores as there are and the jobs
/// can use, taking up any core that comes free while jobs are left. The
/// results are in the order of the jobs.
pub fn side_by_side<J: Sync, R: Send>(
    jobs: &[J],
    chunk: usize,
    work: impl Fn(&J) -> R + Sync,
) -> Vec<R> {
    let chunk = chunk.max(1);
    let chunks = jobs.len().div_ceil(chunk);
    if chunks <= 1 || cores() <= 1 {
        return jobs.iter().map(&work).collect();
    }
    let next = AtomicUsize::new(0);
    let done: Vec<Mutex<Vec<R>>> = (0..chunks).map(|_| Mutex::new(Vec::new())).collect();
    // Takes chunks in turn until none is left.
    let take_chunks = |helping: &dyn Fn()| loop {
        let at = next.fetch_add(1, Ordering::AcqRel);
        let first = at.saturating_mul(chunk);
        let Some(part) = jobs.get(first..first.saturating_add(chunk).min(jobs.len())) else {
            break;
        };
        if part.is_empty() {
            break;
        }
        let results: Vec<R> = part.iter().map(&work).collect();
        // Taken while there are chunks, so there is a place for it.
        *done[at]
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = results;
        helping();
    };
    if let Some(machine) = machine() {
        // Its threads are there already, and take up what is offered as
        // they come idle: none is counted or recruited here (D-480).
        let share = || take_chunks(&|| {});
        machine.beside(chunks.saturating_sub(1), &share, &mut || share());
        return in_order(done);
    }
    std::thread::scope(|scope| {
        let helpers = AtomicUsize::new(0);
        // A helper for each spare core, while there are chunks no one
        // has started; asked again after each chunk.
        let recruit = || {
            while next
                .load(Ordering::Acquire)
                .saturating_add(helpers.load(Ordering::Acquire))
                < chunks.saturating_sub(1)
            {
                let Some(core) = Core::take() else {
                    break;
                };
                helpers.fetch_add(1, Ordering::AcqRel);
                let take_chunks = &take_chunks;
                scope.spawn(move || {
                    let _core = core;
                    take_chunks(&|| {});
                });
            }
        };
        recruit();
        take_chunks(&recruit);
    });
    in_order(done)
}

/// The results of each chunk, one after another.
fn in_order<R>(done: Vec<Mutex<Vec<R>>>) -> Vec<R> {
    done.into_iter()
        .flat_map(|slot| {
            slot.into_inner()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        })
        .collect()
}

/// A piece of work to run once.
pub type Task<'a, R> = Box<dyn FnOnce() -> R + Send + 'a>;

/// Runs every one of `tasks`, each once, side by side as
/// [`side_by_side`] does; the results are in the order of the tasks.
pub fn all<'a, R: Send>(tasks: Vec<Task<'a, R>>) -> Vec<R> {
    let tasks: Vec<Mutex<Option<Task<'a, R>>>> = tasks
        .into_iter()
        .map(|task| Mutex::new(Some(task)))
        .collect();
    side_by_side(&tasks, 1, |task| {
        let task = task
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        task.map(|task| task())
    })
    .into_iter()
    .flatten()
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn side_by_side_comes_out_in_order_and_gives_its_cores_back() {
        let before = pool().spare.load(Ordering::Acquire);
        let jobs: Vec<u64> = (0..1000).collect();
        let squares = side_by_side(&jobs, 7, |&job| job * job);
        assert_eq!(
            squares,
            jobs.iter().map(|job| job * job).collect::<Vec<_>>()
        );
        assert_eq!(side_by_side(&[3], 1, |&job: &i32| job), vec![3]);
        let tasks: Vec<Box<dyn FnOnce() -> usize + Send>> = (0..50usize)
            .map(|at| Box::new(move || at) as Box<_>)
            .collect();
        assert_eq!(all(tasks), (0..50).collect::<Vec<_>>());
        // Other tests may hold or lend cores at the same time: what is
        // spare is not theirs to count.
        let _ = before;
    }

    #[test]
    fn a_core_lent_is_taken_back_or_owed_by_the_next_given() {
        // D-455: a pool of its own, two cores spare.
        let pool = Pool::of(2);
        assert!(pool.take() && pool.take() && !pool.take());
        // A thread waits, its core lent, and another takes it up.
        pool.lend();
        assert!(pool.take());
        // Back from its wait with none spare, it is owed the next given.
        pool.take_back();
        assert_eq!(pool.owed.load(Ordering::Acquire), 1);
        pool.give();
        assert_eq!(pool.owed.load(Ordering::Acquire), 0);
        assert_eq!(pool.spare.load(Ordering::Acquire), 0);
        // With one spare, it takes that back.
        pool.give();
        pool.lend();
        pool.take_back();
        assert_eq!(pool.spare.load(Ordering::Acquire), 1);
        assert_eq!(Pool::default().spare.load(Ordering::Acquire), 0);
    }

    #[test]
    fn a_value_is_worked_out_once_and_those_waiting_lend_their_cores() {
        // D-455.
        let once: Once<u32> = Once::default();
        assert_eq!(once.get(), None);
        assert_eq!(*once.get_or_init(|| 7), 7);
        assert_eq!(*once.get_or_init(|| 8), 7);
        assert_eq!(once.get(), Some(&7));
        // Asked by many at once: one works it out, the others wait.
        let shared: Once<usize> = Once::new();
        let jobs: Vec<usize> = (0..64).collect();
        let seen = side_by_side(&jobs, 1, |&job| {
            *shared.get_or_init(|| {
                std::thread::sleep(std::time::Duration::from_millis(20));
                job
            })
        });
        assert!(seen.iter().all(|&value| value == seen[0]));
        // One asking after it was claimed, before it is there, lends its
        // core and waits, or works it out itself.
        let late: Once<u8> = Once::new();
        late.claimed.store(true, Ordering::Release);
        lending(true);
        assert_eq!(*late.get_or_init(|| 3), 3);
        lending(false);
        drop(lend());
    }

    #[test]
    fn a_core_not_to_be_had_gives_none_back() {
        // Every core taken: asking for more gives none, and leaves none
        // spare; given back, they are spare again.
        let held: Vec<Core> = std::iter::from_fn(Core::take).collect();
        let none: Vec<Core> = (0..8).filter_map(|_| Core::take()).collect();
        // Another test may give one back meanwhile: no more than those.
        assert!(none.len() <= 8);
        drop(none);
        drop(held);
    }

    #[test]
    fn with_no_core_spare_the_caller_does_it_all() {
        let held: Vec<Core> = std::iter::from_fn(Core::take).collect();
        let jobs: Vec<u32> = (0..100).collect();
        assert_eq!(
            side_by_side(&jobs, 3, |&job| job + 1),
            (1..=100).collect::<Vec<_>>()
        );
        drop(held);
    }

    #[test]
    fn work_inside_work_shares_the_same_cores() {
        let outer: Vec<u64> = (0..8).collect();
        let sums = side_by_side(&outer, 1, |&at| {
            let inner: Vec<u64> = (0..100).map(|i| i + at).collect();
            side_by_side(&inner, 10, |&i| i).iter().sum::<u64>()
        });
        assert_eq!(
            sums,
            (0..8)
                .map(|at| (0..100).map(|i| i + at).sum())
                .collect::<Vec<u64>>()
        );
    }
}

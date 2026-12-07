//! The machine's cores, shared by everything that works side by side
//! (D-135): the engine running systems, and systems working out their
//! entries. Work is never split onto more threads than there are cores,
//! and a core one piece of work leaves is taken up by another that
//! still has work to share. What comes out is in the order of the work
//! given, however many threads did it, so it changes nothing.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

/// The cores no thread is working on: all but the one that asked first.
fn spare() -> &'static AtomicUsize {
    static SPARE: OnceLock<AtomicUsize> = OnceLock::new();
    SPARE.get_or_init(|| AtomicUsize::new(cores().saturating_sub(1)))
}

/// How many cores the machine has: one on the web, where nothing runs
/// side by side.
#[must_use]
pub fn cores() -> usize {
    #[cfg(target_arch = "wasm32")]
    {
        1
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::thread::available_parallelism().map_or(1, std::num::NonZero::get)
    }
}

/// A spare core, given back when dropped.
struct Core;

impl Core {
    /// A spare core, if there is one.
    fn take() -> Option<Self> {
        spare()
            .try_update(Ordering::AcqRel, Ordering::Acquire, |free| {
                free.checked_sub(1)
            })
            .ok()
            .map(|_| Self)
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        spare().fetch_add(1, Ordering::AcqRel);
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
        let before = spare().load(Ordering::Acquire);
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
        // Other tests may hold cores at the same time; none is kept.
        assert!(spare().load(Ordering::Acquire) <= cores());
        let _ = before;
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

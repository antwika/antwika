//! What the systems of a plugin work out once a tick and share (D-99).

use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// How many frames' worth a [`Shared`] holds at once, for worlds run
/// side by side; the oldest goes first.
const FRAMES: usize = 4;

type Slot<T> = Arc<OnceLock<Arc<T>>>;

/// Something every system of a plugin may need, worked out from the
/// frozen world of a tick once, by the first system to ask, and handed
/// to the others of the same frame. It must be a pure function of the
/// columns it is built from, which every system asking reads alike, so
/// that what a system computes never depends on whether it built it or
/// was handed it. Systems asking at once wait for the first to finish.
pub struct Shared<T> {
    kept: Mutex<Vec<(u64, Slot<T>)>>,
}

impl<T> Shared<T> {
    /// Nothing kept.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            kept: Mutex::new(Vec::new()),
        }
    }
}

impl<T: Send + Sync + 'static> Shared<T> {
    /// What was built for `frame`, building it with `build` if no
    /// system has yet. Frame `0` keeps nothing and always builds.
    pub fn get(&self, frame: u64, build: impl FnOnce() -> T) -> Arc<T> {
        if frame == 0 {
            return Arc::new(build());
        }
        let slot = {
            let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
            let found = kept.iter().find(|(owner, _)| *owner == frame);
            if let Some((_, slot)) = found {
                Arc::clone(slot)
            } else {
                let slot = Slot::default();
                kept.push((frame, Arc::clone(&slot)));
                if kept.len() > FRAMES {
                    let_go(Box::new(kept.remove(0)));
                }
                slot
            }
        };
        Arc::clone(slot.get_or_init(|| Arc::new(build())))
    }
}

/// Lets go of what an old frame kept, on a thread of its own (D-240): a
/// frame's worth can take 60 µs to free, which the system asking first
/// for a new frame would otherwise spend. On the web, where nothing runs
/// side by side, at once.
fn let_go(old: Box<dyn Send>) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        static FREEING: OnceLock<std::sync::mpsc::Sender<Box<dyn Send>>> = OnceLock::new();
        let freeing = FREEING.get_or_init(|| {
            let (freeing, freed) = std::sync::mpsc::channel::<Box<dyn Send>>();
            std::thread::spawn(move || freed.into_iter().for_each(drop));
            freeing
        });
        // Should the thread be gone, what comes back is freed here.
        let _ = freeing.send(old);
    }
    #[cfg(target_arch = "wasm32")]
    drop(old);
}

impl<T> Default for Shared<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_once_a_frame_and_forgets_the_oldest() {
        static SHARED: Shared<u32> = Shared::new();
        let builds = std::sync::atomic::AtomicU32::new(0);
        let build = |value: u32| {
            builds.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            value
        };
        assert_eq!(*SHARED.get(1, || build(10)), 10);
        assert_eq!(*SHARED.get(1, || build(11)), 10, "the same frame shares");
        for frame in 2..=5 {
            assert_eq!(*SHARED.get(frame, || build(20)), 20);
        }
        assert_eq!(*SHARED.get(1, || build(12)), 12, "forgotten, built again");
        assert_eq!(*SHARED.get(0, || build(13)), 13);
        assert_eq!(*SHARED.get(0, || build(14)), 14, "frame 0 keeps nothing");
        assert_eq!(builds.into_inner(), 8);
        assert_eq!(*Shared::<u8>::default().get(3, || 3), 3);
    }

    #[test]
    fn an_old_frame_is_let_go_of_on_another_thread() {
        /// Says on which thread it was dropped.
        struct Telling(std::sync::mpsc::Sender<std::thread::ThreadId>);
        impl Drop for Telling {
            fn drop(&mut self) {
                let _ = self.0.send(std::thread::current().id());
            }
        }
        let shared: Shared<Telling> = Shared::new();
        let (told, dropped_on) = std::sync::mpsc::channel();
        for frame in 1..=u64::try_from(FRAMES).unwrap_or(0) + 1 {
            let _ = shared.get(frame, || Telling(told.clone()));
        }
        let on = dropped_on
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the oldest frame is let go of");
        assert_ne!(on, std::thread::current().id());
    }

    #[test]
    fn systems_asking_at_once_get_what_one_built() {
        let shared: Shared<Vec<u32>> = Shared::new();
        let builds = std::sync::atomic::AtomicU32::new(0);
        let got: Vec<Arc<Vec<u32>>> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..8)
                .map(|_| {
                    scope.spawn(|| {
                        shared.get(7, || {
                            builds.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            vec![1, 2, 3]
                        })
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|handle| handle.join().unwrap())
                .collect()
        });
        assert_eq!(builds.into_inner(), 1);
        assert!(got.iter().all(|value| Arc::ptr_eq(value, &got[0])));
    }
}

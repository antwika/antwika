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
                    kept.remove(0);
                }
                slot
            }
        };
        Arc::clone(slot.get_or_init(|| Arc::new(build())))
    }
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

//! What a kernel keeps from one tick to the next (D-86).

use std::sync::{Mutex, PoisonError};

/// How many worlds' keepings a memo holds at once; the one used longest
/// ago goes first.
const WORLDS: usize = 4;

/// What a kernel keeps, by the lineage of the world it kept it for. A
/// kernel keeps only what it can work out again from the world, and
/// checks it against the world before using it, so that what it
/// computes is the same whether it had kept anything or not: a world
/// loaded or copied has a lineage of its own and starts with nothing
/// kept, while one a refused tick was taken back on keeps its lineage
/// (D-96), and with it what was kept while the tick ran.
pub struct Memo<T> {
    kept: Mutex<Vec<(u64, T)>>,
}

impl<T: Default> Memo<T> {
    /// Nothing kept.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            kept: Mutex::new(Vec::new()),
        }
    }

    /// Calls `f` with what is kept for the world of `lineage`, nothing
    /// to start with.
    pub fn with<R>(&self, lineage: u64, f: impl FnOnce(&mut T) -> R) -> R {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let found = kept.iter().position(|(owner, _)| *owner == lineage);
        let entry = found.map_or_else(|| (lineage, T::default()), |at| kept.remove(at));
        kept.push(entry);
        if kept.len() > WORLDS {
            kept.remove(0);
        }
        let (_, value) = kept.last_mut().unwrap_or_else(|| unreachable!());
        f(value)
    }
}

impl<T: Default> Default for Memo<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_for_each_world_and_forgets_the_one_used_longest_ago() {
        let memo: Memo<u32> = Memo::default();
        for lineage in 1..=4 {
            memo.with(lineage, |kept| *kept += u32::try_from(lineage).unwrap());
        }
        assert_eq!(memo.with(1, |kept| *kept), 1, "still kept");
        // A fifth world pushes out world 2, used longest ago.
        memo.with(5, |kept| *kept = 5);
        assert_eq!(memo.with(2, |kept| *kept), 0, "forgotten");
        assert_eq!(memo.with(4, |kept| *kept), 4);
    }
}

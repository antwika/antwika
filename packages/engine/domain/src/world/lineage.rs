//! Which run of which world a world is (D-86).

use std::sync::atomic::{AtomicU64, Ordering};

/// The last lineage given out.
static LAST: AtomicU64 = AtomicU64::new(0);

/// A number no other world in this process has: a new world gets a new
/// one, and so does every copy of a world, a world restored after a
/// failed tick among them. A kernel may keep what it works out from a
/// world under its lineage, to use again the next tick, so long as what
/// it computes never depends on whether it had kept it. A lineage is no
/// part of the world's state: two worlds of different lineages are
/// equal when all else is.
pub struct Lineage(u64);

impl Lineage {
    /// A lineage no world has had.
    #[must_use]
    pub fn new() -> Self {
        Self(LAST.fetch_add(1, Ordering::Relaxed).wrapping_add(1))
    }

    /// Its number.
    #[must_use]
    pub fn get(&self) -> u64 {
        self.0
    }
}

impl Default for Lineage {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for Lineage {
    /// A copy goes its own way: a new lineage.
    fn clone(&self) -> Self {
        Self::new()
    }
}

impl PartialEq for Lineage {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Lineage {}

impl std::fmt::Debug for Lineage {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Lineage")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_lineage_and_every_copy_is_new_yet_all_are_equal() {
        let first = Lineage::default();
        let copy = first.clone();
        assert_ne!(first.get(), copy.get());
        assert_ne!(Lineage::new().get(), first.get());
        assert_eq!(first, copy);
        assert_eq!(format!("{first:?}"), "Lineage");
    }
}

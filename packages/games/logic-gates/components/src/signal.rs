//! Reading a signal: the level of whatever entity drives it (D-43).

use crate::{ClockOut, NandOut};
use antwika_domain::entity::Entity;
use antwika_domain::storage::ColumnRef;

/// The outputs a signal may come from.
#[derive(Clone, Copy, Debug)]
pub struct Sources<'a> {
    /// The generation of every slot.
    pub generations: &'a [u32],
    /// NAND outputs.
    pub nand: ColumnRef<'a>,
    /// Clock outputs.
    pub clock: ColumnRef<'a>,
}

impl Sources<'_> {
    /// The level of a signal: its NAND or clock output. A dead or missing
    /// source is low.
    #[must_use]
    pub fn level(&self, source: Entity) -> bool {
        let alive = usize::try_from(source.slot)
            .ok()
            .and_then(|slot| self.generations.get(slot))
            == Some(&source.generation);
        if !alive {
            return false;
        }
        if let Some(words) = self.nand.get(source.slot) {
            return NandOut::read(words).level;
        }
        self.clock
            .get(source.slot)
            .is_some_and(|words| ClockOut::read(words).level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antwika_domain::storage::SparseSet;

    #[test]
    fn reads_nand_then_clock_outputs() {
        let nand = SparseSet::from_parts(1, vec![0], vec![1]).unwrap();
        let clock = SparseSet::from_parts(1, vec![1], vec![1]).unwrap();
        let sources = Sources {
            generations: &[0, 0, 0],
            nand: nand.view(),
            clock: clock.view(),
        };
        assert!(sources.level(Entity::new(0, 0)));
        assert!(sources.level(Entity::new(1, 0)));
        assert!(!sources.level(Entity::new(2, 0)));
        assert!(!sources.level(Entity::new(0, 1)));
        assert!(!sources.level(Entity::NONE));
    }
}

//! What a tick changed, kept so that the tick can be taken back.

use crate::entity::EntityAllocator;
use crate::storage::SparseSet;

/// The storage a tick replaced or is about to change, and the entities
/// as they were, to put back should the tick be refused (D-96). It
/// holds only what the tick changes, never the whole world.
#[derive(Debug, Default)]
pub struct Undo {
    sets: Vec<(u32, SparseSet)>,
    entities: Option<EntityAllocator>,
}

impl Undo {
    /// Keeps a component's storage as it was before it was replaced.
    pub fn keep(&mut self, id: u32, set: SparseSet) {
        self.sets.push((id, set));
    }

    /// Keeps the entities as they were, unless they are kept already.
    pub(super) fn keep_entities(&mut self, entities: &EntityAllocator) {
        self.entities.get_or_insert_with(|| entities.clone());
    }

    /// What was kept, the last first, and the entities.
    pub(super) fn into_parts(
        self,
    ) -> (
        impl Iterator<Item = (u32, SparseSet)>,
        Option<EntityAllocator>,
    ) {
        (self.sets.into_iter().rev(), self.entities)
    }
}

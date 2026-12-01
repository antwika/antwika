//! Hands out entity slots deterministically.

use super::Entity;
use crate::convert::{to_u32, to_usize};
use std::collections::BTreeSet;

/// Allocates entities. The lowest free slot is always reused first, so
/// the same sequence of spawns and despawns always gives the same
/// entities.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntityAllocator {
    generations: Vec<u32>,
    free: BTreeSet<u32>,
    limit: u32,
}

/// Why the allocator refused a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AllocatorError {
    /// Every slot up to the limit is in use.
    Full,
    /// A free slot is not below the slot count.
    FreeSlotOutOfRange(u32),
}

impl Default for EntityAllocator {
    fn default() -> Self {
        Self::new()
    }
}

impl EntityAllocator {
    /// An empty allocator. Slot `u32::MAX` is never handed out, because it
    /// is [`Entity::NONE`].
    #[must_use]
    pub fn new() -> Self {
        Self::with_limit(u32::MAX)
    }

    /// An empty allocator that hands out at most `limit` slots.
    #[must_use]
    pub fn with_limit(limit: u32) -> Self {
        Self {
            generations: Vec::new(),
            free: BTreeSet::new(),
            limit,
        }
    }

    /// Rebuilds an allocator from a snapshot: the generation of every slot
    /// and the free slots.
    ///
    /// # Errors
    ///
    /// A free slot that is not below the slot count.
    pub fn from_parts(generations: Vec<u32>, free: BTreeSet<u32>) -> Result<Self, AllocatorError> {
        let count = to_u32(generations.len());
        if let Some(&slot) = free.iter().find(|&&slot| slot >= count) {
            return Err(AllocatorError::FreeSlotOutOfRange(slot));
        }
        Ok(Self {
            generations,
            free,
            limit: u32::MAX,
        })
    }

    /// Allocates the lowest free slot, or a new one.
    ///
    /// # Errors
    ///
    /// [`AllocatorError::Full`] when the limit is reached.
    pub fn allocate(&mut self) -> Result<Entity, AllocatorError> {
        if let Some(slot) = self.free.pop_first() {
            return Ok(Entity::new(slot, self.generations[to_usize(slot)]));
        }
        let slot = to_u32(self.generations.len());
        if slot >= self.limit {
            return Err(AllocatorError::Full);
        }
        self.generations.push(0);
        Ok(Entity::new(slot, 0))
    }

    /// Frees an entity. Returns `false`, and changes nothing, when the
    /// reference is stale or already free.
    pub fn free(&mut self, entity: Entity) -> bool {
        if !self.is_alive(entity) {
            return false;
        }
        let generation = &mut self.generations[to_usize(entity.slot)];
        *generation = generation.wrapping_add(1);
        self.free.insert(entity.slot);
        true
    }

    /// Whether the reference points at a live entity.
    #[must_use]
    pub fn is_alive(&self, entity: Entity) -> bool {
        self.generations.get(to_usize(entity.slot)) == Some(&entity.generation)
            && !self.free.contains(&entity.slot)
    }

    /// The live entity in a slot, if any.
    #[must_use]
    pub fn entity_at(&self, slot: u32) -> Option<Entity> {
        let entity = Entity::new(slot, *self.generations.get(to_usize(slot))?);
        self.is_alive(entity).then_some(entity)
    }

    /// The generation of every slot ever allocated.
    #[must_use]
    pub fn generations(&self) -> &[u32] {
        &self.generations
    }

    /// The free slots, ascending.
    pub fn free_slots(&self) -> impl Iterator<Item = u32> + '_ {
        self.free.iter().copied()
    }

    /// How many entities are alive.
    #[must_use]
    pub fn alive_count(&self) -> usize {
        self.generations.len().saturating_sub(self.free.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reuses_the_lowest_free_slot_with_a_new_generation() {
        let mut allocator = EntityAllocator::new();
        let a = allocator.allocate().unwrap();
        let b = allocator.allocate().unwrap();
        let c = allocator.allocate().unwrap();
        assert!(allocator.free(c));
        assert!(allocator.free(a));
        assert_eq!(allocator.alive_count(), 1);
        assert_eq!(allocator.allocate().unwrap(), Entity::new(0, 1));
        assert_eq!(allocator.allocate().unwrap(), Entity::new(2, 1));
        assert!(allocator.is_alive(b));
        assert!(!allocator.is_alive(a));
    }

    #[test]
    fn freeing_twice_or_stale_changes_nothing() {
        let mut allocator = EntityAllocator::default();
        let a = allocator.allocate().unwrap();
        assert!(allocator.free(a));
        assert!(!allocator.free(a));
        assert!(!allocator.free(Entity::new(5, 0)));
        assert_eq!(allocator.free_slots().collect::<Vec<_>>(), vec![0]);
    }

    #[test]
    fn finds_the_live_entity_in_a_slot() {
        let mut allocator = EntityAllocator::new();
        let a = allocator.allocate().unwrap();
        assert_eq!(allocator.entity_at(0), Some(a));
        allocator.free(a);
        assert_eq!(allocator.entity_at(0), None);
        assert_eq!(allocator.entity_at(9), None);
    }

    #[test]
    fn refuses_past_the_limit() {
        let mut allocator = EntityAllocator::with_limit(1);
        allocator.allocate().unwrap();
        assert_eq!(allocator.allocate(), Err(AllocatorError::Full));
    }

    #[test]
    fn rebuilds_from_parts() {
        let allocator = EntityAllocator::from_parts(vec![3, 1], BTreeSet::from([1])).unwrap();
        assert_eq!(allocator.generations(), &[3, 1]);
        assert!(allocator.is_alive(Entity::new(0, 3)));
        assert_eq!(
            EntityAllocator::from_parts(vec![0], BTreeSet::from([4])),
            Err(AllocatorError::FreeSlotOutOfRange(4))
        );
    }
}

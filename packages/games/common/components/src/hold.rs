//! Bodies made of parts, and things held and put away (D-76).
//!
//! Every thing that can be carried, and every part of a body, has an
//! [`Attached`]: loose on its tile, a part of a body, held in a hand, or
//! inside a container. [`Links`] reads them all and answers what a hand
//! holds, what a container holds, which parts a body has, and what a
//! thing finally hangs from.

use crate::Attached;
use antwika_domain::entity::Entity;
use std::collections::BTreeMap;

/// How a thing is attached.
pub const LOOSE: u32 = 0;
pub const PART: u32 = 1;
pub const HELD: u32 = 2;
pub const INSIDE: u32 = 3;

/// What a hand is asked to do.
pub const TAKE: u32 = 1;
pub const PUT: u32 = 2;

/// The longest chain followed from a thing to what it hangs from.
const DEPTH: usize = 8;

/// Every thing's attachment, by slot, and the same read the other way.
#[derive(Clone, Debug, Default)]
pub struct Links {
    of: BTreeMap<u32, Attached>,
    held: BTreeMap<u32, u32>,
    inside: BTreeMap<u32, Vec<u32>>,
    parts: BTreeMap<u32, Vec<u32>>,
}

impl Links {
    /// Reads the attachments of `slots` from their `values`, each
    /// [`Attached::WORDS`] long. One to an entity that is gone counts as
    /// loose.
    #[must_use]
    pub fn new(slots: &[u32], values: &[u32], generations: &[u32]) -> Self {
        let mut links = Self::default();
        for (&slot, words) in slots.iter().zip(values.chunks(Attached::WORDS)) {
            let mut attached = Attached::read(words);
            if attached.how != LOOSE && !alive(generations, attached.to) {
                attached = Attached {
                    to: Entity::NONE,
                    how: LOOSE,
                };
            }
            links.set(slot, attached);
        }
        links
    }

    /// How `slot` is attached, if it can be.
    #[must_use]
    pub fn of(&self, slot: u32) -> Option<Attached> {
        self.of.get(&slot).copied()
    }

    /// Attaches `slot` anew.
    pub fn set(&mut self, slot: u32, attached: Attached) {
        if let Some(old) = self.of.insert(slot, attached) {
            let to = old.to.slot;
            match old.how {
                HELD => {
                    self.held.remove(&to);
                }
                INSIDE => remove(&mut self.inside, to, slot),
                PART => remove(&mut self.parts, to, slot),
                _ => {}
            }
        }
        let to = attached.to.slot;
        match attached.how {
            HELD => {
                self.held.insert(to, slot);
            }
            INSIDE => self.inside.entry(to).or_default().push(slot),
            PART => self.parts.entry(to).or_default().push(slot),
            _ => {}
        }
    }

    /// What the hand in `slot` holds.
    #[must_use]
    pub fn held_by(&self, hand: u32) -> Option<u32> {
        self.held.get(&hand).copied()
    }

    /// What is inside the container in `slot`, in slot order.
    #[must_use]
    pub fn inside(&self, container: u32) -> Vec<u32> {
        let mut inside = self.inside.get(&container).cloned().unwrap_or_default();
        inside.sort_unstable();
        inside
    }

    /// The parts of the body in `slot`, in slot order.
    #[must_use]
    pub fn parts(&self, body: u32) -> Vec<u32> {
        let mut parts = self.parts.get(&body).cloned().unwrap_or_default();
        parts.sort_unstable();
        parts
    }

    /// The body a part belongs to.
    #[must_use]
    pub fn body(&self, part: u32) -> Option<u32> {
        self.of(part)
            .filter(|attached| attached.how == PART)
            .map(|attached| attached.to.slot)
    }

    /// What `slot` finally hangs from, and whether it is shut away
    /// inside something on the way: a coin in a purse in a hand hangs
    /// from the dwarf, out of sight.
    #[must_use]
    pub fn root(&self, slot: u32) -> (u32, bool) {
        let (mut at, mut hidden) = (slot, false);
        for _ in 0..DEPTH {
            match self.of(at).filter(|attached| attached.how != LOOSE) {
                Some(attached) => {
                    hidden |= attached.how == INSIDE;
                    at = attached.to.slot;
                }
                None => break,
            }
        }
        (at, hidden)
    }

    /// Whether `slot` hangs, at any depth, from `from`.
    #[must_use]
    pub fn within(&self, slot: u32, from: u32) -> bool {
        let mut at = slot;
        (0..DEPTH).any(
            |_| match self.of(at).filter(|attached| attached.how != LOOSE) {
                Some(attached) => {
                    at = attached.to.slot;
                    at == from
                }
                None => false,
            },
        )
    }
}

/// Whether `entity` is alive at the generation the kernel sees.
#[must_use]
pub fn alive(generations: &[u32], entity: Entity) -> bool {
    usize::try_from(entity.slot)
        .ok()
        .and_then(|index| generations.get(index))
        .is_some_and(|&generation| generation == entity.generation)
}

/// Whether two tiles are the same or touch, corners too: within reach.
#[must_use]
pub fn near(a: (i32, i32), b: (i32, i32)) -> bool {
    a.0.abs_diff(b.0) <= 1 && a.1.abs_diff(b.1) <= 1
}

fn remove(lists: &mut BTreeMap<u32, Vec<u32>>, key: u32, slot: u32) {
    lists
        .get_mut(&key)
        .into_iter()
        .for_each(|list| list.retain(|&other| other != slot));
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects)]
mod tests {
    use super::*;

    fn link(to: u32, how: u32) -> Vec<u32> {
        Attached {
            to: Entity::new(to, 0),
            how,
        }
        .to_words()
    }

    #[test]
    fn follows_what_holds_what() {
        // Body 0 has hands 1 and 2; hand 1 holds purse 3, with coin 4
        // inside; coin 5 is loose; 6 hangs from 9, which is gone.
        let values: Vec<u32> = [
            link(0, PART),
            link(0, PART),
            link(1, HELD),
            link(3, INSIDE),
            link(0, LOOSE),
            link(9, HELD),
        ]
        .concat();
        let mut links = Links::new(&[1, 2, 3, 4, 5, 6], &values, &[0; 7]);
        assert_eq!(links.parts(0), vec![1, 2]);
        assert_eq!(links.body(1), Some(0));
        assert_eq!(links.body(3), None);
        assert_eq!(links.held_by(1), Some(3));
        assert_eq!(links.held_by(2), None);
        assert_eq!(links.inside(3), vec![4]);
        assert_eq!(links.root(4), (0, true));
        assert_eq!(links.root(3), (0, false));
        assert_eq!(links.root(5), (5, false));
        assert_eq!(links.of(6).unwrap().how, LOOSE, "its holder is gone");
        assert!(links.within(4, 1) && !links.within(1, 4));
        // The purse moves to the other hand, and the coin onto the ground.
        links.set(3, Attached::read(&link(2, HELD)));
        links.set(4, Attached::read(&link(0, LOOSE)));
        assert_eq!((links.held_by(1), links.held_by(2)), (None, Some(3)));
        assert!(links.inside(3).is_empty());
        links.set(1, Attached::read(&link(7, LOOSE)));
        assert_eq!(links.parts(0), vec![2]);
        assert!(near((1, 1), (2, 0)) && !near((1, 1), (3, 1)));
        assert!(!alive(&[0], Entity::NONE));
    }
}

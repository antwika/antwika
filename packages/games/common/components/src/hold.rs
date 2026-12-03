//! Bodies made of parts, and things held and put away (D-76).
//!
//! Every thing that can be carried, and every part of a body, has an
//! [`Attached`]: loose on its tile, a part of a body, held in a hand, or
//! inside a container. [`Links`] reads them all and answers what a hand
//! holds, what a container holds, which parts a body has, and what a
//! thing finally hangs from. A part may grow from another part, a hand
//! from a forearm, and works only while every part between it and the
//! body is whole (D-90).

use crate::{Attached, Health};
use antwika_abi::kernel::Shared;
use antwika_domain::entity::Entity;
use antwika_domain::storage::ColumnRef;
use std::collections::BTreeMap;
use std::sync::Arc;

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

/// The links of the frame being run, worked out once (D-99).
static LINKS: Shared<Links> = Shared::new();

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

    /// The links of a tick's frozen Attached column, worked out once a
    /// frame and shared by every system of the plugin that reads it
    /// (D-99), where [`Links::new`] works them out for each.
    #[must_use]
    pub fn shared(frame: u64, attached: ColumnRef<'_>, generations: &[u32]) -> Arc<Self> {
        LINKS.get(frame, || {
            Self::new(attached.slots, attached.values, generations)
        })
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

    /// The parts of the body in `slot`, and theirs in turn, a hand on a
    /// forearm on an arm on a chest (D-90), in slot order.
    #[must_use]
    pub fn parts(&self, body: u32) -> Vec<u32> {
        let mut parts = Vec::new();
        let mut next = vec![body];
        for _ in 0..DEPTH {
            next = next
                .iter()
                .flat_map(|at| self.parts.get(at).into_iter().flatten().copied())
                .collect();
            parts.extend(&next);
        }
        parts.sort_unstable();
        parts
    }

    /// What a part is attached to as a part: the part it grows from, or
    /// the body.
    #[must_use]
    pub fn parent(&self, part: u32) -> Option<u32> {
        self.of(part)
            .filter(|attached| attached.how == PART)
            .map(|attached| attached.to.slot)
    }

    /// A part and the parts it grows from, up to its body.
    #[must_use]
    pub fn chain(&self, part: u32) -> Vec<u32> {
        let mut chain = vec![part];
        let mut at = part;
        for _ in 0..DEPTH {
            match self.parent(at).filter(|&up| self.parent(up).is_some()) {
                Some(up) => {
                    chain.push(up);
                    at = up;
                }
                None => break,
            }
        }
        chain
    }

    /// The body a part belongs to, however many parts lie between.
    #[must_use]
    pub fn body(&self, part: u32) -> Option<u32> {
        let mut body = self.parent(part)?;
        for _ in 0..DEPTH {
            match self.parent(body) {
                Some(up) => body = up,
                None => break,
            }
        }
        Some(body)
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

/// Whether a part works (D-90): it, and every part between it and its
/// body, has health left. A part with no Health always works.
#[must_use]
pub fn works(links: &Links, healths: ColumnRef<'_>, part: u32) -> bool {
    works_with(links, &whole(healths), part)
}

/// Whether a part works, by `whole`, which says whether one part has
/// health left.
#[must_use]
pub fn works_with(links: &Links, whole: &impl Fn(u32) -> bool, part: u32) -> bool {
    links.chain(part).iter().all(|&at| whole(at))
}

/// Whether the part in a slot has health left, by its Health: a part
/// with none has.
fn whole(healths: ColumnRef<'_>) -> impl Fn(u32) -> bool + '_ {
    move |part| {
        healths
            .get(part)
            .is_none_or(|words| Health::read(words).amount > 0)
    }
}

/// Whether the body `body` lives (D-95): every vital part of it works.
/// A body with no vital parts at all lives.
#[must_use]
pub fn lives(links: &Links, healths: ColumnRef<'_>, vitals: ColumnRef<'_>, body: u32) -> bool {
    lives_with(links, &whole(healths), vitals, body)
}

/// Whether a body lives, by `whole`, as [`works_with`] has it.
#[must_use]
pub fn lives_with(
    links: &Links,
    whole: &impl Fn(u32) -> bool,
    vitals: ColumnRef<'_>,
    body: u32,
) -> bool {
    links
        .parts(body)
        .into_iter()
        .filter(|&part| vitals.get(part).is_some())
        .all(|part| works_with(links, whole, part))
}

/// The body a part is of, or the thing itself if it is no part.
#[must_use]
pub fn body_of(links: &Links, slot: u32) -> u32 {
    links.body(slot).unwrap_or(slot)
}

/// How often a part with energy mends a point of health, and the
/// energy each point costs it (D-90).
pub const MEND_EVERY: u64 = 20;
pub const MEND: u32 = 2;
/// How often a part with no energy left loses a point of health.
pub const STARVE_EVERY: u64 = 10;

/// Whether a part with `health` and `energy` left, of a body that
/// `lives`, mends at `tick`: the energy system and the health system both
/// ask, so the cost is paid exactly when the health comes back. Nothing
/// of a dead body mends (D-95).
#[must_use]
pub fn mends(health: Health, energy: u32, tick: u64, lives: bool) -> bool {
    lives && health.amount < health.most && energy >= MEND && tick.is_multiple_of(MEND_EVERY)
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

    #[test]
    fn parts_grow_from_parts_and_work_while_all_between_are_whole() {
        // Body 0: chest 1, arm 2 on the chest, hand 3 on the arm, and eye
        // 4 straight on the body; the arm is broken.
        let values: Vec<u32> =
            [link(0, PART), link(1, PART), link(2, PART), link(0, PART)].concat();
        let links = Links::new(&[1, 2, 3, 4], &values, &[0; 5]);
        assert_eq!(links.parts(0), vec![1, 2, 3, 4]);
        assert_eq!(links.body(3), Some(0));
        assert_eq!(links.parent(3), Some(2));
        assert_eq!(links.chain(3), vec![3, 2, 1]);
        assert_eq!(links.chain(4), vec![4]);
        let health = |amount| Health { amount, most: 9 }.to_words();
        let healths = antwika_domain::storage::SparseSet::from_parts(
            2,
            vec![1, 2, 3],
            [health(9), health(0), health(9)].concat(),
        )
        .unwrap();
        let works = |part| works(&links, healths.view(), part);
        assert!(
            works(1) && !works(2) && !works(3),
            "the hand hangs from the broken arm"
        );
        assert!(works(4), "no Health: it works");
        // The arm vital, the body dies; the eye vital and whole, it lives.
        let vital =
            |slot| antwika_domain::storage::SparseSet::from_parts(0, vec![slot], vec![]).unwrap();
        assert!(!lives(&links, healths.view(), vital(2).view(), 0));
        assert!(lives(&links, healths.view(), vital(4).view(), 0));
    }
}

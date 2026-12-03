//! Hands taking and putting things, as bodies can (D-76, D-77).
//!
//! A hand takes a thing lying within reach of its body, or one inside a
//! container it can get into: a container within reach, wherever it is
//! (on the ground, in its own body's other hand, in someone else's), that
//! the hand is not itself holding, and that is not locked against it. A
//! Lock lets in only a body carrying its key, and with a slot lets
//! anyone put things in. A hand puts what it holds on the ground under
//! its body, into a container it can get into, or into any empty part
//! that holds things, a hand or a mouth, of a body within reach: its
//! own, or another's.

use antwika_abi::kernel::{CpuKernel, Kernel};
use antwika_domain::entity::Entity;
use antwika_domain::storage::ColumnRef;
use common_components::hold::{HELD, INSIDE, LOOSE, Links, PART, PUT, TAKE, alive, near, works};
use common_components::rules::{entity, value_mut};
use common_components::{Attached, Container, Deed, Grip, Lock, Tile, Walker};

/// The grasp kernel.
pub struct Grasp;

/// A thing a hand moved: how it is attached now, and the tile it was
/// put down on, if it was.
type Move = (u32, Attached, Option<(i32, i32)>);

/// What the kernel knows of the world, to judge one hand's grip.
struct Scene<'a> {
    links: Links,
    hands: ColumnRef<'a>,
    mouths: ColumnRef<'a>,
    containers: ColumnRef<'a>,
    locks: ColumnRef<'a>,
    walkers: ColumnRef<'a>,
    healths: ColumnRef<'a>,
    generations: &'a [u32],
}

impl Scene<'_> {
    /// The tile a thing is on: where what it hangs from walks or lies.
    fn spot(&self, slot: u32, tiles: &[(u32, (i32, i32))]) -> Option<(i32, i32)> {
        let (root, _) = self.links.root(slot);
        self.walkers
            .get(root)
            .map(|words| {
                let walker = Walker::read(words);
                (walker.x, walker.y)
            })
            .or_else(|| {
                tiles
                    .binary_search_by_key(&root, |&(slot, _)| slot)
                    .ok()
                    .map(|index| tiles[index].1)
            })
    }

    fn reaches(&self, body: u32, slot: u32, tiles: &[(u32, (i32, i32))]) -> bool {
        self.spot(body, tiles)
            .zip(self.spot(slot, tiles))
            .is_some_and(|(a, b)| near(a, b))
    }

    /// Whether `body` carries `key`: holds it, or has it in something it
    /// holds.
    fn carries(&self, body: u32, key: Entity) -> bool {
        alive(self.generations, key) && self.links.root(key.slot).0 == body
    }

    /// Whether a hand of `body` can get into `container`, to take a
    /// thing out or, when not `taking`, to put one in. A container
    /// inside another is got into through it.
    fn opens(
        &self,
        hand: u32,
        body: u32,
        container: u32,
        taking: bool,
        tiles: &[(u32, (i32, i32))],
    ) -> bool {
        let busy = self.links.held_by(hand) == Some(container);
        let unlocked = self
            .locks
            .get(container)
            .map(Lock::read)
            .is_none_or(|lock| (lock.slot && !taking) || self.carries(body, lock.key));
        let link = self.links.of(container).unwrap_or_default();
        let at_hand = link.how != PART
            && if link.how == INSIDE {
                self.opens(hand, body, link.to.slot, true, tiles)
            } else {
                self.reaches(body, container, tiles)
            };
        !busy && unlocked && at_hand
    }

    /// Whether `entity` is alive and can be held: it has an attachment,
    /// and it is not a part of a body.
    fn thing(&self, entity: Entity) -> bool {
        alive(self.generations, entity)
            && self
                .links
                .of(entity.slot)
                .is_some_and(|attached| attached.how != PART)
    }

    /// Carries out one hand's grip, if the body can; returns the new
    /// attachment of what moved, and where it was dropped.
    fn grip(&self, hand: u32, grip: &Grip, tiles: &[(u32, (i32, i32))]) -> Option<Move> {
        let body = self
            .links
            .body(hand)
            .filter(|_| self.hands.get(hand).is_some() && works(&self.links, self.healths, hand))?;
        let held = self.links.held_by(hand);
        let into = grip.into;
        let attach = |to, how| Attached { to, how };
        match grip.act {
            TAKE if held.is_none() && self.thing(grip.item) => {
                let item = grip.item.slot;
                let link = self.links.of(item)?;
                let can = match link.how {
                    LOOSE => self.reaches(body, item, tiles),
                    INSIDE => self.opens(hand, body, link.to.slot, true, tiles),
                    _ => false,
                };
                can.then_some((item, attach(entity(self.generations, hand), HELD), None))
            }
            PUT if held.is_some_and(|item| item == grip.item.slot) => {
                let item = grip.item.slot;
                if into == Entity::NONE {
                    let ground = self.spot(body, tiles)?;
                    return Some((item, attach(into, LOOSE), Some(ground)));
                }
                if !alive(self.generations, into) || self.links.within(into.slot, item) {
                    return None;
                }
                let target = into.slot;
                if let Some(words) = self.containers.get(target) {
                    let room = self.links.inside(target).len()
                        < usize::try_from(Container::read(words).capacity).unwrap_or(0);
                    return (room && self.opens(hand, body, target, false, tiles)).then_some((
                        item,
                        attach(into, INSIDE),
                        None,
                    ));
                }
                // Any empty part that holds things, of a body in reach.
                let holds = (self.hands.get(target).is_some() || self.mouths.get(target).is_some())
                    && works(&self.links, self.healths, target);
                let other = self.links.body(target).filter(|_| holds)?;
                let handed =
                    self.links.held_by(target).is_none() && self.reaches(body, other, tiles);
                handed.then_some((item, attach(into, HELD), None))
            }
            _ => None,
        }
    }
}

antwika_abi::reads! {
    /// The components `grasp` reads.
    pub struct GraspReads {
        grip: crate::Grip,
        hand: crate::Hand,
        container: crate::Container,
        walker: crate::Walker,
        mouth: crate::Mouth,
        lock: crate::Lock,
        health: crate::Health,
    }
}

antwika_abi::writes! {
    /// The components `grasp` writes.
    pub struct GraspWrites {
        attached: crate::Attached,
        tile: crate::Tile,
        deed: crate::Deed,
    }
}

impl CpuKernel for Grasp {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = GraspReads::of(kernel);
        let GraspReads {
            grip: grips,
            hand: hands,
            container: containers,
            walker: walkers,
            mouth: mouths,
            lock: locks,
            health: healths,
            ..
        } = reading;
        let generations = kernel.generations();
        let Some(GraspWrites {
            attached,
            tile: tiles,
            deed: deeds,
            ..
        }) = GraspWrites::of(kernel)
        else {
            return Err(1);
        };
        let mut scene = Scene {
            links: Links::new(attached.slots, attached.values, generations),
            hands,
            mouths,
            containers,
            locks,
            walkers,
            healths,
            generations,
        };
        let mut lying: Vec<(u32, (i32, i32))> = tiles
            .entries()
            .map(|(slot, words)| {
                let tile = Tile::read(words);
                (slot, (tile.x, tile.y))
            })
            .collect();
        let mut moved = Vec::new();
        // Hands in slot order, each seeing what those before it did.
        for (&hand, words) in grips.slots.iter().zip(grips.values.chunks(Grip::WORDS)) {
            let grip = Grip::read(words);
            let done = scene.grip(hand, &grip, &lying);
            if let Some((item, link, ground)) = done {
                scene.links.set(item, link);
                // Later hands this tick find it where it was put down.
                ground
                    .zip(lying.binary_search_by_key(&item, |&(slot, _)| slot).ok())
                    .into_iter()
                    .for_each(|(at, index)| lying[index].1 = at);
                moved.push((item, link, ground));
            }
            let deed = Deed {
                act: grip.act,
                item: grip.item,
                into: grip.into,
                done: done.is_some(),
            };
            value_mut(deeds, hand)
                .into_iter()
                .for_each(|words| deed.write(words));
        }
        for (item, link, ground) in moved {
            value_mut(attached, item)
                .into_iter()
                .for_each(|words| link.write(words));
            ground
                .and_then(|(x, y)| Some((value_mut(tiles, item)?, Tile::at(x, y))))
                .into_iter()
                .for_each(|(words, tile)| tile.write(words));
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use crate::testing::system;
    use antwika_test_kit::{column, run_system};
    use common_components::Health;
    use std::collections::BTreeMap;

    const SLOTS: u32 = 16;

    /// Body 0 at (5, 5) has hands 1 and 2 and mouth 13; body 3 at (6, 5)
    /// hand 4; body 9, far off at (20, 20), hand 10. Hand 1 holds purse
    /// 5, with room for one, which holds pouch 6, which holds coin 12.
    /// Coin 7 lies at (5, 6), coin 8 far off, key 14 far off. Till 11
    /// stands at (6, 6) with coin 15 inside, locked by key 14 with a
    /// slot. The purse, if dropped, was last on (5, 4). `more` changes
    /// how things are attached, `locks` adds locks.
    fn tick(
        more: &[(u32, Attached)],
        locks: &[(u32, Lock)],
        grips: &[(u32, Grip)],
    ) -> (Vec<Attached>, Vec<Tile>, Vec<bool>) {
        tick_broken(more, locks, grips, &[])
    }

    /// As [`tick`], with the parts `broken` broken.
    fn tick_broken(
        more: &[(u32, Attached)],
        locks: &[(u32, Lock)],
        grips: &[(u32, Grip)],
        broken: &[u32],
    ) -> (Vec<Attached>, Vec<Tile>, Vec<bool>) {
        let to = |slot, how| Attached {
            to: Entity::new(slot, 0),
            how,
        };
        let mut links: BTreeMap<u32, Attached> = [
            (1, to(0, PART)),
            (2, to(0, PART)),
            (13, to(0, PART)),
            (4, to(3, PART)),
            (10, to(9, PART)),
            (5, to(1, HELD)),
            (6, to(5, INSIDE)),
            (12, to(6, INSIDE)),
            (15, to(11, INSIDE)),
            (7, Attached::default()),
            (8, Attached::default()),
            (14, Attached::default()),
        ]
        .into();
        links.extend(more.iter().copied());
        let mut locked: BTreeMap<u32, Lock> = [(
            11,
            Lock {
                key: Entity::new(14, 0),
                slot: true,
            },
        )]
        .into();
        locked.extend(locks.iter().copied());
        let words = |values: Vec<(u32, Vec<u32>)>, size| {
            let pairs: Vec<(u32, &[u32])> = values
                .iter()
                .map(|(slot, words)| (*slot, &words[..]))
                .collect();
            column(size, &pairs)
        };
        let walker = |x, y| {
            Walker {
                x,
                y,
                ..Walker::default()
            }
            .to_words()
        };
        let tile = |x, y| Tile::at(x, y).to_words();
        let marks = |slots: &[u32]| slots.iter().map(|&slot| (slot, Vec::new())).collect();
        let reads = [
            words(
                grips
                    .iter()
                    .map(|(slot, grip)| (*slot, grip.to_words()))
                    .collect(),
                Grip::WORDS as u32,
            ),
            words(marks(&[1, 2, 4, 10]), 0),
            words(
                vec![
                    (5, Container { capacity: 1 }.to_words()),
                    (6, Container { capacity: 9 }.to_words()),
                    (11, Container { capacity: 9 }.to_words()),
                ],
                Container::WORDS as u32,
            ),
            words(
                vec![(0, walker(5, 5)), (3, walker(6, 5)), (9, walker(20, 20))],
                Walker::WORDS as u32,
            ),
            words(marks(&[13]), 0),
            words(
                locked
                    .iter()
                    .map(|(slot, lock)| (*slot, lock.to_words()))
                    .collect(),
                Lock::WORDS as u32,
            ),
            words(
                broken
                    .iter()
                    .map(|&slot| (slot, Health { amount: 0, most: 9 }.to_words()))
                    .collect(),
                Health::WORDS as u32,
            ),
        ];
        let mut writes = [
            words(
                links
                    .iter()
                    .map(|(slot, link)| (*slot, link.to_words()))
                    .collect(),
                Attached::WORDS as u32,
            ),
            words(
                vec![
                    (5, tile(5, 4)),
                    (7, tile(5, 6)),
                    (8, tile(30, 30)),
                    (11, tile(6, 6)),
                    (14, tile(30, 30)),
                ],
                Tile::WORDS as u32,
            ),
            words(
                [1, 2, 4, 10]
                    .map(|slot| (slot, Deed::default().to_words()))
                    .to_vec(),
                Deed::WORDS as u32,
            ),
        ];
        run_system(
            system("grasp").as_ref(),
            &reads,
            &mut writes,
            SLOTS,
            &BTreeMap::new(),
        )
        .unwrap();
        let attached = (0..SLOTS)
            .map(|slot| {
                writes[0]
                    .get(slot)
                    .map_or(Attached::default(), Attached::read)
            })
            .collect();
        let tiles = (0..SLOTS)
            .map(|slot| writes[1].get(slot).map_or(Tile::default(), Tile::read))
            .collect();
        let done = (0..SLOTS)
            .map(|slot| {
                writes[2]
                    .get(slot)
                    .is_some_and(|words| Deed::read(words).done)
            })
            .collect();
        (attached, tiles, done)
    }

    fn item(slot: u32) -> Entity {
        Entity::new(slot, 0)
    }

    fn take(slot: u32) -> Grip {
        Grip {
            act: TAKE,
            item: item(slot),
            into: Entity::NONE,
        }
    }

    fn put(slot: u32, into: Entity) -> Grip {
        Grip {
            act: PUT,
            item: item(slot),
            into,
        }
    }

    fn held(slot: u32) -> Attached {
        Attached {
            to: item(slot),
            how: HELD,
        }
    }

    /// Whether one grip, alone, is done.
    fn does(more: &[(u32, Attached)], hand: u32, grip: Grip) -> bool {
        tick(more, &[], &[(hand, grip)]).2[hand as usize]
    }

    #[test]
    fn hands_take_what_is_in_reach_and_from_any_open_container_they_reach() {
        assert!(run_system(system("grasp").as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        // Hand 1 is full; hand 2 takes the pouch from the purse hand 1
        // holds; body 3 takes the coin lying by body 0; body 9 is too far.
        let (attached, _, done) = tick(
            &[],
            &[],
            &[(1, take(7)), (2, take(6)), (4, take(7)), (10, take(8))],
        );
        assert_eq!(
            (done[1], done[2], done[4], done[10]),
            (false, true, true, false)
        );
        assert_eq!((attached[6], attached[7]), (held(2), held(4)));
        // Body 3 can steal from the purse body 0 holds, and reach into the
        // pouch inside it; body 9 cannot reach either.
        assert!(does(&[], 4, take(6)));
        assert!(does(&[], 2, take(12)));
        assert!(!does(&[], 10, take(12)));
        // A purse on the ground opens to one hand within reach.
        assert!(does(&[(5, Attached::default())], 2, take(6)));
        // Nobody takes a part, a thing that is gone, a thing from a hand,
        // or does what no hand can.
        assert!(!does(&[], 2, take(1)));
        let gone = Grip {
            item: Entity::new(7, 1),
            ..take(7)
        };
        assert!(!does(&[], 2, gone));
        assert!(!does(&[], 2, take(5)));
        assert!(!does(&[], 2, Grip { act: 9, ..take(7) }));
        // A grip on what is not a hand does nothing.
        assert!(!does(&[(3, Attached::default())], 3, take(7)));
    }

    #[test]
    fn a_broken_hand_takes_nothing_and_a_broken_mouth_is_given_nothing() {
        let (_, _, done) = tick_broken(&[], &[], &[(4, take(7))], &[4]);
        assert!(!done[4]);
        let (_, _, done) = tick_broken(&[(7, held(2))], &[], &[(2, put(7, item(13)))], &[13]);
        assert!(!done[2]);
        let (_, _, done) = tick_broken(&[(7, held(2))], &[], &[(2, put(7, item(13)))], &[]);
        assert!(done[2], "whole, it takes it");
    }

    #[test]
    fn a_lock_keeps_out_all_but_the_body_with_its_key_and_a_slot_lets_anyone_pay() {
        // Coin 7 in hand 2: the till's slot takes it, but its coin stays in.
        assert!(does(&[(7, held(2))], 2, put(7, item(11))));
        assert!(!does(&[], 2, take(15)));
        // With the key in hand 1, body 0 takes the coin out.
        assert!(does(
            &[(14, held(1)), (5, Attached::default())],
            2,
            take(15)
        ));
        // A lock without a slot keeps things out too, but not from the key
        // carrier, even with the key inside something it carries.
        let shut = Lock {
            key: item(14),
            slot: false,
        };
        let (_, _, done) = tick(&[(7, held(2))], &[(6, shut)], &[(2, put(7, item(6)))]);
        assert!(!done[2]);
        let (_, _, done) = tick(
            &[
                (7, held(2)),
                (
                    14,
                    Attached {
                        to: item(5),
                        how: INSIDE,
                    },
                ),
            ],
            &[(6, shut)],
            &[(2, put(7, item(6)))],
        );
        assert!(done[2]);
    }

    #[test]
    fn hands_put_things_down_away_and_into_any_empty_hand_or_mouth_in_reach() {
        // The purse is full; the hand holding it cannot open it.
        assert!(!does(&[(7, held(2))], 2, put(7, item(5))));
        assert!(!does(&[], 1, put(5, item(5))));
        // Not into what it holds, a dead thing, or what holds nothing.
        assert!(!does(&[], 1, put(5, item(6))));
        assert!(!does(&[], 1, put(5, Entity::new(11, 3))));
        assert!(!does(&[], 1, put(5, item(7))));
        assert!(!does(&[], 1, put(7, Entity::NONE)), "it holds no coin");
        // On the ground under body 0.
        let (attached, tiles, done) = tick(&[], &[], &[(1, put(5, Entity::NONE))]);
        assert!(done[1]);
        assert_eq!((attached[5].how, tiles[5]), (LOOSE, Tile::at(5, 5)));
        // Into body 3's empty hand, not a full one or one far off.
        let (attached, _, _) = tick(&[], &[], &[(1, put(5, item(4)))]);
        assert_eq!(attached[5], held(4));
        assert!(!does(&[(7, held(4))], 1, put(5, item(4))));
        assert!(!does(&[], 1, put(5, item(10))));
        // Into its own mouth, or fed into body 0's by body 3.
        let (attached, _, _) = tick(&[(7, held(2))], &[], &[(2, put(7, item(13)))]);
        assert_eq!(attached[7], held(13));
        assert!(does(&[(7, held(4))], 4, put(7, item(13))));
        assert!(!does(&[(7, held(4)), (8, held(13))], 4, put(7, item(13))));
    }
}

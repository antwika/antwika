//! Hands taking and putting things, as bodies can (D-76).

use antwika_abi::kernel::{CpuKernel, Kernel};
use antwika_domain::entity::Entity;
use antwika_domain::storage::ColumnRef;
use common_components::hold::{HELD, INSIDE, LOOSE, Links, PUT, TAKE, alive, near};
use common_components::rules::{entity, value_mut};
use common_components::{Attached, Container, Deed, Grip, Tile, Walker};

/// The grasp kernel.
pub struct Grasp;

/// A thing a hand moved: how it is attached now, and the tile it was
/// put down on, if it was.
type Move = (u32, Attached, Option<(i32, i32)>);

/// What the kernel knows of the world, to judge one hand's grip.
struct Scene<'a> {
    links: Links,
    hands: ColumnRef<'a>,
    containers: ColumnRef<'a>,
    walkers: ColumnRef<'a>,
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

    /// Whether a hand of `body` can get at what is inside `container`:
    /// one it holds in another of its hands, or one within reach that no
    /// one holds. A held purse takes two hands to open.
    fn opens(&self, hand: u32, body: u32, container: u32, tiles: &[(u32, (i32, i32))]) -> bool {
        match self.links.of(container).map(|attached| attached.how) {
            Some(HELD) => self
                .links
                .of(container)
                .map(|attached| attached.to.slot)
                .is_some_and(|holder| holder != hand && self.links.body(holder) == Some(body)),
            Some(LOOSE) | None => self.reaches(body, container, tiles),
            _ => false,
        }
    }

    fn reaches(&self, body: u32, slot: u32, tiles: &[(u32, (i32, i32))]) -> bool {
        self.spot(body, tiles)
            .zip(self.spot(slot, tiles))
            .is_some_and(|(a, b)| near(a, b))
    }

    /// Whether `entity` is alive and can be held: it has an attachment,
    /// and it is not a part of a body.
    fn thing(&self, entity: Entity) -> bool {
        alive(self.generations, entity)
            && self
                .links
                .of(entity.slot)
                .is_some_and(|attached| attached.how != common_components::hold::PART)
    }

    /// Carries out one hand's grip, if the body can; returns the new
    /// attachment of what moved, and where it was dropped.
    fn grip(&self, hand: u32, grip: &Grip, tiles: &[(u32, (i32, i32))]) -> Option<Move> {
        let body = self
            .links
            .body(hand)
            .filter(|_| self.hands.get(hand).is_some())?;
        let held = self.links.held_by(hand);
        let this = |how| Attached {
            to: entity(self.generations, hand),
            how,
        };
        match grip.act {
            TAKE if held.is_none() && self.thing(grip.item) => {
                let item = grip.item.slot;
                let attached = self.links.of(item)?;
                let can = match attached.how {
                    LOOSE => self.reaches(body, item, tiles),
                    INSIDE => self.opens(hand, body, attached.to.slot, tiles),
                    _ => false,
                };
                can.then_some((item, this(HELD), None))
            }
            PUT if held.is_some_and(|item| item == grip.item.slot) => {
                let item = grip.item.slot;
                let into = grip.into;
                if into == Entity::NONE {
                    let ground = self.spot(body, tiles)?;
                    return Some((
                        item,
                        Attached {
                            to: into,
                            how: LOOSE,
                        },
                        Some(ground),
                    ));
                }
                if !alive(self.generations, into) || self.links.within(into.slot, item) {
                    return None;
                }
                let into_slot = into.slot;
                if let Some(words) = self.containers.get(into_slot) {
                    let room = self.links.inside(into_slot).len()
                        < usize::try_from(Container::read(words).capacity).unwrap_or(0);
                    return (room && self.opens(hand, body, into_slot, tiles)).then_some((
                        item,
                        Attached {
                            to: into,
                            how: INSIDE,
                        },
                        None,
                    ));
                }
                let other = self
                    .links
                    .body(into_slot)
                    .filter(|_| self.hands.get(into_slot).is_some())?;
                let handed =
                    self.links.held_by(into_slot).is_none() && self.reaches(body, other, tiles);
                handed.then_some((
                    item,
                    Attached {
                        to: into,
                        how: HELD,
                    },
                    None,
                ))
            }
            _ => None,
        }
    }
}

impl CpuKernel for Grasp {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let (grips, hands, containers, walkers) = (
            kernel.read(0),
            kernel.read(1),
            kernel.read(2),
            kernel.read(3),
        );
        let generations = kernel.generations();
        let [attached, tiles, deeds] = kernel.writes() else {
            return Err(1);
        };
        let mut scene = Scene {
            links: Links::new(attached.slots, attached.values, generations),
            hands,
            containers,
            walkers,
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
                .and_then(|(x, y)| Some((value_mut(tiles, item)?, Tile { x, y })))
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
    use common_components::Hand;
    use common_components::hold::PART;
    use std::collections::BTreeMap;

    /// Bodies 0 at (5, 5) with hands 1 and 2, 3 at (6, 5) with hand 4,
    /// and 9 far off at (20, 20) with hand 10. Hand 1 holds purse 5, room
    /// for one, with pouch 6 inside, and pouch 6 holds coin 12; coin 7
    /// lies at (5, 6), coin 8 far off; till 11 stands at (6, 6); the purse,
    /// if dropped, was last on (5, 4). `more`
    /// changes how things are attached.
    fn tick(
        more: &[(u32, Attached)],
        grips: &[(u32, Grip)],
    ) -> (Vec<Attached>, Vec<Tile>, Vec<bool>) {
        let to = |slot, how| Attached {
            to: Entity::new(slot, 0),
            how,
        };
        let mut links: BTreeMap<u32, Attached> = [
            (1, to(0, PART)),
            (2, to(0, PART)),
            (4, to(3, PART)),
            (10, to(9, PART)),
            (5, to(1, HELD)),
            (6, to(5, INSIDE)),
            (12, to(6, INSIDE)),
            (7, to(0, LOOSE)),
            (8, to(0, LOOSE)),
        ]
        .into();
        links.extend(more.iter().copied());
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
        let tile = |x, y| Tile { x, y }.to_words();
        let grip_words: Vec<(u32, Vec<u32>)> = grips
            .iter()
            .map(|(slot, grip)| (*slot, grip.to_words()))
            .collect();
        let reads = [
            words(grip_words, Grip::WORDS as u32),
            words([1, 2, 4, 10].map(|slot| (slot, Vec::new())).to_vec(), 0),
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
            13,
            &BTreeMap::new(),
        )
        .unwrap();
        let attached = (0..13)
            .map(|slot| {
                writes[0]
                    .get(slot)
                    .map_or(Attached::default(), Attached::read)
            })
            .collect();
        let tiles = (0..13)
            .map(|slot| writes[1].get(slot).map_or(Tile::default(), Tile::read))
            .collect();
        let done = (0..13)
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

    #[test]
    fn hands_take_what_they_can_reach_and_open_a_held_purse_only_with_another_hand() {
        assert!(run_system(system("grasp").as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        // Hand 1 is full; hand 2 takes the pouch from the purse hand 1
        // holds; body 3 reaches the coin by body 0; body 9 is too far.
        let (attached, _, done) = tick(
            &[],
            &[(1, take(7)), (2, take(6)), (4, take(7)), (10, take(8))],
        );
        assert_eq!(
            done[1..=10],
            [
                false, true, false, true, false, false, false, false, false, false
            ]
        );
        assert_eq!((attached[6], attached[7]), (held(2), held(4)));
        // Body 3 cannot open body 0's purse, nor anyone take a part or
        // a thing that is gone, nor ask what no hand can do, nor take
        // from a pouch shut inside the purse.
        let gone = Grip {
            item: Entity::new(7, 1),
            ..take(7)
        };
        let (_, _, done) = tick(&[], &[(2, take(12)), (4, take(6)), (10, take(1))]);
        assert!(!done[2] && !done[4] && !done[10]);
        let odd = Grip { act: 9, ..take(7) };
        let (_, _, done) = tick(&[], &[(2, gone), (4, odd)]);
        assert!(!done[2] && !done[4]);
        // A purse on the ground opens to one hand within reach.
        let lies = Attached::default();
        let (attached, _, done) = tick(&[(5, lies)], &[(2, take(6))]);
        assert!(done[2]);
        assert_eq!(attached[6], held(2));
    }

    #[test]
    fn hands_put_things_down_in_containers_and_in_other_hands_as_they_can() {
        // Hand 2 holds coin 7: the purse is full, the till is in reach.
        let (attached, _, done) = tick(&[(7, held(2))], &[(2, put(7, item(5)))]);
        assert!(!done[2]);
        let (attached_2, _, done_2) = tick(&[(7, held(2))], &[(2, put(7, item(11)))]);
        assert!(done_2[2]);
        assert_eq!(attached_2[7].how, INSIDE);
        assert_eq!(attached[7], held(2));
        // The purse cannot go inside itself or what it holds, nor to a
        // dead thing, nor to something that is no hand or container; it
        // goes to the ground under body 0.
        let (_, _, done) = tick(&[], &[(1, put(5, item(5)))]);
        assert!(!done[1]);
        let (_, _, done) = tick(&[], &[(1, put(5, item(6)))]);
        assert!(!done[1]);
        let (_, _, done) = tick(&[], &[(1, put(5, Entity::new(11, 3)))]);
        assert!(!done[1]);
        let (_, _, done) = tick(&[], &[(1, put(5, item(7)))]);
        assert!(!done[1]);
        let (_, _, done) = tick(&[], &[(1, put(7, Entity::NONE))]);
        assert!(!done[1], "it does not hold the coin");
        let (attached, tiles, done) = tick(&[], &[(1, put(5, Entity::NONE))]);
        assert!(done[1]);
        assert_eq!((attached[5].how, tiles[5]), (LOOSE, Tile { x: 5, y: 5 }));
        // Handed to body 3's empty hand, within reach, but not to a full
        // hand or one far off.
        let (attached, _, done) = tick(&[], &[(1, put(5, item(4)))]);
        assert!(done[1]);
        assert_eq!(attached[5], held(4));
        let (_, _, done) = tick(&[(7, held(4))], &[(1, put(5, item(4)))]);
        assert!(!done[1]);
        let (_, _, done) = tick(&[], &[(1, put(5, item(10)))]);
        assert!(!done[1]);
        // A grip on what is not a hand does nothing.
        let (_, _, done) = tick(&[(3, Attached::default())], &[(3, take(7))]);
        assert!(!done[3]);
        let _ = Hand::NAME;
    }
}

//! Water moving between bodies, pools and the earth, never made or lost
//! (D-80).
//!
//! Each tick, in this order: a body loses its Sweat, when due, into the
//! earth; a body that its mind has asked to Drink from a source beside
//! it, and whose mouth is free, takes a sip of it; a working heart sends
//! a little of its body's water to every part that holds water, as it
//! does energy (D-95); and a source the earth seeps into draws from the
//! earth until it is full. Only this
//! system writes Water, and the engine checks its total never changes.

use crate::flow::Stores;
use antwika_abi::kernel::{CpuKernel, Kernel};
use common_components::hold::{Links, alive, near, works};
use common_components::{Drink, Seep, Sweat, Tile, Walker, Water};

/// The water kernel. Settings: `sip`, the most a body drinks a tick,
/// and `flow`, the most the blood gives each part.
pub struct Waters;

antwika_abi::reads! {
    /// The components `water` reads.
    pub struct WatersReads {
        sweat: crate::Sweat,
        seep: crate::Seep,
        earth: crate::Earth,
        drink: crate::Drink,
        walker: crate::Walker,
        tile: crate::Tile,
        mouth: crate::Mouth,
        attached: crate::Attached,
        health: crate::Health,
        heart: crate::Heart,
    }
}

antwika_abi::writes! {
    /// The components `water` writes.
    pub struct WatersWrites {
        water: crate::Water,
    }
}

impl CpuKernel for Waters {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = WatersReads::of(kernel);
        let sip = u32::try_from(kernel.setting("sip", 25)).unwrap_or(25);
        let flow = u32::try_from(kernel.setting("flow", 2)).unwrap_or(2);
        let hearts = reading.heart;
        let WatersReads {
            sweat: sweats,
            seep: seeps,
            earth: earths,
            drink: drinks,
            walker: walkers,
            tile: tiles,
            mouth: mouths,
            attached,
            health: healths,
            ..
        } = reading;
        let generations = kernel.generations();
        let tick = kernel.tick();
        let links = Links::new(attached.slots, attached.values, generations);
        let Some(WatersWrites { water: waters, .. }) = WatersWrites::of(kernel) else {
            return Err(1);
        };
        let mut things = Stores::new(waters.entries().map(|(slot, words)| {
            let water = Water::read(words);
            (slot, water.amount, water.most)
        }));
        let earth = earths
            .slots
            .iter()
            .copied()
            .find(|&slot| things.get(slot).is_some())
            .unwrap_or(u32::MAX);
        let spot = |slot: u32| {
            walkers
                .get(slot)
                .map(Walker::read)
                .map(|walker| (walker.x, walker.y))
                .or_else(|| tiles.get(slot).map(Tile::read).map(|tile| (tile.x, tile.y)))
        };
        for (&body, words) in sweats.slots.iter().zip(sweats.values.chunks(Sweat::WORDS)) {
            let sweat = Sweat::read(words);
            let due = tick.is_multiple_of(u64::from(sweat.every.max(1)));
            things.pour(body, earth, if due { sweat.amount } else { 0 }, false);
        }
        for (&body, words) in drinks.slots.iter().zip(drinks.values.chunks(Drink::WORDS)) {
            let from = Drink::read(words).from;
            let mouth_free = links.parts(body).into_iter().any(|part| {
                mouths.get(part).is_some()
                    && links.held_by(part).is_none()
                    && works(&links, healths, part)
            });
            let beside = spot(body)
                .zip(spot(from.slot))
                .is_some_and(|(a, b)| near(a, b));
            if alive(generations, from) && mouth_free && beside {
                things.pour(from.slot, body, sip, true);
            }
        }
        for &heart in hearts
            .slots
            .iter()
            .filter(|&&heart| works(&links, healths, heart))
        {
            let body = links.body(heart).unwrap_or(heart);
            for part in links.parts(body) {
                things.pour(body, part, flow, true);
            }
        }
        for (&source, words) in seeps.slots.iter().zip(seeps.values.chunks(Seep::WORDS)) {
            things.pour(earth, source, Seep::read(words).rate, true);
        }
        for (slot, words) in waters.entries() {
            things
                .get(slot)
                .into_iter()
                .for_each(|(amount, most)| Water { amount, most }.write(words));
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use crate::testing::system;
    use antwika_domain::entity::Entity;
    use antwika_test_kit::{column, run_system};
    use common_components::hold::{HELD, PART};
    use common_components::{Attached, Health};
    use std::collections::BTreeMap;

    #[test]
    fn bodies_sweat_into_the_earth_drink_from_pools_beside_them_and_pools_seep_back() {
        assert!(run_system(system("water").as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        let water = |amount, most| Water { amount, most }.to_words();
        let walker = |x, y| {
            Walker {
                x,
                y,
                ..Walker::default()
            }
            .to_words()
        };
        let link = |to, how| {
            Attached {
                to: Entity::new(to, 0),
                how,
            }
            .to_words()
        };
        let drink = |from| Drink { from }.to_words();
        // Body 0 at (1, 1) with free mouth 1 drinks from pool 5 at (2, 1);
        // body 2 at (1, 3), its mouth 3 full of thing 4, cannot; body 6
        // far off at (9, 9) cannot reach; body 7 asks of a pool that is
        // gone. Earth 8.
        let reads = [
            column(
                Sweat::WORDS as u32,
                &[(
                    0,
                    &Sweat {
                        amount: 2,
                        every: 1,
                    }
                    .to_words(),
                )],
            ),
            column(Seep::WORDS as u32, &[(5, &[3])]),
            column(0, &[(8, &[])]),
            column(
                Drink::WORDS as u32,
                &[
                    (0, &drink(Entity::new(5, 0))),
                    (2, &drink(Entity::new(5, 0))),
                    (6, &drink(Entity::new(5, 0))),
                    (7, &drink(Entity::new(5, 4))),
                ],
            ),
            column(
                Walker::WORDS as u32,
                &[
                    (0, &walker(1, 1)),
                    (2, &walker(1, 3)),
                    (6, &walker(9, 9)),
                    (7, &walker(2, 2)),
                ],
            ),
            column(Tile::WORDS as u32, &[(5, &Tile::at(2, 1).to_words())]),
            column(0, &[(1, &[]), (3, &[])]),
            column(
                Attached::WORDS as u32,
                &[
                    (1, &link(0, PART)),
                    (3, &link(2, PART)),
                    (4, &link(3, HELD)),
                ],
            ),
        ];
        let start = [
            (0, water(100, 1000)),
            (2, water(100, 1000)),
            (5, water(50, 60)),
            (6, water(100, 1000)),
            (7, water(100, 1000)),
            (8, water(500, 10_000)),
        ];
        let pairs: Vec<(u32, &[u32])> = start
            .iter()
            .map(|(slot, words)| (*slot, &words[..]))
            .collect();
        let mut writes = [column(Water::WORDS as u32, &pairs)];
        let config = BTreeMap::from([("sip".to_string(), 25)]);
        run_system(system("water").as_ref(), &reads, &mut writes, 9, &config).unwrap();
        let amount = |slot| Water::read(writes[0].get(slot).unwrap()).amount;
        // Body 0 sweated 2 and drank 25; the pool, 25 down, seeped 3 back.
        assert_eq!(
            [0, 2, 5, 6, 7, 8].map(amount),
            [123, 100, 28, 100, 100, 499]
        );
        let total: u32 = start.iter().map(|(_, words)| words[0]).sum();
        assert_eq!([0, 2, 5, 6, 7, 8].map(amount).iter().sum::<u32>(), total);
        // With its mouth broken, body 0 cannot drink.
        let mut reads = reads.to_vec();
        let broken = Health { amount: 0, most: 9 }.to_words();
        reads.push(column(Health::WORDS as u32, &[(1, &broken)]));
        let mut writes = [column(Water::WORDS as u32, &pairs)];
        run_system(system("water").as_ref(), &reads, &mut writes, 9, &config).unwrap();
        assert_eq!(Water::read(writes[0].get(0).unwrap()).amount, 98);
    }
}

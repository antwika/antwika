//! Energy moving between things, never made or lost (D-79).
//!
//! Each tick, in this order: a body burns its Upkeep, when due, and its
//! Exertion, into the earth as heat; a mouth takes a bite of the energy
//! in what it holds into its body, and what is left with none is eaten
//! up; and a growing thing draws from the earth until it is full, unless
//! it has been picked: held things do not grow. Only
//! this system writes Energy, and every move takes from one thing what
//! it gives another, so the world's total stays what it was, as the
//! engine checks.

use crate::flow::Stores;
use antwika_abi::command_words::PluginCommand;
use antwika_abi::kernel::{CpuKernel, Kernel};
use common_components::hold::{HELD, Links};
use common_components::rules::entity;
use common_components::{Energy, Exertion, Grow, Upkeep};

/// The energy kernel. Setting: `bite`, the most a mouth takes a tick.
pub struct Flow;

impl CpuKernel for Flow {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let bite = u32::try_from(kernel.setting("bite", 25)).unwrap_or(25);
        let [exertions, upkeeps, grows, earths, attached, mouths] =
            [0, 1, 2, 3, 4, 5].map(|index| kernel.read(index));
        let generations = kernel.generations();
        let tick = kernel.tick();
        let links = Links::new(attached.slots, attached.values, generations);
        let [energies] = kernel.writes() else {
            return Err(1);
        };
        let mut things = Stores::new(energies.entries().map(|(slot, words)| {
            let energy = Energy::read(words);
            (slot, energy.amount, energy.most)
        }));
        // The earth: the first that holds energy. Without one, nothing
        // burns or grows, as there is nowhere for it to go or come from.
        let earth = earths
            .slots
            .iter()
            .copied()
            .find(|&slot| things.get(slot).is_some())
            .unwrap_or(u32::MAX);
        let mut commands = Vec::new();
        for body in things.slots() {
            let upkeep = upkeeps.get(body).map_or(Upkeep::default(), Upkeep::read);
            let due = tick.is_multiple_of(u64::from(upkeep.every.max(1)));
            let work = exertions
                .get(body)
                .map_or(0, |words| Exertion::read(words).amount);
            let burn = work.saturating_add(if due { upkeep.amount } else { 0 });
            // Heat: the earth never refuses it.
            things.pour(body, earth, burn, false);
        }
        for &mouth in mouths.slots {
            let (Some(food), Some(body)) = (links.held_by(mouth), links.body(mouth)) else {
                continue;
            };
            things.pour(food, body, bite, true);
            if things.get(food).is_some_and(|(amount, _)| amount == 0) {
                commands.push(PluginCommand::Despawn(entity(generations, food)));
            }
        }
        for (&slot, words) in grows.slots.iter().zip(grows.values.chunks(Grow::WORDS)) {
            let picked = links.of(slot).is_some_and(|link| link.how == HELD);
            if !picked {
                things.pour(earth, slot, Grow::read(words).rate, true);
            }
        }
        for (slot, words) in energies.entries() {
            things
                .get(slot)
                .into_iter()
                .for_each(|(amount, most)| Energy { amount, most }.write(words));
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use crate::testing::system;
    use antwika_domain::command::Command;
    use antwika_domain::entity::Entity;
    use antwika_test_kit::{column, run_system};
    use common_components::Attached;
    use common_components::hold::PART;
    use std::collections::BTreeMap;

    fn energy(amount: u32, most: u32) -> Vec<u32> {
        Energy { amount, most }.to_words()
    }

    fn link(to: u32, how: u32) -> Vec<u32> {
        Attached {
            to: Entity::new(to, 0),
            how,
        }
        .to_words()
    }

    #[test]
    fn energy_burns_into_the_earth_is_eaten_and_grows_back_but_is_never_made() {
        assert!(run_system(system("energy").as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        // Body 0 with mouth 1, eating food 2 with 10 left; body 3 working;
        // mushroom 4 growing on the ground, mushroom 5 picked, in hand 6
        // of body 3; earth 9.
        let reads = [
            column(Exertion::WORDS as u32, &[(3, &[7])]),
            column(
                Upkeep::WORDS as u32,
                &[(
                    0,
                    &Upkeep {
                        amount: 1,
                        every: 2,
                    }
                    .to_words(),
                )],
            ),
            column(Grow::WORDS as u32, &[(4, &[4]), (5, &[4])]),
            column(0, &[(9, &[])]),
            column(
                Attached::WORDS as u32,
                &[
                    (1, &link(0, PART)),
                    (2, &link(1, HELD)),
                    (4, &Attached::default().to_words()),
                    (5, &link(6, HELD)),
                    (6, &link(3, PART)),
                ],
            ),
            column(0, &[(1, &[])]),
        ];
        let start = [
            (0, energy(100, 3000)),
            (2, energy(10, 800)),
            (3, energy(5, 3000)),
            (4, energy(0, 800)),
            (5, energy(0, 800)),
            (9, energy(1000, 100_000)),
        ];
        let pairs: Vec<(u32, &[u32])> = start
            .iter()
            .map(|(slot, words)| (*slot, &words[..]))
            .collect();
        let mut writes = [column(Energy::WORDS as u32, &pairs)];
        let config = BTreeMap::from([("bite".to_string(), 25)]);
        let commands =
            run_system(system("energy").as_ref(), &reads, &mut writes, 10, &config).unwrap();
        let amount = |slot| Energy::read(writes[0].get(slot).unwrap()).amount;
        // Body 0 burnt 1 and ate the last 10; body 3 could burn only its
        // 5 of 7; the mushroom grew 4 from the earth, the picked one not.
        assert_eq!(
            [0, 2, 3, 4, 5, 9].map(amount),
            [109, 0, 0, 4, 0, 1000 + 1 + 5 - 4]
        );
        assert_eq!(commands, vec![Command::Despawn(Entity::new(2, 0))]);
        let total: u32 = start.iter().map(|(_, words)| words[0]).sum();
        assert_eq!([0, 2, 3, 4, 5, 9].map(amount).iter().sum::<u32>(), total);
        // Without an earth nothing burns or grows.
        let mut reads = reads;
        reads[3] = column(0, &[]);
        let mut writes = [column(Energy::WORDS as u32, &pairs)];
        run_system(system("energy").as_ref(), &reads, &mut writes, 10, &config).unwrap();
        assert_eq!([3, 4].map(amount_in(&writes[0])), [5, 0]);
    }

    fn amount_in(set: &antwika_domain::storage::SparseSet) -> impl Fn(u32) -> u32 + '_ {
        move |slot| Energy::read(set.get(slot).unwrap()).amount
    }
}

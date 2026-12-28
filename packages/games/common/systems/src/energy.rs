//! Energy moving between things, never made or lost (D-79).
//!
//! Each tick, in this order: a body or a part burns its Upkeep, when
//! due, and its Exertion, into the earth as heat, and a part mending
//! burns what that costs (D-90); a working mouth takes a bite of the
//! energy in what it holds into its body's working stomach, and a body
//! with none eats nothing (D-91), and what is left with none is eaten
//! up; a working stomach gives a little of what it holds to the body's
//! blood, the body's own energy; a working heart sends that blood out to
//! every part that holds energy, a little to each, but for its fat,
//! which takes a little while the blood is plentiful and gives a little
//! back when it runs low (D-91); and a growing
//! thing draws from the earth until it is full, unless it has been
//! picked: held things do not grow; and a picked thing of a kind that
//! Rots gives a point back to the earth when due, and is gone when it
//! has none left (D-113); a seed sown gives its energy back to the
//! earth, `sow_rot` a tick (D-454). Only
//! this system writes Energy, and every move takes from one thing what
//! it gives another, so the world's total stays what it was, as the
//! engine checks.

use crate::flow::{Stores, flow as flow_into};
use antwika_abi::command_words::PluginCommand;
use antwika_abi::kernel::{CpuKernel, Kernel};
use antwika_domain::cores;
use antwika_domain::rng::random_u32;
use common_components::hold::{HELD, LOOSE, Links, Living, MEND, body_of, mends, works};
use common_components::kinds::Kinds;
use common_components::rules::entity;
use common_components::{
    Attached, Energy, Exertion, Grow, Health, Leaves, Position, Rots, Stack, Tile, Upkeep, Walker,
    Water,
};
use std::collections::BTreeMap;

/// The energy kernel. Settings: `bite`, the most a mouth takes a tick,
/// `digest`, the most a stomach gives the blood, `flow`, the most the
/// blood gives each part, `fatten` and `thin`, the most a store of fat
/// takes from the blood and gives back, and `plump` and `lean`, in
/// thousandths of the blood a body can hold, above which fat is laid
/// down and below which it is drawn on.
pub struct Flow;

antwika_abi::reads! {
    /// The components `energy` reads.
    pub struct FlowReads {
        exertion: crate::Exertion,
        upkeep: crate::Upkeep,
        grow: crate::Grow,
        earth: crate::Earth,
        attached: crate::Attached,
        mouth: crate::Mouth,
        health: crate::Health,
        heart: crate::Heart,
        stomach: crate::Stomach,
        fat: crate::Fat,
        vital: crate::Vital,
        kind: crate::Kind,
        stack: crate::Stack,
        rots: crate::Rots,
        water: crate::Water,
        sown: crate::Sown,
        leaves: crate::Leaves,
        walker: crate::Walker,
        tile: crate::Tile,
    }
}

antwika_abi::writes! {
    /// The components `energy` writes.
    pub struct FlowWrites {
        energy: crate::Energy,
    }
    spawns {
        stack: crate::Stack,
        attached: crate::Attached,
        tile: crate::Tile,
        position: crate::Position,
    }
}

impl CpuKernel for Flow {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = FlowReads::of(kernel);
        let setting = |key, default| u32::try_from(kernel.setting(key, default)).unwrap_or(0);
        let (bite, digest, flow) = (
            setting("bite", 25),
            setting("digest", 10),
            setting("flow", 2),
        );
        let (fatten, thin) = (setting("fatten", 2), setting("thin", 4));
        // What a sown seed gives back to the earth a tick (D-454).
        let sow_rot = setting("sow_rot", 0);
        // A body burns its upkeep and its work `burn_slow` times as seldom
        // as they say (D-401).
        let burn_slow = u64::from(setting("burn_slow", 1).max(1));
        let (plump, lean) = (
            u64::from(setting("plump", 750)),
            u64::from(setting("lean", 500)),
        );
        let FlowReads {
            exertion: exertions,
            upkeep: upkeeps,
            grow: grows,
            earth: earths,
            attached,
            mouth: mouths,
            health: healths,
            heart: hearts,
            stomach: stomachs,
            fat: fats,
            vital: vitals,
            water: waters,
            ..
        } = reading;
        let generations = kernel.generations();
        let (tick, kernel_seed) = (kernel.tick(), kernel.seed());
        let links = Links::shared(kernel.frame(), attached, generations);
        // Whether each body lives, worked out once a frame (D-133).
        let living = Living::shared(kernel.frame(), &links, healths, vitals);
        let Some(FlowWrites {
            energy: energies, ..
        }) = FlowWrites::of(kernel)
        else {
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
        // What a thing leaves where it was eaten up or rotted away (D-512),
        // as its kind says: one time in so many.
        let left_kinds = Kinds::new(reading.kind);
        let left_by = |slot: u32| -> Option<PluginCommand> {
            let kind = Stack::read(reading.stack.get(slot)?).kind;
            let (entity, _) = left_kinds.get(kind)?;
            let leaves = Leaves::read(reading.leaves.get(entity)?);
            let odd = random_u32(kernel_seed, tick, slot, 17).checked_rem(1000)?;
            let (root, _) = links.root(slot);
            let at = reading
                .walker
                .get(root)
                .map(Walker::read)
                .map(|walker| (walker.x, walker.y, walker.z))
                .or_else(|| {
                    let tile = Tile::read(reading.tile.get(root)?);
                    Some((tile.x, tile.y, tile.z))
                })?;
            (odd < leaves.odds).then(|| lying_at(leaves.kind, at))
        };
        // What each thing burns, worked out side by side, and poured in
        // order (D-135); whether its body lives asked only of what would
        // mend.
        let holders = things.slots();
        let burning = cores::side_by_side(&holders, 256, |&body| {
            let upkeep = upkeeps.get(body).map_or(Upkeep::default(), Upkeep::read);
            let due = tick.is_multiple_of(u64::from(upkeep.every.max(1)).saturating_mul(burn_slow));
            let work = exertions
                .get(body)
                .filter(|_| tick.is_multiple_of(burn_slow))
                .map_or(0, |words| Exertion::read(words).amount);
            let held = things.get(body).map_or(0, |(amount, _)| amount);
            let mending = healths.get(body).is_some_and(|words| {
                mends(Health::read(words), held, tick, true) && living.lives(body_of(&links, body))
            });
            let burn = work.saturating_add(if due { upkeep.amount } else { 0 });
            (if mending { MEND } else { 0 }, burn)
        });
        for (&body, (mend, burn)) in holders.iter().zip(burning) {
            // Mending is paid first, so it is always paid in full.
            things.pour(body, earth, mend, false);
            // Heat: the earth never refuses it.
            things.pour(body, earth, burn, false);
        }
        let working = |part: u32| works(&links, healths, part);
        let stomach_of = |body: u32| {
            links
                .parts_of(body)
                .iter()
                .copied()
                .find(|&part| stomachs.get(part).is_some() && working(part))
        };
        for &mouth in mouths.slots.iter().filter(|&&mouth| working(mouth)) {
            let (Some(food), Some(into)) =
                (links.held_by(mouth), links.body(mouth).and_then(stomach_of))
            else {
                continue;
            };
            things.pour(food, into, bite, true);
            // Eaten up once it holds no more, and no water either: the
            // mouth sips that (D-153).
            let dry = waters
                .get(food)
                .is_none_or(|words| Water::read(words).amount == 0);
            if dry && things.get(food).is_some_and(|(amount, _)| amount == 0) {
                commands.push(PluginCommand::Despawn(entity(generations, food)));
                commands.extend(left_by(food));
            }
        }
        for &stomach in stomachs.slots.iter().filter(|&&stomach| working(stomach)) {
            links.body(stomach).into_iter().for_each(|body| {
                things.pour(stomach, body, digest, true);
            });
        }
        // Each body's blood sent out by its hearts, a body at a time side
        // by side: no part is two bodies' (D-135).
        let mut beats: BTreeMap<u32, usize> = BTreeMap::new();
        for &heart in hearts.slots.iter().filter(|&&heart| working(heart)) {
            let beat = beats.entry(links.body(heart).unwrap_or(heart)).or_insert(0);
            *beat = beat.saturating_add(1);
        }
        let beating: Vec<(u32, usize)> = beats.into_iter().collect();
        let sent = cores::side_by_side(&beating, 16, |&(body, beats)| {
            let Some(mut blood) = things.get(body) else {
                return Vec::new();
            };
            let mut parts: Vec<(u32, Option<(u32, u32)>)> = links
                .parts_of(body)
                .iter()
                .copied()
                .map(|part| (part, things.get(part)))
                .collect();
            for _ in 0..beats {
                for (part, store) in &mut parts {
                    let Some(store) = store.as_mut() else {
                        continue;
                    };
                    // Blood to spare goes to fat; short of it, fat comes back.
                    let (amount, most) = blood;
                    let share = u64::from(amount).saturating_mul(1000);
                    if fats.get(*part).is_none() {
                        flow_into(&mut blood, store, flow, true);
                    } else if share >= u64::from(most).saturating_mul(plump) {
                        flow_into(&mut blood, store, fatten, true);
                    } else if share < u64::from(most).saturating_mul(lean) {
                        flow_into(store, &mut blood, thin, true);
                    }
                }
            }
            parts
                .into_iter()
                .filter_map(|(part, store)| Some((part, store?)))
                .chain([(body, blood)])
                .collect()
        });
        for (slot, store) in sent.into_iter().flatten() {
            things.set(slot, store);
        }
        for (&slot, words) in grows.slots.iter().zip(grows.values.chunks(Grow::WORDS)) {
            let picked = links.of(slot).is_some_and(|link| link.how == HELD);
            // A seed sown grows no more, giving back what it holds (D-454).
            if !picked && reading.sown.get(slot).is_none() {
                things.pour(earth, slot, Grow::read(words).rate, true);
            }
        }
        // A seed sown gives its energy back to the earth, `sow_rot` a tick,
        // till it takes root (D-454).
        for &slot in reading.sown.slots {
            things.pour(slot, earth, sow_rot, false);
        }
        // Picked food of a kind that rots goes back to the earth (D-113).
        let kinds = Kinds::new(reading.kind);
        for (&slot, words) in reading
            .stack
            .slots
            .iter()
            .zip(reading.stack.values.chunks(Stack::WORDS))
        {
            let every = kinds
                .get(Stack::read(words).kind)
                .and_then(|(kind, _)| reading.rots.get(kind))
                .map_or(0, |words| Rots::read(words).every);
            let picked = links.of(slot).is_some_and(|link| link.how != LOOSE);
            if every > 0 && picked && tick.is_multiple_of(u64::from(every)) {
                things.pour(slot, earth, 1, false);
                if things.get(slot).is_some_and(|(amount, _)| amount == 0) {
                    commands.push(PluginCommand::Despawn(entity(generations, slot)));
                    commands.extend(left_by(slot));
                }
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

/// One of `kind` lying loose at `(x, y)` on level `z`.
fn lying_at(kind: u32, (x, y, z): (i32, i32, i32)) -> PluginCommand {
    let position = Position {
        z,
        ..Position::at(x, y)
    };
    PluginCommand::Spawn(vec![
        (FlowWrites::stack, Stack { kind, count: 1 }.to_words()),
        (FlowWrites::attached, Attached::default().to_words()),
        (FlowWrites::tile, Tile { x, y, z }.to_words()),
        (FlowWrites::position, position.to_words()),
    ])
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use crate::testing::system;
    use antwika_domain::entity::Entity;
    use antwika_test_kit::{column, run_system};
    use common_components::hold::PART;
    use common_components::{Attached, Health, Kind};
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
        // Body 0 burnt 1, and with no stomach to eat into ate nothing
        // (D-91); body 3 could burn only its 5 of 7; the mushroom grew 4
        // from the earth, the picked one not.
        assert_eq!(
            [0, 2, 3, 4, 5, 9].map(amount),
            [99, 10, 0, 4, 0, 1000 + 1 + 5 - 4]
        );
        assert_eq!(commands, vec![]);
        let total: u32 = start.iter().map(|(_, words)| words[0]).sum();
        assert_eq!([0, 2, 3, 4, 5, 9].map(amount).iter().sum::<u32>(), total);
        // Without an earth nothing burns or grows.
        let mut reads = reads;
        reads[3] = column(0, &[]);
        let mut writes = [column(Energy::WORDS as u32, &pairs)];
        run_system(system("energy").as_ref(), &reads, &mut writes, 10, &config).unwrap();
        assert_eq!([3, 4].map(amount_in(&writes[0])), [5, 0]);
    }

    #[test]
    fn food_is_digested_into_the_blood_which_the_heart_sends_to_every_part() {
        // Body 0: chest 1 with heart 2, head 5 and arm 8 on it, belly 3
        // with stomach 4 in it; mouth 6 on the head holds food 7. The arm
        // is hurt, and mends. Earth 9.
        let reads = |broken: &[u32]| {
            let healths: Vec<(u32, Vec<u32>)> = [2, 4, 8]
                .into_iter()
                .map(|part| {
                    let amount = if part == 8 {
                        20
                    } else if broken.contains(&part) {
                        0
                    } else {
                        50
                    };
                    (part, Health { amount, most: 50 }.to_words())
                })
                .collect();
            let healths: Vec<(u32, &[u32])> = healths
                .iter()
                .map(|(slot, words)| (*slot, words.as_slice()))
                .collect();
            [
                column(Exertion::WORDS as u32, &[]),
                column(Upkeep::WORDS as u32, &[]),
                column(Grow::WORDS as u32, &[]),
                column(0, &[(9, &[])]),
                column(
                    Attached::WORDS as u32,
                    &[
                        (1, &link(0, PART)),
                        (2, &link(1, PART)),
                        (3, &link(0, PART)),
                        (4, &link(3, PART)),
                        (5, &link(1, PART)),
                        (6, &link(5, PART)),
                        (7, &link(6, HELD)),
                        (8, &link(1, PART)),
                    ],
                ),
                column(0, &[(6, &[])]),
                column(Health::WORDS as u32, &healths),
                column(0, &[(2, &[])]),
                column(0, &[(4, &[])]),
            ]
        };
        let start = [
            (0, energy(100, 3000)),
            (4, energy(0, 1000)),
            (7, energy(50, 800)),
            (8, energy(10, 60)),
            (9, energy(1000, 100_000)),
        ];
        let pairs: Vec<(u32, &[u32])> = start
            .iter()
            .map(|(slot, words)| (*slot, &words[..]))
            .collect();
        let slots = [0, 4, 7, 8, 9];
        let mut writes = [column(Energy::WORDS as u32, &pairs)];
        run_system(
            system("energy").as_ref(),
            &reads(&[]),
            &mut writes,
            10,
            &BTreeMap::new(),
        )
        .unwrap();
        // A bite of 25 to the stomach, 10 of it on to the blood, 2 of the
        // blood each to the arm, which paid 2 to mend, and the stomach.
        assert_eq!(slots.map(amount_in(&writes[0])), [106, 17, 25, 10, 1002]);
        // With the stomach and heart broken, nothing is eaten, digested
        // or sent round.
        let mut writes = [column(Energy::WORDS as u32, &pairs)];
        run_system(
            system("energy").as_ref(),
            &reads(&[2, 4]),
            &mut writes,
            10,
            &BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(slots.map(amount_in(&writes[0])), [100, 0, 50, 8, 1002]);
    }

    #[test]
    fn fat_is_laid_down_from_blood_to_spare_and_drawn_on_when_it_runs_low() {
        // Bodies 0, 3 and 6, each with heart 1, 4, 7 and fat 2, 5, 8: the
        // first's blood is plentiful, the second's low, the third's in
        // between. Earth 9.
        let reads = [
            column(Exertion::WORDS as u32, &[]),
            column(Upkeep::WORDS as u32, &[]),
            column(Grow::WORDS as u32, &[]),
            column(0, &[(9, &[])]),
            column(
                Attached::WORDS as u32,
                &[
                    (1, &link(0, PART)),
                    (2, &link(0, PART)),
                    (4, &link(3, PART)),
                    (5, &link(3, PART)),
                    (7, &link(6, PART)),
                    (8, &link(6, PART)),
                ],
            ),
            column(0, &[]),
            column(Health::WORDS as u32, &[]),
            column(0, &[(1, &[]), (4, &[]), (7, &[])]),
            column(0, &[]),
            column(0, &[(2, &[]), (5, &[]), (8, &[])]),
        ];
        let start = [
            (0, energy(2400, 3000)),
            (2, energy(100, 1000)),
            (3, energy(1000, 3000)),
            (5, energy(100, 1000)),
            (6, energy(1800, 3000)),
            (8, energy(100, 1000)),
            (9, energy(1000, 100_000)),
        ];
        let pairs: Vec<(u32, &[u32])> = start
            .iter()
            .map(|(slot, words)| (*slot, &words[..]))
            .collect();
        let mut writes = [column(Energy::WORDS as u32, &pairs)];
        run_system(
            system("energy").as_ref(),
            &reads,
            &mut writes,
            10,
            &BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(
            [0, 2, 3, 5, 6, 8].map(amount_in(&writes[0])),
            [2398, 102, 1004, 96, 1800, 100]
        );
    }

    fn amount_in(set: &antwika_domain::storage::SparseSet) -> impl Fn(u32) -> u32 + '_ {
        move |slot| Energy::read(set.get(slot).unwrap()).amount
    }

    #[test]
    fn picked_food_of_a_kind_that_rots_goes_back_to_the_earth() {
        // Kind 3 rots a point every 10 ticks, kind 4 keeps (D-113). Held:
        // mushroom 5 with 2, mushroom 10 with 1, meal 8; lying on the
        // ground: mushroom 7. Earth 9.
        let kind = |number| {
            Kind {
                number,
                ..Kind::default()
            }
            .to_words()
        };
        let stack = |kind| Stack { kind, count: 1 }.to_words();
        let mut reads: Vec<_> = (0..19).map(|_| column(0, &[])).collect();
        // What rots away leaves something of kind 4 where its holder is.
        let leaves = Leaves {
            kind: 4,
            odds: 1000,
        };
        reads[16] = column(Leaves::WORDS as u32, &[(20, &leaves.to_words())]);
        let there = Tile { x: 3, y: 4, z: 1 };
        reads[18] = column(Tile::WORDS as u32, &[(6, &there.to_words())]);
        reads[3] = column(0, &[(9, &[])]);
        reads[4] = column(
            Attached::WORDS as u32,
            &[
                (5, &link(6, HELD)),
                (7, &Attached::default().to_words()),
                (8, &link(6, HELD)),
                (10, &link(6, HELD)),
            ],
        );
        reads[11] = column(Kind::WORDS as u32, &[(20, &kind(3)), (21, &kind(4))]);
        reads[12] = column(
            Stack::WORDS as u32,
            &[
                (5, &stack(3)),
                (7, &stack(3)),
                (8, &stack(4)),
                (10, &stack(3)),
            ],
        );
        reads[13] = column(Rots::WORDS as u32, &[(20, &Rots { every: 10 }.to_words())]);
        let start = [
            (5, energy(2, 800)),
            (7, energy(2, 800)),
            (8, energy(2, 800)),
            (9, energy(1000, 100_000)),
            (10, energy(1, 800)),
        ];
        let pairs: Vec<(u32, &[u32])> = start
            .iter()
            .map(|(slot, words)| (*slot, &words[..]))
            .collect();
        let mut writes = [column(Energy::WORDS as u32, &pairs)];
        let commands = run_system(
            system("energy").as_ref(),
            &reads,
            &mut writes,
            30,
            &BTreeMap::new(),
        )
        .unwrap();
        let amount = |slot| Energy::read(writes[0].get(slot).unwrap()).amount;
        assert_eq!([5, 7, 8, 9, 10].map(amount), [1, 2, 2, 1002, 0]);
        assert_eq!(antwika_test_kit::despawned(&commands), vec![10]);
        let left = commands.iter().find_map(|command| match command {
            antwika_domain::command::Command::Spawn(parts) => Some(parts),
            _ => None,
        });
        let has = |words: Vec<u32>| left.unwrap().iter().any(|(_, had)| *had == words);
        assert!(has(stack(4)) && has(there.to_words()), "{left:?}");
    }
}

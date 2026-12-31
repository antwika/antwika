//! Parts hurt, starving and mending (D-90).
//!
//! Each tick a part loses the Harm done to it the tick before. A part
//! that holds energy or water but has none left of either loses a point
//! of health every so often (D-95); one with energy to spare mends a
//! point every so often, which the energy system charges it for at the
//! same moment, unless its body is dead: a vital part broken, nothing of
//! the body mends again (D-95). A body hurt, or dead this tick, gets a
//! Note of it (D-102).

use antwika_abi::command_words::PluginCommand;
use antwika_abi::kernel::{CpuKernel, Kernel};
use antwika_domain::cores;
use antwika_domain::entity::Entity;
use common_components::chronicle::{DIED, HURT, note};
use common_components::hold::{Links, MEND_EVERY, STARVE_EVERY, body_of, lives_with, mends};
use common_components::rules::entity;
use common_components::{Energy, Harm, Health, Water};
use std::collections::{BTreeMap, BTreeSet};

/// The most a tick takes of a body that is no blow, and is not told of: it
/// wastes away, or bleeds of a wound or two.
const DRAINED: u32 = 2;

/// The health kernel.
pub struct Mend;

antwika_abi::reads! {
    /// The components `health` reads.
    pub struct MendReads {
        harm: crate::Harm,
        energy: crate::Energy,
        water: crate::Water,
        attached: crate::Attached,
        vital: crate::Vital,
    }
}

antwika_abi::writes! {
    /// The components `health` writes.
    pub struct MendWrites {
        health: crate::Health,
    }
    spawns {
        note: crate::Note,
    }
}

impl CpuKernel for Mend {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = MendReads::of(kernel);
        let tick = kernel.tick();
        let (harms, energies, waters) = (reading.harm, reading.energy, reading.water);
        let (attached, vitals) = (reading.attached, reading.vital);
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), attached, generations);
        let when = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        let Some(MendWrites {
            health: healths, ..
        }) = MendWrites::of(kernel)
        else {
            return Err(1);
        };
        // Which parts had no health left as the tick began.
        let broken: BTreeSet<u32> = healths
            .entries()
            .filter(|(_, words)| Health::read(words).amount == 0)
            .map(|(slot, _)| slot)
            .collect();
        let whole = |part: u32| !broken.contains(&part);
        // What each body was hurt by this tick.
        let mut hurt: BTreeMap<u32, u32> = BTreeMap::new();
        // Whether each body with vital parts lives, worked out once a run
        // and only on a tick parts mend (D-133, D-135); one without lives.
        let mut of_vital: Vec<u32> = vitals
            .slots
            .iter()
            .map(|&part| body_of(&links, part))
            .collect();
        of_vital.sort_unstable();
        of_vital.dedup();
        let lived: BTreeMap<u32, bool> = if tick.is_multiple_of(MEND_EVERY) {
            let lives = cores::side_by_side(&of_vital, 64, |&body| {
                lives_with(&links, &whole, vitals, body)
            });
            of_vital.into_iter().zip(lives).collect()
        } else {
            BTreeMap::new()
        };
        // Each part worked out side by side, and written back in order.
        let parts: Vec<(u32, Health)> = healths
            .entries()
            .map(|(slot, words)| (slot, Health::read(words)))
            .collect();
        let mended = cores::side_by_side(&parts, 256, |&(slot, health)| {
            let harm = harms.get(slot).map_or(0, |words| Harm::read(words).amount);
            let energy = energies.get(slot).map(|words| Energy::read(words).amount);
            let water = waters.get(slot).map(|words| Water::read(words).amount);
            let dry = energy == Some(0) || water == Some(0);
            let starving = dry && tick.is_multiple_of(STARVE_EVERY);
            let living = || lived.get(&body_of(&links, slot)).copied().unwrap_or(true);
            // Whether it lives asked last, only of what would mend.
            let mending =
                energy.is_some_and(|energy| mends(health, energy, tick, true) && living());
            let amount = health
                .amount
                .saturating_sub(harm)
                .saturating_sub(u32::from(starving))
                .saturating_add(u32::from(mending))
                .min(health.most);
            (Health { amount, ..health }, harm)
        });
        for ((slot, words), (health, harm)) in healths.entries().zip(mended) {
            if harm > 0 {
                let taken = hurt.entry(body_of(&links, slot)).or_default();
                *taken = taken.saturating_add(harm);
            }
            health.write(words);
        }
        // Bodies whose vital part broke this tick.
        let broken_now: BTreeSet<u32> = healths
            .entries()
            .filter(|(_, words)| Health::read(words).amount == 0)
            .map(|(slot, _)| slot)
            .collect();
        let whole_now = |part: u32| !broken_now.contains(&part);
        // Only a body a part of which broke this tick can have died.
        let bodies: BTreeSet<u32> = broken_now
            .difference(&broken)
            .map(|&part| body_of(&links, part))
            .collect();
        let died = bodies.into_iter().filter(|&body| {
            lives_with(&links, &whole, vitals, body)
                && !lives_with(&links, &whole_now, vitals, body)
        });
        let notes = hurt
            .into_iter()
            // A point or two that wastes or drains away is no blow (D-571).
            .filter(|&(_, harm)| harm > DRAINED)
            .map(|(body, harm)| (body, HURT, i32::try_from(harm).unwrap_or(i32::MAX)))
            .chain(died.map(|body| (body, DIED, 0)));
        for (body, what, amount) in notes {
            let written = note(entity(generations, body), what, Entity::NONE, when, amount);
            kernel.command(&PluginCommand::Spawn(vec![(
                MendWrites::note,
                written.to_words(),
            )]));
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use crate::testing::system;
    use antwika_test_kit::{column, run_system_in};
    use std::collections::BTreeMap;

    #[test]
    fn parts_are_hurt_starve_without_energy_and_mend_with_it() {
        let system = system("health");
        assert!(run_system_in(0, system.as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        let health = |amount| Health { amount, most: 50 }.to_words();
        let energy = |amount| Energy { amount, most: 60 }.to_words();
        // Part 0 is hurt by 7; part 1 has no energy; part 2 has energy
        // and mends; part 3 is whole; part 4 holds no energy at all.
        let reads = [
            column(Harm::WORDS as u32, &[(0, &[7])]),
            column(
                Energy::WORDS as u32,
                &[
                    (0, &energy(30)),
                    (1, &energy(0)),
                    (2, &energy(30)),
                    (3, &energy(30)),
                ],
            ),
        ];
        let mut writes = [column(
            Health::WORDS as u32,
            &[
                (0, &health(50)),
                (1, &health(20)),
                (2, &health(20)),
                (3, &health(50)),
                (4, &health(5)),
            ],
        )];
        // Tick 0 is a tick to mend and to starve on.
        run_system_in(0, system.as_ref(), &reads, &mut writes, 5, &BTreeMap::new()).unwrap();
        let amount = |slot| Health::read(writes[0].get(slot).unwrap()).amount;
        assert_eq!([0, 1, 2, 3, 4].map(amount), [43, 19, 21, 50, 5]);
    }

    #[test]
    fn a_hurt_body_gets_a_note_of_it_and_one_whose_vital_part_breaks_of_dying() {
        use common_components::hold::PART;
        use common_components::{Attached, Note};
        let system = system("health");
        // Body 9's head, part 0, has 5 health and takes 7 harm; body 8's
        // head, part 1, takes 2 of its 50.
        let link = |to| {
            Attached {
                to: Entity::new(to, 0),
                how: PART,
            }
            .to_words()
        };
        let reads = [
            column(Harm::WORDS as u32, &[(0, &[7]), (1, &[3])]),
            column(Energy::WORDS as u32, &[]),
            column(Water::WORDS as u32, &[]),
            column(Attached::WORDS as u32, &[(0, &link(9)), (1, &link(8))]),
            column(0, &[(0, &[]), (1, &[])]),
        ];
        let health = |amount| Health { amount, most: 50 }.to_words();
        let mut writes = [column(
            Health::WORDS as u32,
            &[(0, &health(5)), (1, &health(50))],
        )];
        let commands = run_system_in(
            0,
            system.as_ref(),
            &reads,
            &mut writes,
            10,
            &BTreeMap::new(),
        )
        .unwrap();
        let notes: Vec<(u32, u32, i32)> = antwika_test_kit::spawned(&commands)
            .iter()
            .map(|(_, words)| Note::read(words))
            .map(|note| (note.who.slot, note.what, note.amount))
            .collect();
        assert_eq!(notes, vec![(8, HURT, 3), (9, HURT, 7), (9, DIED, 0)]);
    }
}

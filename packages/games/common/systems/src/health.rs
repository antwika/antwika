//! Parts hurt, starving and mending (D-90).
//!
//! Each tick a part loses the Harm done to it the tick before. A part
//! that holds energy or water but has none left of either loses a point
//! of health every so often (D-95); one with energy to spare mends a
//! point every so often, which the energy system charges it for at the
//! same moment, unless its body is dead: a vital part broken, nothing of
//! the body mends again (D-95).

use antwika_abi::kernel::{CpuKernel, Kernel};
use common_components::hold::{Links, STARVE_EVERY, body_of, lives_with, mends};
use common_components::{Energy, Harm, Health, Water};
use std::collections::BTreeSet;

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
}

impl CpuKernel for Mend {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = MendReads::of(kernel);
        let tick = kernel.tick();
        let (harms, energies, waters) = (reading.harm, reading.energy, reading.water);
        let (attached, vitals) = (reading.attached, reading.vital);
        let links = Links::new(attached.slots, attached.values, kernel.generations());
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
        for (slot, words) in healths.entries() {
            let health = Health::read(words);
            let harm = harms.get(slot).map_or(0, |words| Harm::read(words).amount);
            let energy = energies.get(slot).map(|words| Energy::read(words).amount);
            let water = waters.get(slot).map(|words| Water::read(words).amount);
            let dry = energy == Some(0) || water == Some(0);
            let starving = dry && tick.is_multiple_of(STARVE_EVERY);
            let living = lives_with(&links, &whole, vitals, body_of(&links, slot));
            let mending = energy.is_some_and(|energy| mends(health, energy, tick, living));
            let amount = health
                .amount
                .saturating_sub(harm)
                .saturating_sub(u32::from(starving))
                .saturating_add(u32::from(mending))
                .min(health.most);
            Health { amount, ..health }.write(words);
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
}

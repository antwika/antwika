//! Parts hurt, starving and mending (D-90).
//!
//! Each tick a part loses the Harm done to it the tick before. A part
//! that holds energy but has none left loses a point of health every so
//! often; one with energy to spare mends a point every so often, which
//! the energy system charges it for at the same moment.

use antwika_abi::kernel::{CpuKernel, Kernel};
use common_components::hold::{STARVE_EVERY, mends};
use common_components::{Energy, Harm, Health};

/// The health kernel.
pub struct Mend;

impl CpuKernel for Mend {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let tick = kernel.tick();
        let (harms, energies) = (kernel.read(0), kernel.read(1));
        let [healths] = kernel.writes() else {
            return Err(1);
        };
        for (slot, words) in healths.entries() {
            let health = Health::read(words);
            let harm = harms.get(slot).map_or(0, |words| Harm::read(words).amount);
            let energy = energies.get(slot).map(|words| Energy::read(words).amount);
            let starving = energy == Some(0) && tick.is_multiple_of(STARVE_EVERY);
            let mending = energy.is_some_and(|energy| mends(health, energy, tick));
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

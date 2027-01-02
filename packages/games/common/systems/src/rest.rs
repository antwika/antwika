//! Bodies tiring and sleeping (D-80).
//!
//! An awake body's Rest runs down by `wear` every `wear_every` ticks. It falls asleep when
//! its mind asks it to Lie down, or when it has no rest left, wherever it
//! is; asleep, its rest comes back by `regain` a tick, or `fitful` where it
//! is disturbed (D-502), and it wakes when fully rested, or when a part of it is
//! hurt by `wakes` or more at once (D-693).

use antwika_abi::kernel::{CpuKernel, Kernel};
use common_components::hold::{Links, Living};
use common_components::{Harm, Lie, Rest};

/// The rest kernel. Settings: `wear`, `regain`, `fitful` and `wakes`, none of no harm.
pub struct Sleep;

antwika_abi::reads! {
    /// The components `rest` reads.
    pub struct SleepReads {
        lie: crate::Lie,
        attached: crate::Attached,
        health: crate::Health,
        vital: crate::Vital,
        harm: crate::Harm,
    }
}

antwika_abi::writes! {
    /// The components `rest` writes.
    pub struct SleepWrites {
        rest: crate::Rest,
    }
}

impl CpuKernel for Sleep {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = SleepReads::of(kernel);
        let wear = u32::try_from(kernel.setting("wear", 1)).unwrap_or(1);
        let regain = u32::try_from(kernel.setting("regain", 5)).unwrap_or(5);
        let fitful = u32::try_from(kernel.setting("fitful", i64::from(regain))).unwrap_or(regain);
        // An awake body tires by `wear` only every `wear_every` ticks: the
        // more, the longer it keeps going (D-401).
        let wear_every = u64::try_from(kernel.setting("wear_every", 1))
            .unwrap_or(1)
            .max(1);
        let wearing = kernel.tick().is_multiple_of(wear_every);
        let lies = reading.lie;
        // The dead neither tire nor sleep (D-531).
        let links = Links::shared(kernel.frame(), reading.attached, kernel.generations());
        let living = Living::shared(kernel.frame(), &links, reading.health, reading.vital);
        let wakes = u32::try_from(kernel.setting("wakes", 0)).unwrap_or(0);
        let hurt = |slot: u32| {
            let parts = links.parts_of(slot);
            let mut harms = parts.iter().filter_map(|&part| reading.harm.get(part));
            wakes > 0 && harms.any(|words| Harm::read(words).amount >= wakes)
        };
        let Some(SleepWrites { rest: rests, .. }) = SleepWrites::of(kernel) else {
            return Err(1);
        };
        for (slot, words) in rests.entries() {
            let mut rest = Rest::read(words);
            if !living.lives(slot) {
                rest.asleep = false;
                rest.write(words);
                continue;
            }
            let lie = lies.get(slot).map(Lie::read).unwrap_or_default();
            let lying = lie.down;
            if rest.asleep {
                let gained = if lie.fitful { fitful } else { regain };
                rest.amount = rest.amount.saturating_add(gained).min(rest.most);
                rest.asleep = rest.amount < rest.most && !hurt(slot);
            } else {
                rest.amount = rest.amount.saturating_sub(if wearing { wear } else { 0 });
                rest.asleep = lying || rest.amount == 0;
            }
            rest.write(words);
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
    use std::collections::BTreeMap;

    #[test]
    fn bodies_tire_awake_sleep_when_asked_or_spent_and_wake_rested() {
        assert!(run_system(system("rest").as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        let rest = |amount, asleep| {
            Rest {
                amount,
                most: 100,
                asleep,
            }
            .to_words()
        };
        // 0 awake, 1 asked to lie down, 2 spent, 3 asleep, 4 nearly rested,
        // 5 asleep where it is disturbed (D-502).
        let lie = |down, fitful| {
            Lie {
                down,
                fitful,
                broken: 0,
            }
            .to_words()
        };
        let reads = [column(
            Lie::WORDS as u32,
            &[(1, &lie(true, false)), (5, &lie(true, true))],
        )];
        let mut writes = [column(
            Rest::WORDS as u32,
            &[
                (0, &rest(50, false)),
                (1, &rest(50, false)),
                (2, &rest(1, false)),
                (3, &rest(50, true)),
                (4, &rest(98, true)),
                (5, &rest(50, true)),
            ],
        )];
        run_system(
            system("rest").as_ref(),
            &reads,
            &mut writes,
            6,
            &BTreeMap::from([("fitful".to_string(), 2)]),
        )
        .unwrap();
        let read = |slot| {
            let rest = Rest::read(writes[0].get(slot).unwrap());
            (rest.amount, rest.asleep)
        };
        assert_eq!(
            [0, 1, 2, 3, 4, 5].map(read),
            [
                (49, false),
                (49, true),
                (0, true),
                (55, true),
                (100, false),
                (52, true)
            ]
        );
    }
}

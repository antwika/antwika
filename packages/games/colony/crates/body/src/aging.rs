//! The `aging` system.

use colony_core::aging::{AgingReads, AgingWrites, Years};
#[allow(unused_imports)]
use colony_core::*;

/// The aging kernel (D-523). Settings: those of [`Years`].
pub struct Aging;

impl CpuKernel for Aging {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        use colony_core::tuning::tuned;
        let reading = AgingReads::of(kernel);
        let years = Years {
            year: tuned::<u32>(kernel, "year")?.max(1),
            least: tuned(kernel, "life_least")?,
            most: tuned(kernel, "life_most")?,
        };
        let now = u32::try_from(kernel.tick() & u64::from(u32::MAX)).unwrap_or(0);
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let living = Living::shared(kernel.frame(), &links, reading.health, reading.vital);
        let Some(AgingWrites {
            age: ages,
            harm: harms,
            ..
        }) = AgingWrites::of(kernel)
        else {
            return Err(1);
        };
        let mut commands = Vec::new();
        for (slot, words) in ages.entries() {
            if !living.lives(slot) {
                continue;
            }
            let mut age = Age::read(words);
            age.years = years.at(age.born, now);
            let up = now >= age.dies;
            if up {
                // Once: it dies the tick after.
                age.dies = u32::MAX;
            }
            age.write(words);
            if !up {
                continue;
            }
            // Its years up, its heart gives out.
            let vital = |part: &u32| reading.vital.get(*part).is_some();
            let heart = links.parts_of(slot).iter().copied().find(vital);
            heart
                .and_then(|part| value_mut(harms, part))
                .into_iter()
                .for_each(|words| Harm { amount: u32::MAX }.write(words));
            let passed = note(
                entity(generations, slot),
                chronicle::OLD_AGE,
                Entity::NONE,
                now,
                i32::try_from(age.years).unwrap_or(i32::MAX),
            );
            commands.push(PluginCommand::Spawn(vec![(
                AgingWrites::note,
                passed.to_words(),
            )]));
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

//! The `aging` system.

use colony_core::aging::{AgingReads, AgingWrites, Frailty, Years, shifted};
#[allow(unused_imports)]
use colony_core::*;

/// The aging kernel (D-523, D-536). Settings: those of [`Years`] and
/// [`Frailty`]; and `shift_light`, `shift_heavy` and `shift_odds`, as
/// [`shifted`] has them.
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
        let frailty = Frailty::of(|key| tuned(kernel, key))?;
        let shifts: (u32, u32, u32) = (
            tuned(kernel, "shift_light")?,
            tuned(kernel, "shift_heavy")?,
            tuned(kernel, "shift_odds")?,
        );
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let now = u32::try_from(kernel.tick() & u64::from(u32::MAX)).unwrap_or(0);
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let living = Living::shared(kernel.frame(), &links, reading.health, reading.vital);
        let Some(AgingWrites {
            age: ages,
            harm: harms,
            temper: tempers,
            brawn: brawns,
            stiff: stiffs,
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
            let had = age.years;
            age.years = years.at(age.born, now);
            // A birthday past its prime (D-536): stiffer, weaker, and now and
            // then of another temper.
            if age.years > had && frailty.past(age.years) > 0 {
                let more = frailty.stiffness(age.years);
                match value_mut(stiffs, slot) {
                    Some(words) => Stiff { more }.write(words),
                    None => commands.push(PluginCommand::Insert {
                        entity: entity(generations, slot),
                        write: AgingWrites::stiff,
                        value: Stiff { more }.to_words(),
                    }),
                }
                let (was, is) = (frailty.vigour(had), frailty.vigour(age.years));
                for &part in links.parts_of(slot).iter() {
                    value_mut(brawns, part).into_iter().for_each(|words| {
                        let had = Brawn::read(words).amount;
                        let amount = had.saturating_mul(is).checked_div(was.max(1));
                        Brawn {
                            amount: amount.unwrap_or(had),
                        }
                        .write(words);
                    });
                }
                let roll = random_u32(seed, tick, slot, 13);
                let temper = value_mut(tempers, slot).and_then(|words| {
                    let (temper, how) = shifted(Temper::read(words), roll, shifts);
                    temper.write(words);
                    how
                });
                commands.extend(temper.map(|heavily| {
                    let what = if heavily {
                        chronicle::EMBITTERED
                    } else {
                        chronicle::SET_IN_ITS_WAYS
                    };
                    let told = note(entity(generations, slot), what, Entity::NONE, now, 0);
                    PluginCommand::Spawn(vec![(AgingWrites::note, told.to_words())])
                }));
            }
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

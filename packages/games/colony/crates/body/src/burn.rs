//! The `burn` system.

use colony_core::burn::{BurnReads, BurnWrites, burnt, fed};
#[allow(unused_imports)]
use colony_core::*;
#[allow(unused_imports)]
use colony_core::*;

/// The burning kernel.
pub struct Burn;

impl CpuKernel for Burn {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = BurnReads::of(kernel);
        let given: u32 = colony_core::tuning::tuned(kernel, "fuel_given")?;
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let fuel = |thing: u32| {
            reading
                .stack
                .get(thing)
                .map(Stack::read)
                .is_some_and(|stack| {
                    stack.kind == LOG || stack.kind == colony_core::content::kinds::CHARCOAL
                })
        };
        // Those at a torch, refilling their lamps there: each, and the
        // torch.
        let refilling: Vec<(u32, u32)> = entries(reading.dwarf)
            .map(|(slot, words)| (slot, Mind::read(words)))
            .filter(|(_, mind)| mind.task == REFILL && mind.working)
            .map(|(slot, mind)| (slot, mind.aid.slot))
            .collect();
        let Some(BurnWrites { light: lights, .. }) = BurnWrites::of(kernel) else {
            return Err(1);
        };
        let mut commands: Vec<PluginCommand> = Vec::new();
        for (slot, words) in lights.entries() {
            let mut light = burnt(Light::read(words));
            // A torch burnt down by a load's worth eats a load carried
            // into it.
            let torch = reading.torch.get(slot).is_some();
            if torch
                && light.most.saturating_sub(light.fuel) >= given
                && let Some(load) = links.inside(slot).into_iter().find(|&thing| fuel(thing))
            {
                commands.push(PluginCommand::Despawn(entity(generations, load)));
                light = fed(light, given);
            }
            light.write(words);
        }
        // Lamps refilled at a torch, from its fuel.
        for (dwarf, torch) in refilling {
            let read = |lights: &mut WriteColumn<'_>, slot: u32| {
                value_mut(lights, slot).map(|words| Light::read(words))
            };
            let (source, lamp) = (read(lights, torch), read(lights, dwarf));
            let taken = source.zip(lamp).map_or(0, |(source, lamp)| {
                lamp.most.saturating_sub(lamp.fuel).min(source.fuel)
            });
            lamp.into_iter().for_each(|lamp| {
                value_mut(lights, dwarf)
                    .into_iter()
                    .for_each(|words| fed(lamp, taken).write(words));
            });
            source.into_iter().for_each(|source| {
                let left = Light {
                    fuel: source.fuel.saturating_sub(taken),
                    ..source
                };
                value_mut(lights, torch)
                    .into_iter()
                    .for_each(|words| left.write(words));
            });
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[allow(unused_imports)]
    use colony_core::burn::*;

    #[test]
    fn a_light_burns_a_tick_of_fuel_and_is_fed_up_to_its_most() {
        // D-428.
        let light = Light {
            radius: 5,
            fuel: 2,
            most: 10,
        };
        assert_eq!(burnt(light).fuel, 1);
        assert_eq!(burnt(burnt(burnt(light))).fuel, 0);
        assert_eq!(fed(light, 5).fuel, 7);
        assert_eq!(fed(light, 50).fuel, 10);
    }
}

//! Burning (D-428): each light lit burns a tick of its fuel, a torch's and
//! a dwarf's lamp alike, and is dark once it has none. A torch burnt down
//! by a load's worth feeds on a log or a lump of charcoal carried into it,
//! `fuel_given` more; and a dwarf refilling its lamp at a torch takes from
//! the torch's fuel what its lamp lacks.

use super::*;

/// The burning kernel.
pub struct Burn;

antwika_abi::reads! {
    /// The components `burn` reads.
    pub struct BurnReads {
        torch: crate::Torch,
        attached: crate::Attached,
        stack: crate::Stack,
        dwarf: crate::Mind,
    }
}

antwika_abi::writes! {
    /// The components `burn` writes.
    pub struct BurnWrites {
        light: crate::Light,
    }
}

/// `light` a tick on: a tick of its fuel burnt, if it has any.
pub(crate) fn burnt(light: Light) -> Light {
    Light {
        fuel: light.fuel.saturating_sub(1),
        ..light
    }
}

/// `light` fed `given` more fuel, up to its most.
pub(crate) fn fed(light: Light, given: u32) -> Light {
    Light {
        fuel: light.fuel.saturating_add(given).min(light.most),
        ..light
    }
}

impl CpuKernel for Burn {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = BurnReads::of(kernel);
        let given: u32 = crate::tuning::tuned(kernel, "fuel_given")?;
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let fuel = |thing: u32| {
            reading
                .stack
                .get(thing)
                .map(Stack::read)
                .is_some_and(|stack| {
                    stack.kind == LOG || stack.kind == crate::content::kinds::CHARCOAL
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

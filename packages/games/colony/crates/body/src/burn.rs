//! The `burn` system.

use colony_core::burn::{BurnReads, BurnWrites, burnt, fed, poured};
use colony_core::catalogue::Catalogue;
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
        // Those refilling their lamps at a barrel: each, and the barrel.
        let refilling: Vec<(u32, u32)> = entries(reading.dwarf)
            .map(|(slot, words)| (slot, Mind::read(words)))
            .filter(|(_, mind)| mind.task == REFILL && mind.working)
            .map(|(slot, mind)| (slot, mind.aid.slot))
            .collect();
        let catalogue = Catalogue::new(reading.kind, reading.stack, reading.edible, reading.digs);
        // Whether a vessel of oil is a jar, made full and poured out, not
        // a barrel or a can (D-454).
        let jar = |vessel: u32| {
            catalogue
                .kind(vessel)
                .and_then(|kind| catalogue.entity(kind))
                .and_then(|entity| reading.oils.get(entity))
                .is_some_and(|words| Oils::read(words).full)
        };
        let Some(BurnWrites {
            light: lights,
            oil: oils,
            ..
        }) = BurnWrites::of(kernel)
        else {
            return Err(1);
        };
        // Where each lit torch stands, and how far it lights.
        let torchlight: Vec<(Spot, u32)> = lights
            .entries()
            .filter_map(|(slot, words)| {
                reading.torch.get(slot)?;
                let tile = Tile::read(reading.tile.get(slot)?);
                let light = Light::read(words);
                (light.fuel > 0).then_some(((tile.x, tile.y, tile.z), light.radius))
            })
            .collect();
        // A dwarf's lamp burns only while it lights the dark for it
        // (D-457): awake, below the surface, out of every torch's light.
        // Burning every tick, above ground and asleep too, the lamps of a
        // colony took more oil than its lampnuts gave, and with no torch
        // to refill at most went dry.
        let unlit = |slot: u32| {
            let walker = reading.walker.get(slot).map(Walker::read);
            let asleep = reading
                .rest
                .get(slot)
                .is_some_and(|words| Rest::read(words).asleep);
            walker.is_some_and(|walker| {
                asleep || !colony_core::feel::dark_at(&torchlight, (walker.x, walker.y, walker.z))
            })
        };
        let mut commands: Vec<PluginCommand> = Vec::new();
        for (slot, words) in lights.entries() {
            if unlit(slot) {
                continue;
            }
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
        // Oil poured (D-454): a jar or a can in a barrel, poured into it
        // or filled from it; a can in a torch, poured into its fuel.
        let vessels: Vec<(u32, u32)> = oils
            .slots
            .iter()
            .filter_map(|&vessel| {
                let link = links.of(vessel).filter(|link| link.how == INSIDE)?;
                Some((vessel, link.to.slot))
            })
            .collect();
        for (vessel, into) in vessels {
            let held = |oils: &mut WriteColumn<'_>, slot: u32| {
                value_mut(oils, slot).map(|words| Oil::read(words))
            };
            let oil = held(oils, vessel).unwrap_or_default();
            if let Some(barrel) = held(oils, into) {
                let (vessel_now, barrel_now) = if jar(vessel) {
                    poured(oil, barrel)
                } else {
                    let (barrel_now, vessel_now) = poured(barrel, oil);
                    (vessel_now, barrel_now)
                };
                [(vessel, vessel_now), (into, barrel_now)]
                    .into_iter()
                    .for_each(|(slot, now)| {
                        value_mut(oils, slot)
                            .into_iter()
                            .for_each(|words| now.write(words));
                    });
                // A jar poured out is gone, the water it held, of its
                // lampnuts, spilt by the barrel (D-79).
                if jar(vessel) && vessel_now.amount == 0 {
                    commands.push(PluginCommand::Despawn(entity(generations, vessel)));
                    let water = reading
                        .water
                        .get(vessel)
                        .map_or(0, |words| Water::read(words).amount);
                    let at = reading.tile.get(into).map(Tile::read).filter(|_| water > 0);
                    commands.extend(at.map(|tile| {
                        PluginCommand::Spawn(vec![
                            (BurnWrites::puddle, Puddle::default().to_words()),
                            (
                                BurnWrites::water,
                                Water {
                                    amount: water,
                                    most: 0,
                                }
                                .to_words(),
                            ),
                            (BurnWrites::tile, tile.to_words()),
                            (
                                BurnWrites::position,
                                Position {
                                    z: tile.z,
                                    ..Position::at(tile.x, tile.y)
                                }
                                .to_words(),
                            ),
                        ])
                    }));
                }
            } else {
                // Into a torch; a vessel in anything else keeps its oil.
                let torch = reading.torch.get(into);
                let light = torch.and_then(|_| value_mut(lights, into));
                let given = light.map_or(0, |words| {
                    let light = Light::read(words);
                    let given = light.most.saturating_sub(light.fuel).min(oil.amount);
                    fed(light, given).write(words);
                    given
                });
                value_mut(oils, vessel).into_iter().for_each(|words| {
                    Oil {
                        amount: oil.amount.saturating_sub(given),
                        ..oil
                    }
                    .write(words);
                });
            }
        }
        // Lamps refilled at a barrel, from its oil (D-454): at a barrel
        // only, never at a torch (D-457).
        for (dwarf, barrel) in refilling {
            let oil = value_mut(oils, barrel)
                .map(|words| Oil::read(words))
                .unwrap_or_default();
            let lamp = value_mut(lights, dwarf).map(|words| Light::read(words));
            let taken = lamp.map_or(0, |lamp| {
                lamp.most.saturating_sub(lamp.fuel).min(oil.amount)
            });
            lamp.into_iter().for_each(|lamp| {
                value_mut(lights, dwarf)
                    .into_iter()
                    .for_each(|words| fed(lamp, taken).write(words));
            });
            value_mut(oils, barrel).into_iter().for_each(|words| {
                Oil {
                    amount: oil.amount.saturating_sub(taken),
                    ..oil
                }
                .write(words);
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

    #[test]
    fn oil_is_poured_as_far_as_there_is_room_for_it() {
        // D-454: a jar of 4,500 into a barrel with room for 1,000 leaves
        // 3,500 in the jar; into an empty one, all of it.
        let oil = |amount, most| Oil { amount, most };
        assert_eq!(
            poured(oil(4500, 4500), oil(44000, 45000)),
            (oil(3500, 4500), oil(45000, 45000))
        );
        assert_eq!(
            poured(oil(4500, 4500), oil(0, 45000)),
            (oil(0, 4500), oil(4500, 45000))
        );
        assert_eq!(
            poured(oil(0, 9000), oil(10, 45000)),
            (oil(0, 9000), oil(10, 45000))
        );
    }
}

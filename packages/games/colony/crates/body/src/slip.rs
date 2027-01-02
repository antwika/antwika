//! The `slip` system.

use colony_core::slip::{
    Footing, HEAD, HIPS, Hit, SHIN, SURE, SlipReads, SlipWrites, THIGH, feet_of, lands_on,
};
#[allow(unused_imports)]
use colony_core::*;

/// The slip kernel. Settings: `wet_odds`, `feet_odds`, `load_odds`,
/// `pile_odds`, `harm` and `harm_load`, as the module says; each nothing unless set;
/// and `fall_each` and `fall_luck`, the harm of a fall, as [`lands_on`] has them.
pub struct Slip;

impl CpuKernel for Slip {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = SlipReads::of(kernel);
        // Every setting from the composition, none in the code (D-390).
        use colony_core::tuning::tuned;
        let footing = Footing {
            wet_odds: tuned(kernel, "wet_odds")?,
            feet_odds: tuned(kernel, "feet_odds")?,
            load_odds: tuned(kernel, "load_odds")?,
            pile_odds: tuned(kernel, "pile_odds")?,
            harm: tuned(kernel, "harm")?,
            harm_load: tuned(kernel, "harm_load")?,
        };
        let frailty = colony_core::aging::Frailty::of(|key| tuned(kernel, key))?;
        let age_odds: u64 = tuned(kernel, "age_odds")?;
        let fall: (u32, u32) = (tuned(kernel, "fall_each")?, tuned(kernel, "fall_luck")?);
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let catalogue = Catalogue::new(reading.kind, reading.stack, reading.edible, reading.digs);
        let water_of = |slot: u32| {
            reading
                .water
                .get(slot)
                .map_or(0, |words| Water::read(words).amount)
        };
        // The water lying on each tile (D-216).
        let mut lying: BTreeMap<Spot, u32> = BTreeMap::new();
        let tiled = reading.puddle.slots.iter().filter_map(|&puddle| {
            let tile = Tile::read(reading.tile.get(puddle)?);
            Some(((tile.x, tile.y, tile.z), water_of(puddle)))
        });
        for (at, water) in tiled {
            let wet = lying.entry(at).or_default();
            *wet = wet.saturating_add(water);
        }
        // The tiles of the stockpiles, and of those a body steps on this
        // tick, the ones with something lying there to trip on (D-517).
        let walked: BTreeSet<Spot> = entries(reading.walker)
            .map(|(_, words)| Walker::read(words))
            .filter(|walker| walker.moved)
            .map(|walker| (walker.x, walker.y, walker.z))
            .collect();
        let place = |slot: u32| {
            let tile = Tile::read(reading.tile.get(slot)?);
            Some((tile.x, tile.y, tile.z)).filter(|at| walked.contains(at))
        };
        let piles: BTreeSet<Spot> = entries(reading.mark)
            .filter(|(_, words)| Mark::read(words).kind == PILE_MARK)
            .filter_map(|(mark, _)| place(mark))
            .collect();
        let piled: BTreeSet<Spot> = if piles.is_empty() {
            piles
        } else {
            entries(reading.stack)
                .filter_map(|(thing, _)| place(thing).filter(|at| piles.contains(at)))
                .collect()
        };
        let weight = |slot: u32| catalogue.weight(slot);
        let Some(SlipWrites { harm: harms, .. }) = SlipWrites::of(kernel) else {
            return Err(1);
        };
        let mut commands = Vec::new();
        let walkers = reading.walker;
        for (&body, words) in walkers
            .slots
            .iter()
            .zip(walkers.values.chunks(Walker::WORDS))
        {
            let walker = Walker::read(words);
            if !walker.moved {
                continue;
            }
            let worn = feet_of(&links, (reading.sole, reading.film), body);
            let feet: u32 = worn
                .iter()
                .map(|&thing| water_of(thing))
                .fold(0, u32::saturating_add);
            let grip = worn
                .iter()
                .filter_map(|&thing| reading.sole.get(thing).map(Sole::read))
                .map(|sole| sole.grip)
                .max()
                .unwrap_or(0);
            let parts = links.parts_of(body);
            // All it bears: what its hands hold and what it wears, with
            // all inside them (D-107).
            let grams = links.borne(body, &weight);
            let at = (walker.x, walker.y, walker.z);
            let floor = (lying.get(&at).copied().unwrap_or(0), piled.contains(&at));
            // An old one stumbles over nothing at all (D-536).
            let years = reading
                .age
                .get(body)
                .map_or(0, |words| Age::read(words).years);
            let stumbles = age_odds.saturating_mul(u64::from(frailty.past(years)));
            let odds = footing
                .odds(floor, feet, grams, grip)
                .saturating_add(stumbles);
            let roll = u64::from(random_u32(seed, tick, body, 11))
                .checked_rem(SURE)
                .unwrap_or(0);
            if roll >= odds {
                continue;
            }
            // It lands on its hips, a hand or its head, as it falls.
            let limb = |kind: u32| {
                parts.iter().copied().find(|&part| {
                    reading
                        .limb
                        .get(part)
                        .is_some_and(|words| Limb::read(words).kind == kind)
                })
            };
            let hands: Vec<u32> = parts
                .iter()
                .copied()
                .filter(|&part| reading.hand.get(part).is_some())
                .collect();
            let fall = random_u32(seed, tick, body, 12);
            let hand = usize::try_from(fall.checked_div(3).unwrap_or(0))
                .ok()
                .and_then(|at| at.checked_rem(hands.len()))
                .and_then(|at| hands.get(at).copied());
            let landing = [limb(HIPS), hand, limb(HEAD)];
            let at = usize::try_from(fall.checked_rem(3).unwrap_or(0)).unwrap_or(0);
            // A body with nothing to land on there lands on its hips.
            let landed = landing.get(at).copied().flatten().or(landing[0]);
            let harm = footing.harm(grams);
            let when = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
            landed.into_iter().for_each(|part| {
                value_mut(harms, part)
                    .into_iter()
                    .for_each(|words| Harm { amount: harm }.write(words));
                let slipped = note(
                    entity(generations, body),
                    chronicle::SLIPPED,
                    entity(generations, part),
                    when,
                    i32::try_from(harm).unwrap_or(i32::MAX),
                );
                commands.push(PluginCommand::Spawn(vec![(
                    SlipWrites::note,
                    slipped.to_words(),
                )]));
            });
        }
        // Those that landed last tick, after a fall from a level or more up (D-694).
        let when = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        let notes = entries(reading.note).map(|(_, words)| Note::read(words));
        let landed =
            notes.filter(|note| note.what == chronicle::FELL && note.when.wrapping_add(1) == when);
        let mut hurt = |part: u32, more: u32| {
            value_mut(harms, part).into_iter().for_each(|words| {
                let amount = Harm::read(words).amount.saturating_add(more);
                Harm { amount }.write(words);
            });
        };
        for note in landed {
            let (body, levels) = (note.who.slot, u32::try_from(note.amount).unwrap_or(0));
            let roll = |salt: u32| random_u32(seed, tick, body, salt.saturating_add(80));
            let parts = links.parts_of(body);
            let limbs = |kind: u32| -> Vec<u32> {
                let of = parts.iter().copied().filter(|&part| {
                    let limb = reading.limb.get(part).map(Limb::read);
                    limb.is_some_and(|limb| limb.kind == kind)
                });
                of.collect()
            };
            let feet = parts.iter().copied();
            let feet: Vec<u32> = feet
                .filter(|&part| reading.foot.get(part).is_some())
                .collect();
            let whole = parts.iter().copied();
            let whole: Vec<u32> = whole
                .filter(|&part| reading.health.get(part).is_some())
                .collect();
            for (hit, hard) in lands_on(levels, fall, &roll) {
                let (of, side) = match hit {
                    Hit::Shin(side) => (limbs(SHIN), side),
                    Hit::Foot(side) => (feet.clone(), side),
                    Hit::Hips => (limbs(HIPS), false),
                    Hit::Head => (limbs(HEAD), false),
                    Hit::Thigh(side) => (limbs(THIGH), side),
                };
                // What has no such part lands on another.
                let of = if of.is_empty() { &whole } else { &of };
                let at = usize::from(side).checked_rem(of.len());
                let part = at.and_then(|at| of.get(at));
                part.into_iter().for_each(|&part| hurt(part, hard));
            }
            // And whoever was under it, if it but stepped aside since.
            let was = |it: Walker| {
                let left = if it.wait > 0 {
                    (it.step_x, it.step_y)
                } else {
                    (0, 0)
                };
                let (x, y) = (it.x.saturating_sub(left.0), it.y.saturating_sub(left.1));
                [(it.x, it.y, it.z), (x, y, it.z)]
            };
            let Some(at) = reading.walker.get(body).map(Walker::read) else {
                continue;
            };
            let under = entries(reading.walker).filter(|&(other, words)| {
                let its = was(Walker::read(words));
                other != body && was(at).iter().any(|at| its.contains(at))
            });
            for (other, _) in under {
                let parts = links.parts_of(other);
                let whole = parts.iter().copied();
                let whole: Vec<u32> = whole
                    .filter(|&part| reading.health.get(part).is_some())
                    .collect();
                let draw = random_u32(seed, tick, other, 90);
                let which = usize::try_from(draw).unwrap_or(0).checked_rem(whole.len());
                let hard = lands_on(levels, fall, &|_| draw >> 8)
                    .first()
                    .map_or(0, |hit| hit.1 / 2);
                let Some(&part) = which.and_then(|at| whole.get(at)) else {
                    continue;
                };
                hurt(part, hard);
                let told = note_of_landing(entity(generations, other), note.who, when, hard);
                commands.push(PluginCommand::Spawn(vec![(
                    SlipWrites::note,
                    told.to_words(),
                )]));
            }
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

/// A note that `faller` landed on `under`, which hurt that one so.
fn note_of_landing(under: Entity, faller: Entity, when: u32, hard: u32) -> Note {
    let hard = i32::try_from(hard).unwrap_or(i32::MAX);
    note(under, chronicle::LANDED_ON, faller, when, hard)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[allow(unused_imports)]
    use colony_core::slip::*;

    const FOOTING: Footing = Footing {
        wet_odds: 40,
        feet_odds: 20,
        load_odds: 50,
        pile_odds: 3000,
        harm: 3,
        harm_load: 200,
    };

    #[test]
    fn a_step_slips_the_likelier_the_wetter_the_floor() {
        // A spilled skin's 1,200 against a wet print's 10, bare feet dry,
        // carrying nothing: four in a hundred against four in ten
        // thousand; dry floor, never.
        assert_eq!(FOOTING.odds((1200, false), 0, 0, 0), 48_000);
        assert_eq!(FOOTING.odds((10, false), 0, 0, 0), 400);
        assert_eq!(FOOTING.odds((0, false), 0, 0, 0), 0);
    }

    #[test]
    fn a_step_over_what_lies_on_a_stockpile_may_trip() {
        // Three in a thousand (D-517), and twice as likely laden.
        assert_eq!(FOOTING.odds((0, true), 0, 0, 0), 3_000);
        assert_eq!(FOOTING.odds((0, true), 0, 20_000, 0), 6_000);
    }

    #[test]
    fn wet_feet_slip_even_on_dry_floor() {
        // A hundred on its feet: two in a thousand.
        assert_eq!(FOOTING.odds((0, false), 100, 0, 0), 2_000);
    }

    #[test]
    fn a_step_slips_the_likelier_the_more_it_carries() {
        // Twenty kilograms: twice as likely.
        assert_eq!(FOOTING.odds((1200, false), 0, 20_000, 0), 96_000);
    }

    #[test]
    fn boots_grip() {
        // Boots that grip six tenths better: four tenths as likely.
        assert_eq!(FOOTING.odds((1200, false), 0, 0, 600), 19_200);
    }

    #[test]
    fn a_fall_hurts_the_more_it_carries() {
        assert_eq!(FOOTING.harm(0), 3);
        assert_eq!(FOOTING.harm(20_000), 7);
    }
}

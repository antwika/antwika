//! Slipping (D-217): a step onto wet floor, or with wet feet, may slip,
//! and the body falls on its hips, a hand or its head, and hurts it.
//!
//! The walk system notes each step a walker takes (D-218); the tick
//! after, `slip` rolls for it, by the colony's seed, as `dig` rolls for a
//! cut hand (D-95). The odds, in millionths, grow with the water lying on
//! the tile, by `wet_odds` a point, and with the water on the feet, the
//! boots' or the bare feet's, by `feet_odds` a point; with the load the
//! body carries, by `load_odds` thousandths more a kilogram; and fall
//! with the grip of the boots worn, in thousandths (D-218). A fall harms
//! the part it lands on by `harm`, and `harm_load` thousandths of a point
//! more a kilogram carried; the health system takes it from the part's
//! health, and it mends as any harm does (D-90). Each fall is noted.

use super::*;

/// The slip kernel. Settings: `wet_odds`, `feet_odds`, `load_odds`,
/// `harm` and `harm_load`, as the module says; each nothing unless set.
pub struct Slip;

/// What a slip's odds and harm read, as the settings say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Footing {
    pub(crate) wet_odds: u64,
    pub(crate) feet_odds: u64,
    pub(crate) load_odds: u64,
    pub(crate) harm: u64,
    pub(crate) harm_load: u64,
}

/// Grams in a kilogram, and the millionths of a chance that are sure.
/// Not tuning: a unit numbers are counted in (D-390).
const KILOGRAM: u64 = 1000;
/// Not tuning: a unit numbers are counted in (D-390).
const SURE: u64 = 1_000_000;

impl Footing {
    /// The odds, in millionths, that a step slips: onto a tile holding
    /// `floor` water, with `feet` water on its feet, carrying `grams`, in
    /// boots that grip `grip` thousandths better than bare feet.
    pub(crate) fn odds(&self, floor: u32, feet: u32, grams: u64, grip: u32) -> u64 {
        let wet = u64::from(floor)
            .saturating_mul(self.wet_odds)
            .saturating_add(u64::from(feet).saturating_mul(self.feet_odds));
        let per = |value: u64| value.checked_div(KILOGRAM).unwrap_or(0);
        let laden = KILOGRAM.saturating_add(per(grams.saturating_mul(self.load_odds)));
        let slipping = KILOGRAM.saturating_sub(u64::from(grip).min(KILOGRAM));
        per(per(wet.saturating_mul(laden)).saturating_mul(slipping))
    }

    /// The harm of a fall carrying `grams`.
    pub(crate) fn harm(&self, grams: u64) -> u32 {
        let more = grams
            .saturating_mul(self.harm_load)
            .checked_div(KILOGRAM.saturating_mul(KILOGRAM))
            .unwrap_or(0);
        u32::try_from(self.harm.saturating_add(more)).unwrap_or(u32::MAX)
    }
}

antwika_abi::reads! {
    /// The components `slip` reads.
    pub struct SlipReads {
        walker: crate::Walker,
        puddle: crate::Puddle,
        water: crate::Water,
        tile: crate::Tile,
        attached: crate::Attached,
        kind: crate::Kind,
        stack: crate::Stack,
        edible: crate::Edible,
        digs: crate::Digs,
        sole: crate::Sole,
        film: crate::Film,
        limb: crate::Limb,
        hand: crate::Hand,
    }
}

antwika_abi::writes! {
    /// The components `slip` writes.
    pub struct SlipWrites {
        harm: crate::Harm,
    }
    spawns {
        note: crate::Note,
    }
}

/// What a body has on its feet to wet (D-218): the boots it wears, each
/// with a Sole, and the film of water on its bare feet, if any.
pub(crate) fn feet_of(
    links: &Links,
    (soles, films): (ColumnRef<'_>, ColumnRef<'_>),
    body: u32,
) -> Vec<u32> {
    let worn = links
        .worn(body)
        .into_iter()
        .filter(|&thing| soles.get(thing).is_some());
    let film = films
        .slots
        .iter()
        .zip(films.values.chunks(Film::WORDS))
        .find(|&(_, words)| Film::read(words).on.slot == body)
        .map(|(&film, _)| film);
    worn.chain(film).collect()
}

/// The kinds of limb a fall lands on besides a hand, of the Limb schema's
/// numbers: the hips and the head.
/// Not tuning: a number that names it (D-390).
const HIPS: u32 = 4;
/// Not tuning: a number that names it (D-390).
const HEAD: u32 = 0;

impl CpuKernel for Slip {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = SlipReads::of(kernel);
        // Every setting from the composition, none in the code (D-390).
        use crate::tuning::tuned;
        let footing = Footing {
            wet_odds: tuned(kernel, "wet_odds")?,
            feet_odds: tuned(kernel, "feet_odds")?,
            load_odds: tuned(kernel, "load_odds")?,
            harm: tuned(kernel, "harm")?,
            harm_load: tuned(kernel, "harm_load")?,
        };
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
            let floor = lying
                .get(&(walker.x, walker.y, walker.z))
                .copied()
                .unwrap_or(0);
            let odds = footing.odds(floor, feet, grams, grip);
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
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOOTING: Footing = Footing {
        wet_odds: 40,
        feet_odds: 20,
        load_odds: 50,
        harm: 3,
        harm_load: 200,
    };

    #[test]
    fn a_step_slips_the_likelier_the_wetter_the_floor() {
        // A spilled skin's 1,200 against a wet print's 10, bare feet dry,
        // carrying nothing: four in a hundred against four in ten
        // thousand; dry floor, never.
        assert_eq!(FOOTING.odds(1200, 0, 0, 0), 48_000);
        assert_eq!(FOOTING.odds(10, 0, 0, 0), 400);
        assert_eq!(FOOTING.odds(0, 0, 0, 0), 0);
    }

    #[test]
    fn wet_feet_slip_even_on_dry_floor() {
        // A hundred on its feet: two in a thousand.
        assert_eq!(FOOTING.odds(0, 100, 0, 0), 2_000);
    }

    #[test]
    fn a_step_slips_the_likelier_the_more_it_carries() {
        // Twenty kilograms: twice as likely.
        assert_eq!(FOOTING.odds(1200, 0, 20_000, 0), 96_000);
    }

    #[test]
    fn boots_grip() {
        // Boots that grip six tenths better: four tenths as likely.
        assert_eq!(FOOTING.odds(1200, 0, 0, 600), 19_200);
    }

    #[test]
    fn a_fall_hurts_the_more_it_carries() {
        assert_eq!(FOOTING.harm(0), 3);
        assert_eq!(FOOTING.harm(20_000), 7);
    }
}

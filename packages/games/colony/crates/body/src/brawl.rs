//! The `brawl` system.

use colony_core::brawl::{BrawlReads, BrawlWrites, begins};
use colony_core::fray::lands;
#[allow(unused_imports)]
use colony_core::*;

/// The brawling kernel (D-562). Settings: of a hundred quarrels, shoves and
/// thefts between two who can come to blows, `odds` do; one quarrels its way to
/// it only with one it feels `hates` or worse for; each strikes every
/// `strikes` ticks, `misses` of a hundred blows landing on nothing, and does
/// from `least` to `most` harm, one in `tells` where it cannot be lived
/// without; it goes on for `lasts` ticks, and half as long again at the most, unless a part
/// of either is left with less than `spent` hundredths; and neither begins
/// another till `rests` ticks after, when it is forgotten.
pub struct Brawling;

impl CpuKernel for Brawling {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        use colony_core::tuning::tuned;
        let reading = BrawlReads::of(kernel);
        let (odds, hates): (u32, i32) = (tuned(kernel, "odds")?, tuned(kernel, "hates")?);
        let (strikes, misses): (u32, u32) = (tuned(kernel, "strikes")?, tuned(kernel, "misses")?);
        let (least, most): (u32, u32) = (tuned(kernel, "least")?, tuned(kernel, "most")?);
        let tells: u32 = tuned(kernel, "tells")?;
        let (lasts, spent): (u32, u32) = (tuned(kernel, "lasts")?, tuned(kernel, "spent")?);
        let rests: u32 = tuned(kernel, "rests")?;
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let now = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let living = Living::shared(kernel.frame(), &links, reading.health, reading.vital);
        let stands = |slot: u32| {
            let walker = Walker::read(reading.walker.get(slot)?);
            Some((walker.x, walker.y, walker.z))
        };
        // Grown, awake, alive, and one of the colony.
        let able = |slot: u32| {
            let asleep = reading.rest.get(slot).map(Rest::read);
            living.lives(slot)
                && reading.name.get(slot).is_some()
                && reading.youth.get(slot).is_none()
                && asleep.is_none_or(|rest| !rest.asleep)
        };
        // As far apart as one is shoved.
        let close = |one: u32, other: u32| {
            stands(one)
                .zip(stands(other))
                .is_some_and(|(a, b)| a.2 == b.2 && a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)) <= 2)
        };
        let sound = |slot: u32| -> Vec<u32> {
            let parts = links.parts_of(slot);
            parts
                .iter()
                .copied()
                .filter(|&part| reading.health.get(part).is_some())
                .collect()
        };
        // Whether a part of it can take no more.
        let done_in = |slot: u32| {
            let healths = sound(slot).into_iter();
            let mut healths = healths.filter_map(|part| reading.health.get(part).map(Health::read));
            healths.any(|it| it.amount.saturating_mul(100) < it.most.saturating_mul(spent))
        };
        let warmth = |who: Entity, whom: Entity| {
            let rows = reading.regard.values.chunks(Regard::WORDS);
            let mut rows = rows.map(Regard::read);
            rows.find(|it| it.who == who && it.whom == whom)
                .map_or(0, |it| it.warmth)
        };
        let Some(BrawlWrites {
            brawl: brawls,
            harm: harms,
            ..
        }) = BrawlWrites::of(kernel)
        else {
            return Err(1);
        };
        let mut commands: Vec<PluginCommand> = Vec::new();
        // Whoever is in one, or was till a while ago.
        let mut had: BTreeSet<u32> = BTreeSet::new();
        for (row, words) in brawls.entries() {
            let mut brawl = Brawl::read(words);
            let (one, other) = (brawl.one.slot, brawl.other.slot);
            if brawl.ended > 0 {
                if now.wrapping_sub(brawl.ended) >= rests {
                    commands.push(PluginCommand::Despawn(entity(generations, row)));
                } else {
                    had.extend([one, other]);
                }
                continue;
            }
            had.extend([one, other]);
            let age = now.wrapping_sub(brawl.began);
            // Some go on longer than others.
            let more = random_u32(seed, u64::from(brawl.began), row, 51);
            let more = more.checked_rem((lasts / 2).max(1)).unwrap_or(0);
            let over = age >= lasts.saturating_add(more)
                || !able(one)
                || !able(other)
                || !close(one, other)
                || done_in(one)
                || done_in(other);
            if over {
                brawl.ended = now.max(1);
                brawl.write(words);
                continue;
            }
            for (by, at, first) in [(one, other, true), (other, one, false)] {
                let turn = now.wrapping_add(u32::from(first).saturating_mul(strikes / 2));
                let roll = random_u32(seed, tick, by, 52);
                if !turn.is_multiple_of(strikes.max(1)) || roll.checked_rem(100) < Some(misses) {
                    continue;
                }
                let span = most.saturating_sub(least).saturating_add(1);
                let draw = random_u32(seed, tick, by, 53);
                let blow = least.saturating_add(draw.checked_rem(span).unwrap_or(0));
                let parts = sound(at);
                let vital = parts.iter().copied();
                let vital: Vec<u32> = vital
                    .filter(|&part| reading.vital.get(part).is_some())
                    .collect();
                let part = lands(&parts, &vital, random_u32(seed, tick, by, 54), tells);
                let words = part.and_then(|part| value_mut(harms, part));
                words.into_iter().for_each(|words| {
                    Harm { amount: blow }.write(words);
                    let (struck, harm) = if first {
                        (&mut brawl.struck, &mut brawl.harm)
                    } else {
                        (&mut brawl.struck2, &mut brawl.harm2)
                    };
                    *struck = struck.saturating_add(1);
                    *harm = harm.saturating_add(blow);
                });
            }
            brawl.write(words);
        }
        // What was done last tick that two come to blows over.
        let notes = reading.note.values.chunks(Note::WORDS).map(Note::read);
        for note in notes.filter(|note| note.when.wrapping_add(1) == now) {
            let Some((one, other)) = begins(&note) else {
                continue;
            };
            let quarrel = note.what == common_components::chronicle::ARGUED;
            let roll = random_u32(seed, tick, one.slot, 55);
            let comes = roll.checked_rem(100) < Some(odds)
                && able(one.slot)
                && able(other.slot)
                && close(one.slot, other.slot)
                && ![one.slot, other.slot].iter().any(|it| had.contains(it))
                && (!quarrel || warmth(one, other) <= hates);
            if !comes {
                continue;
            }
            had.extend([one.slot, other.slot]);
            let brawl = Brawl {
                one,
                other,
                over: note.what,
                began: now,
                ..Brawl::default()
            };
            let told = note_of(one, other, now);
            commands.push(PluginCommand::Spawn(vec![(
                BrawlWrites::brawl,
                brawl.to_words(),
            )]));
            commands.push(PluginCommand::Spawn(vec![(
                BrawlWrites::note,
                told.to_words(),
            )]));
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

/// The note that two have come to blows.
fn note_of(one: Entity, other: Entity, now: u32) -> Note {
    note(one, common_components::chronicle::BRAWLED, other, now, 0)
}

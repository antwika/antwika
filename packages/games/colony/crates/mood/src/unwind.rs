//! The `unwind` system.

use colony_core::unwind::{PLAYED, TOGETHER, UnwindReads, UnwindWrites, pastime_of};
#[allow(unused_imports)]
use colony_core::*;

/// The unwind kernel. Settings, each defaulting to the constant of its
/// name: `toil`, the leisure a tick of work wears down; `talk_joy`, what
/// a tick of talk gives; `beauty_joy`, what a tick before decor gives for
/// each point of its beauty; `favourite`, the joy, in hundredths, a
/// dwarf has of the pastime it loves best (D-162).
pub struct Unwind;

impl CpuKernel for Unwind {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = UnwindReads::of(kernel);
        // Every setting from the composition, none in the code (D-390).
        use colony_core::tuning::tuned;
        let (toil, talk_joy, beauty_joy, favourite): (u32, u32, u32, u32) = (
            tuned(kernel, "toil")?,
            tuned(kernel, "talk_joy")?,
            tuned(kernel, "beauty_joy")?,
            tuned(kernel, "favourite")?,
        );
        // How far, every way, music is heard (D-92, D-143).
        let earshot: u32 = tuned(kernel, "earshot")?;
        // Work wears down `toil` only every `toil_every` ticks (D-401).
        let toil_every = tuned::<u64>(kernel, "toil_every")?.max(1);
        let toiling = kernel.tick().is_multiple_of(toil_every);
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let catalogue = Catalogue::new(reading.kind, reading.stack, reading.edible, reading.digs);
        // Each dwarf, what it does, and where it is.
        let dwarves: Vec<(u32, Mind, Option<Spot>)> = entries(reading.dwarf)
            .map(|(slot, words)| {
                let at = reading
                    .walker
                    .get(slot)
                    .map(Walker::read)
                    .map(|walker| (walker.x, walker.y, walker.z));
                (slot, Mind::read(words), at)
            })
            .collect();
        let within = |a: Option<Spot>, b: Option<Spot>, reach: i32| {
            a.zip(b).is_some_and(|(a, b)| {
                a.2 == b.2
                    && a.0.abs_diff(b.0) <= reach.unsigned_abs()
                    && a.1.abs_diff(b.1) <= reach.unsigned_abs()
            })
        };
        // Where each is, by area, each by its place in the list (D-455):
        // before, a game looked for its players, and a tune for its
        // hearers, among every dwarf of the colony.
        let areas = colony_core::tasks::Areas::of(
            (0_u32..)
                .zip(&dwarves)
                .filter_map(|(at, &(_, _, spot))| Some((at, spot?))),
        );
        let near = |here: Option<Spot>, reach: i32| -> Vec<(u32, Mind, Option<Spot>)> {
            here.map(|here| areas.within(here, reach.unsigned_abs()))
                .unwrap_or_default()
                .into_iter()
                .filter_map(|at| dwarves.get(usize::try_from(at).ok()?).copied())
                .collect()
        };
        // Work, as the vocabulary lists it (D-143, D-156).
        let at_work = |dwarf: &Mind| dwarf.working && words::tasks::WORK.contains(&dwarf.task);
        // What each gains this tick, and loses.
        let mut gains: BTreeMap<u32, u32> = BTreeMap::new();
        let mut losses: BTreeMap<u32, u32> = BTreeMap::new();
        let mut gain = |slot: u32, joy: u32| {
            let total = gains.entry(slot).or_insert(0);
            *total = total.saturating_add(joy);
        };
        for &(slot, dwarf, here) in &dwarves {
            if at_work(&dwarf) {
                losses.insert(slot, if toiling { toil } else { 0 });
                continue;
            }
            if !dwarf.working {
                continue;
            }
            if dwarf.task == CHAT {
                gain(slot, talk_joy);
                continue;
            }
            let item = dwarf.aid.slot;
            if dwarf.task != UNWIND || !alive(generations, dwarf.aid) {
                continue;
            }
            let carried = links.root(item).0 == slot;
            // The joy `who` has of `joy`'s worth of it: the more if it
            // loves it best (D-162).
            let kind = catalogue.kind(item);
            let loved = |who: u32, joy: u32| {
                let nature = reading.nature.get(who).map(Nature::read);
                if kind.is_some_and(|kind| nature::liking(nature, kind) > 0) {
                    nature::paced(joy, favourite)
                } else {
                    joy
                }
            };
            match pastime_of(&catalogue, reading.pastime, item).filter(|_| carried) {
                Some(pastime) if pastime.kind == TOGETHER => {
                    let partners: Vec<u32> = near(here, 1)
                        .iter()
                        .filter(|&&(other, them, there)| {
                            other != slot && !at_work(&them) && within(here, there, 1)
                        })
                        .map(|&(other, ..)| other)
                        .collect();
                    if !partners.is_empty() {
                        gain(slot, loved(slot, pastime.joy));
                        partners
                            .into_iter()
                            .for_each(|other| gain(other, loved(other, pastime.joy)));
                    }
                }
                Some(pastime) => {
                    gain(slot, loved(slot, pastime.joy));
                    if pastime.kind == PLAYED {
                        let heard = pastime.joy.div_ceil(2);
                        let reach = i32::try_from(earshot).unwrap_or(i32::MAX);
                        for (other, _, there) in near(here, reach) {
                            if other != slot && within(here, there, reach) {
                                gain(other, loved(other, heard));
                            }
                        }
                    }
                }
                None => {
                    let beauty = catalogue
                        .kind(item)
                        .and_then(|kind| catalogue.entity(kind))
                        .and_then(|kind| reading.decor.get(kind))
                        .map_or(0, |words| Decor::read(words).beauty);
                    gain(slot, beauty.saturating_mul(beauty_joy));
                }
            }
        }
        let Some(UnwindWrites { leisure, .. }) = UnwindWrites::of(kernel) else {
            return Err(1);
        };
        for (slot, words) in leisure.entries() {
            let mut kept = Leisure::read(words);
            let got = gains.get(&slot).copied().unwrap_or(0);
            let lost = losses.get(&slot).copied().unwrap_or(0);
            kept.amount = kept
                .amount
                .saturating_add(got)
                .saturating_sub(lost)
                .min(kept.most);
            kept.write(words);
        }
        Ok(())
    }
}

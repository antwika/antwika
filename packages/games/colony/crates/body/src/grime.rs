//! The `grime` system.

use colony_core::grime::{GrimeReads, GrimeWrites, Into, soiled};
#[allow(unused_imports)]
use colony_core::*;

/// The kernel of what sticks to a body (D-609). Settings: it looks at each every
/// `every` ticks, and a point of each kind wears off every `wears`.
pub struct Soiling;

impl CpuKernel for Soiling {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        use colony_core::tuning::tuned;
        let every = tuned::<u64>(kernel, "every")?.max(1);
        let wears = tuned::<u64>(kernel, "wears")?.max(1);
        let tick = kernel.tick();
        let reading = GrimeReads::of(kernel);
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let rate = u32::try_from(every).unwrap_or(1);
        let now = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        // Since it was last looked at.
        let lately = |when: u32| when < now && now.wrapping_sub(when) <= rate;
        let place = |slot: u32| {
            let tile = Tile::read(reading.tile.get(slot)?);
            Some((tile.x, tile.y, tile.z))
        };
        let blood: BTreeSet<Spot> = colony_core::injury::messes(reading.blood)
            .filter_map(place)
            .collect();
        let on = |column: ColumnRef<'_>| -> BTreeSet<Spot> {
            column
                .slots
                .iter()
                .filter_map(|&slot| place(slot))
                .collect()
        };
        let (soil, water) = (on(reading.soil), on(reading.puddle));
        let pools = on(reading.pool);
        let mut bleeds: BTreeMap<u32, u32> = BTreeMap::new();
        for (part, words) in entries(reading.wound) {
            let wound = Wound::read(words);
            let much = match wound.kind {
                colony_core::injury::CUT => 1,
                colony_core::injury::DEEP_CUT if !wound.tended => 3,
                _ => 0,
            };
            let all = bleeds.entry(links.body(part).unwrap_or(part)).or_default();
            *all = all.saturating_add(much);
        }
        let fights = entries(reading.fighter).map(|(slot, words)| (slot, Fighter::read(words)));
        let fights: BTreeMap<u32, Fighter> = fights.collect();
        let told: BTreeMap<u32, u32> = entries(reading.note)
            .map(|(_, words)| Note::read(words))
            .filter(|note| lately(note.when))
            .map(|note| (note.who.slot, note.what))
            .collect();
        let Some(GrimeWrites { grime: grimes, .. }) = GrimeWrites::of(kernel) else {
            return Err(1);
        };
        let wears = (tick.checked_div(every).unwrap_or(0)).is_multiple_of(wears);
        let mut commands = Vec::new();
        let all = entries(reading.dwarf).filter_map(|(slot, words)| {
            let walker = reading.walker.get(slot).map(Walker::read)?;
            Some((slot, words, walker))
        });
        for (slot, words, walker) in all {
            // What is of the wild has its own hide; the dead are as they died.
            if reading.species.get(slot).is_some() || reading.dead.get(slot).is_some() {
                continue;
            }
            let mind = Mind::read(words);
            let at = (walker.x, walker.y, walker.z);
            // It has stepped there lately: its step is not over.
            let steps = walker.wait > 0;
            let hit = |slot: u32| {
                fights
                    .get(&slot)
                    .is_some_and(|it| it.hit > 0 && lately(it.hit))
            };
            let fight = fights.get(&slot).filter(|it| it.ended == 0);
            let into = Into {
                // Kept from going to the water, as one that cannot walk is, it wipes
                // itself where it is (D-697).
                at: (mind.working || mind.task == WASH && !steps).then_some(mind.task),
                blood: steps && blood.contains(&at),
                soil: steps && soil.contains(&at),
                water: water.contains(&at),
                by_pool: mind.task == WASH
                    && pools
                        .iter()
                        .any(|&(x, y, z)| z == at.2 && x.abs_diff(at.0).max(y.abs_diff(at.1)) <= 1),
                bleeds: bleeds.get(&slot).copied().unwrap_or(0),
                hit: hit(slot),
                hits: fight.is_some_and(|it| hit(it.foe.slot)),
                told: told.get(&slot).copied(),
            };
            let had = value_mut(grimes, slot);
            let is = had
                .as_ref()
                .map_or(Grime::default(), |words| Grime::read(words));
            let mut is = soiled(is, into, rate);
            let off = u32::from(wears);
            for much in [&mut is.blood, &mut is.dirt, &mut is.dust] {
                *much = much.saturating_sub(off);
            }
            match had {
                Some(words) => is.write(words),
                None => commands.push(PluginCommand::Insert {
                    entity: entity(generations, slot),
                    write: GrimeWrites::grime,
                    value: is.to_words(),
                }),
            }
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

//! The `smell` system.

use colony_core::appeal::{CELLS, byte, cell};
use colony_core::content::smells;
use colony_core::smell::{SmellReads, SmellWrites, carried, of};
#[allow(unused_imports)]
use colony_core::*;

/// The smell kernel (D-512): a chunk of known ground a tick, by turns, what
/// each tile of it smells of: the things lying near, the workshops at work,
/// the blood on the floor and the dead, each as `data/content/smells.ron`
/// has it, carried by the air round corners, and through no rock, wall nor
/// door.
pub struct Smelling;

impl CpuKernel for Smelling {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = SmellReads::of(kernel);
        let (frame, tick, generations) = (kernel.frame(), kernel.tick(), kernel.generations());
        let Some(SmellWrites { smell: kept, .. }) = SmellWrites::of(kernel) else {
            return Err(1);
        };
        // The chunk whose turn it is.
        let count = u64::try_from(reading.known.slots.len()).unwrap_or(u64::MAX);
        let turn = tick
            .checked_rem(count)
            .and_then(|turn| usize::try_from(turn).ok());
        let Some((_, seen)) = turn.and_then(|turn| entries(reading.known).nth(turn)) else {
            return Ok(());
        };
        let known = Known::read(seen);
        let far = i32::try_from(smells::REACH).unwrap_or(0);
        let corner = (known.cx.saturating_mul(SIDE), known.cy.saturating_mul(SIDE));
        let about = |(x, y, z): Spot| {
            let within = |at: i32, from: i32| {
                (from.saturating_sub(far)..from.saturating_add(SIDE).saturating_add(far))
                    .contains(&at)
            };
            z == known.z && within(x, corner.0) && within(y, corner.1)
        };
        let place = |slot: u32| {
            let tile = Tile::read(reading.tile.get(slot)?);
            Some((tile.x, tile.y, tile.z)).filter(|&at| about(at))
        };
        let links = Links::shared(frame, reading.attached, generations);
        let living = Living::shared(frame, &links, reading.health, reading.vital);
        let mut sources: Vec<(Spot, i32)> = Vec::new();
        for (slot, words) in entries(reading.stack) {
            let smells = of(smells::KINDS, Stack::read(words).kind);
            if smells != 0 && links.of(slot).is_some_and(|link| link.how == LOOSE) {
                sources.extend(place(slot).map(|at| (at, smells)));
            }
        }
        // Who is where: a workshop smells while somebody works at it, and a
        // body once it is dead.
        let mut working: BTreeSet<Spot> = BTreeSet::new();
        let walking = entries(reading.dwarf)
            .filter_map(|(slot, words)| Some((slot, words, reading.walker.get(slot)?)));
        for (slot, words, walker) in walking {
            let walker = Walker::read(walker);
            let at = (walker.x, walker.y, walker.z);
            if !living.lives(slot) {
                // Not one under a cairn (D-524).
                let lies = about(at) && reading.buried.get(slot).is_none();
                sources.extend(lies.then_some((at, smells::CORPSE)));
            } else if Mind::read(words).working {
                working.insert(at);
            }
        }
        for (slot, words) in entries(reading.workshop) {
            let smells = of(smells::WORKSHOPS, Workshop::read(words).number);
            let at = place(slot).filter(|at| smells != 0 && working.contains(at));
            sources.extend(at.map(|at| (at, smells)));
        }
        let stains = colony_core::injury::messes(reading.blood).filter_map(place);
        sources.extend(stains.map(|at| (at, smells::BLOOD)));
        let plots = reading.soil.slots.iter().filter_map(|&plot| place(plot));
        sources.extend(plots.map(|at| (at, smells::PLOT)));
        let ground = Terrain::new(
            reading.chunk,
            reading.solid.slots,
            reading.tile,
            reading.size,
            &[],
            None,
        );
        let doors: BTreeSet<Spot> = reading
            .door
            .slots
            .iter()
            .filter_map(|&slot| place(slot))
            .collect();
        let air = carried(&sources, |at| ground.open(at) && !doors.contains(&at));
        let mut words = vec![
            known.cx.cast_unsigned(),
            known.cy.cast_unsigned(),
            known.z.cast_unsigned(),
        ];
        words.resize(Smell::WORDS, 0);
        for (y, row) in (0..SIDE).zip(seen.iter().skip(CELLS)) {
            for x in (0..SIDE).filter(|x| row >> x & 1 == 1) {
                let at = (
                    corner.0.saturating_add(x),
                    corner.1.saturating_add(y),
                    known.z,
                );
                if ground.open(at) || doors.contains(&at) {
                    let smells = i64::from(air.get(&at).copied().unwrap_or(0));
                    let (word, up) = cell(at);
                    let kept = byte(smells.saturating_mul(1000), 1);
                    words[word] |= kept.checked_shl(up).unwrap_or(0);
                }
            }
        }
        let its = kept
            .entries()
            .find(|(_, had)| had[..CELLS] == words[..CELLS]);
        match its {
            Some((_, had)) => had.copy_from_slice(&words),
            None => kernel.command(&PluginCommand::Spawn(vec![(SmellWrites::smell, words)])),
        }
        Ok(())
    }
}

//! The `strain` system.

use colony_core::appeal::{CELLS, cell};
use colony_core::strain::{Above, Bearing, PILLARS, StrainReads, StrainWrites, far_from, kept};
use colony_core::tasks::has_bit;
#[allow(unused_imports)]
use colony_core::*;

/// The strain kernel (D-518): a chunk of known ground a tick, by turns, how
/// hard the roof presses on each tile of it the colony dug. A cave the
/// earth made has stood as long as the earth, and bears itself. Settings:
/// those of [`Bearing`].
pub struct Straining;

impl CpuKernel for Straining {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        use colony_core::tuning::tuned;
        let reading = StrainReads::of(kernel);
        let bearing = Bearing {
            step: tuned(kernel, "step")?,
            thin: tuned(kernel, "thin")?,
            works: tuned(kernel, "works")?,
            ton: tuned(kernel, "ton")?,
            deep: tuned(kernel, "deep")?,
        };
        let (tick, generations) = (kernel.tick(), kernel.generations());
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let Some(StrainWrites {
            strain: strains, ..
        }) = StrainWrites::of(kernel)
        else {
            return Err(1);
        };
        // The chunk whose turn it is, below the open sky.
        let below: Vec<&[u32]> = entries(reading.known)
            .map(|(_, words)| words)
            .filter(|words| Known::read(words).z > 0)
            .collect();
        let turn = tick
            .checked_rem(u64::try_from(below.len()).unwrap_or(u64::MAX))
            .and_then(|turn| usize::try_from(turn).ok());
        let Some(&seen) = turn.and_then(|turn| below.get(turn)) else {
            return Ok(());
        };
        let known = Known::read(seen);
        let catalogue = Catalogue::new(reading.kind, reading.stack, reading.edible, reading.digs);
        // Each chunk by where it is: rock as it stands, and caves as the
        // earth made them.
        let by_place = |column: ColumnRef<'_>| -> BTreeMap<Spot, u32> {
            entries(column)
                .map(|(slot, words)| {
                    let [cx, cy, z] = [0, 1, 2].map(|at| words[at].cast_signed());
                    ((cx, cy, z), slot)
                })
                .collect()
        };
        let (chunks, hollows) = (by_place(reading.chunk), by_place(reading.hollow));
        // Past the edge of the earth there is rock.
        let rock = |at: Spot| {
            chunks
                .get(&chunk_of(at))
                .and_then(|&chunk| reading.chunk.get(chunk))
                .is_none_or(|words| has_bit(words, 4, at))
        };
        let cave = |at: Spot| {
            hollows
                .get(&chunk_of(at))
                .and_then(|&hollow| reading.hollow.get(hollow))
                .is_some_and(|words| has_bit(words, 3, at))
        };
        let tile = |slot: u32| {
            let tile = Tile::read(reading.tile.get(slot)?);
            Some((tile.x, tile.y, tile.z))
        };
        // The walls and the pillars that hold it up, and what lies on it.
        let up = known.z.saturating_sub(1);
        let walls = reading.wall.slots.iter().copied();
        let mut posts: BTreeSet<Spot> = walls.filter_map(tile).collect();
        let mut lying: BTreeMap<Spot, u64> = BTreeMap::new();
        for (slot, words) in entries(reading.stack) {
            let loose = links.of(slot).is_none_or(|link| link.how == LOOSE);
            let Some(at) = tile(slot).filter(|_| loose) else {
                continue;
            };
            if at.2 == known.z && PILLARS.contains(&Stack::read(words).kind) {
                posts.insert(at);
            }
            if at.2 == up {
                let grams = lying.entry(at).or_default();
                *grams = grams.saturating_add(catalogue.weight(slot));
            }
        }
        let works: BTreeSet<Spot> = reading
            .workshop
            .slots
            .iter()
            .filter_map(|&shop| tile(shop))
            .collect();
        let mut words = vec![
            known.cx.cast_unsigned(),
            known.cy.cast_unsigned(),
            known.z.cast_unsigned(),
        ];
        words.resize(Strain::WORDS, 0);
        for (row, bits) in (0..SIDE).zip(seen.iter().skip(CELLS)) {
            for column in (0..SIDE).filter(|column| bits >> column & 1 == 1) {
                let at = (
                    known.cx.saturating_mul(SIDE).saturating_add(column),
                    known.cy.saturating_mul(SIDE).saturating_add(row),
                    known.z,
                );
                if rock(at) || cave(at) {
                    continue;
                }
                let over = (at.0, at.1, up);
                let above = Above {
                    floor: up > 0 && !rock(over),
                    works: works.contains(&over),
                    grams: lying.get(&over).copied().unwrap_or(0),
                };
                let far = far_from(at, |near| posts.contains(&near) || rock(near));
                let (word, shift) = cell(at);
                let byte = kept(bearing.strain(far, at.2, above));
                words[word] |= byte.checked_shl(shift).unwrap_or(0);
            }
        }
        let its = strains
            .entries()
            .find(|(_, had)| had[..CELLS] == words[..CELLS]);
        match its {
            Some((_, had)) => had.copy_from_slice(&words),
            None => kernel.command(&PluginCommand::Spawn(vec![(StrainWrites::strain, words)])),
        }
        Ok(())
    }
}

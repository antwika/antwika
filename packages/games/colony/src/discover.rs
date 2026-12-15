//! What the colony knows of its ground (D-293): every `every` ticks,
//! each of its dwarves, awake or asleep, its eyes open or not, marks
//! known each tile within `sight` of it, round, that it sees: nothing
//! between, neither rock nor anything solid, as sight goes (D-89). The
//! rock at the edge of what it sees is seen too, its face. A stair it
//! sees it sees down, or up: the level beyond, round the stair's other
//! end, as if it stood there. What no dwarf
//! has seen is under fog, to the player and to the plan, which builds
//! and seeks ore only on what is known.

use super::*;

/// Where a Known's rows start in its words.
/// Not tuning: a number that names it (D-390).
const ROWS: usize = 3;

/// The discover kernel. Settings: `sight`, defaulting to the constant of
/// its name, and `every`, the ticks between its looks, which the engine
/// keeps.
pub struct Discover;

antwika_abi::reads! {
    /// The components `discover` reads.
    pub struct DiscoverReads {
        dwarf: crate::Mind,
        species: crate::Species,
        trader: crate::Trader,
        walker: crate::Walker,
        stair: crate::Stair,
        chunk: crate::Chunk,
        air: crate::Air,
        solid: crate::Solid,
        tile: crate::Tile,
        size: crate::Size,
    }
}

antwika_abi::writes! {
    /// The components `discover` writes, and spawns.
    pub struct DiscoverWrites {
        known: crate::Known,
    }
}

/// The bit of `at` in its chunk's rows: the row and the mask.
fn bit((x, y, _): Spot) -> (usize, u32) {
    (
        usize::try_from(y.rem_euclid(SIDE)).unwrap_or(0),
        1u32 << u32::try_from(x.rem_euclid(SIDE)).unwrap_or(0),
    )
}

/// The tiles round `(x, y, z)` within `sight`, round.
fn round((x, y, z): Spot, sight: i32) -> impl Iterator<Item = Spot> {
    let far = sight.saturating_mul(sight);
    (sight.saturating_neg()..=sight).flat_map(move |dy| {
        (sight.saturating_neg()..=sight)
            .filter(move |&dx| dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy)) <= far)
            .map(move |dx| (x.saturating_add(dx), y.saturating_add(dy), z))
    })
}

impl CpuKernel for Discover {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        // From the composition, none in the code (D-390).
        let sight: i32 = crate::tuning::tuned(kernel, "sight")?;
        let reading = DiscoverReads::of(kernel);
        let terrain = Terrain::sensed(
            kernel.frame(),
            reading.chunk,
            reading.solid.slots,
            reading.tile,
            reading.size,
            reading.air,
        );
        // Its dwarves: minds of no other species, and no trader (D-157).
        let eyes: Vec<Spot> = reading
            .dwarf
            .slots
            .iter()
            .filter(|&&slot| reading.species.get(slot).is_none())
            .filter(|&&slot| reading.trader.get(slot).is_none())
            .filter_map(|&slot| reading.walker.get(slot).map(Walker::read))
            .map(|walker| (walker.x, walker.y, walker.z))
            .collect();
        // Each stair: its top, and its foot on the level below.
        let stairs: Vec<(Spot, Spot)> = reading
            .stair
            .slots
            .iter()
            .filter_map(|&slot| reading.tile.get(slot).map(Tile::read))
            .map(|tile| {
                (
                    (tile.x, tile.y, tile.z),
                    (tile.x, tile.y, tile.z.saturating_add(1)),
                )
            })
            .collect();
        // Who looks from where: each dwarf, and down and up each stair it
        // sees, from its other end (D-293).
        let near = |eye: Spot, at: Spot| {
            let square = |a: i32, b: i32| {
                let d = i64::from(a).saturating_sub(i64::from(b));
                d.saturating_mul(d)
            };
            eye.2 == at.2
                && square(eye.0, at.0).saturating_add(square(eye.1, at.1)) <= square(sight, 0)
                && (eye == at || terrain.sees(eye, at))
        };
        let eyes: Vec<Spot> = eyes
            .iter()
            .copied()
            .chain(eyes.iter().flat_map(|&eye| {
                stairs.iter().filter_map(move |&(top, foot)| {
                    if near(eye, top) {
                        Some(foot)
                    } else if near(eye, foot) {
                        Some(top)
                    } else {
                        None
                    }
                })
            }))
            .collect();
        let Some(DiscoverWrites { known, .. }) = DiscoverWrites::of(kernel) else {
            return Err(1);
        };
        // What is known now, chunk by chunk.
        let mut kept: BTreeMap<Spot, [u32; 16]> = BTreeMap::new();
        for (_, words) in known.entries() {
            let rows: [u32; 16] = std::array::from_fn(|row| words[ROWS.saturating_add(row)]);
            let at = (
                words[0].cast_signed(),
                words[1].cast_signed(),
                words[2].cast_signed(),
            );
            kept.insert(at, rows);
        }
        let mut changed: BTreeSet<Spot> = BTreeSet::new();
        for &eye in &eyes {
            for at in round(eye, sight) {
                let chunk = chunk_of(at);
                let rows = kept.entry(chunk).or_insert([0; 16]);
                let (row, mask) = bit(at);
                if rows[row] & mask != 0 {
                    continue;
                }
                if at == eye || terrain.sees(eye, at) {
                    rows[row] |= mask;
                    changed.insert(chunk);
                }
            }
        }
        // Those kept, written over; the others spawned.
        for (_, words) in known.entries() {
            let at = (
                words[0].cast_signed(),
                words[1].cast_signed(),
                words[2].cast_signed(),
            );
            if changed.remove(&at)
                && let Some(rows) = kept.get(&at)
            {
                words[ROWS..ROWS + 16].copy_from_slice(rows);
            }
        }
        let spawned: Vec<PluginCommand> = changed
            .into_iter()
            .filter_map(|chunk| {
                let rows = kept.get(&chunk)?;
                let words = [chunk.0, chunk.1, chunk.2]
                    .map(i32::cast_unsigned)
                    .into_iter()
                    .chain(rows.iter().copied())
                    .collect();
                Some(PluginCommand::Spawn(vec![(DiscoverWrites::known, words)]))
            })
            .collect();
        for command in &spawned {
            kernel.command(command);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dwarf_sees_round_it_within_its_sight() {
        let seen: Vec<Spot> = round((5, 5, 0), 1).collect();
        assert_eq!(seen.len(), 5);
        assert!(seen.contains(&(5, 5, 0)));
        assert!(!seen.contains(&(6, 6, 0)));
        assert_eq!(bit((17, -1, 0)), (15, 2));
    }
}

//! The `districts` system: the architect's map of each level (D-501).

use colony_core::appeal::{CELLS, cell};
use colony_core::district::{
    DEEP, DistrictReads, DistrictWrites, FOOD, Ground, HOME, LIVING, NEXT, Paper, STORES, SURFACE,
    draw, of_workshop,
};
use colony_core::fittings::TABLE;
use colony_core::*;

/// The districts kernel (D-501): each level the colony has seen laid out
/// once, a level a tick, and again every `redraw_every` ticks by turns, as
/// what stands there has come to be. Settings: `district_reach`, how far
/// from its stairs a level is laid out; `frame`, the side of a square; and
/// `home_depth`, the level the colony is to live on.
pub struct Surveyor;

impl CpuKernel for Surveyor {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        use colony_core::tuning::tuned;
        let reading = DistrictReads::of(kernel);
        let paper = Paper {
            width: tuned(kernel, "width")?,
            height: tuned(kernel, "height")?,
            side: tuned(kernel, "frame")?,
        };
        let reach: u32 = tuned(kernel, "district_reach")?;
        let redraw: u64 = tuned::<u64>(kernel, "redraw_every")?.max(1);
        let sky = tuned::<i32>(kernel, "sky")? != 0;
        let depth: i32 = tuned(kernel, "home_depth")?;
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let Some(DistrictWrites { district: kept, .. }) = DistrictWrites::of(kernel) else {
            return Err(1);
        };
        // No architect's map without a frame to draw it on, nor a plan.
        if paper.side < 2 || reading.plan.slots.is_empty() {
            return Ok(());
        }
        let levels: BTreeSet<i32> = entries(reading.known)
            .map(|(_, words)| Known::read(words).z)
            .collect();
        let had: Vec<District> = kept
            .entries()
            .map(|(_, words)| District::read(words))
            .collect();
        let new = levels
            .iter()
            .copied()
            .find(|&z| had.iter().all(|chunk| chunk.z != z));
        // Else the level drawn longest ago, once it is due.
        let now = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        let old = had
            .iter()
            .map(|chunk| (now.wrapping_sub(chunk.drawn), chunk.z))
            .max()
            .filter(|&(age, _)| u64::from(age) >= redraw)
            .map(|(_, z)| z);
        let Some(z) = new.or(old) else {
            return Ok(());
        };
        let place = |slot: u32| {
            let tile = Tile::read(reading.tile.get(slot)?);
            Some((tile.x, tile.y, tile.z))
        };
        let on = |at: Spot| (at.2 == z).then_some((at.0, at.1));
        let table = entries(reading.workshop)
            .filter(|(_, words)| Workshop::read(words).number == DRAFTING_TABLE)
            .filter_map(|(slot, _)| place(slot))
            .map(|(_, _, z)| z)
            .max()
            .unwrap_or(0);
        let home = if sky { table.max(depth) } else { table };
        let kind = match z.abs_diff(home) {
            0 => HOME,
            _ if z == 0 && sky => SURFACE,
            1 => NEXT,
            _ => DEEP,
        };
        let stairs = reading.stair.slots.iter().filter_map(|&slot| place(slot));
        let stairs = stairs
            .flat_map(|(x, y, top)| [(x, y, top), (x, y, top.saturating_add(1))])
            .filter_map(on)
            .collect();
        let shops = entries(reading.workshop).filter_map(|(slot, words)| {
            let area = of_workshop(Workshop::read(words).number)?;
            Some((area, on(place(slot)?)?, 4))
        });
        let rooms = entries(reading.room)
            .map(|(_, words)| Room::read(words))
            .filter(|room| room.z == z)
            .map(|room| (LIVING, (room.x0, room.y0), 3));
        let piles = entries(reading.mark)
            .filter(|(_, words)| Mark::read(words).kind == PILE_MARK)
            .filter_map(|(slot, _)| Some((STORES, on(place(slot)?)?, 1)));
        let tables = entries(reading.fitted)
            .map(|(_, words)| Fitted::read(words))
            .filter(|put| put.fitting == TABLE && put.z == z)
            .map(|put| (FOOD, (put.x, put.y), 2));
        let there = shops.chain(rooms).chain(piles).chain(tables).collect();
        // What it was before, read off the middle of each square.
        let mut before = BTreeMap::new();
        for (_, words) in kept.entries() {
            let chunk = District::read(words);
            if chunk.z != z {
                continue;
            }
            let from = (chunk.cx.saturating_mul(SIDE), chunk.cy.saturating_mul(SIDE));
            for (y, x) in (0..SIDE).flat_map(|y| (0..SIDE).map(move |x| (y, x))) {
                let at = (from.0.saturating_add(x), from.1.saturating_add(y));
                let square = paper.square(at);
                let (word, up) = cell((at.0, at.1, z));
                let area = (words[word].checked_shr(up).unwrap_or(0) & 0xff).checked_sub(1);
                before.extend(
                    area.filter(|_| paper.middle(square) == at)
                        .map(|of| (square, of)),
                );
            }
        }
        let ground = Ground {
            stairs,
            there,
            before,
            kind,
            reach,
            seed: seed ^ u64::from(z.cast_unsigned()),
        };
        let drawn = draw(&paper, &ground);
        // Set down a chunk at a time, those of the map.
        let last = |all: i32| all.saturating_sub(1).div_euclid(SIDE);
        let mut chunks: Vec<Vec<u32>> = Vec::new();
        for (cy, cx) in
            (0..=last(paper.height)).flat_map(|cy| (0..=last(paper.width)).map(move |cx| (cy, cx)))
        {
            let mut words = vec![0; District::WORDS];
            words[..CELLS].copy_from_slice(&[cx, cy, z].map(i32::cast_unsigned));
            words[District::WORDS.saturating_sub(1)] = now;
            for (y, x) in (0..SIDE).flat_map(|y| (0..SIDE).map(move |x| (y, x))) {
                let at = (
                    cx.saturating_mul(SIDE).saturating_add(x),
                    cy.saturating_mul(SIDE).saturating_add(y),
                );
                if let Some(area) = drawn.get(&paper.square(at)) {
                    let (word, up) = cell((at.0, at.1, z));
                    words[word] |= area.saturating_add(1).checked_shl(up).unwrap_or(0);
                }
            }
            chunks.push(words);
        }
        for (_, words) in kept.entries() {
            if let Some(at) = chunks.iter().position(|new| new[..CELLS] == words[..CELLS]) {
                words.copy_from_slice(&chunks.swap_remove(at));
            }
        }
        for words in chunks {
            kernel.command(&PluginCommand::Spawn(vec![(
                DistrictWrites::district,
                words,
            )]));
        }
        Ok(())
    }
}

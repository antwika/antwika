//! The `appeal` system.

use colony_core::appeal::{AppealReads, AppealWrites, CELLS, byte, cell};
use colony_core::feel::{Lying, MIND_CARE, Sight, dark_at, torchlight};
#[allow(unused_imports)]
use colony_core::*;

/// The appeal kernel (D-499): a chunk of known ground a tick, by turns,
/// worked out anew, what being on each tile of its floor does to the mood
/// of a dwarf awake there who cares as most do: what it sees that is
/// beautiful, bloody or out of place, the dark, the open sky, and wet feet,
/// each as `feel` has it. Settings: `feel`'s, from the tuning, and
/// `appeal_ticks`, the ticks a point of mood takes that counts one.
pub struct Desire;

impl CpuKernel for Desire {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        use colony_core::tuning::tuned;
        let reading = AppealReads::of(kernel);
        let (width, height): (i32, i32) = (tuned(kernel, "width")?, tuned(kernel, "height")?);
        let ticks: i64 = tuned(kernel, "appeal_ticks")?;
        let (beauty_most, decor_seen): (i64, usize) =
            (tuned(kernel, "beauty")?, tuned(kernel, "decor_seen")?);
        // What each sinks a dwarf, in thousandths of a point a tick.
        let every = |what: &str, often: &str| -> Result<i64, u32> {
            Ok(tuned::<i64>(kernel, what)?
                .saturating_mul(1000)
                .checked_div(tuned(kernel, often)?)
                .unwrap_or(0))
        };
        let blood_sinks = every("saw_blood", "blood_every")?;
        let clutter_sinks = every("clutter", "clutter_every")?
            .saturating_mul(tuned(kernel, "even_care")?)
            .checked_div(i64::from(MIND_CARE))
            .unwrap_or(0);
        let dark_sinks = every("dark", "dark_every")?;
        let outdoors_sinks = every("outdoors", "outdoors_every")?;
        let wet_sinks = tuned::<i64>(kernel, "wet_feet")?.saturating_mul(1000);
        let (blood_seen, clutter_seen): (usize, usize) =
            (tuned(kernel, "blood_seen")?, tuned(kernel, "clutter_seen")?);
        let piled_share: usize = tuned(kernel, "piled_share")?;
        let sky = tuned::<i32>(kernel, "sky")? != 0;
        let sight: u32 = tuned(kernel, "spent_sight")?;
        let (frame, tick, generations) = (kernel.frame(), kernel.tick(), kernel.generations());
        let Some(AppealWrites { appeal: kept, .. }) = AppealWrites::of(kernel) else {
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
        let chunk = (known.cx, known.cy, known.z);
        let links = Links::shared(frame, reading.attached, generations);
        let catalogue = Catalogue::new(reading.kind, reading.stack, reading.edible, reading.digs);
        let ground = Sight::new(
            frame,
            (
                reading.chunk,
                reading.solid,
                reading.tile,
                reading.size,
                reading.air,
            ),
            (width, height),
            sight,
        );
        let lying = Lying {
            stack: reading.stack,
            tile: reading.tile,
            decor: reading.decor,
            mark: reading.mark,
            recipe: reading.recipe,
            stows: reading.stows,
            bed: reading.bed,
            door: reading.door,
            wall: reading.wall,
        };
        // Only what can be seen from the chunk.
        let far = i32::try_from(sight).unwrap_or(0);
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
        let mut decor = lying.beauty(&links, &catalogue);
        decor.retain(|&(at, _)| about(at));
        decor.sort_unstable_by_key(|&(at, beauty)| (std::cmp::Reverse(beauty), at));
        let mut clutter = lying.clutter(&links, &catalogue);
        clutter.retain(|&(at, _)| about(at));
        let on = |column: ColumnRef<'_>| -> Vec<Spot> {
            column
                .slots
                .iter()
                .filter_map(|&slot| place(slot))
                .collect()
        };
        let blood = colony_core::injury::messes(reading.blood).filter_map(place);
        let (blood, wet): (Vec<Spot>, _) = (blood.collect(), on(reading.puddle));
        let lights = torchlight((reading.torch, reading.light, reading.tile));
        let many = |count: usize| i64::try_from(count).unwrap_or(i64::MAX);
        let felt = |from: Spot| -> i64 {
            let sees = |at: Spot| ground.sees(from, at);
            // The most beautiful first, no more looked for than it takes in.
            let beauty = decor
                .iter()
                .filter(|&&(at, _)| sees(at))
                .take(decor_seen)
                .fold(0_i64, |sum, &(_, beauty)| {
                    sum.saturating_add(i64::from(beauty))
                });
            let bloody = blood.iter().filter(|&&at| sees(at)).take(blood_seen);
            let lies = |piled: bool| {
                let such = clutter.iter().filter(|&&(at, on)| on == piled && sees(at));
                such.take(clutter_seen).count()
            };
            let minded = lies(true)
                .checked_div(piled_share)
                .unwrap_or(0)
                .saturating_add(lies(false))
                .min(clutter_seen);
            let when = |so: bool, sinks: i64| if so { sinks } else { 0 };
            [
                beauty.min(beauty_most).saturating_mul(1000),
                many(bloody.count()).saturating_mul(blood_sinks),
                many(minded).saturating_mul(clutter_sinks),
                when(dark_at(&lights, from), dark_sinks),
                when(sky && from.2 == 0, outdoors_sinks),
                when(wet.contains(&from), wet_sinks),
            ]
            .into_iter()
            .fold(0, i64::saturating_add)
        };
        let mut words = vec![
            chunk.0.cast_unsigned(),
            chunk.1.cast_unsigned(),
            chunk.2.cast_unsigned(),
        ];
        words.resize(Appeal::WORDS, 0);
        for (y, row) in (0..SIDE).zip(seen.iter().skip(CELLS)) {
            for x in (0..SIDE).filter(|x| row >> x & 1 == 1) {
                let at = (
                    corner.0.saturating_add(x),
                    corner.1.saturating_add(y),
                    known.z,
                );
                if ground.open(at) {
                    let (word, up) = cell(at);
                    words[word] |= byte(felt(at), ticks).checked_shl(up).unwrap_or(0);
                }
            }
        }
        let its = kept
            .entries()
            .find(|(_, had)| had[..CELLS] == words[..CELLS]);
        match its {
            Some((_, had)) => had.copy_from_slice(&words),
            None => kernel.command(&PluginCommand::Spawn(vec![(AppealWrites::appeal, words)])),
        }
        Ok(())
    }
}

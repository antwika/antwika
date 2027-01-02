//! The `seasons` system.

use colony_core::season::{SeasonsReads, SeasonsWrites, WINTER, now};
#[allow(unused_imports)]
use colony_core::*;

/// The seasons kernel (D-662): tells which season it is, for whoever watches,
/// and freezes nature's pools under the open sky in winter. Settings:
/// `season_lasts`, the ticks each lasts, and `season_comes`, those its
/// colours take to come.
pub struct Seasons;

impl CpuKernel for Seasons {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        use colony_core::tuning::tuned;
        let comes: u64 = tuned::<u64>(kernel, "season_comes")?.max(1);
        let (season_now, tick) = (now(kernel)?, kernel.tick());
        let reading = SeasonsReads::of(kernel);
        let generations = kernel.generations();
        let Some(SeasonsWrites { season, ice, .. }) = SeasonsWrites::of(kernel) else {
            return Err(1);
        };
        let Some((number, gone)) = season_now else {
            return Ok(());
        };
        let come = gone.saturating_mul(100).checked_div(comes).unwrap_or(0);
        // The first spring follows no winter: it is there from the start.
        let come = if tick == gone { 100 } else { come };
        let it = Season {
            number,
            come: u32::try_from(come.min(100)).unwrap_or(0),
        };
        let mut told = false;
        for (_, words) in season.entries() {
            it.write(words);
            told = true;
        }
        let frozen: BTreeSet<u32> = ice.slots.iter().copied().collect();
        let winter = number == WINTER;
        let open = entries(reading.pool)
            .filter(|(_, words)| !Pool::read(words).clean)
            .map(|(slot, _)| slot)
            .filter(|&slot| {
                let tile = reading.tile.get(slot).map(Tile::read);
                tile.is_some_and(|tile| tile.z == 0)
            })
            .filter(|slot| frozen.contains(slot) != winter);
        let mut commands: Vec<PluginCommand> = open
            .map(|slot| entity(generations, slot))
            .map(|entity| match winter {
                true => PluginCommand::Insert {
                    entity,
                    write: SeasonsWrites::ice,
                    value: Ice::default().to_words(),
                },
                false => PluginCommand::Remove {
                    entity,
                    write: SeasonsWrites::ice,
                },
            })
            .collect();
        commands.extend(
            (!told).then(|| PluginCommand::Spawn(vec![(SeasonsWrites::season, it.to_words())])),
        );
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

//! The `maps` system.

use colony_core::maps::{MapsReads, MapsWrites, add, fade, need, reckoned};
#[allow(unused_imports)]
use colony_core::*;

/// The maps kernel (D-245). Settings: `fade_every` (in the tuning), the
/// ticks between two halvings of every count; none, they never fade.
pub struct Maps;

impl CpuKernel for Maps {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = MapsReads::of(kernel);
        // From the composition, none in the code (D-390).
        let fade_every: u64 = colony_core::tuning::tuned(kernel, "fade_every")?;
        let climb: u32 = colony_core::tuning::tuned(kernel, "climb")?;
        let tick = kernel.tick();
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let alive = Living::shared(kernel.frame(), &links, reading.health, reading.vital);
        let Some(MapsWrites {
            footfall, doing, ..
        }) = MapsWrites::of(kernel)
        else {
            return Err(1);
        };
        let mut commands: Vec<PluginCommand> = Vec::new();
        let torchlight =
            colony_core::feel::torchlight((reading.torch, reading.light, reading.tile));
        // What each living dwarf adds where it stands: its step onto it,
        // and a need striking there, as it turns to its relief.
        let mut treads: BTreeMap<Spot, Footfall> = BTreeMap::new();
        let dwarves = entries(reading.dwarf)
            .filter(|&(slot, _)| reading.species.get(slot).is_none() && alive.lives(slot))
            .filter_map(|(slot, words)| {
                Some((slot, words, Walker::read(reading.walker.get(slot)?)))
            });
        for (slot, words, walker) in dwarves {
            let at = (walker.x, walker.y, walker.z);
            let mind = Mind::read(words);
            let task = mind.task;
            // And a tick at work crafting, where it works (D-407).
            let mut tread = Footfall {
                steps: u32::from(walker.moved),
                worked: u32::from(task == CRAFT && mind.working),
                // And a tick in the dark, whatever it is at (D-483).
                dark: u32::from(colony_core::feel::dark_at(&torchlight, at)),
                ..Footfall::default()
            };
            match value_mut(doing, slot) {
                Some(seen) => {
                    let was = Doing::read(seen);
                    if was.task != task {
                        Doing { task }.write(seen);
                        let to = reading.destination.get(slot).map(Destination::read);
                        let walk = to
                            .filter(|to| to.set)
                            .map_or(0, |to| reckoned(at, (to.x, to.y, to.z), climb));
                        add(&mut tread, need(task, walk));
                    }
                }
                None => commands.push(PluginCommand::Insert {
                    entity: entity(generations, slot),
                    write: MapsWrites::doing,
                    value: Doing { task }.to_words(),
                }),
            }
            if tread != Footfall::default() {
                add(treads.entry(at).or_default(), tread);
            }
        }
        let fading = fade_every > 0 && tick > 0 && tick.is_multiple_of(fade_every);
        if !treads.is_empty() || fading {
            for (slot, words) in footfall.entries() {
                let mut tile = Footfall::read(words);
                if let Some(tread) = treads.remove(&(tile.x, tile.y, tile.z)) {
                    add(&mut tile, tread);
                }
                if fading && !fade(&mut tile) {
                    commands.push(PluginCommand::Despawn(entity(generations, slot)));
                }
                tile.write(words);
            }
        }
        // Tiles with none yet.
        for ((x, y, z), tread) in treads {
            let tile = Footfall { x, y, z, ..tread };
            commands.push(PluginCommand::Spawn(vec![(
                MapsWrites::footfall,
                tile.to_words(),
            )]));
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[allow(unused_imports)]
    use colony_core::maps::{
        FAR, FIELDS, Field, Fields, KeptFields, NEED, Places, Ways, add, counts, fade, index_of,
        need, reckoned,
    };

    /// Two levels of 6 by 3, open but for the rock at `shut`, a stair down
    /// from (4, 1) on level 0.
    fn two_levels(shut: &[Spot]) -> Ways {
        let mut ways = Ways::new(6, 3, &BTreeSet::from([0, 1]));
        for z in [0, 1] {
            for y in 0..3 {
                for x in 0..6 {
                    ways.set((x, y, z), true);
                }
            }
        }
        for &at in shut {
            ways.set(at, false);
        }
        ways.stair((4, 1, 0));
        ways
    }

    #[test]
    fn a_field_is_the_walk_to_the_nearest_place_through_the_stairs() {
        let ways = two_levels(&[(1, 0, 0), (1, 1, 0)]);
        // Water at (0, 0) on the surface: the walk round the rock to it.
        let water = ways.field(&[(0, 0, 0)], 10);
        assert_eq!(water.at((0, 0, 0)), Some(0));
        assert_eq!(water.at((2, 0, 0)), Some(6), "round the rock, by (1, 2)");
        // Down the stair at (4, 1): a climb of ten.
        assert_eq!(water.at((4, 1, 0)), Some(7));
        assert_eq!(water.at((4, 1, 1)), Some(7 + 10));
        assert_eq!(water.at((5, 2, 1)), Some(7 + 10 + 2));
        // Rock has none, nor a level the ways have not.
        assert_eq!(water.at((1, 1, 0)), None);
        assert_eq!(water.at((0, 0, 2)), None);
        // Of two places, the nearer: a second on level 1.
        let both = ways.field(&[(0, 0, 0), (5, 2, 1)], 10);
        assert_eq!(both.at((4, 1, 1)), Some(2));
        // A solid place is reached from beside it: a pool at (1, 1).
        assert_eq!(ways.field(&[(1, 1, 0)], 10).at((0, 1, 0)), Some(0));
        // Its step toward the place, down the field; none at it.
        assert_eq!(water.toward(&ways, (4, 1, 1), 10), Some((4, 1, 0)));
        assert_eq!(water.toward(&ways, (0, 0, 0), 10), None);
    }

    #[test]
    fn the_fields_are_worked_out_again_only_when_the_ground_or_the_places_change() {
        let ways = two_levels(&[]);
        let places = Places {
            water: vec![(0, 0, 0)],
            ..Places::default()
        };
        let lineage = 1 << 40;
        let first = places.fields(&ways, 10, lineage);
        assert!(std::sync::Arc::ptr_eq(
            &first,
            &places.fields(&ways, 10, lineage)
        ));
        let dug = two_levels(&[(2, 2, 1)]);
        let again = places.fields(&dug, 10, lineage);
        assert!(
            !std::sync::Arc::ptr_eq(&first, &again),
            "the ground changed"
        );
        let moved = Places {
            water: vec![(5, 0, 0)],
            ..Places::default()
        };
        assert_eq!(moved.fields(&dug, 10, lineage).water.at((5, 0, 0)), Some(0));
        assert_eq!(
            places.fields(&dug, 10, 0).water,
            again.water,
            "unkept alike"
        );
    }

    #[test]
    fn a_need_strikes_with_the_walk_to_its_relief_and_every_count_fades_by_half() {
        let struck = |task| {
            let tile = need(task, 30);
            (
                (tile.thirst, tile.thirst_walk),
                (tile.hunger, tile.hunger_walk),
                (tile.tired, tile.tired_walk),
            )
        };
        assert_eq!(struck(DRINK), ((NEED, 30), (0, 0), (0, 0)));
        assert_eq!(struck(EAT), ((0, 0), (NEED, 30), (0, 0)));
        assert_eq!(struck(SLEEP), ((0, 0), (0, 0), (NEED, 30)));
        assert_eq!(need(MINE, 30), Footfall::default());
        assert_eq!(need(DRINK, 0), Footfall::default(), "met at hand");
        assert_eq!(reckoned((1, 1, 0), (4, 2, 2), 10), 3 + 20);
        let mut tile = Footfall {
            steps: 5,
            ..Footfall::default()
        };
        add(&mut tile, need(DRINK, 30));
        assert!(fade(&mut tile));
        assert_eq!((tile.steps, tile.thirst, tile.thirst_walk), (2, 500, 15));
        let mut last = Footfall {
            steps: 1,
            ..Footfall::default()
        };
        assert!(!fade(&mut last), "nothing left");
    }
}

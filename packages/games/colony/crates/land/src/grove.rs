//! The `grove` system.

use colony_core::grove::{Fruit, GROWN, GroveReads, GroveWrites, fit, older};
#[allow(unused_imports)]
use colony_core::*;

/// The grove kernel. Settings: the surface's `width` and `height`; and,
/// each defaulting to the constant of its name, `every`, the ticks
/// between its turns, `grow`, `sow_odds` and `fruit_odds`.
pub struct Grove;

impl CpuKernel for Grove {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = GroveReads::of(kernel);
        // Every setting from the composition, none in the code (D-390).
        use colony_core::tuning::tuned;
        let (width, height): (u32, u32) = (tuned(kernel, "width")?, tuned(kernel, "height")?);
        let every = tuned::<u32>(kernel, "every")?.max(1);
        let (grow, sow_odds): (u32, u32) = (
            tuned(kernel, "grow")?,
            tuned::<u32>(kernel, "sow_odds")?.max(1),
        );
        let fruit_odds = tuned::<u32>(kernel, "fruit_odds")?.max(1);
        // Trees stand still in winter, and bear most in autumn (D-662).
        let grown_by = every
            .saturating_mul(colony_core::season::share(kernel, "grows")?)
            .checked_div(100)
            .unwrap_or(0);
        let fruits = colony_core::season::share(kernel, "fruits")?;
        let fill_rate: u32 = tuned(kernel, "fill_rate")?;
        let (reach, clearing): (i32, i32) = (tuned(kernel, "reach")?, tuned(kernel, "clearing")?);
        let crowding = colony_core::sprout::crowding(kernel)?;
        let (tick, seed) = (kernel.tick(), kernel.seed());
        // Only on its turn.
        let turn = tick.is_multiple_of(u64::from(every));
        let on_surface = |slot: u32| {
            let tile = Tile::read(reading.tile.get(slot)?);
            (tile.z == 0).then_some((tile.x, tile.y))
        };
        // What the colony keeps clear: its stairs, pools, beds, workshops
        // and the plan's marks, and where a dwarf stands.
        let kept: Vec<(i32, i32)> = [
            reading.stair.slots,
            reading.pool.slots,
            reading.bed.slots,
            reading.workshop.slots,
            reading.mark.slots,
        ]
        .into_iter()
        .flatten()
        .filter_map(|&slot| on_surface(slot))
        .collect();
        let standing: Vec<(i32, i32)> = entries(reading.walker)
            .map(|(_, words)| Walker::read(words))
            .filter(|walker| walker.z == 0)
            .map(|walker| (walker.x, walker.y))
            .collect();
        let ground = Terrain::new(
            reading.chunk,
            reading.solid.slots,
            reading.tile,
            reading.size,
            &[],
            None,
        );
        // Nor on any tile a workshop, a stair, a wall or anything built
        // takes, nor one the plan holds for it (D-405, D-419): before, a
        // tree took root on a workshop's bay, which only its middle kept.
        let space = colony_core::space::Space::of(&colony_core::space::Fixtures {
            tile: reading.tile,
            workshop: reading.workshop,
            stair: reading.stair,
            bed: reading.bed,
            wall: reading.wall,
            door: reading.door,
            coffer: reading.coffer,
            pool: reading.pool,
            basin: reading.basin,
            pump: reading.pump,
            pipe: reading.pipe,
            valve: reading.valve,
            soil: reading.soil,
            torch: reading.torch,
            fitted: reading.fitted,
            mark: reading.mark,
        });
        // Nor where a thing lies, a crop most often (D-519): one grew on in
        // the crown of the tree that took root on it.
        let strewn: BTreeSet<(i32, i32)> = entries(reading.stack)
            .filter_map(|(thing, _)| reading.tile.get(thing).map(Tile::read))
            .filter(|tile| tile.z == 0)
            .map(|tile| (tile.x, tile.y))
            .collect();
        let open = |at: (i32, i32)| {
            ground.open((at.0, at.1, 0)) && !standing.contains(&at) && space.free((at.0, at.1, 0))
        };
        let bare = |at: (i32, i32)| open(at) && !strewn.contains(&at);
        let Some(GroveWrites { tree: trees, .. }) = GroveWrites::of(kernel) else {
            return Err(1);
        };
        let mut grown: Vec<(u32, (i32, i32), u32)> = Vec::new();
        let mut rooted: Vec<(i32, i32)> = Vec::new();
        let mut offered: Vec<u32> = Vec::new();
        for (slot, words) in trees.entries().filter(|_| turn) {
            let was = Tree::read(words);
            let tree = older(was, grown_by, grow);
            tree.write(words);
            // Grown, it offers to be felled (D-161).
            if was.stage < GROWN && tree.stage == GROWN {
                offered.push(slot);
            }
            let at = on_surface(slot);
            rooted.extend(at);
            grown.extend(
                at.filter(|_| tree.stage == GROWN)
                    .map(|at| (slot, at, tree.kind)),
            );
        }
        // Saplings sown by the grown trees, a few tries each; with none
        // left, one the wind brings, anywhere.
        let mut sown: Vec<((i32, i32), u32)> = Vec::new();
        let mut sowers: Vec<(u32, (i32, i32), u32)> = grown
            .iter()
            .copied()
            .filter(|&(slot, _, _)| {
                random_u32(seed, tick, slot, 7)
                    .checked_rem(sow_odds)
                    .is_some_and(|draw| draw == 0)
            })
            .collect();
        if turn && rooted.is_empty() {
            let (w, h) = (
                i32::try_from(width).unwrap_or(0),
                i32::try_from(height).unwrap_or(0),
            );
            sowers.push((u32::MAX, (w / 2, h / 2), colony_core::content::kinds::TREE));
        }
        let span = reach.saturating_mul(2).saturating_add(1).unsigned_abs();
        let reach_of = |slot: u32| {
            if slot == u32::MAX {
                width.max(height)
            } else {
                span
            }
        };
        // Seeds sown by the dwarves, on the surface, that have given their
        // energy and water back to the earth (D-454): each takes root, a
        // sapling of the tree its kind plants, a few tiles off at most,
        // where a sapling could be sown; then the seed is gone.
        let catalogue = Catalogue::new(reading.kind, reading.stack, reading.edible, reading.digs);
        let rooting: Vec<(u32, (i32, i32), u32)> = reading
            .sown
            .slots
            .iter()
            .copied()
            .filter_map(|seed| {
                let tree = catalogue
                    .kind(seed)
                    .and_then(|kind| catalogue.entity(kind))
                    .and_then(|entity| reading.plants.get(entity))
                    .map(|words| Plants::read(words).tree)?;
                let energy = reading
                    .energy
                    .get(seed)
                    .map_or(0, |words| Energy::read(words).amount);
                let water = reading
                    .water
                    .get(seed)
                    .map_or(0, |words| Water::read(words).amount);
                let at = on_surface(seed).filter(|_| energy == 0 && water == 0)?;
                Some((seed, at, tree))
            })
            .collect();
        let generations = kernel.generations();
        let seeds_at = sowers.len();
        sowers.extend(rooting.iter().copied());
        for (at, (slot, (x, y), kind)) in sowers.into_iter().enumerate() {
            let reach = reach_of(slot);
            let half = i32::try_from(reach / 2).unwrap_or(0);
            let spot = (0..6_u32).find_map(|attempt| {
                let random = random_u32(seed, tick, slot.wrapping_add(attempt), 8);
                let offset = |value: u32| {
                    i32::try_from(value.checked_rem(reach).unwrap_or(0))
                        .unwrap_or(0)
                        .saturating_sub(half)
                };
                let at = (
                    x.saturating_add(offset(random & 0xffff)),
                    y.saturating_add(offset(random >> 16)),
                );
                let all: Vec<(i32, i32)> = rooted
                    .iter()
                    .copied()
                    .chain(sown.iter().map(|&(at, _)| at))
                    .collect();
                fit(at, &bare, &all, (&kept, clearing)).then_some(at)
            });
            // A seed taken root is gone.
            if at >= seeds_at && spot.is_some() {
                kernel.command(&PluginCommand::Despawn(entity(generations, slot)));
            }
            sown.extend(spot.map(|at| (at, kind)));
        }
        // Fruit, beside a grown tree whose kind bears it now and then,
        // where no more of it lies about than crowds it out (D-153, D-158).
        let bears = |kind: u32| {
            let fruit = Bears::read(reading.bears.get(catalogue.entity(kind)?)?).fruit;
            let food = catalogue.food(fruit)?;
            let draught = catalogue
                .entity(fruit)
                .and_then(|entity| reading.draught.get(entity))
                .map_or(0, |words| Draught::read(words).water);
            Some((fruit, food, draught))
        };
        let mut growing: BTreeMap<u32, Vec<Spot>> = BTreeMap::new();
        let lying = entries(reading.stack).filter_map(|(thing, words)| {
            let tile = Tile::read(reading.tile.get(thing)?);
            (tile.z == 0).then_some((Stack::read(words).kind, (tile.x, tile.y, 0)))
        });
        for (kind, at) in lying {
            growing.entry(kind).or_default().push(at);
        }
        let mut fruit: Vec<((i32, i32), Fruit)> = Vec::new();
        for &(slot, (x, y), kind) in &grown {
            let Some(bearing) = bears(kind) else {
                continue;
            };
            let random = random_u32(seed, tick, slot, 11);
            let due = random_u32(seed, tick, slot, 12).checked_rem(100) < Some(fruits);
            if random.checked_rem(fruit_odds) != Some(0) || !due {
                continue;
            }
            let side = random
                .checked_div(fruit_odds)
                .unwrap_or(0)
                .checked_rem(8)
                .unwrap_or(0);
            let (dx, dy) = [
                (-1, -1),
                (0, -1),
                (1, -1),
                (-1, 0),
                (1, 0),
                (-1, 1),
                (0, 1),
                (1, 1),
            ][usize::try_from(side).unwrap_or(0)];
            let at = (x.saturating_add(dx), y.saturating_add(dy));
            let lying = growing.entry(bearing.0).or_default();
            if open(at) && !colony_core::sprout::crowded((at.0, at.1, 0), lying, crowding) {
                lying.push((at.0, at.1, 0));
                fruit.push((at, bearing));
            }
        }
        for ((x, y), (kind, food, draught)) in fruit {
            let parts = vec![
                (GroveWrites::stack, Stack { kind, count: 1 }.to_words()),
                (GroveWrites::attached, Attached::default().to_words()),
                (GroveWrites::tile, Tile::at(x, y).to_words()),
                (GroveWrites::position, Position::at(x, y).to_words()),
                (
                    GroveWrites::energy,
                    Energy {
                        amount: 0,
                        most: food.energy,
                    }
                    .to_words(),
                ),
                (GroveWrites::grow, Grow { rate: food.grow }.to_words()),
                (
                    GroveWrites::water,
                    Water {
                        amount: 0,
                        most: draught,
                    }
                    .to_words(),
                ),
                (
                    GroveWrites::fill,
                    Fill {
                        rate: fill_rate,
                        done: false,
                    }
                    .to_words(),
                ),
            ];
            kernel.command(&PluginCommand::Spawn(parts));
        }
        let generations = kernel.generations();
        let offered: Vec<Entity> = offered
            .into_iter()
            .map(|slot| entity(generations, slot))
            .collect();
        for tree in offered {
            kernel.command(&PluginCommand::Insert {
                entity: tree,
                write: GroveWrites::offer,
                value: offer(places::TREES),
            });
        }
        for ((x, y), kind) in sown {
            let parts = vec![
                (
                    GroveWrites::tree,
                    Tree {
                        kind,
                        ..Tree::default()
                    }
                    .to_words(),
                ),
                (GroveWrites::tile, Tile::at(x, y).to_words()),
                (GroveWrites::position, Position::at(x, y).to_words()),
                (GroveWrites::solid, Solid::default().to_words()),
            ];
            kernel.command(&PluginCommand::Spawn(parts));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[allow(unused_imports)]
    use colony_core::grove::*;

    #[test]
    fn a_tree_grows_a_stage_at_a_time_to_grown_and_no_further() {
        let sapling = Tree::default();
        let older_by = |tree, turns: u32| (0..turns).fold(tree, |tree, _| older(tree, 300, 900));
        let at = |stage, age| Tree {
            stage,
            age,
            kind: 0,
        };
        assert_eq!(older_by(sapling, 2), at(0, 600));
        assert_eq!(older_by(sapling, 3), at(1, 0));
        assert_eq!(older_by(sapling, 6).stage, GROWN);
        assert_eq!(older_by(sapling, 9).stage, GROWN);
    }

    #[test]
    fn the_grove_grows_its_trees_only_on_its_turn() {
        // A sapling, and the grove's turn every 300 ticks (D-153).
        let grove = antwika_host_static::load_alone(crate::descriptor)
            .unwrap()
            .systems
            .into_iter()
            .find(|system| system.descriptor().name == "grove")
            .unwrap();
        let every = colony_core::tuning::given::config("grove");
        let age_at = |tick| {
            let ran = antwika_test_kit::Run::of(grove.as_ref())
                .with(Tree::NAME, Tree::WORDS, &[(1, Tree::default().to_words())])
                .at(tick)
                .run(2, &every)
                .unwrap();
            Tree::read(ran.value(Tree::NAME, 1).unwrap()).age
        };
        assert_eq!((age_at(299), age_at(300)), (0, 300));
    }

    #[test]
    fn a_sapling_takes_root_only_on_open_ground_clear_of_trees_and_the_colony() {
        let open = |(x, _): (i32, i32)| x != 9;
        let trees = [(2, 2)];
        let kept = [(20, 20)];
        let clearing =
            i32::try_from(colony_core::tuning::given::setting("grove", "clearing").unwrap())
                .unwrap();
        assert!(fit((5, 5), &open, &trees, (&kept, clearing)));
        // Rock.
        assert!(!fit((9, 5), &open, &trees, (&kept, clearing)));
        // Beside a tree.
        assert!(!fit((3, 3), &open, &trees, (&kept, clearing)));
        // Near the colony's places.
        assert!(!fit((17, 16), &open, &trees, (&kept, clearing)));
    }
}

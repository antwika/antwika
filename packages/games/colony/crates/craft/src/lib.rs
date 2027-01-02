//! The colony's `craft` system: a crafting dwarf works its recipe at its workshop (D-115).
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

use colony_core::craft::*;
use colony_core::*;

/// The craft kernel. Settings: `knack` and `fumble`, the pace, in
/// hundredths, of a dwarf at the trade it was born to and at the one it
/// fumbles: a mason building, a woodcutter felling, a crafter at its
/// recipe's (D-162).
pub struct Craft;

impl CpuKernel for Craft {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = CraftReads::of(kernel);
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let living = Living::shared(kernel.frame(), &links, reading.health, reading.vital);
        let catalogue = Catalogue::new(reading.kind, reading.stack, reading.edible, reading.digs);
        let worn = Worn {
            wear: reading.wear,
            wears: reading.wears,
            worn_at: colony_core::tuning::tuned(kernel, "worn_at")?,
            spent_at: colony_core::tuning::tuned(kernel, "spent_at")?,
        };
        let energies = reading.energy;
        // From the composition, none in the code (D-390).
        let paces: (u32, u32) = (
            colony_core::tuning::tuned(kernel, "knack")?,
            colony_core::tuning::tuned(kernel, "fumble")?,
        );
        let (fill_rate, build_work): (u32, u32) = (
            colony_core::tuning::tuned(kernel, "fill_rate")?,
            colony_core::tuning::tuned(kernel, "build_work")?,
        );
        let fit_work: u32 = colony_core::tuning::tuned(kernel, "fit_work")?;
        let water_worth: u32 = colony_core::tuning::tuned(kernel, "water_worth")?;
        // How far a torch built lights (D-427).
        let torch_light: u32 = colony_core::tuning::tuned(kernel, "torch_light")?;
        let torch_fuel: u32 = colony_core::tuning::tuned(kernel, "torch_fuel")?;
        // How near a site its parts lie for its builder (D-320, D-414).
        let site_reach: u32 = colony_core::tuning::tuned(kernel, "site_reach")?;
        // How many things a workshop's store holds of what is worked
        // there, each as many as its stack, and how many of what it makes
        // crowd it; and in hundredths, its pace with both so (D-413,
        // D-418).
        let (store_in, store_out, full_pace): (u32, u32, u32) = (
            colony_core::tuning::tuned(kernel, "store_in")?,
            colony_core::tuning::tuned(kernel, "store_out")?,
            colony_core::tuning::tuned(kernel, "full_pace")?,
        );
        // How long a funeral goes on (D-533).
        let wake_lasts: u32 = colony_core::tuning::tuned(kernel, "wake_lasts")?;
        let frailty =
            colony_core::aging::Frailty::of(|key| colony_core::tuning::tuned(kernel, key))?;
        let vigour = |slot: u32| {
            let years = reading
                .age
                .get(slot)
                .map_or(0, |words| Age::read(words).years);
            let lost = reading.maimed.get(slot).map(Maimed::read);
            colony_core::injury::handed(lost, frailty.vigour(years))
        };
        // A dwarf's pace at the trade of `role`, as its nature has it, at
        // `plain` (D-162).
        // And by its practice at it (D-428).
        let practice: (u32, u32) = (
            colony_core::tuning::tuned(kernel, "skill_step")?,
            colony_core::tuning::tuned(kernel, "skill_most")?,
        );
        let gifted = |slot: u32, role: u32, plain: u32| {
            let nature = reading.nature.get(slot).map(Nature::read);
            // And by its years (D-536).
            let plain = nature::paced(plain, vigour(slot));
            let jobs = colony_core::practice::jobs(reading.skill.get(slot), role);
            colony_core::practice::skilled(
                nature::paced(plain, nature::pace(nature, role, paces)),
                jobs,
                practice,
            )
        };
        let tick = kernel.tick();
        let now = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        // Whether `energy` leaves a thing's energy as it is this tick: it
        // grows, if it does, no more once full, and rots only when due.
        let settled = |thing: u32| {
            let energy = energies.get(thing).map(Energy::read);
            let full = reading.grow.get(thing).is_none()
                || energy.is_none_or(|energy| energy.amount >= energy.most);
            let every = catalogue
                .kind(thing)
                .and_then(|kind| catalogue.entity(kind))
                .and_then(|slot| reading.rots.get(slot))
                .map_or(0, |words| Rots::read(words).every);
            full && (every == 0 || !tick.is_multiple_of(u64::from(every)))
        };
        // Whether `water` leaves a thing's water as it is this tick: nothing
        // drinks from it, it fills from nothing, and pours out nothing
        // (D-216).
        let drunk_from: BTreeSet<u32> = entries(reading.drink)
            .map(|(_, words)| Drink::read(words).from)
            .filter(|&from| alive(generations, from))
            .map(|from| from.slot)
            .collect();
        let still = |thing: u32| {
            let filling = reading
                .drink
                .get(thing)
                .is_some_and(|words| alive(generations, Drink::read(words).from));
            let pouring = reading.pour.get(thing).is_some_and(|words| {
                let pour = Pour::read(words);
                pour.floor || alive(generations, pour.into)
            });
            !drunk_from.contains(&thing) && !filling && !pouring
        };
        let CraftReads {
            dwarf: dwarves,
            recipe: recipes,
            workshop: workshops,
            stack: stacks,
            container: containers,
            ..
        } = reading;
        let recipe_of = |number: u32| {
            entries(recipes)
                .map(|(_, words)| Recipe::read(words))
                .find(|recipe| recipe.number == number)
        };
        // Of the workshops of `number`, the one nearest `from`: two or
        // more of a number as the colony goes down (D-296).
        let workshop_of = |number: u32, from: Option<Spot>| {
            entries(workshops)
                .filter(|(_, words)| Workshop::read(words).number == number)
                .min_by_key(|&(slot, _)| {
                    let at = reading.tile.get(slot).map(Tile::read);
                    match (at, from) {
                        (Some(at), Some((x, y, z))) => (
                            at.z.abs_diff(z),
                            at.x.abs_diff(x).max(at.y.abs_diff(y)),
                            slot,
                        ),
                        _ => (u32::MAX, u32::MAX, slot),
                    }
                })
                .map(|(slot, _)| slot)
        };
        let Some(CraftWrites {
            crafting: crafts,
            begun: begun_column,
            ..
        }) = CraftWrites::of(kernel)
        else {
            return Err(1);
        };
        let mut commands = Vec::new();
        // The parts workshops' sites lack, lying beside them (D-414): one
        // made goes into its workshop's store, for the haulers to carry
        // there, not into its maker's pack.
        // Not what is fitted already, which stays where it is (D-498).
        let fitted = fittings::fitted(reading.fitted, reading.tile, &links);
        // Nor the colony's coffers, stone ones like any.
        let to_use =
            |thing: u32| !fitted.contains_key(&thing) && reading.coffer.get(thing).is_none();
        let fitting_of = |kind: u32| {
            let kind = catalogue.entity(kind)?;
            Some(Fits::read(reading.fits.get(kind)?).fitting)
        };
        let lying: Vec<(u32, u32, Spot)> = stacks
            .slots
            .iter()
            .copied()
            .filter(|&thing| links.of(thing).is_some_and(|link| link.how == LOOSE))
            .filter(|&thing| to_use(thing))
            .filter_map(|thing| {
                let tile = Tile::read(reading.tile.get(thing)?);
                let stack = Stack::read(stacks.get(thing)?);
                Some((stack.kind, stack.count, (tile.x, tile.y, tile.z)))
            })
            .collect();
        let site_prints = blueprints(reading.blueprint);
        let site_awaits: BTreeSet<u32> = entries(reading.mark)
            .filter_map(|(slot, words)| {
                let mark = Mark::read(words);
                let tile = Tile::read(reading.tile.get(slot)?);
                [SITE_MARK, FIT_MARK]
                    .contains(&mark.kind)
                    .then_some((mark, (tile.x, tile.y, tile.z)))
            })
            .flat_map(|(mark, (x, y, z))| {
                let lying = &lying;
                parts_for(&mark, &site_prints)
                    .into_iter()
                    .filter(move |&(kind, count)| {
                        lying
                            .iter()
                            .filter(|&&(of, _, (lx, ly, lz))| {
                                of == kind
                                    && lz == z
                                    && lx.abs_diff(x).max(ly.abs_diff(y)) <= site_reach
                            })
                            .map(|&(_, count, _)| count)
                            .fold(0, u32::saturating_add)
                            < count
                    })
                    .map(|(kind, _)| kind)
            })
            .collect();
        // Every workshop's store as the settings say (D-413): counted by
        // items, and bounded by nothing of its own (D-418): what it makes
        // goes in however much is there, and its inputs are kept to their
        // space by what is carried in.
        let held_as = Container {
            capacity: u32::MAX,
            items: true,
        };
        commands.extend(
            entries(workshops)
                .filter(|&(slot, _)| {
                    containers
                        .get(slot)
                        .is_some_and(|words| Container::read(words) != held_as)
                })
                .map(|(slot, _)| PluginCommand::Insert {
                    entity: entity(generations, slot),
                    write: CraftWrites::container,
                    value: held_as.to_words(),
                }),
        );
        // Each thing in a workshop's store, since when it lies there: a
        // thing new there, from now (D-413).
        commands.extend(entries(workshops).flat_map(|(store, _)| {
            let here = entity(generations, store);
            links
                .inside(store)
                .into_iter()
                .filter(move |&item| {
                    reading
                        .kept
                        .get(item)
                        .is_none_or(|words| Kept::read(words).store != here)
                })
                .map(move |item| PluginCommand::Insert {
                    entity: entity(generations, item),
                    write: CraftWrites::kept,
                    value: Kept {
                        store: here,
                        since: now,
                    }
                    .to_words(),
                })
                .collect::<Vec<_>>()
        }));
        // And carried out of there, it lies there no more (D-496): coal
        // fetched back in was as long unused as ever, and carried out and
        // in again without end.
        commands.extend(
            entries(reading.kept)
                .filter(|&(item, words)| {
                    let kept = Kept::read(words).store;
                    kept != Entity::NONE
                        && links
                            .of(item)
                            .is_some_and(|link| link.how != INSIDE || link.to != kept)
                })
                .map(|(item, _)| PluginCommand::Insert {
                    entity: entity(generations, item),
                    write: CraftWrites::kept,
                    value: Kept {
                        store: Entity::NONE,
                        since: now,
                    }
                    .to_words(),
                }),
        );
        // What a store holds of what its workshop makes, its outputs, and
        // of the rest, its inputs (D-413).
        let held = |store: u32| {
            let number = workshops
                .get(store)
                .map(|words| Workshop::read(words).number);
            let made = |kind: u32| {
                number.is_some_and(|number| {
                    entries(recipes)
                        .map(|(_, words)| Recipe::read(words))
                        .any(|recipe| {
                            recipe.at == number
                                && recipe.makes == kind
                                && !recipe.apart
                                && !recipe.mends
                        })
                })
            };
            links
                .inside(store)
                .into_iter()
                .filter_map(|item| stacks.get(item).map(Stack::read))
                .fold((0_u32, 0_u32), |(inputs, outputs), stack| {
                    if made(stack.kind) {
                        (inputs, outputs.saturating_add(stack.count))
                    } else {
                        (inputs.saturating_add(stack.count), outputs)
                    }
                })
        };
        // What each workshop's store holds, for its sheet, kept as it is
        // (D-424).
        commands.extend(entries(workshops).filter_map(|(store, _)| {
            let (inputs, outputs) = held(store);
            let stored = Stored {
                inputs,
                room: store_in,
                outputs,
                crowd: store_out,
            };
            (reading.stored.get(store).map(Stored::read) != Some(stored)).then(|| {
                PluginCommand::Insert {
                    entity: entity(generations, store),
                    write: CraftWrites::stored,
                    value: stored.to_words(),
                }
            })
        }));
        // How full each container is that is no workshop's store, a pack,
        // a belt, a purse, for its holder's sheet (D-424): the places in it
        // taken, each thing or stack one, of the places it has, in
        // hundredths. Before, the weight in grams was set against the
        // places, and a pack of one kilogram was 3,333% full (D-427).
        commands.extend(entries(containers).filter_map(|(slot, words)| {
            let container = Container::read(words);
            if container.items || container.capacity == 0 || workshops.get(slot).is_some() {
                return None;
            }
            let within = u64::try_from(links.inside_of(slot).len()).unwrap_or(u64::MAX);
            let full = within
                .saturating_mul(PERCENT)
                .checked_div(u64::from(container.capacity))
                .unwrap_or(0);
            let load = Load {
                full: u32::try_from(full).unwrap_or(u32::MAX),
            };
            (reading.load.get(slot).map(Load::read) != Some(load)).then(|| PluginCommand::Insert {
                entity: entity(generations, slot),
                write: CraftWrites::load,
                value: load.to_words(),
            })
        }));
        // A thing of `kind`, `count` of them, put inside `into`; food
        // holding `energy`, and growing to its own.
        // What a thing of `kind` holds to drink: the water it was made of,
        // and, as a drink, what it fills to from the earth (D-153).
        let drinkable = |kind: u32, water: u32| {
            let draught = catalogue
                .entity(kind)
                .and_then(|entity| reading.draught.get(entity))
                .map_or(0, |words| Draught::read(words).water);
            let most = draught.max(water);
            (most > 0).then(|| {
                [
                    (
                        CraftWrites::water,
                        Water {
                            amount: water,
                            most,
                        }
                        .to_words(),
                    ),
                    (
                        CraftWrites::fill,
                        Fill {
                            rate: fill_rate,
                            done: water >= most,
                        }
                        .to_words(),
                    ),
                ]
            })
        };
        // What a thing of a soaking `kind` is made with (D-218, D-219): dry,
        // with room for what its kind soaks up; boots a Sole; a mop asked
        // to drink and to pour nothing yet.
        let soaked = |kind: u32| {
            let soaks = catalogue
                .entity(kind)
                .and_then(|entity| reading.soaks.get(entity))
                .map(Soaks::read)?;
            let mut parts = vec![(
                CraftWrites::water,
                Water {
                    amount: 0,
                    most: soaks.water,
                }
                .to_words(),
            )];
            if soaks.grip > 0 {
                parts.push((CraftWrites::sole, Sole { grip: soaks.grip }.to_words()));
            }
            // A mop, or a vessel neither worn nor mopping with, a cask, is
            // asked to drink: a mop a puddle, a cask the pool it is filled
            // at (D-235).
            if soaks.mops || soaks.grip == 0 {
                parts.push((CraftWrites::drink, Drink { from: Entity::NONE }.to_words()));
            }
            if soaks.mops {
                parts.push((
                    CraftWrites::pour,
                    Pour {
                        into: Entity::NONE,
                        floor: false,
                    }
                    .to_words(),
                ));
            }
            Some(parts)
        };
        // What a thing of a kind holding lamp oil is made with (D-454): a
        // jar full, a barrel or a can empty.
        let oiled = |kind: u32| {
            let oils = catalogue
                .entity(kind)
                .and_then(|entity| reading.oils.get(entity))
                .map(Oils::read)?;
            let amount = if oils.full { oils.most } else { 0 };
            Some((
                CraftWrites::oil,
                Oil {
                    amount,
                    most: oils.most,
                }
                .to_words(),
            ))
        };
        let made = |kind, count, into, energy: u32, water: u32| {
            let link = Attached {
                to: entity(generations, into),
                how: INSIDE,
            };
            let food = catalogue.food(kind).map(|food| {
                [
                    (
                        CraftWrites::energy,
                        Energy {
                            amount: energy,
                            most: food.energy.max(energy),
                        }
                        .to_words(),
                    ),
                    (CraftWrites::grow, Grow { rate: food.grow }.to_words()),
                ]
            });
            // A purse, or anything made to hold things, with room in it
            // (D-167, D-174).
            let room = catalogue
                .entity(kind)
                .and_then(|entity| reading.holds.get(entity))
                .map(|words| {
                    (
                        CraftWrites::container,
                        Container {
                            capacity: Holds::read(words).capacity,
                            items: false,
                        }
                        .to_words(),
                    )
                });
            let parts: Vec<(u32, Vec<u32>)> = [
                (CraftWrites::stack, Stack { kind, count }.to_words()),
                (CraftWrites::attached, link.to_words()),
                (CraftWrites::tile, Tile::default().to_words()),
                (CraftWrites::position, Position::hidden().to_words()),
            ]
            .into_iter()
            .chain(room)
            .collect();
            PluginCommand::Spawn(
                parts
                    .into_iter()
                    .chain(food.into_iter().flatten())
                    .chain(drinkable(kind, water).into_iter().flatten())
                    .chain(soaked(kind).into_iter().flatten())
                    .chain(oiled(kind))
                    .collect(),
            )
        };
        // Decor, `count` of `kind`, set down loose where a dwarf stands
        // (D-137).
        let set_down = |kind, count, (x, y, z): Spot| {
            // A chest or a cabinet with room in it (D-167).
            let room = catalogue
                .entity(kind)
                .and_then(|entity| reading.holds.get(entity))
                .map(|words| Container {
                    capacity: Holds::read(words).capacity,
                    items: false,
                });
            PluginCommand::Spawn(
                [
                    (CraftWrites::stack, Stack { kind, count }.to_words()),
                    (CraftWrites::attached, Attached::default().to_words()),
                    (CraftWrites::tile, Tile { x, y, z }.to_words()),
                    (
                        CraftWrites::position,
                        Position {
                            z,
                            ..Position::at(x, y)
                        }
                        .to_words(),
                    ),
                ]
                .into_iter()
                .chain(room.map(|room| (CraftWrites::container, room.to_words())))
                .collect(),
            )
        };
        // Where each dwarf stands.
        let stands = |slot: u32| {
            let walker = Walker::read(reading.walker.get(slot)?);
            Some((walker.x, walker.y, walker.z))
        };
        let standing: Vec<(u32, Spot)> = reading
            .walker
            .slots
            .iter()
            .filter_map(|&slot| Some((slot, stands(slot)?)))
            .collect();
        // The site of the plan a dwarf builds at, and the workshop's number.
        let prints = blueprints(reading.blueprint);
        let site = |dwarf: &Mind| {
            let mark = Mark::read(reading.mark.get(dwarf.aid.slot)?);
            let tile = Tile::read(reading.tile.get(dwarf.aid.slot)?);
            to_build_at(mark.kind).then_some(((tile.x, tile.y, tile.z), mark))
        };
        let mut felled: BTreeSet<u32> = BTreeSet::new();
        // Work left half done (D-520), what of it is gone on with this tick,
        // and what is left now.
        let begun: Vec<(u32, Begun)> = begun_column
            .entries()
            .map(|(slot, words)| (slot, Begun::read(words)))
            .collect();
        let mut gone_on: BTreeSet<u32> = begun
            .iter()
            .filter(|(_, begun)| !alive(generations, begun.at))
            .map(|&(slot, _)| slot)
            .collect();
        let mut lefts: Vec<Begun> = Vec::new();
        // What stands where (D-405): a thing built claims its tiles, and
        // is built only where nothing else stands, nor anything built
        // this tick.
        let mut space = colony_core::space::Space::of(&colony_core::space::Fixtures {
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
        for (slot, value) in crafts.entries() {
            let dwarf = dwarves.get(slot).map_or(Mind::default(), Mind::read);
            let mut craft = Crafting::read(value);
            // What the job worked at this tick takes, if any (D-424).
            craft.needs = 0;
            // Gone on to something else, what it did stays with what it did
            // it on (D-520), for whoever goes on with it.
            let at_it = match dwarf.task {
                BUILD | CHOP => craft.on == dwarf.aid,
                CRAFT => craft.what == dwarf.make && reading.workshop.get(craft.on.slot).is_some(),
                _ => false,
            };
            if craft.progress > 0 && !at_it {
                lefts.extend(leave(&mut craft));
            }
            let building = site(&dwarf).filter(|&((x, y, z), _)| {
                dwarf.task == BUILD
                    && dwarf.working
                    && stands(slot).is_some_and(|(sx, sy, sz)| sz == z && near((sx, sy), (x, y)))
            });
            if let Some(((x, y, z), mark)) = building {
                // Setting a thing down or hanging it is soon done (D-498).
                let build_work = if [FIT_MARK, PIPE_MARK, PLOT_MARK].contains(&mark.kind) {
                    fit_work
                } else {
                    build_work
                };
                // What was done of it before, by whoever (D-288, D-520).
                let (left, taken) = take_up(&mut craft, (dwarf.aid, 0), &begun, now);
                lefts.extend(left);
                gone_on.extend(taken);
                begin(&mut craft, now);
                craft.progress = craft
                    .progress
                    .saturating_add(gifted(slot, roles::MASON, PACE));
                craft.needs = build_work.saturating_mul(PACE);
                // A workshop taken apart (D-296), its store emptied: its
                // blocks laid down where it stood, for the haulers to take
                // to the mason's.
                if mark.kind == APART_MARK {
                    let shop = reading.workshop.slots.iter().copied().find(|&shop| {
                        reading
                            .tile
                            .get(shop)
                            .map(Tile::read)
                            .is_some_and(|tile| (tile.x, tile.y, tile.z) == (x, y, z))
                            && reading
                                .workshop
                                .get(shop)
                                .is_some_and(|words| Workshop::read(words).number == mark.what)
                    });
                    // Once its store is emptied by the haulers (D-296).
                    if let Some(shop) = shop.filter(|&shop| {
                        craft.progress >= build_work.saturating_mul(PACE)
                            && links.inside(shop).is_empty()
                    }) {
                        finish(&mut craft, roles::MASON, now);
                        commands.push(PluginCommand::Despawn(entity(generations, shop)));
                        let blocks = prints
                            .get(&(SITE_MARK, mark.what))
                            .map_or(0, |print| print.blocks);
                        commands
                            .extend((blocks > 0).then(|| set_down(STONE_BLOCK, blocks, (x, y, z))));
                        // And its parts, given back (D-414): a kind that
                        // does not stack, each a thing of its own.
                        let site = Mark {
                            kind: SITE_MARK,
                            what: mark.what,
                        };
                        for (kind, count) in parts_for(&site, &prints) {
                            if catalogue.stacks(kind) {
                                commands.push(set_down(kind, count, (x, y, z)));
                            } else {
                                commands.extend((0..count).map(|_| set_down(kind, 1, (x, y, z))));
                            }
                        }
                    }
                    craft.write(value);
                    continue;
                }
                // A wall, a door, a bed or a floor taken apart (D-335):
                // its blocks laid down where it stood.
                if mark.kind == RAZE_MARK {
                    let here = |thing: &u32| {
                        reading
                            .tile
                            .get(*thing)
                            .map(Tile::read)
                            .is_some_and(|tile| (tile.x, tile.y, tile.z) == (x, y, z))
                    };
                    let built = match mark.what {
                        WALL_MARK => reading.wall.slots.iter().copied().find(here),
                        DOOR_MARK => reading.door.slots.iter().copied().find(here),
                        BED_MARK => reading.bed.slots.iter().copied().find(here),
                        // A plot where none belongs (D-653); what grows on it
                        // is left lying.
                        PLOT_MARK => reading.soil.slots.iter().copied().find(here),
                        _ => stacks
                            .slots
                            .iter()
                            .copied()
                            .filter(here)
                            .find(|&thing| catalogue.is(thing, content::kinds::STONE_FLOOR)),
                    };
                    if let Some(built) =
                        built.filter(|_| craft.progress >= build_work.saturating_mul(PACE))
                    {
                        finish(&mut craft, roles::MASON, now);
                        commands.push(PluginCommand::Despawn(entity(generations, built)));
                        let blocks = prints.get(&(mark.what, 0)).map_or(0, |print| print.blocks);
                        commands
                            .extend((blocks > 0).then(|| set_down(STONE_BLOCK, blocks, (x, y, z))));
                        // Its soil dug up again.
                        let plot = Mark {
                            kind: mark.what,
                            what: 0,
                        };
                        let soil = (mark.what == PLOT_MARK).then(|| parts_for(&plot, &prints));
                        commands.extend(
                            soil.into_iter()
                                .flatten()
                                .map(|(kind, count)| set_down(kind, count, (x, y, z))),
                        );
                    }
                    craft.write(value);
                    continue;
                }
                // Nobody on the site, nor another beside it, who might
                // step onto it as it is built and be walled in (D-197). One
                // come where it does what it does stays there: two masons
                // side by side, or one stood talking to the builder, are
                // not waited on for ever (D-426).
                let busy = |other: u32| {
                    dwarves
                        .get(other)
                        .map(Mind::read)
                        .is_some_and(|mind| mind.working)
                };
                // Only for what shuts someone in (D-496): a wall, a well, a
                // door; a workshop, a bed, a torch and a wall smoothed do
                // not, and whoever stands there stands there still. Before,
                // four stood at walls smoothed to the last stroke, waiting
                // for a fifth beside them to go. Nor does one asleep or dead
                // step anywhere.
                let shuts = [
                    WALL_MARK,
                    WELL_MARK,
                    DOOR_MARK,
                    CISTERN_MARK,
                    PUMP_MARK,
                    PIPE_MARK,
                    VALVE_MARK,
                    GRAVE_MARK,
                ]
                .contains(&mark.kind);
                // Whoever of the dead is to lie there (D-524), brought first.
                let laid = standing.iter().copied().find(|&(other, at)| {
                    mark.kind == GRAVE_MARK
                        && at == (x, y, z)
                        && dwarves.get(other).is_some()
                        && !living.lives(other)
                });
                let laid = laid.map(|(other, _)| other);
                let stays = |other: u32| {
                    busy(other)
                        || !living.lives(other)
                        || reading
                            .rest
                            .get(other)
                            .is_some_and(|words| Rest::read(words).asleep)
                };
                let clear = !shuts
                    || !standing.iter().any(|&(other, (sx, sy, sz))| {
                        sz == z
                            && (((sx, sy) == (x, y) && Some(other) != laid)
                                || (other != slot && near((sx, sy), (x, y)) && !stays(other)))
                    });
                // Nothing lying loose where a wall, a well, a door or a bed
                // is to stand: the builder clears it off first (D-348).
                let bare = ![
                    WALL_MARK,
                    WELL_MARK,
                    DOOR_MARK,
                    BED_MARK,
                    HOSPITAL_MARK,
                    COFFER_MARK,
                    CISTERN_MARK,
                    PUMP_MARK,
                    PIPE_MARK,
                    VALVE_MARK,
                ]
                .contains(&mark.kind)
                    || !stacks.slots.iter().any(|&thing| {
                        links.of(thing).is_some_and(|link| link.how == LOOSE)
                            && reading.door.get(thing).is_none()
                            && !catalogue.is(thing, content::kinds::STONE_FLOOR)
                            && reading
                                .tile
                                .get(thing)
                                .map(Tile::read)
                                .is_some_and(|tile| (tile.x, tile.y, tile.z) == (x, y, z))
                    });
                // Not built again where it already stands (D-369).
                let at_site = |thing: &u32| {
                    reading
                        .tile
                        .get(*thing)
                        .map(Tile::read)
                        .is_some_and(|tile| (tile.x, tile.y, tile.z) == (x, y, z))
                };
                let standing = match mark.kind {
                    WALL_MARK => reading.wall.slots.iter().any(at_site),
                    DOOR_MARK => reading.door.slots.iter().any(at_site),
                    BED_MARK | HOSPITAL_MARK => reading.bed.slots.iter().any(at_site),
                    TORCH_MARK => reading.torch.slots.iter().any(at_site),
                    COFFER_MARK => reading.coffer.slots.iter().any(at_site),
                    DRAIN_MARK => reading.drain.slots.iter().any(at_site),
                    PIPE_MARK => reading.pipe.slots.iter().any(at_site),
                    VALVE_MARK => reading.valve.slots.iter().any(at_site),
                    PLOT_MARK => reading.soil.slots.iter().any(at_site),
                    // Rock smoothed is smoothed no smoother (D-465).
                    SMOOTH_MARK => stacks.slots.iter().any(|thing| {
                        at_site(thing) && catalogue.is(*thing, content::kinds::SMOOTHED_WALL)
                    }),
                    _ => false,
                };
                // Where nothing else stands, nor anything but its own mark
                // holds (D-405): a workshop built on its site once, not
                // again before the plan rubs the mark out.
                let fixture = match mark.kind {
                    SITE_MARK => Some(colony_core::space::Fixture::Workshop),
                    BED_MARK => Some(colony_core::space::Fixture::Bed),
                    WELL_MARK => Some(colony_core::space::Fixture::Pool),
                    DOOR_MARK => Some(colony_core::space::Fixture::Door),
                    WALL_MARK => Some(colony_core::space::Fixture::Wall),
                    TORCH_MARK => Some(colony_core::space::Fixture::Torch),
                    HOSPITAL_MARK => Some(colony_core::space::Fixture::Bed),
                    COFFER_MARK => Some(colony_core::space::Fixture::Coffer),
                    CISTERN_MARK | PUMP_MARK | PIPE_MARK | VALVE_MARK => {
                        Some(colony_core::space::Fixture::Pool)
                    }
                    FIT_MARK => fitting_of(mark.what)
                        .filter(|&fitting| !fittings::lies_flat(fitting))
                        .map(|_| colony_core::space::Fixture::Fitting),
                    _ => None,
                };
                let fits = fixture
                    .is_none_or(|fixture| space.fits(fixture, (x, y, z), Some(dwarf.aid.slot)));
                let clear = clear && bare && !standing && fits;
                // The cairn is raised once the funeral is over (D-533).
                let over = |body: u32| {
                    let dead = reading.dead.get(body).map(Dead::read);
                    dead.is_some_and(|dead| {
                        dead.wake > 0 && !colony_core::mourn::funeral(&dead, now, wake_lasts)
                    })
                };
                let clear = clear && (mark.kind != GRAVE_MARK || laid.is_some_and(over));
                let bed = mark.kind == BED_MARK;
                let takes = blocks_for(&mark, &prints);
                // None at all, for a bench built rough of what the cave
                // gives (D-414).
                let blocks = if takes == 0 {
                    Some(None)
                } else {
                    supply(&links, stacks, containers, slot, STONE_BLOCK, takes).map(Some)
                };
                // A workshop's parts, lying beside its site, as many as its
                // blueprint says, or it waits (D-414): each stack taken, what
                // is left of the last set down where it lay.
                let beside: Vec<(u32, u32, u32, Spot)> = stacks
                    .slots
                    .iter()
                    .copied()
                    .filter(|&thing| links.of(thing).is_some_and(|link| link.how == LOOSE))
                    .filter(|&thing| to_use(thing))
                    // A dwarf's own chair is not the colony's to set out, nor
                    // a chest with something in it.
                    .filter(|&thing| {
                        mark.kind != FIT_MARK
                            || (reading.owner.get(thing).is_none()
                                && links.inside(thing).is_empty())
                    })
                    .filter_map(|thing| {
                        let tile = Tile::read(reading.tile.get(thing)?);
                        let stack = Stack::read(stacks.get(thing)?);
                        (tile.z == z && tile.x.abs_diff(x).max(tile.y.abs_diff(y)) <= site_reach)
                            .then_some((thing, stack.kind, stack.count, (tile.x, tile.y, tile.z)))
                    })
                    .collect();
                let mut used_parts: Vec<PluginCommand> = Vec::new();
                let parts_lie = parts_for(&mark, &prints).into_iter().all(|(kind, count)| {
                    let mut wanted = count;
                    for &(thing, _, held, at) in beside.iter().filter(|&&(_, of, ..)| of == kind) {
                        if wanted == 0 {
                            break;
                        }
                        used_parts.push(PluginCommand::Despawn(entity(generations, thing)));
                        // What water it held spills where it lay (D-495): a
                        // cask half full built in, its water was gone, and
                        // the world stood still at the loss.
                        let water = reading.water.get(thing).map(Water::read);
                        let water = water.map_or(0, |water| water.amount);
                        used_parts.extend((water > 0).then(|| spilt(at, water)));
                        let left = held.saturating_sub(wanted);
                        wanted = wanted.saturating_sub(held);
                        used_parts.extend((left > 0).then(|| set_down(kind, left, at)));
                    }
                    wanted == 0
                });
                if let Some(found) = blocks.filter(|_| {
                    clear && parts_lie && craft.progress >= build_work.saturating_mul(PACE)
                }) {
                    commands.append(&mut used_parts);
                    finish(&mut craft, roles::MASON, now);
                    if let Some(fixture) = fixture {
                        space.claim(fixture, (x, y, z), slot, Some(dwarf.aid.slot));
                    }
                    if let Some((pack, thing, held)) = found {
                        commands.push(PluginCommand::Despawn(entity(generations, thing)));
                        let left = held.saturating_sub(takes);
                        // What is over back in its pack, or, held, laid down
                        // where it stands.
                        let over = if containers.get(pack).is_some() {
                            Some(made(STONE_BLOCK, left, pack, 0, 0))
                        } else {
                            stands(slot).map(|at| set_down(STONE_BLOCK, left, at))
                        };
                        commands.extend(over.filter(|_| left > 0));
                    }
                    // A bed, a well, a door, or a workshop with its store.
                    let what = if bed {
                        vec![
                            (CraftWrites::bed, Bed::default().to_words()),
                            (CraftWrites::offer, offer(places::BEDS)),
                        ]
                    } else if let Some(well) = prints
                        .get(&(mark.kind, mark.what))
                        .filter(|_| mark.kind == WELL_MARK)
                    {
                        // Empty, over a shaft as empty (D-503), that it
                        // raises what is led there out of.
                        let below = Tile {
                            x,
                            y,
                            z: z.saturating_add(1),
                        };
                        let position = Position {
                            z: below.z,
                            ..Position::at(x, y)
                        };
                        let dry = Water {
                            amount: 0,
                            most: well.water,
                        };
                        commands.push(PluginCommand::Spawn(vec![
                            (CraftWrites::basin, Basin::default().to_words()),
                            (CraftWrites::water, dry.to_words()),
                            (CraftWrites::tile, below.to_words()),
                            (CraftWrites::position, position.to_words()),
                        ]));
                        vec![
                            // Its water drawn clean (D-322), a draught's
                            // price tagged on it at first what water is
                            // worth, and a box for the coins (D-326).
                            (
                                CraftWrites::pool,
                                Pool {
                                    clean: true,
                                    price: water_worth,
                                }
                                .to_words(),
                            ),
                            (
                                CraftWrites::container,
                                Container {
                                    capacity: WELL_BOX,
                                    items: false,
                                }
                                .to_words(),
                            ),
                            (CraftWrites::offer, offer(places::POOLS)),
                            (
                                CraftWrites::water,
                                Water {
                                    amount: 0,
                                    most: well.water,
                                }
                                .to_words(),
                            ),
                            (CraftWrites::lift, Lift { rate: well.seep }.to_words()),
                            (CraftWrites::solid, Solid::default().to_words()),
                        ]
                    } else if mark.kind == CISTERN_MARK {
                        // Dry, a basin that water runs into (D-497), drunk
                        // from as a pool of nature's is.
                        vec![
                            (CraftWrites::pool, Pool::default().to_words()),
                            (CraftWrites::basin, Basin::default().to_words()),
                            (CraftWrites::offer, offer(places::POOLS)),
                            (
                                CraftWrites::water,
                                Water {
                                    amount: 0,
                                    most: prints.get(&(mark.kind, 0)).map_or(0, |cut| cut.water),
                                }
                                .to_words(),
                            ),
                            (CraftWrites::solid, Solid::default().to_words()),
                        ]
                    } else if mark.kind == FIT_MARK {
                        // The thing brought, put there to stay (D-498); a
                        // chest with room in it, as made.
                        let put = Fitted {
                            fitting: fitting_of(mark.what).unwrap_or(u32::MAX),
                            kind: mark.what,
                            x,
                            y,
                            z,
                        };
                        let stack = Stack {
                            kind: mark.what,
                            count: 1,
                        };
                        let holds = catalogue
                            .entity(mark.what)
                            .and_then(|kind| reading.holds.get(kind))
                            .map(|words| Container {
                                capacity: Holds::read(words).capacity,
                                items: false,
                            });
                        [
                            (CraftWrites::fitted, put.to_words()),
                            (CraftWrites::stack, stack.to_words()),
                            (CraftWrites::attached, Attached::default().to_words()),
                        ]
                        .into_iter()
                        .chain(holds.map(|room| (CraftWrites::container, room.to_words())))
                        .collect()
                    } else if mark.kind == PLOT_MARK {
                        // Fertile soil laid out and sown (D-504, D-511): the
                        // crop comes up of itself, and again once picked.
                        let soil = Soil { crop: mark.what };
                        vec![(CraftWrites::soil, soil.to_words())]
                    } else if mark.kind == PIPE_MARK {
                        // Set on the floor, and in the way (D-503, D-510).
                        vec![
                            (CraftWrites::pipe, Pipe::default().to_words()),
                            (CraftWrites::solid, Solid::default().to_words()),
                        ]
                    } else if mark.kind == VALVE_MARK {
                        let print = prints.get(&(mark.kind, 0));
                        let valve = Valve {
                            keep: print.map_or(0, |print| print.water),
                            rate: print.map_or(0, |print| print.seep),
                            open: false,
                        };
                        vec![
                            (CraftWrites::valve, valve.to_words()),
                            (CraftWrites::solid, Solid::default().to_words()),
                        ]
                    } else if mark.kind == PUMP_MARK {
                        // Its barrel empty, till somebody works it (D-503).
                        let print = prints.get(&(mark.kind, 0));
                        let barrel = Water {
                            amount: 0,
                            most: print.map_or(0, |print| print.water),
                        };
                        let rate = print.map_or(0, |print| print.seep);
                        vec![
                            (CraftWrites::pump, Pump { rate }.to_words()),
                            (CraftWrites::water, barrel.to_words()),
                            (CraftWrites::drink, Drink::default().to_words()),
                            (CraftWrites::solid, Solid::default().to_words()),
                        ]
                    } else if mark.kind == GRAVE_MARK {
                        // A cairn over it (D-524), and it at rest.
                        let of = laid.map_or(Entity::NONE, |body| entity(generations, body));
                        commands.push(PluginCommand::Insert {
                            entity: of,
                            write: CraftWrites::buried,
                            value: Buried::default().to_words(),
                        });
                        // And told of (D-541).
                        let when = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
                        let told = note(of, chronicle::LAID_TO_REST, Entity::NONE, when, 0);
                        commands.push(PluginCommand::Spawn(vec![(
                            CraftWrites::note,
                            told.to_words(),
                        )]));
                        vec![
                            (CraftWrites::grave, Grave { of }.to_words()),
                            (CraftWrites::solid, Solid::default().to_words()),
                        ]
                    } else if mark.kind == DRAIN_MARK {
                        // Bored through the pool's bed (D-497).
                        vec![(CraftWrites::drain, Drain::default().to_words())]
                    } else if mark.kind == WALL_MARK {
                        // Solid, a room's wall (D-172).
                        vec![
                            (CraftWrites::wall, Wall::default().to_words()),
                            (CraftWrites::solid, Solid::default().to_words()),
                            (
                                CraftWrites::stack,
                                Stack {
                                    kind: content::kinds::STONE_WALL,
                                    count: 1,
                                }
                                .to_words(),
                            ),
                            (CraftWrites::attached, Attached::default().to_words()),
                        ]
                    } else if mark.kind == SMOOTH_MARK {
                        // The rock dressed smooth where it stands (D-465):
                        // what it is seen as, lying on it.
                        vec![
                            (
                                CraftWrites::stack,
                                Stack {
                                    kind: content::kinds::SMOOTHED_WALL,
                                    count: 1,
                                }
                                .to_words(),
                            ),
                            (CraftWrites::attached, Attached::default().to_words()),
                        ]
                    } else if mark.kind == FLOOR_MARK {
                        // A slab of stone, lying where it was laid, to walk
                        // on (D-333).
                        vec![
                            (
                                CraftWrites::stack,
                                Stack {
                                    kind: content::kinds::STONE_FLOOR,
                                    count: 1,
                                }
                                .to_words(),
                            ),
                            (CraftWrites::attached, Attached::default().to_words()),
                        ]
                    } else if mark.kind == HOSPITAL_MARK {
                        // A bed for the badly wounded, with room for its
                        // stock of bandages and splints (D-428).
                        vec![
                            (CraftWrites::bed, Bed::default().to_words()),
                            (CraftWrites::hospital, Hospital::default().to_words()),
                            (
                                CraftWrites::container,
                                Container {
                                    capacity: HOSPITAL_STOCK_ROOM,
                                    items: false,
                                }
                                .to_words(),
                            ),
                            (CraftWrites::offer, offer(places::HOSPITAL_BEDS)),
                        ]
                    } else if mark.kind == COFFER_MARK {
                        // Another coffer of the colony's (D-459), of stone
                        // as the first: dues go in through its slot, and
                        // its paymaster, with the key the colony cuts for
                        // it, pays out of it.
                        vec![
                            // The colony's own, if it is the first (D-521).
                            (
                                CraftWrites::coffer,
                                Coffer {
                                    branch: !reading.coffer.slots.is_empty(),
                                }
                                .to_words(),
                            ),
                            (
                                CraftWrites::stack,
                                Stack {
                                    kind: content::kinds::STONE_COFFER,
                                    count: 1,
                                }
                                .to_words(),
                            ),
                            (CraftWrites::attached, Attached::default().to_words()),
                            (
                                CraftWrites::container,
                                Container {
                                    capacity: COFFER_ROOM,
                                    items: false,
                                }
                                .to_words(),
                            ),
                            (
                                CraftWrites::lock,
                                Lock {
                                    slot: true,
                                    ..Lock::default()
                                }
                                .to_words(),
                            ),
                            (CraftWrites::offer, offer(places::COFFER)),
                        ]
                    } else if mark.kind == TORCH_MARK {
                        // A torch, lit, lighting what is about it (D-427).
                        // Full, with room for two loads of fuel, which the
                        // haulers bring (D-428). No dwarf refills its lamp
                        // at it (D-457).
                        vec![
                            (CraftWrites::torch, Torch::default().to_words()),
                            (
                                CraftWrites::light,
                                Light {
                                    radius: torch_light,
                                    fuel: torch_fuel,
                                    most: torch_fuel,
                                }
                                .to_words(),
                            ),
                            (
                                CraftWrites::container,
                                Container {
                                    capacity: TORCH_FUEL_ROOM,
                                    items: false,
                                }
                                .to_words(),
                            ),
                        ]
                    } else if mark.kind == DOOR_MARK {
                        // Of stone, lying where it was built, to walk
                        // through (D-168).
                        vec![
                            (CraftWrites::door, Door::default().to_words()),
                            (
                                CraftWrites::stack,
                                Stack {
                                    kind: content::kinds::STONE_DOOR,
                                    count: 1,
                                }
                                .to_words(),
                            ),
                            (CraftWrites::attached, Attached::default().to_words()),
                        ]
                    } else {
                        // Three by three, and walked through: its worker
                        // stands at its middle, its site (D-292).
                        vec![
                            (
                                CraftWrites::workshop,
                                Workshop { number: mark.what }.to_words(),
                            ),
                            (CraftWrites::container, held_as.to_words()),
                        ]
                    };
                    let at = [
                        (CraftWrites::tile, Tile { x, y, z }.to_words()),
                        (
                            CraftWrites::position,
                            Position {
                                z,
                                ..Position::at(x, y)
                            }
                            .to_words(),
                        ),
                    ];
                    commands.push(PluginCommand::Spawn(what.into_iter().chain(at).collect()));
                    // A workshop built is noted (D-146).
                    if mark.kind == SITE_MARK {
                        let when = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
                        let amount = i32::try_from(mark.what).unwrap_or(i32::MAX);
                        let built = note(
                            entity(generations, slot),
                            chronicle::BUILT,
                            Entity::NONE,
                            when,
                            amount,
                        );
                        commands.push(PluginCommand::Spawn(vec![(
                            CraftWrites::note,
                            built.to_words(),
                        )]));
                    }
                }
                craft.write(value);
                continue;
            }
            // Felling (D-153): beside the grown tree it chose, at the pace of
            // the best axe it carries; felled, the tree leaves the logs its
            // kind is felled for where it stood (D-158).
            let tree_at = |tree: u32| {
                let tree_of = Tree::read(reading.tree.get(tree)?);
                let timber = reading
                    .timber
                    .get(catalogue.entity(tree_of.kind)?)
                    .map(Timber::read)?;
                let tile = Tile::read(reading.tile.get(tree)?);
                (tree_of.stage >= grove::GROWN).then_some(((tile.x, tile.y, tile.z), timber))
            };
            let felling = tree_at(dwarf.aid.slot).filter(|&((x, y, z), _)| {
                dwarf.task == CHOP
                    && dwarf.working
                    && !felled.contains(&dwarf.aid.slot)
                    && stands(slot).is_some_and(|(sx, sy, sz)| sz == z && near((sx, sy), (x, y)))
            });
            let recipe = recipe_of(dwarf.make).filter(|_| dwarf.working && dwarf.task == CRAFT);
            if let Some((at, timber)) = felling {
                let (left, taken) = take_up(&mut craft, (dwarf.aid, 0), &begun, now);
                lefts.extend(left);
                gone_on.extend(taken);
                begin(&mut craft, now);
                let pace = tool_pace(&links, &catalogue, reading.tool, slot, FELLING);
                craft.progress =
                    craft
                        .progress
                        .saturating_add(gifted(slot, roles::WOODCUTTER, pace));
                craft.needs = timber.work.saturating_mul(PACE);
                if craft.progress >= timber.work.saturating_mul(PACE) {
                    finish(&mut craft, roles::WOODCUTTER, now);
                    felled.insert(dwarf.aid.slot);
                    commands.push(PluginCommand::Despawn(dwarf.aid));
                    commands.push(set_down(timber.log, timber.logs, at));
                }
                craft.write(value);
                continue;
            }
            let Some(recipe) = recipe else {
                craft.write(value);
                continue;
            };
            // At the pace of the best tool it carries for the workshop
            // (D-137), as its nature has it at the recipe's trade (D-162).
            let pace = gifted(
                slot,
                recipe.role,
                tool_pace(&links, &catalogue, reading.tool, slot, recipe.at),
            );
            let store = workshop_of(recipe.at, stands(slot));
            // The fuller its store, the slower a workshop is worked (D-413),
            // with no end (D-418): at `full_pace` hundredths with its inputs
            // full and as many of what it makes as crowd it, and slower
            // again as more lie there, never stopping. Before, its outputs
            // full, it was worked at no more.
            let (inputs, outputs) = store.map_or((0, 0), held);
            let pace = paced_by_store(pace, (inputs, outputs), (store_in, store_out, full_pace));
            let bench = store.map_or(Entity::NONE, |store| entity(generations, store));
            let (left, taken) = take_up(&mut craft, (bench, recipe.number), &begun, now);
            lefts.extend(left);
            gone_on.extend(taken);
            begin(&mut craft, now);
            craft.progress = craft.progress.saturating_add(pace);
            craft.needs = recipe.work.saturating_mul(PACE);
            // The makings from its pack, or else the workshop's store (D-128);
            // a thing to mend, from what it carries (D-142).
            // Of a kind, as many stacks as make up the count, its packs'
            // first (D-145).
            let packs: Vec<u32> = links
                .worn(slot)
                .into_iter()
                .filter(|&pack| containers.get(pack).is_some())
                .collect();
            let inputs: Vec<Option<Vec<(u32, u32, u32)>>> = makings(&recipe)
                .into_iter()
                .enumerate()
                .map(|(at, (kind, count))| {
                    if recipe.mends && at == 0 {
                        return to_mend(&links, &catalogue, &worn, slot, kind).map(|one| vec![one]);
                    }
                    if recipe.apart && at == 0 && !catalogue.stacks(kind) {
                        let places = (packs.as_slice(), store);
                        return to_take_apart(
                            &links,
                            &catalogue,
                            &worn,
                            reading.tool,
                            slot,
                            places,
                            kind,
                        )
                        .map(|one| vec![one]);
                    }
                    gather(&links, stacks, &packs, kind, count).or_else(|| {
                        store.and_then(|store| gather(&links, stacks, &[store], kind, count))
                    })
                })
                .collect();
            let ready = inputs
                .iter()
                .flatten()
                .flatten()
                .all(|&(_, thing, _)| settled(thing) && still(thing))
                && (!recipe.apart || stands(slot).is_some());
            if craft.progress >= recipe.work.saturating_mul(PACE) && ready {
                finish(&mut craft, recipe.role, now);
                let pack = links
                    .worn(slot)
                    .into_iter()
                    .find(|&pack| containers.get(pack).is_some() && catalogue.is_pack(pack));
                // Its pack with a place free for what it makes, or a stack
                // of its kind there to join, of a kind that stacks
                // (D-279).
                let pack_with_room = pack.filter(|&pack| {
                    let inside = links.inside(pack);
                    let capacity = containers
                        .get(pack)
                        .map_or(0, |words| colony_core::Container::read(words).capacity);
                    u32::try_from(inside.len()).unwrap_or(u32::MAX) < capacity
                        || (catalogue.stacks(recipe.makes)
                            && inside.iter().any(|&item| catalogue.is(item, recipe.makes)))
                });
                let found: Option<Vec<Vec<(u32, u32, u32)>>> = inputs.into_iter().collect();
                if let Some(found) = found {
                    // The food it is made of keeps its energy (D-79), and
                    // the water it holds (D-153).
                    let mut energy = 0_u32;
                    let mut water = 0_u32;
                    // How worn each thing it takes is, if it wears (D-163).
                    let mut worn_in: Vec<(u32, u32)> = Vec::new();
                    for (stacks_of, (kind, count)) in found.into_iter().zip(makings(&recipe)) {
                        let mut wanted = count;
                        for (from, thing, held) in stacks_of {
                            worn_in.extend(worn.of(&catalogue, thing));
                            commands.push(PluginCommand::Despawn(entity(generations, thing)));
                            let left = held.saturating_sub(wanted);
                            wanted = wanted.saturating_sub(held);
                            commands.extend((left > 0).then(|| made(kind, left, from, 0, 0)));
                            water = water.saturating_add(
                                reading
                                    .water
                                    .get(thing)
                                    .map_or(0, |words| Water::read(words).amount),
                            );
                            energy = energy.saturating_add(
                                energies
                                    .get(thing)
                                    .map_or(0, |words| Energy::read(words).amount),
                            );
                        }
                    }
                    // Coins minted go into the colony's coffer (D-172): its
                    // first, the treasury's own, not one built since
                    // (D-459).
                    let coffer = reading.coffer.slots.iter().copied().find(|&coffer| {
                        reading
                            .coffer
                            .get(coffer)
                            .is_some_and(|words| !Coffer::read(words).branch)
                    });
                    let into = if recipe.makes == COIN {
                        coffer.or(store)
                    } else if recipe.keeps && !site_awaits.contains(&recipe.makes) {
                        pack_with_room.or(store)
                    } else {
                        store
                    };
                    let yields = recipe.yields.max(1);
                    let decor = catalogue
                        .entity(recipe.makes)
                        .is_some_and(|kind| reading.decor.get(kind).is_some());
                    // The life of a kind, if it wears; a part's, if it does
                    // not stack, so that each is worn alone (D-163).
                    let life =
                        |kind: u32| worn.wears(&catalogue, kind).map(|wears| wears.lasts.max(1));
                    if recipe.apart {
                        // Its parts and leftovers, where it works (D-163).
                        let was = worn_in.first().copied();
                        let lay = |kind, count, used| {
                            stands(slot).map(|at| worn_as(set_down(kind, count, at), used))
                        };
                        for (kind, count) in apart::gives(&recipe) {
                            match life(kind).filter(|_| !catalogue.stacks(kind)) {
                                Some(lasts) => commands.extend(
                                    (0..count)
                                        .filter_map(|_| apart::part_wear(was, recipe.wears, lasts))
                                        .filter_map(|used| lay(kind, 1, used)),
                                ),
                                None => commands.extend(lay(kind, count, 0)),
                            }
                        }
                        // The water it held spills where it works (D-216).
                        let spill = stands(slot).filter(|_| water > 0);
                        commands.extend(spill.map(|at| spilt(at, water)));
                    } else {
                        // As worn as the most worn of what it takes, a thing
                        // mended as new (D-163).
                        let used = life(recipe.makes)
                            .filter(|_| !recipe.mends)
                            .map_or(0, |lasts| apart::made_wear(worn_in, lasts));
                        // Kept, with no room in its pack, it is set down
                        // where it stands, its own still (D-279): a thing
                        // that holds no energy nor water, which a thing set
                        // down does not carry.
                        let bed = catalogue
                            .entity(recipe.makes)
                            .is_some_and(|kind| reading.bed.get(kind).is_some());
                        let no_room = pack.is_some() && pack_with_room.is_none();
                        let set_aside = recipe.keeps
                            && no_room
                            && recipe.makes != COIN
                            && energy == 0
                            && water == 0;
                        match stands(slot).filter(|_| decor || set_aside) {
                            Some(at) => {
                                let mine = (set_aside
                                    && for_itself(&recipe, bed, catalogue.stacks(recipe.makes)))
                                .then(|| entity(generations, slot));
                                let thing = set_down(recipe.makes, yields, at);
                                commands.push(worn_as(owned_by(thing, mine), used));
                            }
                            None => commands.extend(into.map(|into| {
                                // What it makes for itself into its pack is
                                // its own (D-164).
                                let stacks = catalogue.stacks(recipe.makes);
                                let mine = (Some(into) == pack && for_itself(&recipe, bed, stacks))
                                    .then(|| entity(generations, slot));
                                let thing = made(recipe.makes, yields, into, energy, water);
                                worn_as(owned_by(thing, mine), used)
                            })),
                        }
                    }
                    // Food made into what is no food leaves its energy in
                    // mash, which rots back into the earth (D-79, D-145).
                    let kept = catalogue.food(recipe.makes).is_some() && !decor;
                    let mash = store.or(pack).filter(|_| energy > 0 && !kept);
                    commands.extend(mash.map(|into| {
                        PluginCommand::Spawn(vec![
                            (
                                CraftWrites::stack,
                                Stack {
                                    kind: MASH,
                                    count: 1,
                                }
                                .to_words(),
                            ),
                            (
                                CraftWrites::attached,
                                Attached {
                                    to: entity(generations, into),
                                    how: INSIDE,
                                }
                                .to_words(),
                            ),
                            (CraftWrites::tile, Tile::default().to_words()),
                            (CraftWrites::position, Position::hidden().to_words()),
                            (
                                CraftWrites::energy,
                                Energy {
                                    amount: energy,
                                    most: energy,
                                }
                                .to_words(),
                            ),
                        ])
                    }));
                }
            }
            craft.write(value);
        }
        commands.extend(
            gone_on
                .into_iter()
                .map(|slot| PluginCommand::Despawn(entity(generations, slot))),
        );
        commands.extend(
            lefts
                .into_iter()
                .filter(|left| alive(generations, left.at))
                .map(|left| PluginCommand::Spawn(vec![(CraftWrites::begun, left.to_words())])),
        );
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

/// The `craft` system.
pub const CRAFT_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("craft"),
    reads: FfiSlice::new(&CraftReads::NAMES),
    writes: FfiSlice::new(&CraftWrites::NAMES),
    spawns: FfiSlice::new(&CraftWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Craft>,
};
/// This crate's systems as a plugin, for its tests.
/// A puddle of `water` spilt at `at` (D-216).
fn spilt((x, y, z): (i32, i32, i32), water: u32) -> PluginCommand {
    let held = Water {
        amount: water,
        most: 0,
    };
    let at = Position {
        z,
        ..Position::at(x, y)
    };
    PluginCommand::Spawn(vec![
        (CraftWrites::puddle, Puddle::default().to_words()),
        (CraftWrites::water, held.to_words()),
        (CraftWrites::tile, Tile { x, y, z }.to_words()),
        (CraftWrites::position, at.to_words()),
    ])
}

#[cfg(test)]
fn descriptor() -> &'static antwika_abi::descriptor::PluginDescriptor {
    use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SystemEntry};
    static SYSTEMS: [SystemEntry; 1] = [CRAFT_SYSTEM];
    static DESCRIPTOR: PluginDescriptor = PluginDescriptor {
        abi_version: antwika_abi::ABI_VERSION,
        name: FfiStr::new("game_colony"),
        version: FfiStr::new(env!("CARGO_PKG_VERSION")),
        schemas: FfiSlice::new(&colony_core::SCHEMAS),
        systems: FfiSlice::new(&SYSTEMS),
    };
    &DESCRIPTOR
}

#[cfg(test)]
#[allow(clippy::as_conversions)]
mod tests {
    use super::*;
    use antwika_domain::command::Command;
    use antwika_host_static::load_alone;
    use antwika_test_kit::{column, despawned, run_system};
    #[allow(unused_imports)]
    use colony_core::craft::*;
    use common_components::hold::WORN;

    #[test]
    fn a_thing_on_what_is_built_goes_to_the_nearest_tile_that_takes_it() {
        // A workshop's bay about (5, 5): the first ring is taken, the
        // second is open but for its first tiles (D-419).
        let bay = |(x, y, _): Spot| x.abs_diff(5) <= 1 && y.abs_diff(5) <= 1;
        let fits = |spot: Spot| !bay(spot) && spot != (3, 3, 0);
        assert_eq!(aside((5, 5, 0), &fits, 3), Some((4, 3, 0)));
        // Nothing within reach: none.
        assert_eq!(aside((5, 5, 0), &|_| false, 3), None);
        // Nor past its reach.
        assert_eq!(aside((5, 5, 0), &fits, 1), None);
    }

    #[test]
    fn a_fuller_store_slows_its_workshop_without_end() {
        let settings = (25, 10, 50);
        let at = |inputs, outputs| paced_by_store(100, (inputs, outputs), settings);
        // Empty, at its pace; its inputs full and its outputs crowding it,
        // at half; past that, slower still, never stopped (D-418).
        assert_eq!(at(0, 0), 100);
        assert_eq!(at(25, 10), 50);
        assert!(at(25, 20) < at(25, 10));
        assert!(at(25, 10_000) >= 1);
        // Halfway to crowded, three quarters, as before (D-413); twice
        // crowded, a quarter.
        assert_eq!(at(10, 7), 76);
        assert_eq!(at(25, 45), 25);
        // Inputs past their space weigh no more than it.
        assert_eq!(at(40, 10), 50);
        // So slow a pace stays at least one.
        assert_eq!(paced_by_store(1, (25, 10), settings), 1);
    }

    /// Recipe 0, at workshop 1: two ore into a thing of kind 11, a tick's
    /// work, kept if `keeps`, else stored.
    fn recipe(keeps: bool) -> Recipe {
        Recipe {
            number: 0,
            at: 1,
            takes: ORE,
            count: 2,
            takes2: 0,
            count2: 0,
            takes3: 0,
            count3: 0,
            makes: 11,
            yields: 1,
            work: 1,
            keeps,
            most: 0,
            role: 0,
            mends: false,
            ..Recipe::default()
        }
    }

    /// Dwarf 0 at the crafting of `recipe` if `working`, so far along,
    /// with `ore` ore, 21, in the pack it wears, 20; workshop 1 is 9.
    /// Its progress after a tick, the ore it took, and what it made,
    /// with where it put it.
    fn craft(
        working: bool,
        recipe: Recipe,
        progress: u32,
        ore: u32,
    ) -> (u32, Vec<u32>, Vec<(Stack, u32)>) {
        let stack = Stack {
            kind: ORE,
            count: ore,
        };
        let (progress, taken, spawned) = play(working, recipe, progress, stack, 0);
        let made = spawned
            .iter()
            .map(|parts| {
                (
                    Stack::read(&parts[0].1),
                    Attached::read(&parts[1].1).to.slot,
                )
            })
            .collect();
        (progress, taken, made)
    }

    /// The kind 11 as food, at slot 35: a thing of it holds at most
    /// 1,200, and grows by 6 a tick.
    const FOOD: Edible = Edible {
        energy: 1200,
        grow: 6,
    };

    /// A thing spawned: its components, each by column.
    type Spawned = Vec<(u32, Vec<u32>)>;

    /// As [`craft`], with `stack` in the pack holding `energy`, and what
    /// it spawned.
    fn play(
        working: bool,
        recipe: Recipe,
        progress: u32,
        stack: Stack,
        energy: u32,
    ) -> (u32, Vec<u32>, Vec<Spawned>) {
        play_in(working, recipe, progress, stack, energy, 20)
    }

    /// As [`play`], with `stack` in `container`: the pack, 20, or the
    /// workshop's store, 9.
    fn play_in(
        working: bool,
        recipe: Recipe,
        progress: u32,
        stack: Stack,
        energy: u32,
        container: u32,
    ) -> (u32, Vec<u32>, Vec<Spawned>) {
        let scene = Scene {
            stacks: vec![(21, stack, container)],
            ..Scene::default()
        };
        run(working, recipe, progress, energy, &scene)
    }

    /// What a dwarf crafts among: things, each its slot, stack and the
    /// container it is in; kinds besides food, each with its tool or
    /// decor; and where the dwarf stands, if it walks.
    #[derive(Default)]
    struct Scene {
        stacks: Vec<(u32, Stack, u32)>,
        kinds: Vec<(u32, Kind)>,
        tools: Vec<(u32, Tool)>,
        decor: Vec<(u32, Decor)>,
        standing: Option<(i32, i32)>,
        /// The water the thing in slot 21 holds, and the kind 11's
        /// draught, if any (D-153).
        water: Option<u32>,
        draught: Option<u32>,
        /// What the kind 11's entity, 35, holds, if anything (D-167).
        holds: Option<Holds>,
    }

    /// Dwarf 0 at the crafting of `recipe` if `working`, so far along,
    /// in `scene`, the thing in slot 21 holding `energy`; workshop 1 is
    /// 9, the pack it wears 20.
    fn run(
        working: bool,
        recipe: Recipe,
        progress: u32,
        energy: u32,
        scene: &Scene,
    ) -> (u32, Vec<u32>, Vec<Spawned>) {
        let (crafting, taken, made) = run_crafting(working, recipe, progress, energy, scene);
        (crafting.progress, taken, made)
    }

    /// As [`run`], with all the dwarf's Crafting after.
    fn run_crafting(
        working: bool,
        recipe: Recipe,
        progress: u32,
        energy: u32,
        scene: &Scene,
    ) -> (Crafting, Vec<u32>, Vec<Spawned>) {
        let system = load_alone(crate::descriptor)
            .unwrap()
            .systems
            .into_iter()
            .find(|system| system.descriptor().name == "craft")
            .unwrap();
        let dwarf = Mind {
            task: CRAFT,
            working,
            make: recipe.number,
            ..Mind::default()
        };
        let link = |to, how| Attached {
            to: Entity::new(to, 0),
            how,
        };
        let full = Energy {
            amount: energy,
            most: 800,
        };
        let food = Kind {
            number: 11,
            weight: 100,
            stacks: false,
            hands: 1,
        };
        let set = |size: usize, mut values: Vec<(u32, Vec<u32>)>| {
            values.sort_by_key(|(slot, _)| *slot);
            let refs: Vec<(u32, &[u32])> = values
                .iter()
                .map(|(slot, words)| (*slot, words.as_slice()))
                .collect();
            column(size as u32, &refs)
        };
        let mut attached = vec![(20, link(0, WORN).to_words())];
        attached.extend(
            scene
                .stacks
                .iter()
                .map(|&(slot, _, into)| (slot, link(into, INSIDE).to_words())),
        );
        let mut kinds = vec![(35, food.to_words())];
        kinds.extend(
            scene
                .kinds
                .iter()
                .map(|(slot, kind)| (*slot, kind.to_words())),
        );
        let reads = [
            column(Mind::WORDS as u32, &[(0, &dwarf.to_words())]),
            column(Recipe::WORDS as u32, &[(30, &recipe.to_words())]),
            column(
                Workshop::WORDS as u32,
                &[(9, &Workshop { number: 1 }.to_words())],
            ),
            set(Attached::WORDS, attached),
            set(
                Stack::WORDS,
                scene
                    .stacks
                    .iter()
                    .map(|(slot, stack, _)| (*slot, stack.to_words()))
                    .collect(),
            ),
            column(
                Container::WORDS as u32,
                &[(
                    20,
                    &Container {
                        capacity: 6,
                        items: false,
                    }
                    .to_words(),
                )],
            ),
            column(Kept::WORDS as u32, &[]),
            set(Kind::WORDS, kinds),
            column(Edible::WORDS as u32, &[(35, &FOOD.to_words())]),
            column(Digs::WORDS as u32, &[]),
            // Food holds energy; ore none.
            if energy > 0 {
                column(Energy::WORDS as u32, &[(21, &full.to_words())])
            } else {
                column(Energy::WORDS as u32, &[])
            },
            column(Rots::WORDS as u32, &[]),
            column(Grow::WORDS as u32, &[(21, &Grow { rate: 4 }.to_words())]),
            column(Mark::WORDS as u32, &[]),
            column(Tile::WORDS as u32, &[]),
            set(
                Walker::WORDS,
                scene
                    .standing
                    .iter()
                    .map(|&(x, y)| {
                        (
                            0,
                            Walker {
                                x,
                                y,
                                ..Walker::default()
                            }
                            .to_words(),
                        )
                    })
                    .collect(),
            ),
            column(Blueprint::WORDS as u32, &[]),
            set(
                Tool::WORDS,
                scene
                    .tools
                    .iter()
                    .map(|(slot, tool)| (*slot, tool.to_words()))
                    .collect(),
            ),
            set(
                Decor::WORDS,
                scene
                    .decor
                    .iter()
                    .map(|(slot, decor)| (*slot, decor.to_words()))
                    .collect(),
            ),
            column(Wear::WORDS as u32, &[]),
            column(Wears::WORDS as u32, &[]),
            column(Tree::WORDS as u32, &[]),
            set(
                Water::WORDS,
                scene
                    .water
                    .iter()
                    .map(|&amount| {
                        (
                            21,
                            Water {
                                amount,
                                most: amount,
                            }
                            .to_words(),
                        )
                    })
                    .collect(),
            ),
            set(
                Draught::WORDS,
                scene
                    .draught
                    .iter()
                    .map(|&water| (35, Draught { water }.to_words()))
                    .collect(),
            ),
            column(Timber::WORDS as u32, &[]),
            column(Nature::WORDS as u32, &[]),
            column(Bed::WORDS as u32, &[]),
            set(
                Holds::WORDS,
                scene
                    .holds
                    .iter()
                    .map(|holds| (35, holds.to_words()))
                    .collect(),
            ),
        ];
        let mut writes = [
            column(
                Crafting::WORDS as u32,
                &[(
                    0,
                    &Crafting {
                        progress,
                        on: Entity::new(9, 0),
                        what: recipe.number,
                        ..Crafting::default()
                    }
                    .to_words(),
                )],
            ),
            column(Begun::WORDS as u32, &[]),
            column(Buried::WORDS as u32, &[]),
            column(Container::WORDS as u32, &[]),
            column(Kept::WORDS as u32, &[]),
            column(Stored::WORDS as u32, &[]),
            column(Load::WORDS as u32, &[]),
        ];
        let commands = run_system(
            system.as_ref(),
            &reads,
            &mut writes,
            40,
            &colony_core::tuning::given::config("craft"),
        )
        .unwrap();
        let made = commands
            .iter()
            .filter_map(|command| match command {
                Command::Spawn(parts) => Some(parts.clone()),
                _ => None,
            })
            .collect();
        let crafting = Crafting::read(writes[0].get(0).unwrap());
        (crafting, despawned(&commands), made)
    }

    #[test]
    fn a_dwarf_crafts_until_it_has_worked_as_long_as_the_recipe_says() {
        let slow = Recipe {
            work: 2,
            ..recipe(true)
        };
        let (progress, taken, _) = craft(true, slow, 0, 2);
        assert_eq!((progress, taken), (PACE, vec![]));
        let (progress, taken, _) = craft(true, slow, PACE, 2);
        assert_eq!((progress, taken), (0, vec![21]), "done, it starts over");
    }

    #[test]
    fn a_dwarf_at_work_on_a_recipe_needs_its_work_and_otherwise_none() {
        // D-424: what the job takes, for its sheet's gauge.
        let slow = Recipe {
            work: 3,
            ..recipe(true)
        };
        let scene = Scene::default();
        let (crafting, ..) = run_crafting(true, slow, 0, 2, &scene);
        assert_eq!(crafting.needs, 3 * PACE);
        let (crafting, ..) = run_crafting(false, slow, 0, 2, &scene);
        assert_eq!(crafting.needs, 0);
    }

    #[test]
    fn work_left_half_done_is_gone_on_with_by_whoever_takes_it_up() {
        // D-520: at a bench, 9, gone on to a site, 12, and back.
        let (bench, site) = (Entity::new(9, 0), Entity::new(12, 0));
        let mut craft = Crafting {
            progress: 300,
            on: bench,
            what: 7,
            ..Crafting::default()
        };
        assert_eq!(take_up(&mut craft, (bench, 7), &[], 50), (None, None));
        assert_eq!(craft.progress, 300, "at it still");
        let (left, taken) = take_up(&mut craft, (site, 0), &[], 50);
        let left = left.unwrap();
        assert_eq!((left.at, left.what, left.progress), (bench, 7, 300));
        assert_eq!((taken, craft.progress, craft.began), (None, 0, 50));
        // Another recipe at the bench is another job.
        let begun = [(40, left)];
        assert_eq!(take_up(&mut craft, (bench, 8), &begun, 60), (None, None));
        let (_, taken) = take_up(&mut craft, (bench, 7), &begun, 60);
        assert_eq!((taken, craft.progress), (Some(40), 300));
        // With nothing done, or on nothing, nothing is left.
        assert_eq!(leave(&mut Crafting::default()), None);
    }

    #[test]
    fn done_a_dwarf_takes_what_the_recipe_takes_from_its_pack_and_leaves_the_rest() {
        let ore = |count| Stack { kind: ORE, count };
        let (_, taken, made) = craft(true, recipe(true), 0, 3);
        assert_eq!(taken, vec![21]);
        assert_eq!(made[0], (ore(1), 20));
    }

    #[test]
    fn done_a_dwarf_keeps_what_it_makes_if_the_recipe_keeps_it_or_stores_it_at_the_workshop() {
        let made = |into| vec![(Stack { kind: 11, count: 1 }, into)];
        let (_, _, kept) = craft(true, recipe(true), 0, 2);
        let (_, _, stored) = craft(true, recipe(false), 0, 2);
        assert_eq!((kept, stored), (made(20), made(9)));
    }

    #[test]
    fn a_dwarf_with_its_pack_full_sets_down_what_it_keeps_where_it_stands() {
        // Ore, 21, and six things more in the pack, 20, which holds six:
        // the thing it makes and keeps is set down at (3, 4), and not put
        // in the pack, over full (D-279). With a place free, it goes in.
        let ore = Stack {
            kind: ORE,
            count: 2,
        };
        let other = Stack { kind: 40, count: 1 };
        let into = |others: u32| {
            let mut stacks = vec![(21, ore, 20)];
            stacks.extend((22..22 + others).map(|slot| (slot, other, 20)));
            let scene = Scene {
                stacks,
                standing: Some((3, 4)),
                ..Scene::default()
            };
            let (_, _, spawned) = run(true, recipe(true), 0, 0, &scene);
            let made = spawned.first().unwrap();
            (Attached::read(&made[1].1).to.slot, Tile::read(&made[2].1))
        };
        let (pack, _) = into(4);
        assert_eq!(pack, 20);
        let (link, at) = into(6);
        assert_ne!(link, 20);
        assert_eq!((at.x, at.y), (3, 4));
    }

    #[test]
    fn food_a_dwarf_makes_holds_the_energy_of_what_it_was_made_of_and_grows_to_its_own() {
        // A full mushroom, of 800, into food, against ore holding none into
        // a thing that is not food.
        let mushroom = Stack {
            kind: MUSHROOM,
            count: 1,
        };
        let cook = Recipe {
            takes: MUSHROOM,
            count: 1,
            ..recipe(false)
        };
        let (_, _, food) = play(true, cook, 0, mushroom, 800);
        let energy = Energy {
            amount: 800,
            most: 1200,
        };
        assert_eq!(food[0][4].1, energy.to_words());
        assert_eq!(food[0][5].1, Grow { rate: 6 }.to_words());
        let bars = Recipe {
            makes: 12,
            ..recipe(false)
        };
        let ore = Stack {
            kind: ORE,
            count: 2,
        };
        let (_, _, bar) = play(true, bars, 0, ore, 0);
        assert_eq!(bar[0].len(), 4, "a thing that is not food holds no energy");
    }

    #[test]
    fn a_drink_made_holds_the_water_of_what_it_was_made_of_and_fills_the_rest_once() {
        // A mushroom holding 100 water brewed into kind 11, a drink of
        // 500: it holds the 100, and fills to 500 from the earth (D-153).
        let mushroom = Stack {
            kind: MUSHROOM,
            count: 1,
        };
        let brew = Recipe {
            takes: MUSHROOM,
            count: 1,
            ..recipe(false)
        };
        let scene = Scene {
            stacks: vec![(21, mushroom, 20)],
            water: Some(100),
            draught: Some(500),
            ..Scene::default()
        };
        let (_, _, made) = run(true, brew, 0, 800, &scene);
        let water = Water {
            amount: 100,
            most: 500,
        };
        assert!(made[0].iter().any(|(_, words)| *words == water.to_words()));
        let filling = Fill {
            rate: u32::try_from(colony_core::tuning::given::setting("craft", "fill_rate").unwrap())
                .unwrap(),
            done: false,
        };
        assert!(
            made[0]
                .iter()
                .any(|(_, words)| *words == filling.to_words())
        );
    }

    #[test]
    fn a_dwarf_finishes_with_food_only_once_it_is_full() {
        // A mushroom full, at 800, and one still growing, at 500.
        let mushroom = Stack {
            kind: MUSHROOM,
            count: 1,
        };
        let cook = Recipe {
            takes: MUSHROOM,
            count: 1,
            ..recipe(false)
        };
        let (progress, taken, _) = play(true, cook, 0, mushroom, 800);
        assert_eq!((progress, taken), (0, vec![21]));
        let (progress, taken, _) = play(true, cook, 0, mushroom, 500);
        assert_eq!((progress, taken), (PACE, vec![]), "it waits, done");
    }

    #[test]
    fn a_dwarf_crafts_of_the_makings_in_the_workshops_store_and_keeps_what_it_makes() {
        // Two ore in the store of workshop 9, none in the pack: taken from
        // the store, and the steel bar it keeps goes into its pack, 20.
        let ore = Stack {
            kind: ORE,
            count: 2,
        };
        // Its work nearly done: the ore in the store slows it a little
        // (D-413).
        let (_, taken, made) = play_in(true, recipe(true), PACE / 2, ore, 0, 9);
        assert_eq!(taken, vec![21]);
        assert_eq!(Attached::read(&made[0][1].1).to.slot, 20);
    }

    #[test]
    fn with_too_few_in_its_pack_a_dwarf_makes_nothing() {
        let (_, taken, made) = craft(true, recipe(true), 0, 1);
        assert_eq!((taken, made), (vec![], vec![]));
    }

    #[test]
    fn a_dwarf_takes_every_kind_a_recipe_takes_and_makes_what_it_yields() {
        // Two ore, 21, and a coal, 22, kind 5, in the pack: three bars.
        let smelt = Recipe {
            takes2: 5,
            count2: 1,
            yields: 3,
            ..recipe(true)
        };
        let scene = Scene {
            stacks: vec![
                (
                    21,
                    Stack {
                        kind: ORE,
                        count: 2,
                    },
                    20,
                ),
                (22, Stack { kind: 5, count: 1 }, 20),
            ],
            ..Scene::default()
        };
        let (_, taken, made) = run(true, smelt, 0, 0, &scene);
        assert_eq!(taken, vec![21, 22]);
        assert_eq!(Stack::read(&made[0][0].1), Stack { kind: 11, count: 3 });
        // Without the coal, nothing.
        let none = Scene {
            stacks: vec![(
                21,
                Stack {
                    kind: ORE,
                    count: 2,
                },
                20,
            )],
            ..Scene::default()
        };
        assert_eq!(run(true, smelt, 0, 0, &none).1, Vec::<u32>::new());
    }

    #[test]
    fn a_dwarf_works_at_the_pace_of_its_best_tool_for_the_workshop() {
        // A hammer, kind 7 at 40, for workshop 1, half again as fast; and
        // a chisel, kind 8 at 41, for another workshop, faster still.
        let tool = |number| Kind {
            number,
            weight: 100,
            stacks: false,
            hands: 1,
        };
        let slow = Recipe {
            work: 2,
            ..recipe(true)
        };
        let scene = Scene {
            stacks: vec![
                (
                    21,
                    Stack {
                        kind: ORE,
                        count: 2,
                    },
                    20,
                ),
                (23, Stack { kind: 7, count: 1 }, 20),
                (24, Stack { kind: 8, count: 1 }, 20),
            ],
            kinds: vec![(40, tool(7)), (41, tool(8))],
            tools: vec![
                (
                    40,
                    Tool {
                        workshop: 1,
                        speed: 150,
                    },
                ),
                (
                    41,
                    Tool {
                        workshop: 2,
                        speed: 300,
                    },
                ),
            ],
            ..Scene::default()
        };
        let (progress, ..) = run(true, slow, 0, 0, &scene);
        assert_eq!(progress, 150);
    }

    #[test]
    fn a_purse_a_dwarf_makes_has_room_in_it() {
        // Kind 11 holds things, as a purse does (D-174), kept in the pack.
        let scene = Scene {
            stacks: vec![(
                21,
                Stack {
                    kind: ORE,
                    count: 2,
                },
                20,
            )],
            holds: Some(Holds {
                capacity: 1000,
                locks: false,
            }),
            ..Scene::default()
        };
        let (_, _, made) = run(true, recipe(true), 0, 0, &scene);
        let room = Container {
            capacity: 1000,
            items: false,
        }
        .to_words();
        assert!(made[0].iter().any(|(_, part)| *part == room));
    }

    #[test]
    fn decor_a_dwarf_makes_it_sets_down_where_it_stands() {
        // Kind 11 as decor, at 35, and the dwarf at (4, 5).
        let scene = Scene {
            stacks: vec![(
                21,
                Stack {
                    kind: ORE,
                    count: 2,
                },
                20,
            )],
            decor: vec![(35, Decor { beauty: 3 })],
            standing: Some((4, 5)),
            ..Scene::default()
        };
        let (_, _, made) = run(true, recipe(false), 0, 0, &scene);
        assert_eq!(Attached::read(&made[0][1].1).how, LOOSE);
        assert_eq!(Tile::read(&made[0][2].1), Tile { x: 4, y: 5, z: 0 });
        assert_eq!(made[0].len(), 4, "no room in it");
        // A chest, made with room in it (D-167).
        let chest = Scene {
            holds: Some(Holds {
                capacity: 10,
                locks: true,
            }),
            ..scene
        };
        let (_, _, made) = run(true, recipe(false), 0, 0, &chest);
        let room = Container {
            capacity: 10,
            items: false,
        }
        .to_words();
        assert!(made[0].iter().any(|(_, part)| *part == room));
    }

    #[test]
    fn a_dwarf_takes_its_makings_from_as_many_stacks_as_it_needs_and_food_made_into_no_food_leaves_mash()
     {
        // Two things of food, kind 11, one full at 800, each a stack of its
        // own in the pack, into a thing that is no food (D-145).
        let one = Stack { kind: 11, count: 1 };
        let scene = Scene {
            stacks: vec![(21, one, 20), (22, one, 20)],
            ..Scene::default()
        };
        let dye = Recipe {
            takes: 11,
            count: 2,
            makes: 12,
            ..recipe(true)
        };
        let (_, taken, made) = run(true, dye, 0, 800, &scene);
        assert_eq!(taken, vec![21, 22]);
        let holds =
            |spawned: &Spawned, words: Vec<u32>| spawned.iter().any(|(_, part)| *part == words);
        let mash = Stack {
            kind: MASH,
            count: 1,
        };
        let energy = Energy {
            amount: 800,
            most: 800,
        };
        assert!(
            made.iter()
                .any(|spawned| holds(spawned, Stack { kind: 12, count: 1 }.to_words()))
        );
        assert!(
            made.iter()
                .any(|spawned| holds(spawned, mash.to_words()) && holds(spawned, energy.to_words())),
            "{made:?}"
        );
        // One alone is not enough.
        let short = Scene {
            stacks: vec![(21, one, 20)],
            ..Scene::default()
        };
        let (_, taken, _) = run(true, dye, 0, 800, &short);
        assert_eq!(taken, Vec::<u32>::new());
    }
}

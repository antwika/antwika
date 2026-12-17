//! Crafting (D-115): a dwarf the tasks set to crafting, at the workshop
//! of its recipe, works there; when it has worked as long as the recipe
//! says, the things it takes are taken from the stack in the pack it
//! wears, and the thing it makes is put in that pack, if the recipe
//! keeps it, or in the workshop's store. `tasks` decides; `craft` does
//! it, and keeps how far each dwarf has worked.
//!
//! Only `grasp` writes a Stack (D-106), so `craft` takes from one by
//! forgetting it and making the rest anew where it was, and makes a
//! thing new; `grasp` merges them with their kind where they go. Food it
//! makes holds the energy of what it was made of, and grows to its own
//! from the earth (D-120), so energy is kept (D-79); since `energy` may
//! move a thing's energy in the same tick, a dwarf finishes with food
//! only once it is settled: full, and not due to rot.
//!
//! A recipe takes up to three kinds of things and yields one or more of
//! what it makes (D-137); a dwarf works at a recipe at the pace of the
//! best tool it carries for that workshop, its bare hands a hundred
//! hundredths; and what it makes that is decor it sets down where it
//! stands, to be seen. A recipe that mends takes the thing it mends, worn
//! half through, from what the dwarf holds or carries, and makes it anew
//! (D-142).
//!
//! A recipe that takes apart (D-163) takes a thing from the dwarf's pack
//! or the workshop's store, of a kind that stacks as a recipe takes any,
//! else the most worn there but the best tool it carries for its work,
//! and sets down where it works the parts and leftovers it gives, a part
//! that wears as worn as the thing, and more, or not at all. A thing made
//! of worn parts is made as worn as the most worn (D-163). The water a
//! thing taken apart holds spills where it works, a puddle on the floor
//! (D-216): it takes one apart only while its water is still, nothing
//! drinking from it nor filling it nor pouring it out this tick, so that
//! the puddle holds what the thing held.
//!
//! A thing of a kind that soaks is made dry, holding at most what its
//! kind soaks up: boots, worn on the feet, a Sole that grips as its kind
//! says (D-218); a mop, sent to drink up a puddle and to pour out where it
//! is wrung (D-219); a cask, sent to drink at the pool it is filled at
//! (D-235).
//!
//! A dwarf the tasks set to building, beside a workshop's site of the
//! plan, builds there likewise (D-125): when it has worked long enough,
//! with nobody standing on the site nor another beside it (D-197), the
//! stone blocks it takes from its pack become the workshop.

use super::*;

/// The craft kernel. Settings: `knack` and `fumble`, the pace, in
/// hundredths, of a dwarf at the trade it was born to and at the one it
/// fumbles: a mason building, a woodcutter felling, a crafter at its
/// recipe's (D-162).
pub struct Craft;

/// Its work at a job begun at `now`, if it had none yet (D-153).
fn begin(craft: &mut Crafting, now: u32) {
    if craft.progress == 0 {
        craft.began = now;
    }
}

/// A job of `role` finished at `now`: how long it took from the first
/// work, noted for the tick after (D-153), and the work started over.
fn finish(craft: &mut Crafting, role: u32, now: u32) {
    craft.took = now.wrapping_sub(craft.began).saturating_add(1);
    craft.done = now.wrapping_add(1);
    craft.job = role;
    craft.progress = 0;
}

/// The loads of fuel a torch holds (D-428). Not tuning: as many as the
/// haulers bring at once, one each, two.
const TORCH_FUEL_ROOM: u32 = 2;

/// The stacks of supply a hospital bed is stocked with (D-428).
/// Not tuning: a stack of each kind, bandages and splints, and as many
/// again.
const HOSPITAL_STOCK_ROOM: u32 = 4;

antwika_abi::reads! {
    /// The components `craft` reads.
    pub struct CraftReads {
        dwarf: crate::Mind,
        recipe: crate::Recipe,
        workshop: crate::Workshop,
        attached: crate::Attached,
        stack: crate::Stack,
        container: crate::Container,
        kept: crate::Kept,
        kind: crate::Kind,
        edible: crate::Edible,
        digs: crate::Digs,
        energy: crate::Energy,
        rots: crate::Rots,
        grow: crate::Grow,
        mark: crate::Mark,
        tile: crate::Tile,
        walker: crate::Walker,
        blueprint: crate::Blueprint,
        tool: crate::Tool,
        decor: crate::Decor,
        wear: crate::Wear,
        wears: crate::Wears,
        tree: crate::Tree,
        water: crate::Water,
        draught: crate::Draught,
        timber: crate::Timber,
        nature: crate::Nature,
        bed: crate::Bed,
        holds: crate::Holds,
        coffer: crate::Coffer,
        soaks: crate::Soaks,
        drink: crate::Drink,
        pour: crate::Pour,
        door: crate::Door,
        wall: crate::Wall,
        stair: crate::Stair,
        pool: crate::Pool,
        stored: crate::Stored,
        load: crate::Load,
        torch: crate::Torch,
        skill: crate::Skill,
    }
}

antwika_abi::writes! {
    /// The components `craft` writes, and those it spawns with.
    pub struct CraftWrites {
        crafting: crate::Crafting,
        container: crate::Container,
        kept: crate::Kept,
        stored: crate::Stored,
        load: crate::Load,
    }
    spawns {
        stack: crate::Stack,
        attached: crate::Attached,
        tile: crate::Tile,
        position: crate::Position,
        energy: crate::Energy,
        grow: crate::Grow,
        workshop: crate::Workshop,
        solid: crate::Solid,
        bed: crate::Bed,
        note: crate::Note,
        pool: crate::Pool,
        offer: crate::Offer,
        torch: crate::Torch,
        light: crate::Light,
        hospital: crate::Hospital,
        water: crate::Water,
        seep: crate::Seep,
        fill: crate::Fill,
        wear: crate::Wear,
        owner: crate::Owner,
        door: crate::Door,
        wall: crate::Wall,
        puddle: crate::Puddle,
        sole: crate::Sole,
        drink: crate::Drink,
        pour: crate::Pour,
    }
}

/// Hundredths, a container's fullness is counted in (D-424). Not tuning:
/// a unit numbers are counted in.
const PERCENT: u64 = 100;

/// What a well's box holds: its coins, in a stack (D-326).
/// Not tuning: a number that names it (D-390).
const WELL_BOX: u32 = 2;

/// `command`, a thing spawned, owned by `by`, if anyone (D-164).
fn owned_by(command: PluginCommand, by: Option<Entity>) -> PluginCommand {
    match (command, by) {
        (PluginCommand::Spawn(mut parts), Some(by)) => {
            parts.push((CraftWrites::owner, Owner { by }.to_words()));
            PluginCommand::Spawn(parts)
        }
        (other, _) => other,
    }
}

/// Whether what `recipe` makes, a dwarf makes for itself (D-164): a
/// thing it keeps, not of a stack, as materials are, nor a bed, which is
/// the colony's to set down.
pub(crate) fn for_itself(recipe: &Recipe, bed: bool, stacks: bool) -> bool {
    recipe.keeps && !bed && !stacks
}

/// `command`, a thing spawned, worn `used`, if it is at all (D-163).
fn worn_as(command: PluginCommand, used: u32) -> PluginCommand {
    match command {
        PluginCommand::Spawn(mut parts) if used > 0 => {
            parts.push((CraftWrites::wear, Wear { used }.to_words()));
            PluginCommand::Spawn(parts)
        }
        other => other,
    }
}

/// The pack `body` wears, and the stack in it of the kind `kind`
/// holding at least `count`: its slot and how many it holds.
pub(crate) fn supply(
    links: &Links,
    stacks: ColumnRef<'_>,
    containers: ColumnRef<'_>,
    body: u32,
    kind: u32,
    count: u32,
) -> Option<(u32, u32, u32)> {
    links
        .worn(body)
        .into_iter()
        .filter(|&pack| containers.get(pack).is_some())
        .find_map(|pack| stock(links, stacks, pack, kind, count))
}

/// Stacks of the kind `kind` in `containers`, in turn, as many as hold
/// `count` together: each its container, its slot and how many it holds;
/// none, if they hold fewer (D-145).
pub(crate) fn gather(
    links: &Links,
    stacks: ColumnRef<'_>,
    containers: &[u32],
    kind: u32,
    count: u32,
) -> Option<Vec<(u32, u32, u32)>> {
    let mut found = Vec::new();
    let mut held = 0_u32;
    for &container in containers {
        let inside = links.inside(container).into_iter();
        for (thing, stack) in
            inside.filter_map(|thing| Some((thing, Stack::read(stacks.get(thing)?))))
        {
            if stack.kind != kind || held >= count {
                continue;
            }
            held = held.saturating_add(stack.count);
            found.push((container, thing, stack.count));
        }
    }
    (held >= count && count > 0).then_some(found)
}

/// The stack in `container` of the kind `kind` holding at least `count`:
/// the container, its slot and how many it holds.
pub(crate) fn stock(
    links: &Links,
    stacks: ColumnRef<'_>,
    container: u32,
    kind: u32,
    count: u32,
) -> Option<(u32, u32, u32)> {
    links.inside(container).into_iter().find_map(|thing| {
        let stack = Stack::read(stacks.get(thing)?);
        (stack.kind == kind && stack.count >= count).then_some((container, thing, stack.count))
    })
}

/// A dwarf's pace with bare hands, in hundredths of a tick's work.
/// Not tuning: a unit numbers are counted in (D-390).
pub(crate) const PACE: u32 = 100;

/// What a recipe takes: each kind and how many, of those it names.
pub(crate) fn makings(recipe: &Recipe) -> Makings {
    let mut makings = Makings {
        each: [(0, 0); 3],
        len: 0,
    };
    let named = [
        (recipe.takes, recipe.count),
        (recipe.takes2, recipe.count2),
        (recipe.takes3, recipe.count3),
    ];
    for (place, making) in makings
        .each
        .iter_mut()
        .zip(named.into_iter().filter(|&(_, count)| count > 0))
    {
        *place = making;
        makings.len = makings.len.saturating_add(1);
    }
    makings
}

/// A recipe's makings, in place, not in a list of their own: the minds
/// ask for them thousands of times a tick (D-239).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Makings {
    each: [(u32, u32); 3],
    len: usize,
}

impl std::ops::Deref for Makings {
    type Target = [(u32, u32)];

    fn deref(&self) -> &Self::Target {
        &self.each[..self.len]
    }
}

impl IntoIterator for Makings {
    type Item = (u32, u32);
    type IntoIter = std::iter::Take<std::array::IntoIter<(u32, u32), 3>>;

    fn into_iter(self) -> Self::IntoIter {
        self.each.into_iter().take(self.len)
    }
}

/// What `body` holds in its hands, then what is in the packs it wears.
pub(crate) fn carried_by(links: &Links, body: u32) -> Vec<u32> {
    let mut things: Vec<u32> = links
        .parts_of(body)
        .iter()
        .filter_map(|&part| links.held_by(part))
        .collect();
    things.extend(
        links
            .worn(body)
            .into_iter()
            .flat_map(|pack| links.inside(pack)),
    );
    things
}

/// The best tool `body` holds or carries in what it wears for the
/// workshop numbered `workshop`, and its pace there, if any is faster
/// than bare hands (D-137); of equals, the first.
pub(crate) fn best_tool(
    links: &Links,
    catalogue: &Catalogue<'_>,
    tools: ColumnRef<'_>,
    body: u32,
    workshop: u32,
) -> Option<(u32, u32)> {
    carried_by(links, body)
        .into_iter()
        .filter_map(|thing| {
            let tool = Tool::read(tools.get(catalogue.entity(catalogue.kind(thing)?)?)?);
            (tool.workshop == workshop && tool.speed > PACE).then_some((thing, tool.speed))
        })
        .fold(
            None,
            |best: Option<(u32, u32)>, (thing, speed)| match best {
                Some((_, fastest)) if fastest >= speed => best,
                _ => Some((thing, speed)),
            },
        )
}

/// The pace `body` works at at the workshop numbered `workshop`, in
/// hundredths of a tick's work: that of the best tool for it it holds or
/// carries in what it wears, or else its bare hands' (D-137).
pub(crate) fn tool_pace(
    links: &Links,
    catalogue: &Catalogue<'_>,
    tools: ColumnRef<'_>,
    body: u32,
    workshop: u32,
) -> u32 {
    best_tool(links, catalogue, tools, body, workshop).map_or(PACE, |(_, speed)| speed)
}

/// The thing a recipe that mends would mend for `body` (D-142): of the
/// kind it mends, what it holds or carries worn half through, the most
/// worn; where it is, itself, and one.
pub(crate) fn to_mend(
    links: &Links,
    catalogue: &Catalogue<'_>,
    worn: &Worn<'_>,
    body: u32,
    kind: u32,
) -> Option<(u32, u32, u32)> {
    carried_by(links, body)
        .into_iter()
        .filter(|&thing| catalogue.is(thing, kind) && worn.worn(catalogue, thing))
        .max_by_key(|&thing| (worn.of(catalogue, thing).map_or(0, |(used, _)| used), thing))
        .map(|thing| (links.of(thing).map_or(body, |link| link.to.slot), thing, 1))
}

/// The thing a recipe that takes apart would take apart for `body`
/// (D-163), of the kind `kind`, which does not stack: in its `packs`,
/// then the workshop's `store`, the most worn, but the tool it would keep
/// for the workshop the kind serves, or the pick it digs with, the fastest
/// it carries, of those the least worn (D-203); one holding water too, which
/// spills (D-216); where it is, itself, and how many it holds.
pub(crate) fn to_take_apart(
    links: &Links,
    catalogue: &Catalogue<'_>,
    worn: &Worn<'_>,
    tools: ColumnRef<'_>,
    body: u32,
    (packs, store): (&[u32], Option<u32>),
    kind: u32,
) -> Option<(u32, u32, u32)> {
    let serves = catalogue
        .entity(kind)
        .and_then(|entity| tools.get(entity))
        .map(|words| Tool::read(words).workshop);
    let used = |thing: u32| worn.of(catalogue, thing).map_or(0, |(used, _)| used);
    let best = serves.and_then(|workshop| {
        carried_by(links, body)
            .into_iter()
            .filter_map(|thing| {
                let tool = Tool::read(tools.get(catalogue.entity(catalogue.kind(thing)?)?)?);
                (tool.workshop == workshop).then_some((thing, tool.speed))
            })
            .max_by_key(|&(thing, speed)| {
                (
                    speed,
                    std::cmp::Reverse(used(thing)),
                    std::cmp::Reverse(thing),
                )
            })
            .map(|(thing, _)| thing)
    });
    // A pick, the one it digs with, the fastest it carries, of those the
    // least worn, is kept as a tool is (D-203).
    let best = best.or_else(|| {
        catalogue.pick(kind)?;
        carried_by(links, body)
            .into_iter()
            .filter_map(|thing| Some((thing, catalogue.digs(thing)?)))
            .max_by_key(|&(thing, speed)| {
                (
                    speed,
                    std::cmp::Reverse(used(thing)),
                    std::cmp::Reverse(thing),
                )
            })
            .map(|(thing, _)| thing)
    });
    // And the waterskin it drinks from, the first in what it wears, as
    // `tasks` finds it (D-227): a dwarf without one drinks only at pools.
    let best = best.or_else(|| {
        (kind == WATERSKIN).then_some(())?;
        links
            .worn(body)
            .into_iter()
            .flat_map(|pack| links.inside(pack))
            .find(|&thing| catalogue.is(thing, WATERSKIN))
    });
    packs
        .iter()
        .copied()
        .chain(store)
        .flat_map(|container| {
            links
                .inside(container)
                .into_iter()
                .map(move |thing| (container, thing))
        })
        .filter(|&(_, thing)| catalogue.is(thing, kind) && Some(thing) != best)
        .max_by_key(|&(_, thing)| (used(thing), thing))
        .map(|(container, thing)| (container, thing, catalogue.count(thing, kind).unwrap_or(1)))
}

impl CpuKernel for Craft {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = CraftReads::of(kernel);
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let catalogue = Catalogue::new(reading.kind, reading.stack, reading.edible, reading.digs);
        let worn = Worn {
            wear: reading.wear,
            wears: reading.wears,
            worn_at: crate::tuning::tuned(kernel, "worn_at")?,
            spent_at: crate::tuning::tuned(kernel, "spent_at")?,
        };
        let energies = reading.energy;
        // From the composition, none in the code (D-390).
        let paces: (u32, u32) = (
            crate::tuning::tuned(kernel, "knack")?,
            crate::tuning::tuned(kernel, "fumble")?,
        );
        let (fill_rate, build_work): (u32, u32) = (
            crate::tuning::tuned(kernel, "fill_rate")?,
            crate::tuning::tuned(kernel, "build_work")?,
        );
        let water_worth: u32 = crate::tuning::tuned(kernel, "water_worth")?;
        // How far a torch built lights (D-427).
        let torch_light: u32 = crate::tuning::tuned(kernel, "torch_light")?;
        let torch_fuel: u32 = crate::tuning::tuned(kernel, "torch_fuel")?;
        // How near a site its parts lie for its builder (D-320, D-414).
        let site_reach: u32 = crate::tuning::tuned(kernel, "site_reach")?;
        // How many things a workshop's store holds of what is worked
        // there, each as many as its stack, and how many of what it makes
        // crowd it; and in hundredths, its pace with both so (D-413,
        // D-418).
        let (store_in, store_out, full_pace): (u32, u32, u32) = (
            crate::tuning::tuned(kernel, "store_in")?,
            crate::tuning::tuned(kernel, "store_out")?,
            crate::tuning::tuned(kernel, "full_pace")?,
        );
        // A dwarf's pace at the trade of `role`, as its nature has it, at
        // `plain` (D-162).
        // And by its practice at it (D-428).
        let practice: (u32, u32) = (
            crate::tuning::tuned(kernel, "skill_step")?,
            crate::tuning::tuned(kernel, "skill_most")?,
        );
        let gifted = |slot: u32, role: u32, plain: u32| {
            let nature = reading.nature.get(slot).map(Nature::read);
            let jobs = crate::practice::jobs(reading.skill.get(slot), role);
            crate::practice::skilled(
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
            crafting: crafts, ..
        }) = CraftWrites::of(kernel)
        else {
            return Err(1);
        };
        let mut commands = Vec::new();
        // The parts workshops' sites lack, lying beside them (D-414): one
        // made goes into its workshop's store, for the haulers to carry
        // there, not into its maker's pack.
        let lying: Vec<(u32, u32, Spot)> = stacks
            .slots
            .iter()
            .copied()
            .filter(|&thing| links.of(thing).is_some_and(|link| link.how == LOOSE))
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
                (mark.kind == SITE_MARK).then_some((mark, (tile.x, tile.y, tile.z)))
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
        // What stands where (D-405): a thing built claims its tiles, and
        // is built only where nothing else stands, nor anything built
        // this tick.
        let mut space = crate::space::Space::of(&crate::space::Fixtures {
            tile: reading.tile,
            workshop: reading.workshop,
            stair: reading.stair,
            bed: reading.bed,
            wall: reading.wall,
            door: reading.door,
            coffer: reading.coffer,
            pool: reading.pool,
            torch: reading.torch,
            mark: reading.mark,
        });
        for (slot, value) in crafts.entries() {
            let dwarf = dwarves.get(slot).map_or(Mind::default(), Mind::read);
            let mut craft = Crafting::read(value);
            // What the job worked at this tick takes, if any (D-424).
            craft.needs = 0;
            let building = site(&dwarf).filter(|&((x, y, z), _)| {
                dwarf.task == BUILD
                    && dwarf.working
                    && stands(slot).is_some_and(|(sx, sy, sz)| sz == z && near((sx, sy), (x, y)))
            });
            if let Some(((x, y, z), mark)) = building {
                // Work on another site, or on something else, is not this
                // site's (D-288).
                if craft.on != dwarf.aid {
                    craft.progress = 0;
                    craft.on = dwarf.aid;
                }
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
                let clear = !standing.iter().any(|&(other, (sx, sy, sz))| {
                    sz == z
                        && ((sx, sy) == (x, y)
                            || (other != slot && near((sx, sy), (x, y)) && !busy(other)))
                });
                // Nothing lying loose where a wall, a well, a door or a bed
                // is to stand: the builder clears it off first (D-348).
                let bare = ![WALL_MARK, WELL_MARK, DOOR_MARK, BED_MARK, HOSPITAL_MARK]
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
                    _ => false,
                };
                // Where nothing else stands, nor anything but its own mark
                // holds (D-405): a workshop built on its site once, not
                // again before the plan rubs the mark out.
                let fixture = match mark.kind {
                    SITE_MARK => Some(crate::space::Fixture::Workshop),
                    BED_MARK => Some(crate::space::Fixture::Bed),
                    WELL_MARK => Some(crate::space::Fixture::Pool),
                    DOOR_MARK => Some(crate::space::Fixture::Door),
                    WALL_MARK => Some(crate::space::Fixture::Wall),
                    TORCH_MARK => Some(crate::space::Fixture::Torch),
                    HOSPITAL_MARK => Some(crate::space::Fixture::Bed),
                    _ => None,
                };
                let fits = fixture
                    .is_none_or(|fixture| space.fits(fixture, (x, y, z), Some(dwarf.aid.slot)));
                let clear = clear && bare && !standing && fits;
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
                        commands.extend((left > 0).then(|| made(STONE_BLOCK, left, pack, 0, 0)));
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
                        // Empty, the earth seeping into it as into a
                        // spring, as its blueprint says (D-153, D-157).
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
                            (CraftWrites::seep, Seep { rate: well.seep }.to_words()),
                            (CraftWrites::solid, Solid::default().to_words()),
                        ]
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
                    } else if mark.kind == TORCH_MARK {
                        // A torch, lit, lighting what is about it (D-427).
                        // Full, with room for two loads of fuel, which the
                        // haulers bring (D-428), and offered to a dwarf to
                        // refill its lamp at.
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
                            (CraftWrites::offer, offer(places::TORCHES)),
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
                    if !bed
                        && mark.kind != WELL_MARK
                        && mark.kind != DOOR_MARK
                        && mark.kind != WALL_MARK
                        && mark.kind != FLOOR_MARK
                        && mark.kind != TORCH_MARK
                        && mark.kind != HOSPITAL_MARK
                    {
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
            // Other work than building, felling or at a recipe, leaves the
            // site's work, and starts over (D-288).
            let on_site = |craft: &Crafting| reading.mark.get(craft.on.slot).is_some();
            if (felling.is_some() || recipe.is_some()) && on_site(&craft) {
                craft.progress = 0;
                craft.on = Entity::NONE;
            }
            if let Some((at, timber)) = felling {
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
                // Away from its site, the work on it is kept while the
                // site is there to build (D-288); other work starts over.
                if !on_site(&craft) {
                    craft.progress = 0;
                    craft.on = Entity::NONE;
                }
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
                    .find(|&pack| containers.get(pack).is_some() && !catalogue.is(pack, BELT));
                // Its pack with a place free for what it makes, or a stack
                // of its kind there to join, of a kind that stacks
                // (D-279).
                let pack_with_room = pack.filter(|&pack| {
                    let inside = links.inside(pack);
                    let capacity = containers
                        .get(pack)
                        .map_or(0, |words| crate::Container::read(words).capacity);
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
                    // Coins minted go into the colony's coffer (D-172).
                    let coffer = reading.coffer.slots.first().copied();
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
                        commands.extend(spill.map(|(x, y, z)| {
                            PluginCommand::Spawn(vec![
                                (CraftWrites::puddle, Vec::new()),
                                (
                                    CraftWrites::water,
                                    Water {
                                        amount: water,
                                        most: 0,
                                    }
                                    .to_words(),
                                ),
                                (CraftWrites::tile, Tile { x, y, z }.to_words()),
                                (
                                    CraftWrites::position,
                                    Position {
                                        z,
                                        ..Position::at(x, y)
                                    }
                                    .to_words(),
                                ),
                            ])
                        }));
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
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

/// The nearest tile to `at` on its level where a thing may lie, by
/// `fits`, ring by ring outward, as far as `reach` (D-419); none if none
/// fits.
#[must_use]
pub(crate) fn aside((x, y, z): Spot, fits: &dyn Fn(Spot) -> bool, reach: i32) -> Option<Spot> {
    (1..=reach).find_map(|ring: i32| {
        let back = ring.saturating_neg();
        (back..=ring)
            .flat_map(|dy| (back..=ring).map(move |dx| (dx, dy)))
            .filter(|&(dx, dy)| dx.abs().max(dy.abs()) == ring)
            .map(|(dx, dy)| (x.saturating_add(dx), y.saturating_add(dy), z))
            .find(|&spot| fits(spot))
    })
}

/// `pace` slowed by a workshop's store holding `inputs` and `outputs`
/// (D-413, D-418): the fuller, the slower, by a straight line down to
/// `full_pace` hundredths of it when the store holds `crowded`, its
/// inputs' space and the outputs that crowd it; past that, slower again
/// as more lie there, by the crowd's share of what lies there, never
/// stopped. At least one, so work goes on.
#[must_use]
pub fn paced_by_store(
    pace: u32,
    (inputs, outputs): (u32, u32),
    (store_in, store_out, full_pace): (u32, u32, u32),
) -> u32 {
    let crowded = u64::from(store_in.saturating_add(store_out)).max(1);
    let filled = u64::from(inputs.min(store_in).saturating_add(outputs));
    let full_pace = u64::from(full_pace.min(100));
    // In hundredths: along the line while not yet crowded, then the
    // crowded pace by the crowd's share of what lies there.
    let hundredths = if filled <= crowded {
        100_u64.saturating_sub(
            100_u64
                .saturating_sub(full_pace)
                .saturating_mul(filled)
                .checked_div(crowded)
                .unwrap_or(0),
        )
    } else {
        full_pace
            .saturating_mul(crowded)
            .checked_div(filled)
            .unwrap_or(0)
    };
    let slowed = u64::from(pace)
        .saturating_mul(hundredths)
        .checked_div(100)
        .unwrap_or(0);
    u32::try_from(slowed).unwrap_or(pace).max(1)
}

#[cfg(test)]
#[allow(clippy::as_conversions)]
mod tests {
    use super::*;
    use antwika_domain::command::Command;
    use antwika_host_static::load_alone;
    use antwika_test_kit::{column, despawned, run_system};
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
                        ..Crafting::default()
                    }
                    .to_words(),
                )],
            ),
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
            &crate::tuning::given::config("craft"),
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
    fn a_dwarf_that_stops_crafting_starts_over() {
        let (progress, taken, _) = craft(false, recipe(true), PACE, 2);
        assert_eq!((progress, taken), (0, vec![]));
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
            rate: u32::try_from(crate::tuning::given::setting("craft", "fill_rate").unwrap())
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

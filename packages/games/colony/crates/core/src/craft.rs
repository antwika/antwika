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

/// Its work at a job begun at `now`, if it had none yet (D-153).
pub fn begin(craft: &mut Crafting, now: u32) {
    if craft.progress == 0 {
        craft.began = now;
    }
}

/// A job of `role` finished at `now`: how long it took from the first
/// work, noted for the tick after (D-153), and the work started over.
pub fn finish(craft: &mut Crafting, role: u32, now: u32) {
    craft.took = now.wrapping_sub(craft.began).saturating_add(1);
    craft.done = now.wrapping_add(1);
    craft.job = role;
    craft.progress = 0;
}

/// Work at `what` on `on` taken up (D-520): what it did elsewhere is left
/// there, returned, if there is any; what was done here is its own, of
/// `begun`, each left work's entity, on what and how far, that entity
/// returned to be forgotten.
pub fn take_up(
    craft: &mut Crafting,
    (on, what): (Entity, u32),
    begun: &[(u32, Begun)],
    now: u32,
) -> (Option<Begun>, Option<u32>) {
    if (craft.on, craft.what) == (on, what) {
        return (None, None);
    }
    let left = leave(craft);
    (craft.on, craft.what) = (on, what);
    let found = begun
        .iter()
        .find(|(_, begun)| (begun.at, begun.what) == (on, what));
    craft.began = now;
    craft.progress = found.map_or(0, |(_, begun)| begun.progress);
    (left, found.map(|&(slot, _)| slot))
}

/// What it was at left as it is (D-520): what it did there, if anything.
pub fn leave(craft: &mut Crafting) -> Option<Begun> {
    let left = Begun {
        at: craft.on,
        what: craft.what,
        progress: craft.progress,
    };
    (craft.progress, craft.on, craft.what) = (0, Entity::NONE, 0);
    (left.progress > 0 && left.at != Entity::NONE).then_some(left)
}

/// The loads of fuel a torch holds (D-428). Not tuning: as many as the
/// haulers bring at once, one each, two.
pub const TORCH_FUEL_ROOM: u32 = 2;

/// The stacks of supply a hospital bed is stocked with (D-428).
/// Not tuning: a stack of each kind, bandages and splints, and as many
/// again.
pub const HOSPITAL_STOCK_ROOM: u32 = 4;

/// Hundredths, a container's fullness is counted in (D-424). Not tuning:
/// a unit numbers are counted in.
pub const PERCENT: u64 = 100;

/// What a coffer holds: the colony's coins, however many (D-164, D-459).
/// Not tuning: room past any colony's gold, as the first coffer's.
pub const COFFER_ROOM: u32 = 100_000;

/// What a well's box holds: its coins, in a stack (D-326).
/// Not tuning: a number that names it (D-390).
pub const WELL_BOX: u32 = 2;

/// `command`, a thing spawned, owned by `by`, if anyone (D-164).
pub fn owned_by(command: PluginCommand, by: Option<Entity>) -> PluginCommand {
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
pub fn for_itself(recipe: &Recipe, bed: bool, stacks: bool) -> bool {
    recipe.keeps && !bed && !stacks
}

/// `command`, a thing spawned, worn `used`, if it is at all (D-163).
pub fn worn_as(command: PluginCommand, used: u32) -> PluginCommand {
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
pub fn supply(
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
        // Or what it holds, with no room in its pack for it (D-525).
        .or_else(|| {
            let parts = links.parts_of(body);
            parts.iter().find_map(|&part| {
                let thing = links.held_by(part)?;
                let stack = Stack::read(stacks.get(thing)?);
                (stack.kind == kind && stack.count >= count).then_some((part, thing, stack.count))
            })
        })
}

/// Stacks of the kind `kind` in `containers`, in turn, as many as hold
/// `count` together: each its container, its slot and how many it holds;
/// none, if they hold fewer (D-145).
pub fn gather(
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
pub fn stock(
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
pub const PACE: u32 = 100;
/// What nobody is to stand on or step onto as it is built, or would be shut in
/// (D-197, D-496).
pub const SHUTS: [u32; 8] = [
    WALL_MARK,
    WELL_MARK,
    DOOR_MARK,
    CISTERN_MARK,
    PUMP_MARK,
    PIPE_MARK,
    VALVE_MARK,
    GRAVE_MARK,
];
/// How much more than all of it is done on what cannot be finished before it is let
/// be, some three seconds of work (D-709).
const HELD_UP: u32 = 45 * PACE;

/// Whether work that `needs` so much is done, `progress` of it, and could not be
/// finished for a while: something is in its way.
#[must_use]
pub fn held_up(progress: u32, needs: u32) -> bool {
    needs > 0 && progress > needs.saturating_add(HELD_UP)
}

/// Whether the site `mark` that is held up is worth another try at `now`: for some
/// while of each minute, not all of them at once, and the longer if something `lies`
/// there, which is to be taken off first.
#[must_use]
pub fn tried_again(mark: u32, lies: bool, now: u32) -> bool {
    let long = if lies { 500 } else { 150 };
    now.wrapping_add(mark.wrapping_mul(37)) % 900 < long
}

/// What a recipe takes: each kind and how many, of those it names.
pub fn makings(recipe: &Recipe) -> Makings {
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
pub struct Makings {
    pub each: [(u32, u32); 3],
    pub len: usize,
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
pub fn carried_by(links: &Links, body: u32) -> Vec<u32> {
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
pub fn best_tool(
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
pub fn tool_pace(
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
pub fn to_mend(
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
pub fn to_take_apart(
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
        catalogue::is_skin(kind).then_some(())?;
        links
            .worn(body)
            .into_iter()
            .flat_map(|pack| links.inside(pack))
            .find(|&thing| catalogue.is_skin(thing))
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

/// The nearest tile to `at` on its level where a thing may lie, by
/// `fits`, ring by ring outward, as far as `reach` (D-419); none if none
/// fits.
#[must_use]
pub fn aside((x, y, z): Spot, fits: &dyn Fn(Spot) -> bool, reach: i32) -> Option<Spot> {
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
        oils: crate::Oils,
        drink: crate::Drink,
        pour: crate::Pour,
        door: crate::Door,
        wall: crate::Wall,
        stair: crate::Stair,
        pool: crate::Pool,
        basin: crate::Basin,
        pump: crate::Pump,
        stored: crate::Stored,
        load: crate::Load,
        torch: crate::Torch,
        fitted: crate::Fitted,
        fits: crate::Fits,
        owner: crate::Owner,
        drain: crate::Drain,
        pipe: crate::Pipe,
        valve: crate::Valve,
        soil: crate::Soil,
        skill: crate::Skill,
        health: crate::Health,
        vital: crate::Vital,
        rest: crate::Rest,
        dead: crate::Dead,
        age: crate::Age,
        maimed: crate::Maimed,
    }
}

antwika_abi::writes! {
    /// The components `craft` writes, and those it spawns with.
    pub struct CraftWrites {
        crafting: crate::Crafting,
        begun: crate::Begun,
        buried: crate::Buried,
        container: crate::Container,
        kept: crate::Kept,
        stored: crate::Stored,
        load: crate::Load,
    }
    spawns {
        stack: crate::Stack,
        attached: crate::Attached,
        tile: crate::Tile,
        fitted: crate::Fitted,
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
        basin: crate::Basin,
        drain: crate::Drain,
        grave: crate::Grave,
        pipe: crate::Pipe,
        valve: crate::Valve,
        pump: crate::Pump,
        lift: crate::Lift,
        soil: crate::Soil,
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
        oil: crate::Oil,
        coffer: crate::Coffer,
        lock: crate::Lock,
    }
}

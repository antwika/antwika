//! The `tasks` system.

use colony_core::content::kinds::IRON_CHAIN;
use colony_core::tasks::memory::known;
use colony_core::tasks::{
    DecorOn, Front, Frontier, GROUNDS, Piece, REACHES, Reach, Source, Stall, TasksWrites,
    ThinkWrites, View, WORKS, Work, same_levels, shared_by,
};
#[allow(unused_imports)]
use colony_core::*;
use std::sync::Arc;

/// The tasks kernel.
pub struct Tasks;

impl CpuKernel for Tasks {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let info = Info::of(kernel, Some(ActReads::of(kernel).intent));
        let Some(TasksWrites {
            dwarf,
            destination,
            grip,
            drink,
            lie,
            thought,
            errand,
            barter,
            calling,
            pour,
            wary,
            shove,
            ..
        }) = TasksWrites::of(kernel)
        else {
            return Err(1);
        };
        let columns = Columns {
            dwarves: dwarf,
            destinations: destination,
            grips: grip,
            drinks: drink,
            lies: lie,
            thoughts_out: thought,
            errands: errand,
            barters: Some(barter),
            callings: Some(calling),
            pours: Some(pour),
            waries: Some(wary),
            shoves: Some(shove),
        };
        let commands = mind(info, columns, None)?;
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

/// The think kernel (D-131): each dwarf, on its turn, weighs what it
/// could do and writes what it chose, for `tasks` to carry out the tick
/// after. Settings: those of `tasks`, `think_every`, the ticks between
/// a dwarf's turns, and `think_crowd`, past which many dwarves a tick
/// more is added between turns for each as many again (D-135).
pub struct Think;

impl CpuKernel for Think {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let info = Info::of(kernel, None);
        let doing = ThinkReads::of(kernel);
        let copy =
            |column: ColumnRef<'_>| (column.slots.to_vec(), column.values.to_vec(), column.words);
        let mut copies = [
            copy(doing.dwarf),
            copy(doing.destination),
            copy(doing.grip),
            copy(doing.drink),
            copy(doing.lie),
            copy(doing.thought),
            copy(doing.errand),
            copy(doing.barter),
        ];
        let [
            dwarves,
            destinations,
            grips,
            drinks,
            lies,
            thoughts,
            errands,
            barters,
        ] = copies.each_mut().map(|(slots, values, words)| WriteColumn {
            words: *words,
            slots,
            values,
        });
        let (
            mut dwarves,
            mut destinations,
            mut grips,
            mut drinks,
            mut lies,
            mut thoughts,
            mut errands,
            mut barters,
        ) = (
            dwarves,
            destinations,
            grips,
            drinks,
            lies,
            thoughts,
            errands,
            barters,
        );
        let Some(ThinkWrites { intent, .. }) = ThinkWrites::of(kernel) else {
            return Err(1);
        };
        let columns = Columns {
            dwarves: &mut dwarves,
            destinations: &mut destinations,
            grips: &mut grips,
            drinks: &mut drinks,
            lies: &mut lies,
            thoughts_out: &mut thoughts,
            errands: &mut errands,
            barters: Some(&mut barters),
            callings: None,
            pours: None,
            waries: None,
            shoves: None,
        };
        mind(info, columns, Some(intent)).map(|_| ())
    }
}

/// A dwarf's mind, as `tasks`, which carries out what each dwarf chose,
/// or, with `intents`, as `think`, which chooses (D-131): what it asks
/// besides, a thing to pour or a walker to step warily that has no say
/// of it yet (D-219, D-220).
#[allow(clippy::too_many_lines)]
/// How many memories make a colony a crowd, whose shared pieces are
/// worked out side by side (D-455). Not tuning: how work is shared among
/// cores.
const CROWD_ROWS: usize = 4096;

/// Spreads slots and ticks over all numbers, so that whose turn it is
/// changes from tick to tick (D-482). Not tuning: Knuth's multiplier.
const TURNS: u32 = 2_654_435_761;

/// An owned thing lying loose, or in a chest lying loose: the thing, its
/// owner, the chest, if it is in one, and where it lies (D-452).
type LyingOwned = (u32, u32, Option<u32>, (i32, i32));

fn mind<'a>(
    info: Info<'a>,
    columns: Columns<'_, '_>,
    mut intents: Option<&mut WriteColumn<'_>>,
) -> Result<Vec<PluginCommand>, u32> {
    let Info {
        reading,
        settings: knobs,
        generations,
        tick,
        seed,
        frame,
        lineage,
        intents: chosen_intents,
    } = info;
    // Every setting from the composition, none in the code (D-390).
    let tuned = |key: &str| knobs.get(key).copied().ok_or(colony_core::tuning::UNTUNED);
    let tuned_i32 = |key: &str| -> Result<i32, u32> {
        i32::try_from(tuned(key)?).map_err(|_| colony_core::tuning::UNTUNED)
    };
    let tuned_u32 = |key: &str| -> Result<u32, u32> {
        u32::try_from(tuned(key)?).map_err(|_| colony_core::tuning::UNTUNED)
    };
    {
        let (width, height) = (tuned_i32("width")?, tuned_i32("height")?);
        // Whether the top level lies under the open sky (D-463).
        let sky = tuned_i32("sky")? != 0;
        // Winter in the open (D-662): what its cold, and ice on a pool, weigh.
        let winter = colony_core::season::over(tuned("sky")?, tuned("season_lasts")?, tick)
            .is_some_and(|(season, _)| season == colony_core::season::WINTER);
        let (cold_shy, ice_shy) = (tuned_i32("cold_shy")?, tuned_i32("ice_shy")?);
        let warm_worn = tuned_u32("warm_worn")?;
        // What weighs in a choice (D-103).
        let (inertia, distance) = (tuned_i32("inertia")?, tuned_i32("distance")?);
        // Whether a task taken up is kept to till it is done (D-482).
        // And how strong a need of its own is before it leaves one for it.
        let commit = tuned_i32("commit")? != 0;
        let pressing = tuned_i32("pressing")?;
        let seat_walk = tuned_i32("seat_walk")?;
        let (loud_apart, din_most) = (tuned_u32("loud_apart")?, tuned_u32("din_most")?);
        let (bed_near, fond) = (tuned_u32("bed_near")?, tuned_i32("fond")?);
        let (call_patience, call_rest) = (tuned_u32("call_patience")?, tuned_u32("call_rest")?);
        let (call_ready, earshot) = (tuned_u32("call_ready")?, tuned_u32("earshot")?);
        let both_reach = tuned_u32("both_reach")?;
        let aware_of = tuned_u32("aware")?;
        let pay_queue = usize::try_from(tuned_u32("pay_queue")?).unwrap_or(usize::MAX);
        let outfit_want = tuned_u32("outfit_want")?;
        let pocket_most = u64::try_from(tuned("pocket_most")?).unwrap_or(0);
        let put_up_with = i32::try_from(tuned("put_up_with")?).unwrap_or(0);
        let bond = i32::try_from(tuned("bond")?).unwrap_or(0);
        let drag_every = tuned_u32("drag_every")?;
        let (attend_from, wake_lasts) = (tuned_u32("attend_from")?, tuned_u32("wake_lasts")?);
        let stand_by = tuned_u32("stand_by")?;
        let ward_reach = tuned_u32("ward_reach")?;
        let prowl_spell = tuned_u32("prowl_spell")?;
        let (bolt_far, scents_from) = (tuned_i32("bolt_far")?, tuned_u32("scents_from")?);
        let (scent_spell, scent_odds) = (tuned_u32("scent_spell")?, tuned_u32("scent_odds")?);
        let (wary, bold) = (tuned_u32("wary")?, tuned_u32("bold")?);
        // How long what is heard is acted on, how far one lying spent is
        // seen, and the logs kept ahead (D-92, D-139, D-153).
        let (deal_heard, called) = (tuned_u32("deal_heard")?, tuned_u32("called")?);
        let (spent_sight, logs_ahead) = (tuned_u32("spent_sight")?, tuned_u32("logs_ahead")?);
        // Below what share of its fuel a lamp is low (D-428).
        let lamp_low_parts = tuned_u32("lamp_low_parts")?;
        // A level's climb in tiles of walk (D-146), the blocks a stair
        // takes (D-116), and the room kept for a pick or food (D-108).
        let (level_climb, stair_blocks) = (tuned_i32("climb")?, tuned_u32("stair_blocks")?);
        let unload_room = u64::try_from(tuned("unload_room")?).unwrap_or(0);
        let learn_memory = u64::try_from(tuned("learn_memory")?).unwrap_or(0);
        // The drive to work of a dwarf with no temper of its own (D-81).
        let work_drive = tuned_i32("work")?;
        // How a dwarf values things and coins (D-141).
        let valuing = colony_core::prices::Valuing::of(|key| knobs.get(key).copied())?;
        // How near a site blocks lie by it, how many trees are felled at
        // once, and how many loot and loads are weighed (D-320, D-153,
        // D-170, D-128).
        let site_reach = tuned_u32("site_reach")?;
        let fell_at_once = usize::try_from(tuned("fell_at_once")?).unwrap_or(0);
        let loot_weighed = usize::try_from(tuned("loot_weighed")?).unwrap_or(0);
        let loads_weighed = usize::try_from(tuned("loads_weighed")?).unwrap_or(0);
        // How many things a workshop's store holds of what is worked there
        // and of what it makes, each as many as its stack (D-413).
        let (store_in, store_out) = (tuned_u32("store_in")?, tuned_u32("store_out")?);
        // How long an input lies in a store unused before it is carried
        // out (D-413).
        let stale_after = tuned_u32("stale_after")?;
        // In hundredths: ripe, fit to mine, unwound (D-120, D-188, D-143).
        let (ripe_at, fit_to_mine) = (tuned_u32("ripe_at")?, tuned_u32("fit_to_mine")?);
        let unwound_below = tuned_u32("unwound_below")?;
        // The tiles of walk each later turn of the plan's sites weighs as
        // to a builder (D-228).
        let turn_tiles = tuned_i32("turn")?;
        // How long a dwarf waits making no headway before it gives up on
        // where it goes, and how long it then sets that place aside
        // (D-298).
        let patience = tuned_u32("patience")?;
        // How long it stands with something new in mind, and with a thing
        // it has picked up, and how long at the least from one such to the
        // next (D-476).
        let done_pause = tuned_u32("done_pause")?;
        let chat_fill = tuned_u32("chat_fill")?;
        let (muse, muse_rest, take_pause) = (
            tuned_u32("muse")?,
            tuned_u32("muse_rest")?,
            tuned_u32("take_pause")?,
        );
        let set_aside = tuned_u32("set_aside")?;
        let now = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        let wet = tuned_u32("wet")?;
        // How strong a need is before it is hardship, as `feel` has it:
        // past it, a need breaks an errand (D-204).
        let hard = tuned_i32("hard")?;
        // How much a dwarf must care before it wants a mop while water
        // lies on the floor (D-219).
        let tidy = tuned_u32("tidy")?;
        // What `think` and `tasks` share this frame, by the settings the
        // shared pieces read: the ground's size, and the trader's prices
        // a recipe's worth asks (D-240).
        let common = shared_by(
            frame,
            vec![width.into(), height.into(), tuned("glut")?, tuned("purse")?],
        );
        // The minds' rules and habits, and the settings they read (D-117).
        // Each species' mind, of its own senses, rules and habits
        // (D-157).
        let policies = || {
            common.policies.get_or_init(|| {
                let senses_all: Vec<Sense> = entries(reading.sense)
                    .map(|(_, words)| Sense::read(words))
                    .collect();
                let rules_all: Vec<Rule> = entries(reading.rule)
                    .map(|(_, words)| Rule::read(words))
                    .collect();
                let habits_all: Vec<Habit> = entries(reading.habit)
                    .map(|(_, words)| Habit::read(words))
                    .collect();
                let branches_all: Vec<Branch> = entries(reading.branch)
                    .map(|(_, words)| Branch::read(words))
                    .collect();
                let ops_all: Vec<Op> = entries(reading.op)
                    .map(|(_, words)| Op::read(words))
                    .collect();
                (0..u32::try_from(words::species::NAMES.len()).unwrap_or(0))
                    .map(|species| {
                        Policy::new(
                            senses_all
                                .iter()
                                .filter(|it| it.species == species)
                                .copied()
                                .collect(),
                            rules_all
                                .iter()
                                .filter(|it| it.species == species)
                                .copied()
                                .collect(),
                            habits_all
                                .iter()
                                .filter(|it| it.species == species)
                                .copied()
                                .collect(),
                            branches_all.clone(),
                            ops_all.clone(),
                        )
                    })
                    .collect()
            })
        };
        // The mind of the body in `slot`: its species', a dwarf's without
        // one; a species with no mind, none.
        let policy_of = |slot: u32| {
            let species = reading
                .species
                .get(slot)
                .map_or(0, |words| Species::read(words).number);
            usize::try_from(species)
                .ok()
                .and_then(|at| policies().get(at))
        };
        let urges = Urges::of(|key| knobs.get(key).copied())?;
        // The settings its minds read, each by its name in the tuning;
        // the urges as `Urges` has them, and the water to drink from as
        // so many draughts (D-390).
        let mut settings: Settings = [0; colony_core::words::settings::NAMES.len()];
        for (value, &name) in settings
            .iter_mut()
            .zip(colony_core::words::settings::NAMES.iter())
        {
            *value = match name {
                "inertia" => inertia,
                "wet" => many(wet),
                "thirst_urge" => urges.thirst,
                "hunger_urge" => urges.hunger,
                "social_urge" => urges.social,
                _ => tuned_i32(name)?,
            };
        }
        let TasksReads {
            water: waters,
            walker: walkers,
            solid: solids,
            tile: tiles,
            pool: pool_marks,
            bed: beds,
            market: markets,
            attached,
            deed: deeds,
            hand: hands,
            stack: stacks,
            trader: traders,
            mouth: mouths,
            recall: memories,
            energy: energies,
            rest: rests,
            temper: tempers,
            health: healths,
            stomach: stomachs,
            chatter: chatters,
            heard: heards,
            vital: vitals,
            mood: moods,
            regard: regards,
            chunk: chunks,
            lode: lodes,
            ..
        } = reading;
        // What each thing is, by the catalogue (D-109), and weighs,
        // without what is inside it (D-107).
        let catalogue = Catalogue::new(reading.kind, stacks, reading.edible, reading.digs);
        let worn = Worn {
            wear: reading.wear,
            wears: reading.wears,
            worn_at: tuned_u32("worn_at")?,
            spent_at: tuned_u32("spent_at")?,
        };
        let weigh = |slot: u32| catalogue.weight(slot);
        // The colony's recipes, and each workshop by its number: its
        // entity, which is its store, and its tile (D-115); apart, those
        // that mend, which a dwarf weighs only for what it carries worn
        // (D-142), and those that take a thing apart, only for a thing
        // the colony has no more use for (D-163).
        let book = book(lineage, reading.recipe);
        let (taking, recipes, mending) = (&book.taking, &book.recipes, &book.mending);
        let containers = reading.container;
        // Each workshop by number: its store and its place, on any level
        // (D-296); of two of one number while one is moved, the one with
        // the higher slot, the newer.
        // Those marked to be taken apart are no longer used (D-296): their
        // stores are emptied, as loads, and nothing else.
        let apart: BTreeSet<(u32, Spot)> = entries(reading.mark)
            .filter_map(|(slot, words)| {
                let mark = Mark::read(words);
                let tile = Tile::read(tiles.get(slot)?);
                (mark.kind == APART_MARK).then_some((mark.what, (tile.x, tile.y, tile.z)))
            })
            .collect();
        let mut apart_stores: Vec<(u32, Spot)> = Vec::new();
        // Every workshop in use, by number, store and place: two or more of
        // a number, as the colony goes down (D-296).
        let all_shops: Vec<(u32, u32, Spot)> = reading
            .workshop
            .slots
            .iter()
            .filter_map(|&slot| {
                let workshop = Workshop::read(reading.workshop.get(slot)?);
                let tile = Tile::read(tiles.get(slot)?);
                let at = (tile.x, tile.y, tile.z);
                if apart.contains(&(workshop.number, at)) {
                    apart_stores.push((slot, at));
                    return None;
                }
                Some((workshop.number, slot, at))
            })
            .collect();
        // Of each number, the one nearest `from`: on its level first, then
        // the fewest tiles off (D-296).
        let nearest_shops = |from: Spot| -> BTreeMap<u32, (u32, Spot)> {
            let mut best: BTreeMap<u32, (u32, u32, (u32, Spot))> = BTreeMap::new();
            for &(number, store, at) in &all_shops {
                let off = (
                    at.2.abs_diff(from.2),
                    at.0.abs_diff(from.0).max(at.1.abs_diff(from.1)),
                    (store, at),
                );
                let kept = best.entry(number).or_insert(off);
                if (off.0, off.1) < (kept.0, kept.1) {
                    *kept = off;
                }
            }
            best.into_iter()
                .map(|(number, (.., shop))| (number, shop))
                .collect()
        };
        // For the colony as a whole, those nearest the first level.
        let workshops: BTreeMap<u32, (u32, Spot)> = nearest_shops((0, 0, 0));
        // What stands where (D-405): a way opened only where nothing
        // does, on either level it joins.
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
        // Whether something built takes `at`, a workshop's bay, a stair, a
        // wall or the like, not a mark of the plan's (D-419): nothing is to
        // lie there.
        let built_on = |at: Spot| matches!(space.taker(at), Some(taker) if !matches!(taker.fixture, colony_core::space::Fixture::Mark(_)));
        let shop_number: BTreeMap<u32, u32> = all_shops
            .iter()
            .map(|&(number, store, _)| (store, number))
            .collect();
        let thing = |slot| entity(generations, slot);
        let links = Links::shared(frame, attached, generations);
        // The furniture put where the plan wanted it (D-498), and the seats
        // among it.
        let fitted = colony_core::fittings::fitted(reading.fitted, tiles, &links);
        let seats: Vec<Spot> = fitted
            .values()
            .filter(|&&(fitting, _)| fitting == colony_core::fittings::SEAT)
            .map(|&(_, at)| at)
            .collect();
        // A workshop's store (D-413): what it makes, even what it works
        // too, its outputs, and the rest, its inputs, each thing counted
        // as many as its stack, each in a space of its own. Its outputs
        // full, it is worked at no more till it has room again; its
        // outputs are carried elsewhere; its inputs carried in while it has
        // room for them.
        let items_of = |thing: u32| stacks.get(thing).map(|words| Stack::read(words).count);
        let number_of = |store: u32| {
            reading
                .workshop
                .get(store)
                .map(|words| Workshop::read(words).number)
        };
        // What its recipes make, not what taking a thing apart or mending
        // it gives: else the mason's stone, which a stool broken up gives
        // back, was its output.
        let makes_at = |number: u32, kind: u32| {
            recipes.iter().any(|recipe| {
                recipe.at == number && recipe.makes == kind && !recipe.apart && !recipe.mends
            })
        };
        let output_at = |store: u32, kind: u32| number_of(store).is_some_and(|n| makes_at(n, kind));
        let is_output = |store: u32, item: u32| {
            catalogue
                .kind(item)
                .is_some_and(|kind| output_at(store, kind))
        };
        let held_in = |store: u32, outputs: bool| {
            colony_core::items_in(
                &links
                    .inside(store)
                    .into_iter()
                    .filter(|&item| is_output(store, item) == outputs)
                    .collect::<Vec<_>>(),
                items_of,
            )
        };
        // Whether as many of what a workshop makes lie in its store as
        // crowd it (D-413, D-418): then they are carried out first; it is
        // worked on still, the slower.
        let outputs_full =
            |store: u32| number_of(store).is_some() && held_in(store, true) >= store_out;
        // What a recipe there takes, though it is made there too: kept
        // among its outputs, carried out only once they are full.
        let used_at = |store: u32, kind: u32| {
            number_of(store).is_some_and(|number| {
                recipes.iter().any(|recipe| {
                    recipe.at == number
                        && colony_core::craft::makings(recipe)
                            .iter()
                            .any(|&(of, _)| of == kind)
                })
            })
        };
        // Of what it makes and works too, as many as the largest batch of
        // a recipe there takes (D-418), and how many of it its store holds.
        let batch_at = |store: u32, kind: u32| {
            number_of(store).map_or(0, |number| {
                recipes
                    .iter()
                    .filter(|recipe| recipe.at == number)
                    .flat_map(|recipe| {
                        colony_core::craft::makings(recipe)
                            .iter()
                            .copied()
                            .collect::<Vec<_>>()
                    })
                    .filter(|&(of, _)| of == kind)
                    .map(|(_, count)| count)
                    .max()
                    .unwrap_or(0)
            })
        };
        let kind_held = |store: u32, kind: u32| {
            colony_core::items_in(
                &links
                    .inside(store)
                    .into_iter()
                    .filter(|&item| catalogue.kind(item) == Some(kind))
                    .collect::<Vec<_>>(),
                items_of,
            )
        };
        // How many more of `kind` may be carried into `store`: of an
        // input, as many as its inputs have room for; of an output it works
        // too, as many as make up the largest batch a recipe there takes
        // (D-418). Before, only as many as left its outputs short of full
        // (D-413): ten at most, and a table, of four planks and ten pegs,
        // was never begun.
        let room_of = |store: u32, kind: u32| {
            if output_at(store, kind) {
                if used_at(store, kind) {
                    batch_at(store, kind).saturating_sub(kind_held(store, kind))
                } else {
                    0
                }
            } else {
                store_in.saturating_sub(held_in(store, false))
            }
        };
        let room_for_input =
            |store: u32, kind: u32| number_of(store).is_none() || room_of(store, kind) > 0;
        // The colony's treasury (D-164): its coffers, each where it stands
        // (D-459), the first the treasury's own, on the first level; the
        // coins in each, and in all; its treasurer; and what the colony
        // owes each dwarf.
        let coffers: Vec<(u32, Spot)> = reading
            .coffer
            .slots
            .iter()
            .filter_map(|&coffer| {
                let tile = Tile::read(tiles.get(coffer)?);
                Some((coffer, (tile.x, tile.y, tile.z)))
            })
            .collect();
        let branch = |coffer: u32| {
            reading
                .coffer
                .get(coffer)
                .is_some_and(|words| Coffer::read(words).branch)
        };
        let coffer: Option<(u32, (i32, i32))> = coffers
            .iter()
            .find(|&&(coffer, _)| !branch(coffer))
            .map(|&(coffer, (x, y, _))| (coffer, (x, y)));
        let coin_stack_of = |coffer: u32| -> Option<u32> {
            links
                .inside(coffer)
                .into_iter()
                .find(|&thing| catalogue.is(thing, COIN))
        };
        let coins_of = |coffer: u32| -> u32 {
            links
                .inside(coffer)
                .into_iter()
                .filter_map(|thing| catalogue.count(thing, COIN))
                .fold(0, u32::saturating_add)
        };
        let in_coffer: u32 = coffers
            .iter()
            .map(|&(coffer, _)| coins_of(coffer))
            .fold(0, u32::saturating_add);
        let polity = reading
            .polity
            .values
            .chunks(Polity::WORDS)
            .map(Polity::read)
            .next()
            .unwrap_or_default();
        // Chests and cabinets lying loose, not the coffer (D-167): each,
        // where, on which level, whose it is, and whether it has room.
        let rooms = || {
            common.rooms.get_or_init(|| {
                let chests: Vec<(u32, Spot, Option<u32>, bool)> = stacks
                    .slots
                    .iter()
                    .copied()
                    .filter(|&item| links.of(item).is_some_and(|link| link.how == LOOSE))
                    // Nor a barrel of lamp oil, the colony's (D-454).
                    .filter(|&item| {
                        reading.coffer.get(item).is_none()
                            && !catalogue.is(item, PURSE)
                            && reading.oil.get(item).is_none()
                    })
                    .filter(|&item| {
                        catalogue
                            .entity(catalogue.kind(item).unwrap_or(u32::MAX))
                            .is_some_and(|kind| reading.holds.get(kind).is_some())
                    })
                    .filter_map(|item| {
                        let tile = Tile::read(tiles.get(item)?);
                        let room = containers.get(item).is_some_and(|words| {
                            count(&links.inside(item)) < Container::read(words).capacity
                        });
                        let owner = reading
                            .owner
                            .get(item)
                            .map(|words| Owner::read(words).by.slot);
                        Some((item, (tile.x, tile.y, tile.z), owner, room))
                    })
                    .collect();
                // The rooms there are (D-168), and who lives in each, if anyone:
                // who rents it, or else whose it is (D-169).
                let homes: Vec<(Room, Option<u32>)> = entries(reading.room)
                    .map(|(_, words)| Room::read(words))
                    .map(|room| {
                        let door = room.door.slot;
                        let tenant = reading
                            .lease
                            .get(door)
                            .map(|words| Lease::read(words).tenant.slot);
                        let owner = reading
                            .owner
                            .get(door)
                            .map(|words| Owner::read(words).by.slot);
                        (room, tenant.or(owner))
                    })
                    .collect();
                (chests, homes)
            })
        };
        // Who lives in the room `(x, y, z)` is in, if any does.
        let occupant_at = |(x, y, z): Spot| {
            rooms()
                .1
                .iter()
                .find(|(room, _)| {
                    room.z == z
                        && (room.x0..=room.x1).contains(&x)
                        && (room.y0..=room.y1).contains(&y)
                })
                .and_then(|&(_, occupant)| occupant)
        };
        let balance_of = |slot: u32| {
            reading
                .account
                .get(slot)
                .map_or(0, |words| Account::read(words).balance)
        };
        // Which bodies live, worked out once a frame (D-133).
        let alive_now = Living::shared(frame, &links, healths, vitals);
        // Only parts that work are any use (D-90).
        let whole = |part: u32| works(&links, healths, part);
        let mouth_of = |body| {
            links
                .parts_of(body)
                .iter()
                .copied()
                .find(|&part| mouths.get(part).is_some() && whole(part))
        };
        let hands_of = |body| -> Vec<u32> {
            links
                .parts_of(body)
                .iter()
                .copied()
                .filter(|&part| hands.get(part).is_some() && whole(part))
                .collect()
        };
        // How many things one worn holds: none more, its seams going
        // (D-525).
        let room_in = |thing: u32| {
            if worn.spent(&catalogue, thing) {
                return 0;
            }
            containers
                .get(thing)
                .map_or(0, |words| Container::read(words).capacity)
        };
        // Where a dwarf keeps its coins (D-174): a purse of its own it
        // carries, in a hand or in a pack, or else the pack it wears.
        let wallet_of = |body: u32| -> Option<u32> {
            let worn: Vec<u32> = links
                .worn(body)
                .into_iter()
                .filter(|&pack| containers.get(pack).is_some() && !catalogue.is_belt(pack))
                .collect();
            // Its pockets before its pack, coins being small (D-526), while
            // there are some there or room.
            let pocket = worn.iter().copied().find(|&it| {
                let inside = links.inside(it);
                catalogue.has_pockets(it)
                    && (inside.iter().any(|&thing| catalogue.is(thing, COIN))
                        || count(&inside) < room_in(it))
            });
            let mut packs = worn.iter().copied().filter(|&it| catalogue.is_pack(it));
            let mine = |item: u32| {
                reading
                    .owner
                    .get(item)
                    .is_some_and(|words| Owner::read(words).by.slot == body)
            };
            hands_of(body)
                .into_iter()
                .filter_map(|hand| links.held_by(hand))
                .chain(worn.iter().flat_map(|&pack| links.inside(pack)))
                .find(|&item| catalogue.is(item, PURSE) && mine(item))
                .or(pocket)
                .or_else(|| packs.next())
        };
        // Whether a coin would go in there (D-489): beside coins, or with
        // a place free. With none, whoever held one out to it stood by it
        // for good, and paid nobody else.
        let coin_fits = |body: u32, beside: usize| {
            wallet_of(body).is_some_and(|wallet| {
                let inside = links.inside(wallet);
                inside.iter().any(|&thing| catalogue.is(thing, COIN))
                    || containers.get(wallet).is_some_and(|words| {
                        count(&inside).saturating_add(u32::try_from(beside).unwrap_or(u32::MAX))
                            < Container::read(words).capacity
                    })
            })
        };
        // What it may put down to be rid of the weight or for the room.
        let laid_down = |thing: u32, eating: bool| {
            !catalogue.is_skin(thing)
                && !catalogue.edible(thing)
                && catalogue.digs(thing).is_none()
                // Blocks it fetched to build with it keeps (D-125),
                // but while it would eat: too laden to bear its
                // food, it puts them down (D-226). Its coins it
                // never drops (D-175).
                && (eating || !catalogue.is(thing, STONE_BLOCK))
                && !catalogue.is(thing, COIN)
                // Nor a key to anything: dropped, its lock is shut
                // to all (D-260).
                && reading.opens.get(thing).is_none()
        };
        // Whether its pay can go somewhere (D-525): with room for a coin,
        // or for something it would put down to make some. One with a pack
        // of one place, its flask in it, stood by the coffer for good.
        let can_be_paid = |body: u32| {
            coin_fits(body, 0)
                || wallet_of(body).is_some_and(|wallet| {
                    links
                        .inside(wallet)
                        .iter()
                        .any(|&thing| laid_down(thing, false))
                })
        };
        // The coins a dwarf carries, by touch: in its purse and its packs.
        let coins_carried = |body: u32| -> Vec<u32> {
            let mut boxes: Vec<u32> = links
                .worn(body)
                .into_iter()
                .filter(|&pack| containers.get(pack).is_some())
                .chain(
                    hands_of(body)
                        .into_iter()
                        .filter_map(|hand| links.held_by(hand)),
                )
                .filter(|&item| containers.get(item).is_some())
                .collect();
            let inner: Vec<u32> = boxes
                .iter()
                .flat_map(|&pack| links.inside(pack))
                .filter(|&item| containers.get(item).is_some())
                .collect();
            boxes.extend(inner);
            boxes
                .into_iter()
                .flat_map(|container| links.inside(container))
                .filter(|&item| catalogue.is(item, COIN))
                .collect()
        };
        // What a body has eaten and not yet digested.
        let digesting = |body| -> u32 {
            links
                .parts_of(body)
                .iter()
                .copied()
                .filter(|&part| stomachs.get(part).is_some())
                .filter_map(|part| energies.get(part).map(|words| Energy::read(words).amount))
                .fold(0, u32::saturating_add)
        };
        // The room in a body's stomach: full, what is in its mouth stays
        // there until it has digested some (D-208).
        let stomach_room = |body| -> u32 {
            links
                .parts_of(body)
                .iter()
                .copied()
                .filter(|&part| stomachs.get(part).is_some())
                .filter_map(|part| energies.get(part).map(Energy::read))
                .map(|stomach| stomach.most.saturating_sub(stomach.amount))
                .fold(0, u32::saturating_add)
        };
        // The pools, each with its level: the surface's, and those in the
        // caves below (D-151).
        let pools: Vec<(u32, Spot)> = pool_marks
            .slots
            .iter()
            .filter_map(|&slot| {
                let tile = Tile::read(tiles.get(slot)?);
                Some((slot, (tile.x, tile.y, tile.z)))
            })
            .collect();
        let water_most = |slot: u32| {
            let water = reading.water.get(slot).map(Water::read);
            water.map_or(0, |water| water.most)
        };
        let water_in = |slot: u32| {
            waters
                .get(slot)
                .map_or(0, |words| Water::read(words).amount)
        };
        // Where a pool, a well or a cistern lies.
        let pool_tiles: BTreeSet<Spot> = reading
            .pool
            .slots
            .iter()
            .filter_map(|&slot| tiles.get(slot).map(Tile::read))
            .map(|tile| (tile.x, tile.y, tile.z))
            .collect();
        // The water lying on the floor, each puddle where it lies (D-219).
        let puddles: Vec<(u32, Spot)> = reading
            .puddle
            .slots
            .iter()
            .filter(|&&slot| water_in(slot) > 0)
            .filter_map(|&slot| {
                let tile = Tile::read(tiles.get(slot)?);
                Some((slot, (tile.x, tile.y, tile.z)))
            })
            .collect();
        // The blood lying on the floor, each where it lies, to scrub up
        // (D-433): a pool, lying longer than `scrub_left`, not a drop
        // that dries of itself soon (D-443).
        let scrub_left = tuned_u32("scrub_left")?;
        let bloods: Vec<(u32, Spot)> = colony_core::injury::messes(reading.blood)
            .filter(|&slot| {
                let blood = reading.blood.get(slot).map(Blood::read);
                blood.is_some_and(|it| it.left > scrub_left)
            })
            .filter_map(|slot| {
                let tile = Tile::read(tiles.get(slot)?);
                Some((slot, (tile.x, tile.y, tile.z)))
            })
            .collect();
        // The earth, where water poured out on the surface goes (D-219).
        let earth = reading
            .earth
            .slots
            .iter()
            .copied()
            .find(|&slot| waters.get(slot).is_some());
        // What a thing of a kind soaks up, if anything (D-218).
        let soaks_of = |item: u32| {
            let kind = catalogue.entity(catalogue.kind(item)?)?;
            reading.soaks.get(kind).map(Soaks::read)
        };
        // What a kind does, by its entity in the catalogue: what one thing
        // of it fetches, how it cheers, and whether it is a bed (D-120 to
        // D-122).
        let does = |column: ColumnRef<'a>, kind: u32| -> Option<&'a [u32]> {
            catalogue.entity(kind).and_then(|slot| column.get(slot))
        };
        let coins_for =
            |kind: u32| does(reading.worth, kind).map_or(0, |words| Worth::read(words).coins);
        let cheer =
            |kind: u32| does(reading.cheer, kind).map_or(0, |words| Cheer::read(words).amount);
        let is_bed = |kind: u32| does(beds, kind).is_some();
        let bed_thing = |item: u32| catalogue.kind(item).is_some_and(is_bed);
        // What is offered (D-161): each thing with an Offer, and each
        // thing lying loose of a kind whose entity has one, by the set of
        // places it is one of, with where it is.
        let at = |slot: u32| {
            let tile = Tile::read(tiles.get(slot)?);
            Some((tile.x, tile.y, tile.z))
        };
        let offered = || {
            common.offered.get_or_init(|| {
                let mut offered: BTreeMap<u32, Vec<(u32, Spot)>> = BTreeMap::new();
                for (slot, words) in entries(reading.offer) {
                    if let Some(spot) = at(slot) {
                        offered
                            .entry(Offer::read(words).set)
                            .or_default()
                            .push((slot, spot));
                    }
                }
                for &item in stacks.slots {
                    let set = catalogue
                        .kind(item)
                        .and_then(|kind| does(reading.offer, kind))
                        .map(|words| Offer::read(words).set);
                    let loose = links.of(item).is_some_and(|link| link.how == LOOSE);
                    if let Some((set, spot)) = set.filter(|_| loose).zip(at(item)) {
                        offered.entry(set).or_default().push((item, spot));
                    }
                }
                offered
            })
        };
        // What every dwarf's mind works out alike from the frozen world,
        // once a frame for `think`, all its chunks, and `tasks` (D-133).
        let view = || {
            common.view.get_or_init(|| {
                let beds = || {
                    // The colony's beds: those it was built with, and those set
                    // down on the first level (D-122).
                    let mut bed_at = tiles_of(beds.slots, tiles);
                    bed_at.extend(
                        stacks
                            .slots
                            .iter()
                            .copied()
                            .filter(|&item| {
                                bed_thing(item)
                                    && links.of(item).is_some_and(|link| link.how == LOOSE)
                            })
                            .filter_map(|item| {
                                let tile = Tile::read(tiles.get(item)?);
                                (tile.z == 0).then_some((item, (tile.x, tile.y)))
                            }),
                    );
                    let beds_made = stacks.slots.iter().filter(|&&item| bed_thing(item)).count();
                    let all_beds = tiles_of(beds.slots, tiles).len().saturating_add(beds_made);
                    Piece::Beds(bed_at, all_beds)
                };
                // What each dwarf heard said lately, and whose cries for help
                // (D-92).
                let called = || {
                    let now = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
                    Piece::Called(
                        heards
                            .values
                            .chunks(Heard::WORDS)
                            .map(Heard::read)
                            .filter(|heard| {
                                heard.topic == HELP && now.wrapping_sub(heard.said) <= called
                            })
                            .map(|heard| (heard.who.slot, heard.speaker.slot))
                            .collect(),
                    )
                };
                // What each dwarf remembers, by who remembers it (D-78).
                let minds = || {
                    // Their rows, grouped by counting, none copied (D-455).
                    Piece::Minds(common_components::grouped::Grouped::by(
                        memories.values,
                        Recall::WORDS,
                        |row| Recall::read(row).who.slot,
                    ))
                };
                // What each feels for each other, as `feel` left it (D-82).
                let bonds = || {
                    let held: Vec<(u32, u32, u32, i32)> = regards
                        .slots
                        .iter()
                        .zip(regards.values.chunks(Regard::WORDS))
                        .map(|(&slot, words)| {
                            let regard = Regard::read(words);
                            (slot, regard.who.slot, regard.whom.slot, regard.warmth)
                        })
                        .collect();
                    Piece::Bonds(colony_core::feel::Bonds::of(&held))
                };
                // Every thing lying loose, where, and its kind; not what is
                // fitted, which is no stock nor load (D-498).
                let loose = || {
                    Piece::Loose(
                        stacks
                            .slots
                            .iter()
                            .copied()
                            .filter(|&item| links.of(item).is_some_and(|link| link.how == LOOSE))
                            // Nor a seed sown, taking root (D-454).
                            .filter(|&item| reading.sown.get(item).is_none())
                            .filter(|item| !fitted.contains_key(item))
                            .filter_map(|item| {
                                let tile = Tile::read(tiles.get(item)?);
                                Some((item, (tile.x, tile.y, tile.z), catalogue.kind(item)?))
                            })
                            .collect(),
                    )
                };
                // What each heard offered and wanted lately (D-139).
                let deals = || {
                    let now = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
                    let mut heard: BTreeMap<u32, Vec<Heard>> = BTreeMap::new();
                    let mut wanted: BTreeMap<u32, u32> = BTreeMap::new();
                    let recent =
                        heards
                            .values
                            .chunks(Heard::WORDS)
                            .map(Heard::read)
                            .filter(|heard| {
                                (heard.topic == OFFER || heard.topic == WANT)
                                    && now.wrapping_sub(heard.said) <= deal_heard
                            });
                    for one in recent {
                        if let Some(kind) = reading
                            .kind
                            .get(one.about.slot)
                            .map(|words| Kind::read(words).number)
                            .filter(|_| one.topic == WANT)
                        {
                            let bid = wanted.entry(kind).or_insert(0);
                            *bid = (*bid).max(u32::try_from(one.feeling).unwrap_or(0));
                        }
                        heard.entry(one.who.slot).or_default().push(one);
                    }
                    Piece::Deals(heard, wanted)
                };
                // Each piece in turn, on one thread (D-239): side by side
                // (D-136), starting the threads cost more than the pieces,
                // but in a crowd, whose memories are many (D-455).
                let crowd = memories.slots.len() > CROWD_ROWS;
                let together = if crowd { 1 } else { 6 };
                let pieces = antwika_domain::cores::side_by_side(
                    &[0_u8, 1, 2, 3, 4, 5],
                    together,
                    |&piece| match piece {
                        0 => beds(),
                        1 => called(),
                        2 => minds(),
                        3 => bonds(),
                        4 => deals(),
                        _ => loose(),
                    },
                );
                let mut view = View::default();
                for piece in pieces {
                    match piece {
                        Piece::Beds(bed_at, all_beds) => {
                            (view.bed_at, view.all_beds) = (bed_at, all_beds)
                        }
                        Piece::Called(called) => view.called = called,
                        Piece::Minds(minds) => view.minds = minds,
                        Piece::Bonds(bonds) => view.bonds = bonds,
                        Piece::Loose(loose) => view.loose = loose,
                        Piece::Deals(deals, wanted) => {
                            (view.deals, view.wanted_aloud) = (deals, wanted)
                        }
                    }
                }
                view
            })
        };
        let stall = tiles_of(markets.slots, tiles)
            .into_iter()
            .next()
            .and_then(|(slot, tile)| {
                let market = Market::read(markets.get(slot)?);
                let stock = count(&links.inside(market.larder.slot));
                Some(Stall {
                    tile,
                    market,
                    stock,
                })
            });
        let till = stall.map_or(Entity::NONE, |stall| stall.market.till);
        // The coins in the till, and whether the trader's hands hold some
        // on the way to a seller (D-121).
        let in_till: u32 = links
            .inside(till.slot)
            .into_iter()
            .filter_map(|stack| catalogue.count(stack, COIN))
            .fold(0, u32::saturating_add);
        // The stall's keepers: a trader that is no dwarf, always behind it,
        // and the dwarves whose job it is (D-138).
        let keepers: Vec<u32> = traders
            .slots
            .iter()
            .copied()
            .filter(|&trader| reading.role.get(trader).is_none())
            .chain(
                reading
                    .role
                    .slots
                    .iter()
                    .zip(reading.role.values.chunks(Role::WORDS))
                    .filter(|(_, words)| trades::holds(Role::read(words).held, roles::TRADER))
                    .map(|(&slot, _)| slot),
            )
            .collect();
        let trader_pays = keepers.iter().any(|&trader| {
            hands_of(trader).into_iter().any(|hand| {
                links
                    .held_by(hand)
                    .is_some_and(|item| catalogue.is(item, COIN))
            })
        });
        // The wares in the till, each its kind, and how many of each it
        // holds (D-138).
        let ware_items: Vec<(u32, u32)> = links
            .inside(till.slot)
            .into_iter()
            .filter_map(|item| Some((item, catalogue.kind(item)?)))
            .filter(|&(_, kind)| kind != COIN)
            .collect();
        let mut held_of: BTreeMap<u32, u32> = BTreeMap::new();
        for &(item, kind) in &ware_items {
            let held = held_of.entry(kind).or_insert(0);
            *held =
                held.saturating_add(stacks.get(item).map_or(1, |words| Stack::read(words).count));
        }
        // What the trader pays for one of a kind, holding `held` of it: its
        // worth, less the more it holds; and what it asks for one it holds,
        // what it would pay holding one fewer, and a coin (D-138).
        let trader = colony_core::prices::Trader {
            glut: tuned_u32("glut")?,
            coins: in_till,
            purse: tuned_u32("purse")?,
            rich_purses: tuned_u32("rich_purses")?,
            dear_most: tuned_u32("dear_most")?,
        };
        let paying_for = |kind: u32, held: u32| trader.offer(coins_for(kind), held);
        let offer = |kind: u32| paying_for(kind, held_of.get(&kind).copied().unwrap_or(0));
        let ask = |kind: u32| trader.ask(coins_for(kind), held_of.get(&kind).copied().unwrap_or(0));
        // What a stack of things fetches all told, now.
        let fetches = |item: u32| {
            catalogue.kind(item).map_or(0, |kind| {
                let count = stacks.get(item).map_or(0, |words| Stack::read(words).count);
                offer(kind).saturating_mul(count)
            })
        };
        // The food in the workshops' stores, each on the first level, with
        // the energy it holds and how it cheers (D-120).
        // Those in a store to be taken apart too (D-296).
        let stored_food: Vec<(u32, Spot, u32, u32)> = all_shops
            .iter()
            .map(|&(_, store, at)| (store, at))
            .chain(apart_stores.iter().copied())
            .flat_map(|(store, at)| {
                links
                    .inside(store)
                    .into_iter()
                    .filter(|&item| catalogue.edible(item))
                    .map(move |item| (item, at))
            })
            .map(|(item, at)| {
                let energy = energies
                    .get(item)
                    .map_or(0, |words| Energy::read(words).amount);
                (item, at, energy, catalogue.kind(item).map_or(0, cheer))
            })
            .collect();
        let Columns {
            dwarves,
            destinations,
            grips,
            drinks,
            lies,
            thoughts_out,
            errands,
            mut barters,
            callings,
            pours,
            waries,
            mut shoves,
        } = columns;
        // The picks dwarves work with, as they were (D-142).
        let in_use: BTreeSet<u32> = dwarves
            .entries()
            .map(|(_, words)| Mind::read(words).tool.slot)
            .collect();
        // The games dwarves were playing, another may join (D-143): who
        // plays, with what, and what it gives.
        let games_on: Vec<(u32, u32, Pastime)> = dwarves
            .entries()
            .filter_map(|(slot, words)| {
                let dwarf = Mind::read(words);
                let pastime = unwind::pastime_of(&catalogue, reading.pastime, dwarf.aid.slot)?;
                // Only one who carries the game plays it, not one who joined.
                let carries = links.root(dwarf.aid.slot).0 == slot;
                (dwarf.task == UNWIND
                    && dwarf.working
                    && carries
                    && pastime.kind == unwind::TOGETHER)
                    .then_some((slot, dwarf.aid.slot, pastime))
            })
            .collect();
        // What each would trade, as it was (D-139, D-140).
        let barter_of: BTreeMap<u32, Barter> = barters
            .as_deref_mut()
            .map(|barters| {
                barters
                    .entries()
                    .map(|(slot, words)| (slot, Barter::read(words)))
                    .collect()
            })
            .unwrap_or_default();
        // Whether the stall is kept: by a trader that is no dwarf, or by
        // a dwarf whose job it is at work behind it (D-138); a stall
        // nobody keeps neither sells nor buys.
        let tended = keepers.iter().any(|&keeper| {
            reading.role.get(keeper).is_none()
                || value_mut(dwarves, keeper)
                    .map(|words| Mind::read(words))
                    .is_some_and(|dwarf| dwarf.task == TEND && dwarf.working)
        });
        // The wares other dwarves are buying, each the first's.
        let mut bought_by: BTreeMap<u32, u32> = BTreeMap::new();
        for (slot, words) in dwarves.entries() {
            let dwarf = Mind::read(words);
            if dwarf.task == BUY || dwarf.task == DEAL {
                bought_by.entry(dwarf.aid.slot).or_insert(slot);
            }
        }
        // The ground of every level (D-84, D-116): where it can stand,
        // its rock and ore, and its air, which nothing stands on; and the
        // stairs between levels.
        let place_of = |slot: u32| {
            let tile = Tile::read(tiles.get(slot)?);
            Some((tile.x, tile.y, tile.z))
        };
        // What a grown dwarf has none of, as the kinds made for one to fit
        // itself out with (D-516): a pack, a belt, a flask, and a pick, on
        // its body or its tool wherever it left it.
        let dwarves_slots: &[u32] = dwarves.slots;
        let tools: BTreeMap<u32, Entity> = dwarves
            .entries()
            .map(|(slot, words)| (slot, Mind::read(words).tool))
            .collect();
        // Whether the colony has money: a coffer, or a coin (D-521).
        let money = !reading.coffer.slots.is_empty()
            || stacks.slots.iter().any(|&thing| catalogue.is(thing, COIN));
        // Only once a workshop that makes it stands.
        let made_here = |kind: u32| {
            recipes
                .iter()
                .any(|recipe| recipe.makes == kind && workshops.contains_key(&recipe.at))
        };
        let gear_lacked = |body: u32| -> Vec<u32> {
            use content::kinds::{BARK_BELT, BARK_PACK, STONE_PICK, WOODEN_FLASK};
            if !alive_now.lives(body) || reading.youth.get(body).is_some() {
                return Vec::new();
            }
            let worn: Vec<u32> = links
                .worn(body)
                .into_iter()
                .filter(|&thing| containers.get(thing).is_some())
                .collect();
            let has: Vec<u32> = hands_of(body)
                .into_iter()
                .filter_map(|hand| links.held_by(hand))
                .chain(worn.iter().flat_map(|&thing| links.inside(thing)))
                .collect();
            let tool = tools.get(&body).is_some_and(|&tool| tool != Entity::NONE);
            [
                (
                    BARK_PACK,
                    worn.iter()
                        .any(|&it| catalogue.is_pack(it) && room_in(it) > 0),
                ),
                (
                    BARK_BELT,
                    worn.iter()
                        .any(|&it| catalogue.is_belt(it) && room_in(it) > 0),
                ),
                (WOODEN_FLASK, has.iter().any(|&it| catalogue.is_skin(it))),
                (
                    STONE_PICK,
                    tool || has.iter().any(|&it| catalogue.digs(it).is_some()),
                ),
            ]
            .into_iter()
            .filter(|&(_, has)| !has)
            .map(|(kind, _)| kind)
            .collect()
        };
        // What a dwarf that came with nothing may fit itself out with
        // (D-516): what lies in a workshop's store, nobody's, each with its
        // kind and where; and who is fetching which.
        let fits_out = |kind: u32| {
            (does(reading.garb, kind).is_some() && does(reading.holds, kind).is_some())
                || colony_core::catalogue::is_skin(kind)
                || catalogue.pick(kind).is_some()
                || does(reading.tool, kind).is_some()
        };
        let outfits: Vec<(u32, u32, Spot)> = reading
            .workshop
            .slots
            .iter()
            .filter_map(|&store| Some((store, place_of(store)?)))
            .flat_map(|(store, at)| links.inside(store).into_iter().map(move |item| (item, at)))
            .filter(|&(item, _)| reading.owner.get(item).is_none())
            .filter_map(|(item, at)| Some((item, catalogue.kind(item)?, at)))
            .filter(|&(item, kind, _)| {
                // Not one worn through (D-525).
                fits_out(kind) && (!catalogue.carries(item) || room_in(item) > 0)
            })
            .collect();
        let fetched_by: BTreeMap<u32, u32> = dwarves
            .entries()
            .map(|(slot, words)| (slot, Mind::read(words)))
            .filter(|(_, dwarf)| dwarf.task == OUTFIT)
            .map(|(slot, dwarf)| (dwarf.aid.slot, slot))
            .collect();
        let stairs: Vec<Spot> = reading
            .stair
            .slots
            .iter()
            .filter_map(|&slot| place_of(slot))
            .collect();
        let new_ground = || Ground {
            grid: Grid::new(width, height),
            rock: Vec::new(),
            ore: TileMap::new(width, height),
            air: TileMap::new(width, height),
            order: TileMap::new(width, height),
        };
        let ground = || {
            common.ground.get_or_init(|| {
                // The ground of every level and its regions, each kept between
                // ticks while what it is made of is as it was (D-133): its chunks,
                // lodes, air and solid things, by level, so that mining a tile
                // works out its level again, not every level of the earth (D-150).
                let solid_at: Vec<Spot> = solids
                    .slots
                    .iter()
                    .filter_map(|&slot| place_of(slot))
                    .collect();
                // Whatever it is made of unchanged since the last tick worked out,
                // every level is as it was (D-239); else only the levels a row
                // or a solid thing differs on are worked out again (D-455).
                let made_now = [chunks, lodes, reading.air];
                let (changed, (mut kept_ground, mut kept_regions)) =
                    GROUNDS.with(lineage, |kept| {
                        (
                            kept.last.changed(&made_now, &solid_at),
                            kept.last.levels.clone(),
                        )
                    });
                let kept = if changed.as_ref().is_some_and(BTreeSet::is_empty) {
                    (kept_ground, kept_regions)
                } else {
                    // The levels there are: the surface, and each with a chunk
                    // or a solid thing on it.
                    let on_level = |words: &[u32]| words.get(2).copied().unwrap_or(0).cast_signed();
                    let present: BTreeSet<i32> = std::iter::once(0)
                        .chain(
                            made_now
                                .iter()
                                .flat_map(|&column| entries(column))
                                .map(|(_, words)| on_level(words)),
                        )
                        .chain(solid_at.iter().map(|&(_, _, z)| z))
                        .collect();
                    let stale: Vec<i32> = present
                        .iter()
                        .copied()
                        .filter(|z| {
                            changed.as_ref().is_none_or(|changed| changed.contains(z))
                                || !kept_ground.contains_key(z)
                        })
                        .collect();
                    let fresh = |z: &i32| present.contains(z) && stale.binary_search(z).is_err();
                    kept_ground.retain(|z, _| fresh(z));
                    kept_regions.retain(|z, _| fresh(z));
                    let mut built: BTreeMap<i32, Ground> =
                        stale.iter().map(|&z| (z, new_ground())).collect();
                    let of_stale = |column| on_levels(column, &stale);
                    for (slot, (x, y, z)) in bits_in(of_stale(chunks), 4) {
                        let level = built.entry(z).or_insert_with(new_ground);
                        level.order.insert((x, y), level.rock.len());
                        level.rock.push((slot, (x, y)));
                        level.grid.set_blocked((x, y), true);
                    }
                    for (_, (x, y, z)) in bits_in(of_stale(lodes), 3) {
                        built.entry(z).or_insert_with(new_ground).ore.mark((x, y));
                    }
                    for (_, (x, y, z)) in bits_in(of_stale(reading.air), 3) {
                        let level = built.entry(z).or_insert_with(new_ground);
                        level.air.mark((x, y));
                        level.grid.set_blocked((x, y), true);
                    }
                    for &(x, y, z) in &solid_at {
                        if let Some(level) = built.get_mut(&z) {
                            level.grid.set_blocked((x, y), true);
                        }
                    }
                    // Built outside the memo's lock, so that worlds run side
                    // by side do not wait on each other.
                    for (z, level) in built {
                        kept_regions.insert(z, std::sync::Arc::new(level.grid.regions()));
                        kept_ground.insert(z, std::sync::Arc::new(level));
                    }
                    // Every level there is is kept or built.
                    debug_assert!(kept_ground.keys().eq(present.iter()));
                    debug_assert!(kept_regions.keys().eq(present.iter()));
                    let levels: Levels = (kept_ground, kept_regions);
                    // Kept with what they are made of, at once: another
                    // system asking meanwhile was told the same levels
                    // differ, and builds the same.
                    GROUNDS.with(lineage, |kept| {
                        kept.last.put(&made_now, &solid_at, levels.clone());
                    });
                    levels
                };
                // Whether a level has rock left to mine, inside the border.
                // Worked out once a run, not once a dwarf (D-135).
                let rock_levels: BTreeSet<i32> = kept
                    .0
                    .iter()
                    .filter(|(_, level)| {
                        level.rock.iter().any(|&(_, (x, y))| {
                            x > 0
                                && y > 0
                                && x < width.saturating_sub(1)
                                && y < height.saturating_sub(1)
                        })
                    })
                    .map(|(&z, _)| z)
                    .collect();
                (kept, rock_levels)
            })
        };
        let mut asked: Vec<(u32, Grip)> = Vec::new();
        // Dwarves at the stall that have paid and hold out an empty hand.
        let mut buyers: Vec<(u32, Option<u32>)> = Vec::new();
        // The dwarves keeping the stall, each with the hand it serves with.
        let mut tending: Vec<(u32, u32, u32)> = Vec::new();
        // Deals paid in full: each seller, the thing and the buyer's pack.
        let mut handing: Vec<(u32, u32, u32)> = Vec::new();
        // Dwarves at the stall that have sold it something and hold out an
        // empty hand for what they are owed (D-121).
        let mut sellers: Vec<(u32, u32)> = Vec::new();
        // The dead drawn along by those who lay them to rest (D-524).
        let mut drawn: Vec<(u32, Shove)> = Vec::new();
        let inner = |(x, y): (i32, i32)| {
            x > 0 && y > 0 && x < width.saturating_sub(1) && y < height.saturating_sub(1)
        };
        // Whether a thing is of a kind, and how many coins a stack of them
        // holds, if it is one (D-106).
        let is = |kind: u32, item: Option<u32>| item.is_some_and(|item| catalogue.is(item, kind));
        let coin = |item: Option<u32>| item.and_then(|item| catalogue.count(item, COIN));
        // A seed sown is no food (D-454).
        let food = |item: u32| catalogue.edible(item) && reading.sown.get(item).is_none();
        // Where every dwarf is headed, so two do not pick the same tile.
        let claimed: Vec<(u32, Spot)> = destinations
            .slots
            .iter()
            .zip(destinations.values.chunks(Destination::WORDS))
            .map(|(&slot, words)| (slot, Destination::read(words)))
            .filter(|(_, destination)| destination.set)
            .map(|(slot, destination)| (slot, (destination.x, destination.y, destination.z)))
            .collect();
        // The claims by tile, on its level and on any: the first by slot
        // to claim it, so that a dwarf asks once, not of every other
        // (D-135); and a body asleep claims the tile it lies on, before
        // any headed there (D-467).
        let abed: Vec<(u32, Spot)> = rests
            .slots
            .iter()
            .zip(rests.values.chunks(Rest::WORDS))
            .filter(|(_, words)| Rest::read(words).asleep)
            // Where it stands: a body has no Tile. Asked for that, no
            // sleeper was ever found, nor its bed taken for its own.
            .filter_map(|(&slot, _)| {
                let walker = Walker::read(walkers.get(slot)?);
                Some((slot, (walker.x, walker.y, walker.z)))
            })
            .collect();
        let (claims, claims_across) = choice::claims(&claimed, &abed);
        // Whether one but `slot` claims a tile: of several, the first's
        // (D-449).
        let by_another =
            |claim: Option<&u32>, slot: u32| choice::claimed_by_another(claim.copied(), slot);
        // Each dwarf's role (D-124), and the colony's plan and its marks
        // (D-125): the rock to dig, the beds' places, the workshops' sites.
        // Each dwarf's roles, a bit each (D-152); with none, a miner's.
        let role_of = |slot: u32| trades::held(reading.role, slot);
        let plan = reading
            .plan
            .values
            .chunks(Plan::WORDS)
            .map(Plan::read)
            .next()
            .unwrap_or_default();
        // And before there is a drafting table, while one is marked: its
        // founders build it (D-415).
        let founding = !entries(reading.workshop)
            .any(|(_, words)| Workshop::read(words).number == DRAFTING_TABLE)
            && entries(reading.mark).any(|(_, words)| {
                let mark = Mark::read(words);
                mark.kind == SITE_MARK && mark.what == DRAFTING_TABLE
            });
        let planning = plan.active || founding;
        let marks: Vec<(u32, Mark, Spot)> = entries(reading.mark)
            .filter_map(|(slot, words)| Some((slot, Mark::read(words), place_of(slot)?)))
            .collect();
        // The tiles of the plan's sites and beds' places, and its walls
        // and the doors of rooms walled, which every builder's mind asks of
        // every site, worked out once (D-228, D-239): a door is walled
        // with a wall marked round its room's middle.
        let site_spots: BTreeSet<Spot> = marks
            .iter()
            .filter(|(_, mark, _)| to_build_at(mark.kind))
            .map(|&(_, _, at)| at)
            .collect();
        // The colony's cell (D-331), the room the colony chose, and whether
        // a place lies in it.
        let cell_rect: Option<(i32, i32, i32, i32, i32)> = entries(reading.room)
            .map(|(_, words)| Room::read(words))
            .find(|room| room.door == polity.cell && polity.cell != Entity::NONE)
            .map(|room| (room.x0, room.y0, room.x1, room.y1, room.z));
        let in_cell = |(x, y, z): Spot| {
            cell_rect.is_some_and(|(x0, y0, x1, y1, cz)| {
                z == cz && (x0..=x1).contains(&x) && (y0..=y1).contains(&y)
            })
        };
        // Whether a thing at `at` lies beside a place the plan marks to
        // build at, on its level: blocks set down there for it (D-320).
        let by_a_site = |at: Spot| {
            site_spots
                .iter()
                .any(|&(x, y, z)| z == at.2 && x.abs_diff(at.0).max(y.abs_diff(at.1)) <= site_reach)
        };
        let walled_marks: BTreeSet<u32> = marks
            .iter()
            .filter(|&&(_, kind, (x, y, z))| {
                let way = usize::try_from(kind.what).unwrap_or(0);
                let into = colony_core::plan::INTO
                    .get(way)
                    .copied()
                    .unwrap_or_default();
                let (mx, my, mz) = colony_core::plan::room_middle((x, y, z), into);
                kind.kind == WALL_MARK
                    || (kind.kind == DOOR_MARK
                        && marks.iter().any(|&(_, other, (wx, wy, wz))| {
                            other.kind == WALL_MARK
                                && wz == mz
                                && wx.abs_diff(mx) <= 2
                                && wy.abs_diff(my) <= 2
                        }))
            })
            .map(|&(mark, ..)| mark)
            .collect();
        // Whose a mark is, a dwarf's that lives (D-504): what it drew for
        // itself, nobody else builds or digs.
        let drawn_by: BTreeMap<u32, u32> = marks
            .iter()
            .filter_map(|&(mark, ..)| {
                let by = Owner::read(reading.owner.get(mark)?).by;
                (alive(generations, by) && alive_now.lives(by.slot)).then_some((mark, by.slot))
            })
            .collect();
        let to_dig: BTreeSet<Spot> = marks
            .iter()
            .filter(|(slot, mark, _)| mark.kind == DIG_MARK && !drawn_by.contains_key(slot))
            .map(|&(_, _, at)| at)
            .collect();
        let own_digs: Vec<(u32, Spot)> = marks
            .iter()
            .filter(|(_, mark, _)| mark.kind == DIG_MARK)
            .filter_map(|&(mark, _, at)| Some((*drawn_by.get(&mark)?, at)))
            .collect();
        // What the colony knows of its ground: a dwarf weighs no place
        // under fog, as it knows nothing there (D-293).
        let seen: BTreeMap<Spot, &[u32]> = entries(reading.known)
            .map(|(_, words)| {
                let at = (
                    words[0].cast_signed(),
                    words[1].cast_signed(),
                    words[2].cast_signed(),
                );
                (at, words)
            })
            .collect();
        let knows = |(x, y): (i32, i32), z: i32| {
            seen.get(&chunk_of((x, y, z)))
                .and_then(|words| {
                    words.get(
                        usize::try_from(y.rem_euclid(SIDE))
                            .unwrap_or(0)
                            .saturating_add(3),
                    )
                })
                .is_some_and(|row| row >> x.rem_euclid(SIDE) & 1 == 1)
        };
        let prints = blueprints(reading.blueprint);
        // A workshop's parts (D-414): whether a thing of `kind` at `at`
        // lies beside a site that takes it, kept there for its builder;
        // and what each site lacks of them lying beside it, in the plan's
        // turn: each its mark, where, the kind and how many more.
        let for_a_site = |at: Spot, kind: u32| {
            marks.iter().any(|&(_, mark, (x, y, z))| {
                z == at.2
                    && x.abs_diff(at.0).max(y.abs_diff(at.1)) <= site_reach
                    && parts_for(&mark, &prints).iter().any(|&(of, _)| of == kind)
            })
        };
        let lacking_kept: std::sync::OnceLock<Vec<(u32, Spot, u32, u32)>> =
            std::sync::OnceLock::new();
        let lacking = || {
            lacking_kept.get_or_init(|| {
                let mut sites: Vec<&(u32, Mark, Spot)> = marks.iter().collect();
                sites.sort_by_key(|&&(slot, mark, _)| (build_turn(&mark), slot));
                sites
                    .into_iter()
                    .flat_map(|&(slot, mark, (x, y, z))| {
                        parts_for(&mark, &prints)
                            .into_iter()
                            .filter_map(move |(kind, count)| {
                                let lying = view()
                                    .loose
                                    .iter()
                                    .filter(|&&(item, (lx, ly, lz), of)| {
                                        of == kind
                                            && reading.coffer.get(item).is_none()
                                            && lz == z
                                            && lx.abs_diff(x).max(ly.abs_diff(y)) <= site_reach
                                    })
                                    .map(|&(item, ..)| {
                                        stacks.get(item).map_or(1, |words| Stack::read(words).count)
                                    })
                                    .fold(0, u32::saturating_add);
                                (lying < count)
                                    .then(|| (slot, (x, y, z), kind, count.saturating_sub(lying)))
                            })
                    })
                    .collect()
            })
        };
        // The gear somebody lacks that lies ready for nobody (D-516).
        let gear_wanted: BTreeSet<u32> = dwarves_slots
            .iter()
            .flat_map(|&body| gear_lacked(body))
            .filter(|&kind| made_here(kind))
            .collect();
        let awaited = |kind: u32| lacking().iter().any(|&(.., of, _)| of == kind);
        // The parts the sites lack more of than lie in stores or about
        // (D-414): wanted, as a thing asked for aloud is, so that they are
        // made; and how many more of each.
        let parts_kept: std::sync::OnceLock<BTreeMap<u32, u32>> = std::sync::OnceLock::new();
        let parts_wanted = || {
            parts_kept.get_or_init(|| {
                let mut short: BTreeMap<u32, u32> = BTreeMap::new();
                for &(.., kind, missing) in lacking() {
                    let more = short.entry(kind).or_insert(0);
                    *more = more.saturating_add(missing);
                }
                // And what the dwarves have none of to fit themselves out
                // with (D-516), as much wanted: what they can carry and dig
                // with.
                for &body in dwarves_slots {
                    for kind in gear_lacked(body)
                        .into_iter()
                        .filter(|&kind| made_here(kind))
                    {
                        let more = short.entry(kind).or_insert(0);
                        *more = more.saturating_add(1);
                    }
                }
                let count =
                    |item: u32| stacks.get(item).map_or(1, |words| Stack::read(words).count);
                let stored = |kind: u32| {
                    reading
                        .workshop
                        .slots
                        .iter()
                        .flat_map(|&store| links.inside(store))
                        .filter(|&item| catalogue.is(item, kind))
                        .map(count)
                        .fold(0, u32::saturating_add)
                };
                let lying = |kind: u32| {
                    view()
                        .loose
                        .iter()
                        .filter(|&&(item, at, of)| {
                            of == kind
                                && !for_a_site(at, kind)
                                && reading.coffer.get(item).is_none()
                        })
                        .map(|&(item, ..)| count(item))
                        .fold(0, u32::saturating_add)
                };
                short
                    .into_iter()
                    .map(|(kind, missing)| {
                        let had = stored(kind).saturating_add(lying(kind));
                        (kind, missing.saturating_sub(had))
                    })
                    .filter(|&(_, missing)| missing > 0)
                    .collect()
            })
        };
        let aloud = |kind: u32| {
            view().wanted_aloud.contains_key(&kind) || parts_wanted().contains_key(&kind)
        };
        // The colony's builders, as they were (D-127): each the site of the
        // plan it holds, and the blocks it has still to fetch for it, which
        // the mason's store keeps for it.
        let blocks_carried = |body: u32| -> u32 {
            links
                .worn(body)
                .into_iter()
                .flat_map(|pack| links.inside(pack))
                .chain(
                    hands_of(body)
                        .into_iter()
                        .filter_map(|hand| links.held_by(hand)),
                )
                .filter_map(|thing| catalogue.count(thing, STONE_BLOCK))
                .fold(0, u32::saturating_add)
        };
        // Hauling (D-128): loose materials, what a recipe takes and no food,
        // each to the store of the first workshop whose recipe takes it,
        // or else to a tile of a stockpile the plan marks that holds
        // nothing, or a stack of its kind; and the haulers, each with the load it holds.
        // The stockpiles, the deepest first (D-421): what is stocked goes
        // down where the colony has moved its work.
        // Each with the sort it is kept for (D-493); not one still rock.
        let mut stocked: Vec<(Spot, u32)> = marks
            .iter()
            .filter(|(_, mark, _)| mark.kind == PILE_MARK)
            .filter(|&&(_, _, (x, y, z))| {
                ground().0.0.get(&z).is_none_or(|on| on.grid.open((x, y)))
            })
            .map(|&(_, mark, at)| (at, mark.what))
            .collect();
        stocked.sort_by_key(|&((x, y, z), _)| (std::cmp::Reverse(z), y, x));
        let piles: BTreeSet<Spot> = stocked.iter().map(|&(at, _)| at).collect();
        // And what dwarves fit themselves out with that lies on a stockpile,
        // carried there off a crowded bench (D-516); a pack, a belt or
        // trousers wherever they lie, nobody's (D-525): cast off or laid
        // down on the way, five good packs lay about while their finders
        // went on with a bark one.
        let bodies: Vec<Spot> = entries(reading.dead)
            .filter_map(|(body, _)| reading.walker.get(body).map(Walker::read))
            .map(|walker| (walker.x, walker.y, walker.z))
            .collect();
        let on_piles = view()
            .loose
            .iter()
            .filter(|&&(item, at, kind)| {
                fits_out(kind)
                    && (piles.contains(&at) || (catalogue.carries(item) && room_in(item) > 0))
                    && reading.owner.get(item).is_none()
            })
            .map(|&(item, at, kind)| (item, kind, at));
        // And what was taken off one of the dead, lying by it, whose heir's
        // it is (D-534).
        let inherited = entries(reading.owner)
            .filter(|&(item, _)| {
                !bodies.is_empty() && links.of(item).is_some_and(|link| link.how == LOOSE)
            })
            .filter_map(|(item, _)| Some((item, catalogue.kind(item)?, place_of(item)?)))
            .filter(|&(_, _, (x, y, z))| {
                bodies
                    .iter()
                    .any(|&(bx, by, bz)| bz == z && bx.abs_diff(x).max(by.abs_diff(y)) <= stand_by)
            });
        let outfits: Vec<(u32, u32, Spot)> = outfits
            .into_iter()
            .chain(on_piles)
            .chain(inherited)
            .collect();
        // What any recipe takes, and the first recipe of a built workshop
        // that takes each kind, of any it takes (D-137).
        let taken = || {
            common.taken.get_or_init(|| {
                let taken: BTreeSet<u32> = recipes
                    .iter()
                    .flat_map(|recipe| makings(recipe).into_iter().map(|(kind, _)| kind))
                    .collect();
                let mut first_taking: BTreeMap<u32, u32> = BTreeMap::new();
                for recipe in recipes
                    .iter()
                    .filter(|recipe| workshops.contains_key(&recipe.at))
                {
                    for (kind, _) in makings(recipe) {
                        first_taking.entry(kind).or_insert(recipe.at);
                    }
                }
                (taken, first_taking)
            })
        };
        // What a jar of a kind holds of oil, made full to pour out (D-454).
        let jar_of = |kind: u32| {
            catalogue
                .entity(kind)
                .and_then(|entity| reading.oils.get(entity))
                .map(Oils::read)
                .filter(|oils| oils.full)
                .map(|oils| oils.most)
        };
        // What is pressed into lamp oil, food or not (D-454): lampnuts
        // lay where they grew, food no hauler carries.
        let pressed: BTreeSet<u32> = recipes
            .iter()
            .filter(|recipe| {
                jar_of(recipe.makes).is_some()
                    // And what remedies are made of (D-536).
                    || colony_core::injury::is_dressing(recipe.makes)
            })
            .flat_map(|recipe| makings(recipe).into_iter().map(|(kind, _)| kind))
            .collect();
        // Coins struck from ore, too, to the coffer (D-164).
        // And bandages and splints, to a hospital bed's stock (D-428):
        // no recipe takes them, and they lay where they were made.
        let material = |kind: u32| {
            (taken().0.contains(&kind)
                && (catalogue.food(kind).is_none() || pressed.contains(&kind)))
                || (kind == COIN && coffer.is_some())
                || colony_core::injury::is_dressing(kind)
                // A pack or a belt cast off, for whoever has a lesser (D-525).
                || colony_core::catalogue::carries(kind)
                // Waste, to its heap, and what that turns to (D-512).
                || kind == colony_core::content::kinds::FOOD_SCRAPS
                || kind == colony_core::content::kinds::FERTILE_SOIL
                // A jar of lamp oil, for a barrel (D-454).
                || jar_of(kind).is_some()
        };
        // Torches burnt half down with room for fuel (D-428): a log or a
        // lump of charcoal is carried to the one with the least left, but
        // for those one is being carried to (D-483). Before, to the first,
        // however many were dark.
        let fed_by: BTreeSet<u32> = dwarves
            .entries()
            .filter(|(_, words)| Mind::read(words).task == HAUL)
            .filter_map(|(slot, _)| Some(Errand::read(value_mut(errands, slot)?)))
            .filter(|errand| errand.step == DELIVER)
            .map(|errand| errand.into.slot)
            .collect();
        let low_torches: Vec<(u32, u32, Spot, i32)> = reading
            .torch
            .slots
            .iter()
            .copied()
            .filter_map(|torch| {
                let light = Light::read(reading.light.get(torch)?);
                let room = containers.get(torch).map(Container::read)?.capacity;
                let fed = u32::try_from(links.inside(torch).len()).unwrap_or(u32::MAX);
                let tile = Tile::read(tiles.get(torch)?);
                let wants = light.fuel.saturating_mul(2) < light.most && fed < room;
                // How empty, in thousandths.
                let left = u64::from(light.fuel).saturating_mul(1000);
                let left = left.checked_div(u64::from(light.most)).unwrap_or(0);
                let empty = 1000_i32.saturating_sub(i32::try_from(left).unwrap_or(1000));
                wants.then_some((light.fuel, torch, (tile.x, tile.y, tile.z), empty))
            })
            .collect();
        // The logs kept ahead before another tree is felled: one more for
        // each torch burnt low (D-483), or none was left to carry to them.
        let logs_ahead =
            logs_ahead.saturating_add(u32::try_from(low_torches.len()).unwrap_or(u32::MAX));
        let torch_empty = low_torches
            .iter()
            .copied()
            .filter(|(_, torch, ..)| !fed_by.contains(torch))
            .min();
        let torch_wants: Option<(u32, Spot)> = torch_empty.map(|(_, torch, at, _)| (torch, at));
        let burns = |kind: u32| kind == LOG || kind == colony_core::content::kinds::CHARCOAL;
        // Lamp oil (D-454): the barrels lying loose, each with the oil it
        // holds, where, and whether it has a place for a jar or a can.
        let oil_of = |slot: u32| reading.oil.get(slot).map(Oil::read);
        let barrels: Vec<(u32, Oil, Spot, bool)> = reading
            .oil
            .slots
            .iter()
            .copied()
            .filter_map(|barrel| {
                let room = containers.get(barrel).map(Container::read)?.capacity;
                links.of(barrel).filter(|link| link.how == LOOSE)?;
                let tile = Tile::read(tiles.get(barrel)?);
                let free = count(&links.inside(barrel)) < room;
                Some((barrel, oil_of(barrel)?, (tile.x, tile.y, tile.z), free))
            })
            .collect();
        // A barrel with a place for a jar and room for its oil, the first.
        let barrel_for = |oil: u32| {
            barrels
                .iter()
                .find(|&&(_, held, _, free)| free && held.most.saturating_sub(held.amount) >= oil)
                .map(|&(barrel, _, at, _)| (barrel, at))
        };
        // Where an oil can goes (D-454): with oil in it, to a torch that
        // wants fuel; empty, to a barrel with oil to fill it at, another
        // than the one it is in. In a barrel, it is filled there first,
        // as full as the barrel lets it be.
        let can_to = |can: u32| -> Option<(u32, Spot)> {
            let oil = oil_of(can)?;
            let within = links
                .of(can)
                .filter(|link| link.how == INSIDE)
                .map(|link| link.to.slot);
            if jar_of(catalogue.kind(can)?).is_some() || containers.get(can).is_some() {
                return None;
            }
            if oil.amount > 0 {
                torch_wants.filter(|&(torch, _)| Some(torch) != within)
            } else {
                barrels
                    .iter()
                    .find(|&&(barrel, held, _, free)| {
                        free && held.amount > 0 && Some(barrel) != within
                    })
                    .map(|&(barrel, _, at, _)| (barrel, at))
            }
        };
        // The cans to carry, loose, or in a barrel or a torch, each where
        // it is (D-454).
        let cans_to_carry: Vec<(u32, Spot, u32)> = reading
            .oil
            .slots
            .iter()
            .copied()
            .filter(|&can| reading.owner.get(can).is_none() && can_to(can).is_some())
            .filter_map(|can| {
                let lies = links.root(can).0;
                let carried = links.of(lies).is_none_or(|link| link.how != LOOSE);
                let tile = Tile::read(tiles.get(lies)?);
                (!carried || lies == can).then_some(())?;
                Some((can, (tile.x, tile.y, tile.z), catalogue.kind(can)?))
            })
            .collect();
        // How much the torch with the least left wants what a load is, how
        // empty it is, in thousandths (D-483): a log, charcoal, or a can
        // with oil in it; nothing, of any other load.
        let light_want = |item: u32, kind: u32| -> i32 {
            let feeds = burns(kind)
                || oil_of(item).is_some_and(|oil| oil.amount > 0) && can_to(item).is_some();
            torch_empty.filter(|_| feeds).map_or(0, |torch| torch.3)
        };
        // A hospital bed with room in its stock for `kind` (D-428): none of
        // it there, or a stack of it with room.
        let hospital_wants = |kind: u32| -> Option<(u32, Spot)> {
            reading.hospital.slots.iter().copied().find_map(|bed| {
                let room = containers.get(bed).map(Container::read)?.capacity;
                let stock = links.inside(bed);
                let has = stock.iter().any(|&thing| catalogue.is(thing, kind));
                let full = u32::try_from(stock.len()).unwrap_or(u32::MAX) >= room;
                let tile = Tile::read(tiles.get(bed)?);
                (!has && !full).then_some((bed, (tile.x, tile.y, tile.z)))
            })
        };
        let store_for = |kind: u32| {
            if kind == COIN {
                return coffer.map(|(coffer, (x, y))| (coffer, (x, y, 0)));
            }
            if burns(kind)
                && let Some(torch) = torch_wants
            {
                return Some(torch);
            }
            // Bandages and splints to the hospital beds' stock (D-428).
            if colony_core::injury::is_dressing(kind) {
                return hospital_wants(kind);
            }
            taken()
                .1
                .get(&kind)
                .and_then(|at| workshops.get(at).copied())
                // A jar of lamp oil, else, to a barrel (D-454).
                .or_else(|| jar_of(kind).and_then(barrel_for))
        };
        // What is eaten and drunk lying on it, as in a store (D-493): what
        // it holds and how it cheers; not what grows there.
        let piled_food: Vec<(u32, Spot, u32, u32)> = view()
            .loose
            .iter()
            .filter(|&&(item, at, _)| {
                piles.contains(&at)
                    && catalogue.edible(item)
                    && reading.grow.get(item).is_none()
                    && reading.owner.get(item).is_none()
            })
            .map(|&(item, at, kind)| {
                let energy = energies.get(item);
                let energy = energy.map_or(0, |words| Energy::read(words).amount);
                (item, at, energy, cheer(kind))
            })
            .collect();
        // One stack a tile of it, or one thing of a kind that does not
        // stack (D-426), or as many as a bin there has room for (D-493).
        // What grows there is no matter. Told once (D-479).
        // And what is on its way to a tile, as if it lay there: two bound
        // for one, each left its own there.
        let coming: Vec<(Spot, u32)> = dwarves
            .slots
            .iter()
            .zip(dwarves.values.chunks(Mind::WORDS))
            .filter(|(_, words)| Mind::read(words).task == HAUL)
            .filter_map(|(&slot, _)| Some(Errand::read(value_mut(errands, slot)?)))
            .filter(|errand| errand.into == Entity::NONE)
            .map(|errand| ((errand.x, errand.y, errand.z), errand.item.slot))
            .filter(|(at, _)| piles.contains(at))
            .filter_map(|(at, item)| Some((at, catalogue.kind(item)?)))
            .collect();
        let stock_kept: std::sync::OnceLock<colony_core::stock::Stock> = std::sync::OnceLock::new();
        let stock = || {
            stock_kept.get_or_init(|| {
                let lying = view().loose.iter();
                let lying = lying.filter(|&&(item, ..)| reading.grow.get(item).is_none());
                colony_core::stock::Stock::new(
                    &stocked,
                    lying
                        .map(|&(_, at, kind)| (at, kind))
                        .chain(coming.iter().copied()),
                    (reading.kind, reading.sort, reading.stows),
                )
            })
        };
        let place_kept: std::sync::Mutex<BTreeMap<u32, Option<Spot>>> = std::sync::Mutex::default();
        let pile_for = |kind: u32| {
            let mut kept = place_kept
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            *kept
                .entry(kind)
                .or_insert_with(|| stock().place(kind, catalogue.stacks(kind)))
        };
        // A crop lying wild on the surface, where it sprouted (D-426):
        // nature's, carried to a workshop that takes it, not a load for
        // the stockpile; carried down, it sprouted again, and the
        // stockpile grew without end.
        let wild = |kind: u32, (_, _, z): Spot| {
            z == 0
                && catalogue
                    .entity(kind)
                    .is_some_and(|entity| reading.sprouts.get(entity).is_some())
        };
        // The ground about the hospital beds (D-653): no food is left lying
        // there, nor anything growing, but what comes up on a plot not dug up
        // yet.
        let hospital: BTreeSet<Spot> = {
            let beds: Vec<Spot> = reading
                .hospital
                .slots
                .iter()
                .filter_map(|&bed| place_of(bed))
                .collect();
            let mut round = colony_core::district::round_beds(&beds, ward_reach);
            for plot in reading.soil.slots.iter().filter_map(|&plot| place_of(plot)) {
                round.remove(&plot);
            }
            round
        };
        let by_the_hurt = |item: u32, at: Spot| hospital.contains(&at) && catalogue.edible(item);
        // Nothing a dwarf owns (D-167).
        let loads = || {
            common.loads.get_or_init(|| {
                view()
                    .loose
                    .iter()
                    .copied()
                    .filter(|&(item, at, kind)| {
                        // Off a stockpile, only what a torch burns, for one
                        // that wants it (D-483), and what lies on a pile
                        // for any while its own has room (D-493).
                        (material(kind) || stock().stows(kind) || by_the_hurt(item, at))
                            && (!piles.contains(&at)
                                || (burns(kind) && torch_wants.is_some())
                                || stock().misplaced(at, kind, catalogue.stacks(kind)))
                            && reading.owner.get(item).is_none()
                    })
                    // Wild, only to a workshop's store that takes it.
                    .filter(|&(_, at, kind)| {
                        !wild(kind, at)
                            || hospital.contains(&at)
                            || store_for(kind).is_some_and(|(store, _)| room_for_input(store, kind))
                    })
                    // Not the blocks carried to a site for it (D-320), nor
                    // the chain lying in the cell (D-331).
                    .filter(|&(_, at, kind)| kind != STONE_BLOCK || !by_a_site(at))
                    // Nor a site's parts lying beside it (D-414).
                    .filter(|&(_, at, kind)| !for_a_site(at, kind))
                    .filter(|&(_, at, kind)| kind != IRON_CHAIN || !in_cell(at))
                    // Where it goes has room for it (D-413).
                    .filter(|&(_, _, kind)| {
                        store_for(kind).is_some_and(|(store, _)| room_for_input(store, kind))
                            || pile_for(kind).is_some()
                    })
                    // Oil cans to carry, wherever they are (D-454).
                    .filter(|&(item, ..)| cans_to_carry.iter().all(|&(can, ..)| can != item))
                    .chain(cans_to_carry.iter().copied())
                    .collect()
            })
        };
        // Those felling trees (D-426): logs are wanted only while fewer
        // than so many others fell (D-153, D-488), those first by slot, so
        // that of more who chose it at once the first keep at it; before,
        // with trees all over the surface, nearly every dwarf went felling.
        let fellers: Vec<u32> = dwarves
            .slots
            .iter()
            .zip(dwarves.values.chunks(Mind::WORDS))
            .filter(|(_, words)| Mind::read(words).task == colony_core::CHOP)
            .map(|(&slot, _)| slot)
            .collect();
        let haulers: Vec<(u32, u32)> = dwarves
            .slots
            .iter()
            .zip(dwarves.values.chunks(Mind::WORDS))
            .filter(|(_, words)| Mind::read(words).task == HAUL)
            .filter_map(|(&slot, _)| {
                let errand = Errand::read(value_mut(errands, slot)?);
                // Of both its hands (D-514).
                let other = (errand.other != Entity::NONE).then_some(errand.other.slot);
                Some([
                    Some((slot, errand.item.slot)),
                    other.map(|item| (slot, item)),
                ])
            })
            .flatten()
            .flatten()
            .collect();
        // Who helps each hauler carry its load (D-265).
        let mut helpers_of: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for (slot, words) in dwarves.entries() {
            let mind = Mind::read(words);
            if mind.task == CARRY_HELP {
                helpers_of.entry(mind.aid.slot).or_default().push(slot);
            }
        }
        let builders: Vec<(u32, u32, u32)> = dwarves
            .slots
            .iter()
            .zip(dwarves.values.chunks(Mind::WORDS))
            .map(|(&slot, words)| (slot, Mind::read(words)))
            .filter(|(_, dwarf)| dwarf.task == BUILD)
            .filter_map(|(slot, dwarf)| {
                let (_, mark, _) = marks.iter().find(|&&(mark, ..)| mark == dwarf.aid.slot)?;
                let short = blocks_for(mark, &prints).saturating_sub(blocks_carried(slot));
                Some((slot, dwarf.aid.slot, short))
            })
            .collect();
        // Each dwarf's level, and the one that opens the way to another
        // level when none has rock it can reach: with a plan, its first
        // miner, or else its architect; without, the first that lives.
        let level_of = |slot: u32| walkers.get(slot).map_or(0, |words| Walker::read(words).z);
        let stands_at = |slot: u32| {
            let walker = walkers.get(slot).map(Walker::read);
            walker.map(|it| (it.x, it.y, it.z))
        };
        let sleeps = |slot: u32| {
            let rest = rests.get(slot).map(Rest::read);
            rest.is_some_and(|it| it.asleep)
        };
        // With a plan, a miner opens the way, so that the architect is
        // free to draft the next corridor to ore; with none, the
        // architect (D-151).
        // It is one whose pack has a place for a stair's blocks, or holds
        // some: with none, it would stand with them in its hand (D-257).
        let stows_blocks = |body: u32| {
            links
                .worn(body)
                .into_iter()
                .filter(|&pack| !catalogue.is_belt(pack))
                .filter_map(|pack| Some((pack, Container::read(containers.get(pack)?))))
                .next()
                .is_none_or(|(pack, container)| {
                    let inside = links.inside(pack);
                    count(&inside) < container.capacity
                        || inside.iter().any(|&item| catalogue.is(item, STONE_BLOCK))
                })
        };
        // Grown: the young may not mine, and a child the first of the
        // miners held the way shut (D-287).
        let opener_of = |role: u32| {
            dwarves
                .slots
                .iter()
                .copied()
                .filter(|&slot| !planning || trades::holds(role_of(slot), role))
                .filter(|&slot| alive_now.lives(slot))
                .filter(|&slot| reading.youth.get(slot).is_none())
                .find(|&slot| stows_blocks(slot))
        };
        let opener = opener_of(roles::MINER).or_else(|| opener_of(roles::ARCHITECT));
        // Dwarves lying spent, where they lie, and those already being
        // fed by another.
        let living = |slot: u32| alive_now.lives(slot);
        let where_lies = |slot: u32| {
            let walker = Walker::read(walkers.get(slot)?);
            Some((slot, (walker.x, walker.y)))
        };
        // Whether a kind is hung on a wall to furnish with (D-498).
        let hangs = |kind: u32| {
            does(reading.fits, kind)
                .is_some_and(|words| Fits::read(words).fitting == colony_core::fittings::HANGING)
        };
        let is_decor = |kind: u32| does(reading.decor, kind).is_some();
        let in_reach = |recipe: &Recipe, obtainable: &BTreeSet<u32>| {
            workshops.contains_key(&recipe.at)
                && makings(recipe)
                    .iter()
                    .all(|(kind, _)| obtainable.contains(kind))
        };
        let tool_of = |kind: u32| does(reading.tool, kind).map(Tool::read);
        let stored_in = |in_store: &BTreeMap<(u32, u32), u32>, store: u32, kind: u32| {
            in_store.get(&(store, kind)).copied().unwrap_or(0)
        };
        // The dwarves, and what those crafting make, as they were.
        let dwarf_slots: &[u32] = dwarves.slots;
        // What each is at: its task, and which job of it, where its mind
        // says: the load it is sent for, what it makes, or what it works at.
        let at_task: BTreeMap<u32, (u32, Option<u32>)> = dwarves
            .entries()
            .map(|(slot, words)| {
                let mind = Mind::read(words);
                let job = match mind.task {
                    HAUL | STOCK => {
                        value_mut(errands, slot).map(|words| Errand::read(words).item.slot)
                    }
                    CRAFT => Some(mind.make),
                    BUILD | CHOP => Some(mind.aid.slot),
                    _ => None,
                };
                (slot, (mind.task, job))
            })
            .collect();
        // Who is headed for each bed to sleep in it, or asleep there: the
        // first by slot (D-496).
        let to_bed: Vec<(u32, Spot)> = claimed
            .iter()
            .copied()
            .filter(|(slot, _)| {
                let task = at_task.get(slot).map(|&(task, _)| task);
                task.is_some_and(|task| matches!(task, SLEEP | ROUGH))
            })
            .collect();
        let bed_claims = choice::claims(&to_bed, &abed).0;
        let being_made: BTreeSet<u32> = dwarves
            .entries()
            .map(|(_, words)| Mind::read(words))
            .filter(|dwarf| dwarf.task == CRAFT)
            .map(|dwarf| dwarf.make)
            .collect();
        // And those of them worked at already: work begun is seen through
        // (D-378). Before, a harp asked for, 520 ticks in the making, was
        // dropped when the asking lapsed, and its planks made a cask.
        // Begun before last tick: a job taken up on last tick's reckoning,
        // as the one before it was done, is weighed afresh.
        let tick_now = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        let begun: BTreeSet<u32> = dwarves
            .entries()
            .filter(|&(slot, _)| {
                reading
                    .crafting
                    .get(slot)
                    .map(Crafting::read)
                    .is_some_and(|job| job.progress > 0 && tick_now.wrapping_sub(job.began) > 1)
            })
            .map(|(_, words)| Mind::read(words))
            .filter(|dwarf| dwarf.task == CRAFT)
            .map(|dwarf| dwarf.make)
            // And what was left half made at a workshop (D-520).
            .chain(
                entries(reading.begun)
                    .map(|(_, words)| Begun::read(words))
                    .filter(|begun| begun.what > 0)
                    .map(|begun| begun.what),
            )
            .collect();
        // What was left half done (D-520): the recipes, and the sites and
        // trees.
        let left_begun: Vec<Begun> = entries(reading.begun)
            .map(|(_, words)| Begun::read(words))
            .collect();
        let half_made: BTreeSet<u32> = left_begun.iter().map(|it| it.what).collect();
        let half_built: BTreeSet<u32> = left_begun
            .iter()
            .filter(|it| it.what == 0)
            .map(|it| it.at.slot)
            .collect();
        // The sites whose work is done and that could not be finished (D-709):
        // something is in the way. They are let be, and tried again now and then;
        // and where one shuts somebody in, nobody stands about by it meanwhile.
        let (build_work, fit_work) = (tuned_u32("build_work")?, tuned_u32("fit_work")?);
        let held_up: BTreeSet<u32> = {
            let now_at = entries(reading.crafting)
                .map(|(_, words)| Crafting::read(words))
                .filter(|job| craft::held_up(job.progress, job.needs))
                .map(|job| job.on.slot);
            let left = left_begun.iter().filter_map(|it| {
                let mark = reading.mark.get(it.at.slot).map(Mark::read)?;
                let soon = [FIT_MARK, PIPE_MARK, PLOT_MARK].contains(&mark.kind);
                let needs = if soon { fit_work } else { build_work };
                let needs = needs.saturating_mul(craft::PACE);
                craft::held_up(it.progress, needs).then_some(it.at.slot)
            });
            now_at.chain(left).collect()
        };
        let in_the_way: BTreeSet<Spot> = marks
            .iter()
            .filter(|(mark, kind, _)| held_up.contains(mark) && craft::SHUTS.contains(&kind.kind))
            .flat_map(|&(.., (x, y, z))| {
                let about = (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy)));
                about.map(move |(dx, dy)| (x.saturating_add(dx), y.saturating_add(dy), z))
            })
            .collect();
        // The recipes as every dwarf weighs them alike, worked out once
        // (D-137): those making each kind; what each workshop's store holds
        // of each kind, and what lies about of each; and those worth their
        // work whoever works them, with all they take, and all that make
        // that, in turn.
        // What `work` is worked out of, but for what never changes in a
        // world (its recipes' book, kinds and strata), hashed: while it is
        // the same as last tick's, last tick's work is this tick's (D-371).
        let work_key = || {
            use std::hash::{Hash, Hasher};
            let mut hash = colony_core::keyhash::KeyHasher::default();
            for column in [
                stacks,
                attached,
                reading.owner,
                reading.role,
                reading.workshop,
                reading.mark,
                reading.plan,
                reading.tree,
                containers,
                // The oil in the barrels (D-454).
                reading.oil,
            ] {
                column.slots.hash(&mut hash);
                column.values.hash(&mut hash);
            }
            in_use.hash(&mut hash);
            being_made.hash(&mut hash);
            begun.hash(&mut hash);
            dwarf_slots.hash(&mut hash);
            for &slot in dwarf_slots {
                living(slot).hash(&mut hash);
            }
            let seen = view();
            seen.loose.hash(&mut hash);
            seen.wanted_aloud.hash(&mut hash);
            parts_wanted().hash(&mut hash);
            seen.all_beds.hash(&mut hash);
            rooms().0.hash(&mut hash);
            (in_coffer, in_till, planning, low_torches.len()).hash(&mut hash);
            hash.finish()
        };
        let work_out = || {
            {
                // Whether the colony has fewer beds than living dwarves (D-122).
                // With a plan, beds are built where it marks (D-125).
                let needs_bed = !planning
                    && view().all_beds < dwarf_slots.iter().filter(|&&slot| living(slot)).count();
                let made_by = &book.made_by;
                let mut in_store: BTreeMap<(u32, u32), u32> = BTreeMap::new();
                let stored = all_shops.iter().flat_map(|&(_, store, _)| {
                    links
                        .inside(store)
                        .into_iter()
                        .filter_map(move |thing| Some((store, Stack::read(stacks.get(thing)?))))
                });
                for (store, stack) in stored {
                    let held = in_store.entry((store, stack.kind)).or_insert(0);
                    *held = held.saturating_add(stack.count);
                }
                let stored_of = |store: u32, kind: u32| stored_in(&in_store, store, kind);
                let mut lying_about: BTreeMap<u32, u32> = BTreeMap::new();
                for &(item, _, kind) in &view().loose {
                    let lying = lying_about.entry(kind).or_insert(0);
                    *lying = lying.saturating_add(
                        stacks.get(item).map_or(1, |words| Stack::read(words).count),
                    );
                }
                // What there is of anything; and how many there are of each
                // kind not in use, in the same pass over the stacks.
                let mut kinds: Vec<u32> = Vec::with_capacity(stacks.slots.len());
                let mut have_there: BTreeMap<u32, u32> = BTreeMap::new();
                for (slot, words) in stacks.slots.iter().zip(stacks.values.chunks(Stack::WORDS)) {
                    let stack = Stack::read(words);
                    kinds.push(stack.kind);
                    if !in_use.contains(slot) {
                        let count = have_there.entry(stack.kind).or_insert(0);
                        *count = count.saturating_add(stack.count);
                    }
                }
                kinds.sort_unstable();
                kinds.dedup();
                let there: BTreeSet<u32> = kinds.into_iter().collect();
                // What the colony can come by (D-137): what there is of anything,
                // what its rock leaves and its crops, the trader's meals, and what
                // the recipes of its workshops make of those, in turn.
                let mut obtainable: BTreeSet<u32> = there.clone();
                obtainable.extend([STONE, ORE, ROUGH_GEM, COIN, MEAL]);
                // Logs, while trees grow (D-153).
                obtainable.extend(reading.tree.slots.first().map(|_| LOG));
                for stratum in entries(reading.stratum).map(|(_, words)| Stratum::read(words)) {
                    obtainable.extend(
                        [
                            stratum.stone,
                            stratum.stone2,
                            stratum.stone3,
                            stratum.ore,
                            stratum.ore2,
                            stratum.ore3,
                            stratum.gem,
                            stratum.gem2,
                            stratum.gem3,
                        ]
                        .into_iter()
                        .filter(|&kind| kind != u32::MAX),
                    );
                }
                obtainable.extend(
                    reading
                        .kind
                        .slots
                        .iter()
                        .zip(reading.kind.values.chunks(Kind::WORDS))
                        .filter(|&(&slot, _)| reading.sprouts.get(slot).is_some())
                        .map(|(_, words)| Kind::read(words).number),
                );
                // What there is now, or the built workshops could make of what
                // there is, in turn: what a dwarf asks for aloud, not what none
                // could make yet (D-172). How many there are of each kind, and
                // how many makings away each kind is that could be made: a recipe
                // whose makings there are enough of, or could be made, one more
                // than those. The pick or tool another works with is not there to
                // be had: it is never offered (D-175, D-180).

                // What the rock leaves counts as had, as much as the colony
                // digs (D-380): plain stone all squared into blocks, a stone
                // pick was none, and a dwarf whose picks wore through asked
                // for a copper pick no one made.
                let mut dug = have_there.clone();
                for stratum in entries(reading.stratum).map(|(_, words)| Stratum::read(words)) {
                    let leaves = [
                        stratum.stone,
                        stratum.stone2,
                        stratum.stone3,
                        stratum.ore,
                        stratum.ore2,
                        stratum.ore3,
                        stratum.gem,
                        stratum.gem2,
                        stratum.gem3,
                    ];
                    for kind in leaves.into_iter().filter(|&kind| kind != u32::MAX) {
                        dug.insert(kind, u32::MAX);
                    }
                }
                for kind in [STONE, ORE, ROUGH_GEM] {
                    dug.insert(kind, u32::MAX);
                }
                let made_in = book.steps(|at| workshops.contains_key(&at), &dug);
                // And what a thing there is would give taken apart (D-163).
                let from_apart: Vec<u32> = taking
                    .iter()
                    .filter(|recipe| there.contains(&recipe.takes) && in_reach(recipe, &obtainable))
                    .flat_map(|recipe| apart::gives(recipe).into_iter().map(|(kind, _)| kind))
                    .collect();
                obtainable.extend(from_apart);
                book.come_by(|at| workshops.contains_key(&at), &mut obtainable);
                // Each recipe of a built workshop all of whose makings the colony
                // can come by.
                let built: Vec<bool> = recipes
                    .iter()
                    .map(|recipe| in_reach(recipe, &obtainable))
                    .collect();
                // Kept for what wants it: not a pick, nor decor (D-115, D-137).
                let kept: Vec<bool> = recipes
                    .iter()
                    .zip(&built)
                    .map(|(recipe, &built)| {
                        built
                            && recipe.keeps
                            && catalogue.pick(recipe.makes).is_none()
                            && !is_decor(recipe.makes)
                            && does(reading.tool, recipe.makes).is_none()
                    })
                    .collect();
                let kept_for = |at: usize| kept[at];
                // What the things asked for aloud are made of, at a workshop
                // built: a bar one of them takes is not minted (D-189).
                // With the most of each one of them takes at each workshop.
                let mut aloud_at: BTreeMap<(u32, u32), u32> = BTreeMap::new();
                for (at, (kind, count)) in recipes
                    .iter()
                    .zip(&built)
                    .filter(|&(recipe, &built)| aloud(recipe.makes) && built)
                    .flat_map(|(recipe, _)| {
                        makings(recipe)
                            .into_iter()
                            .map(|making| (recipe.at, making))
                    })
                {
                    let most = aloud_at.entry((at, kind)).or_insert(0);
                    *most = (*most).max(count);
                }
                let aloud_takes: BTreeSet<u32> = aloud_at.keys().map(|&(_, kind)| kind).collect();
                // How many of what `recipe` makes the colony has in stock.
                let stock_of = |recipe: &Recipe| {
                    // A barrel or a can of lamp oil, every one there is,
                    // wherever it is (D-454): they leave the workshop for
                    // the stockpile and the torches.
                    let vessels_of = |kind: u32| {
                        reading
                            .oil
                            .slots
                            .iter()
                            .filter(|&&vessel| catalogue.is(vessel, kind))
                            .count()
                    };
                    let oil_vessel = jar_of(recipe.makes).is_none()
                        && catalogue
                            .entity(recipe.makes)
                            .is_some_and(|entity| reading.oils.get(entity).is_some());
                    if recipe.makes == COIN {
                        in_coffer
                    } else if stock().stows(recipe.makes) {
                        // Those not yet set on a stockpile's tile (D-493),
                        // and none wanted while each tile in use has one.
                        let about = lying_about.get(&recipe.makes).copied().unwrap_or(0);
                        let set = view()
                            .loose
                            .iter()
                            .filter(|&&(_, at, kind)| kind == recipe.makes && piles.contains(&at));
                        let set = u32::try_from(set.count()).unwrap_or(u32::MAX);
                        let stored = in_store
                            .iter()
                            .filter(|&(&(_, kind), _)| kind == recipe.makes);
                        let stored = stored.map(|(_, &count)| count).fold(0, u32::saturating_add);
                        stock().had(
                            recipe.makes,
                            about.saturating_sub(set).saturating_add(stored),
                        )
                    } else if oil_vessel {
                        u32::try_from(vessels_of(recipe.makes)).unwrap_or(u32::MAX)
                    } else if is_decor(recipe.makes) {
                        // Of chests, only the colony's, still to be bought:
                        // before, once as many were owned as the most
                        // there should be lying, no more were made
                        // (D-259).
                        let owned = view()
                            .loose
                            .iter()
                            .filter(|&&(item, _, kind)| {
                                kind == recipe.makes
                                    && does(reading.holds, kind).is_some()
                                    && reading.owner.get(item).is_some()
                            })
                            .count();
                        lying_about
                            .get(&recipe.makes)
                            .copied()
                            .unwrap_or(0)
                            .saturating_sub(u32::try_from(owned).unwrap_or(u32::MAX))
                    } else {
                        // What dwarves fit themselves out with, on a
                        // stockpile too (D-516).
                        let about = lying_about.get(&recipe.makes).copied();
                        let about = about.filter(|_| fits_out(recipe.makes)).unwrap_or(0);
                        // In all its workshops' stores (D-296).
                        all_shops
                            .iter()
                            .filter(|&&(number, ..)| number == recipe.at)
                            .map(|&(_, store, _)| stored_of(store, recipe.makes))
                            .fold(about, u32::saturating_add)
                    }
                };
                let worth_alone = |at: usize| {
                    let recipe = &recipes[at];
                    // Not of a workshop built, or what the colony cannot come by.
                    if !built[at] {
                        return false;
                    }
                    // Kept for one who asked, or to sell, once begun (D-378).
                    if recipe.keeps && begun.contains(&recipe.number) {
                        return true;
                    }
                    // Coins, while the coffer holds fewer than the most (D-172), of
                    // what nothing asked for aloud takes (D-189).
                    if recipe.makes == COIN
                        && makings(recipe)
                            .iter()
                            .any(|(kind, _)| aloud_takes.contains(kind))
                    {
                        return false;
                    }
                    // Nor anything else not itself asked for, at the workshop
                    // of a thing asked for, of what its store would then
                    // hold too few of for that thing (D-378): before, a
                    // glazier asked for smoky glass made bottles of the two
                    // clear glass in its store while the black pigment was
                    // being fetched. What such a thing takes is made all the
                    // same, while there are too few of it.
                    let in_its_store = |kind: u32| {
                        workshops
                            .get(&recipe.at)
                            .map_or(0, |&(store, _)| stored_of(store, kind))
                    };
                    if !aloud(recipe.makes)
                        && !choice::short_of(recipe.makes, &aloud_at, &have_there)
                        && choice::spends_asked(
                            recipe.at,
                            &makings(recipe),
                            &aloud_at,
                            in_its_store,
                        )
                    {
                        return false;
                    }
                    // A store of its workshop to keep what it makes: any,
                    // as a store holds any number of what it makes (D-418);
                    // before, one with room for it (D-413).
                    let kept_room = |recipe: &Recipe| {
                        recipe.makes == COIN
                            || is_decor(recipe.makes)
                            || all_shops.iter().any(|&(number, ..)| number == recipe.at)
                    };
                    // A jar of lamp oil, only while a barrel has room for
                    // it, or asked for aloud (D-454).
                    let room_for_oil = aloud(recipe.makes)
                        || jar_of(recipe.makes).is_none_or(|oil| barrel_for(oil).is_some());
                    let stored = stock_of(recipe);
                    // A pick only for one who wants one aloud (D-142).
                    room_for_oil
                        && (catalogue.pick(recipe.makes).is_none()
                        // Or one kept ready at the bench (D-516).
                        || !recipe.keeps
                        || aloud(recipe.makes))
                        // What one asked for aloud, kept for them, decor
                        // too: before, an instrument was made only for its
                        // maker's own pastime (D-376).
                        && if recipe.keeps && aloud(recipe.makes) {
                            true
                        } else if recipe.keeps && !is_decor(recipe.makes) {
                            (offer(recipe.makes) > 0 && in_till > 0)
                                || (is_bed(recipe.makes) && needs_bed)
                        } else {
                            stored < recipe.most && kept_room(recipe)
                        }
                };
                // The recipes of built workshops making picks, and tools, each with
                // its speed; and the workshops with work suiting each role (D-137).
                let pick_recipes: Vec<(usize, u32)> = (0..recipes.len())
                    .filter(|&at| built[at])
                    .filter_map(|at| Some((at, catalogue.pick(recipes[at].makes)?)))
                    .collect();
                let tool_recipes: Vec<(usize, Tool)> = (0..recipes.len())
                    .filter(|&at| built[at])
                    .filter_map(|at| Some((at, tool_of(recipes[at].makes)?)))
                    .collect();
                let suits = &book.suits;
                let none: (BTreeSet<usize>, BTreeSet<u32>) = (BTreeSet::new(), BTreeSet::new());
                let mut worth_all = (BTreeSet::new(), BTreeSet::new());
                let seeds: Vec<usize> = (0..recipes.len()).filter(|&at| worth_alone(at)).collect();
                worth_all.0.extend(seeds.iter().copied());
                let alone: BTreeSet<usize> = seeds.iter().copied().collect();
                spread(
                    recipes,
                    made_by,
                    &kept_for,
                    &none,
                    &mut worth_all,
                    seeds,
                    Vec::new(),
                );
                // What the colony's dwarves keep, in their packs and their own
                // chests, of each kind a recipe worth working takes, counted only
                // of a holder whose roles suit such a recipe, so that it can work
                // it (D-200): a making for the colony's work is made no more once
                // those who would use it hold as many as it takes, whoever made
                // them. Before, each dwarf made its own batch.
                let mut held_for_work: BTreeMap<u32, u32> = BTreeMap::new();
                for &holder in dwarf_slots {
                    let held_role = role_of(holder);
                    let packs = links
                        .worn(holder)
                        .into_iter()
                        .filter(|&pack| containers.get(pack).is_some() && !catalogue.is_belt(pack));
                    let own_chests = rooms()
                        .0
                        .iter()
                        .filter(|&&(_, _, owner, _)| owner == Some(holder))
                        .map(|&(chest, ..)| chest);
                    for stack in packs
                        .chain(own_chests)
                        .flat_map(|container| links.inside(container))
                        .filter_map(|thing| Some(Stack::read(stacks.get(thing)?)))
                    {
                        let works_it = worth_all.0.iter().map(|&at| &recipes[at]).any(|recipe| {
                            trades::holds(held_role, recipe.role)
                                && makings(recipe).iter().any(|&(kind, _)| kind == stack.kind)
                        });
                        if works_it {
                            let held = held_for_work.entry(stack.kind).or_insert(0);
                            *held = held.saturating_add(stack.count);
                        }
                    }
                }
                // And what lies in the workshops' stores, the colony's, of each
                // kind a recipe worth working takes (D-205): a making a dwarf put
                // there out of its full pack (D-188) is still held for the work.
                // Before, it was counted no more once put away there, and made
                // again: 21 limestone blocks lay in the mason's store.
                let taken_for_work: BTreeSet<u32> = worth_all
                    .0
                    .iter()
                    .flat_map(|&at| makings(&recipes[at]))
                    .map(|(kind, _)| kind)
                    .collect();
                for (&(_, kind), &count) in &in_store {
                    if taken_for_work.contains(&kind) {
                        let held = held_for_work.entry(kind).or_insert(0);
                        *held = held.saturating_add(count);
                    }
                }
                // And what lies about, anybody's to fetch there (D-525): one
                // with a pack of one place lays down what it makes. Before,
                // it was made again, and hundreds of pegs piled up.
                for kind in &taken_for_work {
                    let about = lying_about.get(kind).copied().unwrap_or(0);
                    let held = held_for_work.entry(*kind).or_insert(0);
                    *held = held.saturating_add(about);
                }
                // What the colony asks of each role's hands (D-152): a miner's,
                // the rock marked to dig, and one more while a way is to be
                // opened; a trade's, how many times its recipes worth working,
                // with all they take in the workshop's store or lying about, or
                // being worked, are to be made, and
                // the workshops built where it is done; a mason's besides, the
                // sites the plan marks to build.
                let mut calls: BTreeMap<u32, (u32, u32)> = BTreeMap::new();
                for &(role, at) in suits {
                    // Every one built, not each kind once (D-488): two
                    // benches had one carpenter between them.
                    let built = all_shops.iter().filter(|&&(number, ..)| number == at);
                    let built = u32::try_from(built.count()).unwrap_or(u32::MAX);
                    if built > 0 {
                        let call = calls.entry(role).or_insert((0, 0));
                        call.1 = call.1.saturating_add(built);
                    }
                }
                let to_hand_somewhere = |recipe: &Recipe| {
                    workshops.get(&recipe.at).is_some_and(|&(store, _)| {
                        makings(recipe).iter().all(|&(kind, count)| {
                            stored_of(store, kind)
                                .saturating_add(lying_about.get(&kind).copied().unwrap_or(0))
                                >= count
                        })
                    })
                };
                let waiting = worth_all
                    .0
                    .iter()
                    .filter(|&&at| {
                        let recipe = &recipes[at];
                        being_made.contains(&recipe.number)
                            || (built[at] && to_hand_somewhere(recipe))
                    })
                    .map(|&at| &recipes[at]);
                // By how many times each is to be made (D-488), not each
                // once, for as many as there are makings for: twenty beds
                // looked like one job.
                let mut asked_makes: Vec<(u32, u32, u32)> = Vec::new();
                for recipe in waiting {
                    let could = makings(recipe)
                        .into_iter()
                        .map(|(kind, count)| {
                            all_shops
                                .iter()
                                .filter(|&&(number, ..)| number == recipe.at)
                                .map(|&(_, store, _)| stored_of(store, kind))
                                .fold(
                                    lying_about.get(&kind).copied().unwrap_or(0),
                                    u32::saturating_add,
                                )
                                .checked_div(count)
                                .unwrap_or(u32::MAX)
                        })
                        .min()
                        .unwrap_or(1);
                    let missing = parts_wanted().get(&recipe.makes).copied();
                    let short = missing.unwrap_or_else(|| {
                        if recipe.keeps {
                            1
                        } else {
                            recipe.most.saturating_sub(stock_of(recipe))
                        }
                    });
                    let times = short.div_ceil(recipe.yields.max(1)).min(could).max(1);
                    let call = calls.entry(recipe.role).or_insert((0, 0));
                    call.0 = call.0.saturating_add(times);
                    if recipe.keeps && could > times {
                        let more = could.saturating_sub(times);
                        asked_makes.push((recipe.role, recipe.makes, more));
                    }
                }
                let to_build = marks
                    .iter()
                    .filter(|(_, mark, _)| to_build_at(mark.kind))
                    .count();
                let mason = calls.entry(roles::MASON).or_insert((0, 0));
                // What a mason dresses at its bench, one hand to each (D-488),
                // besides what it builds.
                mason.0 = mason
                    .0
                    .min(mason.1)
                    .saturating_add(u32::try_from(to_build).unwrap_or(u32::MAX));
                let digging = to_dig
                    .len()
                    .saturating_add(usize::from(planning && plan.open));
                calls.entry(roles::MINER).or_insert((0, 0)).0 =
                    u32::try_from(digging).unwrap_or(u32::MAX);
                // The grown trees on the surface, and, while the colony's work
                // wants logs, as many to fell for a woodcutter's (D-153).
                let grown_trees: Vec<(u32, (i32, i32))> = entries(reading.tree)
                    .filter(|(_, words)| Tree::read(words).stage >= grove::GROWN)
                    .filter_map(|(slot, _)| {
                        let tile = Tile::read(tiles.get(slot)?);
                        (tile.z == 0).then_some((slot, (tile.x, tile.y)))
                    })
                    .collect();
                // Logs are short while the colony's work wants them and fewer
                // than a felled tree leaves lie about or in its stores; then a
                // tree or two is work for a woodcutter.
                // And those in a hand, carried from where they lay to where
                // they go (D-417): before, a log taken up was had no more
                // till it was set down, and the woodcutter's work came and
                // went with each load, the woodcutter turning to it and from
                // it by turns.
                let logs_carried = stacks
                    .slots
                    .iter()
                    .zip(stacks.values.chunks(Stack::WORDS))
                    .map(|(&slot, words)| (slot, Stack::read(words)))
                    .filter(|&(slot, stack)| {
                        stack.kind == LOG && links.of(slot).is_some_and(|link| link.how == HELD)
                    })
                    .map(|(_, stack)| stack.count)
                    .fold(0, u32::saturating_add);
                let logs_had = all_shops
                    .iter()
                    .map(|&(_, store, _)| stored_of(store, LOG))
                    .fold(
                        lying_about
                            .get(&LOG)
                            .copied()
                            .unwrap_or(0)
                            .saturating_add(logs_carried),
                        u32::saturating_add,
                    );
                // Or a site lacks them, as the drafting table the founders
                // mark does (D-414, D-415).
                // Or a torch wants one (D-483).
                let logs_used = worth_all.1.contains(&LOG) || !low_torches.is_empty();
                let logs_short =
                    (logs_used && logs_had < logs_ahead) || parts_wanted().contains_key(&LOG);
                // As many trees at once as leave the logs the colony is
                // short of (D-488), what its recipes worth working take and
                // its sites lack: before, two at the most, however many.
                let logs_taken = worth_all
                    .0
                    .iter()
                    .flat_map(|&at| makings(&recipes[at]))
                    .filter(|&(kind, _)| kind == LOG)
                    .map(|(_, count)| count)
                    .fold(0, u32::saturating_add);
                let logs_missing = logs_taken
                    .max(logs_ahead)
                    .saturating_sub(logs_had)
                    .saturating_add(parts_wanted().get(&LOG).copied().unwrap_or(0));
                let logs_a_tree = entries(reading.timber)
                    .map(|(_, words)| Timber::read(words))
                    .filter(|timber| timber.log == LOG)
                    .map(|timber| timber.logs)
                    .max()
                    .unwrap_or(1);
                let trees = logs_missing.div_ceil(logs_a_tree.max(1));
                let fell_at_once = usize::try_from(trees).unwrap_or(0).max(fell_at_once);
                let to_fell = grown_trees.len().min(fell_at_once);
                calls.entry(roles::WOODCUTTER).or_insert((0, 0)).0 = if logs_short {
                    u32::try_from(to_fell).unwrap_or(u32::MAX)
                } else {
                    0
                };
                let mut stored: BTreeMap<u32, u32> = BTreeMap::new();
                for (&(_, kind), &count) in &in_store {
                    let all = stored.entry(kind).or_insert(0);
                    *all = all.saturating_add(count);
                }
                let mut need: BTreeMap<u32, u32> = BTreeMap::new();
                for recipe in worth_all.0.iter().map(|&at| &recipes[at]) {
                    for (kind, count) in makings(recipe) {
                        let most = need.entry(kind).or_insert(0);
                        *most = (*most).max(count);
                    }
                }
                let made_now: BTreeSet<u32> =
                    worth_all.0.iter().map(|&at| recipes[at].makes).collect();
                let spare_apart: Vec<usize> = (0..taking.len())
                    .filter(|&at| {
                        let kind = taking[at].takes;
                        !worth_all.1.contains(&kind)
                            && !made_now.contains(&kind)
                            && book.past_stock(kind, &stored, &lying_about)
                    })
                    .collect();
                let mut apart_wanted: BTreeSet<usize> = BTreeSet::new();
                let mut apart_giving: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
                for &at in &spare_apart {
                    for (kind, _) in apart::gives(&taking[at]) {
                        if worth_all.1.contains(&kind) {
                            apart_wanted.insert(at);
                        }
                        apart_giving.entry(kind).or_default().push(at);
                    }
                }
                let handy = obtainable
                    .iter()
                    .copied()
                    .filter(|kind| have_there.contains_key(kind) || made_in.contains_key(kind))
                    .collect();
                Work {
                    in_store,
                    stored,
                    need,
                    made_now,
                    apart_wanted,
                    apart_giving,
                    handy,
                    lying_about,
                    have_there,
                    made_in,
                    kept,
                    pick_recipes,
                    tool_recipes,
                    worth_all,
                    alone,
                    aloud_at,
                    held_for_work,
                    calls,
                    asked_makes,
                    logs_had,
                    fell_at_once,
                }
            }
        };
        let work = || {
            common.work.get_or_init(|| {
                let key = work_key();
                if let Some(kept) = WORKS
                    .with(lineage, |kept| (kept.key == key).then(|| kept.work.clone()))
                    .flatten()
                {
                    return kept;
                }
                let work = Arc::new(work_out());
                WORKS.with(lineage, |kept| {
                    kept.key = key;
                    kept.work = Some(Arc::clone(&work));
                });
                work
            })
        };
        // Each level's regions, and those with marked rock beside them, so
        // a miner in a region with none need not search it (D-126).
        let marked_at = |(x, y): (i32, i32), z: i32| !planning || to_dig.contains(&(x, y, z));
        let decor = || {
            common.decor.get_or_init(|| {
                let mut decor = DecorOn::new();
                let fitted = fitted
                    .iter()
                    .filter_map(|(&item, &(_, at))| Some((item, at, catalogue.kind(item)?)));
                for (item, (x, y, z), kind) in view().loose.iter().copied().chain(fitted) {
                    if let Some(words) = does(reading.decor, kind) {
                        let beauty = Decor::read(words).beauty;
                        decor.entry(z).or_default().push((beauty, item, (x, y)));
                    }
                }
                decor
            })
        };
        let reach_out = |before: &BTreeMap<i32, Front>| {
            use std::hash::{Hash, Hasher};
            // Only the levels reached are looked at: the first, and those
            // a stair or a hole joins to one above (D-150); any other
            // might have rock.
            let levels_reached = reached_levels(&stairs, reading.air);
            let ((ground, ground_regions), _) = ground();
            // The rock marked on each level, hashed: a level is worked out
            // again only when its ground or its marks change (D-455).
            let mut marks: BTreeMap<i32, colony_core::keyhash::KeyHasher> = BTreeMap::new();
            for &(x, y, z) in to_dig.iter().filter(|_| planning) {
                (x, y).hash(marks.entry(z).or_default());
            }
            let fronts: BTreeMap<i32, Front> = ground
                .iter()
                .filter(|&(z, _)| levels_reached.contains(z))
                .filter_map(|(&z, level)| {
                    let regions = ground_regions.get(&z)?;
                    let marked = (planning, marks.get(&z).map_or(0, Hasher::finish));
                    let kept = before
                        .get(&z)
                        .filter(|kept| kept.of(level, regions, marked));
                    let front = kept.cloned().unwrap_or_else(|| {
                        // The regions beside rock a miner may dig, and that
                        // rock by tile, with the floor beside each (D-455).
                        let rocks: Frontier = level
                            .rock
                            .iter()
                            .filter(|&&(_, tile)| inner(tile) && marked_at(tile, z))
                            .filter_map(|&(_, tile)| {
                                let beside = sides(tile).map(|stand| regions.of(stand));
                                beside
                                    .iter()
                                    .any(Option::is_some)
                                    .then(|| (tile, (level.ore.contains(&tile), beside)))
                            })
                            .collect();
                        let beside: BTreeSet<u32> = rocks
                            .values()
                            .flat_map(|(_, beside)| beside.iter().flatten().copied())
                            .collect();
                        Front {
                            ground: Arc::clone(level),
                            regions: Arc::clone(regions),
                            marks: marked,
                            beside: Arc::new(beside),
                            rocks: Arc::new(rocks),
                        }
                    });
                    Some((z, front))
                })
                .collect();
            let beside_rock = fronts
                .iter()
                .map(|(&z, front)| (z, Arc::clone(&front.beside)))
                .collect();
            let frontiers = fronts
                .iter()
                .map(|(&z, front)| (z, Arc::clone(&front.rocks)))
                .collect();
            let joined = joined_regions(ground_regions, &stairs);
            ((levels_reached, beside_rock, joined, frontiers), fronts)
        };
        // What `reach` is worked out of besides the ground, hashed: the
        // stairs and the rock marked to dig. While they and every level's
        // ground are as last tick's, last tick's reach is this tick's
        // (D-371): the ground the very levels kept, not their columns
        // hashed, which for a wide earth took longer than all else in
        // the tick (D-455).
        let reach_key = || {
            use std::hash::{Hash, Hasher};
            let mut hash = colony_core::keyhash::KeyHasher::default();
            stairs.hash(&mut hash);
            to_dig.hash(&mut hash);
            planning.hash(&mut hash);
            hash.finish()
        };
        let reach = || {
            common.reach.get_or_init(|| {
                let key = reach_key();
                let (levels, _) = ground();
                let (kept, before) = REACHES.with(lineage, |kept| {
                    let same = kept.key == key && same_levels(&kept.made_of, levels);
                    (kept.reach.clone().filter(|_| same), kept.fronts.clone())
                });
                let (reach, fronts) = kept.map_or_else(
                    || {
                        let (reach, fronts) = reach_out(&before);
                        (Arc::new(reach), fronts)
                    },
                    |kept| (kept, before.clone()),
                );
                REACHES.with(lineage, |kept| {
                    kept.key = key;
                    kept.made_of = levels.clone();
                    kept.reach = Some(Arc::clone(&reach));
                    kept.fronts = fronts;
                });
                reach
            })
        };

        // Each system works out first the pieces they share that the
        // other does not start with, and then takes the rest, each worked
        // out once (D-240): `think` the recipes worth working, `tasks`
        // the view, the ground, the loads and the minds, side by side.
        if intents.is_some() {
            rooms();
            offered();
            work();
        } else {
            view();
            ground();
            loads();
            reach();
            policies();
            decor();
        }
        let offered = offered();
        // What may be drunk from: the pools, and the casks lying loose
        // (D-235).
        let drunk_from: Vec<(u32, Spot)> = offered.get(&places::POOLS).cloned().unwrap_or_default();
        let view = view();
        let View {
            loose,
            bed_at,
            called,
            minds,
            bonds,
            ..
        } = view;
        let (chests, _) = rooms();
        let ((ground, ground_regions), rock_levels) = ground();
        // The ground of a level with none: rock everywhere.
        let no_ground = new_ground();
        // Where a thing may be set down off what is built: the nearest open
        // tile nothing takes, beside `at` (D-419).
        let beside_built = |at: Spot| {
            colony_core::craft::aside(
                at,
                &|spot: Spot| {
                    ground
                        .get(&spot.2)
                        .is_some_and(|on| on.grid.open((spot.0, spot.1)))
                        && space.free(spot)
                },
                // As far as the level reaches.
                width.max(height),
            )
        };
        // Where one coming up a stair arrives on the surface (D-184).
        let surface_regions = ground_regions.get(&0);
        let tops =
            surface_regions.map_or_else(BTreeSet::new, |regions| stair_regions(regions, &stairs));
        let up_to =
            |at: (i32, i32)| surface_regions.is_none_or(|regions| up_to(regions, &tops, at));
        let rock_left = |z: i32| rock_levels.contains(&z);
        let loads = loads();
        let work: &Work = work();
        let Work {
            kept,
            pick_recipes,
            tool_recipes,
            worth_all,
            alone,
            held_for_work,
            calls,
            ..
        } = work;
        let (in_store, lying_about) = (&work.in_store, &work.lying_about);
        let (have_there, made_in) = (&work.have_there, &work.made_in);
        let handy = &work.handy;
        let logs_had = work.logs_had;
        let stored_of = |store: u32, kind: u32| stored_in(in_store, store, kind);
        // Where a load goes: to the workshop that makes a thing asked for
        // aloud of it, while its store holds fewer than that takes
        // (D-254); or else to the first that takes it, as any.
        // What is asked for: heard lately, or what a dwarf would trade for
        // now, which it says only now and then (D-266).
        // And stone blocks, while a place the plan marks to build at waits
        // on more of them than the mason's store holds (D-286): the plan
        // asks for them as a dwarf would.
        let blocks_awaited = workshops.get(&MASON).is_some_and(|&(store, _)| {
            marks
                .iter()
                .filter(|(_, mark, _)| to_build_at(mark.kind))
                .any(|(_, mark, _)| blocks_for(mark, &prints) > stored_of(store, STONE_BLOCK))
        });
        let asked_for: BTreeSet<u32> = barter_of
            .values()
            .map(|barter| barter.want)
            .filter(|&want| want != 0)
            .chain(view.wanted_aloud.keys().copied())
            .chain(parts_wanted().keys().copied())
            .chain(blocks_awaited.then_some(STONE_BLOCK))
            // And coins, while the coffer wants more (D-492): the treasury
            // asks for them. Before, nobody carried the bars out of the
            // smelter's store to the mint, and it stood idle.
            .chain(
                worth_all
                    .0
                    .iter()
                    .any(|&at| recipes[at].makes == COIN)
                    .then_some(COIN),
            )
            .collect();
        let asked_store = |kind: u32| {
            worth_all
                .0
                .iter()
                .map(|&at| &recipes[at])
                .filter(|recipe| asked_for.contains(&recipe.makes))
                .filter_map(|recipe| Some((recipe, *workshops.get(&recipe.at)?)))
                .find(|&(recipe, (store, _))| {
                    room_for_input(store, kind)
                        && makings(recipe)
                            .iter()
                            .any(|&(of, count)| of == kind && stored_of(store, kind) < count)
                })
                .map(|(_, store)| store)
        };
        let haul_to = |kind: u32| asked_store(kind).or_else(|| store_for(kind));
        // And what such a thing is made of lying in another workshop's
        // store, where it was made, a load to haul there too (D-266):
        // before, a bar smelted stayed in the smelter's store, and the
        // pick asked for of it was never made.
        let store_loads: Vec<(u32, Spot, u32)> = all_shops
            .iter()
            .flat_map(|&(_, store, at)| {
                links
                    .inside(store)
                    .into_iter()
                    .map(move |item| (item, at, store))
            })
            .filter_map(|(item, at, store)| {
                let kind = catalogue.kind(item)?;
                let (to, _) = asked_store(kind)?;
                (to != store).then_some((item, at, kind))
            })
            // What a workshop makes, carried out of its store (D-413): to
            // another that works it, or a stockpile; with its outputs
            // full, anywhere, laid down beside it if nowhere else. And an
            // input lain there unused past `stale_after`, to a stockpile or
            // another that works it, never laid beside it, whence it would
            // be carried back in.
            .chain(all_shops.iter().flat_map(|&(_, store, at)| {
                let full = outputs_full(store);
                let elsewhere = |kind: u32| {
                    pile_for(kind).is_some()
                        || store_for(kind)
                            .is_some_and(|(to, _)| to != store && room_for_input(to, kind))
                };
                let stale = |item: u32| {
                    reading.kept.get(item).is_some_and(|words| {
                        now.wrapping_sub(colony_core::Kept::read(words).since) >= stale_after
                    })
                };
                links
                    .inside(store)
                    .into_iter()
                    .filter_map(|item| Some((item, at, catalogue.kind(item)?)))
                    .filter(|&(item, _, kind)| {
                        if is_output(store, item) && used_at(store, kind) {
                            // What it works too, crowded, only so much as
                            // leaves a batch: else it was carried back in
                            // (D-418).
                            full && kind_held(store, kind)
                                .saturating_sub(items_of(item).unwrap_or(1))
                                >= batch_at(store, kind)
                        } else if is_output(store, item) {
                            // What dwarves fit themselves out with waits
                            // where it was made (D-516).
                            full || (elsewhere(kind) && !fits_out(kind))
                        } else {
                            stale(item) && elsewhere(kind)
                        }
                    })
                    .collect::<Vec<_>>()
            }))
            // All in a store to be taken apart (D-296).
            .chain(
                apart_stores
                    .iter()
                    .flat_map(|&(store, at)| {
                        links.inside(store).into_iter().map(move |item| (item, at))
                    })
                    .filter_map(|(item, at)| Some((item, at, catalogue.kind(item)?))),
            )
            // And what lies on a stockpile, of what a thing asked for is
            // made of and its workshop's store holds too few (D-378):
            // before, nothing set on a stockpile was ever taken off it.
            .chain(
                loose
                    .iter()
                    .filter(|&&(item, at, kind)| {
                        piles.contains(&at)
                            && asked_store(kind).is_some()
                            && reading.owner.get(item).is_none()
                    })
                    .copied(),
            )
            .collect();
        // A load is asked for by a workshop that wants it (D-266). What
        // a store to be taken apart holds waits as much (D-296):
        // else it was never carried out, and the move stood still.
        let emptying = |item: u32| {
            let root = links.root(item).0;
            apart_stores.iter().any(|&(store, _)| root == store)
                // And what a store makes, its outputs full, cleared as
                // much (D-413).
                || (root != item && outputs_full(root) && is_output(root, item))
        };
        // And the colony's coins lying loose, which its treasury asks
        // for as the plan asks for blocks (D-337): else, with any other
        // load asked for waiting, they lay where they fell.
        // The kinds a workshop asks for, of those lying about to haul,
        // each looked up once a tick, not of every load by every dwarf
        // (D-450).
        let asked_kinds: BTreeSet<u32> = loads
            .iter()
            .chain(&store_loads)
            .map(|&(.., kind)| kind)
            .collect::<BTreeSet<u32>>()
            .into_iter()
            .filter(|&kind| asked_store(kind).is_some())
            .collect();
        let asked_load = |item: u32, kind: u32| {
            asked_kinds.contains(&kind)
                || emptying(item)
                || (kind == COIN && coffer.is_some())
                // And a part a workshop's site waits on (D-414).
                || awaited(kind)
        };
        // Which loads are asked for, and who hauls one now, once a tick,
        // not by every dwarf of every load (D-450): with thousands of
        // stones lying about, each weighed them all, and a tick took a
        // tenth of a second.
        let asked_loads: BTreeSet<u32> = loads
            .iter()
            .chain(&store_loads)
            .filter(|&&(item, _, kind)| asked_load(item, kind))
            .map(|&(item, ..)| item)
            .collect();
        let asked_haulers: Vec<u32> = haulers
            .iter()
            .filter(|(_, held)| asked_loads.contains(held))
            .map(|&(other, _)| other)
            .collect();
        // Stone blocks asked for by a place the plan marks to build at on
        // another level than the mason's store (D-320): the first in the
        // plan's turn with fewer lying beside it than it takes asks for
        // them, and the store's blocks are a load to carry down (or up)
        // and set down on a tile beside it, open ground no other site
        // stands on, where its builder takes them up.
        let lying_by = |site: Spot| {
            loose
                .iter()
                .filter(|&&(_, at, kind)| {
                    kind == STONE_BLOCK
                        && at.2 == site.2
                        && at.0.abs_diff(site.0).max(at.1.abs_diff(site.1)) <= site_reach
                })
                .filter_map(|&(item, ..)| catalogue.count(item, STONE_BLOCK))
                .fold(0, u32::saturating_add)
        };
        let mason_shop = workshops.get(&MASON).copied();
        // The colony's wells (D-328): each, where it stands, and its tag.
        let well_list: Vec<(u32, Spot, Pool)> = reading
            .pool
            .slots
            .iter()
            .filter_map(|&pool| {
                let well = Pool::read(reading.pool.get(pool)?);
                let tile = Tile::read(tiles.get(pool)?);
                well.clean.then_some((pool, (tile.x, tile.y, tile.z), well))
            })
            .collect();
        // The pumps over a spring of the level below (D-503): each, where it
        // stands, and the spring.
        let pump_list: Vec<(u32, Spot, u32)> = if reading.pump.slots.is_empty() {
            Vec::new()
        } else {
            let springs: BTreeMap<Spot, u32> = reading
                .basin
                .slots
                .iter()
                .filter_map(|&basin| {
                    let tile = Tile::read(tiles.get(basin)?);
                    Some(((tile.x, tile.y, tile.z), basin))
                })
                .collect();
            reading
                .pump
                .slots
                .iter()
                .filter_map(|&pump| {
                    let Tile { x, y, z } = Tile::read(tiles.get(pump)?);
                    let below = *springs.get(&(x, y, z.saturating_add(1)))?;
                    Some((pump, (x, y, z), below))
                })
                .collect()
        };
        let pump_worked = |dwarf: &Mind| {
            pump_list
                .iter()
                .find(|&&(pump, ..)| dwarf.task == PUMP && thing(pump) == dwarf.aid)
                .map(|&(pump, _, below)| (pump, below))
        };
        let box_coins = |well: u32| {
            links
                .inside(well)
                .into_iter()
                .filter_map(|item| catalogue.count(item, COIN))
                .fold(0, u32::saturating_add)
        };
        // A well wants keeping while coins lie in its box, or it carries
        // no price; its tag is put right as its coins are taken out
        // (D-341). Before, a tag behind by a coin sent the keeper too, and
        // as the wells' water rose and fell it walked from well to well.
        let well_due = |well: u32| {
            well_list
                .iter()
                .any(|&(pool, _, tag)| pool == well && (box_coins(pool) > 0 || tag.price == 0))
        };
        let site_drop: Option<Spot> = mason_shop.and_then(|(_, (_, _, mason_z))| {
            let mut waiting: Vec<&(u32, Mark, Spot)> = marks
                .iter()
                .filter(|&&(_, mark, at)| {
                    to_build_at(mark.kind)
                        && mark.kind != APART_MARK
                        && mark.kind != RAZE_MARK
                        && at.2 != mason_z
                })
                .collect();
            waiting.sort_by_key(|&&(slot, mark, _)| (build_turn(&mark), slot));
            let &&(_, _, (x, y, z)) = waiting
                .iter()
                .find(|&&&(_, mark, at)| lying_by(at) < blocks_for(&mark, &prints))?;
            // Ground the stairs lead to from the first level, so that it is
            // carried where a hauler can walk.
            let joined = &reach().2;
            let open = |at: (i32, i32)| {
                ground.get(&z).is_some_and(|on| on.grid.open(at))
                    && ground_regions
                        .get(&z)
                        .and_then(|regions| regions.of(at))
                        .is_some_and(|region| joined.contains(&(z, region)))
            };
            (-2..=2)
                .flat_map(|dy| (-2..=2).map(move |dx| (x.saturating_add(dx), y.saturating_add(dy))))
                .filter(|&(ax, ay)| ax.abs_diff(x).max(ay.abs_diff(y)) == 2)
                // Not on what is built, a workshop's bay (D-419).
                .find(|&at| {
                    open(at) && !site_spots.contains(&(at.0, at.1, z)) && !built_on((at.0, at.1, z))
                })
                .map(|(ax, ay)| (ax, ay, z))
        });
        // Where a part a workshop's site lacks is carried (D-414): a tile
        // beside the first site in turn that lacks it, as blocks for a site
        // below are; and the things of the kinds the sites lack, in stores,
        // lying about or on a stockpile, loads to carry there.
        let part_drop = |kind: u32| -> Option<Spot> {
            let &(mark, (x, y, z), ..) = lacking().iter().find(|&&(.., of, _)| of == kind)?;
            let joined = &reach().2;
            let open = |at: (i32, i32)| {
                ground.get(&z).is_some_and(|on| on.grid.open(at))
                    && ground_regions
                        .get(&z)
                        .and_then(|regions| regions.of(at))
                        .is_some_and(|region| joined.contains(&(z, region)))
            };
            // What furnishes a place, on it, or before the wall it hangs on
            // (D-498).
            let furnishes =
                |&&(slot, of, _): &&(u32, Mark, Spot)| slot == mark && of.kind == FIT_MARK;
            if marks.iter().find(furnishes).is_some() {
                let sides = [(0, 0), (0, 1), (1, 0), (-1, 0), (0, -1)];
                return sides
                    .into_iter()
                    .map(|(dx, dy)| (x.saturating_add(dx), y.saturating_add(dy)))
                    .find(|&at| open(at))
                    .map(|(ax, ay)| (ax, ay, z));
            }
            (-2..=2)
                .flat_map(|dy| (-2..=2).map(move |dx| (x.saturating_add(dx), y.saturating_add(dy))))
                .filter(|&(ax, ay)| ax.abs_diff(x).max(ay.abs_diff(y)) == 2)
                // Not on what is built, a workshop's bay (D-419).
                .find(|&at| {
                    open(at) && !site_spots.contains(&(at.0, at.1, z)) && !built_on((at.0, at.1, z))
                })
                .map(|(ax, ay)| (ax, ay, z))
        };
        let part_loads: Vec<(u32, Spot, u32)> = all_shops
            .iter()
            .flat_map(|&(_, store, at)| links.inside(store).into_iter().map(move |item| (item, at)))
            .filter_map(|(item, at)| Some((item, at, catalogue.kind(item)?)))
            .chain(loose.iter().copied().filter(|&(item, at, kind)| {
                // Nor the colony's coffer, a stone one like any (D-498): it
                // was carried off to furnish a room.
                !for_a_site(at, kind)
                    && reading.owner.get(item).is_none()
                    && reading.coffer.get(item).is_none()
            }))
            .filter(|&(_, _, kind)| awaited(kind) && part_drop(kind).is_some())
            .collect();
        // How much a load is wanted, in thousandths: fuel, by the torch it is
        // for (D-483); and a part a site waits on, as much as for one gone
        // dark (D-495). Before, coal and logs lay nearer, always, and a mint
        // waited an hour for the two bars in the smelter's store.
        let part_kinds: BTreeSet<u32> = part_loads.iter().map(|&(.., kind)| kind).collect();
        // As much, what the gear somebody lacks is made of, while its bench
        // has less of it than one of each takes (D-516): a colony's miners
        // dug on with bare hands while three logs lay for its picks.
        let mut gear_takes: BTreeMap<(u32, u32), u32> = BTreeMap::new();
        for recipe in recipes.iter().filter(|it| gear_wanted.contains(&it.makes)) {
            for (kind, count) in makings(recipe) {
                let all = gear_takes.entry((recipe.at, kind)).or_insert(0);
                *all = all.saturating_add(count);
            }
        }
        let gear_makings: BTreeSet<u32> = gear_takes
            .into_iter()
            .filter(|&((at, kind), count)| {
                workshops
                    .get(&at)
                    .is_some_and(|&(store, _)| stored_of(store, kind) < count)
            })
            .map(|((_, kind), _)| kind)
            .collect();
        // And whatever lies by the hurt goes before the rest (D-653).
        let by_beds: BTreeSet<u32> = loads
            .iter()
            .filter(|(_, at, _)| hospital.contains(at))
            .map(|&(item, ..)| item)
            .collect();
        let load_want = |item: u32, kind: u32| -> i32 {
            let part = if by_beds.contains(&item)
                || part_kinds.contains(&kind)
                || gear_makings.contains(&kind)
            {
                1000
            } else {
                0
            };
            light_want(item, kind).max(part)
        };
        let store_loads: Vec<(u32, Spot, u32)> = store_loads
            .into_iter()
            .chain(part_loads)
            .chain(
                mason_shop
                    .filter(|_| site_drop.is_some())
                    .into_iter()
                    .flat_map(|(store, at)| {
                        links
                            .inside(store)
                            .into_iter()
                            .filter(|&item| catalogue.is(item, STONE_BLOCK))
                            .map(move |item| (item, at, STONE_BLOCK))
                    }),
            )
            .collect();
        // Whether an iron chain lies in the cell (D-331), and, while none
        // does, its middle, where one is carried, out of a workshop's store.
        let cell_chained = loose
            .iter()
            .any(|&(_, at, kind)| kind == IRON_CHAIN && in_cell(at));
        let cell_drop: Option<Spot> = cell_rect
            .filter(|_| !cell_chained)
            .map(|(x0, y0, x1, y1, z)| (halfway(x0, x1), halfway(y0, y1), z));
        let store_loads: Vec<(u32, Spot, u32)> =
            store_loads
                .into_iter()
                .chain(all_shops.iter().filter(|_| cell_drop.is_some()).flat_map(
                    |&(_, store, at)| {
                        links
                            .inside(store)
                            .into_iter()
                            .filter(|&item| catalogue.is(item, IRON_CHAIN))
                            .map(move |item| (item, at, IRON_CHAIN))
                    },
                ))
                .collect();
        // Each load once, as first listed.
        let store_loads: Vec<(u32, Spot, u32)> = {
            let mut seen = BTreeSet::new();
            store_loads
                .into_iter()
                .filter(|&(item, ..)| seen.insert(item))
                .collect()
        };
        let (made_by, suits) = (&book.made_by, &book.suits);
        let role_takes = &book.role_takes;
        let kept_for = |at: usize| kept[at];
        let steps_to = |kind: u32| {
            if have_there.contains_key(&kind) {
                0
            } else {
                made_in.get(&kind).copied().unwrap_or(u32::MAX)
            }
        };
        let at_hand = |kind: u32| steps_to(kind) != u32::MAX;
        // Whether the work of a workshop suits any of the roles `held`.
        let suited = |held: u32, workshop: u32| {
            suits
                .iter()
                .any(|&(of, at)| at == workshop && trades::holds(held, of))
        };
        let past_stock = |kind: u32| book.past_stock(kind, &work.stored, lying_about);
        let (levels_reached, beside_rock, joined, frontiers): &Reach = reach();
        // How each thing offered and each load is come to (D-479), told once
        // for all who weigh going for it; none, of those only acting.
        let way = |at: Spot| colony_core::tasks::Way::to(at, ground_regions, joined);
        let thinks = intents.is_some();
        let offered_ways: BTreeMap<u32, Vec<colony_core::tasks::Way>> = offered
            .iter()
            .filter(|_| thinks)
            .map(|(&set, things)| (set, things.iter().map(|&(_, at)| way(at)).collect()))
            .collect();
        // And what each load weighs to one who lifts of it what it can:
        // one of what stacks, or all of any other, with what is in it.
        let heft = |item: u32| match catalogue.kind(item) {
            Some(kind) if catalogue.stacks(kind) => catalogue.each(kind),
            _ => links.load(item, &weigh),
        };
        let load_ways: Vec<(colony_core::tasks::Way, u64)> = loads
            .iter()
            .chain(&store_loads)
            .filter(|_| thinks)
            .map(|&(item, at, _)| (way(at), heft(item)))
            .collect();
        let hauled: BTreeSet<u32> = haulers.iter().map(|&(_, held)| held).collect();
        // The rock each miner with none, or who takes up mining now, may
        // head for (D-490).
        let rockless: Vec<(u32, Spot, Option<u32>)> = dwarves
            .slots
            .iter()
            .zip(dwarves.values.chunks(Mind::WORDS))
            .filter(|&(&slot, words)| {
                let chosen = chosen_intents
                    .and_then(|intents| intents.get(slot))
                    .map(Intent::read)
                    .filter(|intent| intent.ready);
                // One whose turn it is not to do what it chose mines on.
                (Mind::read(words).task == MINE
                    || chosen.is_some_and(|intent| intent.choice().task == MINE))
                    && living(slot)
                    && !rests.get(slot).is_some_and(|rest| Rest::read(rest).asleep)
            })
            .filter(|&(slot, _)| {
                let headed = claimed.iter().find(|(of, _)| of == slot);
                !headed.is_some_and(|&(_, spot)| {
                    claims.get(&spot) == Some(slot)
                        && frontiers
                            .get(&spot.2)
                            .is_some_and(|rocks| rocks.contains_key(&(spot.0, spot.1)))
                })
            })
            .filter_map(|(&slot, _)| {
                let Walker { x, y, z, .. } = walkers.get(slot).map(Walker::read)?;
                let region = ground_regions
                    .get(&z)
                    .and_then(|regions| regions.of((x, y)));
                Some((slot, (x, y, z), region))
            })
            .collect();
        let shares = colony_core::tasks::share_rock(
            frontiers,
            |spot| claims.contains_key(&spot),
            &rockless,
            joined,
        );
        // Whether rock is another's: headed for, or its share.
        let rock_taken = |spot: Spot, slot: u32| {
            by_another(claims.get(&spot), slot) || by_another(shares.get(&spot), slot)
        };
        // The regions with rock nobody is headed for, once a tick (D-455).
        let free_rocks = colony_core::tasks::free_rock(frontiers, |spot| {
            claims.contains_key(&spot) || shares.contains_key(&spot)
        });
        let decor = decor();
        let fallen: Vec<(u32, (i32, i32))> = dwarves
            .slots
            .iter()
            // Spent first, the cheaper to ask (D-133).
            .filter(|&&slot| {
                energies
                    .get(slot)
                    .is_some_and(|words| Energy::read(words).amount == 0)
                    && living(slot)
                    && reading.species.get(slot).is_none()
            })
            .filter_map(|&slot| where_lies(slot))
            .collect();
        // The colony's dead, not at rest yet, each with where it lies and
        // the grave marked for it (D-524), on whatever level that is: the one
        // it lies in, or the first nobody lies in, each its own (D-695).
        let graves: BTreeSet<Spot> = marks
            .iter()
            .filter(|(_, mark, _)| mark.kind == GRAVE_MARK)
            .map(|&(_, _, at)| at)
            .collect();
        let the_dead: Vec<(u32, Spot)> = dwarves
            .slots
            .iter()
            .filter(|&&slot| reading.species.get(slot).is_none() && !alive_now.lives(slot))
            .filter(|&&slot| reading.buried.get(slot).is_none())
            .filter_map(|&slot| {
                let walker = Walker::read(walkers.get(slot)?);
                Some((slot, (walker.x, walker.y, walker.z)))
            })
            .collect();
        let filled: BTreeSet<Spot> = the_dead.iter().map(|&(_, lies)| lies).collect();
        let mut open = graves.iter().copied().filter(|at| !filled.contains(at));
        let unburied: BTreeMap<u32, (Spot, Option<Spot>)> = the_dead
            .iter()
            .map(|&(slot, lies)| {
                let own = graves.contains(&lies).then_some(lies);
                (slot, (lies, own.or_else(|| open.next())))
            })
            .collect();
        // Every dwarf as it was: where, at what, working or not, and whom
        // it was feeding; and what each feels for each other (D-82).
        let others: BTreeMap<u32, (i32, i32)> = dwarves
            .slots
            .iter()
            .filter_map(|&slot| {
                let walker = Walker::read(walkers.get(slot)?);
                Some((slot, (walker.x, walker.y)))
            })
            .collect();
        let down: BTreeSet<u32> = fallen.iter().map(|&(slot, _)| slot).collect();
        // Who pays out of a coffer (D-164, D-459): whoever carries the key
        // its lock opens to, the treasurer for the first; with no lock,
        // the treasurer.
        let keeper_of = |coffer: u32| -> Option<u32> {
            let holder = reading
                .lock
                .get(coffer)
                .map_or(polity.treasurer.slot, |words| {
                    links.root(Lock::read(words).key.slot).0
                });
            Some(holder).filter(|&holder| branch(coffer) || thing(holder) == polity.treasurer)
        };
        // The coffers pay is to be had at (D-458): each with coins in it
        // and a paymaster alive and awake. To those a dwarf the colony
        // owes comes for its pay.
        let paying: BTreeSet<u32> = coffers
            .iter()
            .map(|&(coffer, _)| coffer)
            .filter(|&coffer| {
                coins_of(coffer) > 0
                    && keeper_of(coffer).is_some_and(|keeper| {
                        let asleep = rests
                            .get(keeper)
                            .is_some_and(|words| Rest::read(words).asleep);
                        alive_now.lives(keeper) && !asleep
                    })
            })
            .collect();
        // What each is at, for those who would talk with it (D-513): whom it
        // talks to or calls, and whether it has the time: awake, at its
        // leisure or with nothing to do, or missing company itself.
        let brawling = colony_core::melee::brawling(reading.fighter);
        let bystanders = colony_core::melee::bystanders(reading.witness);
        // Those a fight shook (D-658), and those after a thief (D-657).
        let shaken = colony_core::melee::shaken(reading.shaken);
        let robbed = colony_core::melee::after(reading.reckoning, now);
        // And those that plot to kill another (D-693).
        let plots = colony_core::plot::plots(reading.plot);
        // Who stands where, that none stands on another who need not (D-651):
        // one asleep is at its place as one at work is.
        let standing = colony_core::tasks::aside::Standing::of(
            dwarves
                .entries()
                .filter(|&(slot, _)| alive_now.lives(slot))
                .filter_map(|(slot, words)| {
                    let walker = Walker::read(walkers.get(slot)?);
                    let at = (walker.x, walker.y, walker.z);
                    let mut to = Destination::read(value_mut(destinations, slot)?);
                    let asleep = rests
                        .get(slot)
                        .is_some_and(|words| Rest::read(words).asleep);
                    to.set |= asleep;
                    Some((slot, at, to, asleep || Mind::read(words).working))
                }),
        )
        .clear_of(in_the_way);
        let talkers: BTreeMap<u32, Talker> = dwarves
            .entries()
            .filter(|&(slot, _)| alive_now.lives(slot))
            .map(|(slot, words)| {
                let mind = Mind::read(words);
                let asleep = rests
                    .get(slot)
                    .is_some_and(|words| Rest::read(words).asleep);
                let company = reading.chatter.get(slot).map(Chatter::read);
                let lonely = company.is_some_and(|it| {
                    it.company.saturating_mul(1000) <= it.most.saturating_mul(call_ready)
                });
                let idle = mind.task == UNWIND || (mind.task == MINE && !mind.working);
                // Missing company, it lays its work by for a talk, but no
                // emergency, meal nor bed.
                let kept = matches!(mind.task, EAT | DRINK | SLEEP | ROUGH)
                    || words::tasks::URGENT.contains(&mind.task);
                let between = lonely && !kept;
                let talker = Talker {
                    at_work: mind.working && words::tasks::WORK.contains(&mind.task),
                    task: mind.task,
                    aid: mind.aid,
                    free: !asleep && mind.task != SLEEP && (idle || between),
                    courted: !asleep && !kept,
                    awake: !asleep,
                    lonely,
                    full: company.is_none_or(|it| {
                        it.company.saturating_mul(1000) >= it.most.saturating_mul(chat_fill)
                    }),
                };
                (slot, talker)
            })
            .collect();
        // Sellers a buyer called (D-519), each with the buyer it stands for:
        // while it has the time, neither asleep, at table nor at what cannot
        // wait. Before, buyers ran up behind them at their work.
        let mut heeding: BTreeMap<u32, u32> = BTreeMap::new();
        let called_out = heards
            .slots
            .iter()
            .zip(heards.values.chunks(Heard::WORDS))
            .map(|(_, words)| Heard::read(words))
            .filter(|heard| {
                heard.topic == common_components::speech::CALL
                    && u32::try_from(tick & u64::from(u32::MAX))
                        .unwrap_or(0)
                        .wrapping_sub(heard.said)
                        <= call_patience
            });
        for heard in called_out {
            let (seller, buyer) = (heard.who.slot, heard.speaker.slot);
            let deals = talkers.get(&buyer).is_some_and(|it| {
                it.task == DEAL && alive(generations, it.aid) && links.root(it.aid.slot).0 == seller
            });
            let time = talkers.get(&seller).is_some_and(|it| {
                it.awake
                    && !matches!(it.task, EAT | DRINK | SLEEP | ROUGH | DEAL)
                    && !words::tasks::URGENT.contains(&it.task)
            });
            if deals && time {
                heeding.entry(seller).or_insert(buyer);
            }
        }
        // Who is laying which of the dead to rest, the first of them.
        let mut buriers: BTreeMap<u32, u32> = BTreeMap::new();
        for (&slot, it) in talkers.iter().filter(|(_, it)| it.task == BURY) {
            buriers.entry(it.aid.slot).or_insert(slot);
        }
        // The fierce creatures alive and awake (D-539), each where it is and
        // whom it is after; and where each has its lair.
        let beasts: BTreeMap<u32, Beast> = entries(reading.beast)
            .map(|(slot, words)| (slot, Beast::read(words)))
            .collect();
        // Where a creature lives (D-538): its cavern; or, of none, all the land
        // under the open sky (D-663).
        let lair_of = |beast: &Beast| {
            let open = || Cavern {
                x: width.div_euclid(2),
                y: height.div_euclid(2),
                z: 0,
                rx: width,
                ry: height,
                high: 1,
                ..Cavern::default()
            };
            match reading.cavern.get(beast.home.slot).map(Cavern::read) {
                None if beast.home == Entity::NONE => Some(open()),
                lair => lair,
            }
        };
        // The timid ones of each place (D-663), where each is.
        let timid: Vec<(u32, Spot, Entity)> = beasts
            .iter()
            .filter(|&(&slot, beast)| beast.sees > 0 && beast.harm == 0 && alive_now.lives(slot))
            .filter_map(|(&slot, beast)| {
                let walker = Walker::read(walkers.get(slot)?);
                Some((slot, (walker.x, walker.y, walker.z), beast.home))
            })
            .collect();
        // And the lights that burn: torches, and lamps carried.
        let burning: Vec<Spot> = entries(reading.light)
            .filter(|(_, words)| Light::read(words).fuel > 0)
            .filter_map(|(slot, _)| {
                let walker = walkers.get(slot).map(Walker::read);
                let carried = walker.map(|walker| (walker.x, walker.y, walker.z));
                let stood = || {
                    tiles
                        .get(slot)
                        .map(Tile::read)
                        .map(|tile| (tile.x, tile.y, tile.z))
                };
                carried.or_else(stood)
            })
            .filter(|_| !beasts.is_empty())
            .collect();
        let after: Vec<(u32, Spot, u32)> = beasts
            .iter()
            .filter(|&(&slot, beast)| beast.fierce && alive_now.lives(slot))
            .filter_map(|(&slot, _)| {
                let mind = talkers.get(&slot)?;
                let walker = Walker::read(walkers.get(slot)?);
                (mind.task == HUNT).then_some((slot, (walker.x, walker.y, walker.z), mind.aid.slot))
            })
            .collect();
        // What each knows of the dead (D-532): each loss by who bears it, and
        // who knows of each where it lies.
        let mut losses: BTreeMap<u32, Vec<Loss>> = BTreeMap::new();
        let mut knows_dead: BTreeSet<(u32, u32)> = BTreeSet::new();
        for loss in entries(reading.loss).map(|(_, words)| Loss::read(words)) {
            losses.entry(loss.who.slot).or_default().push(loss);
            knows_dead.extend((!loss.missing).then_some((loss.who.slot, loss.of.slot)));
        }
        // What each of the dead has on it still, that a hand may take off it
        // (D-534).
        let has_on = |body: u32| -> Vec<u32> {
            let hands = hands_of(body).into_iter();
            hands
                .filter_map(|hand| links.held_by(hand))
                .chain(links.worn(body))
                .collect()
        };
        // Those come for their pay, and where they are (D-505).
        let collecting: Vec<(u32, Spot)> = dwarves
            .entries()
            .filter(|(_, words)| Mind::read(words).task == words::tasks::COLLECT)
            .filter_map(|(slot, _)| {
                let walker = Walker::read(walkers.get(slot)?);
                Some((slot, (walker.x, walker.y, walker.z)))
            })
            .collect();
        // Every dwarf by area, to find the nearest without asking each
        // (D-135).
        let crowd = Places::shared(frame, &links, walkers, tiles, attached)
            .only(|slot| others.contains_key(&slot));
        // The first stool lying loose on each level (D-116).
        let mut stools: BTreeMap<i32, u32> = BTreeMap::new();
        for &thing in stacks.slots {
            let loose = links.of(thing).is_some_and(|link| link.how == LOOSE);
            if let Some((_, _, z)) = place_of(thing).filter(|_| loose && catalogue.is(thing, STOOL))
            {
                stools.entry(z).or_insert(thing);
            }
        }
        let warmth = |who: u32, whom: u32| bonds.get(who, whom).map_or(0, |(_, warmth)| warmth);
        // Whom each courts (D-528), once one looks for company: any it might
        // have a child with and is not out with, till one of them is as
        // fond of it, and it of them, as that takes. None but the content,
        // and none while the colony has fewer beds than dwarves: there is
        // no child to be had then, and there is work to do.
        let courting_kept = std::sync::OnceLock::new();
        let courting = || -> &BTreeMap<u32, BTreeSet<u32>> {
            courting_kept.get_or_init(|| {
                let kin: Vec<(u32, u32)> = entries(reading.kin)
                    .map(|(_, words)| Kin::read(words))
                    .map(|kin| (kin.parent.slot, kin.child.slot))
                    .collect();
                let living = dwarves.slots.iter().filter(|&&it| alive_now.lives(it));
                let bedded = reading.bed.slots.len() >= living.count();
                let content = |slot: u32| {
                    let mood = reading.mood.get(slot).map(Mood::read);
                    mood.is_some_and(|mood| mood.level >= 0)
                };
                let grown = entries(reading.sex)
                    .filter(|&(slot, _)| bedded && content(slot) && alive_now.lives(slot))
                    .filter(|&(slot, _)| reading.youth.get(slot).is_none())
                    .map(|(slot, words)| (slot, Sex::read(words)));
                let mut might = colony_core::arrive::matches(&kin, &grown.collect());
                let each_other = |a: u32, b: u32| warmth(a, b).min(warmth(b, a));
                let spoken_for: BTreeSet<u32> = might
                    .iter()
                    .filter(|(one, others)| others.iter().any(|&it| each_other(**one, it) >= bond))
                    .map(|(&one, _)| one)
                    .collect();
                might.retain(|one, _| !spoken_for.contains(one));
                for (&one, others) in &mut might {
                    others.retain(|&it| {
                        !spoken_for.contains(&it) && each_other(one, it) > put_up_with
                    });
                }
                might
            })
        };
        // How loud it is about each place (D-502), worked out once if asked;
        // and of a place to sleep at, for whom, the strangers asleep close
        // by and those it is fond of.
        let din_kept: std::sync::OnceLock<colony_core::calm::Din> = std::sync::OnceLock::new();
        let din = || {
            din_kept.get_or_init(|| {
                let from = (reading.footfall, reading.workshop, tiles);
                colony_core::calm::Din::of(from, loud_apart)
            })
        };
        let beside_bed = |slot: u32, at: Spot| {
            let sleepers = abed.iter().copied().filter(|&(who, _)| who != slot);
            colony_core::calm::strangers(at, sleepers, |who| warmth(slot, who), (bed_near, fond))
        };
        // Those asleep where they get no peace: their rest comes the slower.
        let fitful: BTreeSet<u32> = abed
            .iter()
            .filter(|&&(slot, at)| din().at(at) > din_most || beside_bed(slot, at).0 > 0)
            .map(|&(slot, _)| slot)
            .collect();
        // Those in bed still: their night goes on till they are up.
        let in_bed: BTreeSet<u32> = dwarves
            .entries()
            .filter(|(_, words)| Mind::read(words).task == SLEEP)
            .map(|(slot, _)| slot)
            .chain(abed.iter().map(|&(slot, _)| slot))
            .collect();
        let aided: Vec<u32> = dwarves
            .values
            .chunks(Mind::WORDS)
            .map(Mind::read)
            .filter(|dwarf| dwarf.task == FEED)
            .map(|dwarf| dwarf.aid.slot)
            .collect();
        // The living with a wound that wants tending, and where (D-427):
        // a deep cut or a broken bone not tended; whether it has been
        // looked at, and the role that treats it (D-428), of its worst.
        // One that is grave, a cut of the heart or the head, before all (D-645).
        let mut worst: BTreeMap<u32, (bool, Wound)> = BTreeMap::new();
        for (&part, words) in reading
            .wound
            .slots
            .iter()
            .zip(reading.wound.values.chunks(Wound::WORDS))
        {
            let wound = Wound::read(words);
            let vital = reading.vital.get(part).is_some();
            let grave = colony_core::injury::grave(wound.kind, vital);
            if (grave || colony_core::injury::needs_tending(wound.kind))
                && !wound.tended
                && let Some(body) = links.body(part)
            {
                let had = worst.entry(body).or_insert((grave, wound));
                if (grave, wound.kind) > (had.0, had.1.kind) {
                    *had = (grave, wound);
                }
            }
        }
        // Those with a wound that will not heal of itself, not yet healed,
        // tended or not: they want a hospital bed (D-428).
        let hurt_badly: BTreeSet<u32> = reading
            .wound
            .slots
            .iter()
            .zip(reading.wound.values.chunks(Wound::WORDS))
            .filter(|&(_, words)| colony_core::injury::wants_bed(&Wound::read(words)))
            .filter_map(|(&part, _)| links.body(part))
            .collect();
        let wounded: Vec<Wounded> = worst
            .into_iter()
            // None of the wild (D-584): a healer bled out on its way to bandage
            // the creature that had mauled it.
            .filter(|&(body, _)| living(body) && reading.species.get(body).is_none())
            .filter_map(|(body, (grave, wound))| {
                let (_, at) = where_lies(body)?;
                Some((
                    body,
                    at,
                    wound.known || grave,
                    colony_core::injury::treated_by(wound.kind),
                    grave,
                ))
            })
            .collect();
        // Those a healer or a diagnostician goes to.
        let healed: Vec<(u32, u32)> = dwarves
            .entries()
            .map(|(slot, words)| (slot, Mind::read(words)))
            .filter(|(_, dwarf)| dwarf.task == HEAL || dwarf.task == DIAGNOSE)
            .map(|(slot, dwarf)| (slot, dwarf.aid.slot))
            .collect();
        // How far one is from another, a level as far as it is to climb (D-645).
        let between = |one: u32, other: u32| {
            let at = |slot: u32| others.get(&slot).copied().unwrap_or_default();
            let (a, b) = (at(one), at(other));
            let down = level_of(one).abs_diff(level_of(other));
            let up = down.saturating_mul(level_climb.unsigned_abs());
            a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)).saturating_add(up)
        };
        // Sowing (D-454): the tree a seed's kind plants; while a barrel
        // has room for lamp oil and the colony has fewer trees of what is
        // pressed for it, sown or grown, than a `grove_share`th of its
        // dwarves, the seeds of them lying loose on the surface, nobody's
        // and not yet sown, each where it lies.
        let plants_of = |kind: u32| {
            catalogue
                .entity(kind)
                .and_then(|entity| reading.plants.get(entity))
                .map(|words| Plants::read(words).tree)
        };
        // The kinds of tree such seeds grow into, found once, not for
        // every tree (D-455): a wide surface has thousands.
        let grove_kinds: BTreeSet<u32> = recipes
            .iter()
            .filter(|recipe| jar_of(recipe.makes).is_some())
            .flat_map(makings)
            .filter_map(|(seed, _)| plants_of(seed))
            .collect();
        let groves = entries(reading.tree)
            .filter(|(_, words)| grove_kinds.contains(&Tree::read(words).kind))
            .count()
            .saturating_add(
                // Seeds, not what else goes back to the earth (D-539).
                reading
                    .sown
                    .slots
                    .iter()
                    .filter(|&&seed| reading.stack.get(seed).is_some())
                    .count(),
            );
        let grove_share = usize::try_from(tuned_u32("grove_share")?.max(1)).unwrap_or(1);
        let sowing_wanted = jar_of(content::kinds::LAMP_OIL)
            .and_then(barrel_for)
            .is_some()
            && groves < dwarves.slots.len().div_ceil(grove_share);
        let seeds: Vec<(u32, (i32, i32))> = view
            .loose
            .iter()
            .filter(|_| sowing_wanted)
            .filter(|&&(seed, (_, _, z), kind)| {
                z == 0
                    && pressed.contains(&kind)
                    && plants_of(kind).is_some()
                    && reading.sown.get(seed).is_none()
                    && reading.owner.get(seed).is_none()
            })
            .map(|&(seed, (x, y, _), _)| (seed, (x, y)))
            .collect();
        // What each dwarf asks of its body: to drink from, to lie down.
        let mut drinking: Vec<(u32, Entity)> = Vec::new();
        let mut pouring: Vec<(u32, Pour)> = Vec::new();
        let mut sowing: BTreeSet<u32> = BTreeSet::new();
        let mut waries_now: BTreeMap<u32, Wary> = BTreeMap::new();
        let mut lying_down: Vec<u32> = Vec::new();
        let mut thoughts: Vec<(u32, Thought)> = Vec::new();
        // With a plan and rock below the deepest level reached, a stair's
        // blocks are kept in the mason's store for the way down, as the
        // plan keeps them from the workshops it sites (D-150): a builder
        // takes only what lies beyond them (D-228).
        let deepest = levels_reached.iter().copied().max().unwrap_or(0);
        let stair_kept = if planning && rock_levels.iter().any(|&z| z > deepest) {
            stair_blocks
        } else {
            0
        };
        // Supplies by the miners at work below (D-235): each the plan's
        // mark and where it is; the casks there are, a thing that holds
        // water neither worn nor mopping with; and those carrying things
        // down, each with the thing and the supply it goes to.
        let supplies: Vec<(u32, Spot)> = marks
            .iter()
            .filter(|(_, mark, _)| mark.kind == SUPPLY_MARK && mark.what == 0)
            .map(|&(slot, _, at)| (slot, at))
            .collect();
        let cask = |item: u32| {
            soaks_of(item).is_some_and(|soaks| !soaks.mops && soaks.grip == 0)
                // Nor what a dwarf carries its own water in (D-516).
                && !catalogue.is_skin(item)
        };
        let stockers: Vec<(u32, u32, u32)> = dwarves
            .slots
            .iter()
            .zip(dwarves.values.chunks(Mind::WORDS))
            .map(|(&slot, words)| (slot, Mind::read(words)))
            .filter(|(_, dwarf)| dwarf.task == STOCK)
            .filter_map(|(slot, dwarf)| {
                let errand = Errand::read(value_mut(errands, slot)?);
                Some((slot, errand.item.slot, dwarf.aid.slot))
            })
            .collect();
        // What is in the workshops' stores, each where its store is.
        let in_stores: Vec<(u32, Spot)> = all_shops
            .iter()
            .flat_map(|&(_, store, at)| links.inside(store).into_iter().map(move |item| (item, at)))
            .collect();
        let (provisions, cask_want): (Vec<Provision>, i32) = if !supplies.is_empty() {
            // Those at work on each level: there now, or a miner on its
            // way to its rock there.
            let mut workers: BTreeMap<i32, usize> = BTreeMap::new();
            for (&slot, words) in dwarves.slots.iter().zip(dwarves.values.chunks(Mind::WORDS)) {
                if !alive_now.lives(slot) || reading.youth.get(slot).is_some() {
                    continue;
                }
                let heading = destinations
                    .slots
                    .iter()
                    .position(|&at| at == slot)
                    .and_then(|at| {
                        destinations
                            .values
                            .chunks(Destination::WORDS)
                            .nth(at)
                            .map(Destination::read)
                    })
                    .filter(|to| to.set && Mind::read(words).task == MINE)
                    .map_or(level_of(slot), |to| to.z);
                let count = workers.entry(heading).or_default();
                *count = count.saturating_add(1);
            }
            let casks: Vec<(u32, Spot, Water)> = loose
                .iter()
                .map(|&(item, at, _)| (item, at))
                .chain(in_stores.iter().copied())
                .filter(|&(item, _)| cask(item))
                .map(|(item, at)| {
                    (
                        item,
                        at,
                        waters.get(item).map_or(Water::default(), Water::read),
                    )
                })
                .collect();
            let carried: Vec<(u32, Option<u32>)> = stockers
                .iter()
                .filter(|&&(stocker, item, _)| {
                    hands_of(stocker)
                        .into_iter()
                        .any(|hand| links.held_by(hand) == Some(item))
                })
                .map(|&(_, item, supply)| {
                    let most = cask(item)
                        .then(|| waters.get(item).map_or(0, |words| Water::read(words).most));
                    (supply, most)
                })
                .collect();
            // Of the food in the stores, what a recipe makes: a dish or a
            // drink, not what a dish is made of (D-120).
            let dish = |item: u32| {
                catalogue.edible(item)
                    && catalogue
                        .kind(item)
                        .is_some_and(|kind| made_by.contains_key(&kind))
            };
            let stored: Vec<(u32, Spot)> = in_stores
                .iter()
                .copied()
                .filter(|&(item, _)| dish(item))
                .collect();
            let lying: Vec<(u32, Spot)> = loose
                .iter()
                .filter(|&&(item, ..)| catalogue.edible(item))
                .map(|&(item, at, _)| (item, at))
                .collect();
            let filled: Vec<Spot> = pools
                .iter()
                .filter(|&&(pool, (_, _, z))| water_in(pool) >= wet && levels_reached.contains(&z))
                .map(|&(_, at)| at)
                .collect();
            // The most a cask of the catalogue holds.
            let cask_most = entries(reading.soaks)
                .map(|(_, words)| Soaks::read(words))
                .filter(|soaks| !soaks.mops && soaks.grip == 0)
                .map(|soaks| soaks.water)
                .max()
                .unwrap_or(0);
            let stocking = Stocking {
                supplies: &supplies,
                workers: &workers,
                casks: &casks,
                carried: &carried,
                stored: &stored,
                lying: &lying,
                pools: &filled,
                wet,
                climb: level_climb.saturating_mul(distance),
                distance,
                cask_most,
            };
            (stocking.provisions(), stocking.cask_wanted())
        } else {
            (Vec::new(), 0)
        };
        // A cask made spares the miners at a supply that lacks one what an
        // empty one carried down would (D-235).
        let vessel_kind = |kind: u32| {
            catalogue
                .entity(kind)
                .and_then(|entity| reading.soaks.get(entity))
                .map(Soaks::read)
                .is_some_and(|soaks| !soaks.mops && soaks.grip == 0)
                && !colony_core::catalogue::is_skin(kind)
        };
        let minable: BTreeMap<i32, (&Regions, &BTreeSet<u32>)> = beside_rock
            .iter()
            .filter_map(|(&z, beside)| Some((z, (&**ground_regions.get(&z)?, &**beside))))
            .collect();
        // Whether a region of level `z` might have rock to mine from `at`:
        // not if it is known to have none.
        let may_mine = |z: i32, at: (i32, i32)| {
            minable.get(&z).is_none_or(|(regions, beside)| {
                regions.of(at).is_none_or(|region| beside.contains(&region))
            })
        };
        // Thinking, each dwarf on its turn, every `think_every` ticks, or
        // as soon as it has not chosen (D-131).
        // A crowd thinks less often, each dwarf every so many ticks as
        // there are `think_crowd` of them (D-135).
        let think_crowd = u64::try_from(tuned("think_crowd")?).unwrap_or(0);
        let thinkers = u64::try_from(dwarves.slots.len()).unwrap_or(u64::MAX);
        let every = u64::try_from(tuned("think_every")?)
            .unwrap_or(1)
            .max(thinkers.checked_div(think_crowd).unwrap_or(0))
            .max(1);
        // Each dwarf worked out apart, side by side, from what every dwarf
        // was the tick before, and what it comes to applied after, in
        // order of slot, so that the threads change nothing (D-133).
        let think = intents.is_some();
        // What each chose last, which `tasks` carries out this tick.
        let last_of: BTreeMap<u32, Intent> = intents
            .as_deref_mut()
            .map(|intents| {
                intents
                    .entries()
                    .map(|(slot, words)| (slot, Intent::read(words)))
                    .collect()
            })
            .unwrap_or_default();
        let snapshot = |column: &mut WriteColumn<'_>| -> BTreeMap<u32, Vec<u32>> {
            column
                .entries()
                .map(|(slot, words)| (slot, words.to_vec()))
                .collect()
        };
        let (targets_in, errands_in) = (snapshot(destinations), snapshot(errands));
        // What each hand was asked to do last tick (D-417).
        let grips_in = snapshot(grips);
        let jobs: Vec<(u32, Vec<u32>)> = dwarves
            .entries()
            .map(|(slot, words)| (slot, words.to_vec()))
            .collect();
        // A workshop is worked by one dwarf at a time (D-406): the one at
        // work there holds it; with none, of those going there to craft,
        // the first. Before, a carpenter's bench had two at work on it at
        // once.
        let shop_places: BTreeSet<Spot> = all_shops.iter().map(|&(_, _, at)| at).collect();
        let mut held_shops: BTreeMap<Spot, (bool, u32)> = BTreeMap::new();
        for (slot, words) in &jobs {
            let dwarf = Mind::read(words);
            if dwarf.task != CRAFT {
                continue;
            }
            let at = if dwarf.working {
                walkers
                    .get(*slot)
                    .map(Walker::read)
                    .map(|walker| (walker.x, walker.y, walker.z))
            } else {
                targets_in
                    .get(slot)
                    .map(|words| Destination::read(words))
                    .filter(|to| to.set)
                    .map(|to| (to.x, to.y, to.z))
            };
            if let Some(at) = at.filter(|at| shop_places.contains(at)) {
                let claim = (!dwarf.working, *slot);
                let held = held_shops.entry(at).or_insert(claim);
                *held = (*held).min(claim);
            }
        }
        // Of each number, the workshop nearest `from` that no other dwarf
        // holds.
        let free_shops = |from: Spot, slot: u32| -> BTreeMap<u32, (u32, Spot)> {
            // Of each number, how far off its best is, and it.
            type Nearest = ((u32, u32), (u32, Spot));
            let mut best: BTreeMap<u32, Nearest> = BTreeMap::new();
            for &(number, store, at) in &all_shops {
                // One crowded with what it makes is worked still, the
                // slower (D-418).
                if held_shops
                    .get(&at)
                    .is_some_and(|&(_, holder)| holder != slot)
                {
                    continue;
                }
                let off = (
                    at.2.abs_diff(from.2),
                    at.0.abs_diff(from.0).max(at.1.abs_diff(from.1)),
                );
                let kept = best.entry(number).or_insert((off, (store, at)));
                if off < kept.0 {
                    *kept = (off, (store, at));
                }
            }
            best.into_iter()
                .map(|(number, (_, shop))| (number, shop))
                .collect()
        };
        // Another's things a thief might take (D-170), by level, once a
        // tick (D-452): each owned stack lying loose, or in a chest lying
        // loose, its owner, the chest, if it is in one, and where it lies.
        // Before, each dwarf looked through every owned thing in the
        // colony, most of them worn or in packs.
        let mut lying_owned: BTreeMap<i32, Vec<LyingOwned>> = BTreeMap::new();
        let lying_loose = reading.owner.slots.iter().filter_map(|&item| {
            let owner = Owner::read(reading.owner.get(item)?).by.slot;
            let kept = stacks.get(item).is_some()
                && reading.opens.get(item).is_none()
                && reading.room.get(item).is_none()
                && reading.door.get(item).is_none();
            let link = links.of(item).filter(|_| kept)?;
            let chest = match link.how {
                LOOSE => None,
                INSIDE if links.of(link.to.slot).is_some_and(|it| it.how == LOOSE) => {
                    Some(link.to.slot)
                }
                _ => return None,
            };
            let tile = Tile::read(tiles.get(chest.unwrap_or(item))?);
            Some((tile.z, (item, owner, chest, (tile.x, tile.y))))
        });
        for (z, lies) in lying_loose {
            lying_owned.entry(z).or_default().push(lies);
        }
        // The living dwarves by level and where they stand, once a tick,
        // for who sees a thief (D-452): before, each dwarf asked of every
        // other whether it lives and on what level.
        let mut living_by_level: BTreeMap<i32, Vec<(i32, i32)>> = BTreeMap::new();
        for (&other, &at) in &others {
            if alive_now.lives(other) {
                living_by_level.entry(level_of(other)).or_default().push(at);
            }
        }
        let living_near: BTreeMap<i32, colony_core::tasks::Counts> = living_by_level
            .iter()
            .map(|(&z, standing)| (z, colony_core::tasks::Counts::of(standing)))
            .collect();
        // The living, counted once a tick (D-452).
        let eaters = u32::try_from(
            dwarves
                .slots
                .iter()
                .filter(|&&dwarf| alive_now.lives(dwarf))
                .count(),
        )
        .unwrap_or(u32::MAX);
        // The hands about to carry a load together, counted once a tick
        // (D-452).
        let hands_about = u64::try_from(
            others
                .keys()
                .filter(|&&other| alive_now.lives(other))
                .count(),
        )
        .unwrap_or(1);
        // Each dwarf's things, by owner, once a tick (D-452): before, each
        // looked through every owned thing in the colony for its own.
        let mut owned_by: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        let owners = reading
            .owner
            .slots
            .iter()
            .filter_map(|&item| Some((Owner::read(reading.owner.get(item)?).by.slot, item)));
        for (owner, item) in owners {
            owned_by.entry(owner).or_default().push(item);
        }
        // Those playing a game others may join, each with its game, and
        // where they are, by area (D-455).
        let game_of: BTreeMap<u32, (u32, Pastime)> = games_on
            .iter()
            .map(|&(player, item, pastime)| (player, (item, pastime)))
            .collect();
        let players = crowd.only(|player| game_of.contains_key(&player));
        let one = |slot: u32, mut owned: Vec<u32>| -> Option<Outcome> {
            // Its species' mind (D-157).
            let policy = policy_of(slot)?;
            let value = owned.as_mut_slice();
            let mut out = Outcome {
                slot,
                ..Outcome::default()
            };
            if think {
                let ready = last_of.get(&slot).map(|intent| intent.ready);
                let turn = tick.wrapping_add(u64::from(slot)).is_multiple_of(every);
                if ready.is_none_or(|ready| ready && !turn) {
                    return None;
                }
            }
            let (Some(walker), Some(mut target_owned)) = (
                walkers.get(slot).map(Walker::read),
                targets_in.get(&slot).cloned(),
            ) else {
                return None;
            };
            let target_words = target_owned.as_mut_slice();
            // Of each number, the workshop nearest it (D-296); to craft
            // at, the nearest no other dwarf holds (D-406).
            let workshops = nearest_shops((walker.x, walker.y, walker.z));
            let craft_shops = free_shops((walker.x, walker.y, walker.z), slot);
            let mut dwarf = Mind::read(value);
            let mut errand = errands_in
                .get(&slot)
                .map_or(Errand::default(), |words| Errand::read(words));
            let mut target = Destination::read(target_words);
            let (was_at, held_till, worked) = (dwarf.task, target.hold, dwarf.working);
            // The tile it is headed for, if it is the first headed there:
            // rock it would find free, though claimed (D-455).
            // Its share comes first (D-490): with one, it has no rock, and
            // the tile it is headed for is the one it has just dug.
            let own_claim = shares
                .iter()
                .find(|&(_, &of)| of == slot)
                .map(|(&spot, _)| spot)
                .or_else(|| {
                    Some((target.x, target.y, target.z))
                        .filter(|spot| target.set && claims.get(spot) == Some(&slot))
                });
            let rock_in = |z: i32, region: Option<u32>, ore: bool| {
                colony_core::tasks::rock_to_find(
                    (frontiers, &free_rocks),
                    (z, region),
                    ore,
                    own_claim,
                )
            };
            let here = (walker.x, walker.y);
            // Dealing (D-139): the thing is its own, and the deal settled,
            // once handed over; while another carries it, it goes where
            // that one is; with nobody carrying it, the deal is off.
            let carrier = links.root(dwarf.aid.slot).0;
            let seller = (dwarf.task == DEAL && carrier != slot)
                .then(|| walkers.get(carrier).map(Walker::read))
                .flatten();
            if dwarf.task == DEAL && (carrier == slot || seller.is_none()) {
                (dwarf.paid, dwarf.price) = (0, 0);
            }
            // Whether it called its seller in vain.
            let mut unheeded = false;
            // Calling the seller, which is no headway (D-519).
            let mut hailing = false;
            if let Some(seller) = seller {
                target = Destination {
                    z: seller.z,
                    ..Destination::to(seller.x, seller.y)
                };
                // Within earshot it calls, and comes no nearer till the
                // seller stands for it (D-519), as it talks to a friend
                // (D-513); paid already, it goes on for what it bought.
                let apart = seller.x.abs_diff(here.0).max(seller.y.abs_diff(here.1));
                let heeded = heeding.get(&carrier) == Some(&slot);
                let hears = seller.z == walker.z && apart <= earshot;
                if hears && !heeded && apart > 1 && dwarf.paid == 0 {
                    target.set = false;
                    hailing = !walker.moved;
                    if now.wrapping_sub(dwarf.since) > call_patience {
                        unheeded = true;
                        dwarf.shun_until = now.saturating_add(call_rest);
                        (dwarf.shun_x, dwarf.shun_y, dwarf.shun_z) = (seller.x, seller.y, seller.z);
                    }
                }
            }
            // The goods it pays with, if any, and whether they are the
            // seller's now, in the pack it wears (D-140).
            let goods = (dwarf.task == DEAL && errand.step == FETCH).then_some(errand.item.slot);
            let goods_given = goods.is_none_or(|goods| links.root(goods).0 == carrier);
            let goods_owed = goods.is_some_and(|goods| links.root(goods).0 == slot);
            let seller_pack = seller.and_then(|_| {
                links
                    .worn(carrier)
                    .into_iter()
                    .find(|&pack| containers.get(pack).is_some() && !catalogue.is_belt(pack))
            });
            // Where the seller keeps its coins, to pay into (D-174).
            let seller_purse = seller.and_then(|_| wallet_of(carrier));
            // And the dwarf the treasurer pays (D-164).
            // Or the coffer it carries coins to, put in through its slot
            // (D-459).
            let funded = coffers
                .iter()
                .map(|&(coffer, _)| coffer)
                .find(|&coffer| dwarf.task == PAY && thing(coffer) == dwarf.aid);
            let payee_purse = (dwarf.task == PAY)
                .then(|| wallet_of(dwarf.aid.slot))
                .flatten()
                .or(funded);
            // The treasurer carries to each other coffer what it
            // lacks of the pay owed the dwarves on its level (D-459):
            // one walk with the coins of all who would fetch theirs
            // there, where each would climb to the first coffer.
            let lacks = |other: u32, z: i32| {
                let owed: i32 = others
                    .keys()
                    .filter(|&&payee| level_of(payee) == z && alive_now.lives(payee))
                    .map(|&payee| balance_of(payee).max(0))
                    .fold(0, i32::saturating_add);
                owed.saturating_sub(many(coins_of(other)))
            };
            // The coffer it pays out of, the key to it in its keeping
            // (D-459): the treasurer's the first, a paymaster's another.
            let my_coffer: Option<(u32, Spot)> = coffers
                .iter()
                .copied()
                .find(|&(coffer, _)| keeper_of(coffer) == Some(slot));
            // Its level, and that level's ground (D-116).
            let level = walker.z;
            let Ground {
                grid,
                ore,
                air,
                order,
                ..
            } = ground.get(&level).map_or(&no_ground, |level| level);
            let on_level = |(x, y): (i32, i32)| Destination {
                z: level,
                ..Destination::to(x, y)
            };
            // Its hands, each as able as another (D-174): the one that
            // holds something works on with it, or else the last; with
            // none, it holds nothing.
            let its_hands = hands_of(slot);
            // Its waterskin, found by touch in a pack it wears or in a
            // hand (D-112), and the water it and the body hold.
            let skin = links
                .worn(slot)
                .into_iter()
                .flat_map(|pack| links.inside(pack))
                .chain(its_hands.iter().filter_map(|&hand| links.held_by(hand)))
                .find(|&item| catalogue.is_skin(item));
            let water_of = |slot| waters.get(slot).map_or(Water::default(), Water::read);
            let body = water_of(slot);
            // Its body's energy, water and rest, which its needs come
            // from: weak below a quarter of its energy, and with none left
            // it lies where it fell and does nothing; asleep, it does
            // nothing until it wakes.
            let Needs {
                rest,
                temper,
                spent,
                thirsty,
                starving,
                weary,
                ..
            } = needs(
                slot,
                [energies, waters, rests, tempers, chatters],
                digesting(slot),
                urges,
            );
            // What its needs come from, for its minds to weigh (D-132): the
            // water it holds, its skin's too, its energy with what it has
            // yet to digest, its rest and its company, each with its most.
            let held = waters
                .get(slot)
                .map_or(Water { amount: 1, most: 1 }, Water::read);
            let in_skin = skin.map_or(Water::default(), water_of);
            let energy = energies
                .get(slot)
                .map_or(Energy { amount: 1, most: 1 }, Energy::read);
            let company = chatters.get(slot).map_or(
                Chatter {
                    company: 1,
                    most: 1,
                    ..Chatter::default()
                },
                Chatter::read,
            );
            // Its mood, as `feel` left it (D-82).
            let mood = moods.get(slot).map_or(0, |words| Mood::read(words).level);
            // The dead do nothing at all.
            // Nor are they at anything, on their way anywhere nor asleep
            // (D-531): one that died talking stood there talking on.
            if !living(slot) {
                (dwarf.task, dwarf.aid) = (DEAD, Entity::NONE);
                target.set = false;
                out.target = target.to_words();
            }
            if spent || rest.asleep || !living(slot) {
                out.asked.extend(its_hands.iter().map(|&hand| (hand, IDLE)));
                dwarf.working = false;
                dwarf.write(value);
                out.dwarf = value.to_vec();
                return Some(out);
            }
            // Hauling, the hand that holds its load works (D-320): or part
            // of a stack taken from a store, as much as its hands lift,
            // which is the load now. Before, with a pick in its other hand,
            // the part was in a hand no habit looked at, and the errand
            // still named the rest in the store: it was set down where it
            // was taken.
            let load_hand = its_hands
                .iter()
                .copied()
                .filter(|_| dwarf.task == HAUL)
                .filter_map(|hand| Some((hand, links.held_by(hand)?)))
                .find(|&(_, held)| {
                    held == errand.item.slot
                        || (errand.step == FETCH
                            && store_loads
                                .iter()
                                .any(|&(load, ..)| load == errand.item.slot)
                            && catalogue.kind(held) == catalogue.kind(errand.item.slot))
                });
            if let Some((_, held)) = load_hand {
                errand.item = thing(held);
            }
            // With a load in one hand and going for another (D-514), the
            // other hand works.
            let load_hand = load_hand.or_else(|| {
                let other = (errand.other != Entity::NONE).then_some(errand.other.slot);
                its_hands
                    .iter()
                    .copied()
                    .filter(|_| dwarf.task == HAUL && errand.step == FETCH)
                    .find(|&hand| other.is_some() && links.held_by(hand) != other)
                    .map(|hand| (hand, links.held_by(hand).unwrap_or(errand.item.slot)))
            });
            // Keeping a well, the hand that holds its coins works, to put
            // them in the coffer (D-328).
            let load_hand = load_hand.or_else(|| {
                its_hands
                    .iter()
                    .copied()
                    .filter(|_| dwarf.task == KEEP_WELL)
                    .filter_map(|hand| Some((hand, links.held_by(hand)?)))
                    .find(|&(_, held)| catalogue.is(held, COIN))
            });
            let worker = load_hand.map(|(hand, _)| hand).or_else(|| {
                choice::working_hand(
                    &its_hands,
                    |hand| links.held_by(hand),
                    |item| {
                        catalogue
                            .kind(item)
                            .and_then(|kind| catalogue.food(kind))
                            .is_some()
                    },
                    dwarf.task == EAT,
                )
            });
            let mouth = mouth_of(slot);
            let in_hand = worker.and_then(|hand| links.held_by(hand));
            let in_mouth = mouth.and_then(|part| links.held_by(part));
            // What it remembers: its own purse and pick, and the coins
            // and mushrooms it knows of, as it last saw them. What its
            // hands and mouth hold it knows by touch.
            // What it was told by a dwarf it thinks ill of, it does not
            // believe (D-92).
            let recalled: Vec<Recall> = minds
                .of(slot, memories.values, Recall::WORDS)
                .map(Recall::read)
                .filter(|memory| memory.told == Entity::NONE || warmth(slot, memory.told.slot) >= 0)
                .collect();
            // What it carries, in its hands and in the packs it wears, it
            // knows by touch and holds its own (D-115).
            // What it wears to put things in: its packs, and a belt to
            // hang a hand tool from, which is no pack (D-151).
            // The best of each first, one worn through last (D-525); and
            // what it wears with small pockets, no pack either (D-526).
            let mut wears: Vec<u32> = links
                .worn(slot)
                .into_iter()
                .filter(|&pack| containers.get(pack).is_some())
                .collect();
            wears.sort_by_key(|&it| (std::cmp::Reverse(room_in(it)), it));
            let (belts, others_worn): (Vec<u32>, Vec<u32>) =
                wears.into_iter().partition(|&it| catalogue.is_belt(it));
            let (pockets, mut packs): (Vec<u32>, Vec<u32>) = others_worn
                .into_iter()
                .partition(|&it| catalogue.has_pockets(it));
            let main_pack = packs.first().copied();
            // What it wears besides the best, to be emptied and taken off.
            let old_gear: Vec<u32> = [&belts, &packs, &pockets]
                .into_iter()
                .flat_map(|worn| worn.iter().skip(1).copied())
                .collect();
            let old_thing = old_gear
                .iter()
                .find_map(|&old| links.inside(old).first().copied())
                .or_else(|| old_gear.first().copied());
            packs.extend(&pockets);
            let belt = belts.first().copied();
            // Whether its pack has no place left (D-188).
            let pack_full = main_pack.is_some_and(|pack| {
                containers.get(pack).is_some() && count(&links.inside(pack)) >= room_in(pack)
            });
            // What it could take out of its pack to a store (D-188): what
            // it gathered or was left with for the colony's work, not what
            // it owns, its coins, its keys nor blocks it builds with
            // (D-175).
            let unloadable = |item: u32| {
                reading.owner.get(item).is_none()
                    && catalogue.kind(item).is_some_and(|kind| {
                        kind != COIN
                            && kind != KEY
                            && kind != STONE_BLOCK
                            && material(kind)
                            && store_for(kind).is_some()
                    })
            };
            // Full of what it can empty: a pack full of what it owns and
            // its coins it cannot make room in, so mining waits on it no
            // more (D-213).
            let pack_to_empty = pack_full
                && packs
                    .iter()
                    .flat_map(|&pack| links.inside(pack))
                    .any(unloadable);
            let carried: Vec<u32> = packs
                .iter()
                .chain(&belts)
                .flat_map(|&pack| links.inside(pack))
                .chain(its_hands.iter().filter_map(|&hand| links.held_by(hand)))
                .collect();
            // The mop it carries, if any, and what it holds and has room
            // for (D-219).
            let mop = carried
                .iter()
                .copied()
                .find(|&item| soaks_of(item).is_some_and(|soaks| soaks.mops));
            let mop_held = mop.map_or(Water::default(), water_of);
            // The water on its feet, in the boots it wears, else on its
            // bare feet (D-218).
            let feet = colony_core::slip::feet_of(&links, (reading.sole, reading.film), slot);
            let feet_wet = feet
                .iter()
                .map(|&item| water_of(item).amount)
                .fold(0, u32::saturating_add);
            let wet_feet = feet.iter().copied().find(|&item| water_of(item).amount > 0);
            // Food it carries in its packs (D-151).
            let pack_food: Vec<u32> = packs
                .iter()
                .flat_map(|&pack| links.inside(pack))
                .filter(|&item| catalogue.edible(item))
                .collect();
            // Of it, what holds water to drink (D-153).
            let pack_drink: Vec<u32> = pack_food
                .iter()
                .copied()
                .filter(|&item| {
                    waters
                        .get(item)
                        .is_some_and(|words| Water::read(words).amount > 0)
                })
                .collect();
            // Whether its belt has room for a tool.
            let belt_room = belt.is_some_and(|belt| {
                containers.get(belt).is_some_and(|words| {
                    count(&links.inside(belt)) < Container::read(words).capacity
                })
            });
            // What it wears, where on its body, and the finest thing in
            // its packs to wear where it wears nothing yet (D-166).
            let garb_of = |item: u32| {
                catalogue
                    .kind(item)
                    .and_then(|kind| does(reading.garb, kind))
                    .map(Garb::read)
            };
            let worn_on: BTreeSet<u32> = links
                .worn(slot)
                .into_iter()
                .filter_map(|item| Some(garb_of(item)?.on))
                .collect();
            // Whether a pack, a belt or trousers hold more than what it wears
            // there (D-525).
            let betters = |item: u32| {
                let on = garb_of(item).map(|garb| garb.on);
                let had = [&belts, &packs]
                    .into_iter()
                    .flatten()
                    .filter(|&&it| it != item && garb_of(it).map(|garb| garb.on) == on)
                    .map(|&it| room_in(it))
                    .max();
                catalogue.carries(item) && had.is_none_or(|had| room_in(item) > had)
            };
            let to_wear = packs
                .iter()
                .flat_map(|&pack| links.inside(pack))
                .filter_map(|item| Some((item, garb_of(item)?)))
                .filter(|(_, garb)| !worn_on.contains(&garb.on))
                .max_by_key(|&(item, garb)| (garb.finery, std::cmp::Reverse(item)))
                .map(|(item, _)| item);
            // Dressing (D-166): a thing in hand to wear where it wears
            // nothing yet; or one in its pack, its hand free, or its tool
            // to hang from its belt first, or else put in its pack.
            let tool_in_hand = in_hand.is_some_and(|held| {
                catalogue.digs(held).is_some()
                    || catalogue
                        .kind(held)
                        .is_some_and(|kind| does(reading.tool, kind).is_some())
            });
            // What its body can bear more (D-107).
            let strength = Strength {
                healths,
                brawns: reading.brawn,
                energies,
                rests,
            };
            let carried_room = carry(&links, &strength, slot).map_or(u64::MAX, |most| {
                most.saturating_sub(links.borne(slot, &weigh))
            });
            // With no belt, a tool goes in its pack (D-516): set down for each
            // load, the first picks lay about while their owners dug on with
            // bare hands. But not into its last place, which what it takes
            // up next is to go in, nor with its back so laden that it could
            // take up nothing more.
            let hung_in_pack = main_pack
                .filter(|_| belt.is_none() && carried_room >= unload_room)
                .filter(|&pack| {
                    containers.get(pack).is_some_and(|words| {
                        let inside = count(&links.inside(pack));
                        inside.saturating_add(1) < Container::read(words).capacity
                    })
                });
            let belt = belt.or(hung_in_pack);
            let belt_room = belt_room || hung_in_pack.is_some();
            // Whether its hand can grip a thing, one of it if it stacks, or
            // else with all inside it, as `grasp` weighs it; and whether
            // its body can bear that too, with what it would first put
            // down out of its hand. What it cannot lift it does not go for:
            // it would reach for it without end (D-252).
            // Its working hand's grip, and that of each other hand it has
            // that holds nothing, which lends it (D-314): a body carries
            // with both hands what one cannot grip.
            let grip_of = |hand: u32| hands.get(hand).map(|words| Hand::read(words).grip);
            let grip = worker
                .and_then(grip_of)
                .filter(|&grip| grip > 0)
                .map_or(u64::MAX, |grip| {
                    its_hands
                        .iter()
                        .copied()
                        .filter(|&hand| Some(hand) != worker && links.held_by(hand).is_none())
                        .filter_map(grip_of)
                        .fold(u64::from(grip), |all, more| {
                            all.saturating_add(u64::from(more))
                        })
                });
            let grips = |item: u32| heft(item) <= grip;
            let put_down = in_hand
                .filter(|_| !(tool_in_hand && belt_room))
                .map_or(0, |held| links.load(held, &weigh));
            let lifts = |item: u32| heft(item) <= grip.min(carried_room.saturating_add(put_down));
            let garb_in_hand = in_hand.filter(|&held| {
                garb_of(held).is_some_and(|garb| !worn_on.contains(&garb.on) || betters(held))
            });
            let pack_room =
                main_pack.is_some_and(|pack| count(&links.inside(pack)) < room_in(pack));
            // How many see it where it is, others living on its level
            // within sight (D-170); and how often a thief is convicted,
            // as likely as not if it is not yet known.
            // But itself, if it lives: counted from a table, not by asking
            // of each on its level (D-455).
            let watched = living_near
                .get(&walker.z)
                .map_or(0, |near| near.within((walker.x, walker.y), spent_sight))
                .saturating_sub(u32::from(alive_now.lives(slot)));
            let watched = usize::try_from(watched).unwrap_or(usize::MAX);
            let caught_odds = if polity.thefts == 0 {
                colony_core::society::treasury::WHOLE / 2
            } else {
                polity
                    .convictions
                    .saturating_mul(colony_core::society::treasury::WHOLE)
                    .checked_div(polity.thefts)
                    .unwrap_or(0)
                    .min(colony_core::society::treasury::WHOLE)
            };
            // Blocks in its packs it is not building with (D-175).
            // A tool in its full pack, with room on its belt to hang it
            // from, to make room in the pack (D-277).
            let is_tool = |item: u32| {
                catalogue.digs(item).is_some()
                    || catalogue
                        .kind(item)
                        .is_some_and(|kind| does(reading.tool, kind).is_some())
            };
            let pack_tool: Option<u32> = packs
                .iter()
                .flat_map(|&pack| links.inside(pack))
                .find(|&item| is_tool(item))
                .filter(|_| belt_room && !pack_room);
            let pack_blocks: Option<u32> = packs
                .iter()
                .flat_map(|&pack| links.inside(pack))
                .find(|&item| catalogue.is(item, STONE_BLOCK));
            let spare_blocks = if dwarf.task == BUILD {
                0
            } else {
                // And those in its hand on the way back in: else, taken out of
                // its pack, there were none to return, and it set them down.
                let returning = in_hand.filter(|_| dwarf.task == words::tasks::RETURN);
                packs
                    .iter()
                    .flat_map(|&pack| links.inside(pack))
                    .chain(returning)
                    .filter_map(|item| catalogue.count(item, STONE_BLOCK))
                    .fold(0, u32::saturating_add)
            };
            let dressing = garb_in_hand.is_some()
                || (to_wear.is_some()
                    && (in_hand.is_none() || (tool_in_hand && (belt_room || pack_room))));
            // Its pick: the fastest of its tool, what it owns and what it
            // carries; of equals, its tool. A better one it carries, one it
            // has made, becomes its tool (D-115).
            let felt = |item: u32| {
                let link = links.of(item).unwrap_or_default();
                Recall {
                    who: thing(slot),
                    what: thing(item),
                    by: link.to,
                    how: link.how,
                    mine: true,
                    ..Recall::default()
                }
            };
            // A thing it owns that it saw is its own too, as it remembers
            // it now: a pick sharpened or mended is a new thing in the old
            // one's place, and its memory of the old one is gone (D-232).
            let owns = |what: Entity| {
                reading
                    .owner
                    .get(what.slot)
                    .is_some_and(|words| Owner::read(words).by == thing(slot))
            };
            // Not one another dwarf now owns, though it was its tool or
            // its own when it saw it: passed on, it aimed at it for ever
            // and made do with none, its own lying forgotten (D-308).
            let anothers = |what: Entity| {
                reading
                    .owner
                    .get(what.slot)
                    .is_some_and(|words| Owner::read(words).by.slot != slot)
            };
            let my_pick = recalled
                .iter()
                .filter(|memory| !anothers(memory.what))
                .filter(|memory| {
                    memory.mine || memory.what == dwarf.tool || (!memory.gone && owns(memory.what))
                })
                .map(|memory| (*memory, false))
                // Keeping the stall, what it has in hand is a ware, not its
                // own (D-138).
                .chain(
                    carried
                        .iter()
                        .filter(|&&item| {
                            dwarf.task != TEND
                                || !its_hands
                                    .iter()
                                    .any(|&hand| links.held_by(hand) == Some(item))
                        })
                        .map(|&item| (felt(item), true)),
                )
                // A pick it knows gone ranks below any it carries or knows
                // where to find (D-210): it looks for a lost pick only with
                // no other to dig with. One worn out, soon to go, ranks below
                // any that is not, as it counts on it no more (D-393).
                .filter_map(|(memory, touched)| {
                    let speed = catalogue.digs(memory.what.slot)?;
                    let lasting = !worn.spent(&catalogue, memory.what.slot);
                    Some((
                        (
                            !memory.gone,
                            lasting,
                            speed,
                            memory.what == dwarf.tool,
                            touched,
                        ),
                        memory,
                    ))
                })
                .max_by_key(|&(rank, _)| rank)
                .map(|(_, memory)| memory)
                // With none of its own, the fastest it saw lying loose that
                // no dwarf works with (D-142).
                .or_else(|| {
                    recalled
                        .iter()
                        .filter(|memory| {
                            memory.how == LOOSE
                                && !memory.gone
                                && !in_use.contains(&memory.what.slot)
                        })
                        .filter_map(|memory| {
                            let speed = catalogue.digs(memory.what.slot)?;
                            Some(((speed, std::cmp::Reverse(memory.what.slot)), *memory))
                        })
                        .max_by_key(|&(rank, _)| rank)
                        .map(|(_, memory)| memory)
                });
            if let Some(memory) = my_pick.filter(|memory| carried.contains(&memory.what.slot)) {
                dwarf.tool = memory.what;
            }
            // Where it keeps its coins (D-174).
            let purse = wallet_of(slot).unwrap_or(u32::MAX);
            let purse_entity = wallet_of(slot).map_or(Entity::NONE, thing);
            // Near on its own level; where on any (D-116).
            let level_mate =
                |memory: Option<Recall>| memory.is_some_and(|memory| memory.z == level);
            let placed = |memory: Option<Recall>, at: Option<(i32, i32)>| {
                at.zip(memory).map(|((x, y), memory)| (x, y, memory.z))
            };
            // Things lying loose it heeds only on its own level (D-116).
            let here_recalled: Vec<Recall> = recalled
                .iter()
                .filter(|memory| memory.how != LOOSE || memory.z == level)
                .copied()
                .collect();
            let known = |kind: &dyn Fn(u32) -> bool, how, by| known(&here_recalled, kind, how, by);
            let wallet: Vec<u32> = coins_carried(slot);
            // What lies about it knows only by having seen it or been told
            // of it, or when it is close by where it stands (D-515): not
            // what turned up at the colony's other end. What is in the
            // stores and on the stockpiles is kept, and known to all.
            let remembered: BTreeSet<u32> = recalled
                .iter()
                .filter(|memory| !memory.gone)
                .map(|memory| memory.what.slot)
                .collect();
            let aware = |item: u32, (x, y, z): Spot| {
                let close = z == level && x.abs_diff(here.0).max(y.abs_diff(here.1)) <= aware_of;
                close || remembered.contains(&item)
            };
            // Food lies only on open floor: a mushroom remembered, or told
            // of a tile off, where none could lie is none to walk to.
            let mushrooms: Vec<(u32, (i32, i32))> = known(&food, LOOSE, Entity::NONE)
                .into_iter()
                .filter(|&(_, at)| grid.open(at))
                .collect();
            // Below, the food it remembers lying on the surface too, a
            // climb away, as the pools are (D-153).
            let surface = ground.get(&0).map_or(&no_ground.grid, |first| &first.grid);
            let surface_food: Vec<(u32, (i32, i32))> = recalled
                .iter()
                .filter(|memory| level != 0 && memory.z == 0)
                .filter(|memory| !memory.gone && memory.how == LOOSE && memory.by == Entity::NONE)
                .filter(|memory| food(memory.what.slot) && surface.open((memory.x, memory.y)))
                // Not where it could never walk to from a stair (D-184).
                .filter(|memory| up_to((memory.x, memory.y)))
                .map(|memory| (memory.what.slot, (memory.x, memory.y)))
                .collect();
            // Coins it can get at now, as many as it knows by touch.
            let open = wallet.clone();
            let spendable = wallet
                .iter()
                .filter_map(|&stack| coin(Some(stack)))
                .fold(0, u32::saturating_add);
            // Coins the hand put in the till last tick have been paid.
            let deed = worker
                .and_then(|hand| deeds.get(hand))
                .map_or(Deed::default(), Deed::read);
            let gold = deed.done && deed.count > 0 && deed.kind == COIN;
            // What it owes the colony, as the treasury's books say (D-164).
            let dues = balance_of(slot).saturating_neg().max(0);
            // Only while there is a price to pay: coins a hand puts in the
            // till after the sale settled pay for nothing.
            // Dues into the coffer, and wages into the purse of the dwarf
            // the treasurer pays (D-164), are paid as a price is.
            let paid_in = deed.into == till
                || (dwarf.task == DEAL
                    && seller_purse.is_some_and(|purse| deed.into.slot == purse))
                || (dwarf.task == SETTLE
                    && coffers.iter().any(|&(coffer, _)| deed.into.slot == coffer))
                || (dwarf.task == PAY && payee_purse == Some(deed.into.slot))
                // A draught's price into a well's box (D-326).
                || (dwarf.task == DRINK
                    && reading
                        .pool
                        .get(deed.into.slot)
                        .is_some_and(|words| Pool::read(words).clean));
            if gold && deed.act == PUT && paid_in && dwarf.price > 0 {
                dwarf.paid = dwarf.paid.saturating_add(deed.count);
            }
            // Selling (D-121), what it put in the till it is owed, until the
            // trader puts coins in its hand, or has none to pay with.
            let sold = deed.done && deed.act == PUT && deed.into == till;
            if dwarf.task == SELL && sold {
                // At the price before it sold (D-138).
                let held = held_of.get(&deed.kind).copied().unwrap_or(0);
                let before = held.saturating_sub(deed.count);
                let owed = paying_for(deed.kind, before).saturating_mul(deed.count);
                dwarf.paid = dwarf.paid.saturating_add(owed);
            }
            let unpaid = in_till == 0 && !trader_pays;
            if dwarf.task == SELL && (coin(in_hand).is_some() || unpaid) {
                dwarf.paid = 0;
            }
            let edible = |item: Option<u32>| item.filter(|&item| food(item));
            let (food_in_hand, eating) = (edible(in_hand), edible(in_mouth));
            // A meal handed over settles the sale in full: a coin paid
            // over the price the trader keeps, so no credit is left to hold
            // the dwarf at the stall.
            if dwarf.task == BUY && in_hand == Some(dwarf.aid.slot) && dwarf.price > 0 {
                (dwarf.paid, dwarf.price) = (0, 0);
            }
            if (is(MEAL, food_in_hand) || is(MEAL, eating)) && dwarf.price > 0 {
                (dwarf.paid, dwarf.price) = (0, 0);
            }
            let can_buy = stall
                .filter(|stall| {
                    tended && stall.stock > 0 && worker.is_some() && spendable >= stall.market.price
                })
                .map(|stall| (stall.tile, stall.market.price));
            let stop = |dwarf: &mut Mind, target: &mut Destination, task: u32| {
                *dwarf = Mind {
                    task,
                    working: false,
                    aid: Entity::NONE,
                    ..*dwarf
                };
                target.set = false;
            };
            // What it could do now, each scored (D-81): a need by how empty
            // its body is of it, less how far it must go and what it must
            // pay; work by a steady drive; feeding a fallen dwarf it sees,
            // by care. What it does already counts a little more, so it
            // does not flit from one thing to another, and it does not
            // leave a meal half eaten or half paid for.
            let has_food = in_hand.is_some_and(food);
            let away = |at: (i32, i32)| {
                i32::try_from(at.0.abs_diff(here.0).max(at.1.abs_diff(here.1)))
                    .unwrap_or(i32::MAX)
                    .saturating_mul(distance)
            };
            let open_to_me = |tile: (i32, i32)| !by_another(claims_across.get(&tile), slot);
            // A mushroom it can see is grown: at least half full.
            // The water a thing to eat holds, a fruit's or a drink's
            // (D-153).
            let juice = |item: u32| {
                many(
                    waters
                        .get(item)
                        .map_or(0, |words| Water::read(words).amount),
                )
            };
            let ripe = |mushroom: u32| {
                energies
                    .get(mushroom)
                    .map(Energy::read)
                    .is_some_and(|energy| ripe(energy, ripe_at))
            };
            // A fallen dwarf it cannot see it may have heard cry out.
            let heard_of = |other: u32| called.contains(&(slot, other));
            // Company: the dwarf it thinks most warmly of, nearest first,
            // and not one it thinks ill of (D-92).
            // Those it thinks warmly of first, from its own bonds; with
            // none, the nearest it thinks nothing of (D-135). Those on its
            // own level first, and only then those on another (D-196).
            let fellow = |other: u32| other != slot && !down.contains(&other);
            // Talk takes two (D-513): one that would have company goes to
            // where it can be heard, and calls; and only to one that has the
            // time, not at work, nor sleeping, eating or on an errand.
            // Whoever is called by one it has time for answers it first.
            let calls = |other: u32| {
                talkers
                    .get(&other)
                    .is_some_and(|it| it.task == CHAT && it.aid == thing(slot))
            };
            let near_enough = |other: u32| {
                level_of(other) == level
                    && others.get(&other).is_some_and(|&(x, y)| {
                        x.abs_diff(here.0).max(y.abs_diff(here.1)) <= earshot
                    })
            };
            let caller = || {
                talkers
                    .keys()
                    .copied()
                    .filter(|&other| fellow(other) && calls(other) && near_enough(other))
                    .filter(|&other| warmth(slot, other) > put_up_with)
                    .max_by_key(|&other| (warmth(slot, other), other))
                    .and_then(|other| Some((other, *others.get(&other)?)))
            };
            let courts = |other: u32| {
                let whom = courting().get(&slot);
                whom.is_some_and(|whom| whom.contains(&other))
            };
            // A call draws it while either misses company, and, once they
            // talk, till both have their fill: else a call, answered, was
            // one without end.
            let calls_it = |other: u32| {
                let both = [slot, other].map(|it| talkers.get(&it));
                calls(other)
                    && if dwarf.task == CHAT && dwarf.aid == thing(other) {
                        both.iter().flatten().any(|it| !it.full) || courts(other)
                    } else {
                        both.iter().flatten().any(|it| it.lonely) || courts(other)
                    }
            };
            // To play with, anybody will do, whatever it is at.
            let company_on = |here_only: bool, to_talk: bool| {
                let on = move |other: u32| !here_only || level_of(other) == level;
                let free = |other: u32| {
                    !to_talk
                        || talkers
                            .get(&other)
                            .is_some_and(|it| it.free || (it.task == CHAT && it.aid == thing(slot)))
                };
                bonds
                    .held(slot)
                    .iter()
                    .filter(|&&(other, _, warm)| warm > 0 && fellow(other) && on(other))
                    .filter(|&&(other, ..)| free(other))
                    .filter_map(|&(other, _, warm)| Some((warm, other, *others.get(&other)?)))
                    .max_by_key(|&(warm, other, at)| (warm, std::cmp::Reverse(away(at)), other))
                    .map(|(_, other, at)| (other, at))
                    .or_else(|| {
                        crowd
                            .nearest(here, |other| {
                                fellow(other)
                                    && warmth(slot, other) == 0
                                    && on(other)
                                    && free(other)
                            })
                            .map(|(other, (x, y, _))| (other, (x, y)))
                    })
            };
            // One it might have a child with (D-528), before its friends,
            // till each is as fond of the other as that takes: before, one
            // pair alone ever was, and their children, all of one another's
            // kin, had none.
            let courted = || {
                courting()
                    .get(&slot)?
                    .iter()
                    .copied()
                    .filter(|&other| fellow(other))
                    .filter(|&other| talkers.get(&other).is_some_and(|it| it.courted))
                    .max_by_key(|&other| (warmth(slot, other), level_of(other) == level, other))
                    .and_then(|other| Some((other, *others.get(&other)?)))
            };
            // The one it talks with already, or that calls it, first.
            let with = (dwarf.task == CHAT && calls(dwarf.aid.slot))
                .then(|| Some((dwarf.aid.slot, *others.get(&dwarf.aid.slot)?)))
                .flatten();
            // One it is fond of that a fight shook, to comfort it (D-658).
            let shook = || {
                let all = shaken.iter().filter(|(_, it)| it.most >= MOVING);
                all.filter(|&(&other, _)| {
                    let free = talkers.get(&other).is_some_and(|it| it.free);
                    free && warmth(slot, other) >= fond && fellow(other)
                })
                .max_by_key(|&(&other, it)| (it.depth, other))
                .and_then(|(&other, _)| Some((other, *others.get(&other)?)))
            };
            let friend = with
                .or_else(caller)
                .or_else(courted)
                .or_else(shook)
                .or_else(|| company_on(true, true))
                .or_else(|| company_on(false, true))
                // Missing company, with nobody it likes, it puts up with one
                // it does not (D-522), but for one it hates.
                .or_else(|| {
                    talkers.get(&slot).filter(|it| it.lonely)?;
                    talkers
                        .iter()
                        .filter(|&(&other, it)| fellow(other) && it.free)
                        .map(|(&other, _)| (warmth(slot, other), other))
                        .filter(|&(warm, _)| warm > put_up_with)
                        .max()
                        .and_then(|(_, other)| Some((other, *others.get(&other)?)))
                });
            // What it would craft (D-115): a recipe is worth its work if it
            // makes a pick faster than its own, or a thing a workshop
            // stores that it holds fewer than its most of, or what such a
            // recipe takes; and what such a recipe takes is worth
            // gathering while it mines, into its pack, as far as the pack
            // has room and its body can bear.
            // A pick soon to wear through counts for none: it wants
            // another (D-142); and one gone from where it last saw it
            // (D-381): before, a miner whose pick another held searched
            // for it below for hours, asking for a chisel, missing it.
            let best = my_pick
                .filter(|memory| !memory.gone)
                .filter(|memory| !worn.spent(&catalogue, memory.what.slot))
                .and_then(|memory| catalogue.digs(memory.what.slot))
                .unwrap_or(0);
            // The opener going up wants a stool to stand on (D-116).
            // With a plan, the way it says (D-125).
            let up_next = if planning {
                plan.open && plan.toward < level
            } else {
                !rock_left(level.saturating_add(1)) && rock_left(level.saturating_sub(1))
            };
            let stool_carried = carried
                .iter()
                .copied()
                .find(|&thing| catalogue.is(thing, STOOL));
            let stool_lying = stools.get(&level).copied();
            let wants_stool =
                Some(slot) == opener && up_next && stool_carried.is_none() && stool_lying.is_none();
            // What is worth its work for this dwarf besides what is for any
            // (D-137): a pick faster than its own, and a stool it wants,
            // with all they take in turn.
            let mut worth_mine = (BTreeSet::new(), BTreeSet::new());
            // A tool faster than any it carries for a workshop whose work
            // suits its role (D-137).
            let role = role_of(slot);
            // Whether it is a child, yet to grow up (D-145).
            let young = reading.youth.get(slot).is_some();
            // How unwound it is (D-143); without leisure, as if wholly.
            let leisure = reading
                .leisure
                .get(slot)
                .map_or(Leisure { amount: 1, most: 1 }, Leisure::read);
            let mut paces: BTreeMap<u32, u32> = BTreeMap::new();
            for tool in carried
                .iter()
                .filter(|&&thing| !worn.spent(&catalogue, thing))
                .filter_map(|&thing| tool_of(catalogue.kind(thing)?))
            {
                let pace = paces.entry(tool.workshop).or_insert(craft::PACE);
                *pace = (*pace).max(tool.speed);
            }
            let faster_tool = |tool: &Tool| {
                tool.speed > paces.get(&tool.workshop).copied().unwrap_or(craft::PACE)
                    && suited(role, tool.workshop)
            };
            let mut picks: Vec<usize> = pick_recipes
                .iter()
                .filter(|&&(_, speed)| speed > best)
                .map(|&(at, _)| at)
                .chain(
                    tool_recipes
                        .iter()
                        .filter(|(_, tool)| faster_tool(tool))
                        .map(|&(at, _)| at),
                )
                .collect();
            picks.sort_unstable();
            picks.dedup();
            worth_mine.0.extend(picks.iter().copied());
            let stool: Vec<u32> = wants_stool.then_some(STOOL).into_iter().collect();
            spread(
                recipes,
                made_by,
                &kept_for,
                worth_all,
                &mut worth_mine,
                picks,
                stool,
            );
            // What would mend the pick it digs with, a stone to sharpen
            // it on, or what it carries worn half through, it keeps as it
            // comes by it, while its pack holds fewer than that takes
            // (D-203): gathered, as what its work wants is, but not made
            // nor taken apart for.
            let tool = dwarf.tool.slot;
            let in_pack = |kind: u32| {
                packs
                    .iter()
                    .flat_map(|&pack| links.inside(pack))
                    .filter_map(|thing| catalogue.count(thing, kind))
                    .fold(0, u32::saturating_add)
            };
            let keep_to_mend: BTreeSet<u32> = mending
                .iter()
                .filter(|recipe| {
                    (carried.contains(&tool) && catalogue.is(tool, recipe.takes))
                        || carried.iter().any(|&thing| {
                            catalogue.is(thing, recipe.takes) && worn.worn(&catalogue, thing)
                        })
                })
                .flat_map(|recipe| makings(recipe).into_iter().skip(1))
                .filter(|&(kind, count)| in_pack(kind) < count)
                .map(|(kind, _)| kind)
                .collect();
            // The recipes worth working, for any or for it, in order.
            // Not of what a store holds toward a thing asked for aloud, as
            // above: else a dwarf's own want spent it (D-378).
            let useful: Vec<usize> = worth_all
                .0
                .union(&worth_mine.0)
                .copied()
                .filter(|&at| {
                    let recipe = &recipes[at];
                    let in_its_store = |kind: u32| {
                        workshops
                            .get(&recipe.at)
                            .map_or(0, |&(store, _)| stored_of(store, kind))
                    };
                    aloud(recipe.makes)
                        || choice::short_of(recipe.makes, &work.aloud_at, have_there)
                        || !choice::spends_asked(
                            recipe.at,
                            &makings(recipe),
                            &work.aloud_at,
                            in_its_store,
                        )
                })
                .collect();
            let wanted = |kind: u32| worth_all.1.contains(&kind) || worth_mine.1.contains(&kind);
            // What it carries of its own that it has no use for now, to put
            // away (D-167): not its tool nor a tool of its trade, its purse, a
            // pack, food, a key, its waterskin, a pastime, nor what it would wear; nor what
            // it would make its own pick or stool of (D-189), which it
            // would only make again once put away.
            let for_mine: BTreeSet<u32> = worth_mine
                .0
                .iter()
                .flat_map(|&at| makings(&recipes[at]))
                .map(|(kind, _)| kind)
                .collect();
            // A tool of another's trade: of a workshop most of whose
            // recipes are a role it does not hold (D-283).
            let others_tool = |kind: u32| {
                tool_of(kind).is_some_and(|tool| {
                    let mut roles: BTreeMap<u32, u32> = BTreeMap::new();
                    for recipe in recipes.iter().filter(|recipe| recipe.at == tool.workshop) {
                        let count = roles.entry(recipe.role).or_insert(0);
                        *count = count.saturating_add(1);
                    }
                    roles
                        .iter()
                        .max_by_key(|&(&role, &count)| (count, std::cmp::Reverse(role)))
                        .is_some_and(|(&trade, _)| !trades::holds(role, trade))
                })
            };
            // Of what it would make its own pick or stool of, the first
            // stack of each kind in its packs: another of that kind, of a
            // kind that does not stack, is more than it needs (D-284).
            let mut first_making: BTreeMap<u32, u32> = BTreeMap::new();
            for item in packs.iter().flat_map(|&pack| links.inside(pack)) {
                if let Some(kind) = catalogue.kind(item).filter(|kind| for_mine.contains(kind)) {
                    first_making.entry(kind).or_insert(item);
                }
            }
            // A pick besides the one it digs with, while it carries that
            // one, not soon worn through, is a spare to put away (D-382):
            // left in its pack, spares were set down by the mines and
            // taken by those with none.
            let spare_pick = |item: u32| {
                my_pick.is_some_and(|memory| {
                    !memory.gone
                        && memory.what.slot != item
                        && carried.contains(&memory.what.slot)
                        && !worn.spent(&catalogue, memory.what.slot)
                })
            };
            let keepsake = |item: u32| {
                let kind = catalogue.kind(item).unwrap_or(u32::MAX);
                reading
                    .owner
                    .get(item)
                    .is_some_and(|words| Owner::read(words).by.slot == slot)
                    && (catalogue.digs(item).is_none() || spare_pick(item))
                    && (does(reading.tool, kind).is_none() || others_tool(kind))
                    && containers.get(item).is_none()
                    && !catalogue.edible(item)
                    && reading.opens.get(item).is_none()
                    // Nor what holds water for it, its waterskin (D-267).
                    && waters.get(item).is_none()
                    && does(reading.pastime, kind).is_none()
                    && Some(item) != to_wear
                    && first_making.get(&kind).is_none_or(|&first| first != item)
            };
            let keepsakes: Vec<u32> = packs
                .iter()
                .flat_map(|&pack| links.inside(pack))
                .filter(|&item| keepsake(item))
                .collect();
            // What its pack holds of each kind.
            let mut packed: BTreeMap<u32, u32> = BTreeMap::new();
            let in_packs = packs.iter().flat_map(|&pack| links.inside(pack));
            for stack in in_packs.filter_map(|thing| Some(Stack::read(stacks.get(thing)?))) {
                let held = packed.entry(stack.kind).or_insert(0);
                *held = held.saturating_add(stack.count);
            }
            // What it put away in its own chests, its own (D-164), counts
            // with what it carries, for whether it has made enough (D-189): before, a
            // thing put away was made again.
            let mut kept = packed.clone();
            let own_chests = chests
                .iter()
                .filter(|&&(_, _, owner, _)| owner == Some(slot));
            for stack in own_chests
                .flat_map(|&(chest, ..)| links.inside(chest))
                .filter_map(|thing| Some(Stack::read(stacks.get(thing)?)))
            {
                let held = kept.entry(stack.kind).or_insert(0);
                *held = held.saturating_add(stack.count);
            }
            // And what of its own it set down, its pack full (D-279): before,
            // what it set down was made again, and again (D-282).
            // Its own, from the things by owner (D-452, D-455).
            let set_down = owned_by
                .get(&slot)
                .into_iter()
                .flatten()
                .filter(|&&item| links.of(item).is_some_and(|link| link.how == LOOSE))
                .filter_map(|&item| Some(Stack::read(stacks.get(item)?)));
            for stack in set_down {
                let held = kept.entry(stack.kind).or_insert(0);
                *held = held.saturating_add(stack.count);
            }
            // As many of each as a recipe worth working takes: made only for
            // what wants it, a thing is not made again while it carries as
            // many (D-137).
            let mut need = work.need.clone();
            for recipe in worth_mine.0.iter().map(|&at| &recipes[at]) {
                for (kind, count) in makings(recipe) {
                    let most = need.entry(kind).or_insert(0);
                    *most = (*most).max(count);
                }
            }
            // What it keeps that is worth making for its own sake, as one
            // asked for aloud, it makes no more of while it carries a
            // batch, or as many as a recipe takes (D-175); what is worth
            // making for itself, a pick or a stool and what they take,
            // while it carries one, or as many as a recipe takes (D-183).
            let carried_enough = |at: usize| {
                let recipe = &recipes[at];
                let carried = kept.get(&recipe.makes).copied().unwrap_or(0);
                let needed = need.get(&recipe.makes).copied().unwrap_or(0);
                if worth_mine.0.contains(&at) {
                    return choice::carried_enough_for_me(carried, needed);
                }
                // A making for the colony's work, by what all who would
                // use it hold (D-200).
                let carried = if alone.contains(&at) {
                    carried
                } else {
                    carried.max(held_for_work.get(&recipe.makes).copied().unwrap_or(0))
                };
                choice::carried_enough(
                    carried,
                    needed,
                    alone.contains(&at),
                    recipe.keeps,
                    recipe.yields,
                )
            };
            // Its makings in its pack, or in the workshop's store (D-128);
            // at a workshop with a side to stand at that the stairs come up
            // to: not one shut in by others and rock (D-278).
            let to_hand = |recipe: &Recipe, makings: &[(u32, u32)]| {
                let &(store, tile) = craft_shops.get(&recipe.at)?;
                // On the first level, not one shut in; below, as the
                // stairs lead (D-296).
                (tile.2 != 0 || up_to((tile.0, tile.1))).then_some(())?;
                makings
                    .iter()
                    .all(|&(kind, count)| {
                        packed.get(&kind).copied().unwrap_or(0) >= count
                            || stored_of(store, kind) >= count
                    })
                    .then_some((recipe.number, tile, recipe.role, recipe.makes))
            };
            // What it carries worn half through, and what mends each
            // (D-142).
            let mends: Vec<&Recipe> = mending
                .iter()
                .filter(|recipe| {
                    carried.iter().any(|&thing| {
                        catalogue.is(thing, recipe.takes) && worn.worn(&catalogue, thing)
                    })
                })
                .collect();
            // What it could take apart (D-163): a thing of a kind the colony
            // neither wants nor makes, nor keeps stocked but past its most,
            // in what it wears
            // or the workshop's store, but the best tool it carries, for a
            // part or leftover of it that something worth working wants,
            // with whatever else it takes to hand.
            let mut made_now = work.made_now.clone();
            made_now.extend(worth_mine.0.iter().map(|&at| recipes[at].makes));
            let spare = |kind: u32| !wanted(kind) && !made_now.contains(&kind) && past_stock(kind);
            let wearing: Vec<u32> = links
                .worn(slot)
                .into_iter()
                .filter(|&pack| containers.get(pack).is_some())
                .collect();
            let apart_to_hand = |recipe: &Recipe| {
                let &(store, _) = craft_shops.get(&recipe.at)?;
                let makings = makings(recipe);
                if catalogue.stacks(recipe.takes) {
                    return to_hand(recipe, &makings);
                }
                let places = (wearing.as_slice(), Some(store));
                let kind = recipe.takes;
                craft::to_take_apart(&links, &catalogue, &worn, reading.tool, slot, places, kind)?;
                to_hand(recipe, &makings[1..])
            };
            // Of those the colony has spare, as any dwarf would.
            // Only those giving what the colony's work or its own wants:
            // the same, in the same order, as all looked through (D-372).
            let mut giving_wanted = work.apart_wanted.clone();
            for kind in &worth_mine.1 {
                giving_wanted.extend(work.apart_giving.get(kind).into_iter().flatten());
            }
            let takes_apart = giving_wanted
                .into_iter()
                .map(|at| &taking[at])
                .filter(|recipe| spare(recipe.takes));
            let crafts: Vec<(u32, Spot, u32, u32)> = useful
                .iter()
                .copied()
                .filter(|&at| !carried_enough(at))
                .map(|at| &recipes[at])
                .filter_map(|recipe| to_hand(recipe, &makings(recipe)))
                // A thing to mend, with what mends it to hand.
                .chain(
                    mends
                        .iter()
                        .filter_map(|recipe| to_hand(recipe, &makings(recipe)[1..])),
                )
                .chain(takes_apart.filter_map(apart_to_hand))
                .collect();
            // How blunt the pick it digs with is, past half worn through,
            // in thousandths of the rest of its life, for the recipes that
            // would mend it (D-203).
            let bluntness = worn
                .of(&catalogue, tool)
                .filter(|_| carried.contains(&tool))
                .map_or(0, |(used, lasts)| {
                    let half = lasts / 2;
                    used.saturating_sub(half)
                        .saturating_mul(1000)
                        .checked_div(lasts.saturating_sub(half))
                        .unwrap_or(0)
                });
            let blunt = |number: u32| {
                let mends_tool = mends
                    .iter()
                    .any(|recipe| recipe.number == number && catalogue.is(tool, recipe.takes));
                if mends_tool { many(bluntness) } else { 0 }
            };
            let forager = useful.iter().map(|&at| &recipes[at]).any(|recipe| {
                makings(recipe).iter().any(|&(kind, _)| kind == MUSHROOM)
                    && trades::holds(role, recipe.role)
            });
            // What it senses of itself, and of each place it could do
            // something at, for its rules to weigh (D-117): a place on the
            // first level a climb away.
            let mut senses = policy.senses();
            // What on its own level it can walk to, in its region, or
            // stand beside if it is solid: below the surface, caves and
            // tunnels are not all joined (D-151).
            let here_region = ground_regions
                .get(&level)
                .and_then(|regions| regions.of(here));
            // Floor by itself: a tile beside it only of what is none
            // (D-490). Before, what lay by a wall was reached from its far
            // side, and one set out for it stood where it was.
            let floors = |regions: &Regions, at: (i32, i32)| -> Vec<u32> {
                regions.of(at).map_or_else(
                    || {
                        let beside = sides(at).into_iter();
                        beside.filter_map(|tile| regions.of(tile)).collect()
                    },
                    |region| vec![region],
                )
            };
            let reachable = |at: (i32, i32)| {
                ground_regions
                    .get(&level)
                    .zip(here_region)
                    .is_some_and(|(regions, here)| floors(regions, at).contains(&here))
            };
            // Whether it can climb at all: the stairs reached from where it
            // stands. Walled in below, what is on the surface is no climb
            // away, and no place to go (D-397). Before, it was, and three
            // dwarves walled in a room set out for the water and food above
            // till they died, never digging out.
            let here_joined = here_region.is_some_and(|region| joined.contains(&(level, region)));
            let climbs = level == 0 || here_joined;
            // What on another level it can walk to by the stairs: it and
            // the thing, or a tile beside it, each where they lead (D-249).
            let by_stairs = |at: (i32, i32), z: i32| {
                here_joined
                    && ground_regions.get(&z).is_some_and(|regions| {
                        let mut floors = floors(regions, at).into_iter();
                        floors.any(|region| joined.contains(&(z, region)))
                    })
            };
            // Whether it can walk onto the floor at `at` itself (D-490).
            let stands_joined = |at: (i32, i32), z: i32| {
                let region = ground_regions.get(&z).and_then(|regions| regions.of(at));
                region.is_some_and(|region| {
                    if z == level {
                        here_region.is_none_or(|here| here == region)
                    } else {
                        here_joined && joined.contains(&(z, region))
                    }
                })
            };
            // Whether it can walk to `at`, on its level or by the stairs:
            // a workshop below with no stair to it is no place to go
            // (D-297).
            let reaches = |(x, y, z): Spot| {
                if z == level {
                    reachable((x, y))
                } else {
                    by_stairs((x, y), z)
                }
            };
            // The nearest rock marked to dig on another level, beside floor
            // the stairs join to where it is (D-268), itself, not a tile of
            // that floor, so that it is claimed (D-490). A level with marked rock somewhere is not
            // enough: rock walled off from the stair's floor drew miners
            // down, and back up, without end.
            let level_marked = to_dig.iter().any(|spot| spot.2 == level);
            let rock_elsewhere = |free: &dyn Fn(Spot) -> bool| {
                to_dig
                    .iter()
                    .filter(|&&(x, y, z)| z != level && free((x, y, z)))
                    .filter(|&&(x, y, z)| {
                        ground.get(&z).is_some_and(|floor| {
                            sides((x, y))
                                .into_iter()
                                .any(|side| floor.grid.open(side) && by_stairs(side, z))
                        })
                    })
                    .map(|&(x, y, z)| ((x, y), z))
                    .min_by_key(|&((x, y), z)| (z.abs_diff(level), away((x, y)), x, y))
            };
            // The stone blocks nobody owns lying where it can walk, for the
            // way it opens: those an opener before it put down (D-256).
            let lying_blocks: Vec<(u32, Spot)> = view
                .loose
                .iter()
                .filter(|&&(_, _, kind)| Some(slot) == opener && kind == STONE_BLOCK)
                .filter(|&&(item, (x, y, z), _)| {
                    reading.owner.get(item).is_none()
                        && if z == level {
                            reachable((x, y))
                        } else {
                            by_stairs((x, y), z)
                        }
                })
                .map(|&(item, at, _)| (item, at))
                .collect();
            // Whether it opens the way the plan wants: the opener, with
            // blocks for a stair in its packs or hands, in the mason's
            // store, or lying about. With none anywhere it would stand
            // waiting for them, and nothing else (D-256).
            // Or a stair the plan marks, another between two levels (D-276).
            let stair_marked =
                planning && !plan.open && marks.iter().any(|(_, mark, _)| mark.kind == STAIR_MARK);
            let opens_way = Some(slot) == opener
                && (plan.open || stair_marked)
                && (!lying_blocks.is_empty()
                    || carried.iter().any(|&item| catalogue.is(item, STONE_BLOCK))
                    || workshops
                        .get(&MASON)
                        .is_some_and(|&(store, _)| stored_of(store, STONE_BLOCK) > 0));
            // The most water a pool or a cask on its own level it can walk
            // to holds, and the food it knows of lying there that it could
            // eat: so near, it need not keep back the climb for them
            // (D-236).
            let water_near = drunk_from
                .iter()
                .filter(|&&(_, (x, y, z))| z == level && reachable((x, y)))
                .map(|&(pool, _)| water_in(pool))
                .max()
                .unwrap_or(0);
            let food_near = mushrooms.iter().filter(|&&(food, _)| ripe(food)).count();
            // Half fed and watered, with room in its pack.
            let fit_to_dig = !pack_to_empty
                && energy.amount.saturating_mul(100) >= energy.most.saturating_mul(fit_to_mine)
                && held
                    .amount
                    .saturating_add(in_skin.amount)
                    .saturating_mul(100)
                    >= held
                        .most
                        .saturating_add(in_skin.most)
                        .saturating_mul(fit_to_mine);
            // Whether it would stand and fight (D-539): grown, a pick to hand,
            // not badly hurt, and either driven to it or not alone at it.
            let mut others_fighting = talkers.iter().filter(|(_, it)| it.task == FIGHT);
            let allied = others_fighting.any(|(&other, _)| other != slot);
            let driven = reading
                .temper
                .get(slot)
                .map(Temper::read)
                .is_some_and(|temper| temper.work.saturating_add(temper.care) >= bold);
            let brave = reading.youth.get(slot).is_none()
                && !hurt_badly.contains(&slot)
                && my_pick.is_some()
                && (driven || allied);
            // The rock it drew for itself to dig (D-504), the nearest beside
            // floor it can walk to.
            let own_rock: Option<Spot> = own_digs
                .iter()
                .filter(|&&(by, _)| by == slot && !young)
                .map(|&(_, at)| at)
                .filter(|&at| !rock_taken(at, slot))
                .filter(|&(x, y, z)| {
                    let mut beside = sides((x, y)).into_iter();
                    beside.any(|side| {
                        ground.get(&z).is_some_and(|on| on.grid.open(side))
                            && stands_joined(side, z)
                    })
                })
                .min_by_key(|&(x, y, z)| (z.abs_diff(level), away((x, y)), x, y));
            // Logs its work wants while too few lie about (D-159).
            let logs_wanted = (((wanted(LOG) || !low_torches.is_empty()) && logs_had < logs_ahead)
                || parts_wanted().contains_key(&LOG))
                && fellers.iter().filter(|&&other| other < slot).count() < work.fell_at_once;
            for (sensor, value) in [
                (sensors::WORK_DRIVE, many(temper.work)),
                // Its account with the treasury (D-164).
                (sensors::DUES, dues),
                // Working off a debt, as the judge ruled (D-330).
                (
                    sensors::SENTENCED,
                    so(reading.account.get(slot).is_some_and(|words| {
                        Account::read(words).sentence == colony_core::society::SENTENCE_WORK
                    })),
                ),
                (sensors::COINS, many(spendable)),
                // What its account holds in its favour, which pays for
                // what the colony charges to it (D-392).
                // Nothing to carry it off in, it leaves it there (D-516).
                (
                    sensors::CREDIT,
                    wallet_of(slot).map_or(0, |_| {
                        many(u32::try_from(balance_of(slot).max(0)).unwrap_or(u32::MAX))
                    }),
                ),
                // Whether it pays out of a coffer, the key to it in its
                // keeping: the treasurer, or a paymaster (D-459).
                (sensors::TREASURER, so(my_coffer.is_some())),
                // The paydays it has waited for pay owed it (D-458).
                (
                    sensors::ARREARS,
                    many(
                        reading
                            .account
                            .get(slot)
                            .map_or(0, |words| Account::read(words).arrears),
                    ),
                ),
                (sensors::KEEPSAKES, many(count(&keepsakes))),
                // What would come of a theft (D-170).
                (
                    sensors::WATCHED,
                    many(u32::try_from(watched).unwrap_or(u32::MAX)),
                ),
                (sensors::CAUGHT_ODDS, many(caught_odds)),
                (sensors::FINE, many(polity.fine)),
                (sensors::JUDGE, so(polity.judge == thing(slot))),
                (sensors::SPARE_BLOCKS, many(spare_blocks)),
                (sensors::CARE_DRIVE, many(temper.care)),
                // Its mop and its feet (D-218, D-219), on the surface or not,
                // and what it carries (D-220).
                (sensors::MOP_WATER, many(mop_held.amount)),
                (
                    sensors::MOP_ROOM,
                    many(mop_held.most.saturating_sub(mop_held.amount)),
                ),
                (sensors::FEET_WET, many(feet_wet)),
                // What sticks to it, to wash off (D-644).
                (sensors::WASHING, so(dwarf.task == WASH)),
                (
                    sensors::STAINS,
                    many(
                        reading
                            .grime
                            .get(slot)
                            .map_or(0, |words| colony_core::grime::stains(Grime::read(words))),
                    ),
                ),
                (sensors::OUTSIDE, so(level == 0)),
                (sensors::WINTER, so(winter)),
                (
                    sensors::LOAD,
                    many(u32::try_from(links.borne(slot, &weigh)).unwrap_or(u32::MAX)),
                ),
                (sensors::MOOD, mood),
                // Shut in on its level, from the stairs and from water
                // there are on it (D-385, D-386): on a level with neither,
                // none is.
                // Badly wounded (D-428).
                (sensors::HURT_BADLY, so(hurt_badly.contains(&slot))),
                // A bed below for it, in no room another lives in, while
                // the top level lies under the open sky (D-463).
                (
                    sensors::BED_BELOW,
                    so(sky
                        && offered
                            .get(&places::BEDS)
                            .into_iter()
                            .flatten()
                            .any(|&(_, at)| {
                                at.2 > 0 && occupant_at(at).is_none_or(|other| other == slot)
                            })),
                ),
                // The lamp it carries, its fuel and the most (D-428).
                (
                    sensors::LAMP_FUEL,
                    many(
                        reading
                            .light
                            .get(slot)
                            .map_or(0, |words| Light::read(words).fuel),
                    ),
                ),
                (
                    sensors::LAMP_MOST,
                    many(
                        reading
                            .light
                            .get(slot)
                            .map_or(0, |words| Light::read(words).most),
                    ),
                ),
                (
                    sensors::SHUT_IN,
                    so(here_region.is_some_and(|region| {
                        let on_level = |z: i32| z == level;
                        (joined.iter().any(|&(z, _)| on_level(z))
                            || pools.iter().any(|&(_, (_, _, z))| on_level(z)))
                            && !joined.contains(&(level, region))
                            && !pools
                                .iter()
                                .any(|&(_, (x, y, z))| on_level(z) && reachable((x, y)))
                    })),
                ),
                // Rock to mine in its region, a stair to rock elsewhere, on
                // a level reached with rock it may dig (D-206), or a way to
                // open (D-128).
                // Rock nobody else is headed for (D-427): with a few tiles
                // marked among many miners, all set out for them, and the
                // most stood about in a crowd, a step now and then. And only
                // rock in its own region (D-496): with some marked where it
                // could not walk, those by it chose to mine it, and stood.
                (sensors::OWN_ROCK, so(own_rock.is_some() && fit_to_dig)),
                (
                    sensors::CAN_MINE,
                    so(!young
                        && ((may_mine(level, here)
                            && (!planning
                                || (level_marked && rock_in(level, here_region, false))))
                            || rock_elsewhere(&|spot| !rock_taken(spot, slot)).is_some()
                            || (Some(slot) == opener && !planning)
                            || opens_way)),
                ),
                // Whether, with a plan, mining comes first: a miner, while
                // rock is marked to dig, or the opener while the plan wants
                // a way opened (D-150); only while it is at least half fed
                // and watered, so that far below it turns back in time
                // (D-151); and only while its pack has room for what it
                // digs, or nothing it could empty to make some (D-188,
                // D-213).
                (
                    sensors::MINE_SUITS,
                    so(planning
                        && fit_to_dig
                        && ((trades::holds(role, roles::MINER) && !to_dig.is_empty())
                            || opens_way)),
                ),
                (
                    sensors::FOOD_CARRIED,
                    many(u32::try_from(pack_food.len()).unwrap_or(u32::MAX)),
                ),
                // Drink it carries, juice or brew with water in it (D-153).
                (
                    sensors::DRINK_CARRIED,
                    many(u32::try_from(pack_drink.len()).unwrap_or(u32::MAX)),
                ),
                // Logs its work wants while too few lie about (D-159).
                (sensors::LOGS_WANTED, so(logs_wanted)),
                // What the climb back to the first level costs it, its
                // needs weighing the more for it, so that far below it
                // turns back in time (D-151).
                (
                    sensors::RESERVE,
                    level
                        .saturating_abs()
                        .saturating_mul(level_climb)
                        .saturating_mul(distance),
                ),
                (sensors::WATER_NEAR, many(water_near)),
                (
                    sensors::FOOD_NEAR,
                    many(u32::try_from(food_near).unwrap_or(u32::MAX)),
                ),
                (
                    sensors::WATER_HELD,
                    many(held.amount.saturating_add(in_skin.amount)),
                ),
                (
                    sensors::WATER_HELD_MOST,
                    many(held.most.saturating_add(in_skin.most)),
                ),
                (
                    sensors::FED,
                    many(
                        energy
                            .amount
                            .saturating_add(digesting(slot))
                            .min(energy.most),
                    ),
                ),
                (sensors::FED_MOST, many(energy.most)),
                (sensors::RESTED, many(rest.amount)),
                (sensors::RESTED_MOST, many(rest.most)),
                (sensors::LEISURE, many(leisure.amount)),
                (sensors::LEISURE_MOST, many(leisure.most)),
                (sensors::COMPANY, many(company.company)),
                (sensors::COMPANY_MOST, many(company.most)),
                (sensors::SLOTH, many(temper.sloth)),
                (sensors::THRIFT, many(temper.thrift)),
                (sensors::HAS_MOUTH, so(mouth.is_some())),
                (sensors::BRAVE, so(brave)),
                (sensors::HAS_WORKER, so(worker.is_some())),
                (sensors::FOOD_IN_HAND, so(has_food)),
                (
                    sensors::MUSHROOMS_KNOWN,
                    many(u32::try_from(mushrooms.len()).unwrap_or(u32::MAX)),
                ),
            ] {
                sense(&mut senses, sensor, value);
            }
            policy.make_sense(&mut senses, &settings);
            let climb = level
                .saturating_abs()
                .saturating_mul(level_climb)
                .saturating_mul(distance);
            // What it makes of a thing, and of a trade's work, as its
            // nature has it (D-162).
            let nature = reading.nature.get(slot).map(Nature::read);
            let liked = |thing: u32| {
                catalogue
                    .kind(thing)
                    .map_or(0, |kind| nature::liking(nature, kind))
            };
            // What going out in winter's cold weighs with a dwarf, the more the
            // less it has on, as a walk does (D-662).
            let bare = colony_core::season::cold(
                winter && reading.species.get(slot).is_none(),
                worn_on
                    .iter()
                    .filter(|&&on| colony_core::season::warms(on))
                    .count(),
                warm_worn,
            );
            let chill = many(bare)
                .saturating_mul(cold_shy)
                .checked_div(many(warm_worn))
                .unwrap_or(0);
            let chilled = |z: i32| if z == 0 { chill } else { 0 };
            let place = |set: u32, at: (i32, i32), first: bool, aid: u32, more: &[(u32, i32)]| {
                let mut senses: PlaceSenses = [0; place_sensors::NAMES.len()];
                let on = if first { 0 } else { level };
                let far = away(at).saturating_add(chilled(on));
                sense(&mut senses, place_sensors::AWAY, far);
                sense(
                    &mut senses,
                    place_sensors::CLIMB,
                    if first { climb } else { 0 },
                );
                for &(sensor, value) in more {
                    sense(&mut senses, sensor, value);
                }
                Place {
                    set,
                    at: Some(at),
                    level: if first { 0 } else { level },
                    aid,
                    senses,
                }
            };
            // A place on its own level, wherever that is: a workshop or its
            // store (D-296), with the climb to it.
            let place_on = |set: u32, (x, y, z): Spot, aid: u32, more: &[(u32, i32)]| {
                let mut there = place(set, (x, y), false, aid, more);
                there.level = z;
                let far = away((x, y)).saturating_add(chilled(z));
                sense(&mut there.senses, place_sensors::AWAY, far);
                let climb = i32::try_from(level.abs_diff(z))
                    .unwrap_or(i32::MAX)
                    .saturating_mul(level_climb)
                    .saturating_mul(distance);
                sense(&mut there.senses, place_sensors::CLIMB, climb);
                there
            };
            // Only thinking weighs places; acting skips them (D-131).
            let mut weighed = Weighed {
                places: vec![Place::NOWHERE],
                open: intents.is_some(),
            };
            // What the colony asks for its food and drink (D-318), by
            // supply and demand; a child's, a parent living, its parents
            // pay, nothing to it.
            // Nor has anything a price before there is any money (D-521).
            let provided = !money
                || reading.youth.get(slot).is_some()
                    && entries(reading.kin).any(|(_, words)| {
                        let kin = Kin::read(words);
                        kin.child.slot == slot && alive_now.lives(kin.parent.slot)
                    });
            // The simple sets of places, as `places.ron` declares them
            // (D-159): each thing found of its source, where, and whether
            // a climb to the first level away; the nearest so many, if the
            // set says; with the sensors it asks for.
            let gathering = if weighed.open {
                colony_core::words::GATHERED
            } else {
                &[]
            };
            for gathered in gathering {
                // What offers to be of the set on another level, below the
                // first: of a set that climbs, where the colony's stairs
                // lead from where it is (D-224, D-249).
                let mut elsewhere: Vec<(u32, (i32, i32), i32)> = Vec::new();
                let mut found: Vec<(u32, (i32, i32), bool)> = match gathered.source {
                    // What offers to be of the set: on the surface, a
                    // climb away, or on its own level where it can walk
                    // to it, in its region (D-151, D-161).
                    sources::OFFERED => offered
                        .get(&gathered.set)
                        .into_iter()
                        .flatten()
                        .zip(offered_ways.get(&gathered.set).into_iter().flatten())
                        // A bed in a room another lives in is its own
                        // (D-169).
                        .filter(|&(&(_, at), _)| {
                            gathered.set != places::BEDS
                                || occupant_at(at).is_none_or(|occupant| occupant == slot)
                        })
                        .filter_map(|(&(thing, (x, y, z)), way)| {
                            if (z == 0 && climbs) || (z == level && way.from(here_region)) {
                                return Some((thing, (x, y), z == 0));
                            }
                            if gathered.climbs && z != level && here_joined && way.joined {
                                elsewhere.push((thing, (x, y), z));
                            }
                            None
                        })
                        .collect(),
                    // On the surface too: trees beside rock may shut a
                    // patch of ground off (D-153).
                    sources::CAVE_FOOD => mushrooms
                        .iter()
                        .filter(|&&(_, at)| reachable(at))
                        .map(|&(food, at)| (food, at, false))
                        .collect(),
                    // Water lying on the floor on its own level, where it can
                    // walk to it, or on the surface, a climb away (D-219).
                    sources::PUDDLES => puddles
                        .iter()
                        .filter(|&&(puddle, at)| {
                            let (x, y, z) = at;
                            let come_to = (z == 0 && climbs) || (z == level && reachable((x, y)));
                            come_to && aware(puddle, at)
                        })
                        .map(|&(puddle, (x, y, z))| (puddle, (x, y), z == 0))
                        .collect(),
                    // Blood on its own level, where it can walk to it
                    // (D-433).
                    sources::BLOOD => bloods
                        .iter()
                        .filter(|&&(blood, at)| {
                            let (x, y, z) = at;
                            z == level && reachable((x, y)) && aware(blood, at)
                        })
                        .map(|&(blood, (x, y, _))| (blood, (x, y), false))
                        .collect(),
                    _ => surface_food
                        .iter()
                        .filter(|_| climbs)
                        .map(|&(food, at)| (food, at, true))
                        .collect(),
                };
                if gathered.nearest > 0 {
                    // The nearest so many picked out first, and only they
                    // put in order (D-479): of the trees all over the
                    // surface, two or three.
                    let key = |&(thing, at, _): &(u32, (i32, i32), bool)| (away(at), thing);
                    if gathered.nearest < found.len() {
                        found.select_nth_unstable_by_key(gathered.nearest, key);
                        found.truncate(gathered.nearest);
                    }
                    found.sort_by_key(key);
                }
                let sensed = |thing: u32, at: (i32, i32), z: i32| -> Vec<(u32, i32)> {
                    gathered
                        .senses
                        .iter()
                        .map(|&sensor| {
                            let value = match sensor {
                                place_sensors::WATER => many(water_in(thing)),
                                place_sensors::ROOM => many(
                                    waters
                                        .get(thing)
                                        .map(Water::read)
                                        .map_or(0, |water| water.most.saturating_sub(water.amount)),
                                ),
                                // A well's, or a cask's; not a pool as nature
                                // has it (D-322).
                                place_sensors::CLEAN => so(reading
                                    .pool
                                    .get(thing)
                                    .is_none_or(|words| Pool::read(words).clean)),
                                // A well's water is sold at the price on its
                                // tag; nature's, and a cask's, free; nothing
                                // to a child a parent provides for (D-325,
                                // D-326).
                                place_sensors::PRICE => many(
                                    reading
                                        .pool
                                        .get(thing)
                                        .map(Pool::read)
                                        .filter(|pool| pool.clean && !provided)
                                        .map_or(0, |pool| pool.price),
                                ),
                                place_sensors::RIPE => so(ripe(thing)),
                                place_sensors::BEGUN => so(half_built.contains(&thing)),
                                place_sensors::JUICE => juice(thing),
                                place_sensors::FREE => so(open_to_me(at)),
                                place_sensors::LIKING => liked(thing),
                                // Whether pay is to be had at a coffer (D-458,
                                // D-459).
                                // Not at its own: it pays itself there.
                                // Nor where as many stand waiting for theirs
                                // already as may (D-505): the rest go on with
                                // their day till there is room.
                                place_sensors::PAYS => {
                                    let waiting = collecting
                                        .iter()
                                        .filter(|&&(who, (cx, cy, cz))| {
                                            who != slot && cz == z && near((cx, cy), at)
                                        })
                                        .count();
                                    so(paying.contains(&thing)
                                        && keeper_of(thing) != Some(slot)
                                        && can_be_paid(slot)
                                        && waiting < pay_queue)
                                }
                                // On the surface, under the open sky (D-463).
                                place_sensors::OPEN => so(sky && z == 0),
                                // How loud it is there, in thousandths of
                                // what lets nobody sleep, twice that at the
                                // most; and who sleeps by it (D-502).
                                place_sensors::DIN => many(
                                    din()
                                        .at((at.0, at.1, z))
                                        .saturating_mul(1000)
                                        .checked_div(din_most.max(1))
                                        .unwrap_or(0)
                                        .min(2000),
                                ),
                                place_sensors::STRANGERS => {
                                    many(beside_bed(slot, (at.0, at.1, z)).0)
                                }
                                place_sensors::DEAR => many(beside_bed(slot, (at.0, at.1, z)).1),
                                // A barrel's oil (D-454).
                                place_sensors::FUEL => many(
                                    reading
                                        .oil
                                        .get(thing)
                                        .map_or(0, |words| Oil::read(words).amount),
                                ),
                                // A tree, sooner with an axe (D-577).
                                _ => many(
                                    u32::from(trades::holds(role, gathered.suits)).saturating_add(
                                        if gathered.suits == roles::WOODCUTTER
                                            && paces.contains_key(&FELLING)
                                        {
                                            2
                                        } else {
                                            0
                                        },
                                    ),
                                ),
                            };
                            (sensor, value)
                        })
                        .collect()
                };
                let aid = |thing: u32| if gathered.aims { thing } else { u32::MAX };
                // On another level, a climb away by how many levels, as a
                // load there is (D-172, D-224).
                weighed.extend(elsewhere.into_iter().map(|(thing, at, z)| {
                    let up = i32::try_from(z.abs_diff(level))
                        .unwrap_or(i32::MAX)
                        .saturating_mul(level_climb)
                        .saturating_mul(distance);
                    let mut senses = sensed(thing, at, z);
                    senses.push((place_sensors::CLIMB, up));
                    senses.push((place_sensors::AWAY, away(at).saturating_add(chilled(z))));
                    let mut there = place(gathered.set, at, false, aid(thing), &senses);
                    there.level = z;
                    there
                }));
                weighed.extend(found.into_iter().map(|(thing, at, first)| {
                    // On the surface, if `first`, a climb away.
                    let z = if first { 0 } else { level };
                    let mut senses = sensed(thing, at, z);
                    // Frozen over, it is sooner drunk of elsewhere (D-662).
                    let wild = |words| !Pool::read(words).clean;
                    if winter && z == 0 && reading.pool.get(thing).is_some_and(wild) {
                        let far = away(at).saturating_add(chilled(0)).saturating_add(ice_shy);
                        senses.push((place_sensors::AWAY, far));
                    }
                    place(gathered.set, at, first, aid(thing), &senses)
                }));
            }
            weighed.extend(can_buy.map(|(at, cost)| {
                place(
                    places::STALL,
                    at,
                    true,
                    u32::MAX,
                    &[
                        (place_sensors::PRICE, many(cost)),
                        (place_sensors::LIKING, nature::liking(nature, MEAL)),
                    ],
                )
            }));
            weighed.extend(fallen.iter().map(|&(other, at)| {
                let senses = [
                    (place_sensors::SAME_LEVEL, so(level_of(other) == level)),
                    (place_sensors::NOT_ME, so(other != slot)),
                    (
                        place_sensors::UNAIDED,
                        so(dwarf.aid.slot == other || !aided.contains(&other)),
                    ),
                    (
                        place_sensors::NOTICED,
                        so(in_sight(grid, here, at, spent_sight) || heard_of(other)),
                    ),
                    (place_sensors::WARMTH, warmth(slot, other)),
                ];
                place(places::FALLEN, at, false, other, &senses)
            }));
            // A wound another has that wants tending, where it is, the
            // healer's (D-427).
            weighed.extend(wounded.iter().map(|&(other, at, known, treater, grave)| {
                let held = role_of(slot);
                let senses = [
                    (place_sensors::SAME_LEVEL, so(level_of(other) == level)),
                    (place_sensors::NOT_ME, so(other != slot)),
                    (
                        place_sensors::FREE,
                        // To one that bleeds to death another goes too, if it is
                        // much the nearer (D-645).
                        so(dwarf.aid.slot == other
                            || !healed.iter().any(|&(healer, of)| {
                                let nearer = between(slot, other).saturating_add(NEARER)
                                    < between(healer, other);
                                of == other && !(grave && nearer)
                            })),
                    ),
                    // Looked at, and whether this dwarf treats it or looks
                    // at it (D-428).
                    (place_sensors::KNOWN, so(known)),
                    // What is grave anyone does (D-645).
                    (
                        place_sensors::TREATS,
                        so(grave || trades::holds(held, treater)),
                    ),
                    (place_sensors::GRAVE, so(grave)),
                    (
                        place_sensors::DIAGNOSES,
                        so(trades::holds(held, roles::DIAGNOSTICIAN)),
                    ),
                ];
                let (x, y) = at;
                place_on(places::WOUNDED, (x, y, level_of(other)), other, &senses)
            }));
            // A friend on another level is a climb away, by how many
            // levels, as a load there is (D-172, D-196).
            weighed.extend(friend.map(|(other, at)| {
                let there = level_of(other);
                let up = i32::try_from(there.abs_diff(level))
                    .unwrap_or(i32::MAX)
                    .saturating_mul(level_climb)
                    .saturating_mul(distance);
                let mut friend = place(
                    places::FRIEND,
                    at,
                    false,
                    other,
                    &[
                        (place_sensors::COURTS, so(courts(other))),
                        (place_sensors::SAME_LEVEL, so(there == level)),
                        (place_sensors::CLIMB, up),
                        (place_sensors::CALLS, so(calls_it(other))),
                        (place_sensors::WARMTH, warmth(slot, other)),
                    ],
                );
                friend.level = there;
                friend
            }));
            // The manager's charge (D-152): the dwarf it means to tell to
            // take up a role or drop one, wherever it is, a climb away on
            // another level.
            let charge = reading
                .role
                .get(slot)
                .map(Role::read)
                .filter(|charge| charge.order != 0 && trades::holds(charge.held, roles::MANAGER))
                .filter(|charge| thing(charge.whom.slot) == charge.whom);
            weighed.extend(charge.and_then(|charge| {
                let whom = charge.whom.slot;
                let &at = others.get(&whom)?;
                let there = level_of(whom);
                let suits = [
                    (place_sensors::SUITS, so(true)),
                    (place_sensors::CLIMB, if there == level { 0 } else { climb }),
                ];
                let mut charge = place(places::CHARGES, at, false, whom, &suits);
                charge.level = there;
                Some(charge)
            }));
            // Its own chest, with room, to put away its things in; with
            // none, one of the colony's to buy, at its worth (D-167).
            let mine_room: Vec<&(u32, Spot, Option<u32>, bool)> = chests
                .iter()
                .filter(|&&(_, _, owner, room)| owner == Some(slot) && room)
                .collect();
            // Of the colony's, those in its home, if any are (D-169); and
            // none on its way to where the plan wants one (D-498): bought
            // where it was made, a chest stayed at the bench, seven in a
            // heap, and the rooms had none.
            let promised = |chest: u32| {
                !fitted.contains_key(&chest) && catalogue.kind(chest).is_some_and(awaited)
            };
            let for_sale: Vec<&(u32, Spot, Option<u32>, bool)> = chests
                .iter()
                .filter(|&&(chest, _, owner, room)| owner.is_none() && room && !promised(chest))
                .collect();
            let at_home: Vec<&(u32, Spot, Option<u32>, bool)> = for_sale
                .iter()
                .copied()
                .filter(|&&(_, at, ..)| occupant_at(at) == Some(slot))
                .collect();
            // Its own at home first, then the one set out for it there, then
            // its own elsewhere, then any for sale.
            let mine_home: Vec<&(u32, Spot, Option<u32>, bool)> = mine_room
                .iter()
                .copied()
                .filter(|&&(_, at, ..)| occupant_at(at) == Some(slot))
                .collect();
            let to_store = [mine_home, at_home, mine_room, for_sale]
                .into_iter()
                .find(|chests| !chests.is_empty())
                .unwrap_or_default();
            weighed.extend(
                to_store
                    .into_iter()
                    .filter(|&&(_, (x, y, z), ..)| {
                        (z == 0 && climbs) || (z == level && reachable((x, y)))
                    })
                    .map(|&(chest, (x, y, z), owner, _)| {
                        let price = if owner.is_some() {
                            0
                        } else {
                            catalogue.kind(chest).map_or(0, coins_for)
                        };
                        place(
                            places::CHESTS,
                            (x, y),
                            z == 0,
                            chest,
                            &[(place_sensors::PRICE, many(price))],
                        )
                    }),
            );
            // The mason's store, to put back the blocks it carries and
            // builds nothing with (D-175).
            weighed.extend(
                workshops
                    .get(&MASON)
                    .filter(|&&(_, at)| spare_blocks > 0 && reaches(at))
                    .map(|&(_, at)| place_on(places::MASON, at, u32::MAX, &[])),
            );
            // A paymaster's work (D-164, D-459): the treasurer's at the
            // first coffer, another's at the coffer it has the key to.
            // Only with the key: without, it would stand there (D-260).
            // Pay is fetched (D-458): it pays those come to its coffer,
            // and itself, and the one whose pay it has in hand; it carries
            // none out to a dwarf at its work. Carrying each its coin or
            // two, one dwarf at a time, wherever it was, took half its day
            // and more, and those who had come for theirs stood waiting.
            // One who pays out of a coffer has the colony's coins in hand
            // whatever it turned to since it took them (D-459): a need
            // that fell away as it took them left them in its hand, and
            // it pocketed them.
            let carrying = dwarf.task == HAUL || dwarf.task == KEEP_WELL;
            let holding_pay = coin(in_hand).is_some()
                && (dwarf.task == PAY || (my_coffer.is_some() && !carrying));
            let pays_from = my_coffer.filter(|&(mine, _)| coins_of(mine) > 0 || holding_pay);
            if let Some((mine, (cx, cy, cz))) = pays_from {
                let waits =
                    |payee: u32, at: (i32, i32)| level_of(payee) == cz && near((cx, cy), at);
                let in_hand_for = |payee: u32| holding_pay && thing(payee) == dwarf.aid;
                let mut pay: Vec<Place> = Vec::new();
                pay.extend(others.iter().filter_map(|(&payee, &at)| {
                    let owed = balance_of(payee);
                    let here = payee == slot || waits(payee, at) || in_hand_for(payee);
                    if owed <= 0 || !alive_now.lives(payee) || !here || !coin_fits(payee, 0) {
                        return None;
                    }
                    // What it can pay, of what its coffer holds.
                    let worth = [(place_sensors::WORTH, owed.min(many(coins_of(mine))))];
                    let to = if holding_pay {
                        (at.0, at.1, level_of(payee))
                    } else {
                        (cx, cy, cz)
                    };
                    Some(place_on(places::PAYEES, to, payee, &worth))
                }));
                let funds = coffers
                    .iter()
                    .filter(|&&(other, _)| !branch(mine) && branch(other))
                    .filter(|&&(other, (_, _, z))| in_hand_for(other) || lacks(other, z) > 0);
                pay.extend(funds.map(|&(other, (x, y, z))| {
                    let worth = [(
                        place_sensors::WORTH,
                        lacks(other, z).max(1).min(many(coins_of(mine))),
                    )];
                    let to = if holding_pay { (x, y, z) } else { (cx, cy, cz) };
                    place_on(places::PAYEES, to, other, &worth)
                }));
                // Coins in hand with nobody left to pay them to, the one
                // they were for paid meanwhile, go back into its coffer
                // (D-459): not into its own purse, the colony's as they
                // are.
                let back = (holding_pay && pay.is_empty())
                    .then(|| place_on(places::PAYEES, (cx, cy, cz), mine, &[]));
                weighed.extend(pay.into_iter().chain(back));
            }
            // The wells that want keeping, to the keeper (D-328): on any
            // level the stairs lead to, a climb away; not while it carries
            // a well's coins to the coffer.
            let keeps = trades::holds(role, roles::KEEPER);
            let suits_keeper = (place_sensors::SUITS, so(keeps));
            weighed.extend(
                well_list
                    .iter()
                    .filter(|_| keeps && worker.is_some())
                    .filter(|&&(pool, ..)| well_due(pool))
                    .filter(|&&(_, at, _)| reaches(at))
                    .map(|&(pool, (x, y, z), _)| {
                        let climb = i32::try_from(z.abs_diff(level))
                            .unwrap_or(i32::MAX)
                            .saturating_mul(level_climb)
                            .saturating_mul(distance);
                        let senses = [suits_keeper, (place_sensors::CLIMB, climb)];
                        let mut well = place(places::WELLS, (x, y), false, pool, &senses);
                        well.level = z;
                        well
                    }),
            );
            // The pumps to work (D-503): the barrel half empty, as its pipes
            // lead what it gave to wells with room, and the spring below
            // over half full; one another works is its.
            weighed.extend(
                pump_list
                    .iter()
                    .filter(|_| worker.is_some())
                    .filter(|&&(pump, at, below)| {
                        let wants = water_in(pump).saturating_mul(2) <= water_most(pump)
                            && water_in(below).saturating_mul(2) > water_most(below);
                        wants && reaches(at)
                    })
                    .map(|&(pump, (x, y, z), _)| {
                        let climb = i32::try_from(z.abs_diff(level))
                            .unwrap_or(i32::MAX)
                            .saturating_mul(level_climb)
                            .saturating_mul(distance);
                        let senses = [
                            suits_keeper,
                            (place_sensors::CLIMB, climb),
                            (place_sensors::FREE, so(open_to_me((x, y)))),
                        ];
                        let mut place = place(places::PUMPS, (x, y), false, pump, &senses);
                        place.level = z;
                        place
                    }),
            );
            // Its pastimes (D-143): each it carries to pass the time with
            // alone or play, where it stands; a game, with its friend;
            // and the most beautiful decor on its level.
            let joy = |pastime: Pastime| many(pastime.joy);
            for &item in &carried {
                let Some(pastime) = unwind::pastime_of(&catalogue, reading.pastime, item) else {
                    continue;
                };
                if pastime.kind == unwind::TOGETHER {
                    let playmate = company_on(true, false).or_else(|| company_on(false, false));
                    weighed.extend(playmate.map(|(other, at)| {
                        let senses = [
                            (place_sensors::JOY, joy(pastime)),
                            (place_sensors::WARMTH, warmth(slot, other)),
                            (place_sensors::SAME_LEVEL, so(level_of(other) == level)),
                            (place_sensors::LIKING, liked(item)),
                        ];
                        place(places::GAMES, at, false, item, &senses)
                    }));
                } else {
                    let senses = [
                        (place_sensors::JOY, joy(pastime)),
                        (place_sensors::FREE, so(true)),
                        (place_sensors::LIKING, liked(item)),
                    ];
                    weighed.extend(Some(place(places::PASTIMES, here, false, item, &senses)));
                }
            }
            // A game another plays nearby, to join: with the warmest.
            // Of those playing on its level, the one it is warmest to, the
            // nearest of them, the last by slot: those it has a regard
            // for, each looked up, and of the others, all alike to it, the
            // nearest, found by area (D-455). Before, each dwarf weighed
            // every player in the colony.
            let playing = |player: u32| {
                let &(item, pastime) = game_of.get(&player)?;
                (player != slot && level_of(player) == level).then_some(())?;
                Some((item, pastime, *others.get(&player)?))
            };
            let befriended = bonds.held(slot).iter().filter_map(|&(player, _, warm)| {
                let (item, pastime, at) = playing(player)?;
                Some((warm, player, item, pastime, at))
            });
            // With nobody playing, nobody is looked for.
            let stranger = (!game_of.is_empty())
                .then_some(&players)
                .and_then(|players| {
                    players.nearest(here, |player| {
                        playing(player).is_some() && bonds.get(slot, player).is_none()
                    })
                })
                .and_then(|(player, _)| {
                    let (item, pastime, at) = playing(player)?;
                    Some((0, player, item, pastime, at))
                });
            let join = befriended
                .chain(stranger)
                .max_by_key(|&(warm, player, .., at)| (warm, std::cmp::Reverse(away(at)), player));
            weighed.extend(join.map(|(warm, _, item, pastime, at)| {
                let senses = [
                    (place_sensors::JOY, joy(pastime)),
                    (place_sensors::WARMTH, warm),
                    (place_sensors::SAME_LEVEL, so(true)),
                    (place_sensors::LIKING, liked(item)),
                ];
                place(places::GAMES, at, false, item, &senses)
            }));
            let sight = decor
                .get(&level)
                .into_iter()
                .flatten()
                .copied()
                // One it can walk to (D-490): a wall smoothed within the
                // rock, none can.
                // What hangs on a wall shows its face to the south alone, and
                // is looked at from there (D-507).
                .map(|(beauty, item, (x, y))| {
                    let hung =
                        catalogue.kind(item).is_some_and(hangs) && fitted.contains_key(&item);
                    let from = if hung { y.saturating_add(1) } else { y };
                    (beauty, item, (x, from))
                })
                .filter(|&(_, item, at)| reachable(at) && aware(item, (at.0, at.1, level)))
                .max_by_key(|&(beauty, item, at)| (beauty, std::cmp::Reverse(away(at)), item));
            weighed.extend(sight.map(|(beauty, item, at)| {
                let senses = [
                    (place_sensors::JOY, many(beauty.saturating_mul(2))),
                    (place_sensors::SAME_LEVEL, so(true)),
                ];
                place(places::SIGHTS, at, false, item, &senses)
            }));
            weighed.extend(crafts.iter().filter(|&&(_, at, ..)| reaches(at)).map(
                |&(recipe, at, suits, makes)| {
                    // What it makes fetches now, if it sells (D-138), or
                    // the most bid for it aloud, if more (D-376).
                    let bid = view.wanted_aloud.get(&makes).copied().unwrap_or(0);
                    let senses = [
                        (place_sensors::BEGUN, so(half_made.contains(&recipe))),
                        (place_sensors::SUITS, so(trades::holds(role, suits))),
                        (place_sensors::WORTH, many(offer(makes).max(bid))),
                        (place_sensors::LIKING, nature::taste_for(nature, suits)),
                        (place_sensors::BLUNT, blunt(recipe)),
                        (
                            place_sensors::WANT,
                            // Or what somebody has none of to carry or
                            // dig with, before anything else (D-516).
                            if gear_wanted.contains(&makes) {
                                many(outfit_want)
                            } else if vessel_kind(makes) {
                                cask_want
                            } else {
                                0
                            },
                        ),
                    ];
                    place_on(places::RECIPES, at, recipe, &senses)
                },
            ));
            // The stall, to keep it, for the dwarf whose job it is, carrying
            // the till's key (D-138).
            let keyed = carried.iter().any(|&thing| catalogue.is(thing, KEY));
            weighed.extend(
                stall
                    .filter(|_| trades::holds(role, roles::TRADER) && keyed)
                    .map(|stall| {
                        let suits = [(place_sensors::SUITS, so(true))];
                        place(places::COUNTER, stall.tile, true, u32::MAX, &suits)
                    }),
            );
            // A ware in the till it wants and can pay for, that no other is
            // buying: a pick or a tool better than its own, or what its work
            // wants (D-138).
            let wants_ware = |kind: u32| {
                catalogue.pick(kind).is_some_and(|speed| speed > best)
                    || tool_of(kind).is_some_and(|tool| faster_tool(&tool))
                    || wanted(kind)
            };
            let ware = ware_items
                .iter()
                .filter(|&&(item, _)| bought_by.get(&item).is_none_or(|&buyer| buyer == slot))
                .filter(|&&(_, kind)| wants_ware(kind) && ask(kind) <= spendable)
                .min_by_key(|&&(item, kind)| (ask(kind), item));
            weighed.extend(stall.zip(ware).filter(|_| tended && worker.is_some()).map(
                |(stall, &(item, kind))| {
                    let price = [(place_sensors::PRICE, many(ask(kind)))];
                    place(places::WARES, stall.tile, true, item, &price)
                },
            ));
            let colony_price = |item: u32| {
                catalogue.kind(item).map_or(0, |kind| {
                    let stock = work.stored.get(&kind).copied().unwrap_or(0);
                    colony_core::prices::colony_price(coins_for(kind), eaters, stock)
                })
            };
            // And what lies on a stockpile, as in a store (D-493).
            let meals = stored_food.iter().chain(&piled_food);
            weighed.extend(meals.filter(|&&(_, at, ..)| reaches(at)).map(
                |&(item, at, energy, cheer)| {
                    let price = if provided { 0 } else { colony_price(item) };
                    let senses = [
                        (place_sensors::EDIBLE, many(energy)),
                        (place_sensors::CHEER, many(cheer)),
                        (place_sensors::JUICE, juice(item)),
                        (place_sensors::LIKING, liked(item)),
                        (place_sensors::PRICE, many(price)),
                    ];
                    place_on(places::STORES, at, item, &senses)
                },
            ));
            // Ripe mushrooms it knows of, to pick into its pack while a
            // recipe wants them and the pack has room (D-120).
            let pack_room =
                main_pack.is_some_and(|pack| count(&links.inside(pack)) < room_in(pack));
            let foraging = worker.is_some() && pack_room && wanted(MUSHROOM);
            weighed.extend(
                mushrooms
                    .iter()
                    .filter(|&&(mushroom, _)| {
                        foraging && catalogue.is(mushroom, MUSHROOM) && ripe(mushroom)
                    })
                    .map(|&(_, at)| {
                        let senses = [
                            (place_sensors::FREE, so(open_to_me(at))),
                            (place_sensors::SUITS, so(forager)),
                        ];
                        place(places::HARVEST, at, false, u32::MAX, &senses)
                    }),
            );
            let weighed_open = weighed.open;
            // One of the dead to lay to rest (D-524): where it lies, and once
            // one has hold of it, wherever that is.
            weighed.extend(
                unburied
                    .iter()
                    .filter(|(body, (lies, grave))| {
                        // By one that knows of it (D-532).
                        weighed_open
                            && knows_dead.contains(&(slot, **body))
                            && grave.is_some_and(|grave| grave != *lies && reaches(grave))
                            && reaches(*lies)
                    })
                    .map(|(&body, &(lies, _))| {
                        let taken = buriers.get(&body).is_some_and(|&by| by != slot);
                        let senses = [
                            (place_sensors::FREE, so(!taken)),
                            (place_sensors::WARMTH, warmth(slot, body)),
                        ];
                        place_on(places::DEAD, lies, body, &senses)
                    }),
            );
            // Somewhere in its cavern a creature goes, by lot, for a spell: the
            // first floor of a few draws it can walk to, near its level
            // (D-538).
            if let Some(lair) = beasts.get(&slot).filter(|_| weighed_open).and_then(lair_of) {
                let spell = u64::from(now.checked_div(prowl_spell.max(1)).unwrap_or(0));
                let draw = |nth: u32, wide: i32| {
                    let span = u32::try_from(wide.max(0)).unwrap_or(0);
                    let whole = span.saturating_mul(2).saturating_add(1);
                    let at = random_u32(seed, spell, slot, nth).checked_rem(whole);
                    i32::try_from(at.unwrap_or(0))
                        .unwrap_or(0)
                        .saturating_sub(wide)
                };
                let haunt = (0..HAUNT_DRAWS)
                    .map(|nth| nth.saturating_mul(3).saturating_add(100))
                    .map(|nth| {
                        (
                            lair.x.saturating_add(draw(nth, lair.rx)),
                            lair.y.saturating_add(draw(nth.saturating_add(1), lair.ry)),
                            level.saturating_add(draw(nth.saturating_add(2), 1)),
                        )
                    })
                    .filter(|at| colony_core::delve::within(&lair, *at))
                    .find(|&(x, y, z)| {
                        let floor = ground.get(&z).is_some_and(|on| on.grid.open((x, y)));
                        floor && reaches((x, y, z))
                    });
                weighed.extend(haunt.map(|at| place_on(places::HAUNTS, at, u32::MAX, &[])));
            }
            // A fierce creature's prey: the nearest dwarf it sees by its lair,
            // awake or not (D-539).
            if let Some(beast) = beasts.get(&slot).filter(|beast| beast.fierce) {
                let lair = lair_of(beast);
                // In sight; or, in a spell by lot, by the scent of it anywhere
                // in its cavern, up and down its stairs.
                let spell = now.checked_div(scent_spell.max(1)).unwrap_or(0);
                let scents = random_u32(seed, u64::from(spell), slot, 61)
                    .checked_rem(scent_odds.max(1))
                    == Some(0);
                let near = |&(x, y, z): &Spot| {
                    let far = x.abs_diff(here.0).max(y.abs_diff(here.1));
                    (scents && beast.sees >= scents_from) || (z == level && far <= beast.sees)
                };
                let prey = others
                    .iter()
                    .filter(|&(&other, _)| reading.species.get(other).is_none() && living(other))
                    .map(|(&other, &(x, y))| (other, (x, y, level_of(other))))
                    .filter(|(_, at)| near(at) && reaches(*at))
                    .filter(|(_, at)| {
                        lair.is_some_and(|lair| colony_core::delve::within(&lair, *at))
                    })
                    .min_by_key(|&(other, (x, y, _))| (away((x, y)), other));
                weighed.extend(prey.map(|(other, at)| place_on(places::PREY, at, other, &[])));
            }
            // What the rest of them go to, or from (D-663).
            if let Some(beast) = beasts.get(&slot).filter(|beast| beast.sees > 0) {
                let far =
                    |(x, y, _): Spot, from: (i32, i32)| x.abs_diff(from.0).max(y.abs_diff(from.1));
                let sees = |at: Spot| at.2 == level && far(at, here) <= beast.sees;
                let about = |(x, y): (i32, i32), wide: i32, nth: u32| {
                    let spell = u64::from(now.checked_div(NOT_LONG).unwrap_or(0));
                    let draw = random_u32(seed, spell, slot, nth.wrapping_add(200));
                    let span = wide.unsigned_abs().saturating_mul(2).saturating_add(1);
                    let off = |draw: u32| {
                        i32::try_from(draw.checked_rem(span).unwrap_or(0))
                            .unwrap_or(0)
                            .saturating_sub(wide)
                    };
                    let to = (
                        x.saturating_add(off(draw & 0xffff)),
                        y.saturating_add(off(draw >> 16)),
                    );
                    let on = ground.get(&level)?.grid.open(to);
                    (on && reaches((to.0, to.1, level))).then_some((to.0, to.1, level))
                };
                // Of what bites, and of any dwarf: as far from the nearest as it
                // can get in one bound.
                let scare = (beast.harm == 0)
                    .then(|| {
                        let dwarf = |&(&other, _): &(&u32, &(i32, i32))| {
                            let bites = beasts.get(&other).is_some_and(|it| it.harm > 0);
                            (bites || reading.species.get(other).is_none()) && living(other)
                        };
                        let them = others.iter().filter(dwarf);
                        let them = them.map(|(&other, &(x, y))| (x, y, level_of(other)));
                        them.filter(|&at| sees(at))
                            .min_by_key(|&at| (far(at, here), at))
                    })
                    .flatten();
                let covert = scare.and_then(|(x, y, _)| {
                    let spots = (0..HAUNT_DRAWS).filter_map(|nth| about(here, bolt_far, nth));
                    spots.max_by_key(|&at| (far(at, (x, y)), at))
                });
                weighed.extend(covert.map(|at| place_on(places::COVERTS, at, u32::MAX, &[])));
                let quarry = timid.iter().filter(|_| beast.harm > 0 && !beast.fierce);
                let quarry = quarry
                    .filter(|&&(_, at, home)| home == beast.home && sees(at) && reaches(at))
                    .min_by_key(|&&(other, at, _)| (far(at, here), other));
                weighed
                    .extend(quarry.map(|&(_, at, _)| place_on(places::QUARRY, at, u32::MAX, &[])));
                let lit = burning.iter().copied().filter(|&at| sees(at));
                let glow = lit.min_by_key(|&at| (far(at, here), at));
                let glow = glow
                    .and_then(|(x, y, _)| (0..HAUNT_DRAWS).find_map(|nth| about((x, y), 1, nth)));
                weighed.extend(glow.map(|at| place_on(places::GLOWS, at, u32::MAX, &[])));
            }
            // And a dwarf's foes: the nearest that is after one of them; and
            // the nearest stair away from it (D-539).
            let foe = after
                .iter()
                .filter(|_| reading.species.get(slot).is_none())
                .filter(|&&(_, (x, y, z), prey)| {
                    let far = x.abs_diff(here.0).max(y.abs_diff(here.1));
                    z == level && far <= wary && (prey == slot || reaches((x, y, z)))
                })
                .min_by_key(|&&(foe, (x, y, _), prey)| (prey != slot, away((x, y)), foe));
            weighed.extend(foe.map(|&(foe, at, _)| place_on(places::FOES, at, foe, &[])));
            let haven = foe.and_then(|&(foe, (fx, fy, _), _)| {
                let ends = stairs.iter().flat_map(|&(x, y, z)| {
                    let foot = z.saturating_add(1);
                    [((x, y, foot), (x, y, z)), ((x, y, z), (x, y, foot))]
                });
                ends.filter(|&((x, y, z), _)| z == level && reaches((x, y, z)))
                    .filter(|&((x, y, _), _)| {
                        // Nearer to it than to what it runs from.
                        let its = x.abs_diff(here.0).max(y.abs_diff(here.1));
                        its <= x.abs_diff(fx).max(y.abs_diff(fy))
                    })
                    .min_by_key(|&((x, y, _), to)| (away((x, y)), to))
                    .map(|(_, to)| (foe, to))
            });
            weighed.extend(haven.map(|(foe, to)| place_on(places::HAVENS, to, foe, &[])));
            // What the deaths it knows of ask of it (D-532): to be at the
            // funeral of one it cared for, while that goes on (D-533); to
            // tell the nearest that has not heard; and to look for one that
            // never came back, where it was last seen.
            let its_losses = losses.get(&slot).map_or(&[][..], Vec::as_slice);
            for loss in its_losses.iter().filter(|_| weighed_open) {
                let of = loss.of.slot;
                let grief = (place_sensors::GRIEF, many(loss.weight));
                let lies = (loss.x, loss.y, loss.z);
                if loss.missing {
                    let there =
                        reaches(lies).then(|| place_on(places::MISSING, lies, of, &[grief]));
                    weighed.extend(there);
                    continue;
                }
                let wake = reading.dead.get(of).map(Dead::read);
                if wake.is_some_and(|dead| colony_core::mourn::funeral(&dead, now, wake_lasts))
                    && let Some(&(lies, _)) = unburied.get(&of)
                {
                    let goes = loss.weight >= attend_from && reaches(lies);
                    weighed.extend(goes.then(|| place_on(places::FUNERALS, lies, of, &[grief])));
                }
                // The nearest, awake, on its own level first.
                let hearer = unburied.contains_key(&of).then(|| {
                    talkers
                        .iter()
                        .filter(|&(&other, it)| {
                            fellow(other) && it.awake && !knows_dead.contains(&(other, of))
                        })
                        .filter_map(|(&other, _)| {
                            let &(x, y) = others.get(&other)?;
                            Some((other, (x, y, level_of(other))))
                        })
                        .filter(|&(_, at)| reaches(at))
                        .min_by_key(|&(other, (x, y, z))| (z.abs_diff(level), away((x, y)), other))
                });
                weighed.extend(
                    hearer
                        .flatten()
                        .map(|(other, at)| place_on(places::UNAWARE, at, other, &[grief])),
                );
            }
            // What it has none of, a pack, a belt, a flask and a pick, in
            // a workshop's store (D-516); and what of it it has just taken
            // and has yet to put away. A flask and a pick go into a pack,
            // so that comes first.
            let has_no = |kind: u32| {
                // A tool of its trade better than any it carries (D-577): few
                // who felled had an axe to do it with.
                if let Some(tool) = tool_of(kind) {
                    // An axe, whoever is about to fell (D-577).
                    let pace = paces.get(&tool.workshop).copied().unwrap_or(craft::PACE);
                    let fells = logs_wanted && tool.workshop == FELLING && tool.speed > pace;
                    return pack_room && (faster_tool(&tool) || fells);
                }
                let on = does(reading.garb, kind).map(|words| Garb::read(words).on);
                // A pick it can do with in its hand.
                let holds =
                    does(reading.holds, kind).map_or(0, |words| Holds::read(words).capacity);
                let had = |on: u32| {
                    packs
                        .iter()
                        .chain(&belts)
                        .filter(|&&it| garb_of(it).is_some_and(|garb| garb.on == on))
                        .map(|&it| room_in(it))
                        .max()
                        .unwrap_or(0)
                };
                on.map_or(pack_room || catalogue.pick(kind).is_some(), |on| {
                    holds > had(on)
                }) && (!colony_core::catalogue::is_skin(kind) || skin.is_none())
                    && (catalogue.pick(kind).is_none() || my_pick.is_none())
            };
            let looking = weighed.open;
            weighed.extend(
                outfits
                    .iter()
                    .filter(|&&(item, kind, at)| {
                        // Its own, inherited, into its pack while there is
                        // room; another's, never (D-534).
                        let owner = reading.owner.get(item).map(Owner::read);
                        let wants = match owner {
                            Some(owner) => owner.by.slot == slot && (pack_room || has_no(kind)),
                            None => has_no(kind),
                        };
                        // Nor what it cannot lift with all in it: one stood
                        // by a pack of stones for good (D-535).
                        looking && wants && reaches(at) && grips(item)
                    })
                    .map(|&(item, _, at)| {
                        let free = fetched_by.get(&item).is_none_or(|&other| other == slot);
                        // The more it holds, the sooner (D-525).
                        let holds = (place_sensors::ROOM, many(room_in(item)));
                        place_on(
                            places::OUTFITS,
                            at,
                            item,
                            &[(place_sensors::FREE, so(free)), holds],
                        )
                    }),
            );
            let fitting = in_hand.filter(|&held| {
                dwarf.task == OUTFIT && dwarf.aid.slot == held && garb_of(held).is_none()
            });
            weighed.extend(fitting.filter(|_| pack_room).map(|held| {
                let free = [(place_sensors::FREE, so(true))];
                place(places::OUTFITS, here, false, held, &free)
            }));
            // What it would sell, and the trader can pay for, as much as
            // the till holds (D-121).
            // Never what it uses or needs: a tool for work that suits its
            // role, or what such work worth working takes (D-138, D-139).
            let my_work_takes: BTreeSet<u32> = useful
                .iter()
                .map(|&at| &recipes[at])
                .filter(|recipe| trades::holds(role, recipe.role))
                .flat_map(|recipe| makings(recipe).into_iter().map(|(kind, _)| kind))
                .collect();
            let uses = |item: u32| {
                catalogue.kind(item).is_some_and(|kind| {
                    my_work_takes.contains(&kind)
                        || tool_of(kind).is_some_and(|tool| suited(role, tool.workshop))
                })
            };
            // Nor what it keeps by it, as it never puts it away (D-167):
            // its pick, its waterskin, a pack or purse, food, a key that
            // opens something, a pastime, what it would wear. Each is worth
            // a coin at least, and was sold for one (D-285).
            let keeps_by_it = |item: u32| {
                let kind = catalogue.kind(item).unwrap_or(u32::MAX);
                catalogue.digs(item).is_some()
                    || waters.get(item).is_some()
                    || containers.get(item).is_some()
                    || catalogue.edible(item)
                    || reading.opens.get(item).is_some()
                    || does(reading.pastime, kind).is_some()
                    || Some(item) == to_wear
            };
            let wares: Vec<u32> = carried
                .iter()
                .copied()
                .filter(|&item| fetches(item) > 0 && !uses(item) && !keeps_by_it(item))
                .collect();
            let ware_worth = wares
                .iter()
                .map(|&item| fetches(item))
                .fold(0, u32::saturating_add);
            weighed.extend(
                stall
                    .filter(|_| tended && worker.is_some() && ware_worth > 0 && in_till > 0)
                    .map(|stall| {
                        let worth = [(place_sensors::WORTH, many(ware_worth.min(in_till)))];
                        place(places::BUYER, stall.tile, true, u32::MAX, &worth)
                    }),
            );
            // What it would trade, among dwarves (D-139, D-141), by what
            // each thing is worth to it: by its uses now and later, the
            // less the more of it it has, and in coins, the more the fewer
            // it has. It offers what others would pay more for than it is
            // worth to it, asking more than that; and wants a tool or pick
            // better than its own, or what its work lacks, bidding what it
            // is worth to it.
            let heard_deals = view.deals.get(&slot).map_or(&[][..], Vec::as_slice);
            // The kind of a thing offered, or the kind entity's own.
            let heard_kind = |heard: &Heard| {
                let about = heard.about.slot;
                catalogue.kind(about).or_else(|| {
                    reading
                        .kind
                        .get(about)
                        .map(|words| Kind::read(words).number)
                })
            };
            let heard = |topic: u32, kind: u32| {
                heard_deals.iter().filter(move |heard| {
                    heard.topic == topic
                        && heard.speaker.slot != slot
                        && heard_kind(heard) == Some(kind)
                })
            };
            let heard_of = |topic: u32, kind: u32| {
                u32::try_from(heard(topic, kind).count()).unwrap_or(u32::MAX)
            };
            let worth_of = |kind: u32| coins_for(kind).max(1);
            let hunger = 100_u32.saturating_sub(
                energy
                    .amount
                    .saturating_mul(100)
                    .checked_div(energy.most)
                    .unwrap_or(100),
            );
            // How many of a kind it has: what it carries, and what it owns
            // kept elsewhere, in its chest or lying where it set it down
            // (D-300). Counting only what it carried, a thief that stowed
            // each thing in its chest valued the next as the first.
            let owned_elsewhere: Vec<u32> = owned_by
                .get(&slot)
                .into_iter()
                .flatten()
                .copied()
                .filter(|item| !carried.contains(item))
                .collect();
            let have_of = |kind: u32| {
                carried
                    .iter()
                    .chain(&owned_elsewhere)
                    .filter_map(|&item| catalogue.count(item, kind))
                    .fold(0, u32::saturating_add)
            };
            let takes_later: BTreeSet<u32> = role_takes
                .iter()
                .filter(|&(&of, _)| trades::holds(role, of))
                .flat_map(|(_, takes)| takes.iter().copied())
                .collect();
            let weight = colony_core::prices::coin_weight(spendable, &valuing);
            // Whether it keeps its coins in a purse (D-174).
            let has_purse = catalogue.is(purse, PURSE);
            // Whether it would wear a thing of `kind`: where it wears
            // nothing, nor carries anything to wear there (D-166).
            let carried_on: BTreeSet<u32> = carried
                .iter()
                .filter_map(|&item| Some(garb_of(item)?.on))
                .collect();
            let would_wear = |kind: u32| {
                does(reading.garb, kind)
                    .map(|words| Garb::read(words).on)
                    .is_some_and(|on| !worn_on.contains(&on) && !carried_on.contains(&on))
            };
            // What one more of a kind is worth to it, in its coins, and
            // whether it has a use for it.
            let personal = |kind: u32, have: u32| {
                let pick_gain = catalogue
                    .pick(kind)
                    .map_or(0, |speed| speed.saturating_sub(best));
                let tool_gain = tool_of(kind)
                    .filter(|tool| suited(role, tool.workshop))
                    .map_or(0, |tool| {
                        let pace = paces.get(&tool.workshop).copied().unwrap_or(craft::PACE);
                        tool.speed.saturating_sub(pace)
                    });
                let uses = colony_core::prices::Uses {
                    worth: worth_of(kind),
                    faster: pick_gain.max(tool_gain),
                    now: my_work_takes.contains(&kind),
                    // A pastime it may pass the time with (D-143), a
                    // thing it would wear (D-166), and a purse, with none
                    // (D-174).
                    later: takes_later.contains(&kind)
                        || does(reading.pastime, kind).is_some()
                        || would_wear(kind)
                        || (kind == PURSE && !has_purse),
                    hunger: catalogue.food(kind).map(|_| hunger),
                    have,
                };
                let (value, used) = colony_core::prices::value(&uses, &valuing);
                (colony_core::prices::in_coins(value, weight), used)
            };
            // What another would pay for one: its worth, or the most it
            // heard bid for it.
            // The most it heard bid for one: for the kind, or, for a pick
            // or a tool, for another that does the same work, by how fast
            // each works (D-142): a dwarf without a pick takes any.
            let pace_of = |kind: u32| {
                catalogue
                    .pick(kind)
                    .map(|speed| (u32::MAX, speed))
                    .or_else(|| tool_of(kind).map(|tool| (tool.workshop, tool.speed)))
            };
            let heard_bid = |kind: u32| {
                heard_deals
                    .iter()
                    .filter(|heard| heard.topic == WANT && heard.speaker.slot != slot)
                    .filter_map(|heard| {
                        let bid = u32::try_from(heard.feeling).ok()?;
                        let wanted = heard_kind(heard)?;
                        if wanted == kind {
                            return Some(bid);
                        }
                        let ((work, speed), (wanted_work, wanted_speed)) =
                            (pace_of(kind)?, pace_of(wanted)?);
                        let like = u64::from(bid)
                            .saturating_mul(u64::from(speed.min(wanted_speed)))
                            .checked_div(u64::from(wanted_speed))
                            .unwrap_or(0);
                        (work == wanted_work).then(|| u32::try_from(like).unwrap_or(u32::MAX))
                    })
                    .max()
            };
            let market = |kind: u32| heard_bid(kind).unwrap_or(0).max(worth_of(kind));
            let tool_slot = dwarf.tool.slot;
            // Never what it lives by: its tool, its purse, the waterskin
            // it drinks from (D-175).
            // Nor what another owns: the colony's key in its treasurer's
            // keeping, say (D-179).
            let spare = |item: u32| {
                item != tool_slot
                    && item != purse
                    && Some(item) != skin
                    && reading
                        .owner
                        .get(item)
                        .is_none_or(|words| Owner::read(words).by.slot == slot)
            };
            let offered = carried
                .iter()
                .copied()
                .filter(|&item| spare(item))
                // Each the less the more worn it is (D-142).
                .filter_map(|item| {
                    // Coins are what is paid, never a ware (D-419).
                    let kind = catalogue.kind(item).filter(|&kind| kind != COIN)?;
                    let (mine, _) = personal(kind, have_of(kind).saturating_sub(1));
                    let mine = worn.left_of(&catalogue, item, mine);
                    let market = worn.left_of(&catalogue, item, market(kind));
                    (market > mine).then_some((item, kind, mine, market))
                })
                .max_by_key(|&(item, _, mine, market)| (market.saturating_sub(mine), item));
            // Of the tools and picks there are or could be, the one it
            // would gain most from, first; then what its work lacks.
            // How much faster it would work with one: a pick than with its
            // own, a tool than with the best it carries for that workshop,
            // or bare hands (D-180).
            let gain = |kind: u32| {
                let pick = catalogue
                    .pick(kind)
                    .map_or(0, |speed| speed.saturating_sub(best));
                let tool = tool_of(kind)
                    .filter(|tool| faster_tool(tool))
                    .map_or(0, |tool| {
                        let pace = paces.get(&tool.workshop).copied().unwrap_or(craft::PACE);
                        tool.speed.saturating_sub(pace)
                    });
                pick.max(tool)
            };
            // With no pick, whatever its trade: every dwarf mines first
            // (D-150) and misses a pick it lost (D-262). Before, only a
            // miner was, and a carpenter whose picks wore through deep
            // below asked for a pastime first, missing its pick for hours
            // (D-379).
            let pickless = best == 0;
            let better = handy
                .iter()
                .copied()
                .filter(|&kind| gain(kind) > 0)
                // A miner with no pick, only a pick, or else what makes
                // one: without one it digs nothing at all, and another
                // trade's tool came first (D-295).
                .filter(|&kind| !pickless || catalogue.pick(kind).is_some())
                // The one it could have soonest, the fewest makings away;
                // of those, the fastest (D-180).
                .max_by_key(|&kind| {
                    (
                        std::cmp::Reverse(steps_to(kind)),
                        gain(kind),
                        std::cmp::Reverse(kind),
                    )
                });
            // What mends what it carries worn, that it lacks (D-142), and
            // that there is or could be made (D-344): steel to mend a steel
            // pick, in a colony with no iron, it asked for for good, and
            // never asked for a pastime after.
            let mend_lacks = mends.iter().flat_map(|recipe| {
                makings(recipe)
                    .into_iter()
                    .skip(1)
                    .filter(|&(kind, count)| packed.get(&kind).copied().unwrap_or(0) < count)
                    .map(|(kind, _)| kind)
                    .filter(|&kind| at_hand(kind))
            });
            // Unwound less than half, with nothing to pass the time with,
            // the pastime it can come by that gives the most joy (D-143).
            let pastime_joy =
                |kind: u32| does(reading.pastime, kind).map(|words| Pastime::read(words).joy);
            let idle_hands = leisure.amount.saturating_mul(100)
                < leisure.most.saturating_mul(unwound_below)
                && !carried.iter().any(|&item| {
                    catalogue
                        .kind(item)
                        .is_some_and(|kind| pastime_joy(kind).is_some())
                });
            let pastime_wanted = handy
                .iter()
                .copied()
                .filter(|_| idle_hands)
                .filter_map(|kind| Some((pastime_joy(kind)?, kind)))
                .max_by_key(|&(joy, kind)| (joy, std::cmp::Reverse(kind)))
                .map(|(_, kind)| kind);
            // With coins to spare, the finest thing it would wear that it
            // can pay for, of what there is or could be (D-166).
            let finery =
                |kind: u32| does(reading.garb, kind).map_or(0, |words| Garb::read(words).finery);
            let finery_wanted = handy
                .iter()
                .copied()
                .filter(|&kind| would_wear(kind) && finery(kind) > 0)
                .filter(|&kind| worth_of(kind) <= spendable)
                .max_by_key(|&kind| (finery(kind), std::cmp::Reverse(kind)));
            // With coins and nothing to keep them in but its pack, a purse
            // (D-174).
            let purse_wanted =
                (!has_purse && spendable > 0 && at_hand(PURSE) && worth_of(PURSE) <= spendable)
                    .then_some(PURSE);
            // Caring enough, with no mop while water lies on the floor, a
            // mop (D-219).
            let mop_wanted = (mop.is_none()
                && temper.care >= tidy
                && !puddles.is_empty()
                && at_hand(content::kinds::MOP))
            .then_some(content::kinds::MOP);
            // Its lamp low and no barrel with oil to refill it at, lamp oil
            // (D-454): asked for aloud, though nothing presses it yet, the
            // colony builds what does.
            let lamp = reading.light.get(slot).map(Light::read);
            let oil_wanted = (lamp.is_some_and(|lamp| {
                lamp.most > 0 && lamp.fuel.saturating_mul(lamp_low_parts) < lamp.most
            }) && !barrels.iter().any(|&(_, held, ..)| held.amount > 0))
            .then_some(content::kinds::LAMP_OIL);
            // Worn down, with nothing to pass the time with, a pastime
            // before a better tool (D-345), but for a miner with no pick:
            // asked for after the tools, it was never asked for by one with
            // a tool still to come by, and its leisure ran out.
            let (first, later) = if pickless {
                (better, pastime_wanted)
            } else {
                (pastime_wanted, better)
            };
            // Light before all else, a need (D-454).
            let want = oil_wanted
                .into_iter()
                .chain(first)
                .chain(later)
                .chain(mend_lacks)
                .chain(finery_wanted)
                .chain(purse_wanted)
                .chain(mop_wanted)
                .chain(
                    {
                        // A miner with no pick, what makes a pick first (D-295).
                        let mut lacking: Vec<&Recipe> = useful
                            .iter()
                            .map(|&at| &recipes[at])
                            .filter(|recipe| trades::holds(role, recipe.role))
                            .collect();
                        lacking.sort_by_key(|recipe| {
                            pickless && catalogue.pick(recipe.makes).is_none()
                        });
                        lacking
                    }
                    .into_iter()
                    .flat_map(makings)
                    .filter(|&(kind, count)| packed.get(&kind).copied().unwrap_or(0) < count)
                    .map(|(kind, _)| kind),
                )
                // Coins are what is paid, never a ware asked for (D-419):
                // a recipe that takes them, the mint's, asked for them.
                .find(|&kind| kind != COIN);
            // It asks a coin more than the thing is worth to it, and
            // toward the best bid it heard, the less the more others offer
            // one.
            let asking = |kind: u32, mine: u32| {
                colony_core::prices::asking(
                    mine,
                    heard_bid(kind).unwrap_or(0),
                    heard_of(OFFER, kind),
                )
            };
            out.barter = Some(Barter {
                offer: offered.map_or(Entity::NONE, |(item, ..)| thing(item)),
                ask: offered.map_or(0, |(_, kind, mine, _)| asking(kind, mine)),
                want: want.unwrap_or(0),
                bid: want.map_or(0, |kind| personal(kind, have_of(kind)).0),
            });
            // What it would pay a seller with in goods (D-140, D-141): a
            // thing it has to spare of the kind the seller wants, credited
            // at the seller's bid, while that is more than it is worth to
            // it.
            let goods_for = |seller: u32| {
                let wanted = barter_of.get(&seller).filter(|barter| barter.want != 0)?;
                carried
                    .iter()
                    .copied()
                    .filter(|&item| spare(item) && catalogue.is(item, wanted.want))
                    .find(|_| {
                        personal(wanted.want, have_of(wanted.want).saturating_sub(1)).0 < wanted.bid
                    })
                    .map(|item| (item, wanted.bid))
            };
            // What a deal for `item` comes to for it now: what it would bid,
            // with a use for the thing, at least the asking; the price they
            // meet at, half way; and the coins left to pay after its goods,
            // with what the thing is worth to it.
            let dealing_for = |item: u32, ask: u32, seller: u32| {
                let kind = catalogue.kind(item)?;
                let (bid, used) = personal(kind, have_of(kind));
                let bid = worn.left_of(&catalogue, item, bid);
                let price = colony_core::prices::met(ask, bid).filter(|_| used)?;
                let credit = goods_for(seller).map_or(0, |(_, credit)| credit);
                Some((price.saturating_sub(credit), bid))
            };
            // Before it has paid, the deal goes on only while both still
            // want it: the seller still offers the thing for no more than
            // it would now pay (D-141).
            let paying_yet =
                dwarf.paid == 0 && goods.is_none_or(|goods| links.root(goods).0 == slot);
            let still_on = barter_of.get(&carrier).is_some_and(|barter| {
                barter.offer.slot == dwarf.aid.slot
                    && dealing_for(dwarf.aid.slot, barter.ask, carrier).is_some()
            });
            if dwarf.task == DEAL && seller.is_some() && paying_yet && (!still_on || unheeded) {
                stop(&mut dwarf, &mut target, MINE);
                errand = Errand::default();
            }
            // A thing it heard offered that no other is buying, where its
            // seller is on its level, which it would deal for, and can pay.
            let deal = heard_deals
                .iter()
                .filter(|heard| heard.topic == OFFER && heard.speaker.slot != slot)
                .filter(|heard| {
                    alive(generations, heard.about)
                        && links.root(heard.about.slot).0 == heard.speaker.slot
                        && bought_by
                            .get(&heard.about.slot)
                            .is_none_or(|&buyer| buyer == slot)
                })
                .filter_map(|heard| {
                    let ask = u32::try_from(heard.feeling).ok()?;
                    let (coins, bid) = dealing_for(heard.about.slot, ask, heard.speaker.slot)?;
                    let there = Walker::read(walkers.get(heard.speaker.slot)?);
                    (coins <= spendable && there.z == level).then_some((
                        heard.about.slot,
                        (there.x, there.y),
                        coins,
                        bid,
                    ))
                })
                .min_by_key(|&(item, _, price, bid)| (price, std::cmp::Reverse(bid), item));
            weighed.extend(
                deal.filter(|_| worker.is_some())
                    .map(|(item, at, price, bid)| {
                        let senses = [
                            (place_sensors::PRICE, many(price)),
                            (place_sensors::WORTH, many(bid)),
                        ];
                        place(places::DEALS, at, level == 0, item, &senses)
                    }),
            );
            // Another's things it might take (D-170): lying loose, or in a
            // chest lying loose that is not locked against it, on its
            // level where it can walk to them, the nearest few; each worth
            // to it what one more of its kind is, and as dear as its
            // worth, of which the fine is.
            // Only with a place free in its pack: with none it would put
            // the thing down and take it again, a theft each time (D-253).
            let unlocked = |chest: u32| {
                reading.lock.get(chest).is_none_or(|words| {
                    let key = Lock::read(words).key.slot;
                    links.root(key).0 == slot
                })
            };
            let mut loot: Vec<(u32, (i32, i32), u32)> = lying_owned
                .get(&level)
                .into_iter()
                .flatten()
                .filter(|_| pack_room && weighed.open)
                .filter(|&&(_, owner, chest, _)| owner != slot && chest.is_none_or(unlocked))
                .filter_map(|&(item, _, _, at)| {
                    (reachable(at) && lifts(item)).then_some(())?;
                    Some((item, at, catalogue.kind(item)?))
                })
                .collect();
            loot.sort_by_key(|&(item, at, _)| (away(at), item));
            weighed.extend(loot.into_iter().take(loot_weighed).map(|(item, at, kind)| {
                // What each is worth, only of those it weighs
                // (D-479).
                let (value, _) = personal(kind, have_of(kind));
                let price = coins_for(kind);
                let senses = [
                    (place_sensors::WORTH, many(value)),
                    (place_sensors::PRICE, many(price)),
                ];
                place(places::LOOT, at, false, item, &senses)
            }));
            // The judge's work (D-170): a thief seen, wherever it is.
            let judge = polity.judge == thing(slot);
            weighed.extend(
                entries(reading.crime)
                    .map(|(_, words)| Crime::read(words))
                    .filter(|crime| judge && crime.seen > 0 && crime.thief.slot != slot)
                    .filter(|crime| thing(crime.thief.slot) == crime.thief)
                    .filter_map(|crime| {
                        let thief = crime.thief.slot;
                        let &at = others.get(&thief)?;
                        let mut accused = place(places::ACCUSED, at, false, thief, &[]);
                        accused.level = level_of(thief);
                        Some(accused)
                    })
                    .take(1),
            );
            // Where it would set down a bed it carries (D-122): the open
            // tile on the first level nearest the colony's first bed with
            // no bed or stair on it, nor anyone headed there.
            let bed_carried = carried.iter().copied().find(|&item| bed_thing(item));
            let first_ground = ground.get(&0).map_or(&no_ground.grid, |first| &first.grid);
            let anchor = bed_at.first().map_or(here, |&(_, at)| at);
            // With a plan, at the nearest place it marks for a bed (D-125).
            let bed_spot = bed_carried.and_then(|_| {
                (1..height.saturating_sub(1))
                    .flat_map(|y| (1..width.saturating_sub(1)).map(move |x| (x, y)))
                    .filter(|&at| {
                        first_ground.open(at)
                            && !bed_at.iter().any(|&(_, bed)| bed == at)
                            && !stairs.contains(&(at.0, at.1, 0))
                            && open_to_me(at)
                    })
                    .min_by_key(|&(x, y)| (x.abs_diff(anchor.0).max(y.abs_diff(anchor.1)), y, x))
            });
            weighed.extend(bed_spot.map(|at| place(places::BED_SPOTS, at, true, u32::MAX, &[])));
            // The plan's sites (D-125): beds' places first, then workshops'
            // in turn, each its own choice (D-228, below). With the blocks
            // in its pack, a tile beside it; without, the mason's store, to
            // fetch them.
            let blocks_held = carried
                .iter()
                .filter_map(|&thing| catalogue.count(thing, STONE_BLOCK))
                .fold(0, u32::saturating_add);
            let short_for = |mark: &Mark| blocks_for(mark, &prints).saturating_sub(blocks_held);
            let mason = workshops.get(&MASON).copied();
            // What the store holds beyond what it keeps for other builders,
            // and for the way down.
            let reserved = builders
                .iter()
                .filter(|&&(other, ..)| other != slot)
                .map(|&(.., short)| short)
                .fold(stair_kept, u32::saturating_add);
            let store_stack = |short: u32| {
                mason.and_then(|(store, _)| {
                    links.inside(store).into_iter().find(|&thing| {
                        catalogue
                            .count(thing, STONE_BLOCK)
                            .is_some_and(|count| count >= short.saturating_add(reserved))
                    })
                })
            };
            // Where it fetches blocks from: the mason's store, or else
            // blocks lying loose, the nearest with as many as it lacks, its
            // own level first, set down where none would take them up
            // (D-172); on any level, as the colony goes down (D-297).
            // Blocks set down beside the site for it come first (D-320).
            let beside_site = |short: u32, site: Spot| -> Option<Source> {
                loose
                    .iter()
                    .filter(|&&(stack, at, kind)| {
                        kind == STONE_BLOCK
                            && at.2 == site.2
                            && at.0.abs_diff(site.0).max(at.1.abs_diff(site.1)) <= site_reach
                            && catalogue
                                .count(stack, STONE_BLOCK)
                                .is_some_and(|count| count >= short)
                    })
                    .map(|&(stack, at, _)| (stack, at))
                    .min()
            };
            let block_source_of = |short: u32| -> Option<Source> {
                store_stack(short).zip(mason.map(|(_, at)| at)).or_else(|| {
                    loose
                        .iter()
                        .filter(|&&(stack, _, kind)| {
                            kind == STONE_BLOCK
                                && catalogue
                                    .count(stack, STONE_BLOCK)
                                    .is_some_and(|count| count >= short)
                        })
                        .min_by_key(|&&(stack, (x, y, z), _)| {
                            (z.abs_diff(level), away((x, y)), stack)
                        })
                        .map(|&(stack, at, _)| (stack, at))
                })
            };
            // Asked of each site, by how many it lacks: each worked out once
            // (D-239).
            let sources: std::cell::RefCell<BTreeMap<u32, Option<Source>>> =
                std::cell::RefCell::default();
            let stored_source = |short: u32| -> Option<Source> {
                if let Some(&known) = sources.borrow().get(&short) {
                    return known;
                }
                let source = block_source_of(short);
                sources.borrow_mut().insert(short, source);
                source
            };
            let block_source =
                |short: u32, site: Spot| beside_site(short, site).or_else(|| stored_source(short));
            // Beds first, then workshops in order of number, and the walls
            // and doors of rooms last (D-168), each room's door with its
            // walls, in the plan's order, so a room is closed before the
            // next is begun (D-177).
            let turn = build_turn;
            // The ground of a site's level: a site on any level the
            // colony reaches by a stair, its own among them (D-199).
            let ground_on = |z: i32| ground.get(&z).map_or(&no_ground.grid, |on| &on.grid);
            // The sites it may build at: open on their level's ground, on
            // its own level or one the stairs join, and not one another
            // holds: one it held first, or, of two that took it at once,
            // the first of them.
            let open_sites: Vec<&(u32, Mark, Spot)> = marks
                .iter()
                // Not one still in rock, as a doorway is till dug (D-168);
                // a wall to take apart is worked at from beside it (D-335),
                // and rock to smooth is rock (D-465).
                .filter(|&&(_, kind, (x, y, z))| {
                    // What hangs, hangs on a wall (D-498); and a pool's bed is
                    // bored from beside it, once the cistern below is there
                    // to run into (D-497).
                    let worked_beside = [RAZE_MARK, SMOOTH_MARK].contains(&kind.kind)
                        || (kind.kind == FIT_MARK && hangs(kind.what))
                        || (kind.kind == DRAIN_MARK
                            && pool_tiles.contains(&(x, y, z.saturating_add(1))));
                    // Nor is a cistern cut where it would shut anybody in
                    // (D-497).
                    let shuts = kind.kind == CISTERN_MARK
                        && !colony_core::plan::leaves_joined(|at| ground_on(z).open(at), (x, y));
                    (ground_on(z).open((x, y)) || worked_beside)
                        && !shuts
                        && (z == level
                            || (levels_reached.contains(&z) && levels_reached.contains(&level)))
                })
                // Nor one held up, but for a try now and then, which one on its way
                // to it makes (D-709).
                .filter(|&&(mark, _, site)| {
                    let tries = || {
                        let at_it = reading.crafting.get(slot).map(Crafting::read);
                        let at_it = at_it.is_some_and(|job| job.on.slot == mark);
                        // What lies there it has to take off first.
                        let lies = loose.iter().any(|&(_, at, _)| at == site);
                        let on_its_way = dwarf.aid.slot == mark && !at_it;
                        craft::tried_again(mark, lies, now) && (lies || !at_it) || on_its_way
                    };
                    !held_up.contains(&mark) || tries()
                })
                .filter(|&&(mark, kind, at)| {
                    to_build_at(kind.kind)
                        && drawn_by.get(&mark).is_none_or(|&by| by == slot)
                        // Nor a cairn before there is one to lie there (D-524).
                        && (kind.kind != GRAVE_MARK
                            || unburied.iter().any(|(&body, &(lies, grave))| {
                                    // Once its funeral is over (D-533).
                                    let dead = reading.dead.get(body).map(Dead::read);
                                    let over = dead.is_some_and(|dead| {
                                        !colony_core::mourn::funeral(&dead, now, wake_lasts)
                                    });
                                    over && Some(lies) == grave && lies == at
                                }))
                        // Its parts lying beside it (D-414).
                        && !lacking().iter().any(|&(waits, ..)| waits == mark)
                        && !builders.iter().any(|&(other, held, _)| {
                            other != slot
                                && held == mark
                                && (other < slot || dwarf.aid.slot != mark)
                        })
                })
                .collect();
            // A room is closed before the next is begun (D-177): of the
            // walls and the doors of rooms walled on open ground, each is
            // built in the plan's order, the first another does not hold,
            // as before. A door with no wall marked round its room, a
            // bedroom dug, is a room in one build, and any of them may be
            // chosen (D-228).
            let walled = |mark: u32| walled_marks.contains(&mark);
            let first_walled = open_sites
                .iter()
                .filter(|&&&(mark, ..)| walled(mark))
                .map(|&&(mark, ..)| mark)
                .min();
            let in_turn =
                |&&(mark, ..): &&(u32, Mark, Spot)| !walled(mark) || Some(mark) == first_walled;
            let mut sites: Vec<&(u32, Mark, Spot)> =
                open_sites.into_iter().filter(in_turn).collect();
            sites.sort_by_key(|&&(mark, kind, _)| (turn(&kind), mark));
            // Each site's turn in the plan, the first 0 and each later turn
            // one more, weighed as `turn` tiles of walk apiece (D-228).
            let turns: BTreeSet<u32> = sites.iter().map(|&&(_, kind, _)| turn(&kind)).collect();
            let turn_of = |at: u32| {
                let earlier = turns.range(..at).count();
                i32::try_from(earlier)
                    .unwrap_or(i32::MAX)
                    .saturating_mul(turn_tiles)
                    .saturating_mul(distance)
            };
            // The climb from level `from` to level `to`, a climb away by
            // how many levels, as a load is (D-172, D-199).
            let climb_between = |from: i32, to: i32| {
                i32::try_from(from.abs_diff(to))
                    .unwrap_or(i32::MAX)
                    .saturating_mul(level_climb)
                    .saturating_mul(distance)
            };
            let suits_mason = (place_sensors::SUITS, so(trades::holds(role, roles::MASON)));
            // Each site its own choice (D-228): by its turn in the plan, and
            // by the walk and the climb to it. With the blocks in its pack,
            // a tile beside it; without, the mason's store, to fetch them,
            // weighed by the whole errand: to the store on the first level,
            // and from it to the site, with its climb. Before, every
            // builder was given the first site in turn that no other held,
            // and a door five levels below, once its blocks were fetched,
            // was a climb no builder chose.
            weighed.extend(
                sites
                    .iter()
                    .filter(|_| planning && worker.is_some())
                    .filter_map(|&&(mark, kind, (x, y, z))| {
                        // Straight beside it before across a corner from it
                        // (D-669).
                        let stand = about((x, y))
                            .into_iter()
                            .chain([(x, y)])
                            // Not on any site or bed's place of the plan, where
                            // it would stand in another's way.
                            // And one it can walk to (D-490): it stood before
                            // the far side of a wall, in a pocket shut off,
                            // till it gave up, and chose the tile beside.
                            .find(|&at| {
                                ground_on(z).open(at)
                                    && !site_spots.contains(&(at.0, at.1, z))
                                    && stands_joined(at, z)
                            })?;
                        let turn_sense = (place_sensors::TURN, turn_of(turn(&kind)));
                        let own_sense = (place_sensors::OWN, so(drawn_by.contains_key(&mark)));
                        let begun_sense = (place_sensors::BEGUN, so(half_built.contains(&mark)));
                        let short = short_for(&kind);
                        if short > 0 {
                            let site_at = (x, y, z);
                            // Fetching only with room in its pack for them, or
                            // its hands to carry them in (D-525).
                            let room = pack_room || blocks_held > 0 || worker.is_some();
                            let (_, (fx, fy, fz)) =
                                block_source(short, site_at).filter(|_| room)?;
                            let at = (fx, fy);
                            let onward =
                                i32::try_from(at.0.abs_diff(stand.0).max(at.1.abs_diff(stand.1)))
                                    .unwrap_or(i32::MAX)
                                    .saturating_mul(distance);
                            // To the store, on whatever level, and from it
                            // to the site (D-296).
                            let senses = [
                                suits_mason,
                                turn_sense,
                                own_sense,
                                begun_sense,
                                (place_sensors::AWAY, away(at).saturating_add(onward)),
                                (
                                    place_sensors::CLIMB,
                                    climb_between(level, fz).saturating_add(climb_between(fz, z)),
                                ),
                            ];
                            let mut fetch = place(places::SITES, at, true, mark, &senses);
                            fetch.level = fz;
                            return Some(fetch);
                        }
                        let senses = [
                            suits_mason,
                            turn_sense,
                            own_sense,
                            begun_sense,
                            (place_sensors::CLIMB, climb_between(level, z)),
                        ];
                        let mut site = place(places::SITES, stand, false, mark, &senses);
                        site.level = z;
                        Some(site)
                    }),
            );
            // Seeds to sow on the surface (D-454), the woodcutter's work
            // sooner, one nobody else is headed for.
            let sows = weighed.open && worker.is_some();
            weighed.extend(seeds.iter().filter(|_| sows).map(|&(seed, at)| {
                let senses = [
                    (
                        place_sensors::SUITS,
                        so(trades::holds(role, roles::WOODCUTTER)),
                    ),
                    (place_sensors::FREE, so(open_to_me(at))),
                ];
                place(places::SEEDS, at, true, seed, &senses)
            }));
            // Loads to haul, another does not hold: one it held first, or
            // of two that took it at once, the first of them (D-128); the
            // nearest three on its level, and the nearest three on other
            // levels, each a climb away by how many levels, so that what is
            // dug below comes up to the workshops that take it (D-172).
            // Of each, loads of what work worth doing takes first, then
            // the rest (D-182).
            // A load too heavy for its hand it takes on too, if the
            // colony's hands together could grip it, and its body bear it
            // (D-265).
            // Only where it can walk, or the stairs lead from where it is:
            // down a hole with no stair yet there is no way back (D-255).
            // Asked first, of what was told for all (D-479).
            let haul: Vec<(u32, Spot, u32)> = loads
                .iter()
                .chain(&store_loads)
                .zip(&load_ways)
                .filter(|_| weighed.open && worker.is_some())
                .filter(|(_, (way, _))| {
                    if way.level == level {
                        way.from(here_region)
                    } else {
                        here_joined && way.joined
                    }
                })
                .filter(|&(_, &(_, heft))| {
                    let borne = carried_room.saturating_add(put_down);
                    heft <= grip.min(borne)
                        || (heft <= borne && heft <= grip.saturating_mul(hands_about))
                })
                .map(|(load, _)| load)
                // One lying about, that it knows of (D-515).
                .filter(|&&(item, at, _)| {
                    let lies = links.of(item).is_some_and(|link| link.how == LOOSE);
                    !lies || piles.contains(&at) || aware(item, at)
                })
                .filter(|&&(item, _, _)| {
                    !hauled.contains(&item)
                        || !haulers.iter().any(|&(other, held)| {
                            other != slot
                                && held == item
                                && (other < slot || errand.item.slot != item)
                        })
                })
                .copied()
                .collect();
            let (here_loads, there_loads): (Vec<_>, Vec<_>) =
                haul.into_iter().partition(|load| load.1.2 == level);
            // What a thing asked for aloud is made of first, then what
            // work worth doing takes (D-182, D-266).
            let load_rank = |(item, (x, y, z), kind): (u32, Spot, u32)| {
                (
                    !asked_kinds.contains(&kind) && load_want(item, kind) == 0,
                    choice::load_order(
                        worth_all.1.contains(&kind),
                        z.abs_diff(level),
                        away((x, y)),
                        item,
                    ),
                )
            };
            // While a thing asked for waits on a load, only such loads:
            // ranked first, a nearer load would still score higher (D-266).
            let asked = |item: u32| asked_loads.contains(&item);
            // Or one another hauls now (D-424): it waits still, and this
            // dwarf takes no other load meanwhile, as before another took
            // it (D-286).
            let asked_waits = here_loads
                .iter()
                .chain(&there_loads)
                .any(|&(item, ..)| asked(item))
                || asked_haulers.iter().any(|&other| other != slot);
            // Its own load it keeps weighing, asked for or not (D-424):
            // else, as another's haul of a load asked for began and ended,
            // its own came and went from its choices, and it turned from
            // hauling to talking and back every few ticks.
            let own_load = |item: u32| dwarf.task == HAUL && errand.item.slot == item;
            let keep = |loads: Vec<(u32, Spot, u32)>| -> Vec<(u32, Spot, u32)> {
                loads
                    .into_iter()
                    // And fuel for a torch (D-483): with something asked
                    // for all the while, none was carried for half an
                    // hour, and fourteen torches of sixteen went dark.
                    .filter(|&(item, _, kind)| {
                        !asked_waits || asked(item) || own_load(item) || load_want(item, kind) > 0
                    })
                    .collect()
            };
            // The first few, and its own load whatever its rank (D-424):
            // ranked by how far off, it fell out of the few as the dwarf
            // walked, and back in.
            let with_own = |few: Vec<(u32, Spot, u32)>, all: &[(u32, Spot, u32)]| {
                let mut few = few;
                if let Some(&own) = all.iter().find(|&&(item, ..)| {
                    own_load(item) && !few.iter().any(|&(other, ..)| other == item)
                }) {
                    few.push(own);
                }
                few
            };
            let (here_kept, there_kept) = (keep(here_loads), keep(there_loads));
            let here_loads = with_own(
                choice::first_few(here_kept.clone(), loads_weighed, load_rank),
                &here_kept,
            );
            let there_loads = with_own(
                choice::first_few(there_kept.clone(), loads_weighed, load_rank),
                &there_kept,
            );
            // A load is free to it if it is its own, or the first to its
            // tile and no hauler before it has it (D-424): before, six
            // dwarves chose one load at once, none found its tile free, the
            // tile claimed by more than one, all turned from it, and chose
            // it again, by turns.
            let load_free = |item: u32, at: (i32, i32)| {
                own_load(item)
                    || (claims_across.get(&at).is_none_or(|&first| first >= slot)
                        && !haulers
                            .iter()
                            .any(|&(other, held)| held == item && other < slot))
            };
            weighed.extend(here_loads.into_iter().map(|(item, (x, y, _), kind)| {
                let free = [
                    (place_sensors::FREE, so(load_free(item, (x, y)))),
                    (place_sensors::WANT, load_want(item, kind)),
                ];
                place(places::LOADS, (x, y), false, item, &free)
            }));
            weighed.extend(there_loads.into_iter().map(|(item, (x, y, z), kind)| {
                let up = z
                    .abs_diff(level)
                    .try_into()
                    .unwrap_or(i32::MAX)
                    .saturating_mul(level_climb)
                    .saturating_mul(distance);
                let senses = [
                    (place_sensors::FREE, so(true)),
                    (place_sensors::CLIMB, up),
                    (place_sensors::WANT, load_want(item, kind)),
                ];
                let mut load = place(places::LOADS, (x, y), false, item, &senses);
                load.level = z;
                load
            }));
            // A hauler with a load too heavy for one hand, and fewer
            // helping it than it needs, to help carry it, where it can
            // walk to it (D-265).
            let open_to_help = weighed.open && worker.is_some();
            // What a hauler's own hands grip of its load: each that holds
            // nothing, the load, or a tool it would hang from its belt
            // first (D-314).
            let hauler_grip = |hauler: u32, item: u32| {
                hands_of(hauler)
                    .into_iter()
                    .filter(|&hand| {
                        links
                            .held_by(hand)
                            .is_none_or(|held| held == item || is_tool(held))
                    })
                    .filter_map(|hand| {
                        hands
                            .get(hand)
                            .map(|words| u64::from(Hand::read(words).grip))
                    })
                    .fold(0, u64::saturating_add)
            };
            weighed.extend(
                haulers
                    .iter()
                    .filter(|_| open_to_help)
                    .filter(|&&(other, item)| {
                        other != slot && heft(item) > hauler_grip(other, item)
                    })
                    // Not the load it hauls itself: two that set out for
                    // one would each help the other.
                    .filter(|&&(_, item)| !(dwarf.task == HAUL && errand.item.slot == item))
                    // Of two hauling loads too heavy for one hand, the
                    // younger leaves its own to help the elder, and the
                    // elder waits for help: each leaving its own to help
                    // the other at once, neither hauled, and both gave up,
                    // over and over (D-305). Who came first is the elder.
                    .filter(|&&(other, _)| {
                        other < slot || !(dwarf.task == HAUL && heft(errand.item.slot) > grip)
                    })
                    .filter_map(|&(other, item)| {
                        // As many as lend what its own hands lack (D-314).
                        let needed = heft(item)
                            .saturating_sub(hauler_grip(other, item))
                            .div_ceil(grip.max(1));
                        let &(x, y) = others.get(&other)?;
                        let z = level_of(other);
                        // Those helping it before it: nearer it, or as
                        // near and come first. Each that came at once
                        // counting the others, all left and all came
                        // again (D-305); one more than it needs goes back
                        // to its own work, and the first stay.
                        let off = |at: (i32, i32), on: i32| {
                            (on.abs_diff(z), at.0.abs_diff(x).max(at.1.abs_diff(y)))
                        };
                        let me = (off(here, level), slot);
                        let helping = helpers_of.get(&other).map_or(0, |helpers| {
                            helpers
                                .iter()
                                .filter(|&&helper| helper != slot)
                                .filter_map(|&helper| {
                                    let &at = others.get(&helper)?;
                                    Some((off(at, level_of(helper)), helper))
                                })
                                .filter(|&them| them < me)
                                .count()
                        });
                        let helping = u64::try_from(helping).unwrap_or(u64::MAX);
                        let reach = if z == level {
                            reachable((x, y))
                        } else {
                            by_stairs((x, y), z)
                        };
                        reach.then_some(())?;
                        let up = z
                            .abs_diff(level)
                            .try_into()
                            .unwrap_or(i32::MAX)
                            .saturating_mul(level_climb)
                            .saturating_mul(distance);
                        let senses = [
                            (place_sensors::FREE, so(helping < needed)),
                            (place_sensors::CLIMB, up),
                        ];
                        let mut helpee = place(places::HELPEES, (x, y), false, other, &senses);
                        helpee.level = z;
                        Some(helpee)
                    }),
            );
            // Its pack full, a load out of it to the store that takes it,
            // as any load (D-188): what it gathered or was left with for
            // the colony's work, not what it owns, its coins, its keys
            // nor blocks it builds with (D-175); what it would itself work
            // last.
            let unload = packs
                .iter()
                .flat_map(|&pack| links.inside(pack))
                .filter(|_| pack_full && weighed.open && worker.is_some())
                .filter(|&item| unloadable(item))
                .filter_map(|item| Some((item, catalogue.kind(item)?)))
                .min_by_key(|&(item, kind)| (worth_mine.1.contains(&kind), item));
            weighed.extend(unload.map(|(item, _)| {
                let free = [(place_sensors::FREE, so(true))];
                place(places::UNLOAD, here, false, item, &free)
            }));
            // Things to carry down to a supply by the miners at work below
            // (D-235), another is not carrying: on its own level where it
            // can walk to it, or on one the stairs join; weighed by the
            // whole errand, the walk and the climb to the thing, and on
            // from it, by a pool for a cask, to the supply.
            let open_to_weigh = weighed.open;
            weighed.extend(
                provisions
                    .iter()
                    .filter(|_| open_to_weigh && worker.is_some())
                    .filter(|it| lifts(it.item))
                    .filter(|it| {
                        !stockers.iter().any(|&(other, held, _)| {
                            other != slot
                                && held == it.item
                                && (other < slot || errand.item.slot != it.item)
                        })
                    })
                    .filter(|it| reaches(it.at) && reaches(it.to))
                    .map(|it| {
                        let (x, y, z) = it.at;
                        let up = i32::try_from(z.abs_diff(level))
                            .unwrap_or(i32::MAX)
                            .saturating_mul(level_climb)
                            .saturating_mul(distance);
                        let senses = [
                            (place_sensors::FREE, so(true)),
                            (place_sensors::WANT, it.want),
                            (place_sensors::AWAY, away((x, y)).saturating_add(it.onward)),
                            (place_sensors::CLIMB, up),
                        ];
                        let mut there = place(places::PROVISIONS, (x, y), false, it.item, &senses);
                        there.level = z;
                        there
                    }),
            );
            // The drafting table, while the plan wants drafting.
            // The nearest, and one it can walk to (D-297).
            let table_at = workshops
                .get(&DRAFTING_TABLE)
                .map(|&(_, at)| at)
                .filter(|&at| reaches(at));
            weighed.extend(table_at.filter(|_| planning && plan.wants).map(|at| {
                let suits = [(
                    place_sensors::SUITS,
                    so(trades::holds(role, roles::ARCHITECT)),
                )];
                place_on(places::DRAFTING, at, u32::MAX, &suits)
            }));
            // A child does no work (D-145): the places only the grown
            // weigh, as the vocabulary lists them (D-156).
            let work = |set: u32| listed(words::grown_places::NAMES, places::NAMES, set);
            let weighing = Weighing {
                senses: senses.clone(),
                places: weighed
                    .places
                    .into_iter()
                    .filter(|place| !young || !work(place.set))
                    .filter(|place| place.at.is_none_or(|at| knows(at, place.level)))
                    // Nor a place it gave up on, while it sets it aside
                    // (D-298).
                    .filter(|place| {
                        now >= dwarf.shun_until
                            || place.level != dwarf.shun_z
                            || place.at != Some((dwarf.shun_x, dwarf.shun_y))
                    })
                    .collect(),
            };
            let doing = Choice {
                task: dwarf.task,
                at: target.set.then(|| at_of(&target)),
                level: target.z,
                // Crafting, the recipe it makes (D-185).
                aid: if dwarf.task == CRAFT {
                    dwarf.make
                } else {
                    dwarf.aid.slot
                },
                price: dwarf.price,
                score: 0,
                rule: 0,
            };
            // Where a ware bought is handed over to it (D-187): into its
            // pack, while that has room for it, or else into a hand that
            // holds nothing. With neither, it cannot take the ware, and no
            // deal holds it.
            let ware_into = (dwarf.task == DEAL)
                .then(|| catalogue.kind(dwarf.aid.slot))
                .flatten()
                .and_then(|kind| {
                    let pack = main_pack.filter(|&pack| {
                        containers.get(pack).is_some_and(|words| {
                            let inside = links.inside(pack);
                            (catalogue.stacks(kind)
                                && inside.iter().any(|&thing| catalogue.is(thing, kind)))
                                || count(&inside) < Container::read(words).capacity
                        })
                    });
                    let free_hand = its_hands
                        .iter()
                        .copied()
                        .find(|&hand| links.held_by(hand).is_none());
                    pack.or(free_hand)
                });
            // A deal holds it only while its seller is on its level, where
            // it can come to it; a seller gone elsewhere with what it was
            // paid for frees it (D-179); and only while it can take the
            // ware (D-187).
            let deal_on = dwarf.task == DEAL
                && seller.is_some_and(|seller| seller.z == level)
                && ware_into.is_some();
            // Eating, it is busy until it has eaten, while its stomach
            // takes what is in its mouth (D-208); but thirsty past
            // hardship, only food its stomach has room for all of. A full
            // one at work takes a crumb a tick, which would hold it until
            // it died of thirst (D-248). At an errand, it is busy while no
            // need is past hardship (D-204).
            let room = stomach_room(slot);
            let fits = eating
                .or(food_in_hand)
                .and_then(|food| energies.get(food))
                .is_none_or(|words| Energy::read(words).amount <= room);
            let swallowing = room > 0 && (fits || thirsty <= hard);
            let eating_busy = (eating.is_some() && swallowing)
                || (dwarf.task == EAT
                    && ((dwarf.paid > 0 && dwarf.price > 0)
                        || (food_in_hand.is_some() && swallowing)));
            let pressed = thirsty.max(starving) > hard;
            let errand_busy = (deal_on
                    && ((dwarf.paid > 0 && dwarf.price > 0) || (goods.is_some() && goods_given)))
                // Paid for a ware, until it is handed over and stowed.
                || (dwarf.task == BUY
                    && ((dwarf.paid > 0 && dwarf.price > 0) || in_hand == Some(dwarf.aid.slot)))
                || (dwarf.task == SELL && dwarf.paid > 0)
                // A load in hand it carries to where it goes (D-128).
                || (dwarf.task == HAUL
                    && (errand.step == DELIVER
                        || errand.other != Entity::NONE
                        || in_hand == Some(errand.item.slot)))
                // And a thing it carries down to a supply (D-235).
                || (dwarf.task == STOCK && in_hand == Some(errand.item.slot))
                // The colony's coins in hand, until they are paid (D-164).
                || (dwarf.task == PAY && coin(in_hand).is_some())
                // A well's coins in hand, until they are in the coffer (D-328).
                || (dwarf.task == KEEP_WELL && coin(in_hand).is_some())
                // Coins in hand to pay a price agreed, taken from its pack
                // or purse, until they are paid (D-174).
                || (dwarf.price > 0
                    && coin(in_hand).is_some()
                    && (dwarf.task == BUY || deal_on || dwarf.task == SETTLE));
            let busy = eating_busy
                || (dwarf.price > 0 && coin(in_hand).is_some() && dwarf.task == EAT)
                || (errand_busy && !pressed);
            // Thinking, it weighs its choices and writes what it chose;
            // acting, it takes what it chose the tick before (D-131).
            if think {
                let mut choices = weighing.choices(policy, &settings);
                // With a fight on its mind (D-658, D-660).
                let own = shaken.get(&slot);
                let foe = own.and_then(|it| stands_at(it.foe.slot));
                colony_core::melee::weighs(
                    &mut choices,
                    own.map(|it| (it, foe)),
                    &|other| shaken.get(&other).map_or(0, |it| it.depth),
                    &|other| warmth(slot, other) >= fond,
                );
                // What it weighs against is what it will be doing when what
                // it chooses is carried out: what it chose last, unless it is
                // busy; weighed against what it does now, a choice and the
                // last could undo each other every tick (D-137).
                let doing = last_of
                    .get(&slot)
                    .filter(|intent| intent.ready && !busy)
                    .map_or(doing, Intent::choice);
                // It keeps to what it took up till that is done, a rock dug
                // out or a job of work finished: then it has `muse` ticks
                // to think of something else, unless it begins on the next
                // before. A post is never done, nor is mining with no rock
                // to go to.
                let job = reading.crafting.get(slot).map(Crafting::read);
                let dig = reading.toil.get(slot).map(Toil::read);
                let job = job.map_or((0, 0, 0), |it| (it.needs, it.done, it.progress));
                let dig = dig.map_or((0, 0), |it| (it.needs, it.done));
                let lately = |done: u32| {
                    done > 0 && u64::from(now.wrapping_sub(done)) < every.max(u64::from(muse))
                };
                let done = [job.1, dig.1].contains(&now) && now > 0
                    || (job.0 == 0 && dig.0 == 0 && (lately(job.1) || lately(dig.1)));
                let open = done
                    || words::tasks::POST.contains(&doing.task)
                    || (doing.task == MINE && !target.set && !dwarf.working)
                    // Nor has company or play an end: it goes there, and
                    // stays while nothing weighs more. Kept to till it had
                    // its fill, half the day went to them. And at table, a
                    // meal eaten (it is busy till then), it need not have
                    // another; nor at a bench begin a job it no longer
                    // wants done.
                    || (dwarf.working
                        && match doing.task {
                            CHAT | UNWIND | EAT => true,
                            CRAFT => job.2 == 0,
                            _ => false,
                        });
                // But for an emergency: another's, or a need of its own
                // `pressing`, before it is hardship. What it eats or drinks
                // it finishes, lest two needs drag it to and fro, unless
                // it is the other of the two that is one; and only those
                // get it out of bed, as tired.
                let fed = |task: u32| matches!(task, DRINK | EAT);
                let abed = matches!(doing.task, SLEEP | ROUGH) && weary > pressing;
                let nourishing = match doing.task {
                    DRINK => thirsty > pressing,
                    EAT => starving > pressing,
                    _ => false,
                };
                let urgent = |choice: &Choice| {
                    let need = match choice.task {
                        DRINK => thirsty,
                        EAT => thirsty.max(starving),
                        SLEEP | ROUGH if !fed(doing.task) => weary,
                        _ => 0,
                    };
                    let others =
                        words::tasks::URGENT.contains(&choice.task) && !abed && !fed(doing.task);
                    (need > pressing && !nourishing) || others
                };
                // To eat, drink or lie down it goes only for what is worth
                // the walk. Before, those with nothing to do, children
                // most, made for a bed not tired, and turned round as
                // another took it. Nor does it talk on with one it has nothing
                // more to say to (D-544): two stood so for good.
                let worth = |choice: &Choice| {
                    choice.score > 0
                        || !(matches!(choice.task, DRINK | EAT | SLEEP | ROUGH)
                            || (choice.task == CHAT && choice.same(&doing) && dwarf.working))
                };
                // All it weighs, its sheet tells of still.
                let mut may: Vec<Choice> = choices.clone();
                may.retain(|choice| !commit || worth(choice));
                if commit && !open {
                    may = committed(may, &doing, urgent);
                }
                // Its work done, it eats or drinks if that weighs more than
                // more of the same, not `inertia` more: it is at nothing.
                let needs = |choice: &Choice| matches!(choice.task, DRINK | EAT);
                let freely = choose(&may, &doing, (0, work_drive));
                // Nor past hardship (D-489): one died of thirst at a task it
                // could not finish.
                let keeps_on = if commit && (done || pressed) && needs(&freely) {
                    0
                } else {
                    inertia
                };
                let chosen = choose(&may, &doing, (keeps_on, work_drive));
                let thought = thinking(&choices, &chosen);
                out.intent = Some(Intent::of(&chosen, &thought));
                return Some(out);
            }
            let (chosen, mut thought) = chosen_intents
                .and_then(|intents| intents.get(slot))
                .map(Intent::read)
                .filter(|intent| intent.ready)
                .map_or_else(
                    || (doing, Thought::NOTHING),
                    |intent| (intent.choice(), intent.thought()),
                );
            // Of those who chose the same this tick, a job for one, one
            // takes it up and the others go on as they were (D-482):
            // before, every idle dwarf set out for a load just laid down,
            // and all but one turned round. One at such a task already
            // keeps it; else by turns, as the tick has it, since the one
            // whose turn it is may be busy.
            // But to one hurt the nearest (D-645).
            let turn = |slot: u32| {
                let far = (chosen.task == HEAL).then(|| between(slot, chosen.aid));
                let turn = slot
                    .wrapping_mul(TURNS)
                    .wrapping_add(now.wrapping_mul(TURNS));
                (far, turn)
            };
            // At this very job, not another of its kind (D-496): one hauling
            // something else, with this load in mind next, kept it from all
            // the others, who stood where they were till it was done.
            let at_it = |slot: u32| {
                at_task.get(&slot).is_some_and(|&(task, job)| {
                    task == chosen.task && job.is_none_or(|job| job == chosen.aid)
                })
            };
            let outrun = commit
                && !chosen.same(&doing)
                && words::tasks::ALONE.contains(&chosen.task)
                && chosen_intents.is_some_and(|intents| {
                    entries(intents)
                        .filter(|&(other, _)| other != slot)
                        .any(|(other, words)| {
                            let its = Intent::read(words);
                            its.ready
                                && its.choice().same(&chosen)
                                && its.aid == chosen.aid
                                && ((at_it(other) && chosen.task != HEAL)
                                    || turn(other) < turn(slot))
                        })
                });
            let chosen = if outrun { doing } else { chosen };
            let free = !busy
                && !pressed
                && !brawling.contains_key(&slot)
                && !sleeps(slot)
                && reading.species.get(slot).is_none()
                && !words::tasks::URGENT.contains(&chosen.task);
            // A fight over, it goes away from there first of all (D-660); and one that
            // knows who stole from it, and has that one in reach, goes for it (D-657).
            let gets_away = shaken
                .get(&slot)
                .filter(|it| free && it.off == 0 && it.foe != Entity::NONE);
            let to = gets_away.and_then(|it| {
                let on = doing.at.filter(|_| doing.task == LEAVE);
                on.or_else(|| {
                    let from = (it.x, it.y, it.z);
                    let open = |at: (i32, i32)| {
                        grid.open(at) && reachable(at) && !others.values().any(|&it| it == at)
                    };
                    colony_core::melee::refuge(
                        (here.0, here.1, level),
                        from,
                        stands_at(it.foe.slot),
                        &open,
                    )
                })
                .map(|at| (LEAVE, at, it.foe.slot))
            });
            let thief = robbed.get(&slot).filter(|_| free).and_then(|it| {
                let thief = it.of.slot;
                let at = stands_at(thief).filter(|at| at.2 == level)?;
                let fit = living(thief) && !brawling.contains_key(&thief) && !sleeps(thief);
                let near = at.0.abs_diff(here.0).max(at.1.abs_diff(here.1)) <= CHASES;
                (fit && near && reachable((at.0, at.1))).then_some((FIGHT, (at.0, at.1), thief))
            });
            // One that plots to kill another creeps up on it once its chance has come
            // (D-693): that one asleep or at its work, and nobody else awake near it.
            let plotted = plots.get(&slot).filter(|it| {
                free && it.struck == 0 && now >= it.from && alive_now.lives(it.of.slot)
            });
            let creeps = plotted.and_then(|it| {
                use colony_core::plot::{ALONE, STALKS};
                let of = it.of.slot;
                let at = stands_at(of).filter(|_| !brawling.contains_key(&of))?;
                let its = talkers.get(&of)?;
                let off = |to: (i32, i32)| to.0.abs_diff(at.0).max(to.1.abs_diff(at.1));
                let alone = !talkers.iter().any(|(&other, it)| {
                    let by = stands_at(other)
                        .is_some_and(|to| to.2 == at.2 && off((to.0, to.1)) <= ALONE);
                    it.awake
                        && by
                        && other != slot
                        && other != of
                        && reading.species.get(other).is_none()
                });
                let busy = !its.awake || its.at_work;
                let goes = busy && alone && off((here.0, here.1)) <= STALKS && reaches(at);
                goes.then_some((CREEP, at, of))
            });
            let here_on =
                |(task, at, aid): (u32, (i32, i32), u32)| (task, (at.0, at.1, level), aid);
            let chosen =
                to.or(thief)
                    .map(here_on)
                    .or(creeps)
                    .map_or(chosen, |(task, (x, y, z), aid)| Choice {
                        task,
                        at: Some((x, y)),
                        level: z,
                        aid,
                        price: 0,
                        ..chosen
                    });
            // Done with what it was at, it stands a breath, and only then takes up
            // what it wants most by then (D-544): chosen before, that was often
            // gone, and it was drawn off by every rock at hand. Not for what
            // cannot wait.
            let can_wait = !chosen.same(&doing)
                && !pressed
                && !words::tasks::URGENT.contains(&chosen.task)
                && chosen.task != CREEP
                && reading.species.get(slot).is_none();
            let idle = doing.task == MINE && doing.at.is_none();
            let breath = can_wait
                && worked
                && !idle
                && done_pause > 0
                && now >= held_till.saturating_add(muse_rest);
            if breath {
                target.hold = now.saturating_add(done_pause);
            }
            // Come to blows, neither does anything else (D-562).
            // Nor does one by it (D-600), but for a need that cannot wait, or to help.
            // Nor one on the ground (D-604).
            let stride = reading.stride.get(slot).map(Stride::read);
            let sits = stride.is_some_and(|it| it.how == colony_core::feel::SITS);
            // Nor one that nurses what hurts, but to run or fight for its life (D-612).
            let nurses = stride.is_some_and(|it| it.how == colony_core::feel::NURSES);
            let nurses = nurses && !matches!(chosen.task, FLEE | FIGHT | LEAVE);
            // Nor one that broods on a fight any work (D-658).
            let broods = shaken.get(&slot).is_some_and(|it| it.broods(slot, now));
            let broods = broods && !busy && words::tasks::WORK.contains(&chosen.task);
            let gapes = (bystanders.contains_key(&slot) || sits || broods)
                && !words::tasks::URGENT.contains(&chosen.task)
                && ![LEAVE, CREEP].contains(&chosen.task);
            let gapes = (gapes || nurses) && !pressed;
            let brawls = brawling.contains_key(&slot) || gapes;
            if brawls {
                target.hold = target.hold.max(now.saturating_add(2));
            }
            // A creature has but its own mind to go by.
            let brawls = brawls && reading.species.get(slot).is_none();
            let held_till = target.hold;
            // At nothing meanwhile: at what it was, it did it once more.
            let resting = breath || brawls || (can_wait && idle && now < held_till);
            let chosen = if resting {
                Choice {
                    score: chosen.score,
                    rule: chosen.rule,
                    ..Choice::WORK
                }
            } else {
                chosen
            };
            // The errand that carries the load `item` to where it goes: to a
            // site that lacks it, a workshop that takes it, or a stockpile.
            let errand_for = |item: u32| -> Errand {
                let kind = catalogue.kind(item).unwrap_or(u32::MAX);
                // Out of a store to be taken apart, with nowhere it
                // goes, laid down where the store stands (D-296).
                let from = links.root(item).0;
                let emptied = apart_stores
                    .iter()
                    .find(|&&(store, _)| from == store)
                    .map(|&(_, at)| at)
                    // Out of a workshop's store, with nowhere else it
                    // goes, laid down where the store stands (D-413).
                    .or_else(|| {
                        all_shops
                            .iter()
                            .find(|&&(_, store, _)| from == store)
                            .map(|&(_, _, at)| at)
                    })
                    // Beside it, not on its bay (D-419).
                    .map(|at| beside_built(at).unwrap_or(at));
                // Blocks out of the mason's store, to a site that asks
                // for them (D-320).
                let to_site = site_drop.filter(|_| {
                    kind == STONE_BLOCK
                        && mason_shop.is_some_and(|(store, _)| links.root(item).0 == store)
                });
                // An iron chain, to the cell that lacks one (D-331).
                let to_site = to_site.or(cell_drop.filter(|_| kind == IRON_CHAIN));
                // A part a workshop's site lacks, beside it (D-414).
                let to_site = to_site.or_else(|| part_drop(kind));
                let (into, (x, y, z)) = if let Some(drop) = to_site {
                    (Entity::NONE, drop)
                } else if let Some((store, at)) = can_to(item) {
                    // An oil can, to a torch or a barrel (D-454).
                    (thing(store), at)
                } else {
                    // Not back into the store it comes out of, nor into
                    // one without room for it (D-413).
                    haul_to(kind)
                        .filter(|&(store, _)| store != from && room_for_input(store, kind))
                        .map_or_else(
                            || {
                                (
                                    Entity::NONE,
                                    // Else where it is (D-413): before,
                                    // the corner of the cave.
                                    pile_for(kind).or(emptied).unwrap_or_else(|| {
                                        // Not on what is built (D-419):
                                        // beside it.
                                        let here = (walker.x, walker.y, walker.z);
                                        beside_built(here)
                                            .filter(|_| built_on(here))
                                            .unwrap_or(here)
                                    }),
                                )
                            },
                            // Of its number, the one nearest (D-296).
                            |(store, at)| {
                                let (store, at) = shop_number
                                    .get(&store)
                                    .and_then(|number| workshops.get(number))
                                    .copied()
                                    // Not the one it comes out of (D-496):
                                    // of two mason's benches, stone out of
                                    // the one was put back in it, and
                                    // taken out, over and over.
                                    .filter(|&(nearest, _)| nearest != from)
                                    .unwrap_or((store, at));
                                (thing(store), at)
                            },
                        )
                };
                Errand {
                    step: FETCH,
                    item: thing(item),
                    into,
                    x,
                    y,
                    z,
                    other: Entity::NONE,
                }
            };
            if !busy && !chosen.same(&doing) {
                stop(&mut dwarf, &mut target, chosen.task);
                if let Some((x, y)) = chosen.at.filter(|_| chosen.task != MINE) {
                    target = Destination {
                        z: chosen.level,
                        ..Destination::to(x, y)
                    };
                }
                (dwarf.paid, dwarf.price) = (0, chosen.price);
                if chosen.task == FEED
                    || chosen.task == HEAL
                    || chosen.task == DIAGNOSE
                    || chosen.task == REFILL
                    || chosen.task == SCRUB
                    || chosen.task == SOW
                {
                    dwarf.aid = thing(chosen.aid);
                }
                if chosen.task == CHAT
                    || chosen.task == BUY
                    || chosen.task == DEAL
                    || chosen.task == DIRECT
                    || chosen.task == PAY
                    || chosen.task == STORE
                    || chosen.task == STEAL
                    || chosen.task == TRY
                    || chosen.task == CARRY_HELP
                    || chosen.task == KEEP_WELL
                    || chosen.task == PUMP
                    || chosen.task == OUTFIT
                    || chosen.task == BURY
                    || chosen.task == MOURN
                    || chosen.task == NEWS
                    || chosen.task == SEARCH
                    || chosen.task == HUNT
                    || chosen.task == FIGHT
                    || chosen.task == FLEE
                    || chosen.task == LEAVE
                    || chosen.task == CREEP
                {
                    dwarf.aid = thing(chosen.aid);
                }
                // A haul: the load, and where it goes, chosen once (D-128).
                errand = Errand::default();
                // A deal paid in goods: the goods, chosen once (D-140).
                let goods = goods_for(links.root(chosen.aid).0).filter(|_| chosen.task == DEAL);
                if let Some((item, _)) = goods {
                    errand = Errand {
                        step: FETCH,
                        item: thing(item),
                        ..Errand::default()
                    };
                }
                if chosen.task == HAUL {
                    errand = errand_for(chosen.aid);
                }
                // Stocking a supply (D-235): the thing, and the supply it
                // goes to, chosen once.
                let provision = provisions
                    .iter()
                    .find(|it| it.item == chosen.aid)
                    .filter(|_| chosen.task == STOCK);
                if let Some(it) = provision {
                    let (x, y, z) = it.to;
                    errand = Errand {
                        step: FETCH,
                        item: thing(it.item),
                        into: Entity::NONE,
                        x,
                        y,
                        z,
                        other: Entity::NONE,
                    };
                    dwarf.aid = thing(it.supply);
                }
                if chosen.task == CRAFT {
                    dwarf.make = chosen.aid;
                }
            }
            // Paid in full what it was owed as its pay began, and owed more
            // since (D-496), or the coffer it carries coins to short of
            // more: that is paid too, once the books have the coins it put
            // in last tick. Before, the paymaster stood by with nothing left
            // to pay, and nobody was paid.
            if dwarf.task == PAY && dwarf.paid >= dwarf.price && !gold {
                let owed = coffers
                    .iter()
                    .find(|&&(coffer, _)| Some(coffer) == funded)
                    .map_or_else(
                        || balance_of(dwarf.aid.slot),
                        |&(coffer, (_, _, z))| lacks(coffer, z),
                    );
                let held = my_coffer.map_or(0, |(mine, _)| coins_of(mine));
                let owed = u32::try_from(owed).unwrap_or(0).min(held);
                // Its own coffer: the coins it has in hand, put back in it.
                let own = my_coffer.is_some_and(|(mine, _)| Some(mine) == funded);
                let owed = if own {
                    coin(in_hand).unwrap_or(0)
                } else {
                    owed
                };
                if owed > 0 {
                    (dwarf.paid, dwarf.price) = (0, owed);
                }
            }
            // Its dues dropped in through the coffer's slot, it is done, and
            // looks again at what it owes (D-505). Before, one that owed
            // two and paid one stood by the coffer for hundreds of ticks,
            // nothing more agreed.
            if dwarf.task == SETTLE
                && dwarf.price > 0
                && dwarf.paid >= dwarf.price
                && !gold
                && coin(in_hand).is_none()
            {
                stop(&mut dwarf, &mut target, MINE);
            }
            // Food from a store: the thing it goes for, the best there now
            // (D-120); building, the site (D-125).
            if !busy
                && (chosen.task == EAT
                    || chosen.task == BUILD
                    || chosen.task == UNWIND
                    || chosen.task == CHOP)
                && chosen.aid != u32::MAX
            {
                dwarf.aid = thing(chosen.aid);
            }
            // With its food in hand it goes to sit down to it (D-498), at the
            // nearest seat free within `seat_walk`, unless it is pressed by
            // hunger or thirst. There, or with none, it eats.
            let sits = dwarf.task == EAT
                && food_in_hand.is_some()
                && eating.is_none()
                && thirsty.max(starving) <= pressing;
            let seat = sits
                .then(|| {
                    let free = |&&(x, y, z): &&Spot| {
                        z == level
                            && away((x, y)) <= seat_walk.saturating_mul(distance)
                            && !by_another(claims.get(&(x, y, z)), slot)
                            && !others.iter().any(|(&other, &at)| {
                                other != slot && at == (x, y) && level_of(other) == z
                            })
                            && reachable((x, y))
                    };
                    seats
                        .iter()
                        .filter(free)
                        .min_by_key(|&&(x, y, _)| (away((x, y)), y, x))
                })
                .flatten();
            if let Some(&(x, y, z)) = seat {
                target = Destination {
                    z,
                    ..Destination::to(x, y)
                };
            }
            let to_seat = seat.is_some_and(|&(x, y, _)| (x, y) != here);
            // Talking (D-196, D-513): it goes to where its friend can hear
            // it, and calls; answered, the two come together, and talk side
            // by side. Unanswered for `call_patience` ticks, or its friend
            // busy with something else before it came, it lets it be.
            // Before, it ran after its friend about its work, and talked at
            // its back.
            let friend_at = (dwarf.task == CHAT)
                .then(|| others.get(&dwarf.aid.slot))
                .flatten()
                .filter(|_| thing(dwarf.aid.slot) == dwarf.aid)
                .map(|&at| (at, level_of(dwarf.aid.slot)));
            let answered = dwarf.task == CHAT && calls(dwarf.aid.slot);
            if let Some(((x, y), z)) = friend_at {
                let heard = near_enough(dwarf.aid.slot);
                let time = talkers.get(&dwarf.aid.slot).is_some_and(|it| it.free);
                if !answered && (!time || (heard && now.wrapping_sub(dwarf.since) > call_patience))
                {
                    stop(&mut dwarf, &mut target, MINE);
                    dwarf.shun_until = now.saturating_add(call_rest);
                    (dwarf.shun_x, dwarf.shun_y, dwarf.shun_z) = (x, y, z);
                } else {
                    target = Destination {
                        z,
                        ..Destination::to(x, y)
                    };
                    target.set = if answered {
                        !(z == level && near((x, y), here))
                    } else {
                        !heard
                    };
                }
            }
            // Helping carry: it follows the hauler it helps, and stops
            // beside it (D-265); once that one hauls no more, it is done.
            if dwarf.task == CARRY_HELP
                && !haulers.iter().any(|&(other, _)| other == dwarf.aid.slot)
            {
                stop(&mut dwarf, &mut target, MINE);
            }
            let helpee_at = (dwarf.task == CARRY_HELP)
                .then(|| others.get(&dwarf.aid.slot))
                .flatten()
                .map(|&at| (at, level_of(dwarf.aid.slot)));
            if let Some(((x, y), z)) = helpee_at {
                target = Destination {
                    z,
                    ..Destination::to(x, y)
                };
                target.set = !(z == level && near((x, y), here));
            }
            let helping = helpee_at.is_some_and(|(at, z)| z == level && near(at, here));
            // Laying one of the dead to rest (D-524): to where it lies, then
            // to its grave, drawing it after it, a tile at a time; by the
            // grave, onto it.
            let to_rest = (dwarf.task == BURY)
                .then(|| unburied.get(&dwarf.aid.slot).copied())
                .flatten()
                .and_then(|(lies, grave)| Some((lies, grave?)))
                .filter(|&(lies, grave)| lies != grave);
            if dwarf.task == BURY && to_rest.is_none() {
                stop(&mut dwarf, &mut target, MINE);
            }
            // Ahead of it by a stair, on the way to its grave, it stands and draws
            // it along to the stair, and then up or down it (D-696).
            let stair_between = to_rest.and_then(|(lies, grave)| {
                let ahead = lies.2.abs_diff(level) == 1
                    && level.abs_diff(grave.2) < lies.2.abs_diff(grave.2);
                let near = |&&(x, y, z): &&Spot| {
                    z == lies.2.min(level)
                        && x.abs_diff(here.0).max(y.abs_diff(here.1)) <= 2
                        && x.abs_diff(lies.0).max(y.abs_diff(lies.1)) <= 2
                };
                stairs.iter().filter(|_| ahead).find(near)
            });
            // On another level, to it first (D-539): before, one that died
            // in a cavern nobody was down in was never fetched, and those
            // who would have gone stood still for good.
            if let Some((lies, _)) = to_rest.filter(|(lies, _)| lies.2 != level) {
                let (x, y, z) = lies;
                target = Destination {
                    z,
                    ..Destination::to(x, y)
                };
                if let Some(&(sx, sy, _)) = stair_between {
                    target.set = false;
                    let (dx, dy) = (sx.saturating_sub(x).signum(), sy.saturating_sub(y).signum());
                    let dz = if (dx, dy) == (0, 0) {
                        level.saturating_sub(z)
                    } else {
                        0
                    };
                    let heave = now.checked_rem(drag_every.max(1)) == Some(0);
                    let shove = Shove { dx, dy, dz };
                    out.drawn = heave.then_some((dwarf.aid.slot, shove));
                }
            }
            let to_rest = to_rest.filter(|(lies, _)| lies.2 == level);
            // First what it has on it taken off, beside it (D-534); of a pack
            // too heavy to lift, what is in it, thing by thing (D-574): one
            // stood for good over a pack of two hundred grams too many. What
            // it cannot lift at all goes into the grave.
            let taken_off = |it: u32| {
                let lifted = lifts(it).then_some(it);
                lifted.or_else(|| links.inside(it).into_iter().find(|&within| lifts(within)))
            };
            let dead_things: Vec<u32> = to_rest
                .filter(|&(lies, _)| near((lies.0, lies.1), here))
                .map(|_| has_on(dwarf.aid.slot).into_iter().filter_map(taken_off))
                .into_iter()
                .flatten()
                .collect();
            let of_the_dead = |held: u32| {
                to_rest.is_some()
                    && reading
                        .owner
                        .get(held)
                        .map(Owner::read)
                        .is_none_or(|owner| owner.by.slot != slot)
                    && my_pick.is_none_or(|memory| memory.what.slot != held)
            };
            let stripping = !dead_things.is_empty()
                || (to_rest.is_some()
                    && its_hands
                        .iter()
                        .filter_map(|&hand| links.held_by(hand))
                        .any(of_the_dead));
            if stripping {
                target.set = false;
            }
            // At a funeral it stands by the grave; with news, it stops
            // where it is heard; and where one it looks for was, it looks
            // about (D-532, D-533).
            let of = dwarf.aid.slot;
            let (goal, within) = match dwarf.task {
                MOURN => {
                    let grave = unburied.get(&of).map(|&(lies, _)| lies);
                    let wake = reading.dead.get(of).map(Dead::read);
                    let goes_on = wake
                        .is_some_and(|dead| colony_core::mourn::funeral(&dead, now, wake_lasts));
                    (grave.filter(|_| goes_on), stand_by)
                }
                NEWS => {
                    let news = its_losses.iter().any(|loss| {
                        !loss.missing
                            && unburied.contains_key(&loss.of.slot)
                            && !knows_dead.contains(&(of, loss.of.slot))
                    });
                    let hearer = others.get(&of).filter(|_| news && living(of));
                    (hearer.map(|&(x, y)| (x, y, level_of(of))), earshot)
                }
                SEARCH => {
                    let lost = its_losses
                        .iter()
                        .find(|loss| loss.of.slot == of && loss.missing);
                    (lost.map(|loss| (loss.x, loss.y, loss.z)), 0)
                }
                HUNT | FIGHT | CREEP => {
                    let foe = others.get(&of).filter(|_| living(of));
                    (foe.map(|&(x, y)| (x, y, level_of(of))), 1)
                }
                _ => (None, 0),
            };
            let by_goal = goal.is_some_and(|(x, y, z)| {
                z == level && x.abs_diff(here.0).max(y.abs_diff(here.1)) <= within
            });
            if let Some((x, y, z)) = goal {
                target = Destination {
                    z,
                    ..Destination::to(x, y)
                };
                target.set = !by_goal;
            } else if [MOURN, NEWS, SEARCH, HUNT, FIGHT, CREEP].contains(&dwarf.task) {
                stop(&mut dwarf, &mut target, MINE);
            }
            let beside_grave = [MOURN, HUNT, FIGHT, CREEP].contains(&dwarf.task) && by_goal;
            if let Some((lies, grave)) = to_rest.filter(|_| !stripping) {
                let (gx, gy, gz) = grave;
                let apart = lies.0.abs_diff(here.0).max(lies.1.abs_diff(here.1));
                // By the grave with the dead behind it: before, one that
                // passed the grave on its way there stood at it for good.
                let at_grave = gz == level && near((gx, gy), here) && apart <= 2;
                target = if apart <= 1 || at_grave {
                    Destination {
                        z: gz,
                        ..Destination::to(gx, gy)
                    }
                } else {
                    on_level((lies.0, lies.1))
                };
                let (tx, ty) = if at_grave { (gx, gy) } else { here };
                let (dx, dy) = (tx.saturating_sub(lies.0), ty.saturating_sub(lies.1));
                let left = dx.abs().max(dy.abs());
                // It stands to draw it a tile nearer, and in by the grave;
                // one tile in `drag_every` ticks, as heavy as it is.
                target.set = !at_grave && apart != 2;
                let heave = now.checked_rem(drag_every.max(1)) == Some(0);
                if heave && apart <= 2 && (at_grave || apart == 2) && left >= 1 {
                    let shove = Shove {
                        dx: dx.signum(),
                        dy: dy.signum(),
                        dz: 0,
                    };
                    out.drawn = Some((dwarf.aid.slot, shove));
                }
            }
            // Telling another what to do: it goes to it, wherever it is,
            // and stops beside it (D-152).
            let charge_at = (dwarf.task == DIRECT || dwarf.task == TRY)
                .then(|| others.get(&dwarf.aid.slot))
                .flatten()
                .filter(|_| thing(dwarf.aid.slot) == dwarf.aid)
                .map(|&at| (at, level_of(dwarf.aid.slot)));
            let beside_charge = charge_at.is_some_and(|(at, z)| z == level && near(at, here));
            if let Some(((x, y), z)) = charge_at {
                target = Destination {
                    z,
                    ..Destination::to(x, y)
                };
                target.set = !beside_charge;
            }
            // Paying wages (D-164): to the coffer for the coins, then to
            // the dwarf it pays, wherever it is, and beside it.
            let payee_at = (dwarf.task == PAY)
                .then(|| others.get(&dwarf.aid.slot))
                .flatten()
                .filter(|_| thing(dwarf.aid.slot) == dwarf.aid)
                .map(|&at| (at, level_of(dwarf.aid.slot)))
                // Or the coffer it carries coins to (D-459).
                .or(coffers
                    .iter()
                    .find(|&&(coffer, _)| Some(coffer) == funded)
                    .map(|&(_, (x, y, z))| ((x, y), z)));
            let beside_payee = payee_at.is_some_and(|(at, z)| z == level && near(at, here));
            // By a coffer, any of the colony's (D-459), and by its own.
            let coffer_here = coffers
                .iter()
                .copied()
                .find(|&(_, (x, y, z))| z == level && near((x, y), here));
            let at_coffer = coffer_here.is_some();
            let at_mine = my_coffer
                .is_some_and(|(mine, _)| coffer_here.is_some_and(|(here, _)| here == mine));
            let (to, there) = if coin(in_hand).is_some() {
                (payee_at, beside_payee)
            } else {
                (my_coffer.map(|(_, (x, y, z))| ((x, y), z)), at_mine)
            };
            if let Some(((x, y), z)) = to.filter(|_| dwarf.task == PAY) {
                target = Destination {
                    z,
                    ..Destination::to(x, y)
                };
                target.set = !there;
            }
            // Working a pump (D-503): at it, till its barrel is full or the
            // spring below nearly spent.
            if dwarf.task == PUMP {
                let pump = pump_list
                    .iter()
                    .find(|&&(pump, ..)| thing(pump) == dwarf.aid)
                    .filter(|&&(pump, _, below)| {
                        water_in(pump) < water_most(pump)
                            && water_in(below).saturating_mul(4) > water_most(below)
                    });
                match pump {
                    Some(&(_, (x, y, z), _)) => {
                        target = Destination {
                            z,
                            ..Destination::to(x, y)
                        };
                    }
                    None => stop(&mut dwarf, &mut target, MINE),
                }
            }
            // Keeping a well (D-328): to it, and with its coins in hand to the
            // coffer; done once the coins are in and the well wants nothing.
            if dwarf.task == KEEP_WELL {
                let well = well_list
                    .iter()
                    .find(|&&(pool, ..)| thing(pool) == dwarf.aid)
                    .map(|&(pool, at, _)| (pool, at));
                match (coin(in_hand), well) {
                    // With no coffer, it stays where it is.
                    // To the nearest of the coffers, on whatever level.
                    (Some(_), _) => {
                        let nearest = coffers
                            .iter()
                            .map(|&(_, at)| at)
                            .min_by_key(|&(x, y, z)| (z.abs_diff(level), away((x, y)), x, y));
                        let (x, y, z) = nearest.unwrap_or((here.0, here.1, level));
                        target = Destination {
                            z,
                            ..Destination::to(x, y)
                        };
                        target.set = nearest.is_some() && !at_coffer;
                    }
                    (None, Some((pool, (x, y, z)))) if well_due(pool) => {
                        target = Destination {
                            z,
                            ..Destination::to(x, y)
                        };
                    }
                    _ => stop(&mut dwarf, &mut target, MINE),
                }
            }
            // Feeding: food to the patient's mouth, or a mushroom fetched
            // first; done once the patient has food in its mouth or is up.
            let patient_at = fallen
                .iter()
                .find(|&&(other, _)| dwarf.task == FEED && thing(other) == dwarf.aid)
                .map(|&(_, at)| at);
            let patient_mouth = mouth_of(dwarf.aid.slot);
            let fed = patient_mouth.is_some_and(|part| links.held_by(part).is_some());
            let nearest_mushroom = mushrooms
                .iter()
                .min_by_key(|(_, at)| at.0.abs_diff(here.0).max(at.1.abs_diff(here.1)))
                .copied();
            // Tending a wound: to the patient, while it still wants it
            // (D-427).
            if dwarf.task == HEAL || dwarf.task == DIAGNOSE {
                match wounded
                    .iter()
                    .find(|&&(other, ..)| thing(other) == dwarf.aid)
                    .map(|&(_, at, ..)| at)
                {
                    // On whichever level it is by now (D-571).
                    Some(at) => {
                        target = Destination {
                            z: level_of(dwarf.aid.slot),
                            ..on_level(at)
                        }
                    }
                    None => stop(&mut dwarf, &mut target, MINE),
                }
            }
            if dwarf.task == FEED {
                match (patient_at.filter(|_| !fed), has_food, nearest_mushroom) {
                    (Some((x, y)), true, _) | (Some(_), false, Some((_, (x, y)))) => {
                        target = on_level((x, y));
                    }
                    _ => stop(&mut dwarf, &mut target, MINE),
                }
            }
            // A load too heavy to take up whole: the part its hands took
            // is its load now (D-417). Before, the part in hand, another
            // stack than the one it set out for, was put down as no load
            // of its own, joined the rest, and was taken up again, by
            // turns, for ever.
            if (dwarf.task == HAUL || dwarf.task == STOCK) && errand.step == FETCH {
                let kind_of = |item: u32| catalogue.kind(item);
                // Its hand was asked last tick to take up the load: what it
                // holds now of the load's kind is the part it took, not a
                // thing it held before.
                let took_load = worker
                    .and_then(|hand| grips_in.get(&hand))
                    .map(|words| Grip::read(words))
                    .is_some_and(|grip| grip.act == TAKE && grip.item == errand.item);
                if let Some(part) = in_hand.filter(|&held| {
                    took_load
                        && held != errand.item.slot
                        && kind_of(held).is_some()
                        && kind_of(held) == kind_of(errand.item.slot)
                }) {
                    errand.item = thing(part);
                }
            }
            // Hauling: to the load, and with it in hand to where it goes;
            // put there, or gone, the errand is done (D-128).
            if dwarf.task == HAUL {
                let item = errand.item.slot;
                let lying = loose
                    .iter()
                    .find(|&&(load, ..)| load == item)
                    .map(|&(_, at, _)| at);
                // Its first load in hand, and its other hand free, it takes up
                // another lying close by before it goes (D-514), one that is
                // not another's, if its hands can hold both and its back
                // bear them.
                let more = (in_hand == Some(item)
                    && errand.step == FETCH
                    && errand.other == Entity::NONE
                    && its_hands.len() > 1
                    && its_hands
                        .iter()
                        .filter(|&&hand| links.held_by(hand).is_none())
                        .count()
                        > 0
                    && !catalogue.both_hands(item))
                .then(|| {
                    let own = weigh(item);
                    loads
                        .iter()
                        .filter(|&&(load, (x, y, z), _)| {
                            load != item
                                && z == level
                                && x.abs_diff(here.0).max(y.abs_diff(here.1)) <= both_reach
                                && reachable((x, y))
                                && !hauled.contains(&load)
                                && !catalogue.both_hands(load)
                                && own.saturating_add(heft(load)) <= grip
                        })
                        .min_by_key(|&&(load, at, _)| (away((at.0, at.1)), load))
                        .map(|&(load, ..)| load)
                })
                .flatten();
                if let Some(more) = more {
                    errand = Errand {
                        other: thing(item),
                        ..errand_for(more)
                    };
                }
                let item = errand.item.slot;
                let lying = if more.is_some() {
                    loose
                        .iter()
                        .find(|&&(load, ..)| load == item)
                        .map(|&(_, at, _)| at)
                } else {
                    lying
                };
                // The one it went for put down where it goes, or gone, it
                // carries on the one in its other hand.
                let holds = |item: u32| {
                    its_hands
                        .iter()
                        .any(|&hand| links.held_by(hand) == Some(item))
                };
                let done = in_hand != Some(item) && (errand.step == DELIVER || lying.is_none());
                if done && errand.other != Entity::NONE && holds(errand.other.slot) {
                    errand = Errand {
                        step: DELIVER,
                        ..errand_for(errand.other.slot)
                    };
                }
                let item = errand.item.slot;
                if in_hand == Some(item) || (errand.step == DELIVER && holds(item)) {
                    errand.step = DELIVER;
                    // A store filled since it set out has no room for it:
                    // to a stockpile, or set down where it is (D-413).
                    let into = errand.into.slot;
                    let overfills = errand.into != Entity::NONE
                        && !catalogue
                            .kind(item)
                            .is_some_and(|kind| room_for_input(into, kind));
                    if overfills {
                        let (x, y, z) = catalogue
                            .kind(item)
                            .and_then(pile_for)
                            .unwrap_or((walker.x, walker.y, walker.z));
                        errand = Errand {
                            into: Entity::NONE,
                            x,
                            y,
                            z,
                            ..errand
                        };
                    }
                    target = Destination {
                        z: errand.z,
                        ..Destination::to(errand.x, errand.y)
                    };
                } else if let Some((x, y, z)) = lying.filter(|_| errand.step == FETCH) {
                    target = Destination {
                        z,
                        ..Destination::to(x, y)
                    };
                } else if errand.step == FETCH
                    && packs.iter().any(|&pack| links.inside(pack).contains(&item))
                {
                    // A load out of its own pack, taken where it stands
                    // (D-188).
                    target = on_level(here);
                } else if let Some(&(_, (x, y, z), _)) = store_loads
                    .iter()
                    .find(|&&(load, ..)| load == item && errand.step == FETCH)
                {
                    // Out of another workshop's store (D-266).
                    target = Destination {
                        z,
                        ..Destination::to(x, y)
                    };
                } else if let Some(&(_, (x, y, z), _)) = cans_to_carry
                    .iter()
                    .find(|&&(can, ..)| can == item && errand.step == FETCH)
                {
                    // An oil can out of a barrel or a torch (D-454).
                    target = Destination {
                        z,
                        ..Destination::to(x, y)
                    };
                } else {
                    stop(&mut dwarf, &mut target, MINE);
                    errand = Errand::default();
                }
            }
            // Stocking a supply (D-235): to the thing, where it lies or to
            // its store; with it in hand, a cask not yet full to the
            // nearest pool with water, the fewest levels away, to fill;
            // then down to the supply, and set down there, done. The
            // supply withdrawn, or the thing gone, the errand is done.
            // Sowing (D-454): at the seed, it sows it where it lies, done;
            // the seed gone, sown or taken, it is done too.
            if dwarf.task == SOW {
                let seed = dwarf.aid.slot;
                let lying = seeds.iter().any(|&(it, _)| it == seed);
                if lying && dwarf.working {
                    out.sowing = Some(seed);
                }
                if !lying || dwarf.working {
                    stop(&mut dwarf, &mut target, MINE);
                }
            }
            if dwarf.task == STOCK {
                let item = errand.item.slot;
                let to = supplies
                    .iter()
                    .find(|&&(mark, _)| thing(mark) == dwarf.aid)
                    .map(|&(_, at)| at);
                let lying = loose
                    .iter()
                    .find(|&&(it, ..)| it == item)
                    .map(|&(_, at, _)| at)
                    .or_else(|| {
                        in_stores
                            .iter()
                            .find(|&&(it, _)| it == item)
                            .map(|&(_, at)| at)
                    });
                let water = water_of(item);
                // The pool it is on its way to it keeps to while there is any
                // water in it (D-490): as they fell below `wet` and filled
                // again, it turned from one to another every few steps.
                let bound = |at: Spot| {
                    errand.step == FILL && target.set && (target.x, target.y, target.z) == at
                };
                let pool = pools
                    .iter()
                    .filter(|&&(pool, at)| {
                        // And one it can walk to (D-490), not shut in by
                        // rock on a level reached.
                        water_in(pool) >= if bound(at) { 1 } else { wet } && reaches(at)
                    })
                    .min_by_key(|&&(pool, (x, y, z))| {
                        (
                            !bound((x, y, z)),
                            z.abs_diff(level),
                            x.abs_diff(here.0).max(y.abs_diff(here.1)),
                            pool,
                        )
                    })
                    .map(|&(_, at)| at)
                    .filter(|_| cask(item) && water.amount < water.most && errand.step != DELIVER);
                match (to, in_hand == Some(item)) {
                    (Some(_), true) if pool.is_some() => {
                        let (x, y, z) = pool.unwrap_or_default();
                        errand.step = FILL;
                        target = Destination {
                            z,
                            ..Destination::to(x, y)
                        };
                    }
                    (Some((x, y, z)), true) => {
                        errand.step = DELIVER;
                        // A tile of the supply with nothing lying on it,
                        // open floor, the supply's own first (D-426).
                        let (x, y) = colony_core::plan::square((x, y, z), 1)
                            .filter(|&at| {
                                ground.get(&z).is_some_and(|on| on.grid.open((at.0, at.1)))
                                    && !loose
                                        .iter()
                                        .any(|&(other, there, _)| there == at && other != item)
                            })
                            .min_by_key(|&(sx, sy, _)| (sx != x || sy != y, sy, sx))
                            .map_or((x, y), |(sx, sy, _)| (sx, sy));
                        target = Destination {
                            z,
                            ..Destination::to(x, y)
                        };
                    }
                    (Some(_), false) if errand.step == FETCH && lying.is_some() => {
                        let (x, y, z) = lying.unwrap_or_default();
                        target = Destination {
                            z,
                            ..Destination::to(x, y)
                        };
                    }
                    _ => {
                        stop(&mut dwarf, &mut target, MINE);
                        errand = Errand::default();
                    }
                }
            }
            let buying = (dwarf.task == EAT || dwarf.task == BUY) && dwarf.price > 0;
            let pick = my_pick.map_or(u32::MAX, |memory| memory.what.slot);
            let pick_at = lying(my_pick);
            let pick_near = (pick_at.is_some_and(|at| near(at, here)) && level_mate(my_pick))
                || carried.contains(&pick);
            let pick_far = pick_at.is_some() && !pick_near;
            // Coins lying loose are the colony's, hauled to its coffer, not
            // gathered (D-164).
            let pick_weight = if carried.contains(&pick) {
                weigh(pick)
            } else {
                0
            };
            // Nor does the load it was sent for burden it, soon set down
            // where it goes (D-490): one a little weak took it up, felt
            // laden, set it down, and took it up again, without end.
            let load_weight = in_hand
                .filter(|&held| held == errand.item.slot && matches!(dwarf.task, HAUL | STOCK))
                .map_or(0, |_| put_down);
            let pack = main_pack;
            // A place free in its pack, or a stack there to join: a kind
            // that does not stack, as food, joins none (D-250).
            let room_for = |kind: u32| {
                pack.zip(pack.and_then(|pack| containers.get(pack)))
                    .is_some_and(|(pack, words)| {
                        let inside = links.inside(pack);
                        let joins = catalogue.stacks(kind)
                            && inside.iter().any(|&thing| catalogue.is(thing, kind));
                        joins || count(&inside) < Container::read(words).capacity
                    })
            };
            // Food only once ripe (D-120). Nor another's: what another owns
            // it takes only by choosing to steal it, weighed against the
            // fine and its conscience (D-170), never in passing (D-299).
            let worth = |item: u32| {
                catalogue.kind(item).is_some_and(|kind| {
                    (wanted(kind) || keep_to_mend.contains(&kind)) && room_for(kind)
                }) && (!food(item) || ripe(item))
                    && reading
                        .owner
                        .get(item)
                        .is_none_or(|words| Owner::read(words).by.slot == slot)
            };
            // It gathers only what leaves it room to bear its pick, or
            // food, should it weaken (D-108); and a body weakened past
            // that lightens its pack of what it gathered, which it can
            // always do, as from its pack to its hand weighs on it no more.
            let spare = carried_room.saturating_sub(unload_room);
            let can_take = |stuff: u32| {
                catalogue.kind(stuff).map_or(0, |kind| {
                    spare
                        .checked_div(catalogue.each(kind))
                        .map_or(u32::MAX, |fit| u32::try_from(fit).unwrap_or(u32::MAX))
                })
            };
            let near_stuff: Vec<u32> = known(&worth, LOOSE, Entity::NONE)
                .into_iter()
                .filter(|&(stuff, at)| near(at, here) && grips(stuff) && can_take(stuff) > 0)
                // Nor off a stockpile (D-496): what it had just put there
                // out of its full pack it took up again, without end.
                .filter(|&(_, (x, y))| !piles.contains(&(x, y, level)))
                .map(|(stuff, _)| stuff)
                .collect();
            let is_ballast = |thing: u32| laid_down(thing, dwarf.task == EAT);
            let ballast: Vec<u32> = packs
                .iter()
                .flat_map(|&pack| links.inside(pack))
                // Nor what its hands cannot take out (D-496).
                .filter(|&thing| is_ballast(thing) && grips(thing))
                .collect();
            // And what of it is in hand, taken out to put down: counted,
            // else the dwarf stood holding it (D-386).
            let ballast_held = its_hands
                .iter()
                .filter_map(|&hand| links.held_by(hand))
                .filter(|&thing| is_ballast(thing))
                .count();
            // What it stole that a conviction gave back to its owner, the
            // crime tried and kept till the thing is out of its hands and
            // pack (D-394).
            let given_back: Vec<u32> = entries(reading.crime)
                .map(|(_, words)| Crime::read(words))
                .filter(|crime| {
                    crime.thief.slot == slot && crime.seen == 0 && crime.victim != Entity::NONE
                })
                .map(|crime| crime.thing.slot)
                .filter(|thing| carried.contains(thing))
                .collect();
            let hauling = dwarf.task == MINE
                && worker.is_some()
                && (!near_stuff.is_empty() || in_hand.is_some_and(worth));
            // A miner that has lost its pick looks for it
            // round where it last saw it: somewhere open there, picked
            // anew each time it gets there.
            let missing = lost_at(my_pick)
                .filter(|_| in_hand != Some(pick))
                .zip(my_pick.map(|memory| memory.z));
            let search = missing
                .filter(|_| dwarf.task == MINE && worker.is_some())
                .map(|(last, z)| {
                    let grid = ground.get(&z).map_or(grid, |ground| &ground.grid);
                    // Heading for a spot it picked: an open one, not the
                    // rock it was mining.
                    let looking = target.set
                        && grid.open(at_of(&target))
                        && near(last, at_of(&target))
                        && here != at_of(&target);
                    if looking {
                        at_of(&target)
                    } else {
                        let random = random_u32(seed, tick, slot, 1);
                        let offset = |shift: u32| {
                            i32::try_from((random >> shift).checked_rem(3).unwrap_or(1))
                                .unwrap_or(0)
                                .saturating_sub(1)
                        };
                        let spot = (
                            last.0.saturating_add(offset(0)),
                            last.1.saturating_add(offset(2)),
                        );
                        if grid.open(spot) { spot } else { last }
                    }
                })
                .zip(missing.map(|(_, z)| z))
                .map(|((x, y), z)| (x, y, z));
            // What it must fetch first: a miner its pick.
            let fetch = if dwarf.task == FEED {
                None
            } else if search.is_some() {
                search
            } else if dwarf.task == MINE && in_hand != Some(pick) && pick_far {
                placed(my_pick, pick_at)
            } else {
                None
            };
            if let Some((x, y, z)) = fetch {
                target = Destination {
                    z,
                    ..Destination::to(x, y)
                };
            }
            let at = (target.x, target.y);
            let taken = |tile: (i32, i32)| rock_taken((tile.0, tile.1, level), slot);
            let mut opening: Option<Opening> = None;
            // Work picks its own place: the nearest free rock, if the
            // one it had is gone or it has none yet; a destination not set
            // is no rock, though it reads as the corner of the cave.
            // Its own to dig (D-504) as well as the colony's.
            let marked = |tile: (i32, i32), z: i32| {
                marked_at(tile, z) || own_digs.contains(&(slot, (tile.0, tile.1, z)))
            };
            // Rock another, first by slot, chose too it leaves to that one
            // (D-133).
            let shared_rock = claims
                .get(&(at.0, at.1, target.z))
                .is_some_and(|&first| first < slot);
            // On whatever level it is, on its way there by the stairs
            // (D-490).
            let there = |z: i32| {
                z != level
                    && by_stairs(at, z)
                    && ground.get(&z).is_some_and(|on| on.order.contains(&at))
            };
            let on_its_level = target.z == level && order.contains(&at);
            let has_rock = target.set
                && (on_its_level || there(target.z))
                && marked(at, target.z)
                && !shared_rock;
            // While it stands a breath it looks for none, nor does one too young
            // to dig (D-558): work with no place yet, it was given the nearest
            // rock there and then, a child too.
            let looks = !resting && !young;
            let gone = fetch.is_none() && dwarf.task == MINE && !has_rock && looks;
            if gone {
                // The nearest free rock it can mine, of those `worth` it.
                // Only where its region has such rock free (D-455): with
                // every rock near taken, each miner searched its whole
                // level to find none, each tick.
                let region_here = ground_regions
                    .get(&level)
                    .and_then(|regions| regions.of(here));
                let dig = |worth: &dyn Fn((i32, i32)) -> bool, ore: bool| {
                    rock_in(level, region_here, ore).then_some(())?;
                    let fits = |tile: (i32, i32), stand| {
                        worth(tile) && inner(tile) && beside(tile, stand) && !taken(tile)
                    };
                    // The rock beside a tile that fits, first in the list.
                    let beside_rock = |stand: (i32, i32)| {
                        sides(stand)
                            .into_iter()
                            .filter_map(|tile| Some((order.get(&tile)?, tile)))
                            .filter(|&(_, tile)| fits(tile, stand))
                            .min()
                            .map(|(_, tile)| tile)
                    };
                    grid.route(here, |stand| beside_rock(stand).is_some())
                        .and_then(|(_, stand)| beside_rock(stand))
                };
                // Ore it can reach first, then any rock.
                // With a plan, only rock it marks (D-125); and the opener
                // opens the way the plan says before it mines.
                // A stair's place the plan marks, another between two
                // levels the opener builds (D-276); the way the plan wants
                // opened comes first.
                let stair_mark: Option<Spot> = marks
                    .iter()
                    .find(|(_, mark, _)| mark.kind == STAIR_MARK)
                    .map(|&(_, _, at)| at)
                    // Only while there are blocks for it to be had: it
                    // never stands waiting for them (D-256).
                    .filter(|_| planning && !plan.open && opens_way);
                let opening_first =
                    planning && (plan.open || stair_mark.is_some()) && Some(slot) == opener;
                // Not by where it fought, if there is any other (D-660).
                let shuns = shaken.get(&slot).filter(|it| it.z == level);
                let elsewhere = || {
                    let it = shuns?;
                    let calm = |(x, y): (i32, i32)| it.shuns((x, y, level), None) == 0;
                    dig(&|tile| calm(tile) && marked(tile, level), false)
                };
                let found = may_mine(level, here)
                    .then(|| {
                        elsewhere()
                            .or_else(|| {
                                dig(&|tile| ore.contains(&tile) && marked(tile, level), true)
                            })
                            .or_else(|| dig(&|tile| marked(tile, level), false))
                    })
                    .flatten()
                    .filter(|_| !opening_first);
                target = found.map_or(Destination::default(), on_level);
                let was = dwarf.act;
                dwarf.act = ROCK;
                if let Some((x, y, z)) = own_rock {
                    target = Destination {
                        z,
                        ..Destination::to(x, y)
                    };
                } else if found.is_none() {
                    // No rock it can reach on its level (D-116): it takes a
                    // stair to a level with rock it can reach from there,
                    // or one nearer the first; or, the colony's opener, it
                    // opens a way to the level below, or else above.
                    // From the floor a stair's end is on or beside, where
                    // rock is free beside that floor's region (D-455): the
                    // frontier of a level reached says so, with no walk
                    // over the level to find it.
                    let rock_from = |z: i32, from: (i32, i32)| {
                        let regions = ground_regions.get(&z);
                        let mut about = std::iter::once(from).chain(sides(from));
                        frontiers.contains_key(&z)
                            && may_mine(z, from)
                            && about.any(|tile| {
                                let region = regions.and_then(|regions| regions.of(tile));
                                region.is_some() && rock_in(z, region, false)
                            })
                    };
                    // In its region, or, off the floor, by a search.
                    let reach = |at: (i32, i32)| match region_here {
                        Some(region) => {
                            at == here
                                || ground_regions
                                    .get(&level)
                                    .and_then(|regions| regions.of(at))
                                    == Some(region)
                        }
                        None => grid.route(here, |stand| stand == at).is_some(),
                    };
                    let ways: Vec<Spot> = stairs
                        .iter()
                        .filter_map(|&(x, y, z)| {
                            // Down from a stair on its level, up from one on
                            // the level above.
                            let other = (z == level)
                                .then(|| z.saturating_add(1))
                                .or_else(|| (z.saturating_add(1) == level).then_some(z))?;
                            reach((x, y)).then_some((x, y, other))
                        })
                        .collect();
                    let way = ways.iter().copied().find(|&(x, y, z)| rock_from(z, (x, y)));
                    let homeward = ways
                        .iter()
                        .copied()
                        .find(|&(_, _, z)| z.saturating_abs() < level.saturating_abs());
                    let below = level.saturating_add(1);
                    let above = level.saturating_sub(1);
                    // The opener, the plan's way further than the next
                    // level, goes first to the level next to it, with a
                    // stair's blocks fetched first (D-150).
                    let toward =
                        (Some(slot) == opener && planning && plan.open).then_some(plan.toward);
                    let (further, onward) =
                        onward(&ways, level, toward, (blocks_held, stair_blocks));
                    // Or straight to marked rock on another level that the
                    // stairs lead to, a tile beside it, the walk finding the
                    // way (D-268).
                    let to_rock = rock_elsewhere(&|spot| !rock_taken(spot, slot))
                        .filter(|_| way.is_none() && !opening_first);
                    // The opener, opening the way, goes only toward it.
                    let way = if opening_first { onward } else { way };
                    let opens = Some(slot) == opener
                        && if planning {
                            (plan.open && (plan.toward == below || plan.toward == above))
                                || (further && onward.is_none())
                                || stair_mark.is_some()
                        } else {
                            rock_left(below) || rock_left(above)
                        };
                    if let Some(((x, y), z)) = to_rock {
                        target = Destination {
                            z,
                            ..Destination::to(x, y)
                        };
                    } else if let Some((x, y, z)) = way {
                        target = Destination {
                            z,
                            ..Destination::to(x, y)
                        };
                    } else if opens {
                        // With a plan, toward the level it says (D-125);
                        // building a stair the plan marks, down (D-276).
                        let up = if stair_mark.is_some() {
                            false
                        } else if planning {
                            plan.toward < level
                        } else {
                            !rock_left(below)
                        };
                        let rock_at = |z: i32, at: (i32, i32)| {
                            ground
                                .get(&z)
                                .is_some_and(|other| other.order.contains(&at))
                        };
                        let air_at = |z: i32, at: (i32, i32)| {
                            ground.get(&z).is_some_and(|other| other.air.contains(&at))
                        };
                        let stair_at = |z: i32, at: (i32, i32)| stairs.contains(&(at.0, at.1, z));
                        // Not the foot of a stair from the level above,
                        // where its way down would cut that stair off
                        // (D-151).
                        // Nor where anything stands, here or on the level
                        // it would lead to (D-405), but a stair's own
                        // place: before, a way down was dug through a
                        // workshop's bay.
                        let unclaimed = |at: (i32, i32), z: i32| {
                            space.taker((at.0, at.1, z)).is_none_or(|taker| {
                                taker.fixture == colony_core::space::Fixture::Mark(STAIR_MARK)
                            })
                        };
                        let spare = |at: (i32, i32)| {
                            inner(at)
                                && grid.open(at)
                                && !bed_at.iter().any(|&(_, bed)| bed == at)
                                && !stair_at(level, at)
                                && !stair_at(above, at)
                                && unclaimed(at, level)
                                && unclaimed(at, if up { above } else { below })
                        };
                        // Nor, down, one that would part the floor, or
                        // that another stands on, until its stair is
                        // built (D-255); nor one beside rock marked to dig,
                        // the way in to it (D-269).
                        let stood_on = |at: (i32, i32)| {
                            others.iter().any(|(&other, &there)| {
                                there == at && other != slot && level_of(other) == level
                            })
                        };
                        let leads_to_marks = |at: (i32, i32)| {
                            sides(at)
                                .into_iter()
                                .any(|(x, y)| to_dig.contains(&(x, y, level)))
                        };
                        let to_channel = |at| {
                            spare(at)
                                && !parts(at, |tile| grid.open(tile))
                                && !stood_on(at)
                                && !leads_to_marks(at)
                        };
                        // Its makings: two blocks a stair, and two more for a
                        // stool to stand on going up, fetched from the
                        // mason's store.
                        let stool = stool_carried.or(stool_lying);
                        let twice = u32::from(up && stool.is_none()).saturating_add(1);
                        let need = stair_blocks.saturating_mul(twice);
                        // Blocks in hand count: it has just fetched them (D-125).
                        let short = need.saturating_sub(blocks_held);
                        let store = workshops.get(&MASON).copied();
                        let stored = store.and_then(|(store, _)| {
                            links
                                .inside(store)
                                .into_iter()
                                .find(|&thing| catalogue.is(thing, STONE_BLOCK))
                        });
                        // Of those and any lying about, the nearest, a
                        // level as far as a climb (D-256).
                        let fetch_from = store
                            .zip(stored)
                            .map(|((_, at), stack)| (stack, at))
                            .into_iter()
                            .chain(lying_blocks.iter().copied())
                            .filter(|_| short > 0)
                            .min_by_key(|&(stack, (x, y, z))| {
                                let climb = climb_between(level, z);
                                (away((x, y)).saturating_add(climb), stack)
                            });
                        if let Some((stack, (x, y, z))) = fetch_from {
                            target = Destination {
                                z,
                                ..Destination::to(x, y)
                            };
                            opening = Some(Opening::Fetch(stack, short));
                        } else if let Some((x, y, z)) =
                            stair_mark.filter(|&(_, _, z)| short == 0 && z != level)
                        {
                            // To the level of the stair's place first.
                            target = Destination {
                                z,
                                ..Destination::to(x, y)
                            };
                        } else if short == 0 && (stool.is_some() || !up) {
                            // The tile it opens: down, a floor with rock
                            // below to channel, or one channelled to build
                            // a stair on; up, one to stand on with rock
                            // above, or the roof channelled above it.
                            let fits = |at: (i32, i32)| {
                                if let Some((x, y, _)) = stair_mark {
                                    // Only the stair's place: floor to open,
                                    // floor or rock below, or the opening
                                    // to build the stair in (D-276).
                                    at == (x, y)
                                        && ((spare(at) && !stood_on(at))
                                            || (air.contains(&at) && !stair_at(level, at)))
                                } else if up {
                                    spare(at)
                                        && (rock_at(above, at)
                                            || (air_at(above, at) && !stair_at(above, at)))
                                } else {
                                    (to_channel(at) && rock_at(below, at))
                                        || (air.contains(&at)
                                            && !stair_at(level, at)
                                            && !rock_at(below, at)
                                            // Its foot on a floor, not in a
                                            // cavern's air, nor where a tree
                                            // stands (D-537).
                                            && ground.get(&below).is_none_or(|on| {
                                                on.grid.open(at) && !on.air.contains(&at)
                                            })
                                            && unclaimed(at, level)
                                            && unclaimed(at, below))
                                }
                            };
                            let kept = (dwarf.wx, dwarf.wy);
                            let kept = Some(kept).filter(|&at| was != ROCK && fits(at));
                            let near_fit = |stand: (i32, i32)| {
                                kept.map_or_else(
                                    || about(stand).into_iter().find(|&at| fits(at)),
                                    // As it was chosen: any of the eight round
                                    // where it stands. Before, only four were,
                                    // and a tile chosen across a corner was
                                    // dropped the next tick, and chosen again
                                    // the tick after, its digging begun anew
                                    // each time (D-281).
                                    |at| {
                                        (at.0.abs_diff(stand.0) <= 1
                                            && at.1.abs_diff(stand.1) <= 1
                                            && at != stand)
                                            .then_some(at)
                                    },
                                )
                            };
                            let chosen = if up {
                                kept.or_else(|| grid.route(here, fits).map(|(_, at)| at))
                                    .map(|at| (at, at))
                            } else {
                                // Straight beside it, and across a corner from
                                // it only if it is come to no other way (D-669).
                                let beside = |stand: (i32, i32)| {
                                    let at = near_fit(stand)?;
                                    sides(stand).contains(&at).then_some((at, stand))
                                };
                                let found = grid.route(here, |stand| beside(stand).is_some());
                                let found = found.and_then(|(_, stand)| beside(stand));
                                found.or_else(|| {
                                    let near = |stand| near_fit(stand).is_some();
                                    let (_, stand) = grid.route(here, near)?;
                                    Some((near_fit(stand)?, stand))
                                })
                            };
                            // No tile it can reach to open from, as in
                            // the pocket at a stair's foot dug into rock:
                            // it digs a landing, the first rock beside
                            // the floor it can reach, marked or not, and
                            // opens the way from there (D-202).
                            if chosen.is_none() {
                                let landing = |stand: (i32, i32)| {
                                    sides(stand)
                                        .into_iter()
                                        .filter(|&tile| inner(tile) && !taken(tile))
                                        .filter_map(|tile| Some((order.get(&tile)?, tile)))
                                        .min()
                                        .map(|(_, tile)| tile)
                                };
                                let dug = grid
                                    .route(here, |stand| landing(stand).is_some())
                                    .and_then(|(_, stand)| landing(stand));
                                target = dug.map_or(target, on_level);
                            }
                            for (at, stand) in chosen.into_iter() {
                                target = on_level(stand);
                                (dwarf.wx, dwarf.wy) = at;
                                if up {
                                    dwarf.wz = above;
                                    dwarf.act = if rock_at(above, at) { ROOF } else { STAIRS };
                                    let set =
                                        stool_lying.and_then(place_of) == Some((at.0, at.1, level));
                                    if !set {
                                        opening = stool_carried.map(Opening::Stool);
                                    }
                                } else {
                                    dwarf.wz = level;
                                    dwarf.act = if air.contains(&at) { STAIRS } else { FLOOR };
                                }
                            }
                        }
                    } else if let Some((x, y, z)) = homeward.filter(|_| Some(slot) == opener) {
                        target = Destination {
                            z,
                            ..Destination::to(x, y)
                        };
                    }
                }
            }
            // A builder short of blocks fetches them from the mason's store
            // (D-125), or where they lie (D-172).
            let (short, site_at, site_kind) = marks
                .iter()
                .find(|&&(mark, _, _)| mark == dwarf.aid.slot)
                .map_or((0, (0, 0, 0), u32::MAX), |&(_, mark, at)| {
                    (short_for(&mark), at, mark.kind)
                });
            let source = block_source(short, site_at)
                .filter(|&(_, (x, y, z))| target.set && target.z == z && at_of(&target) == (x, y));
            if dwarf.task == BUILD && short > 0 {
                opening = source.map(|(stack, _)| Opening::Fetch(stack, short));
            }
            // A thing lying on the site it builds, to take up and set
            // down beside before it builds: no wall is raised, nor a bed
            // made, over a mushroom (D-348). Not what was built there, nor
            // a floor laid.
            let site_litter = known(
                &|thing: u32| {
                    solids.get(thing).is_none()
                        && reading.door.get(thing).is_none()
                        && !catalogue.is(thing, content::kinds::STONE_FLOOR)
                        && grips(thing)
                },
                LOOSE,
                Entity::NONE,
            )
            .into_iter()
            // On any tile of what it builds: a workshop's whole bay, not its
            // middle alone, else it was built over what lay there (D-419).
            .find(|&(_, (x, y))| {
                dwarf.task == BUILD
                    && colony_core::space::footprint(
                        colony_core::space::Fixture::Mark(site_kind),
                        site_at,
                    )
                    .contains(&(x, y, level))
            })
            .map(|(thing, _)| thing);
            // What it holds that is in the way of what it builds, or of clearing
            // that, it sets down off the site (D-576): standing on a workshop's
            // bay, it set its blocks down there and took them up as litter, by
            // turns, for good. So it steps off first.
            let in_the_way = in_hand
                .filter(|_| dwarf.task == BUILD && target.set && site_at.2 == level)
                .filter(|&held| !is_tool(held))
                .filter(|&held| site_litter.is_some() || !catalogue.is(held, STONE_BLOCK));
            let site = colony_core::space::footprint(
                colony_core::space::Fixture::Mark(site_kind),
                site_at,
            );
            let on_site = |(x, y): (i32, i32)| site.contains(&(x, y, level));
            let off = in_the_way.filter(|_| on_site(here));
            let off = off.and_then(|_| colony_core::space::beside(&site, site_at, here, reachable));
            target = off.map_or(target, on_level);
            let sets_down = in_the_way.is_some() && !on_site(here);
            // Chained in the colony's cell (D-331): wherever it would go
            // outside it, it is held back in by the chain lying there,
            // unless a need past hardship presses, so that none starves or
            // runs dry there.
            let inmate = reading.account.get(slot).is_some_and(|words| {
                Account::read(words).sentence == colony_core::society::SENTENCE_CELL
            });
            let going = (target.x, target.y, target.z);
            let stands = (here.0, here.1, level);
            let outside = (target.set && !in_cell(going)) || (!target.set && !in_cell(stands));
            if let Some((x0, y0, x1, y1, z)) =
                cell_rect.filter(|_| inmate && cell_chained && !pressed && outside)
            {
                target = Destination {
                    z,
                    ..Destination::to(halfway(x0, x1), halfway(y0, y1))
                };
            }
            let at = (target.x, target.y);
            let at_stall =
                target.set && target.z == 0 && stall.is_some_and(|stall| stall.tile == at);
            let arrived = target.set
                && target.z == level
                && (reached(grid, here, at) || (seller.is_some() && near(here, at)));
            // Not in a bed that is another's (D-467): one headed for it
            // before it, or asleep in it. Two that set out for a bed in
            // the same tick both reached it before either thought again,
            // and both lay down in it. One come there to build is not in
            // it (D-496): a sleeper stood by the bed of a wall's builders,
            // who waited for it to be out of their way.
            let abed = by_another(bed_claims.get(&(target.x, target.y, target.z)), slot);
            let arrived = arrived && !(dwarf.task == SLEEP && abed);
            // The workshop it is headed for, whose store it takes from:
            // not one it only stands on, come to eat what lies loose on its
            // floor, walked through as it is (D-292, D-297).
            let store_at = workshops
                .values()
                .find(|&&(_, (x, y, z))| target.set && target.z == z && (x, y) == at)
                .map(|&(store, _)| store)
                .filter(|&store| {
                    dwarf.task != EAT || links.inside(store).contains(&dwarf.aid.slot)
                });
            // Or the meal it came for on a stockpile's tile (D-493).
            let meal_there = piled_food
                .iter()
                .find(|&&(item, (x, y, z), ..)| {
                    dwarf.task == EAT
                        && item == dwarf.aid.slot
                        && target.set
                        && target.z == z
                        && (x, y) == at
                })
                .map(|&(item, ..)| item);
            // Into a workshop's store, no more than its inputs have room
            // for (D-413).
            let put = |item: u32, into: Entity| Grip {
                act: PUT,
                item: thing(item),
                into,
                count: if into != Entity::NONE && number_of(into.slot).is_some() {
                    catalogue
                        .kind(item)
                        .map_or(0, |kind| room_of(into.slot, kind))
                } else {
                    0
                },
            };
            let take = |item: Entity| Grip {
                act: TAKE,
                item,
                into: Entity::NONE,
                count: 0,
            };
            // Of a stack, only `count`.
            let only = |count, grip: Grip| Grip { count, ..grip };
            let down = |item: u32| put(item, Entity::NONE);
            // What the working hand does next.
            // What the working hand does next: what the first of the
            // colony's habits that holds says (D-117), by what it senses of
            // itself, what the hand holds, and what each thing a habit
            // names is.
            //
            // Its site, once beside it, is cleared before it takes up what it builds with
            // (D-576): with a stone on the site and the blocks lying by, it
            // set them down to clear it, took them up again to build, and so
            // on for good.
            let clears = site_litter
                .and_then(place_of)
                .is_some_and(|(x, y, z)| z == level && near((x, y), here));
            let fetching = match opening.filter(|_| arrived && !clears) {
                Some(Opening::Fetch(stack, count)) => Some((stack, count)),
                _ => None,
            };
            // What the blocks it is about to fetch weigh (D-417).
            let fetch_weight = fetching.map_or(0, |(stack, count)| {
                catalogue
                    .kind(stack)
                    .map_or(0, |kind| catalogue.each(kind))
                    .saturating_mul(u64::from(count))
            });
            // And what lies on its site, too heavy for it with all it
            // carries (D-496): it lightens its pack first. A stone lay by a
            // bed all but made, and its mason, laden, stood there.
            let litter_weight = site_litter
                .filter(|&litter| arrived && !lifts(litter))
                .map_or(0, heft);
            // Nor does it gather what lies there as it fetches them, or
            // has one in hand to stow (D-496): the opener set the block down
            // for the stone that lay by the store, and took one up again,
            // hopping there without end.
            let blocks_first =
                fetching.is_some() || in_hand.is_some_and(|held| catalogue.is(held, STONE_BLOCK));
            let hauling = hauling && !blocks_first;

            // The axe it fells with, in its hand while it does (D-577); and one
            // in its hand when it does not, to be put away.
            let work_tool = (dwarf.task == CHOP)
                .then(|| craft::best_tool(&links, &catalogue, reading.tool, slot, FELLING))
                .flatten()
                .map(|(tool, _)| tool);
            let done_with = in_hand.filter(|&held| {
                let axe = tool_of(catalogue.kind(held).unwrap_or(u32::MAX));
                axe.is_some_and(|tool| tool.workshop == FELLING)
                    && work_tool != Some(held)
                    && errand.item.slot != held
                    && errand.other.slot != held
                    && dwarf.aid.slot != held
                    && pack_room
            });
            let stool_to_set = match opening.filter(|_| arrived) {
                Some(Opening::Stool(stool)) => Some(stool),
                _ => None,
            };
            for (sensor, value) in [
                (sensors::TASK, many(dwarf.task)),
                (sensors::ARRIVED, so(arrived)),
                (sensors::TO_SEAT, so(to_seat)),
                (sensors::BUYING, so(buying)),
                (sensors::PAID, many(dwarf.paid)),
                (sensors::AGREED, many(dwarf.price)),
                (sensors::PICK_NEAR, so(pick_near)),
                (sensors::PICK_FAR, so(pick_far)),
                (sensors::AT_STALL, so(at_stall)),
                // Its room as if it did not carry its pick, the room it
                // keeps for it: whether it holds the pick or has put it down
                // to unload, it is as burdened, so it does not put the pick
                // down and take it up again by turns. And as if it held the
                // blocks it is about to fetch (D-417): before, it took them,
                // found itself burdened, set them down where it stood and
                // fetched them again, by turns, for ever; now it lightens
                // its pack of its ballast first.
                (
                    sensors::CARRY_ROOM,
                    i32::try_from(
                        carried_room
                            .saturating_add(load_weight)
                            .saturating_add(pick_weight)
                            .saturating_sub(fetch_weight)
                            .saturating_sub(litter_weight),
                    )
                    .unwrap_or(i32::MAX),
                ),
                // Come for its pay, or paying itself, with no room for it,
                // what it has in hand to put down counted (D-489); but not
                // with nothing to keep it in, which no putting down helps
                // (D-516): the treasurer put down whatever it carried past
                // the coffer, and took it up again, for good.
                (
                    sensors::PAY_WONT_FIT,
                    so(at_coffer
                        && balance_of(slot) > 0
                        && (dwarf.task == words::tasks::COLLECT || my_coffer.is_some())
                        && wallet_of(slot).is_some()
                        && !coin_fits(slot, ballast_held)),
                ),
                // No place left in its pack (D-496).
                (sensors::PACK_FULL, so(!pack_room)),
                (
                    sensors::BALLAST,
                    many(
                        u32::try_from(ballast.len().saturating_add(ballast_held))
                            .unwrap_or(u32::MAX),
                    ),
                ),
                (
                    sensors::GIVING_BACK,
                    many(u32::try_from(given_back.len()).unwrap_or(u32::MAX)),
                ),
                (sensors::BODY_WATER, many(body.amount)),
                (sensors::BODY_WATER_MOST, many(body.most)),
                (
                    sensors::SKIN_WATER,
                    many(skin.map_or(0, |skin| water_of(skin).amount)),
                ),
                (sensors::EATING, so(eating.is_some())),
                (sensors::MOUTH_FREE, so(in_mouth.is_none())),
                (
                    sensors::BESIDE_PATIENT,
                    so(patient_at.is_some_and(|at| near(at, here))),
                ),
                (sensors::HAULING, so(hauling)),
                (sensors::FETCHING, so(fetching.is_some())),
                (sensors::HELPING, so(helping)),
                (sensors::SETTING_STOOL, so(stool_to_set.is_some())),
                (
                    sensors::CAN_TAKE,
                    many(near_stuff.first().map_or(0, |&stuff| can_take(stuff))),
                ),
                (
                    sensors::FETCH_COUNT,
                    many(fetching.map_or(0, |(_, count)| count)),
                ),
                (
                    sensors::AT_STORE,
                    so(store_at.is_some() || meal_there.is_some()),
                ),
                (sensors::DELIVERING, so(errand.step == DELIVER)),
                (
                    sensors::FILLING,
                    so(dwarf.task == STOCK && errand.step == FILL),
                ),
                (sensors::TO_STORE, so(errand.into != Entity::NONE)),
                (
                    sensors::BLOCK_IN_HAND,
                    // Not a hauler's load, carried in hand to a site
                    // (D-320).
                    so(in_hand.is_some_and(|item| catalogue.is(item, STONE_BLOCK))
                        && stows_blocks(slot)
                        // With no pack it has nowhere to stow them (D-709): it held
                        // them out to none, and its hand did nothing else.
                        && main_pack.is_some()
                        // What lies on its site goes first (D-709): with no room in
                        // its pack it stood there with the blocks in hand for good.
                        && !(arrived && site_litter.is_some())
                        && dwarf.task != HAUL),
                ),
                (sensors::WARES, many(ware_worth)),
                (
                    sensors::OWED_ME,
                    many(if dwarf.task == SELL { dwarf.paid } else { 0 }),
                ),
                (sensors::GOODS_OWED, so(goods_owed)),
                (sensors::BELT_ROOM, so(belt_room)),
                (sensors::REPACKING, so(!old_gear.is_empty())),
                (sensors::STRIPPING, so(stripping)),
                // With a hand free, a tool in its full pack to hang from its
                // belt; or a tool in hand, not its pick, taken out of it
                // to hang there (D-277).
                (
                    sensors::TOOL_TO_BELT,
                    so(belt_room
                        && in_hand
                            .map_or(pack_tool.is_some(), |held| held != pick && is_tool(held))),
                ),
                (sensors::AT_COFFER, so(at_coffer)),
                (sensors::BESIDE_PAYEE, so(beside_payee)),
                // Its own to pocket, not a paymaster's, which are the
                // colony's (D-459).
                (
                    sensors::COIN_IN_HAND,
                    so(coin(in_hand).is_some() && my_coffer.is_none()),
                ),
                (
                    sensors::SITE_LITTER,
                    so(sets_down || arrived && site_litter.is_some()),
                ),
                (sensors::TOOL_FOR_IT, so(work_tool.is_some())),
                (sensors::TOOL_DONE_WITH, so(done_with.is_some())),
                (sensors::DRESSING, so(dressing)),
            ] {
                sense(&mut senses, sensor, value);
            }
            policy.make_sense(&mut senses, &settings);
            // Of what lies on a tile, the juiciest, then the first (D-153).
            let lying_at = |tile: (i32, i32)| {
                mushrooms
                    .iter()
                    .filter(|(_, mushroom)| *mushroom == tile)
                    .max_by_key(|&&(mushroom, _)| (juice(mushroom), std::cmp::Reverse(mushroom)))
                    .map(|&(mushroom, _)| mushroom)
            };
            let object = |object: u32| -> Option<Entity> {
                let slot = match object {
                    objects::MOUTH => mouth,
                    objects::PATIENT_MOUTH => patient_mouth,
                    objects::TILL => return Some(till),
                    objects::PURSE => return Some(purse_entity),
                    // A small thing into its pockets, while they have room
                    // (D-526).
                    objects::PACK => pockets
                        .first()
                        .copied()
                        .filter(|&pocket| {
                            let small = in_hand.is_some_and(|held| {
                                heft(held) <= pocket_most && waters.get(held).is_none()
                            });
                            small && count(&links.inside(pocket)) < room_in(pocket)
                        })
                        .or(pack),
                    objects::OLD_GEAR => old_thing,
                    objects::DEAD_THING => dead_things.first().copied(),
                    objects::MUSHROOM_HERE => lying_at(here),
                    objects::MUSHROOM_TARGET => lying_at(at),
                    objects::BALLAST => ballast.first().copied(),
                    objects::GIVEN_BACK => given_back.first().copied(),
                    objects::WALLET => open.first().copied(),
                    objects::SELLER_PURSE => seller_purse,
                    objects::GOODS => goods,
                    objects::SELLER_PACK => seller_pack,
                    objects::NEAREST_STUFF => near_stuff.first().copied(),
                    objects::STORE_BLOCKS => fetching.map(|(stack, _)| stack),
                    objects::STOOL => stool_to_set,
                    objects::PICK => Some(pick),
                    // A pool, or a cask lying there, the fullest (D-235).
                    objects::POOL_TARGET => pools
                        .iter()
                        .find(|(_, tile)| *tile == (at.0, at.1, target.z))
                        .or_else(|| {
                            drunk_from
                                .iter()
                                .filter(|(_, tile)| *tile == (at.0, at.1, target.z))
                                .max_by_key(|&&(pool, _)| (water_in(pool), std::cmp::Reverse(pool)))
                        })
                        .map(|&(pool, _)| pool),
                    objects::SKIN => skin,
                    objects::PUMP_SPRING => pump_worked(&dwarf).map(|(_, below)| below),
                    // The coins in the box of the well it keeps (D-328).
                    objects::SITE_LITTER => site_litter,
                    objects::WORK_TOOL => work_tool,
                    objects::WELL_COINS => links
                        .inside(dwarf.aid.slot)
                        .into_iter()
                        .find(|&item| catalogue.is(item, COIN))
                        .filter(|_| dwarf.task == KEEP_WELL),
                    // What it came to the store for.
                    objects::STORE_FOOD => store_at
                        .map(|store| links.inside(store))
                        .and_then(|inside| {
                            inside.contains(&dwarf.aid.slot).then_some(dwarf.aid.slot)
                        })
                        .or(meal_there),
                    objects::WARE => wares.first().copied(),
                    objects::BED => bed_carried,
                    objects::LOAD => Some(errand.item.slot),
                    objects::BORNE => haulers
                        .iter()
                        .find(|&&(other, _)| dwarf.task == CARRY_HELP && other == dwarf.aid.slot)
                        .map(|&(_, item)| item),
                    objects::LOAD_STORE => Some(errand.into.slot),
                    objects::BELT => belt,
                    objects::PACK_FOOD => pack_food.first().copied(),
                    objects::PACK_DRINK => pack_drink.first().copied(),
                    // The coffer it stands by, to pay into; the coins
                    // of its own, to pay out (D-459).
                    objects::COFFER => coffer_here
                        .map(|(coffer, _)| coffer)
                        .or(coffer.map(|(coffer, _)| coffer)),
                    objects::COFFER_COINS => my_coffer
                        .filter(|_| at_mine)
                        .and_then(|(mine, _)| coin_stack_of(mine)),
                    objects::PAYEE_PURSE => payee_purse,
                    objects::GARB => to_wear,
                    objects::BODY => Some(slot),
                    objects::CHEST => (dwarf.task == STORE).then_some(dwarf.aid.slot),
                    objects::KEEPSAKE => keepsakes.first().copied(),
                    // Not what it has on it already.
                    objects::OUTFIT => (dwarf.task == OUTFIT
                        && links.root(dwarf.aid.slot).0 != slot)
                        .then_some(dwarf.aid.slot),
                    objects::LOOT => (dwarf.task == STEAL).then_some(dwarf.aid.slot),
                    objects::MASON_STORE => workshops.get(&MASON).map(|&(store, _)| store),
                    objects::PACK_BLOCKS => pack_blocks,
                    objects::PACK_TOOL => pack_tool,
                    // The puddle where it is going, and the earth (D-219).
                    objects::PUDDLE_TARGET => puddles
                        .iter()
                        .find(|(_, tile)| *tile == (at.0, at.1, target.z))
                        .map(|&(puddle, _)| puddle),
                    objects::EARTH => earth,
                    objects::MOUTHFUL => in_mouth,
                    _ => None,
                };
                slot.map(thing)
            };
            let holding = |holding: u32, held: Option<u32>| match holding {
                holdings::ALWAYS => true,
                holdings::EMPTY => held.is_none(),
                holdings::COIN => held.is_some_and(|item| catalogue.is(item, COIN)),
                holdings::EDIBLE => held.is_some_and(food),
                holdings::PICK => held == Some(pick),
                holdings::GATHERED => held.is_some_and(worth),
                holdings::BLOCK => held.is_some_and(|held| catalogue.is(held, STONE_BLOCK)),
                holdings::WARE => {
                    held.is_some_and(|held| fetches(held) > 0 && !uses(held) && !keeps_by_it(held))
                }
                holdings::BED => held.is_some_and(bed_thing),
                holdings::LOAD => held == Some(errand.item.slot),
                holdings::BOUGHT => dwarf.task == BUY && held == Some(dwarf.aid.slot),
                holdings::GOODS => held.is_some() && held == goods,
                holdings::GARB => held.is_some() && held == garb_in_hand,
                holdings::KEEPSAKE => held.is_some_and(keepsake),
                holdings::WORK_TOOL => held.is_some() && held == work_tool,
                holdings::OLD_GEAR => held.is_some_and(|held| {
                    // One of those it wore, a better on it.
                    catalogue.carries(held) && !betters(held) && dwarf.task != OUTFIT
                }),
                holdings::OF_THE_DEAD => held.is_some_and(of_the_dead),
                holdings::OUTFIT => dwarf.task == OUTFIT && held == Some(dwarf.aid.slot),
                holdings::LOOT => dwarf.task == STEAL && held == Some(dwarf.aid.slot),
                holdings::GIVEN_BACK => held.is_some_and(|held| given_back.contains(&held)),
                // A hand tool: a pick, or a tool a workshop is worked with
                // (D-151).
                holdings::TOOL => held.is_some_and(|held| {
                    catalogue.digs(held).is_some()
                        || catalogue
                            .kind(held)
                            .is_some_and(|kind| does(reading.tool, kind).is_some())
                }),
                _ => held.is_some(),
            };
            let nowhere = Place::NOWHERE.senses;
            let holds = |expr| policy.holds(expr, &senses, &nowhere, &settings);
            // Each part follows the first of its habits that holds (D-117):
            // a hand grips, the mouth and the skin drink, the body lies
            // down; a hand with no habit, or no branch of it, rests.
            let actors = [
                (parts::WORKER, worker),
                (parts::MOUTH, Some(slot)),
                (parts::SKIN, skin),
                (parts::BODY, Some(slot)),
                (parts::MOP, mop),
                (parts::FEET, wet_feet),
                // The cask it carries down to a supply, filled on the way
                // (D-235).
                (
                    parts::VESSEL,
                    in_hand.filter(|&item| {
                        dwarf.task == STOCK && item == errand.item.slot && cask(item)
                    }),
                ),
                // The barrel of the pump it works (D-503).
                (parts::PUMP, pump_worked(&dwarf).map(|(pump, _)| pump)),
            ];
            for (part, actor) in actors
                .into_iter()
                .filter_map(|(part, actor)| Some((part, actor?)))
            {
                let hand = part == parts::WORKER;
                let held = links.held_by(actor).filter(|_| hand);
                let habit = policy
                    .habits
                    .iter()
                    .find(|(habit, _)| habit.part == part && holds(habit.when));
                let branch = habit.and_then(|(_, branches)| {
                    branches
                        .iter()
                        .find(|branch| holding(branch.holding, held) && holds(branch.when))
                });
                let act = branch.map_or(acts::IDLE, |branch| branch.act);
                let target = branch.and_then(|branch| object(branch.object));
                let grip = match (act, held, target) {
                    (acts::DOWN, Some(held), _) => down(held),
                    // Into a workshop's store with no room for it, set down
                    // beside it instead (D-413): before, one more at a time
                    // went in, past its space.
                    (acts::PUT, Some(held), Some(into))
                        if number_of(into.slot).is_some()
                            && catalogue
                                .kind(held)
                                .is_some_and(|kind| room_of(into.slot, kind) == 0) =>
                    {
                        put(held, Entity::NONE)
                    }
                    (acts::PUT, Some(held), Some(into)) => put(held, into),
                    (acts::TAKE, _, Some(item)) => take(item),
                    (acts::BEAR, _, Some(item)) => Grip {
                        act: BEAR,
                        ..take(item)
                    },
                    _ => IDLE,
                };
                let count = branch.map_or(policy::NONE, |branch| branch.count);
                let grip = if count == policy::NONE {
                    grip
                } else {
                    let count = policy.value(count, &senses, &nowhere, &settings);
                    only(u32::try_from(count).unwrap_or(0), grip)
                };
                match act {
                    // Its hand held out for a meal, it is served.
                    acts::HOLD_OUT if dwarf.task == SELL => out.sellers.push((actor, dwarf.paid)),
                    acts::HOLD_OUT => out
                        .buyers
                        .push((actor, (dwarf.task == BUY).then_some(dwarf.aid.slot))),
                    acts::DRINK => out.drinking.extend(target.map(|from| (actor, from))),
                    acts::LIE => out.lying.push(actor),
                    // Poured out, onto the floor under it, or into what the
                    // habit names (D-219).
                    acts::POUR => {
                        let floor = branch.is_some_and(|branch| branch.object == objects::FLOOR);
                        let into = if floor { Some(Entity::NONE) } else { target };
                        out.pouring
                            .extend(into.map(|into| (actor, Pour { into, floor })));
                    }
                    // How wet a floor it steps round, as the habit counts
                    // (D-220).
                    acts::SHUN => {
                        out.wary = Some(Wary {
                            wet: u32::try_from(branch.map_or(0, |branch| {
                                policy.value(branch.count, &senses, &nowhere, &settings)
                            }))
                            .unwrap_or(0),
                        });
                    }
                    _ => {}
                }
                if hand {
                    out.asked.push((actor, grip));
                }
                if part == parts::WORKER {
                    thought.habit = habit.map_or(u32::MAX, |(habit, _)| habit.number);
                }
            }
            // Its other hands rest.
            out.asked.extend(
                its_hands
                    .iter()
                    .filter(|&&hand| Some(hand) != worker)
                    .map(|&hand| (hand, IDLE)),
            );
            out.thought = Some(thought);
            dwarf.working = match dwarf.task {
                EAT => eating.is_some(),
                CHAT => answered && friend_at.is_some_and(|(at, z)| z == level && near(at, here)),
                CARRY_HELP => helping,
                MOURN | HUNT | FIGHT | CREEP => beside_grave,
                DIRECT | TRY => beside_charge,
                // With no pick at all, it digs with its bare hands (D-142).
                MINE => {
                    arrived
                        && (dwarf.act == STAIRS
                            || in_hand == Some(pick)
                            || (my_pick.is_none() && in_hand.is_none()))
                        && opening.is_none()
                        && !hauling
                        && fetch.is_none()
                }
                _ => arrived,
            };
            out.paid_for = seller
                .filter(|_| dwarf.task == DEAL && (dwarf.price > 0 || goods.is_some()))
                .filter(|_| arrived && dwarf.paid >= dwarf.price && goods_given)
                .and(ware_into)
                .map(|into| (carrier, dwarf.aid.slot, into));
            out.tending = worker
                .filter(|_| {
                    trades::holds(role_of(slot), roles::TRADER)
                        && dwarf.task == TEND
                        && dwarf.working
                })
                .map(|hand| (hand, pick));
            // Patience (D-298): headway is work, or a step toward it; with
            // none for so long, it gives up where it goes, sets it aside
            // for a while, and chooses again, elsewhere.
            // Nor is it headway to stand at a site whose work is done, and
            // that cannot be finished (D-496): something it cannot lift
            // lies on it, or someone will not move.
            let stalled = dwarf.task == BUILD
                && reading
                    .crafting
                    .get(slot)
                    .map(Crafting::read)
                    .is_some_and(|job| job.needs > 0 && job.progress > job.needs);
            // Calling, it waits for an answer, and that is no headway.
            let calling = hailing || dwarf.task == CHAT && !answered && !walker.moved;
            if (dwarf.working && !stalled) || walker.moved || (!target.set && !calling) {
                dwarf.since = now;
            } else if now.wrapping_sub(dwarf.since) > patience {
                // A load in hand it can bring nowhere it lays down where it
                // is, and leaves there (D-496): it stood with it for good.
                if dwarf.task == HAUL && errand.step == DELIVER {
                    (errand.into, errand.x) = (Entity::NONE, walker.x);
                    (errand.y, errand.z) = (walker.y, walker.z);
                    (target.x, target.y, target.z) = stands;
                }
                (dwarf.shun_x, dwarf.shun_y, dwarf.shun_z) = (target.x, target.y, target.z);
                dwarf.shun_until = now.saturating_add(set_aside);
                dwarf.since = now;
                target.set = false;
            }
            // Off to do something new, a dwarf stands a moment first, and
            // hops (D-476); and so as it has picked a thing up, off the
            // floor or out of what is not its own. Not a goat, nor one with a
            // need that presses, which does not stop to think.
            let off = dwarf.task != was_at
                && target.set
                && !dwarf.working
                && (target.x, target.y, target.z) != stands;
            let took = || {
                its_hands
                    .iter()
                    .filter_map(|&hand| deeds.get(hand).map(Deed::read))
                    .any(|deed| {
                        deed.done
                            && deed.act == TAKE
                            && (deed.into == Entity::NONE || links.root(deed.into.slot).0 != slot)
                    })
            };
            // Called by one who would buy of it, it stands for it (D-519).
            let held_till = if heeding.contains_key(&slot) && !pressed {
                held_till.max(now.saturating_add(1))
            } else {
                held_till
            };
            // Nor does one stop to think with a creature after it, or another
            // in need (D-544).
            let urgent = words::tasks::URGENT.contains(&dwarf.task);
            let brawls = brawling.contains_key(&slot);
            let at_once = reading.species.get(slot).is_some() || ((pressed || urgent) && !brawls);
            target.hold = if at_once || now < held_till {
                held_till
            } else if off && now >= held_till.saturating_add(muse_rest) {
                now.saturating_add(muse)
            } else if dwarf.task != PAY && took() {
                // Not one who pays, coin after coin to those who wait by the
                // coffer: it hopped on the spot at each (D-496).
                now.saturating_add(take_pause)
            } else {
                held_till
            };
            // With nowhere to go, or come to whom it talks with, it makes room
            // for another on its tile (D-651): a step to one beside it that
            // nothing stands on or is to, no farther from whom it is with.
            // Not one at blows, nor one with a body to draw or a load to share.
            let held = brawls || [BURY, CARRY_HELP, HUNT, FIGHT, CREEP].contains(&dwarf.task);
            let with = others
                .get(&dwarf.aid.slot)
                .filter(|_| thing(dwarf.aid.slot) == dwarf.aid && level_of(dwarf.aid.slot) == level)
                .copied()
                .or(goal.map(|(x, y, _)| (x, y)));
            let far =
                |to: (i32, i32)| with.map_or(0, |(x, y)| to.0.abs_diff(x).max(to.1.abs_diff(y)));
            let steps = (!target.set && !held && walker.wait == 0)
                .then(|| {
                    standing.aside(slot, stands, |at| {
                        let to = (at.0, at.1);
                        space.free(at)
                            && grid.open(to)
                            && !air.contains(&to)
                            && stands_joined(to, level)
                            && far(to) <= far(here).max(1)
                            && (in_cell(at) || !in_cell(stands))
                    })
                })
                .flatten();
            target.aside = steps.is_some();
            if let Some((x, y, z)) = steps {
                (target.x, target.y, target.z) = (x, y, z);
            }
            dwarf.write(value);
            target.write(target_words);
            out.dwarf = value.to_vec();
            out.target = target_words.to_vec();
            out.errand = Some(errand);
            Some(out)
        };
        let outcomes = side_by_side(&jobs, |(slot, value)| one(*slot, value.clone()));
        for out in outcomes.into_iter().flatten() {
            let slot = out.slot;
            let put = |column: &mut WriteColumn<'_>, words: &[u32]| {
                value_mut(column, slot)
                    .filter(|_| !words.is_empty())
                    .into_iter()
                    .for_each(|value| value.copy_from_slice(words));
            };
            put(dwarves, &out.dwarf);
            put(destinations, &out.target);
            if let Some(errand) = out.errand {
                value_mut(errands, slot)
                    .into_iter()
                    .for_each(|words| errand.write(words));
            }
            if let (Some(intents), Some(intent)) = (intents.as_deref_mut(), out.intent) {
                value_mut(intents, slot)
                    .into_iter()
                    .for_each(|words| intent.write(words));
            }
            asked.extend(out.asked);
            buyers.extend(out.buyers);
            tending.extend(out.tending.map(|(hand, pick)| (slot, hand, pick)));
            handing.extend(out.paid_for);
            if let (Some(barters), Some(barter)) = (barters.as_deref_mut(), out.barter) {
                value_mut(barters, slot)
                    .into_iter()
                    .for_each(|words| barter.write(words));
            }
            sellers.extend(out.sellers);
            drawn.extend(out.drawn);
            drinking.extend(out.drinking);
            pouring.extend(out.pouring);
            sowing.extend(out.sowing);
            waries_now.extend(out.wary.map(|wary| (slot, wary)));
            lying_down.extend(out.lying);
            thoughts.extend(out.thought.map(|thought| (slot, thought)));
        }
        // Thinking, that is all (D-131).
        if intents.is_some() {
            return Ok(Vec::new());
        }
        // What the colony asks of each role's hands (D-152), and how long
        // each job of a role finished last tick took, from its first work,
        // for the colony to learn a job's time, on average (D-153).
        let now = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        let crafted = entries(reading.crafting)
            .map(|(_, words)| Crafting::read(words))
            .map(|job| (job.job, job.done, job.took));
        let dug = entries(reading.toil)
            .map(|(_, words)| Toil::read(words))
            .map(|toil| (roles::MINER, toil.done, toil.took));
        let mut finished: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for (role, _, took) in crafted
            .chain(dug)
            .filter(|&(_, done, took)| done == now && took > 0)
        {
            finished.entry(role).or_default().push(took);
        }
        // The wounds waiting for a diagnostician, a suturer and a bone
        // setter (D-428).
        let count_of = |want: &dyn Fn(bool, u32) -> bool| {
            u32::try_from(wounded.iter().filter(|w| want(w.2, w.3)).count()).unwrap_or(u32::MAX)
        };
        let waiting = (
            count_of(&|known, _| !known),
            count_of(&|known, treater| known && treater == roles::SUTURER),
            count_of(&|known, treater| known && treater == roles::BONESETTER),
        );
        // Of what is made for whoever asks for it, one more waits for each
        // more who does (D-488).
        let mut calls = calls.clone();
        for &(role, kind, more) in &work.asked_makes {
            let asking = barter_of.values().filter(|barter| barter.want == kind);
            let others = u32::try_from(asking.count()).unwrap_or(u32::MAX);
            let call = calls.entry(role).or_insert((0, 0));
            call.0 = call.0.saturating_add(others.saturating_sub(1).min(more));
        }
        for (_, words) in callings.into_iter().flat_map(WriteColumn::entries) {
            let mut calling = Calling::read(words);
            (calling.work, calling.shops) = calls.get(&calling.role).copied().unwrap_or((0, 0));
            // A keeper for each well that wants keeping, as many as there
            // are wells (D-328).
            if calling.role == roles::KEEPER {
                let due = well_list
                    .iter()
                    .filter(|&&(pool, ..)| well_due(pool))
                    .count();
                calling.work = u32::try_from(due).unwrap_or(u32::MAX);
                calling.shops = u32::try_from(well_list.len()).unwrap_or(u32::MAX);
            }
            // A diagnostician for each wound not looked at, and a suturer
            // or a bone setter for each looked at that it treats (D-428).
            let healing = match calling.role {
                roles::DIAGNOSTICIAN => Some(waiting.0),
                roles::SUTURER => Some(waiting.1),
                roles::BONESETTER => Some(waiting.2),
                _ => None,
            };
            if let Some(work) = healing {
                (calling.work, calling.shops) = (work, work);
            }
            for &took in finished.get(&calling.role).into_iter().flatten() {
                calling.time = trades::learned(calling.time, calling.jobs, took, learn_memory);
                calling.jobs = calling.jobs.saturating_add(1);
            }
            calling.write(words);
        }
        // The trader serves the first dwarf that has paid: takes a meal
        // from the larder, then hands it over; and pays the first that has
        // sold it something from its till (D-121).
        let larder = stall.map_or(Entity::NONE, |stall| stall.market.larder);
        let till_coins = links
            .inside(till.slot)
            .into_iter()
            .find(|&stack| coin(Some(stack)).is_some());
        // Who serves: a trader that is no dwarf, with its first hand; and
        // each dwarf keeping the stall, with the hand it serves with, which
        // serves before any habit of its own (D-138).
        let hired = keepers
            .iter()
            .filter(|&&keeper| reading.role.get(keeper).is_none())
            .filter_map(|&keeper| Some((keeper, hands_of(keeper).first().copied()?, u32::MAX)));
        let mut served: Vec<(u32, Grip)> = Vec::new();
        for (trader, hand, pick) in hired.chain(tending.iter().copied()) {
            // The meals it has seen in its larder.
            let stocked: Vec<u32> = minds
                .of(trader, memories.values, Recall::WORDS)
                .map(Recall::read)
                .filter(|memory| memory.how == INSIDE && memory.by == larder && !memory.gone)
                .map(|memory| memory.what.slot)
                .collect();
            let held = links
                .held_by(hand)
                .map(|item| (item, catalogue.kind(item).unwrap_or(u32::MAX)));
            let counter = Counter {
                buyer: buyers.first().copied(),
                seller: sellers.first().copied(),
                stocked: stocked.first().copied(),
                till,
                coins: till_coins,
            };
            // Its own pick, still in hand, set down first, lest it sell it.
            let grip = match held {
                Some((item, _)) if item == pick => Grip {
                    act: PUT,
                    item: thing(item),
                    into: Entity::NONE,
                    count: 0,
                },
                _ => serving(held, counter, thing),
            };
            served.push((hand, grip));
        }
        for (body, shove) in drawn {
            shoves
                .iter_mut()
                .find_map(|shoves| value_mut(shoves, body))
                .into_iter()
                .for_each(|words| shove.write(words));
        }
        // Each seller paid in full hands the thing over: out of its pack,
        // into the buyer's, setting down what its hand held first (D-139);
        // with the hand that holds it, if one does, as hands are alike
        // (D-174, D-179); a thing it holds in both hands put down, and
        // its free hands taking nothing up meanwhile (D-467).
        let sellers = handing.iter().flat_map(|&(seller, item, pack)| {
            choice::handing_hands(
                &hands_of(seller),
                |hand| links.held_by(hand),
                |held| catalogue.both_hands(held),
                (item, pack),
            )
        });
        let named = |slot: u32| Some(slot).filter(|&slot| slot != u32::MAX).map(thing);
        for (hand, (act, what, into)) in sellers {
            let grip = Grip {
                act,
                item: named(what).unwrap_or(Entity::NONE),
                into: named(into).unwrap_or(Entity::NONE),
                count: 0,
            };
            served.push((hand, grip));
        }
        asked.splice(0..0, served);
        // What each was asked first, looked up by slot rather than sought
        // in a list (D-136).
        fn first<T: Copy>(pairs: &[(u32, T)]) -> BTreeMap<u32, T> {
            let mut first = BTreeMap::new();
            for &(slot, value) in pairs {
                first.entry(slot).or_insert(value);
            }
            first
        }
        let (drinking, thoughts, asked) = (first(&drinking), first(&thoughts), first(&asked));
        let lying_down: BTreeSet<u32> = lying_down.into_iter().collect();
        for (slot, value) in drinks.entries() {
            let from = drinking.get(&slot).copied().unwrap_or(Entity::NONE);
            Drink { from }.write(value);
        }
        // What each thing pours out (D-219), and how wary each steps
        // (D-220): given to one that has none yet.
        let pouring = first(&pouring);
        let mut given = Vec::new();
        pours.into_iter().for_each(|pours| {
            let had: BTreeSet<u32> = pours.entries().map(|(slot, _)| slot).collect();
            for (slot, value) in pours.entries() {
                pouring
                    .get(&slot)
                    .copied()
                    .unwrap_or(Pour {
                        into: Entity::NONE,
                        floor: false,
                    })
                    .write(value);
            }
            given.extend(pouring.iter().filter(|&(slot, _)| !had.contains(slot)).map(
                |(&slot, pour)| PluginCommand::Insert {
                    entity: thing(slot),
                    write: TasksWrites::pour,
                    value: pour.to_words(),
                },
            ));
        });
        // Seeds sown (D-454); and one taken up from where it lay, or
        // carried below, sown no more: it would never take root.
        given.extend(sowing.into_iter().map(|seed| PluginCommand::Insert {
            entity: thing(seed),
            write: TasksWrites::sown,
            value: Vec::new(),
        }));
        given.extend(
            reading
                .sown
                .slots
                .iter()
                .filter(|&&seed| reading.stack.get(seed).is_some())
                .filter(|&&seed| {
                    !links.of(seed).is_some_and(|link| link.how == LOOSE)
                        || tiles.get(seed).is_none_or(|words| Tile::read(words).z != 0)
                })
                .map(|&seed| PluginCommand::Remove {
                    entity: thing(seed),
                    write: TasksWrites::sown,
                }),
        );
        // A dead creature of the caverns, and all it held, gives what is in it
        // back to the earth the same way (D-539); `fray` clears it away then.
        let carcasses: BTreeSet<u32> = beasts
            .iter()
            .filter(|(_, beast)| beast.died > 0)
            .map(|(&slot, _)| slot)
            .filter(|&slot| reading.sown.get(slot).is_none())
            .collect();
        if !carcasses.is_empty() {
            let held = reading.attached.slots.iter().copied();
            let whole = held.filter(|&part| carcasses.contains(&links.root(part).0));
            given.extend(whole.chain(carcasses.iter().copied()).map(|part| {
                PluginCommand::Insert {
                    entity: thing(part),
                    write: TasksWrites::sown,
                    value: Vec::new(),
                }
            }));
        }
        waries.into_iter().for_each(|waries| {
            let had: BTreeSet<u32> = waries.entries().map(|(slot, _)| slot).collect();
            for (slot, value) in waries.entries() {
                if let Some(wary) = waries_now.get(&slot) {
                    wary.write(value);
                }
            }
            given.extend(
                waries_now
                    .iter()
                    .filter(|&(slot, _)| !had.contains(slot))
                    .map(|(&slot, wary)| PluginCommand::Insert {
                        entity: thing(slot),
                        write: TasksWrites::wary,
                        value: wary.to_words(),
                    }),
            );
        });
        for (slot, value) in thoughts_out.entries() {
            if let Some(thought) = thoughts.get(&slot) {
                thought.write(value);
            }
        }
        for (slot, value) in lies.entries() {
            let disturbed = fitful.contains(&slot);
            let before = in_bed.contains(&slot).then(|| Lie::read(value).broken);
            Lie {
                down: lying_down.contains(&slot),
                fitful: disturbed,
                broken: before.unwrap_or(0).saturating_add(u32::from(disturbed)),
            }
            .write(value);
        }
        for (hand, value) in grips.entries() {
            // The hands of one who brawls do what its fight asks, no more (D-584).
            let fights = links.body(hand).and_then(|body| {
                let it = brawling.get(&body)?;
                let mut free = hands_of(body).into_iter();
                let free = free.find(|&hand| links.held_by(hand).is_none());
                let held = links.held_by(hand);
                Some(colony_core::melee::grips(it, free == Some(hand), held, now))
            });
            let grip = fights.or_else(|| asked.get(&hand).copied());
            grip.unwrap_or(IDLE).write(value);
        }
        Ok(given)
    }
}

/// What one dwarf's mind came to (D-133), applied after every dwarf's
/// has been worked out: its own new values, what it chose, if thinking,
/// and what it asks of its hands, its body and the trader.
#[derive(Default)]
pub struct Outcome {
    pub slot: u32,
    pub dwarf: Vec<u32>,
    pub target: Vec<u32>,
    pub errand: Option<Errand>,
    pub intent: Option<Intent>,
    pub asked: Vec<(u32, Grip)>,
    pub buyers: Vec<(u32, Option<u32>)>,
    /// The hand it serves at the stall with, keeping it, and its pick
    /// (D-138).
    pub tending: Option<(u32, u32)>,
    /// What it would trade (D-139).
    pub barter: Option<Barter>,
    /// A deal paid in full beside its seller: the seller, the thing, and
    /// the pack it goes into (D-139).
    pub paid_for: Option<(u32, u32, u32)>,
    pub sellers: Vec<(u32, u32)>,
    /// One of the dead it draws after it, and which way (D-524).
    pub drawn: Option<(u32, Shove)>,
    pub drinking: Vec<(u32, Entity)>,
    pub lying: Vec<u32>,
    pub thought: Option<Thought>,
    /// What it asks its mop or its feet to pour out (D-219), and how
    /// wary it steps (D-220).
    pub pouring: Vec<(u32, Pour)>,
    pub wary: Option<Wary>,
    /// The seed it sows where it lies (D-454).
    pub sowing: Option<u32>,
}

/// Spreads what is worth working (D-115, D-137): each kind `kinds` names
/// and each recipe of `queue` takes is wanted, and each recipe that is
/// `kept_for` what it makes, when that is wanted, is worth working in
/// turn; into `found`, with what `known` has found already left out.
fn spread(
    recipes: &[Recipe],
    made_by: &BTreeMap<u32, Vec<usize>>,
    kept_for: &impl Fn(usize) -> bool,
    known: &(BTreeSet<usize>, BTreeSet<u32>),
    found: &mut (BTreeSet<usize>, BTreeSet<u32>),
    mut queue: Vec<usize>,
    kinds: Vec<u32>,
) {
    let mut kinds = kinds;
    loop {
        for kind in kinds.drain(..) {
            if known.1.contains(&kind) || !found.1.insert(kind) {
                continue;
            }
            for &maker in made_by.get(&kind).into_iter().flatten() {
                if kept_for(maker) && !known.0.contains(&maker) && found.0.insert(maker) {
                    queue.push(maker);
                }
            }
        }
        let Some(at) = queue.pop() else {
            break;
        };
        kinds.extend(makings(&recipes[at]).into_iter().map(|(kind, _)| kind));
    }
}

/// What a dwarf is at, to one who would talk with it (D-513).
#[derive(Clone, Copy, Debug)]
struct Talker {
    task: u32,
    aid: Entity,
    /// Whether it has the time to talk, and whether it is awake.
    free: bool,
    /// Whether it would lay its work by for one that courts it (D-528): no
    /// emergency, meal nor bed.
    courted: bool,
    awake: bool,
    /// Whether it misses company, and whether it has its fill of it.
    lonely: bool,
    full: bool,
    /// Whether it is at its work, where that is.
    at_work: bool,
}

/// Halfway from `a` to `b`, rounded down: a room's middle (D-331).
fn halfway(a: i32, b: i32) -> i32 {
    a.saturating_add(b).checked_div(2).unwrap_or(a)
}

/// A place's turn in the plan (D-168, D-177): beds and wells first, and
/// the mint, sited while there are too few coins (D-492): last of the
/// workshops by its number, it waited an hour, its parts beside it; then
/// workshops in order of number, and the walls, doors and floors of
/// rooms last (D-333).
fn build_turn(mark: &Mark) -> u32 {
    let mint = mark.kind == SITE_MARK && mark.what == colony_core::MINT;
    // A cairn before all: the dead do not wait (D-533).
    let first = [
        GRAVE_MARK,
        BED_MARK,
        WELL_MARK,
        CISTERN_MARK,
        DRAIN_MARK,
        PIPE_MARK,
        VALVE_MARK,
        PUMP_MARK,
    ];
    if first.contains(&mark.kind) || mint {
        0
    } else if [DOOR_MARK, WALL_MARK, FLOOR_MARK, FIT_MARK].contains(&mark.kind) {
        u32::MAX
    } else {
        mark.what.saturating_add(1)
    }
}

/// What a dwarf's mind takes from its kernel before the columns it
/// writes (D-131): what it reads, its settings, and the tick's.
pub struct Info<'a> {
    pub reading: TasksReads<'a>,
    pub settings: BTreeMap<&'static str, i64>,
    pub generations: &'a [u32],
    pub tick: u64,
    pub seed: u64,
    pub frame: u64,
    pub lineage: u64,
    /// What each dwarf chose, for `tasks` to carry out.
    pub intents: Option<ColumnRef<'a>>,
}

/// One with a wound that wants tending (D-427): who, where, whether it has been looked
/// at, the role that treats it, and whether it kills unless seen to at once (D-645).
type Wounded = (u32, (i32, i32), bool, u32, bool);

/// Not tuning: by how many tiles one must be the nearer to one that bleeds to death to
/// go there beside who goes already (D-645).
const NEARER: u32 = 6;

/// Not tuning: how shaken by a fight one was that its friends come to (D-658), and how
/// far off one goes for a thief, in tiles (D-657).
const MOVING: u32 = 250;
const CHASES: u32 = 24;

/// Not tuning: how many tiles of its cavern a creature draws before it stays
/// where it is this spell, each a look or two at the ground (D-538).
const HAUNT_DRAWS: u32 = 12;

/// Not tuning: how many ticks a creature keeps to where it bolts or flutters
/// to, before it draws again (D-663).
const NOT_LONG: u32 = 15;

/// The settings `tasks` and `think` read, all from the composition
/// (D-390).
const MIND_SETTINGS: [&str; 120] = [
    "build_work",
    "fit_work",
    "bolt_far",
    "scents_from",
    "season_lasts",
    "cold_shy",
    "ice_shy",
    "warm_worn",
    "commit",
    "pressing",
    "grove_share",
    "width",
    "height",
    "inertia",
    "distance",
    "wet",
    "craft_eager",
    "unload_room",
    "role_bonus",
    "pump_want",
    "own_want",
    "pay_queue",
    "put_up_with",
    "drag_every",
    "attend_from",
    "wake_lasts",
    "stand_by",
    "ward_reach",
    "bury_want",
    "mourn_want",
    "news_want",
    "search_want",
    "grief_share",
    "hunt_want",
    "fight_want",
    "flee_want",
    "wary",
    "bold",
    "prowl_spell",
    "scent_spell",
    "scent_odds",
    "bond",
    "court_want",
    "pocket_most",
    "both_reach",
    "aware",
    "call_patience",
    "call_rest",
    "call_ready",
    "answer_want",
    "earshot",
    "haul_eager",
    "thirst",
    "hunger",
    "social",
    "think_every",
    "think_crowd",
    "hard",
    "tidy",
    "turn",
    "comfort",
    "patience",
    "muse",
    "muse_rest",
    "take_pause",
    "done_pause",
    "chat_fill",
    "set_aside",
    "wild",
    "glut",
    "purse",
    "deal_heard",
    "called",
    "spent_sight",
    "logs_ahead",
    "climb",
    "stair_blocks",
    "learn_memory",
    "work",
    "even_work",
    "even_care",
    "even_thrift",
    "even_sloth",
    "even_talk",
    "rich_purses",
    "dear_most",
    "resale_share",
    "faster_per",
    "now_times",
    "later_halves",
    "hunger_times",
    "coin_even",
    "coin_least",
    "site_reach",
    "fell_at_once",
    "loot_weighed",
    "loads_weighed",
    "store_in",
    "store_out",
    "stale_after",
    "seat_walk",
    "loud_apart",
    "din_most",
    "bed_near",
    "fond",
    "worn_at",
    "spent_at",
    "ripe_at",
    "fit_to_mine",
    "unwound_below",
    "lamp_want",
    "lamp_low_parts",
    "pay_want",
    "outfit_want",
    "room_want",
    "begun_want",
    "convalesce_want",
    "scrub_left",
    "sky_shy",
    "sky",
];

impl<'a> Info<'a> {
    fn of(kernel: &Kernel<'a>, intents: Option<ColumnRef<'a>>) -> Self {
        Self {
            reading: TasksReads::of(kernel),
            // Its own, and those its minds read by name (D-390).
            settings: MIND_SETTINGS
                .iter()
                .chain(colony_core::words::settings::NAMES.iter())
                .filter_map(|&key| Some((key, kernel.setting_given(key)?)))
                .collect(),
            generations: kernel.generations(),
            tick: kernel.tick(),
            seed: kernel.seed(),
            frame: kernel.frame(),
            lineage: kernel.lineage(),
            intents,
        }
    }
}

/// The columns a dwarf's mind writes as `tasks`, or, as `think`, copies
/// of them it may change and drops (D-131).
pub struct Columns<'c, 'w> {
    pub dwarves: &'c mut WriteColumn<'w>,
    pub destinations: &'c mut WriteColumn<'w>,
    pub grips: &'c mut WriteColumn<'w>,
    pub drinks: &'c mut WriteColumn<'w>,
    pub lies: &'c mut WriteColumn<'w>,
    pub thoughts_out: &'c mut WriteColumn<'w>,
    pub errands: &'c mut WriteColumn<'w>,
    /// What each would trade, when acting (D-139).
    pub barters: Option<&'c mut WriteColumn<'w>>,
    /// What the colony asks of each role's hands, when acting (D-152).
    pub callings: Option<&'c mut WriteColumn<'w>>,
    /// What each thing is asked to pour out, and how wary each walker is,
    /// when acting (D-219, D-220).
    pub pours: Option<&'c mut WriteColumn<'w>>,
    pub waries: Option<&'c mut WriteColumn<'w>>,
    /// The dead drawn to their graves, when acting (D-524).
    pub shoves: Option<&'c mut WriteColumn<'w>>,
}

//! The minds of the dwarves and the trader: what each does next (D-75, D-81).

use super::*;

/// The tasks kernel.
pub struct Tasks;

/// The tiles of the first level whose bits are set in a column of
/// chunk-shaped bits, rows from `rows` on, each with the slot it is in.
/// The cave's chunks set no bits past its edge.
pub(crate) fn bits(column: &mut WriteColumn<'_>, rows: usize) -> Vec<(u32, (i32, i32))> {
    let mut set = Vec::new();
    for (slot, words) in column.entries() {
        let [cx, cy, z] = [0, 1, 2].map(|i| words.get(i).copied().unwrap_or(0).cast_signed());
        let level = words.get(rows..).unwrap_or_default().iter().take(16);
        for (row, &bits) in level.enumerate().filter(|_| z == 0) {
            for bit in (0..16).filter(|&bit| bits >> bit & 1 == 1) {
                let x = cx.saturating_mul(SIDE).saturating_add(bit);
                let y = cy
                    .saturating_mul(SIDE)
                    .saturating_add(i32::try_from(row).unwrap_or(0));
                set.push((slot, (x, y)));
            }
        }
    }
    set
}

/// Clears the bit of `tile` in chunk-shaped bits whose rows start at
/// `rows`.
pub(crate) fn clear_bit(words: &mut [u32], rows: usize, tile: (i32, i32)) {
    let row = usize::try_from(tile.1.rem_euclid(SIDE)).unwrap_or(0);
    let bit = u32::try_from(tile.0.rem_euclid(SIDE)).unwrap_or(0);
    words
        .get_mut(rows.saturating_add(row))
        .into_iter()
        .for_each(|bits| *bits &= !(1u32 << bit));
}

/// Where the entities of `slots` are, by their Tile.
pub(crate) fn tiles_of(slots: &[u32], tiles: ColumnRef<'_>) -> Vec<(u32, (i32, i32))> {
    slots
        .iter()
        .filter_map(|&slot| {
            let tile = Tile::read(tiles.get(slot)?);
            Some((slot, (tile.x, tile.y)))
        })
        .collect()
}

/// Adds `change` to what `who` will come to feel for `whom` this tick.
pub(crate) fn warm(warming: &mut BTreeMap<(u32, u32), i32>, key: (u32, u32), change: i32) {
    let warmth = warming.entry(key).or_default();
    *warmth = warmth.saturating_add(change);
}

/// The tile a destination names.
pub(crate) fn at_of(destination: &Destination) -> (i32, i32) {
    (destination.x, destination.y)
}

/// How much a dwarf wants each thing (D-81): the drive to work of one
/// with no temper of its own, the bonus for keeping on with what it does,
/// and the cost of a tile to walk. What a coin costs it, how much it
/// cares and how tiredness weighs are its temper's (D-82).
pub(crate) const WORK: i32 = 150;
pub(crate) const INERTIA: i32 = 100;
pub(crate) const DISTANCE: i32 = 4;
/// The least water a pool tile must hold to be worth drinking from.
pub(crate) const WET: u32 = 200;
/// How much thirst and hunger weigh, in thousandths.
pub(crate) const THIRST: i32 = 1000;
pub(crate) const HUNGER: i32 = 1000;

/// How urgent a need is: the square of how empty the body is of it, in
/// thousandths of full, so a nearly empty body wants it most; weighed.
pub(crate) fn urgency(amount: u32, most: u32, weight: i32) -> i32 {
    let empty = i64::from(most.saturating_sub(amount))
        .saturating_mul(1000)
        .checked_div(i64::from(most))
        .unwrap_or(0);
    let wanted = empty
        .saturating_mul(empty)
        .saturating_mul(i64::from(weight))
        .checked_div(1_000_000)
        .unwrap_or(0);
    i32::try_from(wanted).unwrap_or(i32::MAX)
}

/// One thing a dwarf could do now: the task, where, whom it would feed
/// and what it would pay, and how much it wants to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Choice {
    pub(crate) task: u32,
    pub(crate) at: Option<(i32, i32)>,
    pub(crate) aid: u32,
    pub(crate) price: u32,
    pub(crate) score: i32,
}

impl Choice {
    /// Work, which needs no place yet.
    pub(crate) const WORK: Self = Self {
        task: MINE,
        at: None,
        aid: u32::MAX,
        price: 0,
        score: WORK,
    };

    /// Whether this is what `doing` is already doing: the same task, the
    /// same patient when feeding, the same place for anything but work.
    pub(crate) fn same(&self, doing: &Self) -> bool {
        self.task == doing.task
            && match self.task {
                MINE => true,
                FEED | CHAT => self.aid == doing.aid,
                _ => self.at == doing.at,
            }
    }
}

/// The choice a dwarf makes: the one it wants most, what it is doing
/// already counting a little more; of equals, the first.
pub(crate) fn choose(choices: &[Choice], doing: &Choice) -> Choice {
    choices
        .iter()
        .copied()
        .rev()
        .max_by_key(|choice| {
            choice
                .score
                .saturating_add(if choice.same(doing) { INERTIA } else { 0 })
        })
        .unwrap_or(Choice::WORK)
}

/// Asks nothing of a hand.
pub(crate) const IDLE: Grip = Grip {
    act: 0,
    item: Entity::NONE,
    into: Entity::NONE,
};

/// The trader's stall as `tasks` sees it this tick.
#[derive(Clone, Copy)]
pub(crate) struct Stall {
    pub(crate) tile: (i32, i32),
    pub(crate) market: Market,
    pub(crate) stock: u32,
}

antwika_abi::reads! {
    /// The components `tasks` reads.
    pub struct TasksReads {
        water: crate::Water,
        walker: crate::Walker,
        solid: crate::Solid,
        tile: crate::Tile,
        pool: crate::Pool,
        bed: crate::Bed,
        food: crate::Food,
        market: crate::Market,
        attached: crate::Attached,
        deed: crate::Deed,
        hand: crate::Hand,
        coin: crate::Coin,
        meal: crate::Meal,
        trader: crate::Trader,
        mouth: crate::Mouth,
        recall: crate::Recall,
        purse: crate::Purse,
        pick: crate::Pick,
        energy: crate::Energy,
        rest: crate::Rest,
        temper: crate::Temper,
        health: crate::Health,
        stomach: crate::Stomach,
        chatter: crate::Chatter,
        heard: crate::Heard,
        vital: crate::Vital,
    }
}

antwika_abi::writes! {
    /// The components `tasks` writes, and those it spawns with.
    pub struct TasksWrites {
        dwarf: crate::Dwarf,
        destination: crate::Destination,
        colony: crate::Colony,
        number: crate::Number,
        grip: crate::Grip,
        exertion: crate::Exertion,
        drink: crate::Drink,
        lie: crate::Lie,
        mood: crate::Mood,
        regard: crate::Regard,
        chunk: crate::Chunk,
        lode: crate::Lode,
        harm: crate::Harm,
        shove: crate::Shove,
    }
    spawns {
        food: crate::Food,
        coin: crate::Coin,
        attached: crate::Attached,
        tile: crate::Tile,
        position: crate::Position,
        energy: crate::Energy,
        grow: crate::Grow,
    }
}

impl CpuKernel for Tasks {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = TasksReads::of(kernel);
        let setting = |key, default| i32::try_from(kernel.setting(key, default)).unwrap_or(0);
        let (width, height) = (setting("width", 40), setting("height", 30));
        let TasksReads {
            water: waters,
            walker: walkers,
            solid: solids,
            tile: tiles,
            pool: pool_marks,
            bed: beds,
            food: foods,
            market: markets,
            attached,
            deed: deeds,
            hand: hands,
            coin: coins,
            meal: meals,
            trader: traders,
            mouth: mouths,
            recall: memories,
            purse: purses,
            pick: picks,
            energy: energies,
            rest: rests,
            temper: tempers,
            health: healths,
            stomach: stomachs,
            chatter: chatters,
            heard: heards,
            vital: vitals,
            ..
        } = reading;
        let generations = kernel.generations();
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let thing = |slot| entity(generations, slot);
        let links = Links::new(attached.slots, attached.values, generations);
        // Only parts that work are any use (D-90).
        let whole = |part: u32| works(&links, healths, part);
        let mouth_of = |body| {
            links
                .parts(body)
                .into_iter()
                .find(|&part| mouths.get(part).is_some() && whole(part))
        };
        let hands_of = |body| -> Vec<u32> {
            links
                .parts(body)
                .into_iter()
                .filter(|&part| hands.get(part).is_some() && whole(part))
                .collect()
        };
        // What a body has eaten and not yet digested.
        let digesting = |body| -> u32 {
            links
                .parts(body)
                .into_iter()
                .filter(|&part| stomachs.get(part).is_some())
                .filter_map(|part| energies.get(part).map(|words| Energy::read(words).amount))
                .fold(0, u32::saturating_add)
        };
        let mut grid = Grid::new(width, height);
        for (_, tile) in tiles_of(solids.slots, tiles) {
            grid.set_blocked(tile, true);
        }
        let pools = tiles_of(pool_marks.slots, tiles);
        let water_in = |slot: u32| {
            waters
                .get(slot)
                .map_or(0, |words| Water::read(words).amount)
        };
        let bed_at = tiles_of(beds.slots, tiles);
        // What each dwarf heard said lately, and whose cries for help
        // (D-92).
        let now = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        let heard: Vec<Heard> = heards
            .values
            .chunks(Heard::WORDS)
            .map(Heard::read)
            .collect();
        let called: BTreeSet<(u32, u32)> = heard
            .iter()
            .filter(|heard| heard.topic == HELP && now.wrapping_sub(heard.said) <= CALLED)
            .map(|heard| (heard.who.slot, heard.speaker.slot))
            .collect();
        // What each heard said last tick, by who heard it.
        let mut lately: BTreeMap<u32, Vec<Heard>> = BTreeMap::new();
        for one in heard
            .into_iter()
            .filter(|heard| now.wrapping_sub(heard.said) == 2)
        {
            lately.entry(one.who.slot).or_default().push(one);
        }
        // What each dwarf remembers, by who remembers it (D-78).
        let mut minds: BTreeMap<u32, Vec<Recall>> = BTreeMap::new();
        for words in memories.values.chunks(Recall::WORDS) {
            let memory = Recall::read(words);
            minds.entry(memory.who.slot).or_default().push(memory);
        }
        // The gold in purses, for the readout: the world as it is.
        let purse_gold: u64 = purses
            .slots
            .iter()
            .map(|&purse| {
                let inside = links.inside(purse);
                u64::from(count(
                    &inside
                        .into_iter()
                        .filter(|&item| coins.get(item).is_some())
                        .collect::<Vec<_>>(),
                ))
            })
            .sum();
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
        let Some(TasksWrites {
            dwarf: dwarves,
            destination: destinations,
            colony: colonies,
            number: numbers,
            grip: grips,
            exertion: exertions,
            drink: drinks,
            lie: lies,
            mood: moods,
            regard: regards,
            chunk: chunks,
            lode: lodes,
            harm: harms,
            shove: shoves,
            ..
        }) = TasksWrites::of(kernel)
        else {
            return Err(1);
        };
        // Rock and ore within the cave, on its one level, by the slot of
        // the chunk or lode each is in (D-84).
        let mut rock = bits(chunks, 4);
        let ore: Vec<(i32, i32)> = bits(lodes, 3).into_iter().map(|(_, tile)| tile).collect();
        let lode_of: BTreeMap<(i32, i32), u32> = bits(lodes, 3)
            .into_iter()
            .map(|(slot, tile)| (tile, slot))
            .collect();
        for &(_, tile) in &rock {
            grid.set_blocked(tile, true);
        }
        let Some(state) = colonies.values.get_mut(..Colony::WORDS) else {
            return Ok(());
        };
        let mut colony = Colony::read(state);
        let mut commands = Vec::new();
        let mut asked: Vec<(u32, Grip)> = Vec::new();
        // Dwarves at the stall that have paid and hold out an empty hand.
        let mut buyers: Vec<u32> = Vec::new();
        let inner = |(x, y): (i32, i32)| {
            x > 0 && y > 0 && x < width.saturating_sub(1) && y < height.saturating_sub(1)
        };
        let is = |column: ColumnRef<'_>, item: Option<u32>| {
            item.is_some_and(|item| column.get(item).is_some())
        };
        // Where every dwarf is headed, so two do not pick the same tile.
        let mut claimed: Vec<(u32, (i32, i32))> = destinations
            .slots
            .iter()
            .zip(destinations.values.chunks(Destination::WORDS))
            .map(|(&slot, words)| (slot, Destination::read(words)))
            .filter(|(_, destination)| destination.set)
            .map(|(slot, destination)| (slot, (destination.x, destination.y)))
            .collect();
        // Dwarves lying spent, where they lie, and those already being
        // fed by another.
        // The dead, and where they lie (D-95).
        let living = |slot: u32| lives(&links, healths, vitals, slot);
        let where_lies = |slot: u32| {
            let walker = Walker::read(walkers.get(slot)?);
            Some((slot, (walker.x, walker.y)))
        };
        let dead: Vec<(u32, (i32, i32))> = dwarves
            .slots
            .iter()
            .filter(|&&slot| !living(slot))
            .filter_map(|&slot| where_lies(slot))
            .collect();
        let fallen: Vec<(u32, (i32, i32))> = dwarves
            .slots
            .iter()
            .filter(|&&slot| {
                living(slot)
                    && energies
                        .get(slot)
                        .is_some_and(|words| Energy::read(words).amount == 0)
            })
            .filter_map(|&slot| where_lies(slot))
            .collect();
        // Every dwarf as it was: where, at what, working or not, and whom
        // it was feeding; and what each feels for each other (D-82).
        let others: Vec<(u32, (i32, i32), Dwarf)> = dwarves
            .slots
            .iter()
            .zip(dwarves.values.chunks(Dwarf::WORDS))
            .filter_map(|(&slot, words)| {
                let walker = Walker::read(walkers.get(slot)?);
                Some((slot, (walker.x, walker.y), Dwarf::read(words)))
            })
            .collect();
        let bonds: BTreeMap<(u32, u32), (u32, i32)> = regards
            .entries()
            .map(|(slot, words)| {
                let regard = Regard::read(words);
                ((regard.who.slot, regard.whom.slot), (slot, regard.warmth))
            })
            .collect();
        let warmth = |who: u32, whom: u32| bonds.get(&(who, whom)).map_or(0, |&(_, warmth)| warmth);
        let mut warming: BTreeMap<(u32, u32), i32> = BTreeMap::new();
        let mut aided: Vec<u32> = dwarves
            .values
            .chunks(Dwarf::WORDS)
            .map(Dwarf::read)
            .filter(|dwarf| dwarf.task == FEED)
            .map(|dwarf| dwarf.aid.slot)
            .collect();
        // What each dwarf asks of its body: to drink from, to lie down.
        let mut drinking: Vec<(u32, Entity)> = Vec::new();
        let mut lying_down: Vec<u32> = Vec::new();
        for (slot, value) in dwarves.entries() {
            let (Some(walker), Some(target_words)) = (
                walkers.get(slot).map(Walker::read),
                value_mut(destinations, slot),
            ) else {
                continue;
            };
            let mut dwarf = Dwarf::read(value);
            let mut target = Destination::read(target_words);
            let here = (walker.x, walker.y);
            // Its hands: the last does the work, the first holds the
            // purse while there are two or more. With one, the purse lies
            // on the ground within reach, and the dwarf carries it where
            // it must; with none, it holds nothing.
            let its_hands = hands_of(slot);
            // Its body's energy, water and rest, which its needs come
            // from: weak below a quarter of its energy, and with none left
            // it lies where it fell and does nothing; asleep, it does
            // nothing until it wakes.
            let Needs {
                rest,
                temper,
                spent,
                weak,
                thirsty,
                starving,
                weary,
                lonely,
            } = needs(
                slot,
                [energies, waters, rests, tempers, chatters],
                digesting(slot),
            );
            // Its mood, and what moves it this tick (D-82): hardship,
            // seeing another fallen, being fed.
            let mood = value_mut(moods, slot).map_or(0, |words| Mood::read(words).level);
            let mut feeling: i32 = 0;
            // What it heard said to it last tick: talk warms it to the
            // speaker; gossip moves it toward the speaker's feeling for
            // another, if it thinks well of the speaker.
            let fresh = |topic: u32| {
                lately
                    .get(&slot)
                    .into_iter()
                    .flatten()
                    .filter(move |heard| heard.topic == topic)
            };
            for talk in fresh(CHAT_TALK) {
                feeling = feeling.saturating_add(mind::CHATTED);
                warm(&mut warming, (slot, talk.speaker.slot), mind::WARM_CHAT);
            }
            for talk in fresh(GOSSIP) {
                feeling = feeling.saturating_add(mind::CHATTED);
                if warmth(slot, talk.speaker.slot) >= 0 {
                    let change = talk.feeling.checked_div(mind::HEARSAY).unwrap_or(0);
                    warm(&mut warming, (slot, talk.about.slot), change);
                }
            }
            if thirsty.max(starving).max(weary).max(lonely) > mind::HARD {
                feeling = feeling.saturating_add(mind::HARDSHIP);
            }
            if fallen
                .iter()
                .any(|&(other, at)| other != slot && in_sight(&grid, here, at, SIGHT))
            {
                feeling = feeling.saturating_add(mind::DISTRESS);
            }
            // Seeing one dead, it grieves, the more for a friend.
            for &(other, _) in dead
                .iter()
                .filter(|&&(other, at)| other != slot && in_sight(&grid, here, at, SIGHT))
            {
                let friend = i32::from(warmth(slot, other) >= mind::FOND);
                feeling =
                    feeling.saturating_add(mind::GRIEF.saturating_mul(friend.saturating_add(1)));
            }
            let fed = links
                .parts(slot)
                .into_iter()
                .filter(|&part| mouths.get(part).is_some())
                .any(|part| links.held_by(part).is_some());
            let feeder = others
                .iter()
                .find(|(_, _, other)| other.task == FEED && other.aid.slot == slot)
                .map(|&(other, ..)| other);
            if let Some(feeder) = feeder.filter(|_| spent && fed) {
                feeling = feeling.saturating_add(mind::FED_BY_ANOTHER);
                warm(&mut warming, (slot, feeder), mind::FED_ME);
            }
            // The dead do nothing at all.
            if spent || rest.asleep || !living(slot) {
                asked.extend(its_hands.iter().map(|&hand| (hand, IDLE)));
                dwarf.working = false;
                dwarf.write(value);
                value_mut(moods, slot).into_iter().for_each(|words| {
                    Mood {
                        level: mind::moved(mood, feeling, tick),
                    }
                    .write(words)
                });
                continue;
            }
            // Miserable, it now and then shoves one beside it, living and
            // no friend of its, which thinks the worse of it (D-95).
            let lashing = mind::look(mood) == 0
                && tick
                    .wrapping_add(u64::from(slot))
                    .is_multiple_of(LASH_EVERY);
            let victim = others.iter().find(|&&(other, at, _)| {
                lashing
                    && other != slot
                    && living(other)
                    && near(at, here)
                    && warmth(slot, other) < mind::FOND
            });
            if let Some(&(other, (x, y), _)) = victim {
                let away = (x.saturating_sub(here.0), y.saturating_sub(here.1));
                let (dx, dy) = if away == (0, 0) { (1, 0) } else { away };
                value_mut(shoves, other)
                    .into_iter()
                    .for_each(|words| Shove { dx, dy }.write(words));
                warm(&mut warming, (other, slot), mind::WRONGED);
            }
            let worker = its_hands.last().copied();
            let keeper = its_hands.first().copied().filter(|_| its_hands.len() >= 2);
            let one_handed = worker.is_some() && keeper.is_none();
            let mouth = mouth_of(slot);
            let in_hand = worker.and_then(|hand| links.held_by(hand));
            let in_mouth = mouth.and_then(|part| links.held_by(part));
            // What it remembers: its own purse and pick, and the coins
            // and mushrooms it knows of, as it last saw them. What its
            // hands and mouth hold it knows by touch.
            // What it was told by a dwarf it thinks ill of, it does not
            // believe (D-92).
            let recalled: Vec<Recall> = minds
                .remove(&slot)
                .unwrap_or_default()
                .into_iter()
                .filter(|memory| memory.told == Entity::NONE || warmth(slot, memory.told.slot) >= 0)
                .collect();
            let (my_purse, my_pick) = (own(&recalled, purses), own(&recalled, picks));
            let purse_entity = my_purse.map_or(Entity::NONE, |memory| memory.what);
            let purse = purse_entity.slot;
            let purse_kept = keeper.is_some_and(|hand| links.held_by(hand) == Some(purse));
            let purse_carried = in_hand == Some(purse);
            let purse_at = lying(my_purse);
            let purse_near = purse_at.is_some_and(|at| near(at, here));
            let purse_far = purse_at.is_some() && !purse_near;
            let known = |kind, how, by| known(&recalled, kind, how, by);
            let wallet: Vec<u32> = known(coins, INSIDE, purse_entity)
                .into_iter()
                .map(|(coin, _)| coin)
                .collect();
            let mushrooms = known(foods, LOOSE, Entity::NONE);
            let ground_coins = known(coins, LOOSE, Entity::NONE);
            // Coins it can get at now, and coins it could bring to pay.
            let open = if purse_kept || purse_near {
                wallet.clone()
            } else {
                Vec::new()
            };
            let owned = purse_kept || purse_carried || purse_at.is_some();
            let spendable = if owned { count(&wallet) } else { 0 };
            // A coin the hand put in the till last tick has been paid.
            let deed = worker
                .and_then(|hand| deeds.get(hand))
                .map_or(Deed::default(), Deed::read);
            if deed.done && deed.act == PUT && deed.into == till && is(coins, Some(deed.item.slot))
            {
                dwarf.paid = dwarf.paid.saturating_add(1);
            }
            // What its hand did last tick that pleased it: food into its
            // mouth, a coin into its purse.
            let pleased = |kind: ColumnRef<'_>, into: Entity| {
                deed.done
                    && deed.act == PUT
                    && deed.into == into
                    && kind.get(deed.item.slot).is_some()
            };
            let own_mouth = mouth_of(slot).map_or(Entity::NONE, thing);
            for (kind, into, joy) in [
                (meals, own_mouth, mind::ATE_MEAL),
                (foods, own_mouth, mind::ATE_MUSHROOM),
                (coins, purse_entity, mind::FOUND_GOLD),
            ] {
                if pleased(kind, into) {
                    feeling = feeling.saturating_add(joy);
                }
            }
            let edible = |item: Option<u32>| {
                item.filter(|&item| is(meals, Some(item)) || is(foods, Some(item)))
            };
            let (food_in_hand, eating) = (edible(in_hand), edible(in_mouth));
            // A meal handed over settles what was paid for it.
            if (is(meals, food_in_hand) || is(meals, eating)) && dwarf.price > 0 {
                dwarf.paid = dwarf.paid.saturating_sub(dwarf.price);
                dwarf.price = 0;
            }
            let can_buy = stall
                .filter(|stall| {
                    stall.stock > 0 && worker.is_some() && spendable >= stall.market.price
                })
                .map(|stall| (stall.tile, stall.market.price));
            let stop = |dwarf: &mut Dwarf, target: &mut Destination, task: u32| {
                *dwarf = Dwarf {
                    task,
                    progress: 0,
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
            let has_food =
                in_hand.is_some_and(|item| is(foods, Some(item)) || is(meals, Some(item)));
            let away = |at: (i32, i32)| {
                i32::try_from(at.0.abs_diff(here.0).max(at.1.abs_diff(here.1)))
                    .unwrap_or(i32::MAX)
                    .saturating_mul(DISTANCE)
            };
            let open_to_me = |tile: (i32, i32)| {
                !claimed
                    .iter()
                    .any(|&(other, claim)| other != slot && claim == tile)
            };
            // A mushroom it can see is grown: at least half full.
            let ripe = |mushroom: u32| {
                energies
                    .get(mushroom)
                    .map(Energy::read)
                    .is_some_and(|energy| energy.amount.saturating_mul(2) >= energy.most)
            };
            let eats = mouth.is_some() && worker.is_some();
            // A fallen dwarf it cannot see it may have heard cry out.
            let heard_of = |other: u32| called.contains(&(slot, other));
            let feeds = worker.is_some() && (has_food || !mushrooms.is_empty());
            // Company: the dwarf it thinks most warmly of, nearest first,
            // and not one it thinks ill of (D-92).
            let friend = others
                .iter()
                .filter(|&&(other, _, _)| {
                    other != slot
                        && warmth(slot, other) >= 0
                        && !fallen.iter().any(|&(down, _)| down == other)
                })
                .max_by_key(|&&(other, at, _)| {
                    (warmth(slot, other), std::cmp::Reverse(away(at)), other)
                });
            let weighing = Weighing {
                here,
                work: mind::bent(temper.work, mood),
                thirsty,
                starving,
                weary,
                lonely,
                // Drinking takes a mouth, and a pool tile nearly dry is not
                // worth going to.
                pools: pools
                    .iter()
                    .filter(|&&(pool, _)| mouth.is_some() && water_in(pool) >= WET)
                    .map(|&(_, at)| at)
                    .collect(),
                meal: can_buy.filter(|_| eats).map(|(at, cost)| {
                    let paying = i32::try_from(cost)
                        .unwrap_or(i32::MAX)
                        .saturating_mul(i32::try_from(temper.thrift).unwrap_or(0));
                    (at, cost, paying)
                }),
                mushrooms: mushrooms
                    .iter()
                    .filter(|&&(mushroom, at)| eats && ripe(mushroom) && open_to_me(at))
                    .map(|&(_, at)| at)
                    .collect(),
                beds: bed_at
                    .iter()
                    .filter(|(_, at)| open_to_me(*at))
                    .map(|&(_, at)| at)
                    .collect(),
                patients: fallen
                    .iter()
                    .filter(|&&(other, at)| {
                        feeds
                            && other != slot
                            && (dwarf.aid.slot == other || !aided.contains(&other))
                            && (in_sight(&grid, here, at, SIGHT) || heard_of(other))
                    })
                    // Care, bent by mood, and warmer for a friend.
                    .map(|&(other, at)| {
                        let care = mind::bent(temper.care, mood)
                            .saturating_add(warmth(slot, other).checked_div(2).unwrap_or(0));
                        (other, at, care)
                    })
                    .collect(),
                friend: friend
                    .filter(|_| mouth.is_some())
                    .map(|&(other, at, _)| (other, at)),
            };
            let choices = weighing.choices();
            let doing = Choice {
                task: dwarf.task,
                at: target.set.then(|| at_of(&target)),
                aid: dwarf.aid.slot,
                price: dwarf.price,
                score: 0,
            };
            let woke = dwarf.task == SLEEP && rest.amount >= rest.most;
            let busy = eating.is_some()
                || (dwarf.task == EAT && (dwarf.paid > 0 || food_in_hand.is_some()));
            let chosen = choose(&choices, &doing);
            if !busy && !chosen.same(&doing) {
                stop(&mut dwarf, &mut target, chosen.task);
                if let Some((x, y)) = chosen.at.filter(|_| chosen.task != MINE) {
                    target = Destination::to(x, y);
                }
                (dwarf.paid, dwarf.price) = (0, chosen.price);
                if chosen.task == FEED {
                    dwarf.aid = thing(chosen.aid);
                    aided.push(chosen.aid);
                }
                if chosen.task == CHAT {
                    dwarf.aid = thing(chosen.aid);
                }
            }
            // Talking: it follows its friend, and stops beside it.
            let friend_at = others
                .iter()
                .find(|&&(other, _, _)| dwarf.task == CHAT && thing(other) == dwarf.aid)
                .map(|&(_, at, _)| at);
            if let Some((x, y)) = friend_at {
                target = Destination::to(x, y);
                target.set = !near((x, y), here);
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
            if dwarf.task == FEED {
                match (patient_at.filter(|_| !fed), has_food, nearest_mushroom) {
                    (Some((x, y)), true, _) | (Some(_), false, Some((_, (x, y)))) => {
                        target = Destination::to(x, y);
                    }
                    _ => stop(&mut dwarf, &mut target, MINE),
                }
            }
            let buying = dwarf.task == EAT && dwarf.price > 0;
            let pick = my_pick.map_or(u32::MAX, |memory| memory.what.slot);
            let pick_at = lying(my_pick);
            let pick_near = pick_at.is_some_and(|at| near(at, here));
            let pick_far = pick_at.is_some() && !pick_near;
            // Where a one-handed miner keeps its purse: by its pick.
            let purse_by_pick = purse_at.zip(pick_at).is_some_and(|(a, b)| near(a, b));
            let near_coins: Vec<u32> = ground_coins
                .iter()
                .filter(|(_, at)| near(*at, here))
                .map(|&(coin, _)| coin)
                .collect();
            let gathering = dwarf.task == MINE
                && (purse_kept || purse_near)
                && worker.is_some()
                && (!near_coins.is_empty() || is(coins, in_hand));
            // A miner that has lost its pick or its purse looks for it
            // round where it last saw it: somewhere open there, picked
            // anew each time it gets there.
            let held = |item: u32| in_hand == Some(item) || purse_kept && item == purse;
            let missing = [(my_pick, pick), (my_purse, purse)]
                .into_iter()
                .find_map(|(memory, item)| lost_at(memory).filter(|_| !held(item)));
            let search = missing
                .filter(|_| dwarf.task == MINE && worker.is_some())
                .map(|last| {
                    let looking =
                        target.set && near(last, at_of(&target)) && here != at_of(&target);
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
                });
            // What it must fetch first: a one-handed dwarf its purse, to
            // keep by it or to pay with, then a miner its pick.
            let fetch = if dwarf.task == FEED {
                None
            } else if search.is_some() {
                search
            } else if one_handed && purse_far && (buying || dwarf.task == MINE) {
                purse_at
            } else if dwarf.task == MINE && !gathering && in_hand != Some(pick) && pick_far {
                pick_at
            } else {
                None
            };
            if let Some((x, y)) = fetch {
                target = Destination::to(x, y);
                dwarf.progress = 0;
            }
            let at = (target.x, target.y);
            let taken = |tile: (i32, i32)| {
                claimed
                    .iter()
                    .any(|&(other, claim)| other != slot && claim == tile)
            };
            // Work picks its own place: the nearest free rock, if the
            // one it had is gone or it has none yet.
            let gone =
                fetch.is_none() && dwarf.task == MINE && !rock.iter().any(|(_, tile)| *tile == at);
            if gone {
                // The nearest free rock it can mine, of those `worth` it.
                let dig = |worth: &dyn Fn((i32, i32)) -> bool| {
                    let fits = |tile: (i32, i32), stand| {
                        worth(tile) && inner(tile) && beside(tile, stand) && !taken(tile)
                    };
                    grid.route(here, |stand| {
                        rock.iter().any(|(_, tile)| fits(*tile, stand))
                    })
                    .and_then(|(_, stand)| {
                        rock.iter()
                            .map(|(_, tile)| *tile)
                            .find(|tile| fits(*tile, stand))
                    })
                };
                // Ore it can reach first, then any rock.
                let found = dig(&|tile| ore.contains(&tile)).or_else(|| dig(&|_| true));
                target = found.map_or(Destination::default(), |(x, y)| Destination::to(x, y));
                dwarf.progress = 0;
            }
            let at = (target.x, target.y);
            let at_stall = target.set && stall.is_some_and(|stall| stall.tile == at);
            let arrived = target.set && reached(&grid, here, at);
            let put = |item: u32, into: Entity| Grip {
                act: PUT,
                item: thing(item),
                into,
            };
            let take = |item: u32| Grip {
                act: TAKE,
                item: thing(item),
                into: Entity::NONE,
            };
            let down = |item: u32| put(item, Entity::NONE);
            let paying = dwarf.task == EAT && at_stall && arrived;
            // What the working hand does next.
            let mut work = IDLE;
            if dwarf.task == FEED {
                // Into the patient's mouth when beside it; otherwise the
                // mushroom it stands on taken up, anything else put down.
                let beside_patient = patient_at.is_some_and(|at| near(at, here));
                work = match (in_hand, patient_mouth) {
                    (Some(food), Some(part)) if has_food && beside_patient => {
                        put(food, thing(part))
                    }
                    (Some(_), _) if has_food => IDLE,
                    (Some(other), _) => down(other),
                    (None, _) => mushrooms
                        .iter()
                        .find(|(_, tile)| *tile == here)
                        .map_or(IDLE, |&(mushroom, _)| take(mushroom)),
                };
            } else if let Some(food) = food_in_hand {
                // Into the mouth, once it is empty.
                work = mouth
                    .filter(|_| in_mouth.is_none())
                    .map_or(IDLE, |part| put(food, thing(part)));
            } else if eating.is_some() {
                // Eating what is in its mouth.
            } else if paying && dwarf.paid < dwarf.price {
                // Coin by coin from the purse into the till, anything
                // else, the purse it carried too, put down first.
                work = match in_hand {
                    Some(coin) if is(coins, Some(coin)) => put(coin, till),
                    Some(other) => down(other),
                    None => open.first().map_or(IDLE, |&coin| take(coin)),
                };
            } else if paying {
                // Paid: an empty hand held out for the meal.
                work = in_hand.map_or(IDLE, down);
                buyers.extend(worker.filter(|_| in_hand.is_none()));
            } else if buying && one_handed && purse_near {
                // The purse in hand, to carry to the stall.
                work = in_hand.map_or(take(purse), down);
            } else if dwarf.task == EAT && arrived {
                let mushroom = mushrooms.iter().find(|(_, tile)| *tile == at);
                work = match in_hand {
                    Some(other) => down(other),
                    None => mushroom.map_or(IDLE, |&(mushroom, _)| take(mushroom)),
                };
            } else if gathering {
                work = match in_hand {
                    Some(coin) if is(coins, Some(coin)) => put(coin, purse_entity),
                    Some(other) => down(other),
                    None => near_coins.first().map_or(IDLE, |&coin| take(coin)),
                };
            } else if dwarf.task == MINE {
                // The pick in hand; a one-handed dwarf first brings its
                // purse to where the pick is and sets it down there.
                work = match in_hand {
                    Some(held) if held == purse && pick_far => IDLE,
                    Some(held) if held == purse => down(purse),
                    Some(_) if one_handed && purse_far => in_hand.map_or(IDLE, down),
                    Some(_) => in_hand.filter(|&held| held != pick).map_or(IDLE, down),
                    None if one_handed && purse_near && !purse_by_pick => take(purse),
                    None if pick_near && !(one_handed && purse_far) => take(pick),
                    None => IDLE,
                };
            }
            worker.into_iter().for_each(|hand| asked.push((hand, work)));
            // The other hand keeps hold of the purse, taking it up again
            // if it lies within reach.
            if let Some(hand) = keeper {
                let grab = links.held_by(hand).is_none() && purse_near;
                asked.push((hand, if grab { take(purse) } else { IDLE }));
            }
            // At the pool it drinks; in bed it lies down to sleep.
            if dwarf.task == DRINK && arrived {
                feeling = feeling.saturating_add(mind::DRINKING);
                let pool = pools.iter().find(|(_, tile)| *tile == at);
                drinking.extend(pool.map(|&(pool, _)| (slot, thing(pool))));
            }
            if dwarf.task == SLEEP && arrived {
                lying_down.push(slot);
            }
            dwarf.working = match dwarf.task {
                EAT => eating.is_some(),
                CHAT => friend_at.is_some_and(|at| near(at, here)),
                MINE => arrived && in_hand == Some(pick) && !gathering && fetch.is_none(),
                _ => arrived,
            };
            // Weak, it works at half pace; digging is exertion.
            if dwarf.working && (!weak || tick.is_multiple_of(2)) {
                dwarf.progress = dwarf.progress.saturating_add(1);
            }
            if dwarf.working && dwarf.task == MINE {
                value_mut(exertions, slot)
                    .into_iter()
                    .for_each(|words| Exertion { amount: DIG_WORK }.write(words));
                // Now and then the pick slips, and cuts the hand (D-95).
                let slipped = random_u32(seed, tick, slot, 3).is_multiple_of(ACCIDENT);
                worker
                    .filter(|_| slipped)
                    .and_then(|hand| value_mut(harms, hand))
                    .into_iter()
                    .for_each(|words| Harm { amount: CUT }.write(words));
            }
            match dwarf.task {
                MINE if dwarf.progress >= DIG => {
                    for (chunk, tile) in rock.extract_if(.., |(_, tile)| *tile == at) {
                        value_mut(chunks, chunk).into_iter().for_each(|words| {
                            set_rock(words, (tile.0, tile.1, 0), false);
                        });
                        lode_of
                            .get(&tile)
                            .and_then(|&lode| value_mut(lodes, lode))
                            .into_iter()
                            .for_each(|words| clear_bit(words, 3, tile));
                        // What turns up is the tile's own luck.
                        let mined =
                            u32::try_from(tile.1.saturating_mul(width).saturating_add(tile.0))
                                .unwrap_or(0);
                        colony.mined = colony.mined.saturating_add(1);
                        // A thing lying on the mined tile, with `more`.
                        let lying = |kind, words, more: &[(u32, Vec<u32>)]| {
                            let parts = vec![
                                (kind, words),
                                (SPAWN_ATTACHED, Attached::default().to_words()),
                                (SPAWN_TILE, Tile::at(tile.0, tile.1).to_words()),
                                (SPAWN_POSITION, Position::at(tile.0, tile.1).to_words()),
                            ];
                            PluginCommand::Spawn([parts, more.to_vec()].concat())
                        };
                        if ore.contains(&tile) {
                            colony.gold = colony.gold.saturating_add(ORE_GOLD);
                            commands.extend(
                                (0..ORE_GOLD)
                                    .map(|mark| lying(SPAWN_COIN, Coin { mark }.to_words(), &[])),
                            );
                        }
                        if random_u32(seed, tick, mined, 0).is_multiple_of(MUSHROOM_ODDS) {
                            // A mushroom starts empty and grows.
                            let empty = Energy {
                                amount: 0,
                                most: MUSHROOM_ENERGY,
                            };
                            commands.push(lying(
                                SPAWN_FOOD,
                                Vec::new(),
                                &[
                                    (SPAWN_ENERGY, empty.to_words()),
                                    (
                                        SPAWN_GROW,
                                        Grow {
                                            rate: MUSHROOM_GROWTH,
                                        }
                                        .to_words(),
                                    ),
                                ],
                            ));
                        }
                    }
                    stop(&mut dwarf, &mut target, MINE);
                }
                _ => {}
            }
            claimed.retain(|(other, _)| *other != slot);
            if target.set {
                claimed.push((slot, (target.x, target.y)));
            }
            // Woken rested in its bed, or missing its things.
            if woke {
                feeling = feeling.saturating_add(mind::WOKE_RESTED);
            }
            if missing.is_some() {
                feeling = feeling.saturating_add(mind::LOSS);
            }
            // Working beside another, it warms to it.
            if dwarf.working && dwarf.task == MINE {
                for &(other, at, them) in &others {
                    if other != slot && them.working && them.task == MINE && near(at, here) {
                        warm(&mut warming, (slot, other), mind::WORKED_BESIDE);
                    }
                }
            }
            value_mut(moods, slot).into_iter().for_each(|words| {
                Mood {
                    level: mind::moved(mood, feeling, tick),
                }
                .write(words)
            });
            dwarf.write(value);
            target.write(target_words);
        }
        // The trader serves the first dwarf that has paid: takes a meal
        // from the larder, then hands it over.
        let larder = stall.map_or(Entity::NONE, |stall| stall.market.larder);
        for (trader, hand) in traders
            .slots
            .iter()
            .filter_map(|&trader| Some((trader, hands_of(trader).first().copied()?)))
        {
            // The meals it has seen in its larder.
            let stocked: Vec<u32> = minds
                .get(&trader)
                .into_iter()
                .flatten()
                .filter(|memory| memory.how == INSIDE && memory.by == larder && !memory.gone)
                .map(|memory| memory.what.slot)
                .collect();
            let held = links
                .held_by(hand)
                .map(|item| (item, meals.get(item).is_some()));
            asked.push((
                hand,
                serving(
                    held,
                    buyers.first().copied(),
                    stocked.first().copied(),
                    thing,
                ),
            ));
        }
        // What each now feels for each other: warmer or colder, or, for a
        // first time, a new regard.
        commands.extend(feel(&warming, &bonds, regards, thing));
        for (slot, value) in drinks.entries() {
            let from = drinking
                .iter()
                .find(|(drinker, _)| *drinker == slot)
                .map_or(Entity::NONE, |&(_, from)| from);
            Drink { from }.write(value);
        }
        for (slot, value) in lies.entries() {
            Lie {
                down: lying_down.contains(&slot),
            }
            .write(value);
        }
        for (hand, value) in grips.entries() {
            let grip = asked
                .iter()
                .find(|(asked, _)| *asked == hand)
                .map_or(IDLE, |(_, grip)| *grip);
            grip.write(value);
        }
        colony.write(state);
        let shown = [
            u64::from(colony.mined),
            purse_gold,
            u64::from(stall.map_or(0, |stall| stall.market.price)),
            u64::from(stall.map_or(0, |stall| stall.stock)),
        ];
        for (_, value) in numbers.entries() {
            let mut number = Number::read(value);
            (number.low, number.high) = split(
                shown
                    .get(usize::try_from(number.source).unwrap_or(usize::MAX))
                    .copied()
                    .unwrap_or(0),
            );
            number.write(value);
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

/// A dwarf's body and temper, and how much each need weighs on it.
pub(crate) struct Needs {
    pub(crate) rest: Rest,
    pub(crate) temper: Temper,
    /// No energy left: it lies where it fell.
    pub(crate) spent: bool,
    /// Under a quarter of its energy: it works at half pace.
    pub(crate) weak: bool,
    pub(crate) thirsty: i32,
    pub(crate) starving: i32,
    pub(crate) weary: i32,
    pub(crate) lonely: i32,
}

/// The needs of the dwarf `slot`, from its Energy, Water, Rest, Temper
/// and Chatter, with what it has eaten and not yet digested counted as
/// eaten (D-90).
pub(crate) fn needs(
    slot: u32,
    [energies, waters, rests, tempers, chatters]: [ColumnRef<'_>; 5],
    digesting: u32,
) -> Needs {
    let energy = energies
        .get(slot)
        .map_or(Energy { amount: 1, most: 1 }, Energy::read);
    let water = waters
        .get(slot)
        .map_or(Water { amount: 1, most: 1 }, Water::read);
    let rest = rests.get(slot).map_or(
        Rest {
            amount: 1,
            most: 1,
            asleep: false,
        },
        Rest::read,
    );
    let temper = tempers.get(slot).map_or(mind::EVEN, Temper::read);
    // Lonely, it wants company (D-92).
    let company = chatters.get(slot).map_or(
        Chatter {
            company: 1,
            most: 1,
            ..Chatter::default()
        },
        Chatter::read,
    );
    Needs {
        spent: energy.amount == 0,
        weak: energy.amount.saturating_mul(4) < energy.most,
        thirsty: urgency(water.amount, water.most, THIRST),
        starving: urgency(
            energy.amount.saturating_add(digesting).min(energy.most),
            energy.most,
            HUNGER,
        ),
        weary: urgency(
            rest.amount,
            rest.most,
            i32::try_from(temper.sloth).unwrap_or(0),
        ),
        lonely: urgency(company.company, company.most, mind::SOCIAL),
        rest,
        temper,
    }
}

/// The memory of a thing of its own of the kind `kind`.
pub(crate) fn own(recalled: &[Recall], kind: ColumnRef<'_>) -> Option<Recall> {
    recalled
        .iter()
        .find(|memory| memory.mine && kind.get(memory.what.slot).is_some())
        .copied()
}

/// Where a remembered thing lies loose, if it is still there.
pub(crate) fn lying(memory: Option<Recall>) -> Option<(i32, i32)> {
    memory
        .filter(|memory| memory.how == LOOSE && !memory.gone)
        .map(|memory| (memory.x, memory.y))
}

/// Where it last saw a thing of its own it has since lost.
pub(crate) fn lost_at(memory: Option<Recall>) -> Option<(i32, i32)> {
    memory
        .filter(|memory| memory.gone)
        .map(|memory| (memory.x, memory.y))
}

/// Things of the kind `kind` it remembers attached `how` to `by`, and
/// where.
pub(crate) fn known(
    recalled: &[Recall],
    kind: ColumnRef<'_>,
    how: u32,
    by: Entity,
) -> Vec<(u32, (i32, i32))> {
    recalled
        .iter()
        .filter(|memory| {
            !memory.gone
                && memory.how == how
                && memory.by == by
                && kind.get(memory.what.slot).is_some()
        })
        .map(|memory| (memory.what.slot, (memory.x, memory.y)))
        .collect()
}

/// What the trader's hand does: hands a meal it holds to the first buyer,
/// or, with none in hand, takes one it knows of from the larder.
pub(crate) fn serving(
    held: Option<(u32, bool)>,
    buyer: Option<u32>,
    stocked: Option<u32>,
    thing: impl Fn(u32) -> Entity,
) -> Grip {
    match (held, buyer) {
        (Some((meal, true)), Some(buyer)) => Grip {
            act: PUT,
            item: thing(meal),
            into: thing(buyer),
        },
        (None, Some(_)) => stocked.map_or(IDLE, |meal| Grip {
            act: TAKE,
            item: thing(meal),
            into: Entity::NONE,
        }),
        _ => IDLE,
    }
}

/// What each now feels for each other: an old regard warmer or colder,
/// written in place, or, for a first time, a new one spawned.
pub(crate) fn feel(
    warming: &BTreeMap<(u32, u32), i32>,
    bonds: &BTreeMap<(u32, u32), (u32, i32)>,
    regards: &mut WriteColumn<'_>,
    thing: impl Fn(u32) -> Entity,
) -> Vec<PluginCommand> {
    let mut commands = Vec::new();
    for (&(who, whom), &change) in warming {
        match bonds.get(&(who, whom)) {
            Some(&(slot, held)) => value_mut(regards, slot).into_iter().for_each(|words| {
                let mut regard = Regard::read(words);
                regard.warmth = mind::warmed(held, change);
                regard.write(words);
            }),
            None => commands.push(PluginCommand::Spawn(vec![(
                WRITE_REGARD,
                Regard {
                    who: thing(who),
                    whom: thing(whom),
                    warmth: mind::warmed(0, change),
                }
                .to_words(),
            )])),
        }
    }
    commands
}

/// What a dwarf could do now, gathered for weighing (D-81).
pub(crate) struct Weighing {
    /// Where it is.
    pub(crate) here: (i32, i32),
    /// Its drive to work, bent by its mood.
    pub(crate) work: i32,
    pub(crate) thirsty: i32,
    pub(crate) starving: i32,
    pub(crate) weary: i32,
    pub(crate) lonely: i32,
    /// Pool tiles it could drink at.
    pub(crate) pools: Vec<(i32, i32)>,
    /// A meal it could buy: where, its price, and what paying weighs.
    pub(crate) meal: Option<((i32, i32), u32, i32)>,
    /// Ripe mushrooms it could eat.
    pub(crate) mushrooms: Vec<(i32, i32)>,
    /// Beds it could sleep in.
    pub(crate) beds: Vec<(i32, i32)>,
    /// Fallen dwarves it could feed, where, and how much it cares to.
    pub(crate) patients: Vec<(u32, (i32, i32), i32)>,
    /// The friend it could seek out, and where.
    pub(crate) friend: Option<(u32, (i32, i32))>,
}

impl Weighing {
    /// Each thing it could do, scored: a need by how empty its body is of
    /// it, less how far it must go and what it must pay; work by a steady
    /// drive; feeding by care; company by loneliness.
    pub(crate) fn choices(&self) -> Vec<Choice> {
        let away = |at: (i32, i32)| {
            i32::try_from(at.0.abs_diff(self.here.0).max(at.1.abs_diff(self.here.1)))
                .unwrap_or(i32::MAX)
                .saturating_mul(DISTANCE)
        };
        let option = |task, at: (i32, i32), score: i32| Choice {
            task,
            at: Some(at),
            aid: u32::MAX,
            price: 0,
            score: score.saturating_sub(away(at)),
        };
        let mut choices = vec![Choice {
            score: self.work,
            ..Choice::WORK
        }];
        choices.extend(self.pools.iter().map(|&at| option(DRINK, at, self.thirsty)));
        choices.extend(self.meal.map(|(at, cost, paying)| Choice {
            price: cost,
            ..option(EAT, at, self.starving.saturating_sub(paying))
        }));
        choices.extend(
            self.mushrooms
                .iter()
                .map(|&at| option(EAT, at, self.starving)),
        );
        choices.extend(self.beds.iter().map(|&at| option(SLEEP, at, self.weary)));
        choices.extend(self.patients.iter().map(|&(other, at, care)| Choice {
            aid: other,
            ..option(FEED, at, care)
        }));
        choices.extend(self.friend.map(|(other, at)| Choice {
            aid: other,
            ..option(CHAT, at, self.lonely)
        }));
        choices
    }
}

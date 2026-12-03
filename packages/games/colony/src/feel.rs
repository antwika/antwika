//! Feelings (D-82, D-100): how each dwarf's mood moves, what it comes to
//! feel for the others, and the shoves of the miserable (D-95). `tasks`
//! decides what each does from the mood and regard `feel` left the tick
//! before; `feel` takes what each saw, heard, was given and did.

use super::*;

/// The ticks within which what goes on, grief, a loss, being fed, is
/// noted only once (D-102).
const NOTED_AGAIN: u32 = 3600;

/// The feel kernel. Settings: the cave's `width` and `height`, which
/// sight stays within; how much each event moves a mood or a regard,
/// each named for its field of [`mind::Feelings`] (D-103); `lash_every`,
/// how often the miserable may shove; `fade`, the ticks a regard takes
/// to cool or warm a point back toward nothing, and `regards`, the most
/// a dwarf holds, each unlimited at 0 (D-101).
pub struct Feel;

antwika_abi::reads! {
    /// The components `feel` reads.
    pub struct FeelReads {
        dwarf: crate::Dwarf,
        walker: crate::Walker,
        solid: crate::Solid,
        tile: crate::Tile,
        chunk: crate::Chunk,
        energy: crate::Energy,
        water: crate::Water,
        rest: crate::Rest,
        temper: crate::Temper,
        chatter: crate::Chatter,
        stomach: crate::Stomach,
        attached: crate::Attached,
        mouth: crate::Mouth,
        hand: crate::Hand,
        health: crate::Health,
        vital: crate::Vital,
        heard: crate::Heard,
        deed: crate::Deed,
        meal: crate::Meal,
        food: crate::Food,
        coin: crate::Coin,
        recall: crate::Recall,
        purse: crate::Purse,
        pick: crate::Pick,
        note: crate::Note,
    }
}

antwika_abi::writes! {
    /// The components `feel` writes.
    pub struct FeelWrites {
        mood: crate::Mood,
        regard: crate::Regard,
        shove: crate::Shove,
    }
    spawns {
        note: crate::Note,
    }
}

impl CpuKernel for Feel {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = FeelReads::of(kernel);
        let setting = |key, default| i32::try_from(kernel.setting(key, default)).unwrap_or(0);
        let (width, height) = (setting("width", 40), setting("height", 30));
        let felt = mind::Feelings::of(|key, default| kernel.setting(key, default));
        let urges = Urges::of(|key, default| kernel.setting(key, default));
        let lash_every =
            u64::try_from(kernel.setting("lash_every", i64::try_from(LASH_EVERY).unwrap_or(0)))
                .unwrap_or(LASH_EVERY)
                .max(1);
        let keeping = Keeping {
            fade: u64::try_from(kernel.setting("fade", 0)).unwrap_or(0),
            most: usize::try_from(kernel.setting("regards", 0)).unwrap_or(0),
            tick: kernel.tick(),
        };
        let FeelReads {
            dwarf: dwarves,
            walker: walkers,
            solid: solids,
            tile: tiles,
            chunk: chunks,
            energy: energies,
            water: waters,
            rest: rests,
            temper: tempers,
            chatter: chatters,
            stomach: stomachs,
            attached,
            mouth: mouths,
            hand: hands,
            health: healths,
            vital: vitals,
            heard: heards,
            deed: deeds,
            meal: meals,
            food: foods,
            coin: coins,
            recall: memories,
            purse: purses,
            pick: picks,
            note: notes,
            ..
        } = reading;
        let generations = kernel.generations();
        let tick = kernel.tick();
        let thing = |slot| entity(generations, slot);
        let links = Links::shared(kernel.frame(), attached, generations);
        let whole = |part: u32| works(&links, healths, part);
        let hands_of = |body| -> Vec<u32> {
            links
                .parts(body)
                .into_iter()
                .filter(|&part| hands.get(part).is_some() && whole(part))
                .collect()
        };
        let mouth_of = |body| {
            links
                .parts(body)
                .into_iter()
                .find(|&part| mouths.get(part).is_some() && whole(part))
        };
        let digesting = |body| -> u32 {
            links
                .parts(body)
                .into_iter()
                .filter(|&part| stomachs.get(part).is_some())
                .filter_map(|part| energies.get(part).map(|words| Energy::read(words).amount))
                .fold(0, u32::saturating_add)
        };
        // What it can see across: the cave round solid things and rock.
        let mut grid = Grid::new(width, height);
        for (_, tile) in tiles_of(solids.slots, tiles) {
            grid.set_blocked(tile, true);
        }
        for (_, tile) in bits_of(entries(chunks), 4) {
            grid.set_blocked(tile, true);
        }
        // What each heard said last tick, by who heard it (D-92).
        let now = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        let mut lately: BTreeMap<u32, Vec<Heard>> = BTreeMap::new();
        for one in heards
            .values
            .chunks(Heard::WORDS)
            .map(Heard::read)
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
        // The dead, the fallen, and every dwarf as it is.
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
        let others: Vec<(u32, (i32, i32), Dwarf)> = dwarves
            .slots
            .iter()
            .zip(dwarves.values.chunks(Dwarf::WORDS))
            .filter_map(|(&slot, words)| {
                let walker = Walker::read(walkers.get(slot)?);
                Some((slot, (walker.x, walker.y), Dwarf::read(words)))
            })
            .collect();
        let Some(FeelWrites {
            mood: moods,
            regard: regards,
            shove: shoves,
            ..
        }) = FeelWrites::of(kernel)
        else {
            return Err(1);
        };
        let bonds: BTreeMap<(u32, u32), (u32, i32)> = regards
            .entries()
            .map(|(slot, words)| {
                let regard = Regard::read(words);
                ((regard.who.slot, regard.whom.slot), (slot, regard.warmth))
            })
            .collect();
        let warmth = |who: u32, whom: u32| bonds.get(&(who, whom)).map_or(0, |&(_, warmth)| warmth);
        let mut warming: BTreeMap<(u32, u32), i32> = BTreeMap::new();
        // What happened to each, noted once while it goes on (D-102).
        let when = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        let mut noted: Vec<Note> = Vec::new();
        let news = |who: u32, what, other: Entity| {
            Some(note(thing(who), what, other, when, 0))
                .filter(|written| !known(notes, written, NOTED_AGAIN))
        };
        for &(slot, here, dwarf) in &others {
            let Needs {
                rest,
                spent,
                thirsty,
                starving,
                weary,
                lonely,
                ..
            } = needs(
                slot,
                [energies, waters, rests, tempers, chatters],
                digesting(slot),
                urges,
            );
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
                feeling = feeling.saturating_add(felt.chatted);
                warm(&mut warming, (slot, talk.speaker.slot), felt.warm_chat);
            }
            for talk in fresh(GOSSIP) {
                feeling = feeling.saturating_add(felt.chatted);
                if warmth(slot, talk.speaker.slot) >= 0 {
                    let change = talk.feeling.checked_div(felt.hearsay).unwrap_or(0);
                    warm(&mut warming, (slot, talk.about.slot), change);
                }
            }
            if thirsty.max(starving).max(weary).max(lonely) > felt.hard {
                feeling = feeling.saturating_add(felt.hardship);
            }
            let sees = |at: (i32, i32)| in_sight(&grid, here, at, SIGHT);
            if fallen.iter().any(|&(other, at)| other != slot && sees(at)) {
                feeling = feeling.saturating_add(felt.distress);
            }
            // Seeing one dead, it grieves, the more for a friend.
            for &(other, _) in dead
                .iter()
                .filter(|&&(other, at)| other != slot && sees(at))
            {
                noted.extend(news(slot, chronicle::GRIEVED, thing(other)));
                let friend = i32::from(warmth(slot, other) >= mind::FOND);
                feeling =
                    feeling.saturating_add(felt.grief.saturating_mul(friend.saturating_add(1)));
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
                noted.extend(news(slot, chronicle::FED, thing(feeder)));
                feeling = feeling.saturating_add(felt.fed_by_another);
                warm(&mut warming, (slot, feeder), felt.fed_me);
            }
            let moved = |feeling| Mood {
                level: mind::moved(mood, feeling, tick),
            };
            // The spent, the sleeping and the dead feel only that.
            if spent || rest.asleep || !living(slot) {
                value_mut(moods, slot)
                    .into_iter()
                    .for_each(|words| moved(feeling).write(words));
                continue;
            }
            // Miserable, it now and then shoves one beside it, living and
            // no friend of its, which thinks the worse of it (D-95).
            let lashing = mind::look(mood) == 0
                && tick
                    .wrapping_add(u64::from(slot))
                    .is_multiple_of(lash_every);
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
                warm(&mut warming, (other, slot), felt.wronged);
                noted.push(note(thing(other), chronicle::SHOVED, thing(slot), when, 0));
            }
            // Its own purse and pick, as it remembers them, believing
            // nothing told it by one it thinks ill of (D-92).
            let recalled: Vec<Recall> = minds
                .remove(&slot)
                .unwrap_or_default()
                .into_iter()
                .filter(|memory| memory.told == Entity::NONE || warmth(slot, memory.told.slot) >= 0)
                .collect();
            let (my_purse, my_pick) = (own(&recalled, purses), own(&recalled, picks));
            let purse_entity = my_purse.map_or(Entity::NONE, |memory| memory.what);
            let its_hands = hands_of(slot);
            let worker = its_hands.last().copied();
            let keeper = its_hands.first().copied().filter(|_| its_hands.len() >= 2);
            let in_hand = worker.and_then(|hand| links.held_by(hand));
            let purse_kept =
                keeper.is_some_and(|hand| links.held_by(hand) == Some(purse_entity.slot));
            // What its hand did last tick that pleased it: food into its
            // mouth, a coin into its purse.
            let deed = worker
                .and_then(|hand| deeds.get(hand))
                .map_or(Deed::default(), Deed::read);
            let own_mouth = mouth_of(slot).map_or(Entity::NONE, thing);
            for (kind, into, joy) in [
                (meals, own_mouth, felt.ate_meal),
                (foods, own_mouth, felt.ate_mushroom),
                (coins, purse_entity, felt.found_gold),
            ] {
                let pleased = deed.done
                    && deed.act == PUT
                    && deed.into == into
                    && kind.get(deed.item.slot).is_some();
                if pleased {
                    feeling = feeling.saturating_add(joy);
                }
            }
            // At the pool it drinks; woken rested in its bed, it is glad.
            if dwarf.task == DRINK && dwarf.working {
                feeling = feeling.saturating_add(felt.drinking);
            }
            if dwarf.task == SLEEP && rest.amount >= rest.most {
                feeling = feeling.saturating_add(felt.woke_rested);
            }
            // Missing its pick or its purse, it feels the loss.
            let held = |item: u32| in_hand == Some(item) || purse_kept && item == purse_entity.slot;
            let missing = [my_pick, my_purse]
                .into_iter()
                .flatten()
                .find(|memory| lost_at(Some(*memory)).is_some() && !held(memory.what.slot));
            if let Some(lost) = missing {
                noted.extend(news(slot, chronicle::LOST, lost.what));
                feeling = feeling.saturating_add(felt.loss);
            }
            // Working beside another, it warms to it.
            if dwarf.working && dwarf.task == MINE {
                for &(other, at, them) in &others {
                    if other != slot && them.working && them.task == MINE && near(at, here) {
                        warm(&mut warming, (slot, other), felt.worked_beside);
                    }
                }
            }
            value_mut(moods, slot)
                .into_iter()
                .for_each(|words| moved(feeling).write(words));
        }
        // What each now feels for each other: warmer or colder, or, for a
        // first time, a new regard.
        let mut commands = regard(&warming, &bonds, regards, thing, keeping);
        commands.extend(
            noted
                .into_iter()
                .map(|written| PluginCommand::Spawn(vec![(FeelWrites::note, written.to_words())])),
        );
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

/// How regards are kept (D-101): the ticks one takes to fade a point
/// back toward nothing, the most a dwarf holds, each unlimited at 0, and
/// the tick.
#[derive(Clone, Copy)]
pub(crate) struct Keeping {
    pub(crate) fade: u64,
    pub(crate) most: usize,
    pub(crate) tick: u64,
}

/// What each now feels for each other: an old regard warmer or colder,
/// written in place, or, for a first time, a new one spawned. Then
/// regards fade, those faded to nothing are forgotten, and a dwarf
/// holding more than its most forgets the weakest.
pub(crate) fn regard(
    warming: &BTreeMap<(u32, u32), i32>,
    bonds: &BTreeMap<(u32, u32), (u32, i32)>,
    regards: &mut WriteColumn<'_>,
    thing: impl Fn(u32) -> Entity,
    keeping: Keeping,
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
                FeelWrites::regard,
                Regard {
                    who: thing(who),
                    whom: thing(whom),
                    warmth: mind::warmed(0, change),
                }
                .to_words(),
            )])),
        }
    }
    let fading = keeping.fade > 0 && keeping.tick.is_multiple_of(keeping.fade);
    let mut held: BTreeMap<u32, Vec<(u32, u32)>> = BTreeMap::new();
    for (slot, words) in regards.entries() {
        let mut regard = Regard::read(words);
        if fading {
            regard.warmth = regard.warmth.saturating_sub(regard.warmth.signum());
            regard.write(words);
            if regard.warmth == 0 {
                commands.push(PluginCommand::Despawn(thing(slot)));
                continue;
            }
        }
        held.entry(regard.who.slot)
            .or_default()
            .push((regard.warmth.unsigned_abs(), slot));
    }
    for mut kept in held.into_values().filter(|_| keeping.most > 0) {
        kept.sort_unstable();
        let over = kept.len().saturating_sub(keeping.most);
        commands.extend(
            kept.into_iter()
                .take(over)
                .map(|(_, slot)| PluginCommand::Despawn(thing(slot))),
        );
    }
    commands
}

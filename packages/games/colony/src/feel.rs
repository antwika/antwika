//! Feelings (D-82, D-100): how each dwarf's mood moves, what it comes to
//! feel for the others, and the shoves of the miserable (D-95). `tasks`
//! decides what each does from the mood and regard `feel` left the tick
//! before; `feel` takes what each saw, heard, was given and did.

use super::*;

/// The feel kernel. Settings: the cave's `width` and `height`, which
/// sight stays within; how much each event moves a mood or a regard,
/// each named for its field of [`mind::Feelings`] (D-103); `lash_every`,
/// how often the miserable may shove; `fade`, the ticks a regard takes
/// to cool or warm a point back toward nothing, and `regards`, the most
/// a dwarf holds, each unlimited at 0 (D-101); `beauty`, the most decor
/// a dwarf sees lifts its mood in a tick (D-137). What a dwarf wears
/// lifts it by its finery, a tick (D-166); wet feet, in boots or bare,
/// sink it by `wet_feet` a tick (D-218); waking on the floor where it
/// chose to sleep rough sinks it by `slept_rough` (D-230).
pub struct Feel;

/// A dwarf's care counts from none to this, in its temper: one who cares
/// this much minds clutter in full (D-422). Not tuning: the unit a temper
/// is counted in.
const MIND_CARE: u32 = 1000;

/// Thousandths, how far apart two tempers' traits are is counted in
/// (D-425). Not tuning: a unit numbers are counted in.
const THOUSANDTHS: u64 = 1000;

/// Whether `at` is in the dark (D-427): below the surface, out of the
/// light of every torch of `torchlight`, each where it is and how far it
/// lights.
pub(crate) fn dark_at(torchlight: &[(Spot, u32)], (x, y, z): Spot) -> bool {
    z > 0
        && !torchlight
            .iter()
            .any(|&((tx, ty, tz), radius)| tz == z && tx.abs_diff(x).max(ty.abs_diff(y)) <= radius)
}

antwika_abi::reads! {
    /// The components `feel` reads.
    pub struct FeelReads {
        dwarf: crate::Mind,
        species: crate::Species,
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
        kind: crate::Kind,
        stack: crate::Stack,
        recall: crate::Recall,
        edible: crate::Edible,
        digs: crate::Digs,
        note: crate::Note,
        cheer: crate::Cheer,
        decor: crate::Decor,
        pastime: crate::Pastime,
        nature: crate::Nature,
        garb: crate::Garb,
        sole: crate::Sole,
        film: crate::Film,
        pool: crate::Pool,
        drink: crate::Drink,
        mark: crate::Mark,
        bed: crate::Bed,
        door: crate::Door,
        wall: crate::Wall,
        recipe: crate::Recipe,
        owner: crate::Owner,
        natures: crate::Natures,
        wound: crate::Wound,
        torch: crate::Torch,
        light: crate::Light,
        crafting: crate::Crafting,
    }
}

antwika_abi::writes! {
    /// The components `feel` writes.
    pub struct FeelWrites {
        mood: crate::Mood,
        regard: crate::Regard,
        shove: crate::Shove,
        harm: crate::Harm,
    }
    spawns {
        note: crate::Note,
    }
}

impl CpuKernel for Feel {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = FeelReads::of(kernel);
        // Every setting from the composition, none in the code (D-390).
        use crate::tuning::tuned;
        let (width, height): (i32, i32) = (tuned(kernel, "width")?, tuned(kernel, "height")?);
        let beauty_most: i32 = tuned(kernel, "beauty")?;
        // What each thing lying about out of place sinks a dwarf who sees
        // it, a tick, the most of them it minds, and the share of that a
        // thing on a stockpile weighs, one in so many (D-422).
        let (clutter, clutter_seen, piled_share): (i32, usize, i32) = (
            tuned(kernel, "clutter")?,
            tuned(kernel, "clutter_seen")?,
            tuned::<i32>(kernel, "piled_share")?.max(1),
        );
        // What sleeping under the open sky sinks a dwarf, and how often
        // (D-426).
        let (open_sky, open_sky_every): (i32, u64) = (
            tuned(kernel, "open_sky")?,
            tuned::<u64>(kernel, "open_sky_every")?.max(1),
        );
        // What an open wound sinks a dwarf, and how often (D-427): a cut
        // or worse, not tended.
        let (pain, pain_every): (i32, u64) = (
            tuned(kernel, "pain")?,
            tuned::<u64>(kernel, "pain_every")?.max(1),
        );
        // What the dark below sinks a dwarf, out of any torch's light, and
        // how often (D-427): its own lamp lights its feet, not the way.
        // What work it likes or dislikes does to its mood, at it, and how
        // often (D-428).
        let (work_taste, work_taste_every): (i32, u64) = (
            tuned(kernel, "work_taste")?,
            tuned::<u64>(kernel, "work_taste_every")?.max(1),
        );
        let (dark, dark_every): (i32, u64) = (
            tuned(kernel, "dark")?,
            tuned::<u64>(kernel, "dark_every")?.max(1),
        );
        let torchlight: Vec<(Spot, u32)> = reading
            .torch
            .slots
            .iter()
            .filter_map(|&torch| {
                let tile = Tile::read(reading.tile.get(torch)?);
                // Lit, burning (D-428).
                let light = Light::read(reading.light.get(torch)?);
                (light.fuel > 0).then_some(((tile.x, tile.y, tile.z), light.radius))
            })
            .collect();
        // How far a dwarf sees another lying spent.
        let spent_sight: u32 = tuned(kernel, "spent_sight")?;
        let felt = mind::Feelings::of(|key| kernel.setting_given(key))?;
        let urges = Urges::of(|key| kernel.setting_given(key))?;
        let lash_every = tuned::<u64>(kernel, "lash_every")?.max(1);
        let (noted_again, decor_seen): (u32, usize) =
            (tuned(kernel, "noted_again")?, tuned(kernel, "decor_seen")?);
        let fond: i32 = tuned(kernel, "fond")?;
        // How far, every way, music is heard (D-92, D-143).
        let hearing: u32 = tuned(kernel, "earshot")?;
        let ebb: (i32, u64) = (tuned(kernel, "mood_fade")?, tuned(kernel, "ebb_every")?);
        let steady: i32 = tuned(kernel, "mood_steady")?;
        let faces: (i32, i32) = (tuned(kernel, "face_even")?, tuned(kernel, "face_strong")?);
        let keeping = Keeping {
            fade: tuned(kernel, "fade")?,
            most: tuned(kernel, "regards")?,
            tick: kernel.tick(),
            friend: fond,
            hate: tuned(kernel, "hated")?,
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
            kind: kinds,
            stack: stacks,
            recall: memories,
            edible: edibles,
            digs,
            note: notes,
            ..
        } = reading;
        let catalogue = Catalogue::new(kinds, stacks, edibles, digs);
        // How a kind of food cheers whoever eats it (D-120).
        let cheers = reading.cheer;
        let natures = reading.nature;
        let cheer = |kind: u32| {
            catalogue
                .entity(kind)
                .and_then(|slot| cheers.get(slot))
                .map_or(0, |words| {
                    i32::try_from(Cheer::read(words).amount).unwrap_or(i32::MAX)
                })
        };
        let generations = kernel.generations();
        let tick = kernel.tick();
        let thing = |slot| entity(generations, slot);
        let links = Links::shared(kernel.frame(), attached, generations);
        let whole = |part: u32| works(&links, healths, part);
        let hands_of = |body| -> Vec<u32> {
            links
                .parts_of(body)
                .iter()
                .copied()
                .filter(|&part| hands.get(part).is_some() && whole(part))
                .collect()
        };
        let mouth_of = |body| {
            links
                .parts_of(body)
                .iter()
                .copied()
                .find(|&part| mouths.get(part).is_some() && whole(part))
        };
        let digesting = |body| -> u32 {
            links
                .parts_of(body)
                .iter()
                .copied()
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
        let alive = Living::shared(kernel.frame(), &links, healths, vitals);
        let living = |slot: u32| alive.lives(slot);
        let where_lies = |slot: u32| {
            let walker = Walker::read(walkers.get(slot)?);
            Some((slot, (walker.x, walker.y)))
        };
        // Dwarves only: a goat is grieved, warmed to and fed by nobody
        // (D-157).
        let species = reading.species;
        let dwarf = |slot: u32| species.get(slot).is_none();
        let dead: Vec<(u32, (i32, i32))> = dwarves
            .slots
            .iter()
            .filter(|&&slot| dwarf(slot) && !living(slot))
            .filter_map(|&slot| where_lies(slot))
            .collect();
        let fallen: Vec<(u32, (i32, i32))> = dwarves
            .slots
            .iter()
            .filter(|&&slot| {
                dwarf(slot)
                    && living(slot)
                    && energies
                        .get(slot)
                        .is_some_and(|words| Energy::read(words).amount == 0)
            })
            .filter_map(|&slot| where_lies(slot))
            .collect();
        let others: Vec<(u32, (i32, i32), Mind)> = dwarves
            .slots
            .iter()
            .zip(dwarves.values.chunks(Mind::WORDS))
            .filter(|&(&slot, _)| dwarf(slot))
            .filter_map(|(&slot, words)| {
                let walker = Walker::read(walkers.get(slot)?);
                Some((slot, (walker.x, walker.y), Mind::read(words)))
            })
            .collect();
        // The dwarves on each tile, and whom each is feeding, the first
        // by slot: to ask round a dwarf, not of every other (D-135).
        let mut on_tile: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
        let mut feeding: BTreeMap<u32, u32> = BTreeMap::new();
        for (at, &(other, tile, them)) in others.iter().enumerate() {
            on_tile.entry(tile).or_default().push(at);
            if them.task == FEED {
                feeding.entry(them.aid.slot).or_insert(other);
            }
        }
        // The dwarves beside a tile or on it, in slot order.
        let beside = |(x, y): (i32, i32)| -> Vec<(u32, (i32, i32), Mind)> {
            let mut found: Vec<usize> = (-1..=1)
                .flat_map(|dy| (-1..=1).map(move |dx| (x.saturating_add(dx), y.saturating_add(dy))))
                .filter_map(|tile| on_tile.get(&tile))
                .flatten()
                .copied()
                .collect();
            found.sort_unstable();
            found
                .into_iter()
                .filter_map(|at| others.get(at).copied())
                .collect()
        };
        let Some(FeelWrites {
            mood: moods,
            regard: regards,
            shove: shoves,
            harm: harms,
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
                .filter(|written| !known(notes, written, noted_again))
        };
        // Each dwarf's mood as it was.
        let mood_of: BTreeMap<u32, i32> = others
            .iter()
            .map(|&(slot, ..)| {
                let level = value_mut(moods, slot).map_or(0, |words| Mood::read(words).level);
                (slot, level)
            })
            .collect();
        // The level each mood's sheet tells (D-426).
        let shown_of: BTreeMap<u32, i32> = others
            .iter()
            .map(|&(slot, ..)| {
                let shown = value_mut(moods, slot).map_or(0, |words| Mood::read(words).shown);
                (slot, shown)
            })
            .collect();
        // Each dwarf felt out side by side, from the world as it was, and
        // what it comes to applied after in order of slot (D-135).
        // Decor lying about: where, and how beautiful (D-137).
        let decor: Vec<(Spot, i32)> = stacks
            .slots
            .iter()
            .copied()
            .filter(|&item| links.of(item).is_some_and(|link| link.how == LOOSE))
            .filter_map(|item| {
                let kind = catalogue.entity(catalogue.kind(item)?)?;
                let beauty = Decor::read(reading.decor.get(kind)?).beauty;
                let tile = Tile::read(reading.tile.get(item)?);
                Some(((tile.x, tile.y, tile.z), i32::try_from(beauty).unwrap_or(0)))
            })
            .collect();
        // Things made lying about (D-422): where, and whether on a
        // stockpile; not decor, a floor's slab, nor a bed, a door or a
        // wall, which lie where they stand, nor food, which grows where it
        // lies.
        let piles: BTreeSet<Spot> = entries(reading.mark)
            .filter(|(_, words)| Mark::read(words).kind == PILE_MARK)
            .filter_map(|(slot, _)| {
                let tile = Tile::read(reading.tile.get(slot)?);
                Some((tile.x, tile.y, tile.z))
            })
            .collect();
        // Only what is made: stone, ore, logs and the like lie where they
        // are dug and felled, as rubble does in a mine.
        let made: BTreeSet<u32> = entries(reading.recipe)
            .map(|(_, words)| Recipe::read(words).makes)
            .collect();
        let clutter_at: Vec<(Spot, bool)> = stacks
            .slots
            .iter()
            .copied()
            .filter(|&item| links.of(item).is_some_and(|link| link.how == LOOSE))
            .filter(|&item| {
                reading.bed.get(item).is_none()
                    && reading.door.get(item).is_none()
                    && reading.wall.get(item).is_none()
                    && !catalogue.is(item, content::kinds::STONE_FLOOR)
                    // Food grows where it lies, and is eaten there.
                    && !catalogue.edible(item)
                    && catalogue.kind(item).is_some_and(|kind| made.contains(&kind))
                    && catalogue
                        .kind(item)
                        .and_then(|kind| catalogue.entity(kind))
                        .is_none_or(|kind| reading.decor.get(kind).is_none())
            })
            .filter_map(|item| {
                let tile = Tile::read(reading.tile.get(item)?);
                let at = (tile.x, tile.y, tile.z);
                Some((at, piles.contains(&at)))
            })
            .collect();
        // Whether two dwarves' tempers clash (D-425): a trait of theirs, the
        // will to work, care, thrift, sloth or talk, farther apart than
        // `clash_apart` thousandths of how far that trait runs among
        // dwarves, a toiler beside an idler, a miser beside a spendthrift.
        let spans: [u32; 5] = entries(reading.natures)
            .next()
            .map(|(_, words)| Natures::read(words))
            .map_or([1; 5], |bounds| {
                [
                    bounds.work_most.saturating_sub(bounds.work_least),
                    bounds.care_most.saturating_sub(bounds.care_least),
                    bounds.thrift_most.saturating_sub(bounds.thrift_least),
                    bounds.sloth_most.saturating_sub(bounds.sloth_least),
                    bounds.talk_most.saturating_sub(bounds.talk_least),
                ]
            });
        let clash = |a: u32, b: u32| {
            let traits = |slot: u32| {
                tempers.get(slot).map(Temper::read).map(|temper| {
                    [
                        temper.work,
                        temper.care,
                        temper.thrift,
                        temper.sloth,
                        temper.talk,
                    ]
                })
            };
            traits(a).zip(traits(b)).is_some_and(|(a, b)| {
                a.iter().zip(&b).zip(&spans).any(|((a, b), &span)| {
                    u64::from(a.abs_diff(*b))
                        .saturating_mul(THOUSANDTHS)
                        .checked_div(u64::from(span.max(1)))
                        .unwrap_or(0)
                        > u64::try_from(felt.clash_apart).unwrap_or(u64::MAX)
                })
            })
        };
        // What each passes the time with, unwinding, and where those who
        // play music play it (D-143).
        let passing = |dwarf: &Mind| {
            (dwarf.task == UNWIND && dwarf.working)
                .then(|| unwind::pastime_of(&catalogue, reading.pastime, dwarf.aid.slot))
                .flatten()
        };
        let playing: Vec<(u32, (i32, i32), i32)> = others
            .iter()
            .filter(|(_, _, dwarf)| {
                passing(dwarf).is_some_and(|pastime| pastime.kind == unwind::PLAYED)
            })
            .map(|&(slot, at, _)| {
                (
                    slot,
                    at,
                    walkers.get(slot).map_or(0, |words| Walker::read(words).z),
                )
            })
            .collect();
        let felt_by = |&(slot, here, dwarf): &(u32, (i32, i32), Mind)| -> Felt {
            let mut noted: Vec<Note> = Vec::new();
            let mut warms: Vec<((u32, u32), i32)> = Vec::new();
            let warm = |warms: &mut Vec<((u32, u32), i32)>, key: (u32, u32), change: i32| {
                warms.push((key, change));
            };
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
            let mood = mood_of.get(&slot).copied().unwrap_or(0);
            let shown = shown_of.get(&slot).copied().unwrap_or(0);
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
                // A word from one it clashes with cools it (D-425).
                let change =
                    [felt.warm_chat, felt.clash_chat][usize::from(clash(slot, talk.speaker.slot))];
                warm(&mut warms, (slot, talk.speaker.slot), change);
            }
            for talk in fresh(GOSSIP) {
                feeling = feeling.saturating_add(felt.chatted);
                // Gossip about itself warms it to nobody (D-146).
                if warmth(slot, talk.speaker.slot) >= 0 && talk.about.slot != slot {
                    let change = talk.feeling.checked_div(felt.hearsay).unwrap_or(0);
                    warm(&mut warms, (slot, talk.about.slot), change);
                }
            }
            // What it sees of the colony's decor, the most beautiful few.
            let level = walkers.get(slot).map_or(0, |words| Walker::read(words).z);
            let mut seen: Vec<i32> = decor
                .iter()
                .filter(|&&((x, y, z), _)| z == level && in_sight(&grid, here, (x, y), spent_sight))
                .map(|&(_, beauty)| beauty)
                .collect();
            seen.sort_unstable_by(|a, b| b.cmp(a));
            let beauty: i32 = seen
                .into_iter()
                .take(decor_seen)
                .fold(0, i32::saturating_add);
            feeling = feeling.saturating_add(beauty.min(beauty_most));
            // What it sees lying about out of place sinks it, the more the
            // more it cares (D-422): a thing loose in a workshop or on the
            // floor, each; on a stockpile, a share of one.
            let care = tempers
                .get(slot)
                .map_or(0, |words| i64::from(Temper::read(words).care));
            let (loose, piled) = clutter_at
                .iter()
                .filter(|&&((x, y, z), _)| z == level && in_sight(&grid, here, (x, y), spent_sight))
                .fold((0_usize, 0_usize), |(loose, piled), &(_, on_pile)| {
                    if on_pile {
                        (loose, piled.saturating_add(1))
                    } else {
                        (loose.saturating_add(1), piled)
                    }
                });
            let minded = i32::try_from(loose.min(clutter_seen))
                .unwrap_or(i32::MAX)
                .saturating_add(
                    i32::try_from(piled.min(clutter_seen))
                        .unwrap_or(i32::MAX)
                        .checked_div(piled_share)
                        .unwrap_or(0),
                );
            let sunk = i64::from(
                clutter.saturating_mul(minded.min(i32::try_from(clutter_seen).unwrap_or(i32::MAX))),
            )
            .saturating_mul(care)
            .checked_div(i64::from(MIND_CARE))
            .unwrap_or(0);
            feeling = feeling.saturating_add(i32::try_from(sunk).unwrap_or(0));
            // What it wears lifts it by its finery (D-166).
            let finery: u32 = links
                .worn(slot)
                .into_iter()
                .filter_map(|item| {
                    let kind = catalogue.entity(catalogue.kind(item)?)?;
                    Some(Garb::read(reading.garb.get(kind)?).finery)
                })
                .fold(0, u32::saturating_add);
            feeling = feeling.saturating_add(i32::try_from(finery).unwrap_or(i32::MAX));
            // Wet feet, in boots or bare, a little a tick (D-218).
            let wet_feet = crate::slip::feet_of(&links, (reading.sole, reading.film), slot)
                .into_iter()
                .any(|item| {
                    reading
                        .water
                        .get(item)
                        .is_some_and(|words| Water::read(words).amount > 0)
                });
            if wet_feet {
                feeling = feeling.saturating_add(felt.wet_feet);
            }
            if thirsty.max(starving).max(weary).max(lonely) > felt.hard {
                feeling = feeling.saturating_add(felt.hardship);
            }
            let sees = |at: (i32, i32)| in_sight(&grid, here, at, spent_sight);
            if fallen.iter().any(|&(other, at)| other != slot && sees(at)) {
                feeling = feeling.saturating_add(felt.distress);
            }
            // Seeing one dead, it grieves, the more for a friend.
            for &(other, _) in dead
                .iter()
                .filter(|&&(other, at)| other != slot && sees(at))
            {
                noted.extend(news(slot, chronicle::GRIEVED, thing(other)));
                let friend = i32::from(warmth(slot, other) >= fond);
                feeling =
                    feeling.saturating_add(felt.grief.saturating_mul(friend.saturating_add(1)));
            }
            let fed = links
                .parts_of(slot)
                .iter()
                .copied()
                .filter(|&part| mouths.get(part).is_some())
                .any(|part| links.held_by(part).is_some());
            let feeder = feeding.get(&slot).copied();
            if let Some(feeder) = feeder.filter(|_| spent && fed) {
                noted.extend(news(slot, chronicle::FED, thing(feeder)));
                feeling = feeling.saturating_add(felt.fed_by_another);
                warm(&mut warms, (slot, feeder), felt.fed_me);
            }
            let moved = |feeling| {
                let level = mind::moved(mood, feeling, tick, ebb);
                Mood {
                    level,
                    shown: mind::shown(shown, level, steady),
                }
            };
            // The spent, the sleeping and the dead feel only that.
            // At work it likes, or dislikes (D-428): the role of the work
            // it is at.
            let at_role = match dwarf.task {
                _ if !dwarf.working => None,
                MINE => Some(roles::MINER),
                BUILD => Some(roles::MASON),
                DRAFT => Some(roles::ARCHITECT),
                CHOP => Some(roles::WOODCUTTER),
                HEAL => Some(roles::SUTURER),
                DIAGNOSE => Some(roles::DIAGNOSTICIAN),
                KEEP_WELL => Some(roles::KEEPER),
                CRAFT => reading
                    .crafting
                    .get(slot)
                    .map(|words| Crafting::read(words).job),
                _ => None,
            };
            let taste = at_role.map_or(0, |role| {
                nature::taste_for(reading.nature.get(slot).map(Nature::read), role)
            });
            if taste != 0 && tick.is_multiple_of(work_taste_every) {
                feeling = feeling.saturating_add(work_taste.saturating_mul(taste));
            }
            // In the dark below, by no torch (D-427).
            let in_dark = walkers
                .get(slot)
                .map(Walker::read)
                .is_some_and(|walker| dark_at(&torchlight, (walker.x, walker.y, walker.z)));
            if in_dark && !rest.asleep && tick.is_multiple_of(dark_every) {
                feeling = feeling.saturating_add(dark);
            }
            // A wound that hurts, open (D-427).
            let hurting = reading
                .wound
                .slots
                .iter()
                .zip(reading.wound.values.chunks(Wound::WORDS))
                .any(|(&part, words)| {
                    let wound = Wound::read(words);
                    wound.kind >= crate::injury::CUT
                        && !wound.tended
                        && links.body(part) == Some(slot)
                });
            if hurting && tick.is_multiple_of(pain_every) {
                feeling = feeling.saturating_add(pain);
            }
            // Asleep on the surface, under the open sky (D-426).
            let outdoors = walkers
                .get(slot)
                .is_some_and(|words| Walker::read(words).z == 0);
            if rest.asleep && outdoors && tick.is_multiple_of(open_sky_every) {
                feeling = feeling.saturating_add(open_sky);
            }
            if spent || rest.asleep || !living(slot) {
                return Felt {
                    mood: moved(feeling),
                    warms,
                    noted,
                    shove: None,
                    upset: None,
                    blow: None,
                    broke: None,
                };
            }
            // Miserable, it now and then shoves one beside it, living and
            // no friend of its, which thinks the worse of it (D-95).
            let lashing = mind::look(mood, faces) == 0
                && tick
                    .wrapping_add(u64::from(slot))
                    .is_multiple_of(lash_every);
            let victim = lashing
                .then(|| {
                    beside(here).into_iter().find(|&(other, at, _)| {
                        other != slot
                            && living(other)
                            && near(at, here)
                            && warmth(slot, other) < fond
                    })
                })
                .flatten();
            let mut shove = None;
            let mut blow = None;
            // How much it cares, which holds a miserable one back from
            // striking and breaking (D-423).
            let care = tempers
                .get(slot)
                .map_or(MIND_CARE, |words| Temper::read(words).care);
            let callous = i64::from(care) < i64::from(felt.callous);
            if let Some((other, (x, y), _)) = victim {
                let away = (x.saturating_sub(here.0), y.saturating_sub(here.1));
                let (dx, dy) = if away == (0, 0) { (1, 0) } else { away };
                shove = Some((other, Shove { dx, dy }));
                warm(&mut warms, (other, slot), felt.wronged);
                noted.push(note(thing(other), chronicle::SHOVED, thing(slot), when, 0));
                // Caring little, it strikes too, harming a part of it.
                if callous {
                    blow = links
                        .parts_of(other)
                        .iter()
                        .copied()
                        .find(|&part| healths.get(part).is_some())
                        .map(|part| (part, u32::try_from(felt.blow).unwrap_or(0)));
                }
            }
            // Glum, it now and then argues with one beside it it dislikes,
            // which sinks it and cools each to the other (D-423).
            let turn = tick
                .wrapping_add(u64::from(slot))
                .is_multiple_of(lash_every);
            let glum = mind::look(mood, faces) == 1;
            let argued = (glum && turn)
                .then(|| {
                    beside(here).into_iter().find(|&(other, at, _)| {
                        other != slot && living(other) && near(at, here) && warmth(slot, other) < 0
                    })
                })
                .flatten();
            if let Some((other, ..)) = argued {
                feeling = feeling.saturating_add(felt.argued);
                warm(&mut warms, (slot, other), felt.argue_cold);
                warm(&mut warms, (other, slot), felt.argue_cold);
                noted.push(note(thing(slot), chronicle::ARGUED, thing(other), when, 0));
            }
            // Miserable, caring little, with nobody beside it to shove, it
            // breaks a thing made lying by it that nobody owns and that
            // holds nothing (D-423).
            let broke =
                (lashing && callous && victim.is_none())
                    .then(|| {
                        stacks.slots.iter().copied().find(|&item| {
                            links.of(item).is_some_and(|link| link.how == LOOSE)
                                && reading.owner.get(item).is_none()
                                && !catalogue.is(item, COIN)
                                && links.inside(item).is_empty()
                                && catalogue
                                    .kind(item)
                                    .is_some_and(|kind| made.contains(&kind))
                                && reading.tile.get(item).map(Tile::read).is_some_and(|tile| {
                                    tile.z == level && near((tile.x, tile.y), here)
                                })
                        })
                    })
                    .flatten();
            if let Some(item) = broke {
                let kind = catalogue.kind(item).unwrap_or(0);
                noted.push(note(
                    thing(slot),
                    chronicle::BROKE,
                    Entity::NONE,
                    when,
                    i32::try_from(kind).unwrap_or(0),
                ));
            }
            // Its own pick, as it remembers it, believing
            // nothing told it by one it thinks ill of (D-92).
            let recalled: Vec<Recall> = minds
                .get(&slot)
                .into_iter()
                .flatten()
                .copied()
                .filter(|memory| memory.told == Entity::NONE || warmth(slot, memory.told.slot) >= 0)
                .collect();
            let my_pick = own(&recalled, &|item| catalogue.digs(item).is_some());
            // Its working hand, any as able as another (D-174): the one
            // that holds something, or else the last.
            let its_hands = hands_of(slot);
            let worker = its_hands
                .iter()
                .copied()
                .find(|&hand| links.held_by(hand).is_some())
                .or_else(|| its_hands.last().copied());
            // What its hand did last tick that pleased it: food into its
            // mouth, a coin into its purse or pack.
            let deed = worker
                .and_then(|hand| deeds.get(hand))
                .map_or(Deed::default(), Deed::read);
            let own_mouth = mouth_of(slot).map_or(Entity::NONE, thing);
            // What the deed moved, though merged away since (D-106).
            let carried = |kind| deed.count > 0 && deed.kind == kind;
            // What it makes of the food, as its nature has it (D-162).
            let liking = nature::liking(natures.get(slot).map(Nature::read), deed.kind);
            for (kind, into, joy) in [
                (carried(MEAL), own_mouth, felt.ate_meal),
                (carried(MUSHROOM), own_mouth, felt.ate_mushroom),
                // Coins into a purse or a pack of its own it carries.
                (
                    carried(COIN) && deed.into != own_mouth && links.root(deed.into.slot).0 == slot,
                    deed.into,
                    felt.found_gold,
                ),
                // Food that cheers, ale most (D-120), as the catalogue has it.
                (deed.count > 0, own_mouth, cheer(deed.kind)),
                // The food it relishes, or loathes.
                (deed.count > 0 && liking > 0, own_mouth, felt.relished),
                (deed.count > 0 && liking < 0, own_mouth, felt.loathed),
            ] {
                let pleased = deed.done && deed.act == PUT && deed.into == into && kind;
                if pleased {
                    feeling = feeling.saturating_add(joy);
                }
            }
            // A mushroom eaten raw upsets its stomach (D-340).
            let stomach = links
                .parts_of(slot)
                .iter()
                .copied()
                .find(|&part| reading.stomach.get(part).is_some());
            let raw = deed.done && deed.act == PUT && deed.into == own_mouth && carried(MUSHROOM);
            let mut sick = if raw { felt.upset_food } else { 0 };
            // At the pool it drinks; woken rested in its bed, it is glad.
            // At a pool as nature has it, the water uncleaned, it is
            // not (D-322). Only while it drinks: its body full, it takes
            // no water, and no bad water (D-399). Before, a dwarf with
            // nothing better to do stood at a pool full, choosing to
            // drink, and grew miserable by the tick.
            let room_to_drink = reading
                .water
                .get(slot)
                .map(Water::read)
                .is_some_and(|water| water.amount < water.most);
            if dwarf.task == DRINK && dwarf.working && room_to_drink {
                let from = reading
                    .drink
                    .get(slot)
                    .map_or(Entity::NONE, |words| Drink::read(words).from);
                let wild = reading
                    .pool
                    .get(from.slot)
                    .is_some_and(|words| !Pool::read(words).clean);
                feeling = feeling.saturating_add(if wild {
                    felt.drinking_wild
                } else {
                    felt.drinking
                });
                // And upsets its stomach now and then (D-340).
                let every = u64::try_from(felt.upset_every.max(1)).unwrap_or(1);
                if wild && tick.wrapping_add(u64::from(slot)).is_multiple_of(every) {
                    sick = sick.saturating_add(felt.upset_water);
                }
            }
            let upset = stomach
                .filter(|_| sick > 0)
                .map(|part| (part, u32::try_from(sick).unwrap_or(0)));
            if dwarf.task == SLEEP && rest.amount >= rest.most {
                feeling = feeling.saturating_add(felt.woke_rested);
            }
            // Woken on the floor where it chose to lie down, it is stiff
            // and sore (D-230).
            if dwarf.task == ROUGH && rest.amount >= rest.most {
                feeling = feeling.saturating_add(felt.slept_rough);
            }
            // Missing its pick, it feels the loss, while it carries no
            // other (D-262): before, one whose first pick wore through
            // mourned it for good.
            let has_pick = links
                .worn(slot)
                .into_iter()
                .flat_map(|pack| links.inside(pack))
                .chain(its_hands.iter().filter_map(|&hand| links.held_by(hand)))
                .any(|item| catalogue.digs(item).is_some());
            let missing = my_pick.filter(|memory| lost_at(Some(*memory)).is_some() && !has_pick);
            if let Some(lost) = missing {
                noted.extend(news(slot, chronicle::LOST, lost.what));
                feeling = feeling.saturating_add(felt.loss);
            }
            // Unwinding it is glad, and gladder for music in earshot; at a
            // game, it warms to whoever plays with it (D-143).
            if dwarf.task == UNWIND && dwarf.working {
                feeling = feeling.saturating_add(felt.unwinding);
            }
            let earshot = |&&(other, (x, y), z): &&(u32, (i32, i32), i32)| {
                other != slot
                    && z == level
                    && x.abs_diff(here.0) <= hearing
                    && y.abs_diff(here.1) <= hearing
            };
            if playing.iter().any(|player| earshot(&player)) {
                feeling = feeling.saturating_add(felt.music);
            }
            let gaming =
                |them: &Mind| passing(them).is_some_and(|pastime| pastime.kind == unwind::TOGETHER);
            let at_work = |them: &Mind| them.working && them.task != UNWIND && them.task != CHAT;
            for (other, _, them) in beside(here) {
                if other != slot
                    && ((gaming(&dwarf) && !at_work(&them)) || (gaming(&them) && !at_work(&dwarf)))
                {
                    warm(&mut warms, (slot, other), felt.played_with);
                }
            }
            // Working beside another, it warms to it; or cools, if their
            // tempers clash (D-425).
            if dwarf.working && dwarf.task == MINE {
                for (other, at, them) in beside(here) {
                    if other != slot && them.working && them.task == MINE && near(at, here) {
                        let change = if clash(slot, other) {
                            felt.clashed
                        } else {
                            felt.worked_beside
                        };
                        warm(&mut warms, (slot, other), change);
                    }
                }
            }
            Felt {
                mood: moved(feeling),
                warms,
                noted,
                shove,
                upset,
                blow,
                broke,
            }
        };
        let felts = crate::tasks::side_by_side(&others, felt_by);
        let mut broken: Vec<Entity> = Vec::new();
        for (&(slot, ..), felt) in others.iter().zip(felts) {
            for (key, change) in felt.warms {
                warm(&mut warming, key, change);
            }
            noted.extend(felt.noted);
            // The harm to its stomach (D-340), added to any other (D-90).
            if let Some((part, amount)) = felt.upset {
                value_mut(harms, part)
                    .into_iter()
                    .for_each(|words| Harm { amount }.write(words));
            }
            if let Some((other, shove)) = felt.shove {
                value_mut(shoves, other)
                    .into_iter()
                    .for_each(|words| shove.write(words));
            }
            // A blow struck (D-423), added to any other harm (D-90).
            if let Some((part, amount)) = felt.blow {
                value_mut(harms, part)
                    .into_iter()
                    .for_each(|words| Harm { amount }.write(words));
            }
            // A thing broken, gone (D-423).
            if let Some(item) = felt.broke {
                broken.push(thing(item));
            }
            value_mut(moods, slot)
                .into_iter()
                .for_each(|words| felt.mood.write(words));
        }
        // What each now feels for each other: warmer or colder, or, for a
        // first time, a new regard.
        let mut commands = regard(&warming, &bonds, regards, thing, keeping);
        broken.sort_unstable();
        broken.dedup();
        commands.extend(broken.into_iter().map(PluginCommand::Despawn));
        commands.extend(
            noted
                .into_iter()
                .map(|written| PluginCommand::Spawn(vec![(FeelWrites::note, written.to_words())])),
        );
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

/// What a dwarf comes to feel in a tick: its mood, the changes in what
/// it feels for others, what it notes, and whom it shoves.
pub(crate) struct Felt {
    mood: Mood,
    warms: Vec<((u32, u32), i32)>,
    noted: Vec<Note>,
    shove: Option<(u32, Shove)>,
    /// Its stomach, and the harm nature's food and water did it (D-340).
    upset: Option<(u32, u32)>,
    /// The part of another it struck, and the harm (D-423).
    blow: Option<(u32, u32)>,
    /// A thing it broke (D-423).
    broke: Option<u32>,
}

/// How regards are kept (D-101): the ticks one takes to fade a point
/// back toward nothing, the most a dwarf holds, each unlimited at 0, and
/// the tick.
#[derive(Clone, Copy)]
pub(crate) struct Keeping {
    pub(crate) fade: u64,
    pub(crate) most: usize,
    pub(crate) tick: u64,
    /// The warmth past which one is a friend, and the cold past which one
    /// hates another, each noted as it is crossed (D-424).
    pub(crate) friend: i32,
    pub(crate) hate: i32,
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
    // The first regards of each, the strongest first, no more than it
    // holds: those past it would be forgotten as soon as made (D-135).
    let mut first: BTreeMap<u32, Vec<(std::cmp::Reverse<u32>, u32, i32)>> = BTreeMap::new();
    for (&(who, whom), &change) in warming {
        match bonds.get(&(who, whom)) {
            Some(&(slot, held)) => value_mut(regards, slot).into_iter().for_each(|words| {
                let mut regard = Regard::read(words);
                regard.warmth = mind::warmed(held, change);
                // A friend made, or one come to be hated, noted (D-424).
                let when = u32::try_from(keeping.tick & u64::from(u32::MAX)).unwrap_or(0);
                let crossed = if held < keeping.friend && regard.warmth >= keeping.friend {
                    Some(chronicle::BEFRIENDED)
                } else if held > keeping.hate && regard.warmth <= keeping.hate {
                    Some(chronicle::HATED)
                } else {
                    None
                };
                if let Some(what) = crossed {
                    commands.push(PluginCommand::Spawn(vec![(
                        FeelWrites::note,
                        note(thing(who), what, thing(whom), when, 0).to_words(),
                    )]));
                }
                regard.write(words);
            }),
            None => {
                let warmth = mind::warmed(0, change);
                first.entry(who).or_default().push((
                    std::cmp::Reverse(warmth.unsigned_abs()),
                    whom,
                    warmth,
                ));
            }
        }
    }
    for (who, mut new) in first {
        if keeping.most > 0 {
            new.sort_unstable();
            new.truncate(keeping.most);
        }
        commands.extend(new.into_iter().map(|(_, whom, warmth)| {
            PluginCommand::Spawn(vec![(
                FeelWrites::regard,
                Regard {
                    who: thing(who),
                    whom: thing(whom),
                    warmth,
                }
                .to_words(),
            )])
        }));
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

#[cfg(test)]
#[allow(clippy::as_conversions)]
mod tests {
    use super::*;

    #[test]
    fn below_the_surface_it_is_dark_out_of_every_torchs_light() {
        // D-427: a torch at (5, 5) on level 2 lighting 3 tiles.
        let torches = [((5, 5, 2), 3)];
        assert!(!dark_at(&torches, (7, 5, 2)), "in its light");
        assert!(dark_at(&torches, (9, 5, 2)), "past it");
        assert!(dark_at(&torches, (5, 5, 3)), "another level");
        assert!(!dark_at(&[], (5, 5, 0)), "the surface");
    }

    /// Dwarf 0's regards, in slots 40 on, for dwarves 1 on, so warm,
    /// kept so at `tick`: what `regard` commands, and the warmth of each
    /// after.
    fn keep(warmths: &[i32], fade: u64, most: usize, tick: u64) -> (Vec<PluginCommand>, Vec<i32>) {
        let slots: Vec<u32> = (40..).take(warmths.len()).collect();
        let mut values: Vec<u32> = (1..)
            .zip(warmths)
            .flat_map(|(whom, &warmth)| {
                Regard {
                    who: Entity::new(0, 0),
                    whom: Entity::new(whom, 0),
                    warmth,
                }
                .to_words()
            })
            .collect();
        let mut regards = WriteColumn {
            words: Regard::WORDS as u32,
            slots: &slots,
            values: &mut values,
        };
        let keeping = Keeping {
            fade,
            most,
            tick,
            friend: 100,
            hate: -400,
        };
        let commands = regard(
            &BTreeMap::new(),
            &BTreeMap::new(),
            &mut regards,
            |slot| Entity::new(slot, 0),
            keeping,
        );
        let after = values
            .chunks(Regard::WORDS)
            .map(|words| Regard::read(words).warmth)
            .collect();
        (commands, after)
    }

    fn forget(slot: u32) -> PluginCommand {
        PluginCommand::Despawn(Entity::new(slot, 0))
    }

    #[test]
    fn every_fade_ticks_a_regard_fades_a_point_toward_nothing() {
        assert_eq!(keep(&[-3, 3], 10, 0, 9), (vec![], vec![-3, 3]));
        assert_eq!(keep(&[-3, 3], 10, 0, 10), (vec![], vec![-2, 2]));
    }

    #[test]
    fn a_regard_faded_to_nothing_is_forgotten() {
        assert_eq!(keep(&[1], 10, 0, 10).0, vec![forget(40)]);
    }

    #[test]
    fn a_dwarf_holding_more_regards_than_its_most_forgets_the_weakest() {
        assert_eq!(keep(&[-3, 2], 0, 2, 0).0, vec![]);
        assert_eq!(keep(&[-3, 2], 0, 1, 0).0, vec![forget(41)]);
    }
}

//! The `feel` system.

use colony_core::feel::{
    Envy, FeelReads, FeelWrites, Felt, Keeping, MIND_CARE, THOUSANDTHS, dark_at, regard,
};
#[allow(unused_imports)]
use colony_core::*;
use common_components::grouped::Grouped;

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

/// How many ticks one goes about in one way at a time, if it need not run.
const SPELL: u64 = 300;
/// More than the longest it sits for.
const SPELL_MOST: u32 = 1000;

impl CpuKernel for Feel {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = FeelReads::of(kernel);
        // Every setting from the composition, none in the code (D-390).
        use colony_core::tuning::tuned;
        let (width, height): (i32, i32) = (tuned(kernel, "width")?, tuned(kernel, "height")?);
        let broken_most: u32 = tuned(kernel, "broken_most")?;
        let beauty_most: i32 = tuned(kernel, "beauty")?;
        let beauty_till: i32 = tuned(kernel, "beauty_till")?;
        let beauty_every = tuned::<u64>(kernel, "beauty_every")?.max(1);
        // What each thing lying about out of place sinks a dwarf who sees
        // it, a tick, the most of them it minds, and the share of that a
        // thing on a stockpile weighs, one in so many (D-422).
        // Each blood on the floor a dwarf sees sinks it, of as many as
        // `blood_seen` (D-433).
        // Each `blood_every` ticks, as the dark sinks it (D-435).
        let saw_brawl: i32 = tuned(kernel, "saw_brawl")?;
        let (saw_blood, blood_seen, blood_every): (i32, usize, u64) = (
            tuned(kernel, "saw_blood")?,
            tuned(kernel, "blood_seen")?,
            tuned::<u64>(kernel, "blood_every")?.max(1),
        );
        // Each `clutter_every` ticks, as blood (D-437).
        let clutter_every = tuned::<u64>(kernel, "clutter_every")?.max(1);
        let (clutter, clutter_seen, piled_share): (i32, usize, i32) = (
            tuned(kernel, "clutter")?,
            tuned(kernel, "clutter_seen")?,
            tuned::<i32>(kernel, "piled_share")?.max(1),
        );
        // What sleeping under the open sky sinks a dwarf, and how often
        // (D-426).
        let sky = tuned::<i32>(kernel, "sky")? != 0;
        let (open_sky, open_sky_every): (i32, u64) = (
            tuned(kernel, "open_sky")?,
            tuned::<u64>(kernel, "open_sky_every")?.max(1),
        );
        // What an open wound sinks a dwarf, and how often (D-427): a cut
        // or worse, not tended.
        // What a loss does (D-532): one part in `blow_share` of its weight as
        // it is learned of, and every `mourn_every` ticks one in `mourn_share`.
        let (blow_share, mourn_share): (u32, u32) =
            (tuned(kernel, "blow_share")?, tuned(kernel, "mourn_share")?);
        let mourn_every = tuned::<u64>(kernel, "mourn_every")?.max(1);
        let fright: i32 = tuned(kernel, "fright")?;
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
        let (smell_step, smell_every): (i32, u64) = (
            tuned::<i32>(kernel, "smell_step")?.max(1),
            tuned::<u64>(kernel, "smell_every")?.max(1),
        );
        // Pay owed and not come, a payday and more (D-458).
        let (outdoors_drain, outdoors_every): (i32, u64) = (
            tuned(kernel, "outdoors")?,
            tuned::<u64>(kernel, "outdoors_every")?.max(1),
        );
        // The cold of winter in the open, and what keeps it out (D-662).
        let winter = colony_core::season::now(kernel)?
            .is_some_and(|(season, _)| season == colony_core::season::WINTER);
        let (cold, cold_every): (i32, u64) = (
            tuned(kernel, "cold")?,
            tuned::<u64>(kernel, "cold_every")?.max(1),
        );
        let warm_worn: u32 = tuned(kernel, "warm_worn")?;
        let (unpaid, unpaid_every): (i32, u64) = (
            tuned(kernel, "unpaid")?,
            tuned::<u64>(kernel, "unpaid_every")?.max(1),
        );
        let torchlight =
            colony_core::feel::torchlight((reading.torch, reading.light, reading.tile));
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
            forgive: tuned(kernel, "forgive")?,
            most: tuned(kernel, "regards")?,
            tick: kernel.tick(),
            friend: fond,
            hate: tuned(kernel, "hated")?,
            deep: tuned(kernel, "deep")?,
        };
        let sides: i32 = tuned(kernel, "sides")?;
        let envy = Envy {
            sinks: tuned(kernel, "envy")?,
            least: tuned(kernel, "envy_least")?,
            cools: tuned(kernel, "envy_cold")?,
        };
        let envy_every = tuned::<u64>(kernel, "envy_every")?.max(1);
        let envious: i32 = tuned(kernel, "envious")?;
        let envy_till: i32 = tuned(kernel, "envy_till")?;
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
        let kernel_seed = kernel.seed();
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
        // What it can see across, on its own level (D-499): before, the
        // rock of the first level stood between it and all it saw on any.
        let sight = colony_core::feel::Sight::new(
            kernel.frame(),
            (chunks, solids, tiles, reading.size, reading.air),
            (width, height),
            spent_sight,
        );
        // What each heard said last tick, by who heard it (D-92).
        let now = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        let lately = Grouped::by(heards.values, Heard::WORDS, |row| Heard::read(row).who.slot);
        // What each dwarf remembers, by who remembers it (D-78), in a
        // lookup table built by counting (D-453).
        let minds = Grouped::by(memories.values, Recall::WORDS, |row| {
            Recall::read(row).who.slot
        });
        // What each has lost (D-532).
        let mut losses: BTreeMap<u32, Vec<Loss>> = BTreeMap::new();
        for loss in entries(reading.loss).map(|(_, words)| Loss::read(words)) {
            losses.entry(loss.who.slot).or_default().push(loss);
        }
        // The dead, the fallen, and every dwarf as it is.
        let alive = Living::shared(kernel.frame(), &links, healths, vitals);
        let living = |slot: u32| alive.lives(slot);
        // The creatures of the caverns alive (D-538): where, how each gladdens
        // who sees it, and, if it is fierce, how near one must be to fear it: a
        // tile more than it sees (D-663).
        let beasts: Vec<(Spot, i32, Option<u32>)> = entries(reading.beast)
            .filter(|&(slot, _)| alive.lives(slot))
            .filter_map(|(slot, words)| {
                let beast = Beast::read(words);
                let walker = Walker::read(walkers.get(slot)?);
                let charm = i32::try_from(beast.charm).unwrap_or(0);
                let feared = beast.fierce.then(|| beast.sees.saturating_add(1));
                Some(((walker.x, walker.y, walker.z), charm, feared))
            })
            .collect();
        let where_lies = |slot: u32| {
            let walker = Walker::read(walkers.get(slot)?);
            Some((slot, (walker.x, walker.y, walker.z)))
        };
        // Dwarves only: a goat is grieved, warmed to and fed by nobody
        // (D-157).
        let species = reading.species;
        let dwarf = |slot: u32| species.get(slot).is_none();
        let dead: Vec<(u32, Spot)> = dwarves
            .slots
            .iter()
            .filter(|&&slot| dwarf(slot) && !living(slot))
            // Not one laid to rest (D-524).
            .filter(|&&slot| reading.buried.get(slot).is_none())
            .filter_map(|&slot| where_lies(slot))
            .collect();
        let fallen: Vec<(u32, Spot)> = dwarves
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
            stride: strides,
            regard: regards,
            shove: shoves,
            harm: harms,
            ..
        }) = FeelWrites::of(kernel)
        else {
            return Err(1);
        };
        let held: Vec<(u32, u32, u32, i32)> = regards
            .entries()
            .map(|(slot, words)| {
                let regard = Regard::read(words);
                (slot, regard.who.slot, regard.whom.slot, regard.warmth)
            })
            .collect();
        let bonds = colony_core::feel::Bonds::of(&held);
        let warmth = |who: u32, whom: u32| bonds.get(who, whom).map_or(0, |(_, warmth)| warmth);
        let mut warming: Vec<((u32, u32), i32)> = Vec::new();
        // What happened to each, noted once while it goes on (D-102).
        let when = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        let mut noted: Vec<Note> = Vec::new();
        let news = |who: u32, what, other: Entity| {
            Some(note(thing(who), what, other, when, 0))
                .filter(|written| !known(notes, written, noted_again))
        };
        // What each grown dwarf has (D-578): its things, those with its name on
        // them and those it carries, and its rooms, by their worth; looked at
        // now and then.
        let looks_about = envy.sinks != 0 && tick.is_multiple_of(envy_every);
        let mut has: BTreeMap<u32, i64> = if looks_about {
            let grown = dwarves.slots.iter().copied();
            let grown = grown.filter(|&slot| {
                reading.youth.get(slot).is_none() && species.get(slot).is_none() && living(slot)
            });
            grown.map(|slot| (slot, 0)).collect()
        } else {
            BTreeMap::new()
        };
        if looks_about {
            let owned = |slot: u32| {
                reading
                    .owner
                    .get(slot)
                    .map(|words| Owner::read(words).by.slot)
            };
            for (slot, words) in entries(stacks) {
                let stack = Stack::read(words);
                let whose = owned(slot).unwrap_or_else(|| links.root(slot).0);
                let kind = catalogue.entity(stack.kind);
                let each = kind.and_then(|kind| reading.worth.get(kind));
                let each = each.map_or(1, |words| Worth::read(words).coins);
                let worth = i64::from(stack.count).saturating_mul(i64::from(each));
                if let Some(all) = has.get_mut(&whose) {
                    *all = all.saturating_add(worth);
                }
            }
            for (_, words) in entries(reading.room) {
                let room = Room::read(words);
                let whose = owned(room.door.slot).unwrap_or(u32::MAX);
                if let Some(all) = has.get_mut(&whose) {
                    *all = all.saturating_add(i64::from(room.worth));
                }
            }
        }
        // The richest of them, whom the others look at.
        let richest = has
            .iter()
            .max_by_key(|&(&slot, &all)| (all, std::cmp::Reverse(slot)));
        let richest = richest.map(|(&slot, &all)| (slot, all));
        // What each is at, to know who hurries (D-604).
        let dwarf_of: BTreeMap<u32, u32> = others
            .iter()
            .map(|(slot, _, dwarf)| (*slot, dwarf.task))
            .collect();
        let mut strode: Vec<PluginCommand> = Vec::new();
        // Those at work where they are, or asleep or eating; and those that slipped or
        // were pushed just now.
        let at_it: BTreeSet<u32> = others
            .iter()
            .filter(|(_, _, dwarf)| dwarf.working && dwarf.task != UNWIND)
            .map(|it| it.0)
            .collect();
        // What each was hurt by just now, and the wounds it has, a deep one three.
        let hurts: BTreeMap<u32, u32> = entries(notes)
            .map(|(_, words)| Note::read(words))
            .filter(|note| when.wrapping_sub(note.when) == 1 && note.what == chronicle::HURT)
            .map(|note| (note.who.slot, u32::try_from(note.amount).unwrap_or(0)))
            .collect();
        let mut wounds: BTreeMap<u32, u32> = BTreeMap::new();
        for (part, words) in entries(reading.wound) {
            let much = match Wound::read(words).kind {
                colony_core::injury::CUT => 1,
                colony_core::injury::DEEP_CUT | colony_core::injury::BROKEN => 3,
                _ => 0,
            };
            let all = wounds.entry(links.body(part).unwrap_or(part)).or_default();
            *all = all.saturating_add(much);
        }
        let felled: BTreeSet<u32> = entries(notes)
            .map(|(_, words)| Note::read(words))
            .filter(|note| when.wrapping_sub(note.when) == 1)
            .filter(|note| matches!(note.what, chronicle::SLIPPED | chronicle::SHOVED))
            .map(|note| note.who.slot)
            .collect();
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
        let lying = colony_core::feel::Lying {
            stack: stacks,
            tile: tiles,
            decor: reading.decor,
            mark: reading.mark,
            recipe: reading.recipe,
            stows: reading.stows,
            bed: reading.bed,
            door: reading.door,
            wall: reading.wall,
        };
        let decor = lying.beauty(&links, &catalogue);
        // The seats set out to sit on (D-498).
        let seats: BTreeSet<Spot> = fittings::fitted(reading.fitted, tiles, &links)
            .into_values()
            .filter(|&(fitting, _)| fitting == fittings::SEAT)
            .map(|(_, at)| at)
            .collect();
        // Blood lying on the floor (D-433).
        let blood: Vec<Spot> = colony_core::injury::messes(reading.blood)
            .filter_map(|slot| reading.tile.get(slot).map(Tile::read))
            .map(|tile| (tile.x, tile.y, tile.z))
            .collect();
        let clutter_at = lying.clutter(&links, &catalogue);
        let made = lying.made();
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
                    .of(slot, heards.values, Heard::WORDS)
                    .map(Heard::read)
                    .filter(move |heard| heard.topic == topic && now.wrapping_sub(heard.said) == 2)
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
            let stands = (here.0, here.1, level);
            let mut seen: Vec<i32> = decor
                .iter()
                .filter(|&&(at, _)| sight.sees(stands, at))
                .map(|&(_, beauty)| beauty)
                .collect();
            seen.sort_unstable_by(|a, b| b.cmp(a));
            let beauty: i32 = seen
                .into_iter()
                .take(decor_seen)
                .fold(0, i32::saturating_add);
            // One gets used to it (D-578): fine things make one content, and keep
            // nobody happy. Three chairs in sight had everybody in bliss for
            // good, whatever else befell them.
            let beauty = beauty
                .min(beauty_most)
                .min(beauty_till.saturating_sub(mood).max(0));
            let beauty = if tick.is_multiple_of(beauty_every) {
                beauty
            } else {
                0
            };
            feeling = feeling.saturating_add(beauty);
            // Blood it sees sinks it, any dwarf, a little for each of a
            // few (D-433).
            let bloody = blood
                .iter()
                .filter(|_| tick.is_multiple_of(blood_every))
                .filter(|&&at| sight.sees(stands, at))
                .take(blood_seen)
                .count();
            feeling = feeling
                .saturating_add(saw_blood.saturating_mul(i32::try_from(bloody).unwrap_or(0)));
            // A brawl it is by shakes it (D-600), twice as much if it gets away
            // from it; and lifts one that cheers a little.
            let witness = reading.witness.get(slot).map(Witness::read);
            let witness = witness.filter(|_| tick.is_multiple_of(blood_every));
            feeling = feeling.saturating_add(match witness.map_or(0, |it| it.does) {
                colony_core::melee::WATCHES => saw_brawl,
                colony_core::melee::LEAVES => saw_brawl.saturating_mul(2),
                colony_core::melee::CHEERS => 1,
                _ => 0,
            });
            // The fight it was in, or saw, goes on troubling it (D-658).
            let shaken = reading.shaken.get(slot).map(Shaken::read);
            let troubles = shaken.map_or(0, |it| colony_core::feel::troubles(&it, mood, when));
            feeling = feeling.saturating_add(troubles);
            // What it sees lying about out of place sinks it, the more the
            // more it cares (D-422): a thing loose in a workshop or on the
            // floor, each; on a stockpile, a share of one.
            let care = tempers
                .get(slot)
                .map_or(0, |words| i64::from(Temper::read(words).care));
            let (loose, piled) = clutter_at
                .iter()
                .filter(|_| tick.is_multiple_of(clutter_every))
                .filter(|&&(at, _)| sight.sees(stands, at))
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
            let wears: Vec<Garb> = links
                .worn(slot)
                .into_iter()
                .filter_map(|item| {
                    let kind = catalogue.entity(catalogue.kind(item)?)?;
                    Some(Garb::read(reading.garb.get(kind)?))
                })
                .collect();
            let finery = wears
                .iter()
                .map(|garb| garb.finery)
                .fold(0, u32::saturating_add);
            feeling = feeling.saturating_add(i32::try_from(finery).unwrap_or(i32::MAX));
            // Wet feet, in boots or bare, a little a tick (D-218).
            let wet_feet = colony_core::slip::feet_of(&links, (reading.sole, reading.film), slot)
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
            let sees = |at: Spot| sight.sees(stands, at);
            if fallen.iter().any(|&(other, at)| other != slot && sees(at)) {
                feeling = feeling.saturating_add(felt.distress);
            }
            // Seeing one dead, it grieves, the more for a friend; a goat, or
            // what lives in the caverns, for nobody.
            for &(other, _) in dead
                .iter()
                .filter(|&&(other, at)| species.get(slot).is_none() && other != slot && sees(at))
            {
                noted.extend(news(slot, chronicle::GRIEVED, thing(other)));
                let friend = i32::from(warmth(slot, other) >= fond);
                feeling =
                    feeling.saturating_add(felt.grief.saturating_mul(friend.saturating_add(1)));
            }
            // A fierce creature in sight frightens it, and a gentle one does
            // it good (D-538).
            let seen = beasts.iter().filter(|(at, ..)| sees(*at));
            for (at, charm, feared) in seen.filter(|_| species.get(slot).is_none()) {
                let far = at.0.abs_diff(stands.0).max(at.1.abs_diff(stands.1));
                feeling = feeling.saturating_add(match feared {
                    Some(near) if far <= *near => fright,
                    _ => *charm,
                });
            }
            // The deaths it knows of, and those it misses (D-532): a blow on
            // the day it learns of one, and a weight for as long as it grieves.
            let grieves = losses.get(&slot);
            for loss in grieves.into_iter().flatten() {
                if now.wrapping_sub(loss.since) == 1 {
                    let blow = loss.weight.checked_div(blow_share).unwrap_or(0);
                    feeling = feeling.saturating_sub(i32::try_from(blow).unwrap_or(i32::MAX));
                }
            }
            if tick.is_multiple_of(mourn_every) {
                let all = grieves.into_iter().flatten().map(|loss| loss.weight);
                let all = all
                    .fold(0, u32::saturating_add)
                    .min(colony_core::mourn::HEAVIEST);
                let sinks = all.checked_div(mourn_share).unwrap_or(0);
                feeling = feeling.saturating_sub(i32::try_from(sinks).unwrap_or(i32::MAX));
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
            // The spent and the sleeping feel only that.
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
            // And what it smells there (D-512).
            let nose = walkers.get(slot).map(Walker::read);
            let smells = nose
                .filter(|_| !rest.asleep && tick.is_multiple_of(smell_every))
                .and_then(|walker| {
                    let at = (walker.x, walker.y, walker.z);
                    let chunk = chunk_of(at);
                    let (_, air) = entries(reading.smell).find(|(_, words)| {
                        let smell = Smell::read(words);
                        (smell.cx, smell.cy, smell.z) == chunk
                    })?;
                    colony_core::appeal::at(air, at)
                })
                .and_then(|smells| i32::try_from(smells).ok()?.checked_div(smell_step))
                .unwrap_or(0);
            feeling = feeling.saturating_add(smells);
            let in_dark = walkers
                .get(slot)
                .map(Walker::read)
                .is_some_and(|walker| dark_at(&torchlight, (walker.x, walker.y, walker.z)));
            if in_dark && !rest.asleep && tick.is_multiple_of(dark_every) {
                feeling = feeling.saturating_add(dark);
            }
            // In arrears: the colony has owed it its pay a payday or more,
            // and it sinks the faster for each payday the pay has not
            // come (D-458), till it is as bitter as a dwarf gets.
            let arrears = reading
                .account
                .get(slot)
                .map_or(0, |words| Account::read(words).arrears);
            if arrears > 0 && tick.is_multiple_of(unpaid_every) {
                let paydays = i32::try_from(arrears).unwrap_or(i32::MAX);
                feeling = feeling.saturating_add(unpaid.saturating_mul(paydays));
            }
            // How much more another has (D-578): it sinks whoever has little,
            // and cools it to that one, unless they are friends; seeing it, it
            // is told of.
            let lacks = richest
                .filter(|&(rich, _)| rich != slot)
                .and_then(|(rich, most)| Some((rich, envy.lacks(*has.get(&slot)?, most)?)));
            if let Some((rich, share)) = lacks {
                let care = tempers
                    .get(slot)
                    .map_or(MIND_CARE, |words| Temper::read(words).care);
                // It sours, and breaks nobody: one already so low has worse to mind.
                let stings = envy.stings(share, care);
                let stings = stings.max(envy_till.saturating_sub(mood).min(0));
                feeling = feeling.saturating_add(stings);
                if warmth(slot, rich) < fond {
                    warm(&mut warms, (slot, rich), envy.cools);
                    let there = walkers.get(rich).map(Walker::read);
                    let seen = there.is_some_and(|it| sees((it.x, it.y, it.z)));
                    if share >= envious && seen && !rest.asleep {
                        noted.extend(news(slot, chronicle::ENVIED, thing(rich)));
                    }
                }
            }
            // A wound that hurts, open (D-427).
            let hurting = reading
                .wound
                .slots
                .iter()
                .zip(reading.wound.values.chunks(Wound::WORDS))
                .any(|(&part, words)| {
                    let wound = Wound::read(words);
                    wound.kind >= colony_core::injury::CUT
                        && !wound.tended
                        && links.body(part) == Some(slot)
                });
            if hurting && tick.is_multiple_of(pain_every) {
                feeling = feeling.saturating_add(pain);
            }
            // Asleep on the surface, under the open sky (D-426).
            let outdoors = sky
                && walkers
                    .get(slot)
                    .is_some_and(|words| Walker::read(words).z == 0);
            if rest.asleep && outdoors && tick.is_multiple_of(open_sky_every) {
                feeling = feeling.saturating_add(open_sky);
            }
            // And awake there, less (D-463).
            if !rest.asleep && outdoors && tick.is_multiple_of(outdoors_every) {
                feeling = feeling.saturating_add(outdoors_drain);
            }
            // And winter's cold, asleep or awake, the less the more it has on
            // (D-662).
            let wraps = wears
                .iter()
                .filter(|garb| colony_core::season::warms(garb.on));
            let bare = colony_core::season::cold(winter && outdoors, wraps.count(), warm_worn);
            let turn = tick.checked_div(cold_every).unwrap_or(0);
            let bites = tick.is_multiple_of(cold_every)
                && turn.checked_rem(u64::from(warm_worn.max(1))) < Some(u64::from(bare));
            if bites {
                feeling = feeling.saturating_add(cold);
            }
            if spent || rest.asleep || !living(slot) {
                return Felt {
                    // The dead feel nothing (D-531).
                    mood: if living(slot) {
                        moved(feeling)
                    } else {
                        Mood { level: mood, shown }
                    },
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
            // Not one at blows, or still shaken by it: it has had its fill (D-658).
            let shook = shaken.is_some_and(|it| it.depth >= colony_core::melee::MOPES);
            let fights = reading.fighter.get(slot).map(Fighter::read);
            let subdued = shook || fights.is_some_and(|it| it.ended == 0);
            let lashing = mind::look(mood, faces) == 0
                && !subdued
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
                shove = Some((other, Shove { dx, dy, dz: 0 }));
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
            let glum = mind::look(mood, faces) == 1 && !subdued;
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
            // holds nothing (D-423), water no more than things: broken,
            // a cask's water would be gone, made nothing (D-436).
            let broke =
                (lashing && callous && victim.is_none())
                    .then(|| {
                        stacks.slots.iter().copied().find(|&item| {
                            links.of(item).is_some_and(|link| link.how == LOOSE)
                                && reading.owner.get(item).is_none()
                                && !catalogue.is(item, COIN)
                                && links.inside(item).is_empty()
                                && reading
                                    .water
                                    .get(item)
                                    .is_none_or(|words| Water::read(words).amount == 0)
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
                .of(slot, memories.values, Recall::WORDS)
                .map(Recall::read)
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
                // Food eaten sitting down to it (D-498).
                (
                    deed.count > 0 && seats.contains(&stands),
                    own_mouth,
                    felt.ate_seated,
                ),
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
                // Rested, but for a night broken for a good while by noise or
                // by strangers asleep beside it (D-502).
                let broken = reading
                    .lie
                    .get(slot)
                    .is_some_and(|words| Lie::read(words).broken > broken_most);
                // Nor does one rest that has a fight on its mind (D-658).
                let restless = shaken.is_some_and(|it| it.depth >= colony_core::feel::SLEEPLESS);
                let broken = broken || restless;
                feeling = feeling.saturating_add(if broken {
                    felt.slept_badly
                } else {
                    felt.woke_rested
                });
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
        let felts = colony_core::tasks::side_by_side(&others, felt_by);
        let mut broken: Vec<Entity> = Vec::new();
        for (&(slot, ..), felt) in others.iter().zip(felts) {
            warming.extend(felt.warms);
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
            // How it goes about (D-604), for a spell at a time.
            let task = dwarf_of.get(&slot).copied().unwrap_or_default();
            let child = reading.youth.get(slot).is_some();
            let spell = tick.wrapping_add(u64::from(slot).wrapping_mul(37)) / SPELL;
            let roll = random_u32(kernel_seed, spell, slot, 67);
            let hurries = words::tasks::URGENT.contains(&task);
            let goes = colony_core::feel::stride(hurries, felt.mood.level, child, roll);
            // On the ground, for a while (D-604).
            let was = value_mut(strides, slot).map(|words| Stride::read(words));
            let was = was.filter(|it| {
                it.how >= colony_core::feel::SITS && it.until.wrapping_sub(when) < SPELL_MOST
            });
            let fell = felled.contains(&slot);
            let weary = reading.rest.get(slot).map(Rest::read);
            let weary = weary.is_some_and(|it| {
                !it.asleep && it.amount.saturating_mul(5) < it.most.saturating_mul(2)
            });
            let broods = reading.shaken.get(slot).map(Shaken::read);
            let weary = weary || broods.is_some_and(|it| it.broods(slot, when));
            let new = tick
                .wrapping_add(u64::from(slot).wrapping_mul(37))
                .is_multiple_of(SPELL);
            let free = new && !at_it.contains(&slot) && !hurries;
            let sits =
                colony_core::feel::sits(fell, free, weary, random_u32(kernel_seed, tick, slot, 68));
            // Hurt, or out of a fight, it is not fit for anything for a while (D-612).
            let fight = reading.fighter.get(slot).map(Fighter::read);
            let fights = fight.is_some_and(|it| it.ended == 0);
            // Once it is well away from there (D-660), and not before.
            let shaken = reading.shaken.get(slot).map(Shaken::read);
            let shaken = shaken.filter(|it| it.foe != Entity::NONE);
            let leaves = shaken.is_some_and(|it| it.off == 0);
            let fought = shaken.is_some_and(|it| it.off > 0 && when.wrapping_sub(it.off) == 1);
            let harm = hurts.get(&slot).copied().unwrap_or(0);
            let long = colony_core::feel::nurses(
                harm,
                fought,
                wounds.get(&slot).copied().unwrap_or(0),
                random_u32(kernel_seed, tick, slot, 69),
            );
            let long = long.filter(|_| !fights && !leaves && living(slot));
            let was = if let Some(long) = long {
                // Not sooner well for another knock.
                let until = was.filter(|it| it.how == colony_core::feel::NURSES);
                let until = until
                    .map_or(0, |it| it.until)
                    .max(when.saturating_add(long));
                Some(Stride {
                    how: colony_core::feel::NURSES,
                    share: 0,
                    until,
                })
            } else {
                was
            };
            let sits = sits.filter(|_| was.is_none_or(|it| it.how == colony_core::feel::SITS));
            let goes = match (was.filter(|_| !hurries), sits) {
                (_, Some(long)) => Stride {
                    how: colony_core::feel::SITS,
                    share: 0,
                    until: when.saturating_add(long),
                },
                (Some(was), _) => was,
                _ => goes,
            };
            match value_mut(strides, slot) {
                Some(words) => goes.write(words),
                None => strode.push(PluginCommand::Insert {
                    entity: thing(slot),
                    write: FeelWrites::stride,
                    value: goes.to_words(),
                }),
            }
        }
        // What each now feels for each other: warmer or colder, or, for a
        // first time, a new regard.
        // The turns done a tick ago, as the chronicle has them by now; and who
        // stood by, a friend of the one they were done to, and takes its side
        // (D-552).
        let turns: Vec<bond::Turn> = entries(notes)
            .map(|(_, words)| Note::read(words))
            .filter(|note| when.wrapping_sub(note.when) == 1)
            .flat_map(|note| bond::turns(&note).collect::<Vec<_>>())
            .collect();
        let mut sided: BTreeMap<(u32, u32), Entity> = BTreeMap::new();
        let seen = turns.iter();
        let seen = seen.filter(|turn| sides != 0 && bond::seen(turn));
        let seen = seen.filter_map(|turn| Some((turn, where_lies(turn.to.slot)?.1)));
        for (turn, at) in seen {
            let change = if turn.ill {
                sides.saturating_neg()
            } else {
                sides
            };
            for &(slot, (x, y), _) in &others {
                let by = where_lies(slot).is_some_and(|(_, (_, _, z))| z == at.2)
                    && x.abs_diff(at.0).max(y.abs_diff(at.1)) <= hearing;
                let friend = warmth(slot, turn.to.slot) >= fond;
                if by && friend && slot != turn.by.slot && living(slot) {
                    warming.push(((slot, turn.by.slot), change));
                    sided.insert((slot, turn.by.slot), turn.to);
                }
            }
        }
        // One known to have gone for another's life (D-693) is hated by that one and by
        // all who were fond of it, wherever they are, and thought ill of by the rest;
        // and one that is thought to have, by whoever thinks so.
        let notes_now = entries(notes).map(|(_, words)| Note::read(words));
        for note in notes_now.filter(|note| when.wrapping_sub(note.when) == 1) {
            let (who, other) = (note.who.slot, note.other.slot);
            if note.what == chronicle::SUSPECTED {
                warming.push(((who, other), felt.suspects.saturating_neg()));
            } else if note.what == chronicle::ACCUSED {
                for &(slot, _, _) in others.iter().filter(|it| it.0 != who && living(it.0)) {
                    let dear = slot == other || warmth(slot, other) >= fond;
                    let much = if dear { felt.abhors } else { felt.abhors / 5 };
                    warming.push(((slot, who), much.saturating_neg()));
                }
            }
        }
        let warming = colony_core::feel::summed(warming);
        let mut commands = regard(&warming, &bonds, regards, thing, keeping, &sided);
        for turn in &turns {
            let held = bonds.get(turn.to.slot, turn.by.slot);
            let words = held.and_then(|(slot, _)| value_mut(regards, slot));
            words.into_iter().for_each(|words| {
                let mut regard = Regard::read(words);
                bond::turned(&mut regard, turn, when);
                regard.write(words);
            });
        }
        broken.sort_unstable();
        broken.dedup();
        commands.extend(broken.into_iter().map(PluginCommand::Despawn));
        commands.extend(
            noted
                .into_iter()
                .map(|written| PluginCommand::Spawn(vec![(FeelWrites::note, written.to_words())])),
        );
        commands.extend(strode);
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::as_conversions)]
mod tests {
    use super::*;
    #[allow(unused_imports)]
    use colony_core::feel::*;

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
                    ..Regard::default()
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
            forgive: fade,
            most,
            tick,
            friend: 100,
            hate: -400,
            deep: 0,
        };
        let commands = regard(
            &[],
            &colony_core::feel::Bonds::default(),
            &mut regards,
            |slot| Entity::new(slot, 0),
            keeping,
            &BTreeMap::new(),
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
    fn a_first_regard_is_made_only_if_those_held_would_not_crowd_it_out() {
        // D-455: dwarf 0 holds its most, two regards, of 5 and 9, for
        // dwarves 1 and 2, in slots 40 and 41. It warms to three more: to
        // 3 by 5, as strong as its weakest, not made; to 4 by 7, stronger,
        // made; to 5 by 2, weaker, not made. And to 1, whom it has a
        // regard for, by 3: that one warmer, 8. Dwarf 9, holding none,
        // warms to 0: made.
        use colony_core::feel::{Bonds, kept_of_new, summed};
        let slots = [40_u32, 41];
        let held = [(40_u32, 0_u32, 1_u32, 5_i32), (41, 0, 2, 9)];
        let mut values: Vec<u32> = held
            .iter()
            .flat_map(|&(_, who, whom, warmth)| {
                Regard {
                    who: Entity::new(who, 0),
                    whom: Entity::new(whom, 0),
                    warmth,
                    ..Regard::default()
                }
                .to_words()
            })
            .collect();
        let mut regards = WriteColumn {
            words: Regard::WORDS as u32,
            slots: &slots,
            values: &mut values,
        };
        let bonds = Bonds::of(&held);
        assert_eq!(bonds.get(0, 2), Some((41, 9)));
        assert_eq!(bonds.get(0, 7), None);
        assert_eq!(bonds.get(77, 1), None);
        assert_eq!(bonds.held(0).len(), 2);
        // Of two for one, the later counts.
        let twice = Bonds::of(&[(1, 0, 4, 3), (2, 0, 4, 8)]);
        assert_eq!((twice.get(0, 4), twice.held(0).len()), (Some((2, 8)), 1));
        // Changes for one pair are added up, in order of pair.
        let warming = summed(vec![
            ((9, 0), 4),
            ((0, 3), 5),
            ((0, 4), 3),
            ((0, 5), 2),
            ((0, 1), 3),
            ((0, 4), 4),
        ]);
        assert_eq!(
            warming,
            vec![
                ((0, 1), 3),
                ((0, 3), 5),
                ((0, 4), 7),
                ((0, 5), 2),
                ((9, 0), 4)
            ]
        );
        let keeping = Keeping {
            fade: 0,
            forgive: 0,
            most: 2,
            tick: 1,
            friend: 100,
            hate: -400,
            deep: 0,
        };
        let commands = regard(
            &warming,
            &bonds,
            &mut regards,
            |slot| Entity::new(slot, 0),
            keeping,
            &BTreeMap::new(),
        );
        let made: Vec<(u32, u32, i32)> = commands
            .iter()
            .filter_map(|c| {
                use PluginCommand::Spawn;
                let p = if let Spawn(p) = c { Some(p) } else { None }?;
                let regard = Regard::read(&p[0].1);
                Some((regard.who.slot, regard.whom.slot, regard.warmth))
            })
            .collect();
        assert_eq!(made, vec![(0, 4, 7), (9, 0, 4)]);
        assert_eq!(Regard::read(&values[..Regard::WORDS]).warmth, 8);
        // Of the new, strongest first, those among the strongest of all:
        // one held comes before a new one as strong.
        let new = |strengths: &[u32]| -> Vec<(std::cmp::Reverse<u32>, u32, i32)> {
            strengths
                .iter()
                .map(|&s| (std::cmp::Reverse(s), 0, 0))
                .collect()
        };
        assert_eq!(kept_of_new(&[9, 5], &new(&[7, 5, 2]), 2), 1);
        assert_eq!(kept_of_new(&[9, 5], &new(&[7, 6]), 4), 2);
        assert_eq!(kept_of_new(&[], &new(&[7, 6, 1]), 2), 2);
        assert_eq!(kept_of_new(&[9, 8], &new(&[7]), 2), 0);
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

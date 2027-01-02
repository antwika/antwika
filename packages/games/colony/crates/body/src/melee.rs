//! The `melee` system.

use colony_core::fray::lands;
use colony_core::melee::{
    AVOIDS, BRAWLS, Body, Bystander, CHEERS, HURT, KILL, LEAVES, MeleeReads, MeleeWrites, Move,
    PUNISHES, RUNS, TAKES, YIELDS, answers, bears, begins, deepens, intends, measure, moves,
    numbered, punishes, round, shock, step,
};
use colony_core::plot::{AGAIN, Fate, NOTICES, SPEAKS, fate};
#[allow(unused_imports)]
use colony_core::*;

/// The kernel of fights (D-584): of two or of two bands, of dwarves or of
/// anything with a mind. Settings: of a hundred quarrels, shoves and thefts
/// between two who can come to blows, `odds` do, a quarrel only with one it feels
/// `hates` or worse for; who stands within `joins_near` of one it is fond of,
/// that fights, takes its side, `joins` times in a hundred each second. Such a
/// brawl goes on for `lasts` ticks, half as long again at the most, unless a part
/// of somebody is left with less than `spent` hundredths; and nobody begins
/// another till `rests` ticks after. One brawling strikes every `brawl_every`
/// ticks, one that fights something of the wild every `strike_every`, and what is
/// of the wild as its breed does.
///
/// A blow is as hard as whoever strikes it can, `fists` and `pick_share` as a
/// tool's speed makes it more, or its breed's harm, by its move's power, half as
/// much or half as much again; `heft` grams of what one hits with or throws make
/// it one more. Of a hundred blows, `misses` land on nothing; one in `tells`
/// where it cannot be lived without, of a dwarf's against the wild one in
/// `wild_tells`, and of a creature's one in `beast_tells`. One struck staggers
/// `staggers` times in a hundred, and loses what it was about to do; always, if it
/// is thrown back against what it cannot pass, which hurts half as much again; and
/// what lies light where it stood or goes is knocked about (D-601).
///
/// Each means to do so much to the other (D-655): to tease, to hurt or to kill, by what
/// it is over, how it feels for the other, and its mood. It sets how hard it strikes and
/// with what, how long it goes on, and how much it bears before it has had enough; only
/// one that would kill strikes where it `tells`. One that means it less takes that in
/// after a moment, and comes to mean it as much, gives in or runs.
///
/// One that knows of a theft from it, and comes up to the thief (`tasks`), punishes it
/// with a blow or a few (D-657), and that is that, unless the thief strikes back.
///
/// Whoever was in a fight is `Shaken` by it (D-658), and so is who saw a deadly one: a
/// point less of it every `calms` ticks, and `comforts` fewer for each word of a friend.
///
/// One that has hated another by `plot_hate` and for `plot_lasted` ticks, over
/// `plot_turns` ill turns, and cares for others by `plot_cold` at the most, looks at it
/// every `plots_every` ticks, and `plots` times in a hundred makes up its mind to kill
/// that one (D-693). It bides its time, creeps up on it as `tasks` has it, and strikes
/// it, `plot_hard` times as hard as its fists do, if that one does not notice.
///
/// Whoever sees a brawl within `watch_near` lets its work be (D-600): `leaves` of a
/// hundred get away from it, fewer of the bold, children, the hurt and animals
/// always; the others stand about it and watch, out of its way, or cheer, at one
/// they cannot stand, and may go for that one too, half as often as a friend does.
/// Each is at it for `lingers` ticks after.
pub struct Fighting;

/// How many more of a hundred blows one with a single eye lands on nothing (D-620).
const ONE_EYED: u32 = 20;

/// How long a theft is not forgiven, in ticks, and how long till one that was not by hears
/// of it at the soonest (D-657).
const GRUDGES: u32 = 4500;
const HEARS: u32 = 300;
/// How long one tries to get away from where it fought, at the most (D-660).
const GETS_AWAY: u32 = 450;
/// How much more losing a part of it for good shakes one (D-658).
const MAIMS: u32 = 400;
/// How much one that saw a deadly fight is, and how shaken one is that is worth a word.
const SAW: u32 = 220;
const FRIGHT: u32 = 120;
const TOLD: u32 = 250;
/// For how long nobody in a brawl has had enough of it yet, in ticks.
const FIRST: u32 = 60;

/// The settings.
struct Rules {
    odds: u32,
    hates: i32,
    joins: u32,
    joins_near: u32,
    lasts: u32,
    spent: u32,
    rests: u32,
    brawl_every: u32,
    strike_every: u32,
    fists: u32,
    pick_share: u32,
    heft: u64,
    misses: u32,
    tells: [u32; 3],
    staggers: u32,
    fond: i32,
    watch_near: u32,
    leaves: u32,
    lingers: u32,
    bold: u32,
    calms: u64,
    comforts: u32,
    bounds: (i32, i32),
    malice: colony_core::plot::Malice,
    plots: (u32, u32),
    plot_hard: u32,
}

/// How far off those on one side still are in the fight, in tiles.
const NEAR: u32 = 7;
/// The ticks a thing thrown takes for each tile, and how light and how heavy a
/// thing is that one takes up to fight with, in grams.
const FLIES: u32 = 2;
/// The most that what lies about weighs to be knocked about, in grams.
const KNOCKED: u64 = 8000;
const HANDY: (u64, u64) = (150, 3000);

impl CpuKernel for Fighting {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        use colony_core::tuning::tuned;
        let rules = Rules {
            odds: tuned(kernel, "odds")?,
            hates: tuned(kernel, "hates")?,
            joins: tuned(kernel, "joins")?,
            joins_near: tuned(kernel, "joins_near")?,
            lasts: tuned(kernel, "lasts")?,
            spent: tuned(kernel, "spent")?,
            rests: tuned(kernel, "rests")?,
            brawl_every: tuned(kernel, "brawl_every")?,
            strike_every: tuned(kernel, "strike_every")?,
            fists: tuned(kernel, "fists")?,
            pick_share: tuned(kernel, "pick_share")?,
            heft: tuned::<u64>(kernel, "heft")?.max(1),
            misses: tuned(kernel, "misses")?,
            tells: [
                tuned(kernel, "tells")?,
                tuned(kernel, "wild_tells")?,
                tuned(kernel, "beast_tells")?,
            ],
            staggers: tuned(kernel, "staggers")?,
            fond: tuned(kernel, "fond")?,
            watch_near: tuned(kernel, "watch_near")?,
            leaves: tuned(kernel, "leaves")?,
            lingers: tuned(kernel, "lingers")?,
            bold: tuned(kernel, "bold")?,
            calms: tuned::<u64>(kernel, "calms")?.max(1),
            comforts: tuned(kernel, "comforts")?,
            bounds: (tuned(kernel, "width")?, tuned(kernel, "height")?),
            malice: colony_core::plot::Malice {
                hate: tuned(kernel, "plot_hate")?,
                turns: tuned(kernel, "plot_turns")?,
                lasted: tuned(kernel, "plot_lasted")?,
                cold: tuned(kernel, "plot_cold")?,
            },
            plots: (
                tuned::<u32>(kernel, "plots_every")?.max(1),
                tuned(kernel, "plots")?,
            ),
            plot_hard: tuned(kernel, "plot_hard")?,
        };
        let frailty = colony_core::aging::Frailty::of(|key| tuned(kernel, key))?;
        let reading = MeleeReads::of(kernel);
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let now = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        let (generations, frame) = (kernel.generations(), kernel.frame());
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let living = Living::shared(kernel.frame(), &links, reading.health, reading.vital);
        let catalogue = Catalogue::new(reading.kind, reading.stack, reading.edible, reading.digs);
        let thing = |slot: u32| entity(generations, slot);
        let draw = |who: u32, salt: u32| random_u32(seed, tick, who, salt);
        let in_hundred = |who: u32, salt: u32, odds: u32| draw(who, salt) % 100 < odds;
        let stands = |slot: u32| {
            let walker = Walker::read(reading.walker.get(slot)?);
            Some((walker.x, walker.y, walker.z))
        };
        let apart = |one: u32, other: u32| -> Option<u32> {
            let (a, b) = (stands(one)?, stands(other)?);
            (a.2 == b.2).then(|| a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)))
        };
        let asleep = |slot: u32| {
            let rest = reading.rest.get(slot).map(Rest::read);
            rest.is_some_and(|rest| rest.asleep)
        };
        // Grown, awake, alive, and one of the colony: who may brawl.
        let able = |slot: u32| {
            living.lives(slot)
                && reading.name.get(slot).is_some()
                && reading.youth.get(slot).is_none()
                && reading.species.get(slot).is_none()
                && !asleep(slot)
        };
        let sound = |slot: u32| -> Vec<u32> {
            let parts = links.parts_of(slot);
            let parts = parts.iter().copied();
            parts
                .filter(|&part| reading.health.get(part).is_some())
                .collect()
        };
        let done_in = |slot: u32| {
            let healths = sound(slot).into_iter();
            let mut healths = healths.filter_map(|part| reading.health.get(part).map(Health::read));
            healths.any(|it| it.amount.saturating_mul(100) < it.most.saturating_mul(rules.spent))
        };
        let warmth = |who: u32, whom: u32| {
            let rows = reading.regard.values.chunks(Regard::WORDS);
            let mut rows = rows.map(Regard::read);
            rows.find(|it| it.who.slot == who && it.whom.slot == whom)
                .map_or(0, |it| it.warmth)
        };
        let whole = |part: u32| {
            let health = reading.health.get(part).map(Health::read);
            health.is_none_or(|health| health.amount > 0)
        };
        let hands_of = |slot: u32| -> Vec<u32> {
            let parts = links.parts_of(slot);
            let hands = parts.iter().copied();
            hands
                .filter(|&part| reading.hand.get(part).is_some() && whole(part))
                .collect()
        };
        let beast = |slot: u32| reading.beast.get(slot).map(Beast::read);
        let bold = |slot: u32| {
            let temper = reading.temper.get(slot).map(Temper::read);
            temper.is_some_and(|it| it.work.saturating_add(it.care) >= rules.bold)
        };
        let mood = |slot: u32| reading.mood.get(slot).map_or(0, |it| Mood::read(it).level);
        // How whole the worst hurt part of one is, in hundredths.
        let worst = |slot: u32| {
            let healths = sound(slot).into_iter();
            let healths = healths.filter_map(|part| reading.health.get(part).map(Health::read));
            let shares = healths.filter_map(|it| {
                let amount = it.amount.saturating_mul(100);
                amount.checked_div(it.most)
            });
            shares.min().unwrap_or(0)
        };
        let Some(MeleeWrites {
            fighter: fighters,
            witness: witnesses,
            knock: knocks,
            harm: harms,
            shove: shoves,
            shaken,
            reckoning: reckonings,
            plot: plots,
            ..
        }) = MeleeWrites::of(kernel)
        else {
            return Err(1);
        };
        let mut all: BTreeMap<u32, Fighter> = fighters
            .entries()
            .map(|(slot, words)| (slot, Fighter::read(words)))
            .collect();
        let had: BTreeSet<u32> = all.keys().copied().collect();
        let mut commands: Vec<PluginCommand> = Vec::new();
        // What was knocked about last tick is where it came to lie.
        for &slot in knocks.slots {
            commands.push(PluginCommand::Remove {
                entity: thing(slot),
                write: MeleeWrites::knock,
            });
        }
        let on = |it: &Fighter| it.ended == 0;

        // Something of the wild that is at one, and one that fights it off: they
        // fight, and whoever else is at either with them.
        let hunts = entries(reading.dwarf).map(|(slot, words)| (slot, Mind::read(words)));
        let hunts =
            hunts.filter(|(_, mind)| mind.working && (mind.task == HUNT || mind.task == FIGHT));
        let hunts: Vec<(u32, u32)> = hunts
            .map(|(slot, mind)| (slot, mind.aid.slot))
            // Not one come up to the thief that stole from it (D-657).
            .filter(|&(slot, prey)| beast(slot).is_some() || beast(prey).is_some())
            .filter(|&(slot, prey)| living.lives(slot) && living.lives(prey))
            .collect();
        for (slot, prey) in hunts {
            let of = |slot: u32, all: &BTreeMap<u32, Fighter>| {
                let it = all.get(&slot).filter(|it| on(it));
                it.filter(|it| it.over == chronicle::ATTACKED)
                    .map(|it| it.fight)
            };
            let fight = of(slot, &all).or(of(prey, &all));
            let fight = fight.unwrap_or(now.wrapping_mul(1024).wrapping_add(slot % 1024));
            for (who, foe) in [(slot, prey), (prey, slot)] {
                let joined = of(who, &all) == Some(fight);
                let it = all.entry(who).or_default();
                if joined {
                    continue;
                }
                // What is fierce means to kill, and who fights it off as much.
                let fierce = [who, foe].into_iter().filter_map(beast);
                let fierce = fierce.fold(false, |all, it| all | it.fierce);
                let intent = if fierce { KILL } else { HURT };
                *it = Fighter {
                    fight,
                    side: reading
                        .species
                        .get(who)
                        .map_or(0, |words| Species::read(words).number),
                    over: chronicle::ATTACKED,
                    began: now,
                    foe: thing(foe),
                    // Not the very moment they meet.
                    ready: now.wrapping_add(draw(who, 60) % 12),
                    intent,
                    meant: intent,
                    ..Fighter::default()
                };
            }
            // Whoever goes for one is at that one.
            all.entry(slot).or_default().foe = thing(prey);
        }

        // What was done last tick that two come to blows over.
        let notes = reading.note.values.chunks(Note::WORDS).map(Note::read);
        for told in notes.filter(|note| note.when.wrapping_add(1) == now) {
            let Some((one, other)) = begins(&told) else {
                continue;
            };
            let quarrel = told.what == chronicle::ARGUED;
            let free = [one.slot, other.slot]
                .iter()
                .all(|slot| able(*slot) && !all.contains_key(slot));
            let comes = free
                && in_hundred(one.slot, 55, rules.odds)
                && apart(one.slot, other.slot).is_some_and(|it| it <= 2)
                && (!quarrel || warmth(one.slot, other.slot) <= rules.hates);
            if !comes {
                continue;
            }
            let fight = now.wrapping_mul(1024).wrapping_add(one.slot % 1024);
            for (side, who, foe) in [(1, one, other), (2, other, one)] {
                let it = Fighter {
                    fight,
                    side,
                    over: told.what,
                    began: now,
                    foe,
                    // Who begins it strikes first.
                    ready: now.wrapping_add(if side == 1 { 2 } else { 9 }),
                    ..Fighter::default()
                };
                all.insert(who.slot, it);
            }
            let told = note(one, chronicle::BRAWLED, other, now, 0);
            commands.push(PluginCommand::Spawn(vec![(
                MeleeWrites::note,
                told.to_words(),
            )]));
        }

        // A theft is known to whom it was from, if that one is by, or some time after
        // (D-657): then it is after the thief, to punish it. What it was to it is told
        // by all it owns.
        let thefts = reading.note.values.chunks(Note::WORDS).map(Note::read);
        let thefts = thefts.filter(|it| it.what == chronicle::STOLE);
        for theft in thefts.filter(|it| it.when.wrapping_add(1) == now) {
            let (robbed, thief) = (theft.other.slot, theft.who.slot);
            let goes = able(robbed) && able(thief);
            if !goes || !in_hundred(robbed, 66, if bold(robbed) { 95 } else { 70 }) {
                continue;
            }
            let worth = |kind: u32| {
                let kind = catalogue.entity(kind);
                let worth = kind.and_then(|kind| reading.worth.get(kind));
                worth.map_or(1, |words| Worth::read(words).coins)
            };
            let own = entries(reading.stack).filter(|&(item, _)| {
                let owner = reading.owner.get(item).map(Owner::read);
                let of = owner.map_or_else(|| links.root(item).0, |it| it.by.slot);
                of == robbed
            });
            let own = own.map(|(_, words)| Stack::read(words));
            let own = own
                .map(|it| worth(it.kind).saturating_mul(it.count))
                .fold(0, u32::saturating_add);
            let of = u32::try_from(theft.amount).unwrap_or(0).max(1);
            let share = of.saturating_mul(1000).checked_div(own.saturating_add(of));
            let by = apart(robbed, thief).is_some_and(|it| it <= rules.watch_near);
            let later = HEARS.saturating_add(draw(robbed, 67) % 900);
            let knows = now.saturating_add(if by { 8 } else { later });
            let it = Reckoning {
                of: theft.who,
                share: share.unwrap_or(0),
                knows,
                until: knows.saturating_add(GRUDGES),
            };
            commands.push(PluginCommand::Insert {
                entity: thing(robbed),
                write: MeleeWrites::reckoning,
                value: it.to_words(),
            });
        }
        let owed: Vec<(u32, Reckoning)> = reckonings
            .entries()
            .map(|(slot, words)| (slot, Reckoning::read(words)))
            .collect();
        for (slot, it) in owed {
            let thief = it.of.slot;
            let after = reading.dwarf.get(slot).map(Mind::read);
            let after = after.is_some_and(|mind| mind.task == FIGHT && mind.aid == it.of);
            let meets = after && able(slot) && able(thief);
            let meets = meets && apart(slot, thief).is_some_and(|far| far <= 1);
            let fights = all.get(&slot).is_some_and(on) || all.get(&thief).is_some_and(on);
            if meets && !fights {
                let (intent, deals) = punishes(it.share, draw(slot, 68));
                let fight = now.wrapping_mul(1024).wrapping_add(slot % 1024);
                let one = Fighter {
                    fight,
                    side: 1,
                    over: chronicle::STOLE,
                    began: now,
                    foe: it.of,
                    ready: now.wrapping_add(4),
                    intent,
                    meant: intent,
                    way: PUNISHES,
                    deals,
                    ..Fighter::default()
                };
                let other = Fighter {
                    side: 2,
                    foe: thing(slot),
                    way: TAKES,
                    deals: 0,
                    ..one
                };
                all.extend([(slot, one), (thief, other)]);
                let told = note(thing(slot), chronicle::PUNISHED, it.of, now, 0);
                commands.push(PluginCommand::Spawn(vec![(
                    MeleeWrites::note,
                    told.to_words(),
                )]));
            }
            if meets || !living.lives(thief) || now >= it.until {
                commands.push(PluginCommand::Remove {
                    entity: thing(slot),
                    write: MeleeWrites::reckoning,
                });
            }
        }

        // Those that plot to kill another (D-693): one makes up its mind, now and then.
        let told_of = |who: u32, what: u32, other: u32, amount: u32| {
            let amount = i32::try_from(amount).unwrap_or(i32::MAX);
            let told = note(thing(who), what, thing(other), now, amount);
            PluginCommand::Spawn(vec![(MeleeWrites::note, told.to_words())])
        };
        let regards = || {
            reading
                .regard
                .values
                .chunks(Regard::WORDS)
                .map(Regard::read)
        };
        let (every, odds) = rules.plots;
        let broods = |slot: u32| {
            now.wrapping_add(slot.wrapping_mul(131))
                .is_multiple_of(every)
        };
        for (who, _) in entries(reading.name).filter(|&(slot, _)| broods(slot) && able(slot)) {
            let care = reading.temper.get(who).map(Temper::read);
            let care = care.map_or(u32::MAX, |it| it.care);
            let whom = regards()
                .filter(|it| it.who.slot == who && able(it.whom.slot))
                .filter(|it| rules.malice.would(it, care, now))
                .min_by_key(|it| (it.warmth, it.whom.slot));
            let Some(whom) = whom.filter(|_| in_hundred(who, 74, odds)) else {
                continue;
            };
            if value_mut(plots, who).is_some() {
                continue;
            }
            let from = now.saturating_add(every);
            let plot = Plot {
                of: whom.whom,
                since: now.max(1),
                from,
                until: from.saturating_add(every.saturating_mul(12)),
                ..Plot::default()
            };
            commands.push(PluginCommand::Insert {
                entity: thing(who),
                write: MeleeWrites::plot,
                value: plot.to_words(),
            });
            commands.push(told_of(who, chronicle::PLOTTED, whom.whom.slot, 0));
        }
        for (who, words) in plots.entries() {
            let mut plot = Plot::read(words);
            let of = plot.of.slot;
            let lives = living.lives(of) && thing(of) == plot.of;
            let sees = |slot: u32| {
                let near = apart(slot, of).is_some_and(|it| it <= rules.watch_near);
                slot != who && slot != of && near && able(slot)
            };
            let eyes = || {
                let all = entries(reading.name).filter(|&(slot, _)| sees(slot));
                u32::try_from(all.count()).unwrap_or(u32::MAX)
            };
            let mut over = !living.lives(who);
            if plot.struck == 0 && !over {
                let fights = [who, of].iter().any(|slot| all.get(slot).is_some_and(on));
                let mind = reading.dwarf.get(who).map(Mind::read);
                let creeps = mind.is_some_and(|it| it.task == CREEP && it.aid == plot.of);
                // It lets it go as it hates that one less, or for want of a chance.
                let hates = warmth(who, of) <= rules.malice.hate / 2;
                over = !lives || !hates || now >= plot.until;
                let far = apart(who, of).filter(|_| creeps && !fights && !over);
                let wakes = able(of) && far.is_some_and(|it| it <= NOTICES && it > 1);
                let noticed = wakes && tick.is_multiple_of(8) && in_hundred(of, 75, 12);
                let strikes = far.is_some_and(|it| it <= 1);
                if noticed || strikes {
                    let fight = now.wrapping_mul(1024).wrapping_add(who % 1024);
                    let one = Fighter {
                        fight,
                        side: 1,
                        over: chronicle::AMBUSHED,
                        began: now,
                        foe: plot.of,
                        ready: now.wrapping_add(8),
                        intent: KILL,
                        meant: KILL,
                        ..Fighter::default()
                    };
                    // What it is in for the other takes in as it comes to.
                    let other = Fighter {
                        side: 2,
                        foe: thing(who),
                        ready: now.wrapping_add(if noticed { 8 } else { 22 }),
                        intent: 0,
                        meant: 0,
                        ..one
                    };
                    all.extend([(who, one), (of, other)]);
                    (plot.struck, plot.seen) = (now.max(1), eyes());
                    plot.creeps = false;
                    let unawares = u32::from(!noticed);
                    commands.push(told_of(who, chronicle::AMBUSHED, of, unawares));
                }
                if strikes && !noticed {
                    // The first blow, which that one never saw come: as often as not
                    // where it cannot be lived without.
                    let hands = hands_of(who);
                    let held = hands.iter().find_map(|&hand| links.held_by(hand));
                    let heavy = held.map(|item| catalogue.weight(item).checked_div(rules.heft));
                    let heavy = u32::try_from(heavy.flatten().unwrap_or(0)).unwrap_or(0);
                    let hard = rules.fists.saturating_add(heavy);
                    let hard = hard.saturating_mul(rules.plot_hard);
                    let hard = hard.saturating_mul((draw(who, 76) % 51).saturating_add(75)) / 100;
                    let parts = sound(of).into_iter();
                    let (vital, spared): (Vec<u32>, Vec<u32>) =
                        parts.partition(|&part| reading.vital.get(part).is_some());
                    let part = lands(&spared, &vital, draw(who, 77), 2);
                    let harm = part.and_then(|part| value_mut(harms, part));
                    harm.into_iter().for_each(|words| {
                        let amount = Harm::read(words).amount.saturating_add(hard);
                        Harm { amount }.write(words);
                    });
                    let it = all.entry(who).or_default();
                    (it.struck, it.harm) = (1, hard);
                    let it = all.entry(of).or_default();
                    (it.hit, it.taken) = (now.max(1), hard);
                } else if plot.struck == 0 && plot.creeps && !creeps && !over {
                    // It was not alone any more, or awoke: another time.
                    plot.from = now.saturating_add(AGAIN);
                    let told = note(thing(who), chronicle::CALLED_OFF, plot.of, now, 0);
                    let known = chronicle::known(reading.note, &told, every);
                    commands.extend((!known).then(|| told_of(who, told.what, of, 0)));
                }
                plot.creeps = creeps && plot.struck == 0;
            } else {
                // Found out, or not.
                if now.wrapping_sub(plot.struck) < SPEAKS / 2 {
                    plot.seen = plot.seen.max(eyes());
                }
                let told = |seen: u32| told_of(who, chronicle::ACCUSED, of, seen.max(1));
                let fate = (!over).then(|| fate(&plot, lives, now));
                match fate.unwrap_or(Fate::Over) {
                    Fate::Waits => {}
                    Fate::Told => {
                        plot.told = true;
                        commands.push(told(plot.seen));
                    }
                    Fate::Killed => {
                        over = true;
                        commands.push(told_of(who, chronicle::MURDERED, of, plot.seen));
                        let known = plot.told || plot.seen > 0;
                        if known && !plot.told {
                            commands.push(told(plot.seen));
                        }
                        // Nobody saw: whoever held it the dearest thinks it was the
                        // one that hated it the most, right or wrong.
                        let felt: Vec<(u32, i32)> = regards()
                            .filter(|it| it.whom.slot == of && it.who.slot != of)
                            .filter(|it| living.lives(it.who.slot))
                            .map(|it| (it.who.slot, it.warmth))
                            .collect();
                        let dear = felt.iter().filter(|it| it.1 >= rules.fond && it.0 != who);
                        let dear = dear.max_by_key(|&&(slot, warm)| (warm, slot));
                        let thinks = dear.filter(|_| !known).and_then(|&(slot, _)| {
                            Some((slot, colony_core::plot::suspect(&felt, &[slot])?))
                        });
                        commands.extend(
                            thinks.map(|(slot, whom)| told_of(slot, chronicle::SUSPECTED, whom, 0)),
                        );
                    }
                    Fate::Over => over = true,
                }
            }
            plot.write(words);
            commands.extend(over.then(|| PluginCommand::Remove {
                entity: thing(who),
                write: MeleeWrites::plot,
            }));
        }

        let mut by_it: BTreeMap<u32, Witness> = witnesses
            .entries()
            .map(|(slot, words)| (slot, Witness::read(words)))
            .collect();
        let gaped: BTreeSet<u32> = by_it.keys().copied().collect();

        // Friends of those who brawl take their side, once a second; and some of
        // those who cheer go for the one they cannot stand.
        if tick.is_multiple_of(15) {
            let brawls = all
                .iter()
                .filter(|(_, it)| on(it) && it.over != chronicle::ATTACKED);
            let brawls: Vec<(u32, Fighter)> = brawls.map(|(&slot, &it)| (slot, it)).collect();
            let fonder = |who: u32, friend: u32, of: &Fighter| {
                let foes = brawls
                    .iter()
                    .filter(|(_, it)| it.fight == of.fight && it.side != of.side);
                let foes = foes.map(|(foe, _)| warmth(who, *foe)).max().unwrap_or(0);
                warmth(who, friend).saturating_sub(foes.max(0))
            };
            let by = entries(reading.name).map(|(slot, _)| slot);
            let by: Vec<u32> = by
                .filter(|&slot| able(slot) && !all.contains_key(&slot))
                // Not one that gets away from it.
                .filter(|slot| by_it.get(slot).is_none_or(|it| it.does != LEAVES))
                .collect();
            for who in by {
                let dear = brawls.iter().filter(|(friend, _)| {
                    apart(who, *friend).is_some_and(|it| it <= rules.joins_near)
                });
                // By how much fonder it is of that one than of any it fights.
                let dear = dear.map(|(friend, it)| (fonder(who, *friend, it), *friend, *it));
                let dear = dear.max_by_key(|&(warm, friend, _)| (warm, friend));
                let Some((warm, _, of)) = dear else { continue };
                let other = |of: &Fighter| {
                    let mut all = brawls.iter();
                    all.find(|(_, it)| it.fight == of.fight && it.side != of.side)
                        .copied()
                };
                let cheers = by_it.get(&who).is_some_and(|it| it.does == CHEERS);
                let sick = brawls.iter().filter(|(foe, _)| {
                    let near = apart(who, *foe).is_some_and(|it| it <= rules.joins_near);
                    near && warmth(who, *foe) <= rules.hates
                });
                // With the side of the one against that one.
                let sick = sick.filter_map(|foe| Some((other(&foe.1)?.1, *foe))).next();
                let (of, foe) = if warm >= rules.fond && in_hundred(who, 56, rules.joins) {
                    (of, other(&of))
                } else if let Some((of, foe)) =
                    sick.filter(|_| cheers && in_hundred(who, 62, rules.joins / 2))
                {
                    (of, Some(foe))
                } else {
                    continue;
                };
                all.insert(
                    who,
                    Fighter {
                        foe: foe.map_or(Entity::NONE, |(foe, _)| thing(foe)),
                        act: 0,
                        what: Entity::NONE,
                        ready: now.wrapping_add(6),
                        struck: 0,
                        harm: 0,
                        hit: 0,
                        intent: 0,
                        meant: 0,
                        rose: 0,
                        way: BRAWLS,
                        deals: 0,
                        taken: 0,
                        ..of
                    },
                );
            }
        }

        // What each means to do (D-655), as it comes to it; and what it makes of how the
        // others mean it, a moment later.
        for (&slot, it) in all.iter_mut().filter(|(_, it)| on(it) && it.intent == 0) {
            let warm = warmth(slot, it.foe.slot);
            let roll = draw(slot, 70);
            it.intent = intends(it.over, warm, mood(slot), bold(slot), roll);
            it.meant = it.intent;
            it.sees = now.wrapping_add(20).wrapping_add(draw(slot, 71) % 30);
        }
        let means: Vec<(u32, u32, u32)> = all
            .values()
            .filter(|it| on(it) && it.way == BRAWLS)
            .map(|it| (it.fight, it.side, it.intent))
            .collect();
        for (&slot, it) in all
            .iter_mut()
            .filter(|(_, it)| on(it) && it.way == BRAWLS && it.over != chronicle::ATTACKED)
        {
            let theirs = means
                .iter()
                .filter(|its| its.0 == it.fight && its.1 != it.side);
            let theirs = theirs.map(|its| its.2).max().unwrap_or(0);
            let roll = draw(slot, 72);
            if now >= it.sees && it.intent < theirs {
                it.way = answers(theirs, bold(slot), roll);
                it.sees = now.wrapping_add(30);
                if it.way == BRAWLS {
                    (it.intent, it.rose) = (theirs, now);
                }
            }
            // It has had enough; not before it knows what it is in for, nor at once.
            let look = now.wrapping_add(slot).is_multiple_of(8);
            let knows = it.intent >= theirs && now.wrapping_sub(it.began) >= FIRST;
            let fed_up = look && knows && it.taken > 0;
            if fed_up && worst(slot) < bears(it.intent, bold(slot)) {
                it.way = if roll.is_multiple_of(3) { RUNS } else { YIELDS };
            }
            // One that would have killed lets one that has given in be, sooner or later.
            let care = reading
                .temper
                .get(slot)
                .map_or(0, |it| Temper::read(it).care);
            let spares = it.intent == KILL && theirs == 0;
            if spares && look && draw(slot, 73) % 2000 < care {
                it.intent = HURT;
            }
        }

        // Which fights are over: a brawl that has gone on long enough, or in which
        // somebody is badly hurt; and any with one side alone left near.
        let ids: BTreeSet<u32> = all
            .values()
            .filter(|it| on(it))
            .map(|it| it.fight)
            .collect();
        let mut over: BTreeSet<u32> = BTreeSet::new();
        for id in ids {
            let its = all.iter().filter(|(_, it)| on(it) && it.fight == id);
            let its: Vec<(u32, Fighter)> = its.map(|(&slot, &it)| (slot, it)).collect();
            let brawl = its.iter().any(|(_, it)| it.over != chronicle::ATTACKED);
            // One struck in its sleep has a moment to wake (D-693).
            let wakes = its
                .iter()
                .any(|(_, it)| it.over == chronicle::AMBUSHED && now.wrapping_sub(it.began) < 6);
            let stand = |slot: u32| living.lives(slot) && (!brawl || wakes || able(slot));
            let meet = its.iter().any(|&(one, a)| {
                its.iter().any(|&(other, b)| {
                    let near = apart(one, other).is_some_and(|it| it <= NEAR);
                    a.side != b.side && near && stand(one) && stand(other)
                })
            });
            let began = its.iter().map(|(_, it)| it.began).min().unwrap_or(now);
            // Some go on longer than others.
            let more = random_u32(seed, u64::from(began), id, 51);
            let more = more.checked_rem(rules.lasts / 2).unwrap_or(0);
            // The longer the worse it is meant (D-655).
            let top = its.iter().filter(|(_, it)| it.way <= PUNISHES);
            let top = top.map(|(_, it)| it.intent).max().unwrap_or(0);
            let most = rules.lasts.saturating_add(more);
            let most = most.saturating_mul(measure(top).1) / 100;
            let long = now.wrapping_sub(began) >= most;
            // One that would kill stops for nothing but that; the others as soon as
            // somebody is badly hurt, or nobody of one side is at it any more.
            let hurt = its.iter().any(|&(slot, _)| done_in(slot));
            let sides: BTreeSet<u32> = its.iter().map(|(_, it)| it.side).collect();
            let gave = sides.iter().any(|&side| {
                let mut own = its.iter().filter(|(_, it)| it.side == side);
                own.all(|(_, it)| it.way >= YIELDS || it.way == PUNISHES && it.deals == 0)
            });
            let hurt = top < KILL && (hurt || gave);
            over.extend((!meet || brawl && (long || hurt)).then_some(id));
        }
        for it in all
            .values_mut()
            .filter(|it| on(it) && over.contains(&it.fight))
        {
            (it.ended, it.act) = (now.max(1), 0);
        }
        // And what they leave in those who were in them (D-658), and in those who saw one
        // in which somebody would have killed, or was badly hurt.
        let mut shocks: Vec<(u32, Entity, u32, bool)> = Vec::new();
        for &id in &over {
            let its = all.iter().filter(|(_, it)| it.fight == id);
            let its: Vec<(u32, Fighter)> = its.map(|(&slot, &it)| (slot, it)).collect();
            let top = its.iter().map(|(_, it)| it.intent).max().unwrap_or(0);
            let took = |side: u32, own: bool| {
                let side = its.iter().filter(|(_, it)| (it.side == side) == own);
                side.map(|(_, it)| it.taken).fold(0, u32::saturating_add)
            };
            for (slot, it) in &its {
                let lost = it.way >= YIELDS || took(it.side, true) > took(it.side, false);
                let much = shock(it.intent, it.taken, lost);
                // A punishment dealt out shakes nobody that dealt it.
                let much = if it.way == PUNISHES { 0 } else { much };
                // One that got away from a creature whole has had a fright, and no more.
                let fright = it.over == chronicle::ATTACKED && it.taken == 0;
                let much = if fright { FRIGHT } else { much };
                shocks.push((*slot, it.foe, much, lost));
            }
            let grave = top == KILL || its.iter().any(|&(slot, _)| done_in(slot));
            let saw = witnesses
                .entries()
                .map(|(slot, it)| (slot, Witness::read(it)));
            let saw = saw.filter(|(_, it)| grave && it.fight == id);
            shocks.extend(saw.map(|(slot, _)| (slot, Entity::NONE, SAW, false)));
        }
        // To lose a part of it for good, the more.
        let notes = reading.note.values.chunks(Note::WORDS).map(Note::read);
        let notes: Vec<Note> = notes
            .filter(|it| it.when.wrapping_add(1) == now)
            .filter(|it| (chronicle::LOST_EYE..=chronicle::LOST_FOOT).contains(&it.what))
            .collect();
        shocks.extend(
            notes
                .iter()
                .map(|it| (it.who.slot, Entity::NONE, MAIMS, false)),
        );
        let mut shook: BTreeMap<u32, Shaken> = shaken
            .entries()
            .map(|(slot, words)| (slot, Shaken::read(words)))
            .collect();
        let was: BTreeSet<u32> = shook.keys().copied().collect();
        for (slot, foe, much, lost) in shocks {
            let at = stands(slot).filter(|_| much > 0 && able(slot));
            let Some((x, y, z)) = at else { continue };
            let it = shook.entry(slot).or_insert(Shaken {
                foe: Entity::NONE,
                ..Shaken::default()
            });
            it.depth = deepens(it.depth, much);
            it.most = it.depth;
            it.lost |= lost;
            (it.x, it.y, it.z, it.since) = (x, y, z, now.max(1));
            if foe != Entity::NONE {
                // It goes off first (D-660), and then nurses what hurts.
                (it.foe, it.off) = (foe, 0);
            } else if it.off == 0 && it.foe == Entity::NONE {
                it.off = now.max(1);
            }
        }
        // It wears off, and a word of a friend helps.
        let words = reading.heard.values.chunks(Heard::WORDS).map(Heard::read);
        let words: Vec<(u32, Entity)> = words
            .filter(|it| it.topic == CHAT_TALK && now.wrapping_sub(it.said) == 2)
            .filter(|it| shook.contains_key(&it.who.slot))
            .filter(|it| warmth(it.who.slot, it.speaker.slot) >= rules.fond)
            .map(|it| (it.who.slot, it.speaker))
            .collect();
        for (slot, friend) in words {
            let it = shook.entry(slot).or_default();
            it.depth = it.depth.saturating_sub(rules.comforts);
            let told = note(thing(slot), chronicle::COMFORTED, friend, now, 0);
            let known = chronicle::known(reading.note, &told, 3600);
            let told = (!known && it.most >= TOLD).then(|| told.to_words());
            commands.extend(told.map(|it| PluginCommand::Spawn(vec![(MeleeWrites::note, it)])));
        }
        for (&slot, it) in &mut shook {
            let calms = tick.is_multiple_of(rules.calms);
            it.depth = it.depth.saturating_sub(u32::from(calms));
            let away = stands(slot).is_none_or(|(x, y, z)| {
                z != it.z || x.abs_diff(it.x).max(y.abs_diff(it.y)) >= AVOIDS
            });
            let long = now.wrapping_sub(it.since) >= GETS_AWAY;
            if it.off == 0 && (away || long) {
                it.off = now;
            }
            let entity = thing(slot);
            if it.depth == 0 || !living.lives(slot) {
                let write = MeleeWrites::shaken;
                commands.extend(
                    was.contains(&slot)
                        .then_some(PluginCommand::Remove { entity, write }),
                );
            } else if was.contains(&slot) {
                let words = value_mut(shaken, slot);
                words.into_iter().for_each(|words| it.write(words));
            } else {
                commands.push(PluginCommand::Insert {
                    entity,
                    write: MeleeWrites::shaken,
                    value: it.to_words(),
                });
            }
        }

        let push = |shoves: &mut WriteColumn<'_>, slot: u32, by: (i32, i32)| {
            let words = value_mut(shoves, slot);
            words.into_iter().for_each(|words| {
                let had = Shove::read(words);
                let (dx, dy) = (had.dx.saturating_add(by.0), had.dy.saturating_add(by.1));
                Shove { dx, dy, ..had }.write(words);
            });
        };

        // Those by a brawl (D-600).
        let brawls = all
            .iter()
            .filter(|(_, it)| on(it) && it.over != chronicle::ATTACKED);
        let brawls: Vec<(u32, u32, Spot)> = brawls
            .filter_map(|(&slot, it)| Some((slot, it.fight, stands(slot)?)))
            .collect();
        // Where there is a floor to step on, and nobody on it.
        let fights = all.values().any(on);
        let sight = fights.then(|| {
            let (chunks, solids, tiles) = (reading.chunk, reading.solid, reading.tile);
            let ground = (chunks, solids, tiles, reading.size, reading.air);
            colony_core::feel::Sight::new(frame, ground, rules.bounds, rules.watch_near)
        });
        let place = |slot: u32| -> Option<Spot> {
            let at = Tile::read(reading.tile.get(slot)?);
            Some((at.x, at.y, at.z))
        };
        let bodies = entries(reading.walker).map(|(_, words)| Walker::read(words));
        let taken: BTreeSet<Spot> = bodies
            .filter(|_| fights)
            .map(|it| (it.x, it.y, it.z))
            .collect();
        // What is built where it stands, and what hangs or is spread out there,
        // is no loose thing to knock about or snatch up (D-717).
        let built = |item: u32| {
            let columns = [
                reading.door,
                reading.bed,
                reading.wall,
                reading.torch,
                reading.coffer,
                reading.basin,
                reading.pump,
                reading.pipe,
                reading.valve,
                reading.workshop,
            ];
            let flat = reading.fitted.get(item).map(colony_core::Fitted::read);
            columns.iter().any(|column| column.get(item).is_some())
                || flat.is_some_and(|put| colony_core::fittings::lies_flat(put.fitting))
        };
        let floor = |at: Spot| sight.as_ref().is_some_and(|sight| sight.floor(at));
        if let Some(sight) = sight.as_ref().filter(|_| !brawls.is_empty()) {
            for (who, _) in entries(reading.dwarf) {
                let fights = all.get(&who).is_some_and(on);
                let fierce = beast(who).is_some_and(|it| it.fierce);
                if fights || fierce || !living.lives(who) || asleep(who) {
                    by_it.remove(&who);
                    continue;
                }
                let Some(here) = stands(who) else { continue };
                let near = brawls.iter().filter(|(.., at)| sight.sees(here, *at));
                let near = near.filter_map(|&(foe, fight, _)| Some((apart(who, foe)?, foe, fight)));
                let Some((far, foe, fight)) = near.min() else {
                    continue;
                };
                let had = by_it.get(&who).filter(|it| it.fight == fight);
                let does = had.map_or_else(
                    || {
                        let by = Bystander {
                            frail: reading.name.get(who).is_none()
                                || reading.youth.get(who).is_some()
                                || reading.species.get(who).is_some()
                                || done_in(who),
                            bold: bold(who),
                            dear: {
                                let warm = brawls.iter().filter(|it| it.1 == fight);
                                let warm = warm.map(|it| warmth(who, it.0));
                                let (least, most) =
                                    warm.fold((i32::MAX, 0), |(a, b), it| (a.min(it), b.max(it)));
                                most.saturating_sub(least.max(0)) >= rules.fond
                            },
                            hates: brawls
                                .iter()
                                .any(|it| it.1 == fight && warmth(who, it.0) <= rules.hates),
                        };
                        by.does(draw(who, 63), rules.leaves)
                    },
                    |had| had.does,
                );
                let it = Witness {
                    fight,
                    does,
                    of: thing(foe),
                    until: now.wrapping_add(rules.lingers),
                };
                by_it.insert(who, it);
                let still = reading
                    .walker
                    .get(who)
                    .is_some_and(|words| Walker::read(words).wait == 0);
                let leaves = does == LEAVES;
                // Out of its way; or a little nearer, to see.
                let nearer = !leaves && far > 3 && draw(who, 64) % 4 == 0;
                if still && (leaves || far < 2 || nearer) {
                    let open = |(x, y): (i32, i32)| {
                        let at = (x, y, here.2);
                        sight.floor(at) && !taken.contains(&at)
                    };
                    let from: Vec<(i32, i32)> = brawls
                        .iter()
                        .filter(|(.., at)| at.2 == here.2)
                        .map(|(.., at)| (at.0, at.1))
                        .collect();
                    let way = step((here.0, here.1), &from, nearer, &open);
                    way.into_iter().for_each(|way| push(shoves, who, way));
                }
            }
        }
        by_it.retain(|_, it| it.until.wrapping_sub(now) < u32::MAX / 2 && it.until != now);

        // Each does what it is at, and then takes up something else.
        let slots: Vec<(u32, Fighter)> = all
            .iter()
            .filter(|(_, it)| on(it))
            .map(|(&slot, &it)| (slot, it))
            .collect();
        let sides: BTreeMap<u32, Fighter> = all
            .iter()
            .filter(|(_, it)| on(it))
            .map(|(&slot, &it)| (slot, it))
            .collect();
        // Each blow that lands: on whom, by whom, how hard, and with what.
        let mut blows: Vec<(u32, u32, u32, Move)> = Vec::new();
        for (slot, mut it) in slots {
            let wild = beast(slot);
            let brawl = it.over != chronicle::ATTACKED;
            // The one it is at, while that stands by; else the nearest of another
            // side.
            let foes = sides
                .iter()
                .filter(|(_, its)| its.fight == it.fight && its.side != it.side);
            let foes = foes.filter(|&(&foe, _)| living.lives(foe));
            // One that has given in, or runs, is let be but by one that would kill it.
            let foes = foes.filter(|(_, its)| its.way < YIELDS || it.intent == KILL || !brawl);
            let foes = foes.filter_map(|(&foe, _)| Some((apart(slot, foe)?, foe)));
            let near = foes.min_by_key(|&(far, foe)| (far > 1 || thing(foe) != it.foe, far, foe));
            let Some((far, foe)) = near.filter(|_| living.lives(slot)) else {
                it.act = 0;
                all.insert(slot, it);
                continue;
            };
            it.foe = thing(foe);
            let (here, there) = (
                stands(slot).unwrap_or_default(),
                stands(foe).unwrap_or_default(),
            );
            let toward = (
                there.0.saturating_sub(here.0).signum(),
                there.1.saturating_sub(here.1).signum(),
            );
            let hands = hands_of(slot);
            let held = hands
                .iter()
                .find_map(|&hand| Some((hand, links.held_by(hand)?)));
            let tool = |item: u32| {
                let kind = catalogue.kind(item).and_then(|kind| catalogue.entity(kind));
                catalogue.digs(item).is_some()
                    || kind.is_some_and(|kind| reading.tool.get(kind).is_some())
            };
            let handy = |item: u32| (HANDY.0..=HANDY.1).contains(&catalogue.weight(item));
            let act = numbered(it.act);
            // Headlong, it is on its way till it lands.
            let still = reading
                .walker
                .get(slot)
                .is_none_or(|words| Walker::read(words).wait == 0);
            let flies = it.act == moves::TACKLE + 1 && now < it.lands;
            if flies && far > 1 && still {
                push(shoves, slot, toward);
            }
            // It lands now; its hands take up and throw what they do by themselves.
            let hits = act.filter(|act| act.strikes && act.number != moves::THROW + 1);
            let hits = hits.filter(|act| now == it.lands && far <= act.reach.max(1));
            if let Some(act) = hits {
                let arm = wild.map_or_else(
                    || {
                        let years = reading.age.get(slot);
                        let years = years.map_or(0, |words| Age::read(words).years);
                        let lost = reading.maimed.get(slot).map(Maimed::read);
                        let able = colony_core::injury::handed(lost, frailty.vigour(years));
                        nature::paced(rules.fists, able)
                    },
                    |wild| wild.harm,
                );
                let swings = [moves::SWING + 1, moves::SPIN + 1].contains(&act.number);
                let with = held.filter(|_| swings);
                let more = with.map_or(0, |(_, item)| {
                    let sharp = catalogue.digs(item).unwrap_or(0);
                    let sharp = sharp.checked_div(rules.pick_share).unwrap_or(0);
                    let heavy = catalogue.weight(item).checked_div(rules.heft);
                    let heavy = u32::try_from(heavy.unwrap_or(0)).unwrap_or(0);
                    // Whom it does not mean to kill it does not strike as hard as it can.
                    let of = sharp.max(heavy);
                    if it.intent < KILL { of / 2 } else { of }
                });
                // All the way round, it strikes every foe beside it.
                let round = act.number == moves::SPIN + 1;
                let others = sides
                    .iter()
                    .filter(|(_, its)| round && its.fight == it.fight);
                let others = others.filter(|(_, its)| its.side != it.side && its.way < YIELDS);
                let others = others.map(|(&other, _)| other);
                let others = others.filter(|&other| other != foe);
                let others = others.filter(|&other| apart(slot, other).is_some_and(|it| it <= 1));
                let whom: BTreeSet<u32> = others.chain([foe]).collect();
                blows.extend(
                    whom.iter()
                        .map(|&it| (slot, it, arm.saturating_add(more), act)),
                );
                it.deals = it.deals.saturating_sub(1);
            }
            // What it threw strikes whom it was thrown at, if that is still near.
            let flown = act.filter(|act| act.number == moves::THROW + 1 && now == it.until);
            if let Some(act) = flown {
                let heavy = catalogue.weight(it.what.slot).checked_div(rules.heft);
                let heavy = u32::try_from(heavy.unwrap_or(0)).unwrap_or(0);
                let hard = (rules.fists / 2).saturating_add(heavy);
                blows.extend((far <= act.reach).then_some((slot, foe, hard, act)));
            }
            if act.is_some() && now < it.until {
                all.insert(slot, it);
                continue;
            }
            // One that has given in, or takes its punishment, stands there; one that runs
            // gets away from all of them.
            if it.way >= TAKES || it.way == PUNISHES && it.deals == 0 {
                it.act = 0;
                if it.way == RUNS && still {
                    let from = sides
                        .iter()
                        .filter(|(_, its)| its.fight == it.fight && its.side != it.side);
                    let from = from.filter_map(|(&foe, _)| stands(foe));
                    let from: Vec<(i32, i32)> = from
                        .filter(|at| at.2 == here.2)
                        .map(|at| (at.0, at.1))
                        .collect();
                    let open = |(x, y): (i32, i32)| {
                        let at = (x, y, here.2);
                        floor(at) && !taken.contains(&at)
                    };
                    let way = step((here.0, here.1), &from, false, &open);
                    way.into_iter().for_each(|way| push(shoves, slot, way));
                }
                all.insert(slot, it);
                continue;
            }
            // Something else, then.
            let every = wild.map_or(
                if brawl {
                    rules.brawl_every
                } else {
                    rules.strike_every
                },
                |wild| wild.every,
            );
            let lying = || {
                let things = reading.stack.slots.iter().copied();
                let by = things.filter(|&item| {
                    let loose = links.of(item).is_some_and(|link| link.how == LOOSE);
                    // Its own, or nobody's: it is no thief for it.
                    let owner = reading.owner.get(item).map(Owner::read);
                    let may = owner.is_none_or(|it| it.by == Entity::NONE || it.by.slot == slot);
                    let one = catalogue.kind(item).map_or(0, |kind| catalogue.each(kind));
                    loose && may && !built(item) && (HANDY.0..=HANDY.1).contains(&one)
                });
                by.filter(|&item| {
                    place(item).is_some_and(|at| {
                        let near = at.0.abs_diff(here.0).max(at.1.abs_diff(here.1)) <= 1;
                        near && at.2 == here.2
                    })
                })
                .min()
            };
            let throws = held.filter(|&(_, item)| brawl && handy(item) && !tool(item));
            let armed = held.filter(|&(_, item)| tool(item));
            // Only one who brawls takes things up: against the wild it has its
            // pick.
            let finds = (brawl && it.way == BRAWLS && held.is_none() && hands.len() >= 2)
                .then(lying)
                .flatten();
            let has = |column: ColumnRef<'_>| {
                let parts = links.parts_of(slot);
                parts
                    .iter()
                    .any(|&part| column.get(part).is_some() && whole(part))
            };
            let body = Body {
                hands: u32::try_from(hands.len()).unwrap_or(0),
                free: held.is_none(),
                foot: has(reading.foot),
                mouth: has(reading.mouth),
                armed: armed.is_some(),
                throws: throws.is_some(),
                finds: finds.is_some(),
                apart: far,
                ready: now.wrapping_sub(it.ready) < u32::MAX / 2,
                steps: brawl && still && it.way == BRAWLS,
                intent: it.intent,
            };
            // A breath between one thing and the next, on its guard; the longer
            // while it is not ready to strike.
            let breath = match (body.ready, brawl) {
                (true, true) => 1,
                (false, true) => 3,
                (true, _) => 2,
                _ => 8,
            };
            let next = body.picks(draw(slot, 57));
            let next = next.filter(|_| draw(slot, 58).is_multiple_of(breath));
            let Some(next) = next else {
                it.act = 0;
                // Too far off to do anything, one who brawls goes nearer; and off the
                // other's tile.
                if brawl && far > 1 && still {
                    push(shoves, slot, toward);
                } else if far == 0 && still {
                    let open = |(x, y): (i32, i32)| {
                        let at = (x, y, here.2);
                        floor(at) && !taken.contains(&at)
                    };
                    let about = (there.0, there.1);
                    let way = round((here.0, here.1), about, draw(slot, 61), &open);
                    way.into_iter().for_each(|way| push(shoves, slot, way));
                }
                all.insert(slot, it);
                continue;
            };
            let flies = if next.number == moves::THROW + 1 {
                far.saturating_mul(FLIES)
            } else {
                0
            };
            it.act = next.number;
            it.since = now;
            it.lands = now.wrapping_add(next.lands);
            it.until = it.lands.wrapping_add(next.after.max(flies));
            it.what = match next.number.saturating_sub(1) {
                moves::GRAB => finds.map_or(Entity::NONE, thing),
                moves::THROW => throws.map_or(Entity::NONE, |(_, item)| thing(item)),
                _ => Entity::NONE,
            };
            if next.strikes {
                it.ready = now.wrapping_add(every);
            }
            // A step nearer with a lunge, and one aside with some that weave.
            if next.number == moves::LUNGE + 1 && far == 2 && still {
                push(shoves, slot, toward);
            }
            let steps = next.number == moves::CIRCLE + 1
                || next.number == moves::WEAVE + 1
                    && draw(slot, 59) % 3 < if brawl { 2 } else { 1 };
            if steps && still {
                let open = |(x, y): (i32, i32)| {
                    let at = (x, y, here.2);
                    floor(at) && !taken.contains(&at)
                };
                let about = (there.0, there.1);
                let way = round((here.0, here.1), about, draw(slot, 61), &open);
                way.into_iter().for_each(|way| push(shoves, slot, way));
            }
            all.insert(slot, it);
        }

        // The blows, each on a part of whom it lands on, if that is not out of
        // the way.
        for (striker, victim, arm, act) in blows {
            let weaves = sides
                .get(&victim)
                .is_some_and(|its| its.act == moves::WEAVE + 1);
            // With one eye it misses more (D-620).
            let blind = reading.maimed.get(striker).map(Maimed::read);
            let blind = blind.is_some_and(|lost| lost.eye);
            let misses = if blind {
                rules.misses.saturating_add(ONE_EYED)
            } else {
                rules.misses
            };
            if weaves || in_hundred(striker, 41, misses) || !living.lives(victim) {
                continue;
            }
            let hard = arm.saturating_mul(act.power) / 100;
            let hard = hard.saturating_mul((draw(striker, 43) % 101).saturating_add(50)) / 100;
            // As hard as it means it (D-655); against the wild as hard as it can.
            let wild = beast(striker).is_some() || beast(victim).is_some();
            let intent = all.get(&striker).map_or(HURT, |it| it.intent);
            let hard = if wild {
                hard
            } else {
                hard.saturating_mul(measure(intent).0) / 100
            };
            // Into what is behind it, if it is thrown back and cannot go (D-601).
            let thrown = in_hundred(victim, 45, act.push);
            let back = stands(striker).zip(stands(victim)).filter(|_| thrown);
            let back = back.map(|(from, to)| {
                let away = |to: i32, from: i32| to.saturating_sub(from).signum();
                (to, (away(to.0, from.0), away(to.1, from.1)))
            });
            let behind = back.map(|(at, by)| {
                let (x, y) = (at.0.saturating_add(by.0), at.1.saturating_add(by.1));
                (x, y, at.2)
            });
            let thuds = behind.is_some_and(|at| !floor(at));
            let hard = if thuds {
                hard.saturating_mul(3) / 2
            } else {
                hard
            };
            let hard = hard.max(1);
            let parts = sound(victim);
            let vital = parts.iter().copied();
            let vital: Vec<u32> = vital
                .filter(|&part| reading.vital.get(part).is_some())
                .collect();
            let wild = beast(striker).is_some();
            let [tells, wild_tells, beast_tells] = rules.tells;
            let tells = match (wild, beast(victim).is_some()) {
                (true, _) => beast_tells,
                (_, true) => wild_tells,
                _ => tells,
            };
            // Of dwarves only one that means to kill goes for the heart and the head
            // (D-655); what does not tell lands on what can be lived without (D-646).
            let brawls = !wild && beast(victim).is_none();
            let vital = if brawls && intent < KILL {
                Vec::new()
            } else {
                vital
            };
            let spared: Vec<u32> = parts
                .iter()
                .copied()
                .filter(|&part| !brawls || reading.vital.get(part).is_none())
                .collect();
            let part = lands(&spared, &vital, draw(striker, 42), tells);
            let words = part.and_then(|part| value_mut(harms, part));
            let Some(words) = words else { continue };
            let amount = Harm::read(words).amount.saturating_add(hard);
            Harm { amount }.write(words);
            let it = all.entry(striker).or_default();
            it.struck = it.struck.saturating_add(1);
            it.harm = it.harm.saturating_add(hard);
            let it = all.entry(victim).or_default();
            it.hit = now.max(1);
            it.taken = it.taken.saturating_add(hard);
            // Punished, one strikes back now and then, and they brawl over it (D-657).
            let back_at = if bold(victim) { 22 } else { 9 };
            if it.way == TAKES && on(it) && in_hundred(victim, 74, back_at) {
                let (fight, foe) = (it.fight, it.foe);
                for it in all.values_mut().filter(|it| it.fight == fight) {
                    (it.way, it.intent, it.deals, it.began) = (BRAWLS, 0, 0, now);
                }
                let told = note(thing(victim), chronicle::BRAWLED, foe, now, 0);
                commands.push(PluginCommand::Spawn(vec![(
                    MeleeWrites::note,
                    told.to_words(),
                )]));
            }
            let it = all.entry(victim).or_default();
            let down = thuds || in_hundred(victim, 75, act.floors);
            if on(it) && (down || in_hundred(victim, 44, rules.staggers)) {
                let falls = if down {
                    moves::FLOORED + 1
                } else {
                    moves::REEL + 1
                };
                let reels = numbered(falls).map_or(0, |reel| reel.after);
                it.act = falls;
                (it.since, it.lands, it.what) = (now, now, Entity::NONE);
                it.until = now.wrapping_add(reels);
            }
            if let Some((_, by)) = back {
                push(shoves, victim, by);
            }
            // Over it goes, and comes down somewhere else beside it (D-656).
            let over = stands(striker).zip(stands(victim));
            if let Some((from, at)) = over.filter(|_| act.number == moves::SUPLEX + 1) {
                let open = |(x, y): (i32, i32)| {
                    let to = (x, y, at.2);
                    floor(to) && !taken.contains(&to)
                };
                let way = round((at.0, at.1), (from.0, from.1), draw(victim, 76) | 1, &open);
                way.into_iter().for_each(|way| push(shoves, victim, way));
            }
            // What lies where it stood, and where it goes, is knocked about.
            let items = reading.stack.slots.iter().copied();
            for item in items.filter(|_| back.is_some()) {
                let at = place(item);
                let Some(at) = at
                    .filter(|&at| back.is_some_and(|(stood, _)| stood == at) || behind == Some(at))
                else {
                    continue;
                };
                let loose = links.of(item).is_some_and(|link| link.how == LOOSE);
                if !loose || built(item) || catalogue.weight(item) > KNOCKED {
                    continue;
                }
                // Somewhere near that it can come to lie.
                let ways = (-2..=2_i32).flat_map(|x| (-2..=2_i32).map(move |y| (x, y)));
                let to = ways.filter(|&way| way != (0, 0));
                let to = to.map(|(x, y)| (at.0.saturating_add(x), at.1.saturating_add(y), at.2));
                let to = to.filter(|&to| {
                    floor(to) && sight.as_ref().is_some_and(|sight| sight.sees(at, to))
                });
                let to: Vec<Spot> = to.collect();
                let roll = usize::try_from(draw(item, 65)).unwrap_or(0);
                let to = roll.checked_rem(to.len()).and_then(|nth| to.get(nth));
                commands.extend(to.map(|&(x, y, z)| PluginCommand::Insert {
                    entity: thing(item),
                    write: MeleeWrites::knock,
                    value: Knock { x, y, z }.to_words(),
                }));
            }
            // The first bite in a while is told of.
            if wild {
                let told = note(thing(victim), chronicle::ATTACKED, thing(striker), now, 0);
                let before = chronicle::known(reading.note, &told, 1800);
                let told = (!before).then(|| vec![(MeleeWrites::note, told.to_words())]);
                commands.extend(told.map(PluginCommand::Spawn));
            }
        }

        for &slot in gaped.iter().filter(|slot| !by_it.contains_key(slot)) {
            commands.push(PluginCommand::Remove {
                entity: thing(slot),
                write: MeleeWrites::witness,
            });
        }
        for (&slot, it) in &by_it {
            if gaped.contains(&slot) {
                let words = value_mut(witnesses, slot);
                words.into_iter().for_each(|words| it.write(words));
            } else {
                commands.push(PluginCommand::Insert {
                    entity: thing(slot),
                    write: MeleeWrites::witness,
                    value: it.to_words(),
                });
            }
        }

        // As they are now; those new to it; and, some time after, forgotten.
        for (&slot, it) in &all {
            let old = it.ended > 0 && now.wrapping_sub(it.ended) >= rules.rests;
            if old {
                commands.push(PluginCommand::Remove {
                    entity: thing(slot),
                    write: MeleeWrites::fighter,
                });
            } else if had.contains(&slot) {
                let words = value_mut(fighters, slot);
                words.into_iter().for_each(|words| it.write(words));
            } else {
                commands.push(PluginCommand::Insert {
                    entity: thing(slot),
                    write: MeleeWrites::fighter,
                    value: it.to_words(),
                });
            }
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

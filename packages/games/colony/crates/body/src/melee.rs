//! The `melee` system.

use colony_core::fray::lands;
use colony_core::melee::{Body, MeleeReads, MeleeWrites, Move, begins, moves, numbered};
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
/// `staggers` times in a hundred, and loses what it was about to do.
pub struct Fighting;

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
}

/// How far off those on one side still are in the fight, in tiles.
const NEAR: u32 = 7;
/// The ticks a thing thrown takes for each tile, and how light and how heavy a
/// thing is that one takes up to fight with, in grams.
const FLIES: u32 = 2;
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
        };
        let frailty = colony_core::aging::Frailty::of(|key| tuned(kernel, key))?;
        let reading = MeleeReads::of(kernel);
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let now = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        let generations = kernel.generations();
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
        let Some(MeleeWrites {
            fighter: fighters,
            harm: harms,
            shove: shoves,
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
        let on = |it: &Fighter| it.ended == 0;

        // Something of the wild that is at one, and one that fights it off: they
        // fight, and whoever else is at either with them.
        let hunts = entries(reading.dwarf).map(|(slot, words)| (slot, Mind::read(words)));
        let hunts =
            hunts.filter(|(_, mind)| mind.working && (mind.task == HUNT || mind.task == FIGHT));
        let hunts: Vec<(u32, u32)> = hunts
            .map(|(slot, mind)| (slot, mind.aid.slot))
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

        // Friends of those who brawl take their side, once a second.
        if tick.is_multiple_of(15) {
            let brawls = all
                .iter()
                .filter(|(_, it)| on(it) && it.over != chronicle::ATTACKED);
            let brawls: Vec<(u32, Fighter)> = brawls.map(|(&slot, &it)| (slot, it)).collect();
            let by = entries(reading.name).map(|(slot, _)| slot);
            let by: Vec<u32> = by
                .filter(|&slot| able(slot) && !all.contains_key(&slot))
                .collect();
            for who in by {
                let dear = brawls.iter().filter(|(friend, _)| {
                    apart(who, *friend).is_some_and(|it| it <= rules.joins_near)
                });
                let dear = dear.map(|(friend, it)| (warmth(who, *friend), *friend, *it));
                let dear = dear.max_by_key(|&(warm, friend, _)| (warm, friend));
                let Some((warm, _, of)) = dear else { continue };
                if warm < rules.fond || !in_hundred(who, 56, rules.joins) {
                    continue;
                }
                let foe = brawls
                    .iter()
                    .find(|(_, it)| it.fight == of.fight && it.side != of.side);
                all.insert(
                    who,
                    Fighter {
                        foe: foe.map_or(Entity::NONE, |&(foe, _)| thing(foe)),
                        act: 0,
                        what: Entity::NONE,
                        ready: now.wrapping_add(6),
                        struck: 0,
                        harm: 0,
                        hit: 0,
                        ..of
                    },
                );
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
            let stand = |slot: u32| living.lives(slot) && (!brawl || able(slot));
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
            let long = now.wrapping_sub(began) >= rules.lasts.saturating_add(more);
            let hurt = its.iter().any(|&(slot, _)| done_in(slot));
            over.extend((!meet || brawl && (long || hurt)).then_some(id));
        }
        for it in all
            .values_mut()
            .filter(|it| on(it) && over.contains(&it.fight))
        {
            (it.ended, it.act) = (now.max(1), 0);
        }

        // Each does what it is at, and then takes up something else.
        let slots: Vec<(u32, Fighter)> = all
            .iter()
            .filter(|(_, it)| on(it))
            .map(|(&slot, &it)| (slot, it))
            .collect();
        let sides: BTreeMap<u32, (u32, u32, u32)> = all
            .iter()
            .filter(|(_, it)| on(it))
            .map(|(&slot, it)| (slot, (it.fight, it.side, it.act)))
            .collect();
        let push = |shoves: &mut WriteColumn<'_>, slot: u32, by: (i32, i32)| {
            let words = value_mut(shoves, slot);
            words.into_iter().for_each(|words| {
                let had = Shove::read(words);
                let (dx, dy) = (had.dx.saturating_add(by.0), had.dy.saturating_add(by.1));
                Shove { dx, dy }.write(words);
            });
        };
        // Each blow that lands: on whom, by whom, how hard, and with what.
        let mut blows: Vec<(u32, u32, u32, Move)> = Vec::new();
        for (slot, mut it) in slots {
            let wild = beast(slot);
            let brawl = it.over != chronicle::ATTACKED;
            // The one it is at, while that stands by; else the nearest of another
            // side.
            let foes = sides
                .iter()
                .filter(|(_, its)| its.0 == it.fight && its.1 != it.side);
            let foes = foes.filter(|&(&foe, _)| living.lives(foe));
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
            // It lands now; its hands take up and throw what they do by themselves.
            let hits = act.filter(|act| act.strikes && act.number != moves::THROW + 1);
            let hits = hits.filter(|act| now == it.lands && far <= act.reach.max(1));
            if let Some(act) = hits {
                let arm = wild.map_or_else(
                    || {
                        let years = reading.age.get(slot);
                        let years = years.map_or(0, |words| Age::read(words).years);
                        nature::paced(rules.fists, frailty.vigour(years))
                    },
                    |wild| wild.harm,
                );
                let with = held.filter(|_| act.number == moves::SWING + 1);
                let more = with.map_or(0, |(_, item)| {
                    let sharp = catalogue.digs(item).unwrap_or(0);
                    let sharp = sharp.checked_div(rules.pick_share).unwrap_or(0);
                    let heavy = catalogue.weight(item).checked_div(rules.heft);
                    let heavy = u32::try_from(heavy.unwrap_or(0)).unwrap_or(0);
                    // It does not mean to kill whom it brawls with.
                    let of = sharp.max(heavy);
                    if brawl { of / 3 } else { of }
                });
                blows.push((slot, foe, arm.saturating_add(more), act));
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
                    loose && may && (HANDY.0..=HANDY.1).contains(&one)
                });
                by.filter(|&item| {
                    let at = reading.tile.get(item).map(Tile::read);
                    at.is_some_and(|at| {
                        let near = at.x.abs_diff(here.0).max(at.y.abs_diff(here.1)) <= 1;
                        near && at.z == here.2
                    })
                })
                .min()
            };
            let throws = held.filter(|&(_, item)| brawl && handy(item) && !tool(item));
            let armed = held.filter(|&(_, item)| tool(item));
            // Only one who brawls takes things up: against the wild it has its
            // pick.
            let finds = (brawl && held.is_none() && hands.len() >= 2)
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
            };
            // A breath between one thing and the next, on its guard; the longer
            // while it is not ready to strike.
            let breath = if body.ready { 2 } else { 8 };
            let next = body.picks(draw(slot, 57));
            let next = next.filter(|_| draw(slot, 58).is_multiple_of(breath));
            let still = reading
                .walker
                .get(slot)
                .is_none_or(|words| Walker::read(words).wait == 0);
            let Some(next) = next else {
                it.act = 0;
                // Too far off to do anything, one who brawls goes nearer.
                if brawl && far > 1 && still {
                    push(shoves, slot, toward);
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
            if next.number == moves::WEAVE + 1 && still && draw(slot, 59) % 3 == 0 {
                let aside = if draw(slot, 61) % 2 == 0 {
                    (toward.1, toward.0.saturating_neg())
                } else {
                    (toward.1.saturating_neg(), toward.0)
                };
                push(shoves, slot, aside);
            }
            all.insert(slot, it);
        }

        // The blows, each on a part of whom it lands on, if that is not out of
        // the way.
        for (striker, victim, arm, act) in blows {
            let weaves = sides
                .get(&victim)
                .is_some_and(|its| its.2 == moves::WEAVE + 1);
            if weaves || in_hundred(striker, 41, rules.misses) || !living.lives(victim) {
                continue;
            }
            let hard = arm.saturating_mul(act.power) / 100;
            let hard = hard.saturating_mul((draw(striker, 43) % 101).saturating_add(50)) / 100;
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
            let part = lands(&parts, &vital, draw(striker, 42), tells);
            let words = part.and_then(|part| value_mut(harms, part));
            let Some(words) = words else { continue };
            let amount = Harm::read(words).amount.saturating_add(hard);
            Harm { amount }.write(words);
            let it = all.entry(striker).or_default();
            it.struck = it.struck.saturating_add(1);
            it.harm = it.harm.saturating_add(hard);
            let it = all.entry(victim).or_default();
            it.hit = now.max(1);
            if on(it) && in_hundred(victim, 44, rules.staggers) {
                let reels = numbered(moves::REEL + 1).map_or(0, |reel| reel.after);
                it.act = moves::REEL + 1;
                (it.since, it.lands, it.what) = (now, now, Entity::NONE);
                it.until = now.wrapping_add(reels);
            }
            if in_hundred(victim, 45, act.push)
                && let Some((from, to)) = stands(striker).zip(stands(victim))
            {
                let away = |to: i32, from: i32| to.saturating_sub(from).signum();
                push(shoves, victim, (away(to.0, from.0), away(to.1, from.1)));
            }
            // The first bite in a while is told of.
            if wild {
                let told = note(thing(victim), chronicle::ATTACKED, thing(striker), now, 0);
                let before = chronicle::known(reading.note, &told, 1800);
                let told = (!before).then(|| vec![(MeleeWrites::note, told.to_words())]);
                commands.extend(told.map(PluginCommand::Spawn));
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

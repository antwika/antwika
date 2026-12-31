//! The `muse` system.

use colony_core::content::pasts;
use colony_core::content::thoughts;
use colony_core::feel::MIND_CARE;
use colony_core::feel::{dark_at, torchlight};
use colony_core::muse::{
    Between, MuseReads, MuseWrites, WAYS, before, behind, hardness, put, thought,
};
#[allow(unused_imports)]
use colony_core::*;

/// The muse kernel (D-527). Settings: `muse_every`, the ticks between a
/// dwarf's thoughts; `muse_keep`, how many of its last are kept; `low`, the
/// hundredths of a need below which it is on its mind; `fresh`, how lately
/// a thing happened that it still thinks of, in ticks; `near`, how far off
/// others are near, in tiles; `old`, the years past which it feels its age;
/// `fond` and `hated`, as `feel` has them; and `heavy`, how much a loss
/// weighs to be on its mind.
pub struct Musings;

impl CpuKernel for Musings {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        use colony_core::tuning::tuned;
        let reading = MuseReads::of(kernel);
        let every: u32 = tuned::<u32>(kernel, "muse_every")?.max(1);
        let keep: usize = tuned(kernel, "muse_keep")?;
        let (low, fresh): (u32, u32) = (tuned(kernel, "low")?, tuned(kernel, "fresh")?);
        let (near, old): (u32, u32) = (tuned(kernel, "near")?, tuned(kernel, "old")?);
        let heavy: u32 = tuned(kernel, "heavy")?;
        let (fond, hated): (i32, i32) = (tuned(kernel, "fond")?, tuned(kernel, "hated")?);
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let now = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let living = Living::shared(kernel.frame(), &links, reading.health, reading.vital);
        let catalogue = Catalogue::new(reading.kind, reading.stack, reading.edible, reading.digs);
        let Some(MuseWrites {
            musing: musings, ..
        }) = MuseWrites::of(kernel)
        else {
            return Err(1);
        };
        // Whose turn it is to think: each every so often, not all at once.
        let turn = |slot: u32| {
            now.wrapping_add(slot.wrapping_mul(37))
                .is_multiple_of(every)
        };
        let thinking: Vec<(u32, Mind)> = entries(reading.dwarf)
            .filter(|&(slot, _)| turn(slot))
            .filter(|&(slot, _)| reading.species.get(slot).is_none())
            .filter(|&(slot, _)| reading.trader.get(slot).is_none() && living.lives(slot))
            .map(|(slot, words)| (slot, Mind::read(words)))
            .collect();
        if thinking.is_empty() {
            return Ok(());
        }
        let had: Vec<(u32, Musing)> = musings
            .entries()
            .map(|(slot, words)| (slot, Musing::read(words)))
            .collect();
        let torches = torchlight((reading.torch, reading.light, reading.tile));
        let spot = |slot: u32| {
            let walker = Walker::read(reading.walker.get(slot)?);
            Some((walker.x, walker.y, walker.z))
        };
        let share = |column: ColumnRef<'_>, slot: u32| {
            let words = column.get(slot)?;
            let (has, most) = (words.first().copied()?, words.get(1).copied()?);
            has.saturating_mul(100).checked_div(most)
        };
        // How a place is, as a map of bytes has it.
        let felt = |column: ColumnRef<'_>, at: Spot| {
            let (cx, cy, z) = chunk_of(at);
            let chunk = [cx, cy, z].map(i32::cast_unsigned);
            let (_, words) = entries(column).find(|(_, words)| words[..3] == chunk)?;
            appeal::at(words, at)
        };
        let mut commands = Vec::new();
        for (slot, dwarf) in thinking {
            if reading
                .rest
                .get(slot)
                .is_some_and(|words| Rest::read(words).asleep)
            {
                continue;
            }
            let me = entity(generations, slot);
            let mut mind: Vec<(u32, Entity)> = vec![(thoughts::IDLE, Entity::NONE)];
            let mut on = |holds: bool, number: u32| {
                mind.extend(holds.then_some((number, Entity::NONE)));
            };
            // Its needs, and how it is altogether.
            let short = |column: ColumnRef<'_>| share(column, slot).is_some_and(|has| has < low);
            on(short(reading.water), thoughts::THIRSTY);
            on(short(reading.energy), thoughts::HUNGRY);
            on(short(reading.rest), thoughts::TIRED);
            on(short(reading.chatter), thoughts::LONELY);
            on(short(reading.leisure), thoughts::BORED);
            let mood = reading
                .mood
                .get(slot)
                .map_or(0, |words| Mood::read(words).level);
            on(mood >= 500, thoughts::CONTENT);
            on(mood <= -500, thoughts::MISERABLE);
            let hurts = entries(reading.wound).any(|(part, words)| {
                Wound::read(words).kind >= injury::CUT && links.body(part) == Some(slot)
            });
            on(hurts, thoughts::PAIN);
            let ails = entries(reading.wound).any(|(part, words)| {
                injury::chronic(Wound::read(words).kind) && links.body(part) == Some(slot)
            });
            on(ails, thoughts::AILING);
            // Where it is.
            spot(slot).into_iter().for_each(|at| {
                on(dark_at(&torches, at), thoughts::DARK);
                on(at.2 == 0, thoughts::OUTDOORS);
                let smells = felt(reading.smell, at).unwrap_or(0);
                on(smells <= -20, thoughts::STENCH);
                on(smells >= 20, thoughts::FRAGRANCE);
                let pleases = felt(reading.appeal, at).unwrap_or(0);
                on(pleases >= 15, thoughts::BEAUTY);
                on(pleases <= -10, thoughts::UGLY);
            });
            // What it has.
            let worn = links.worn(slot);
            let parts = links.parts_of(slot);
            let held = parts.iter().filter_map(|&part| links.held_by(part));
            let has: Vec<u32> = held
                .chain(worn.iter().flat_map(|&thing| links.inside(thing)))
                .collect();
            let youth = reading.youth.get(slot).is_some();
            let armed = has.iter().any(|&thing| catalogue.digs(thing).is_some());
            on(!youth && !armed && dwarf.task == MINE, thoughts::NO_PICK);
            let failing = |&thing: &u32| {
                let used = reading.wear.get(thing).map(|words| Wear::read(words).used);
                let kind = catalogue
                    .kind(thing)
                    .and_then(|kind| catalogue.entity(kind));
                let lasts = kind
                    .and_then(|kind| reading.wears.get(kind))
                    .map(Wears::read);
                used.zip(lasts).is_some_and(|(used, wears)| {
                    used.saturating_mul(10) >= wears.lasts.saturating_mul(8)
                })
            };
            on(
                worn.iter()
                    .any(|thing| catalogue.carries(*thing) && failing(thing)),
                thoughts::WORN_OUT,
            );
            let finery = |&thing: &u32| {
                let kind = catalogue
                    .kind(thing)
                    .and_then(|kind| catalogue.entity(kind));
                let garb = kind.and_then(|kind| reading.garb.get(kind)).map(Garb::read);
                garb.is_some_and(|garb| garb.finery >= 2)
            };
            on(worn.iter().any(finery), thoughts::DRESSED);
            let account = reading.account.get(slot).map(Account::read);
            on(
                account.is_some_and(|account| account.arrears > 0),
                thoughts::UNPAID,
            );
            // What it is, and what it is at.
            on(youth, thoughts::CHILD);
            let years = reading
                .age
                .get(slot)
                .map_or(0, |words| Age::read(words).years);
            on(years >= old, thoughts::OLD);
            let idea = reading.venture.get(slot).map(Venture::read);
            on(
                idea.is_some_and(|venture| venture.idea > 0),
                thoughts::OWN_IDEA,
            );
            if dwarf.working {
                let nature = reading.nature.get(slot).map(Nature::read);
                let role = match dwarf.task {
                    MINE => Some((roles::MINER, thoughts::DIGGING)),
                    BUILD => Some((roles::MASON, thoughts::BUILDING)),
                    DRAFT => Some((roles::ARCHITECT, thoughts::DRAFTING)),
                    CHOP => Some((roles::WOODCUTTER, thoughts::FELLING)),
                    _ => None,
                };
                let taste = role.map_or(0, |(role, _)| nature::taste_for(nature, role));
                on(taste > 0, thoughts::LIKES_WORK);
                on(taste < 0, thoughts::LOATHES_WORK);
                role.into_iter().for_each(|(_, number)| on(true, number));
                on(dwarf.task == CRAFT, thoughts::CRAFTING);
            }
            on(dwarf.task == HAUL, thoughts::HAULING);
            // What it wants, whom it is fond of and whom it cannot stand.
            let want = reading
                .barter
                .get(slot)
                .map_or(0, |words| Barter::read(words).want);
            let wished = catalogue.entity(want).filter(|_| want != 0);
            mind.extend(wished.map(|kind| (thoughts::WISHES, entity(generations, kind))));
            let here = spot(slot);
            let beside = |other: u32| {
                here.zip(spot(other)).is_some_and(|(a, b)| {
                    a.2 == b.2 && a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)) <= near
                })
            };
            for (_, words) in entries(reading.regard) {
                let regard = Regard::read(words);
                let whom = regard.whom.slot;
                if regard.who.slot != slot || !living.lives(whom) {
                    continue;
                }
                let number = match (regard.warmth, beside(whom)) {
                    (warmth, true) if warmth >= fond => Some(thoughts::FRIEND),
                    (warmth, false) if warmth >= fond.saturating_mul(3) => Some(thoughts::MISSES),
                    (warmth, true) if warmth <= hated => Some(thoughts::FOE),
                    _ => None,
                };
                mind.extend(number.map(|number| (number, regard.whom)));
            }
            let children = entries(reading.kin).map(|(_, words)| Kin::read(words));
            let children =
                children.filter(|kin| kin.parent.slot == slot && living.lives(kin.child.slot));
            mind.extend(children.map(|kin| (thoughts::PARENT, kin.child)));
            // Whom it grieves for (D-532).
            for (_, words) in entries(reading.loss) {
                let loss = Loss::read(words);
                let number = match loss.missing {
                    true => thoughts::MISSING,
                    false if reading.buried.get(loss.of.slot).is_none() => thoughts::UNBURIED,
                    false => thoughts::MOURNS,
                };
                let grieves = loss.who == me && loss.weight >= heavy;
                mind.extend(grieves.then_some((number, loss.of)));
            }
            // What happened to it lately.
            for (_, words) in entries(reading.note) {
                let note = Note::read(words);
                if now.wrapping_sub(note.when) > fresh {
                    continue;
                }
                if note.what == chronicle::BORN && note.other == me {
                    mind.push((thoughts::NEWBORN, note.who));
                }
                if note.who != me {
                    continue;
                }
                let number = match note.what {
                    chronicle::GRIEVED => Some((thoughts::GRIEF, note.other)),
                    chronicle::ARGUED => Some((thoughts::QUARREL, note.other)),
                    chronicle::ENVIED => Some((thoughts::ENVIOUS, note.other)),
                    chronicle::BEFRIENDED => Some((thoughts::NEW_FRIEND, note.other)),
                    chronicle::SLIPPED => Some((thoughts::SLIPPED, Entity::NONE)),
                    chronicle::CAVED_IN => Some((thoughts::CAVE_IN, Entity::NONE)),
                    chronicle::WORE_OUT => Some((thoughts::WORE_OUT, Entity::NONE)),
                    chronicle::BUILT => Some((thoughts::BUILT, Entity::NONE)),
                    chronicle::STOLE | chronicle::CONVICTED => {
                        Some((thoughts::ROBBED, Entity::NONE))
                    }
                    _ => None,
                };
                mind.extend(number);
            }
            // The last few it had, the oldest first.
            let mut its: Vec<(u32, u32, u32)> = had
                .iter()
                .filter(|(_, musing)| musing.who == me)
                .map(|&(row, musing)| (musing.when, row, musing.what))
                .collect();
            its.sort_unstable();
            let lately: Vec<u32> = its
                .iter()
                .rev()
                .take(6)
                .filter_map(|&(_, _, what)| what.checked_div(WAYS))
                .collect();
            let roll = |salt: u32| random_u32(seed, tick, slot, salt.wrapping_add(4000));
            let thinks = thought(&mind, &lately, roll);
            let over = its.len().saturating_add(1).saturating_sub(keep);
            commands.extend(
                its.iter()
                    .take(over)
                    .map(|&(_, row, _)| PluginCommand::Despawn(entity(generations, row))),
            );
            commands.extend(thinks.map(|(number, about, way)| {
                // What lies behind it (D-553): between it and whom it thinks
                // of, or in what befell it.
                let regard = |who: u32, whom: Entity| {
                    entries(reading.regard)
                        .map(|(_, words)| Regard::read(words))
                        .find(|regard| regard.who.slot == who && regard.whom == whom)
                };
                let dwarf = |who: Entity| {
                    let lives = reading.dwarf.get(who.slot).is_some() && living.lives(who.slot);
                    lives && reading.species.get(who.slot).is_none() && who != me && who != about
                };
                let mourned = |who: Entity| {
                    entries(reading.loss)
                        .map(|(_, words)| Loss::read(words))
                        .filter(move |loss| loss.who == who && !loss.missing)
                        .map(|loss| loss.of)
                };
                let mut pasts: Vec<(u32, Entity)> = Vec::new();
                if let Some(regard) = regard(slot, about) {
                    let between = Between {
                        regard,
                        sided: Some(regard.through).filter(|&friend| dwarf(friend)),
                        lost: mourned(me).find(|of| mourned(about).any(|other| other == *of)),
                    };
                    pasts.extend(behind(number, &between, (fond, hated)));
                }
                let its = entries(reading.note).map(|(_, words)| Note::read(words));
                let its: Vec<Note> = its.filter(|note| note.who == me).collect();
                let had = |what: &[u32]| {
                    let had = its.iter().filter(|note| what.contains(&note.what));
                    had.max_by_key(|note| note.when).map(|note| note.other)
                };
                let mut so = |past: Option<Entity>, number: u32| {
                    pasts.extend(past.map(|of| (number, of)));
                };
                match number {
                    thoughts::PAIN => {
                        let none = |_| Entity::NONE;
                        so(
                            had(&[chronicle::SLIPPED, chronicle::FELL]).map(none),
                            pasts::FALL,
                        );
                        so(had(&[chronicle::CAVED_IN]).map(none), pasts::ROOF);
                        let beast = had(&[chronicle::ATTACKED]);
                        so(
                            beast.filter(|of| reading.species.get(of.slot).is_some()),
                            pasts::BEAST,
                        );
                    }
                    thoughts::DARK => {
                        let beast = had(&[chronicle::ATTACKED]);
                        so(
                            beast.filter(|of| reading.species.get(of.slot).is_some()),
                            pasts::BEAST,
                        );
                    }
                    thoughts::UNPAID => {
                        let long = account.filter(|account| account.arrears > 1);
                        so(long.map(|_| Entity::NONE), pasts::LONG_OWED);
                    }
                    thoughts::BUILT | thoughts::DRAFTING | thoughts::BEAUTY | thoughts::CONTENT => {
                        let lost = mourned(me).next().map(|_| Entity::NONE);
                        so(
                            lost.filter(|_| number == thoughts::CONTENT),
                            pasts::BEEN_THROUGH,
                        );
                        // Not of one born here.
                        let came = reading.kin.values.chunks(Kin::WORDS).map(Kin::read);
                        let born = came.into_iter().any(|kin| kin.child == me);
                        so((!born).then_some(Entity::NONE), pasts::FIRST_DAY);
                    }
                    _ => {}
                }
                let pick = roll(2000).checked_rem(u32::try_from(pasts.len()).unwrap_or(0));
                let pick = pick.and_then(|at| pasts.get(usize::try_from(at).ok()?));
                let (past, of) = pick.map_or((0, Entity::NONE), |&(past, of)| {
                    let way = roll(2001).checked_rem(WAYS).unwrap_or(0);
                    (put(past, way), of)
                });
                // And what it means to do, two times of three.
                let care = reading.temper.get(slot).map(Temper::read);
                let hard = hardness(care.map_or(MIND_CARE, |temper| temper.care));
                let hope = before(number).filter(|_| !roll(2002).is_multiple_of(3));
                let musing = Musing {
                    who: me,
                    what: number.saturating_mul(WAYS).saturating_add(way),
                    about,
                    when: now,
                    past,
                    of,
                    hope: hope.map_or(0, |hope| put(hope, hard)),
                };
                PluginCommand::Spawn(vec![(MuseWrites::musing, musing.to_words())])
            }));
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

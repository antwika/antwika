//! The `injury` system.

use colony_core::injury::{
    ACHE, BROKEN, FAILING, Healing, InjuryReads, InjuryWrites, bleeds, chronic, drains, drips,
    grave, maims, needs_tending, shed, supply_for,
};
use colony_core::tuning::tuned;
#[allow(unused_imports)]
use colony_core::*;

/// The injury kernel.
pub struct Injure;

impl CpuKernel for Injure {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = InjuryReads::of(kernel);
        let healing = Healing {
            bruise_at: tuned(kernel, "bruise_at")?,
            cut_at: tuned(kernel, "cut_at")?,
            deep_at: tuned(kernel, "deep_at")?,
            broken_at: tuned(kernel, "broken_at")?,
            heal: [
                tuned(kernel, "bruise_heal")?,
                tuned(kernel, "cut_heal")?,
                tuned(kernel, "deep_heal")?,
                tuned(kernel, "broken_heal")?,
                tuned(kernel, "ail_eases")?,
                tuned(kernel, "ail_eases")?,
            ],
        };
        // Old age (D-536): every `ail_every` ticks each may come down with an
        // ailment, by odds, in thousandths, of `ail_odds` for each year past
        // its prime; one organ failing wastes by a point every `fails_every`.
        let frailty = colony_core::aging::Frailty::of(|key| tuned(kernel, key))?;
        let ail_every = tuned::<u64>(kernel, "ail_every")?.max(1);
        let ail_odds: u32 = tuned(kernel, "ail_odds")?;
        let fails_every = tuned::<u64>(kernel, "fails_every")?.max(1);
        let seed = kernel.seed();
        // Each wound that bleeds takes a point of its body's heart every so many
        // ticks (D-571), the sooner of a part it cannot live without, deep or not
        // (D-645); a cut elsewhere the slowest, till it clots.
        let drain_every: (u64, u64, u64, u64) = (
            tuned(kernel, "drains_heart")?,
            tuned(kernel, "drains_nick")?,
            tuned(kernel, "drains_limb")?,
            tuned(kernel, "drains_cut")?,
        );
        // A cut bleeds till it clots, `clots` ticks (D-484).
        let clots: u32 = tuned(kernel, "clots")?;
        // How often a bad wound is for good (D-620), in hundredths.
        let maim_odds: (u32, u32) = (tuned(kernel, "maims_deep")?, tuned(kernel, "maims_broken")?);
        let bleed_every = tuned::<u64>(kernel, "bleed_every")?.max(1);
        // A drop lies `drop_lasts`; each more where blood lies `blood_lasts`
        // longer, up to `pool_lasts` (D-433, D-602).
        let blood_lasts: u32 = tuned(kernel, "blood_lasts")?;
        let drop_lasts: u32 = tuned(kernel, "drop_lasts")?;
        let pool_lasts: u32 = tuned(kernel, "pool_lasts")?;
        let lasts = (drop_lasts, blood_lasts, pool_lasts);
        let (tick, generations, frame) = (kernel.tick(), kernel.generations(), kernel.frame());
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        // Where each body stands, and whether it sleeps in a bed.
        let stands = |body: u32| {
            let walker = Walker::read(reading.walker.get(body)?);
            Some((walker.x, walker.y, walker.z))
        };
        let beds: BTreeSet<Spot> = reading
            .bed
            .slots
            .iter()
            .filter_map(|&bed| reading.tile.get(bed).map(Tile::read))
            .map(|tile| (tile.x, tile.y, tile.z))
            .collect();
        // The hospital beds, where each stands, and the bandages and
        // splints in each (D-428).
        let wards: BTreeMap<Spot, u32> = reading
            .hospital
            .slots
            .iter()
            .filter_map(|&bed| {
                let tile = Tile::read(reading.tile.get(bed)?);
                Some(((tile.x, tile.y, tile.z), bed))
            })
            .collect();
        let supply = supply_for;
        let mut used: BTreeSet<u32> = BTreeSet::new();
        let abed = |body: u32| {
            reading
                .rest
                .get(body)
                .is_some_and(|words| Rest::read(words).asleep)
                && stands(body).is_some_and(|at| beds.contains(&at))
        };
        // Those a healer is at, tending them now, and those a
        // diagnostician is looking at (D-428).
        let at_work = |task: u32| -> BTreeSet<u32> {
            reading
                .dwarf
                .values
                .chunks(Mind::WORDS)
                .map(Mind::read)
                .filter(|mind| mind.task == task && mind.working)
                .map(|mind| mind.aid.slot)
                .collect()
        };
        let (tending, examining) = (at_work(HEAL), at_work(DIAGNOSE));
        // The blood a dwarf scrubs up, at it now (D-433).
        let scrubbed = at_work(SCRUB);
        let Some(InjuryWrites {
            wound: wounds,
            blood: bloods,
            lame: lames,
            harm: harms,
            maimed: maimeds,
            ..
        }) = InjuryWrites::of(kernel)
        else {
            return Err(1);
        };
        let mut commands: Vec<PluginCommand> = Vec::new();
        // The blood lying, drying away, or scrubbed up (D-433).
        let mut bloodied: BTreeMap<Spot, u32> = BTreeMap::new();
        for (slot, words) in bloods.entries() {
            let mut blood = Blood::read(words);
            blood.left = blood.left.saturating_sub(1);
            if scrubbed.contains(&slot) {
                blood.left = 0;
            }
            blood.write(words);
            let gone = blood.left == 0;
            commands.extend(gone.then(|| PluginCommand::Despawn(entity(generations, slot))));
            bloodied.extend(
                reading
                    .tile
                    .get(slot)
                    .map(Tile::read)
                    .filter(|_| !gone)
                    .map(|tile| ((tile.x, tile.y, tile.z), slot)),
            );
        }
        let living = Living::shared(frame, &links, reading.health, reading.vital);
        // The wounds there are, healing; tended where a healer is.
        let mut wounded: BTreeSet<u32> = BTreeSet::new();
        // Out of which part of whom the wounds that bleed take, and what this
        // tick and the one before: they add up.
        let mut drained: BTreeMap<u32, (u32, u32, u32)> = BTreeMap::new();
        // The bones broken (D-694): a foot under a broken shin bears nothing.
        let broken: BTreeSet<u32> = wounds
            .entries()
            .filter(|(_, words)| Wound::read(words).kind == BROKEN)
            .map(|(part, _)| part)
            .collect();
        let shin_broken = |foot: u32| {
            let on = links.of(foot).map(|link| link.to.slot);
            on.is_some_and(|on| broken.contains(&on))
        };
        for (part, words) in wounds.entries() {
            wounded.insert(part);
            let mut wound = Wound::read(words);
            let body = links.body(part).unwrap_or(part);
            let vital = reading.vital.get(part).is_some();
            let dire = grave(wound.kind, vital);
            // Looked at first, then tended (D-428); what is grave is plain to see.
            wound.known = wound.known || examining.contains(&body) || dire;
            let tends = wound.known && tending.contains(&body);
            // Tended, by a hospital bed, it is dressed with a bandage or a
            // splint from the bed's stock, used up (D-428).
            let ward = stands(body).and_then(|(x, y, z)| {
                wards
                    .iter()
                    .find(|&(&(bx, by, bz), _)| bz == z && bx.abs_diff(x).max(by.abs_diff(y)) <= 1)
                    .map(|(_, &bed)| bed)
            });
            let stocked = ward.and_then(|bed| {
                links.inside(bed).into_iter().find(|&thing| {
                    !used.contains(&thing)
                        && reading
                            .stack
                            .get(thing)
                            .is_some_and(|words| Stack::read(words).kind == supply(wound.kind))
                })
            });
            wound.tended = wound.tended || tends;
            if let Some(thing) = stocked.filter(|_| wound.tended && !wound.dressed) {
                used.insert(thing);
                commands.push(PluginCommand::Despawn(entity(generations, thing)));
                wound.dressed = true;
            }
            let heals = !(dire || needs_tending(wound.kind)) || wound.tended;
            let pace = 1_u32
                .saturating_add(u32::from(abed(body) || ward.is_some()))
                .saturating_add(u32::from(wound.dressed));
            if heals {
                wound.left = wound.left.saturating_sub(pace);
            }
            // Bleeding, now and then, where it is: drops, soon dry, one
            // after another as it walks, a trail (D-602); more of it where
            // it stays, and of a deep cut a pool (D-433).
            let due = tick
                .wrapping_add(u64::from(part))
                .is_multiple_of(bleed_every);
            let age = healing.time(wound.kind).saturating_sub(wound.left);
            let bleeding = bleeds(wound.kind, vital, wound.tended, (age, clots));
            let at = stands(body).filter(|_| due && bleeding);
            let pooled = at
                .and_then(|at| bloodied.get(&at).copied())
                .and_then(|slot| value_mut(bloods, slot));
            let roll = random_u32(seed, tick, part, 66);
            // On its way, or where it stands.
            let goes = reading.walker.get(body).map(Walker::read);
            let goes = goes.filter(|it| it.wait > 0);
            let way = goes.map_or((0, 0), |it| (it.step_x, it.step_y));
            if let Some(words) = pooled {
                let mut blood = Blood::read(words);
                blood = shed(Some(blood), drips(wound.kind), lasts, (roll, way));
                blood.write(words);
            } else if let Some(at) = at {
                bloodied.insert(at, u32::MAX);
                let (x, y, z) = at;
                commands.push(PluginCommand::Spawn(vec![
                    (
                        InjuryWrites::blood,
                        shed(None, drips(wound.kind), lasts, (roll, way)).to_words(),
                    ),
                    (InjuryWrites::tile, Tile { x, y, z }.to_words()),
                    (
                        InjuryWrites::position,
                        Position {
                            z,
                            ..Position::at(x, y)
                        }
                        .to_words(),
                    ),
                ]));
            }
            // An ailment of age, eased for a while, comes back (D-536); and
            // an organ that nobody eases wastes away.
            if wound.left == 0 && chronic(wound.kind) {
                wound = Wound {
                    left: healing.time(wound.kind),
                    tended: false,
                    dressed: false,
                    ..wound
                };
            }
            if wound.kind == FAILING && !wound.tended && tick.is_multiple_of(fails_every) {
                value_mut(harms, part)
                    .into_iter()
                    .for_each(|words| Harm { amount: 1 }.write(words));
            }
            // Out of the heart, or, of one with none or where the part itself is
            // such, out of that. The dead bleed no more.
            let every = drains(&wound, vital, bleeding, drain_every);
            if let Some(every) = every.filter(|_| living.lives(body)) {
                let parts = links.parts_of(body);
                let mut hearts = parts.iter().copied();
                let heart = hearts.find(|&part| reading.heart.get(part).is_some());
                let from = heart.filter(|_| !vital).unwrap_or(part);
                let due = |at: u64| at.wrapping_add(u64::from(part)).is_multiple_of(every);
                let (_, now, before) = drained.entry(from).or_insert((body, 0, 0));
                *now = now.saturating_add(u32::from(due(tick)));
                *before = before.saturating_add(u32::from(due(tick.wrapping_sub(1))));
            }
            if wound.left == 0 {
                commands.push(PluginCommand::Remove {
                    entity: entity(generations, part),
                    write: InjuryWrites::wound,
                });
            }
            // A broken foot is lame till it heals (D-428).
            // And an aching one, till it is eased (D-536).
            let bad = wound.kind == BROKEN || (wound.kind == ACHE && !wound.tended);
            let foot = reading.foot.get(part).is_some();
            let under = foot && shin_broken(part);
            // Or for good, if it is the one that is lost (D-620): the other is not
            // lame then.
            let parts = links.parts_of(body);
            let other = parts
                .iter()
                .any(|it| *it != part && lames.slots.binary_search(it).is_ok());
            let lost = value_mut(maimeds, body).is_some_and(|words| Maimed::read(words).foot);
            let lame = foot && ((bad && wound.left > 0) || under || (lost && !other));
            if lame != lames.slots.binary_search(&part).is_ok() {
                commands.push(if lame {
                    PluginCommand::Insert {
                        entity: entity(generations, part),
                        write: InjuryWrites::lame,
                        value: Vec::new(),
                    }
                } else {
                    PluginCommand::Remove {
                        entity: entity(generations, part),
                        write: InjuryWrites::lame,
                    }
                });
            }
            wound.write(words);
        }
        // And each foot with no wound of its own, by its shin alone.
        for &foot in reading.foot.slots {
            let body = links.body(foot).unwrap_or(foot);
            let is = lames.slots.binary_search(&foot).is_ok();
            let entity = entity(generations, foot);
            let write = InjuryWrites::lame;
            if wounded.contains(&foot) || is == shin_broken(foot) {
                continue;
            }
            let lost = value_mut(maimeds, body).is_some_and(|words| Maimed::read(words).foot);
            let parts = links.parts_of(body);
            let mut others = parts.iter().filter(|&&it| it != foot);
            let other = others.any(|it| lames.slots.binary_search(it).is_ok());
            let (keeps, value) = (lost && !other, Vec::new());
            commands.extend(match is {
                false => Some(PluginCommand::Insert {
                    entity,
                    write,
                    value,
                }),
                true => (!keeps).then_some(PluginCommand::Remove { entity, write }),
            });
        }
        // What bleeds does not mend: the point that would come back as this
        // lands, the next tick, is taken too. And the last of it is told of; what
        // was taken the tick before is not yet off the health read here.
        let told = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        let next = tick.wrapping_add(1);
        for (from, (body, lost, before)) in drained {
            let health = reading
                .health
                .get(from)
                .map(Health::read)
                .unwrap_or_default();
            let energy = reading
                .energy
                .get(from)
                .map_or(0, |words| Energy::read(words).amount);
            let left = health.amount.saturating_sub(before);
            commands.extend((left > 0 && left <= lost).then(|| {
                let who = entity(generations, body);
                let bled = note(who, chronicle::BLED, Entity::NONE, told, 0);
                PluginCommand::Spawn(vec![(InjuryWrites::note, bled.to_words())])
            }));
            let mends = common_components::hold::mends(health, energy, next, true);
            let taken = lost.saturating_add(u32::from(mends));
            value_mut(harms, from).into_iter().for_each(|words| {
                let amount = Harm::read(words).amount.saturating_add(taken);
                Harm { amount }.write(words);
            });
        }
        // Those that come down with an ailment of age (D-536): a joint, a hand
        // or a foot, or an organ, one that has no wound.
        let now = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        for (body, words) in entries(reading.age) {
            let past = frailty.past(Age::read(words).years);
            let due = tick.wrapping_add(u64::from(body)).is_multiple_of(ail_every);
            let roll = random_u32(seed, tick, body, 21);
            let comes = roll.checked_rem(1000) < Some(past.saturating_mul(ail_odds));
            if !due || !comes || past == 0 || !living.lives(body) {
                continue;
            }
            let organ = |part: u32| {
                let parts = [reading.heart, reading.stomach, reading.eye];
                parts.iter().any(|column| column.get(part).is_some())
            };
            let joint = |part: u32| {
                let parts = [reading.hand, reading.foot, reading.limb];
                parts.iter().any(|column| column.get(part).is_some())
            };
            let sound: Vec<u32> = links
                .parts_of(body)
                .iter()
                .copied()
                .filter(|&part| !wounded.contains(&part) && (organ(part) || joint(part)))
                .collect();
            let which = usize::try_from(random_u32(seed, tick, body, 22)).unwrap_or(0);
            let part = which.checked_rem(sound.len()).and_then(|at| sound.get(at));
            commands.extend(part.into_iter().flat_map(|&part| {
                let kind = if organ(part) { FAILING } else { ACHE };
                let wound = Wound {
                    kind,
                    left: healing.time(kind),
                    ..Wound::default()
                };
                let who = entity(generations, body);
                let told = note(who, chronicle::AILED, Entity::NONE, now, 0);
                [
                    PluginCommand::Insert {
                        entity: entity(generations, part),
                        write: InjuryWrites::wound,
                        value: wound.to_words(),
                    },
                    PluginCommand::Spawn(vec![(InjuryWrites::note, told.to_words())]),
                ]
            }));
        }
        // What is lost for good, this tick, and by whom: one thing at a time (D-620).
        let mut losing: BTreeSet<u32> = BTreeSet::new();
        // New harm: a wound of its kind, or a worse one in place of a
        // lesser one; the same again, its healing begun again.
        for (part, words) in reading
            .harm
            .slots
            .iter()
            .zip(reading.harm.values.chunks(Harm::WORDS))
        {
            let vital = reading.vital.get(*part).is_some();
            let kind = healing.kind_of(Harm::read(words).amount, vital);
            let had = value_mut(wounds, *part).map(|words| Wound::read(words));
            // No wound of it, or a lesser one than it has.
            if kind == 0 || had.is_some_and(|had| had.kind > kind) {
                continue;
            }
            let same = had.filter(|had| had.kind == kind);
            let wound = Wound {
                kind,
                left: healing.time(kind),
                tended: same.is_some_and(|had| had.tended),
                known: same.is_some_and(|had| had.known),
                dressed: same.is_some_and(|had| had.dressed),
            };
            let body = links.body(*part).unwrap_or(*part);
            let bad = maims(kind, maim_odds, random_u32(seed, tick, *part, 67));
            let fresh = same.is_none() && reading.dwarf.get(body).is_some();
            if bad && fresh && losing.insert(body) {
                let had = value_mut(maimeds, body).map(|words| Maimed::read(words));
                let mut now_is = had.unwrap_or_default();
                let told = lose(&mut now_is, &reading, *part);
                match value_mut(maimeds, body) {
                    Some(words) => now_is.write(words),
                    None => commands.push(PluginCommand::Insert {
                        entity: entity(generations, body),
                        write: InjuryWrites::maimed,
                        value: now_is.to_words(),
                    }),
                }
                commands.extend(told.map(|what| {
                    let note = note(entity(generations, body), what, Entity::NONE, now, 0);
                    PluginCommand::Spawn(vec![(InjuryWrites::note, note.to_words())])
                }));
                if told == Some(chronicle::LOST_FOOT) && lames.slots.binary_search(part).is_err() {
                    commands.push(PluginCommand::Insert {
                        entity: entity(generations, *part),
                        write: InjuryWrites::lame,
                        value: Vec::new(),
                    });
                }
            }
            match value_mut(wounds, *part) {
                Some(words) if wounded.contains(part) => wound.write(words),
                _ => commands.push(PluginCommand::Insert {
                    entity: entity(generations, *part),
                    write: InjuryWrites::wound,
                    value: wound.to_words(),
                }),
            }
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

/// Takes from one that `had` so much what was hurt of it, the part `part`, for good: an
/// eye, a hand or a foot, if it has not lost the like, and what that is told as; of any
/// other it bears a scar.
fn lose(had: &mut Maimed, reading: &InjuryReads<'_>, part: u32) -> Option<u32> {
    let is = |column: ColumnRef<'_>| column.get(part).is_some();
    let (lost, told) = if is(reading.eye) {
        (&mut had.eye, chronicle::LOST_EYE)
    } else if is(reading.hand) {
        (&mut had.hand, chronicle::LOST_HAND)
    } else if is(reading.foot) {
        (&mut had.foot, chronicle::LOST_FOOT)
    } else {
        had.scars = had.scars.saturating_add(1);
        return None;
    };
    if std::mem::replace(lost, true) {
        had.scars = had.scars.saturating_add(1);
        return None;
    }
    Some(told)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[allow(unused_imports)]
    use colony_core::injury::*;

    #[test]
    fn harm_leaves_a_wound_of_a_kind_by_how_much_and_each_heals_in_its_time() {
        // D-427.
        let healing = Healing {
            bruise_at: 2,
            cut_at: 8,
            deep_at: 15,
            broken_at: 25,
            heal: [10, 20, 30, 40, 50, 50],
        };
        assert_eq!(healing.kind(0), 0);
        assert_eq!(healing.kind(3), BRUISE);
        assert_eq!(healing.kind(8), CUT);
        assert_eq!(healing.kind(20), DEEP_CUT);
        assert_eq!(healing.kind(99), BROKEN);
        assert_eq!(healing.time(BRUISE), 10);
        assert_eq!(healing.time(BROKEN), 40);
        assert_eq!(healing.time(0), 0);
        assert!(!needs_tending(CUT) && needs_tending(DEEP_CUT) && needs_tending(BROKEN));
        let limb = |kind, tended, age| bleeds(kind, false, tended, (age, 9));
        assert!(limb(CUT, false, 0) && limb(DEEP_CUT, false, 99));
        assert!(!limb(CUT, false, 9), "clotted (D-484)");
        let dry = |kind, tended| !limb(kind, tended, 0);
        // D-645: of the heart no cut clots, and the worst of blows is a deep one.
        assert!(bleeds(CUT, true, false, (99, 9)) && !bleeds(CUT, true, true, (0, 9)));
        assert!(grave(CUT, true) && !grave(CUT, false) && !grave(BRUISE, true));
        let worst = [true, false].map(|vital| healing.kind_of(99, vital));
        assert_eq!(worst, [DEEP_CUT, BROKEN]);
        let drained = |kind, vital| {
            let wound = Wound {
                kind,
                ..Wound::default()
            };
            drains(&wound, vital, true, (1, 2, 3, 4))
        };
        let all = [
            (DEEP_CUT, true),
            (CUT, true),
            (DEEP_CUT, false),
            (CUT, false),
        ];
        assert_eq!(
            all.map(|(kind, vital)| drained(kind, vital)),
            [1, 2, 3, 4].map(Some)
        );
        assert!(dry(DEEP_CUT, true) && dry(BROKEN, false) && dry(BRUISE, false));
        // D-428: who treats it, and what dresses it.
        assert_eq!(treated_by(BROKEN), roles::BONESETTER);
        assert_eq!(treated_by(DEEP_CUT), roles::SUTURER);
        assert_eq!(supply_for(BROKEN), colony_core::content::kinds::SPLINT);
        assert_eq!(supply_for(DEEP_CUT), colony_core::content::kinds::BANDAGE);
        // D-536: an ailment of age, a remedy, and the herbalist's.
        assert_eq!(treated_by(FAILING), roles::HERBALIST);
        assert_eq!(supply_for(ACHE), colony_core::content::kinds::REMEDY);
        assert!(is_dressing(supply_for(ACHE)) && is_dressing(supply_for(CUT)));
        assert!(!is_dressing(colony_core::content::kinds::COIN));
        let with = |kind, tended| Wound {
            kind,
            tended,
            ..Wound::default()
        };
        assert!(wants_bed(&with(FAILING, false)) && !wants_bed(&with(FAILING, true)));
        assert!(!wants_bed(&with(ACHE, false)) && wants_bed(&with(BROKEN, true)));
    }
}

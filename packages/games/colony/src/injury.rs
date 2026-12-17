//! Wounds (D-427): harm done to a part leaves a wound of a kind by how
//! much, a bruise, a cut, a deep cut or a broken bone, each healing over
//! its own time. A bruise and a cut heal of themselves; a deep cut and a
//! broken bone only once a healer has tended them, and the faster with
//! the body asleep in a bed. A cut or a deep cut not tended bleeds on the
//! floor the body walks over, now and then, and the blood lies there a
//! while. Healed, the wound is gone.
//!
//! Settings: `cut_at`, `deep_at` and `broken_at`, the harm a tick that
//! makes each kind, a bruise below; `bruise_heal`, `cut_heal`,
//! `deep_heal` and `broken_heal`, the ticks each takes to heal;
//! `bleed_every`, how often a bleeding wound leaves blood; and
//! `blood_lasts`, how long the blood lies.

use super::*;
use crate::tuning::tuned;

/// The injury kernel.
pub struct Injure;

/// The kinds of wound, as the Wound schema numbers them. Not tuning:
/// numbers that name them (D-390).
pub(crate) const BRUISE: u32 = 1;
/// Not tuning: a number that names it (D-390).
pub(crate) const CUT: u32 = 2;
/// Not tuning: a number that names it (D-390).
pub(crate) const DEEP_CUT: u32 = 3;
/// Not tuning: a number that names it (D-390).
pub(crate) const BROKEN: u32 = 4;

/// How a wound comes of harm and heals, as the settings say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Healing {
    pub(crate) cut_at: u32,
    pub(crate) deep_at: u32,
    pub(crate) broken_at: u32,
    pub(crate) heal: [u32; 4],
}

impl Healing {
    /// The kind of wound `harm` in a tick leaves: none for none.
    pub(crate) fn kind(&self, harm: u32) -> u32 {
        match harm {
            0 => 0,
            _ if harm >= self.broken_at => BROKEN,
            _ if harm >= self.deep_at => DEEP_CUT,
            _ if harm >= self.cut_at => CUT,
            _ => BRUISE,
        }
    }

    /// The ticks a wound of `kind` takes to heal.
    pub(crate) fn time(&self, kind: u32) -> u32 {
        kind.checked_sub(1)
            .and_then(|at| self.heal.get(usize::try_from(at).ok()?).copied())
            .unwrap_or(0)
    }
}

/// The role that treats a wound of `kind` (D-428): a broken bone the bone
/// setter's, a cut the suturer's.
pub(crate) fn treated_by(kind: u32) -> u32 {
    if kind == BROKEN {
        roles::BONESETTER
    } else {
        roles::SUTURER
    }
}

/// What dresses a wound of `kind` (D-428): a broken bone a splint, a cut
/// a bandage.
pub(crate) fn supply_for(kind: u32) -> u32 {
    if kind == BROKEN {
        crate::content::kinds::SPLINT
    } else {
        crate::content::kinds::BANDAGE
    }
}

/// Whether a wound of `kind` heals only once tended.
pub(crate) fn needs_tending(kind: u32) -> bool {
    kind >= DEEP_CUT
}

/// Whether a wound of `kind`, `tended` or not, bleeds.
pub(crate) fn bleeds(kind: u32, tended: bool) -> bool {
    !tended && (kind == CUT || kind == DEEP_CUT)
}

antwika_abi::reads! {
    /// The components `injury` reads.
    pub struct InjuryReads {
        harm: crate::Harm,
        attached: crate::Attached,
        walker: crate::Walker,
        rest: crate::Rest,
        dwarf: crate::Mind,
        bed: crate::Bed,
        tile: crate::Tile,
        foot: crate::Foot,
        hospital: crate::Hospital,
        stack: crate::Stack,
    }
}

antwika_abi::writes! {
    /// The components `injury` writes, and those it spawns with.
    pub struct InjuryWrites {
        wound: crate::Wound,
        blood: crate::Blood,
        lame: crate::Lame,
    }
    spawns {
        tile: crate::Tile,
        position: crate::Position,
    }
}

impl CpuKernel for Injure {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = InjuryReads::of(kernel);
        let healing = Healing {
            cut_at: tuned(kernel, "cut_at")?,
            deep_at: tuned(kernel, "deep_at")?,
            broken_at: tuned(kernel, "broken_at")?,
            heal: [
                tuned(kernel, "bruise_heal")?,
                tuned(kernel, "cut_heal")?,
                tuned(kernel, "deep_heal")?,
                tuned(kernel, "broken_heal")?,
            ],
        };
        let bleed_every = tuned::<u64>(kernel, "bleed_every")?.max(1);
        let blood_lasts: u32 = tuned(kernel, "blood_lasts")?;
        let (tick, generations) = (kernel.tick(), kernel.generations());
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
        let Some(InjuryWrites {
            wound: wounds,
            blood: bloods,
            lame: lames,
            ..
        }) = InjuryWrites::of(kernel)
        else {
            return Err(1);
        };
        let mut commands: Vec<PluginCommand> = Vec::new();
        // The blood lying, drying away.
        let mut bloodied: BTreeSet<Spot> = BTreeSet::new();
        for (slot, words) in bloods.entries() {
            let mut blood = Blood::read(words);
            blood.left = blood.left.saturating_sub(1);
            blood.write(words);
            let gone = blood.left == 0;
            commands.extend(gone.then(|| PluginCommand::Despawn(entity(generations, slot))));
            bloodied.extend(
                reading
                    .tile
                    .get(slot)
                    .map(Tile::read)
                    .filter(|_| !gone)
                    .map(|tile| (tile.x, tile.y, tile.z)),
            );
        }
        // The wounds there are, healing; tended where a healer is.
        let mut wounded: BTreeSet<u32> = BTreeSet::new();
        for (part, words) in wounds.entries() {
            wounded.insert(part);
            let mut wound = Wound::read(words);
            let body = links.body(part).unwrap_or(part);
            // Looked at first, then tended (D-428).
            wound.known = wound.known || examining.contains(&body);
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
            let heals = !needs_tending(wound.kind) || wound.tended;
            let pace = 1_u32
                .saturating_add(u32::from(abed(body) || ward.is_some()))
                .saturating_add(u32::from(wound.dressed));
            if heals {
                wound.left = wound.left.saturating_sub(pace);
            }
            // Bleeding, now and then, where it stands, if no blood is
            // there yet.
            let due = tick
                .wrapping_add(u64::from(part))
                .is_multiple_of(bleed_every);
            if let Some(at) = stands(body)
                .filter(|&at| due && bleeds(wound.kind, wound.tended) && bloodied.insert(at))
            {
                let (x, y, z) = at;
                commands.push(PluginCommand::Spawn(vec![
                    (InjuryWrites::blood, Blood { left: blood_lasts }.to_words()),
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
            if wound.left == 0 {
                commands.push(PluginCommand::Remove {
                    entity: entity(generations, part),
                    write: InjuryWrites::wound,
                });
            }
            // A broken foot is lame till it heals (D-428).
            let lame = wound.kind == BROKEN && wound.left > 0 && reading.foot.get(part).is_some();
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
        // New harm: a wound of its kind, or a worse one in place of a
        // lesser one; the same again, its healing begun again.
        for (part, words) in reading
            .harm
            .slots
            .iter()
            .zip(reading.harm.values.chunks(Harm::WORDS))
        {
            let kind = healing.kind(Harm::read(words).amount);
            if kind == 0 {
                continue;
            }
            let had = value_mut(wounds, *part).map(|words| Wound::read(words));
            if had.is_some_and(|had| had.kind > kind) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harm_leaves_a_wound_of_a_kind_by_how_much_and_each_heals_in_its_time() {
        // D-427.
        let healing = Healing {
            cut_at: 8,
            deep_at: 15,
            broken_at: 25,
            heal: [10, 20, 30, 40],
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
        assert!(bleeds(CUT, false) && bleeds(DEEP_CUT, false));
        assert!(!bleeds(DEEP_CUT, true) && !bleeds(BROKEN, false) && !bleeds(BRUISE, false));
        // D-428: who treats it, and what dresses it.
        assert_eq!(treated_by(BROKEN), roles::BONESETTER);
        assert_eq!(treated_by(DEEP_CUT), roles::SUTURER);
        assert_eq!(supply_for(BROKEN), crate::content::kinds::SPLINT);
        assert_eq!(supply_for(DEEP_CUT), crate::content::kinds::BANDAGE);
    }
}

//! The `mourn` system.

use colony_core::mourn::{MournReads, MournWrites, Weighing, family, wears};
#[allow(unused_imports)]
use colony_core::*;
use common_components::speech::DEATH;

/// The mourning kernel (D-531, D-532). Settings: `width`, `height` and
/// `sight`, as `feel` has them; `stranger` and `kin_grief`, as [`Weighing`]
/// has them; `missed_after`, the ticks before one that never came back is
/// missed, by those it weighs `missed_from` on; and `eased` and `lingers`, as
/// [`wears`] has them.
pub struct Mourning;

impl CpuKernel for Mourning {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        use colony_core::tuning::tuned;
        let reading = MournReads::of(kernel);
        let bounds: (i32, i32) = (tuned(kernel, "width")?, tuned(kernel, "height")?);
        let range: u32 = tuned(kernel, "sight")?;
        let weighing = Weighing {
            stranger: tuned(kernel, "stranger")?,
            kin: tuned(kernel, "kin_grief")?,
        };
        let missed: (u32, u32) = (
            tuned(kernel, "missed_after")?,
            tuned(kernel, "missed_from")?,
        );
        let easing: (u32, u32) = (tuned(kernel, "eased")?, tuned(kernel, "lingers")?);
        let now = u32::try_from(kernel.tick() & u64::from(u32::MAX)).unwrap_or(0);
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let living = Living::shared(kernel.frame(), &links, reading.health, reading.vital);
        let stands = |slot: u32| {
            let walker = Walker::read(reading.walker.get(slot)?);
            Some((walker.x, walker.y, walker.z))
        };
        let dwarves: Vec<u32> = entries(reading.dwarf)
            .map(|(slot, _)| slot)
            .filter(|&slot| reading.species.get(slot).is_none())
            .collect();
        let bodies: Vec<(u32, Spot)> = dwarves
            .iter()
            .filter(|&&slot| !living.lives(slot))
            .filter_map(|&slot| Some((slot, stands(slot)?)))
            .collect();
        let sight = colony_core::feel::Sight::new(
            kernel.frame(),
            (
                reading.chunk,
                reading.solid,
                reading.tile,
                reading.size,
                reading.air,
            ),
            bounds,
            range,
        );
        let Some(MournWrites {
            dead: deads,
            loss: losses,
            ..
        }) = MournWrites::of(kernel)
        else {
            return Err(1);
        };
        if bodies.is_empty() {
            return Ok(());
        }
        let thing = |slot: u32| entity(generations, slot);
        let mut commands: Vec<PluginCommand> = Vec::new();
        // The dead marked as such, and the funeral of one laid in its grave
        // begun (D-533).
        let graves: BTreeSet<Spot> = entries(reading.mark)
            .filter(|(_, words)| Mark::read(words).kind == GRAVE_MARK)
            .filter_map(|(mark, _)| reading.tile.get(mark).map(Tile::read))
            .map(|tile| (tile.x, tile.y, tile.z))
            .collect();
        let mut since: BTreeMap<u32, u32> = BTreeMap::new();
        for &(body, at) in &bodies {
            match value_mut(deads, body) {
                Some(words) => {
                    let mut dead = Dead::read(words);
                    if dead.wake == 0 && graves.contains(&at) {
                        dead.wake = now.max(1);
                    }
                    dead.write(words);
                    since.insert(body, dead.since);
                }
                None => {
                    since.insert(body, now);
                    commands.push(PluginCommand::Insert {
                        entity: thing(body),
                        write: MournWrites::dead,
                        value: Dead {
                            since: now,
                            wake: 0,
                        }
                        .to_words(),
                    });
                }
            }
        }
        let kin: Vec<(u32, u32)> = entries(reading.kin)
            .map(|(_, words)| Kin::read(words))
            .map(|kin| (kin.parent.slot, kin.child.slot))
            .collect();
        let warmth: BTreeMap<(u32, u32), i32> = entries(reading.regard)
            .map(|(_, words)| Regard::read(words))
            .filter(|regard| !living.lives(regard.whom.slot))
            .map(|regard| ((regard.who.slot, regard.whom.slot), regard.warmth))
            .collect();
        let weighs = |who: u32, of: u32| {
            let warmth = warmth.get(&(who, of)).copied().unwrap_or(0);
            weighing.weight(warmth, family(&kin, who, of))
        };
        let buried = |body: u32| reading.buried.get(body).is_some();
        // Who learned of whom this tick, of those not at rest: found, seen
        // where it lies, or told of by another.
        let mut learned: BTreeMap<(u32, u32), (Spot, Entity)> = BTreeMap::new();
        for heard in entries(reading.heard).map(|(_, words)| Heard::read(words)) {
            if heard.topic == DEATH && now.wrapping_sub(heard.said) <= 2 {
                learned
                    .entry((heard.who.slot, heard.about.slot))
                    .or_insert(((heard.x, heard.y, heard.z), heard.speaker));
            }
        }
        for &who in &dwarves {
            let asleep = reading
                .rest
                .get(who)
                .is_some_and(|words| Rest::read(words).asleep);
            let Some(from) = stands(who).filter(|_| living.lives(who) && !asleep) else {
                continue;
            };
            for &(body, at) in bodies.iter().filter(|&&(body, _)| !buried(body)) {
                if sight.sees(from, at) {
                    learned.insert((who, body), (at, Entity::NONE));
                }
            }
        }
        // What each knows already: where it lies, seen anew; how the grief of
        // it wears off; and no more once either is gone.
        let mut known: BTreeSet<(u32, u32)> = BTreeSet::new();
        let mut notes: Vec<Note> = Vec::new();
        for (slot, words) in losses.entries() {
            let mut loss = Loss::read(words);
            let (who, of) = (loss.who.slot, loss.of.slot);
            known.insert((who, of));
            // No more once whoever grieved is dead too.
            let over = !living.lives(who) || !since.contains_key(&of);
            commands.extend(over.then(|| PluginCommand::Despawn(thing(slot))));
            if let Some(&((x, y, z), told)) = learned.get(&(who, of)) {
                if loss.missing {
                    loss.missing = false;
                    (loss.since, loss.told) = (now, told);
                    notes.push(learnt(thing(who), thing(of), now, loss.weight));
                }
                (loss.x, loss.y, loss.z) = (x, y, z);
            }
            // At its funeral, by the grave (D-533).
            loss.farewell =
                loss.farewell
                    || reading.dwarf.get(who).map(Mind::read).is_some_and(|mind| {
                        mind.task == MOURN && mind.working && mind.aid == loss.of
                    });
            let due = wears(&loss, buried(of), easing)
                .is_some_and(|every| now.wrapping_add(slot).is_multiple_of(every.max(1)));
            loss.weight = loss.weight.saturating_sub(u32::from(due));
            loss.write(words);
        }
        // News of it, to each that learned; and missed, by those it weighs
        // on, once it has been gone so long.
        let mut lose = |who: u32, of: u32, (x, y, z): Spot, told: Entity, missing: bool| {
            let weight = weighs(who, of);
            if !missing {
                notes.push(learnt(thing(who), thing(of), now, weight));
            }
            let loss = Loss {
                who: thing(who),
                of: thing(of),
                x,
                y,
                z,
                since: now,
                told,
                weight,
                missing,
                farewell: false,
            };
            commands.push(PluginCommand::Spawn(vec![(
                MournWrites::loss,
                loss.to_words(),
            )]));
        };
        for (&(who, of), &(at, told)) in &learned {
            if !known.contains(&(who, of)) && since.contains_key(&of) && living.lives(who) {
                lose(who, of, at, told, false);
            }
        }
        for &(body, at) in &bodies {
            let gone = since.get(&body).map_or(0, |&since| now.wrapping_sub(since));
            if gone != missed.0 {
                continue;
            }
            let alive = dwarves.iter().copied().filter(|&who| living.lives(who));
            let misses = alive.filter(|&who| {
                let pair = (who, body);
                let unknown = !known.contains(&pair) && !learned.contains_key(&pair);
                unknown && weighs(who, body) >= missed.1
            });
            misses.for_each(|who| lose(who, body, at, Entity::NONE, true));
        }
        commands.extend(
            notes
                .into_iter()
                .map(|note| PluginCommand::Spawn(vec![(MournWrites::note, note.to_words())])),
        );
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

/// A note that `who` learned of the death of `of`, which weighs so on it.
fn learnt(who: Entity, of: Entity, now: u32, weight: u32) -> Note {
    note(
        who,
        chronicle::GRIEVED,
        of,
        now,
        i32::try_from(weight).unwrap_or(i32::MAX),
    )
}

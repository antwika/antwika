//! Seeing and remembering things (D-78).
//!
//! A body with eyes looks round once every `turns` ticks, each in its
//! turn (the system itself runs every tick), and sees things within
//! `sight` tiles, across, down and up through the levels, that neither rock nor anything solid stands
//! between, nor a floor: a body sees another level only through air
//! (D-89). It sees things lying there, held there, and, within its
//! reach on its own level, inside containers that are not locked
//! against it.
//! By touch, with or without eyes, it knows what its own parts hold, what
//! it wears (D-111), and what is inside what they hold. Each body that remembers anything, or
//! has eyes, keeps a Recall of every thing it has seen: updated while it
//! sees it, marked gone when it looks where it remembers the thing and
//! the thing is not there. A gone memory of a thing not its own is
//! forgotten; one of its own stays, for its mind to search from. A body
//! holds at most `memories` memories it may forget, if set (D-101): past
//! that, it forgets the least vivid first, as a game's Vivid has them,
//! and among equals those it saw longest ago (D-105). It may forget
//! anything but what it saw at its last look, its own things and what
//! is inside them, which it holds besides. With `others_held` 0, it
//! does not remember what another body holds, wears or keeps inside
//! those, which it could not take (D-126); what crowds see then grows
//! with them, not with its square.

use antwika_abi::command_words::PluginCommand;
use antwika_abi::kernel::{CpuKernel, Kernel};
use antwika_domain::entity::Entity;
use antwika_domain::storage::ColumnRef;
use common_components::hold::{HELD, INSIDE, LOOSE, Links, Living, PART, WORN, alive, near, works};
use common_components::places::Places;
use common_components::rules::entity;
use common_components::speech::TELL;
use common_components::terrain::{Spot, Terrain};
use common_components::{Heard, Lock, Recall, Tile, Vivid, Walker};
use std::collections::{BTreeMap, BTreeSet};

/// A slot as an index; a slot, 32 bits, always fits.
fn index(slot: u32) -> usize {
    usize::try_from(slot).unwrap_or_default()
}

/// The perceive kernel. Setting: `sight`, how far a body sees.
pub struct Perceive;

/// What the kernel knows of the world, to judge what a body sees.
struct World<'a> {
    links: std::sync::Arc<Links>,
    walkers: ColumnRef<'a>,
    tiles: ColumnRef<'a>,
    locks: ColumnRef<'a>,
    terrain: std::sync::Arc<Terrain>,
    generations: &'a [u32],
    sight: i32,
    /// Which run of the kernel this is, for the lines of sight traced in
    /// it.
    run: u64,
}

/// Whether each line of sight, from tile to tile, is clear.
type Traced = BTreeMap<(Spot, Spot), bool>;

/// The runs of the kernel, each its own number.
static RUNS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

thread_local! {
    /// Lines of sight a thread traced in a run, from tile to tile: things
    /// crowd on few tiles, so most are asked again (D-126); each thread
    /// its own, as bodies look side by side (D-135).
    static TRACED: std::cell::RefCell<(u64, Traced)> =
        std::cell::RefCell::default();
}

/// A memory a body may forget: how vivid it is, when it last saw the
/// thing, the thing, the memory's slot, and what the thing was in.
type Forgettable = (u32, u32, u32, u32, Entity);

/// One body's senses.
#[derive(Clone, Copy)]
struct Senses {
    body: u32,
    at: Spot,
    eyes: bool,
}

impl World<'_> {
    /// Where a thing is: where what it hangs from walks or lies, and on
    /// which level.
    fn spot(&self, slot: u32) -> Option<Spot> {
        let (root, _) = self.links.root(slot);
        self.walkers
            .get(root)
            .map(Walker::read)
            .map(|walker| (walker.x, walker.y, walker.z))
            .or_else(|| {
                self.tiles
                    .get(root)
                    .map(Tile::read)
                    .map(|tile| (tile.x, tile.y, tile.z))
            })
    }

    /// Whether `senses` would see a thing at `at`, if it were there.
    fn in_view(&self, senses: Senses, at: Spot) -> bool {
        let range = self.sight.unsigned_abs();
        senses.eyes
            && at.0.abs_diff(senses.at.0) <= range
            && at.1.abs_diff(senses.at.1) <= range
            && at.2.abs_diff(senses.at.2) <= range
            && TRACED.with(|traced| {
                let mut traced = traced.borrow_mut();
                if traced.0 != self.run {
                    *traced = (self.run, BTreeMap::new());
                }
                *traced
                    .1
                    .entry((senses.at, at))
                    .or_insert_with(|| self.terrain.sees(senses.at, at))
            })
    }

    /// Whether `senses` can look inside `container`: within reach, not
    /// locked against its body, and itself seen.
    fn looks_into(&self, senses: Senses, container: u32, depth: u32) -> bool {
        let unlocked = self
            .locks
            .get(container)
            .map(Lock::read)
            .is_none_or(|lock| {
                alive(self.generations, lock.key) && self.links.root(lock.key.slot).0 == senses.body
            });
        unlocked
            && self.spot(container).is_some_and(|at| {
                at.2 == senses.at.2 && near((at.0, at.1), (senses.at.0, senses.at.1))
            })
            && self.sees(senses, container, depth)
    }

    /// Whether `senses` sees, or feels, `thing`, looking at most `depth`
    /// containers deep.
    fn sees(&self, senses: Senses, thing: u32, depth: u32) -> bool {
        let link = self.links.of(thing).unwrap_or_default();
        depth.checked_sub(1).is_some_and(|depth| match link.how {
            INSIDE => self.looks_into(senses, link.to.slot, depth),
            HELD if self.links.body(link.to.slot) == Some(senses.body) => true,
            WORN if link.to.slot == senses.body => true,
            _ => self.spot(thing).is_some_and(|at| self.in_view(senses, at)),
        })
    }
}

antwika_abi::reads! {
    /// The components `perceive` reads.
    pub struct PerceiveReads {
        eye: crate::Eye,
        walker: crate::Walker,
        tile: crate::Tile,
        attached: crate::Attached,
        solid: crate::Solid,
        size: crate::Size,
        lock: crate::Lock,
        chunk: crate::Chunk,
        air: crate::Air,
        health: crate::Health,
        heard: crate::Heard,
        vital: crate::Vital,
        vivid: crate::Vivid,
    }
}

antwika_abi::writes! {
    /// The components `perceive` writes.
    pub struct PerceiveWrites {
        recall: crate::Recall,
    }
}

impl CpuKernel for Perceive {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = PerceiveReads::of(kernel);
        let sight = i32::try_from(kernel.setting("sight", 6)).unwrap_or(6);
        // Each body looks round once every `turns` ticks, in turn.
        let every = u64::try_from(kernel.setting("turns", 1))
            .unwrap_or(1)
            .max(1);
        let now = kernel.tick();
        let most = usize::try_from(kernel.setting("memories", 0)).unwrap_or(0);
        let others_held = kernel.setting("others_held", 1) != 0;
        let looking = |body: u32| u64::from(body).wrapping_add(now).is_multiple_of(every);
        let PerceiveReads {
            eye: eyes,
            walker: walkers,
            tile: tiles,
            attached,
            solid: solids,
            size: sizes,
            lock: locks,
            chunk: chunks,
            ..
        } = reading;
        let (healths, heards, vitals) = (reading.health, reading.heard, reading.vital);
        let vivid = |slot| {
            reading
                .vivid
                .get(slot)
                .map_or(0, |words| Vivid::read(words).amount)
        };
        let generations = kernel.generations();
        let frame = kernel.frame();
        let tick = u32::try_from(kernel.tick() & u64::from(u32::MAX)).unwrap_or(0);
        let terrain = Terrain::sensed(
            kernel.frame(),
            chunks,
            solids.slots,
            tiles,
            sizes,
            reading.air,
        );
        let world = World {
            links: Links::shared(kernel.frame(), attached, generations),
            walkers,
            tiles,
            locks,
            terrain,
            generations,
            sight,
            run: RUNS
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                .wrapping_add(1),
        };
        let Some(PerceiveWrites {
            recall: memories, ..
        }) = PerceiveWrites::of(kernel)
        else {
            return Err(1);
        };
        // Who perceives: bodies with eyes, and bodies that remember.
        let mut bodies: Vec<u32> = eyes
            .slots
            .iter()
            .filter_map(|&eye| world.links.body(eye))
            .collect();
        bodies.extend(
            memories
                .values
                .chunks(Recall::WORDS)
                .map(|words| Recall::read(words).who.slot),
        );
        bodies.sort_unstable();
        bodies.dedup();
        let living = Living::shared(frame, &world.links, healths, vitals);
        let senses: BTreeMap<u32, Senses> = bodies
            .into_iter()
            // The dead perceive nothing (D-95).
            .filter(|&body| living.lives(body))
            .filter_map(|body| {
                let at = world.spot(body)?;
                let eyes =
                    world.links.parts_of(body).iter().any(|&part| {
                        eyes.get(part).is_some() && works(&world.links, healths, part)
                    });
                Some((body, Senses { body, at, eyes }))
            })
            .collect();
        // What each body perceives now: every thing it sees or feels,
        // asked first of the things in the areas round it (D-99).
        // By slot (D-136).
        let size = attached
            .slots
            .last()
            .map_or(0, |&last| index(last).saturating_add(1));
        let mut things: Vec<bool> = vec![false; size];
        for &slot in attached.slots {
            things[index(slot)] = world.links.of(slot).is_some_and(|link| link.how != PART);
        }
        let is_thing = |slot: u32| things.get(index(slot)).copied().unwrap_or(false);
        let places = Places::shared(frame, &world.links, walkers, tiles, attached);
        // Not heeding what others hold, a body looks among the things no
        // body holds, wears or carries, and feels its own: filed once a
        // run, not sifted from every body's things round each (D-130).
        let root_of = |thing: u32| world.links.root(thing).0;
        let free =
            (!others_held).then(|| places.only(|thing| walkers.get(root_of(thing)).is_none()));
        let mut owned_by: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        if !others_held {
            for thing in attached
                .slots
                .iter()
                .copied()
                .filter(|&slot| is_thing(slot))
            {
                let root = root_of(thing);
                if root != thing && walkers.get(root).is_some() {
                    owned_by.entry(root).or_default().push(thing);
                }
            }
        }
        let reach = sight.max(0).unsigned_abs();
        let mut seen: BTreeMap<(u32, u32), Recall> = BTreeMap::new();
        // Each body that looks this tick, side by side (D-135).
        let lookers: Vec<(u32, Senses)> = senses
            .iter()
            .filter(|&(&body, _)| looking(body))
            .map(|(&body, &sense)| (body, sense))
            .collect();
        let sights = antwika_domain::cores::side_by_side(&lookers, 16, |&(body, sense)| {
            // Within sight first: the areas round it hold far more (D-126).
            let within = |(x, y, z): Spot| {
                x.abs_diff(sense.at.0) <= reach
                    && y.abs_diff(sense.at.1) <= reach
                    && z.abs_diff(sense.at.2) <= reach
            };
            let candidates = match &free {
                Some(free) => {
                    let mut near = free.near(sense.at, reach);
                    near.extend(
                        owned_by
                            .get(&body)
                            .into_iter()
                            .flatten()
                            .map(|&thing| (thing, sense.at)),
                    );
                    near
                }
                None => places.near(sense.at, reach),
            };
            let near = candidates
                .into_iter()
                .filter(|&(_, at)| within(at))
                .filter(|&(thing, _)| is_thing(thing));
            // Another body's things, unless it heeds them.
            let heeded = |thing: u32| {
                let (root, _) = world.links.root(thing);
                others_held || root == body || walkers.get(root).is_none()
            };
            let sighted = near.filter(|&(thing, _)| heeded(thing) && world.sees(sense, thing, 8));
            let mut sights: Vec<(u32, Recall)> = Vec::new();
            for (thing, (x, y, z)) in sighted {
                let link = world.links.of(thing).unwrap_or_default();
                let recall = Recall {
                    who: entity(generations, body),
                    what: entity(generations, thing),
                    by: if link.how == LOOSE {
                        Entity::NONE
                    } else {
                        link.to
                    },
                    x,
                    y,
                    z,
                    how: link.how,
                    seen: tick,
                    mine: false,
                    gone: false,
                    told: Entity::NONE,
                };
                sights.push((thing, recall));
            }
            sights
        });
        for (&(body, _), sights) in lookers.iter().zip(sights) {
            for (thing, recall) in sights {
                seen.insert((body, thing), recall);
            }
        }
        // What each body was told where a thing is, heard last tick, but
        // for what it has seen as lately or since (D-92).
        let told: Vec<Heard> = heards
            .values
            .chunks(Heard::WORDS)
            .map(Heard::read)
            .filter(|heard| {
                heard.topic == TELL
                    && tick.wrapping_sub(heard.said) == 2
                    && alive(generations, heard.about)
            })
            .collect();
        // Only the memories of what was told (D-136).
        let asked: BTreeSet<(u32, u32)> = told
            .iter()
            .map(|heard| (heard.who.slot, heard.about.slot))
            .collect();
        let known: BTreeMap<(u32, u32), u32> = memories
            .values
            .chunks(Recall::WORDS)
            .map(Recall::read)
            .map(|memory| ((memory.who.slot, memory.what.slot), memory.seen))
            .filter(|(key, _)| asked.contains(key))
            .collect();
        for heard in told {
            let key = (heard.who.slot, heard.about.slot);
            let fresher = known.get(&key).is_some_and(|&seen| seen >= heard.said);
            if !fresher {
                seen.entry(key).or_insert(Recall {
                    who: heard.who,
                    what: heard.about,
                    by: Entity::NONE,
                    x: heard.x,
                    y: heard.y,
                    z: heard.z,
                    how: LOOSE,
                    seen: heard.said,
                    mine: false,
                    gone: false,
                    told: heard.speaker,
                });
            }
        }
        let mut commands = Vec::new();
        // What each body remembers on that it may forget.
        let mut kept: BTreeMap<u32, Vec<Forgettable>> = BTreeMap::new();
        let mut owned: BTreeSet<(u32, Entity)> = BTreeSet::new();
        // Whether each memory a body would find gone, were it not seen
        // now: whether it would see where the thing was. Worked out side
        // by side (D-136), but for those seen now.
        let recalled: Vec<Recall> = memories
            .values
            .chunks(Recall::WORDS)
            .map(Recall::read)
            .collect();
        let would_go = |memory: &Recall, sense: Senses| {
            looking(memory.who.slot)
                && (!alive(generations, memory.what)
                    || if memory.how == INSIDE {
                        world.looks_into(sense, memory.by.slot, 8)
                    } else {
                        world.in_view(sense, (memory.x, memory.y, memory.z))
                    })
        };
        let goes = antwika_domain::cores::side_by_side(&recalled, 256, |memory| {
            let key = (memory.who.slot, memory.what.slot);
            let sense = senses.get(&memory.who.slot)?;
            let seen_now = seen.contains_key(&key) && alive(generations, memory.what);
            (!seen_now).then(|| would_go(memory, *sense))
        });
        for ((slot, value), gone) in memories.entries().zip(goes) {
            let mut memory = Recall::read(value);
            let key = (memory.who.slot, memory.what.slot);
            let Some(&sense) = senses.get(&memory.who.slot) else {
                continue;
            };
            // A sighting is of the thing remembered only while it lives:
            // a new thing in a dead one's slot, a pick sharpened, say, is
            // left to be remembered as itself, where before the dead
            // memory took the sighting and the new thing was never seen.
            match alive(generations, memory.what)
                .then(|| seen.remove(&key))
                .flatten()
            {
                Some(now) => {
                    memory = Recall {
                        mine: memory.mine,
                        ..now
                    };
                }
                None => {
                    // Where it would be seen, if it were still there and the
                    // body looked round this tick: worked out above, but for
                    // a memory of a thing seen now that another memory of
                    // the same took first.
                    memory.gone |= gone.unwrap_or_else(|| would_go(&memory, sense));
                }
            }
            if memory.gone && !memory.mine {
                commands.push(PluginCommand::Despawn(entity(generations, slot)));
            } else if memory.mine {
                owned.insert((memory.who.slot, memory.what));
            } else {
                let weight = vivid(slot);
                kept.entry(memory.who.slot).or_default().push((
                    weight,
                    memory.seen,
                    memory.what.slot,
                    slot,
                    memory.by,
                ));
            }
            memory.write(value);
        }
        // Past its most of what it may forget, a body forgets the least
        // vivid, and among equals what it saw longest ago (D-101, D-105):
        // what it knows by touch or sees it holds besides.
        for (who, mut forgettable) in kept.into_iter().filter(|_| most > 0) {
            // What it saw at its last look it would only see again.
            let lately = |seen: u32| u64::from(tick.wrapping_sub(seen)) < every;
            forgettable.retain(|&(_, seen, .., by)| !owned.contains(&(who, by)) && !lately(seen));
            forgettable.sort_unstable();
            let over = forgettable.len().saturating_sub(most);
            commands.extend(
                forgettable
                    .into_iter()
                    .take(over)
                    .map(|(.., slot, _)| PluginCommand::Despawn(entity(generations, slot))),
            );
        }
        // Things seen for the first time.
        commands.extend(
            seen.into_values().map(|recall| {
                PluginCommand::Spawn(vec![(PerceiveWrites::recall, recall.to_words())])
            }),
        );
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use crate::testing::system;
    use antwika_domain::command::Command;
    use antwika_test_kit::{column, despawned, run_system, spawned};
    use common_components::{Air, Attached, Chunk, Health};
    use std::collections::BTreeMap as Map;

    fn link(to: u32, how: u32) -> Vec<u32> {
        Attached {
            to: Entity::new(to, 0),
            how,
        }
        .to_words()
    }

    fn memory(who: u32, what: Entity, at: (i32, i32), how: u32, by: u32) -> Vec<u32> {
        Recall {
            who: Entity::new(who, 0),
            what,
            by: Entity::new(by, 0),
            x: at.0,
            y: at.1,
            how,
            seen: 0,
            mine: what.generation == 1,
            gone: false,
            z: 0,
            told: Entity::NONE,
        }
        .to_words()
    }

    #[test]
    fn bodies_see_what_is_in_sight_feel_what_they_hold_and_forget_what_is_gone() {
        assert!(run_system(system("perceive").as_ref(), &[], &mut [], 0, &Map::new()).is_err());
        let walker = |x, y| {
            Walker {
                x,
                y,
                ..Walker::default()
            }
            .to_words()
        };
        let tile = |x, y| Tile::at(x, y).to_words();
        // Body 0 at (5, 5) sees with eye 1; blind body 2 at (5, 9) holds
        // purse 4 in hand 3, with coin 5 inside; wall 8 at (5, 7) stands
        // between them. Coin 6 lies at (7, 5), coin 7 at (5, 8) behind the
        // wall, coin 9 far off. Box 10 at (6, 5), locked by key 11, far
        // off, holds coin 12; open box 13 at (6, 6) holds coin 14.
        let reads = [
            column(0, &[(1, &[])]),
            column(
                Walker::WORDS as u32,
                &[(0, &walker(5, 5)), (2, &walker(5, 9))],
            ),
            column(
                Tile::WORDS as u32,
                &[
                    (6, &tile(7, 5)),
                    (7, &tile(5, 8)),
                    (8, &tile(5, 7)),
                    (9, &tile(20, 20)),
                    (10, &tile(6, 5)),
                    (11, &tile(30, 30)),
                    (13, &tile(6, 6)),
                ],
            ),
            column(
                Attached::WORDS as u32,
                &[
                    (1, &link(0, PART)),
                    (3, &link(2, PART)),
                    (4, &link(3, HELD)),
                    (5, &link(4, INSIDE)),
                    (6, &link(0, LOOSE)),
                    (7, &link(0, LOOSE)),
                    (9, &link(0, LOOSE)),
                    (10, &link(0, LOOSE)),
                    (11, &link(0, LOOSE)),
                    (12, &link(10, INSIDE)),
                    (13, &link(0, LOOSE)),
                    (14, &link(13, INSIDE)),
                ],
            ),
            column(0, &[(8, &[])]),
            column(2, &[]),
            column(
                Lock::WORDS as u32,
                &[(
                    10,
                    &Lock {
                        key: Entity::new(11, 0),
                        slot: false,
                    }
                    .to_words(),
                )],
            ),
        ];
        // Body 0 remembers coin 9 at (6, 4), in sight, where it is not;
        // coin 6 somewhere else; its own pick 99, which no longer exists;
        // and coin 12 in the locked box. Body 2 remembers coin 5.
        let thing = |slot| Entity::new(slot, 0);
        let mut writes = [column(
            Recall::WORDS as u32,
            &[
                (20, &memory(0, thing(9), (6, 4), LOOSE, 0)),
                (21, &memory(0, thing(6), (1, 1), LOOSE, 0)),
                (22, &memory(0, Entity::new(99, 1), (5, 5), HELD, 1)),
                (23, &memory(2, thing(5), (0, 0), INSIDE, 4)),
                (24, &memory(0, thing(12), (6, 5), INSIDE, 10)),
                (25, &memory(50, thing(6), (7, 5), LOOSE, 0)),
            ],
        )];
        let config = Map::from([("sight".to_string(), 6)]);
        let commands = run_system(
            system("perceive").as_ref(),
            &reads,
            &mut writes,
            100,
            &config,
        )
        .unwrap();
        let read = |slot| Recall::read(writes[0].get(slot).unwrap());
        assert!(read(20).gone, "not where it was");
        assert_eq!((read(21).x, read(21).y, read(21).gone), (7, 5, false));
        assert!(read(22).gone && read(22).mine, "lost, but its own");
        assert_eq!((read(23).x, read(23).y), (5, 9), "felt in the purse");
        assert!(!read(24).gone, "the locked box cannot be looked into");
        assert_eq!(read(25).seen, 0, "body 50 is nowhere: it remembers on");
        let despawned = commands
            .iter()
            .filter(|command| matches!(command, Command::Despawn(_)))
            .count();
        let spawned: Vec<(u32, u32)> = commands
            .iter()
            .filter_map(|command| match command {
                Command::Spawn(parts) => {
                    let recall = Recall::read(&parts[0].1);
                    Some((recall.who.slot, recall.what.slot))
                }
                _ => None,
            })
            .collect();
        assert_eq!(despawned, 1, "coin 9 forgotten");
        // New: body 0 sees both boxes and the coin in the open one, body 2
        // feels its purse; nobody sees coin 7 behind the wall.
        assert_eq!(spawned, vec![(0, 10), (0, 13), (0, 14), (2, 4)]);
    }

    #[test]
    fn rock_hides_things_and_so_does_being_on_another_level() {
        // Body 0 at (2, 2) sees with eye 1. Rock at (4, 2) hides coin 6
        // at (6, 2); coin 7 at (2, 4) is in sight; coin 8 at (2, 3) is a
        // level down.
        let mut rows = vec![0, 0, 0, 0, 0, 0, 1 << 4];
        rows.extend([0; 13]);
        let coin = |x, y, z| Tile { x, y, z }.to_words();
        let reads = [
            column(0, &[(1, &[])]),
            column(
                Walker::WORDS as u32,
                &[(
                    0,
                    &Walker {
                        x: 2,
                        y: 2,
                        ..Walker::default()
                    }
                    .to_words(),
                )],
            ),
            column(
                Tile::WORDS as u32,
                &[
                    (6, &coin(6, 2, 0)),
                    (7, &coin(2, 4, 0)),
                    (8, &coin(2, 3, 1)),
                ],
            ),
            column(
                Attached::WORDS as u32,
                &[
                    (1, &link(0, PART)),
                    (6, &link(0, LOOSE)),
                    (7, &link(0, LOOSE)),
                    (8, &link(0, LOOSE)),
                ],
            ),
            column(0, &[]),
            column(2, &[]),
            column(Lock::WORDS as u32, &[]),
            column(common_components::Chunk::WORDS as u32, &[(30, &rows)]),
        ];
        let mut writes = [column(Recall::WORDS as u32, &[])];
        let config = Map::from([("sight".to_string(), 6)]);
        let commands = run_system(
            system("perceive").as_ref(),
            &reads,
            &mut writes,
            100,
            &config,
        )
        .unwrap();
        // With its eye broken, it sees nothing.
        let mut blind = reads.to_vec();
        blind.push(column(Air::WORDS as u32, &[]));
        blind.push(column(
            Health::WORDS as u32,
            &[(1, &Health { amount: 0, most: 9 }.to_words())],
        ));
        let mut none = [column(Recall::WORDS as u32, &[])];
        let unseen =
            run_system(system("perceive").as_ref(), &blind, &mut none, 100, &config).unwrap();
        assert_eq!(unseen, vec![]);
        // Only coin 7 is seen.
        assert!(
            matches!(&commands[..], [Command::Spawn(parts)] if Recall::read(&parts[0].1).what.slot == 7),
            "{commands:?}"
        );
    }

    #[test]
    fn bodies_see_down_and_up_through_air_but_not_through_floors() {
        // Body 0 at (2, 2) on level 0 sees with eye 1; level 0 has no
        // floor at (4, 2) to (6, 2), over level 1. Coin 6 at (5, 2) on
        // level 1 is seen through the hole; coin 7 at (2, 5) on level 1 is
        // under the floor. Body 0 remembers coin 8 at (6, 2) on level 1,
        // where it no longer is. Body 2 on level 1 at (5, 3) looks up
        // through the hole at coin 9 on level 0.
        let open = |z| {
            let mut words = Chunk {
                z,
                ..Chunk::default()
            }
            .to_words();
            words[4..].fill(0);
            words
        };
        let mut air = Air::default().to_words();
        air[3 + 2] = 0b111 << 4;
        let walker = |x, y, z| {
            Walker {
                x,
                y,
                z,
                ..Walker::default()
            }
            .to_words()
        };
        let tile = |x, y, z| Tile { x, y, z }.to_words();
        let reads = [
            column(0, &[(1, &[]), (3, &[])]),
            column(
                Walker::WORDS as u32,
                &[(0, &walker(2, 2, 0)), (2, &walker(5, 3, 1))],
            ),
            column(
                Tile::WORDS as u32,
                &[
                    (6, &tile(5, 2, 1)),
                    (7, &tile(2, 5, 1)),
                    (9, &tile(4, 2, 0)),
                ],
            ),
            column(
                Attached::WORDS as u32,
                &[
                    (1, &link(0, PART)),
                    (3, &link(2, PART)),
                    (6, &link(0, LOOSE)),
                    (7, &link(0, LOOSE)),
                    (8, &link(0, LOOSE)),
                    (9, &link(0, LOOSE)),
                ],
            ),
            column(0, &[]),
            column(2, &[]),
            column(Lock::WORDS as u32, &[]),
            column(Chunk::WORDS as u32, &[(30, &open(0)), (31, &open(1))]),
            column(Air::WORDS as u32, &[(40, &air)]),
        ];
        let remembered = Recall {
            z: 1,
            ..Recall::read(&memory(0, Entity::new(8, 0), (6, 2), LOOSE, 0))
        };
        let mut writes = [column(
            Recall::WORDS as u32,
            &[(20, &remembered.to_words())],
        )];
        let config = Map::from([("sight".to_string(), 6)]);
        let commands = run_system(
            system("perceive").as_ref(),
            &reads,
            &mut writes,
            100,
            &config,
        )
        .unwrap();
        let mut seen: Vec<(u32, u32, i32)> = Vec::new();
        let mut despawned = 0;
        for command in &commands {
            match command {
                Command::Spawn(parts) => {
                    let recall = Recall::read(&parts[0].1);
                    seen.push((recall.who.slot, recall.what.slot, recall.z));
                }
                _ => despawned += 1,
            }
        }
        // Body 0 does not see coin 7 under the floor; body 2, on its level,
        // does.
        assert_eq!(
            seen,
            vec![(0, 6, 1), (0, 9, 0), (2, 6, 1), (2, 7, 1), (2, 9, 0)]
        );
        assert_eq!(despawned, 1, "coin 8 is not where it was remembered");
    }

    #[test]
    fn bodies_remember_where_they_are_told_things_are_unless_they_know_better() {
        // Blind body 0 heard body 7 tell of coin 6 at (5, 5), and of coin 8,
        // which it saw itself since; and heard idle talk.
        let tell = |about, said, topic| {
            Heard {
                who: Entity::new(0, 0),
                speaker: Entity::new(7, 0),
                topic,
                about: Entity::new(about, 0),
                x: 5,
                y: 5,
                said,
                ..Heard::default()
            }
            .to_words()
        };
        let reads = [
            column(0, &[]),
            column(Walker::WORDS as u32, &[(0, &Walker::default().to_words())]),
            column(Tile::WORDS as u32, &[(6, &Tile::at(9, 9).to_words())]),
            column(
                Attached::WORDS as u32,
                &[(6, &link(0, LOOSE)), (8, &link(0, LOOSE))],
            ),
            column(0, &[]),
            column(2, &[]),
            column(Lock::WORDS as u32, &[]),
            column(Chunk::WORDS as u32, &[]),
            column(Air::WORDS as u32, &[]),
            column(Health::WORDS as u32, &[]),
            column(
                Heard::WORDS as u32,
                &[
                    (40, &tell(6, u32::MAX - 1, TELL)),
                    (41, &tell(8, u32::MAX - 1, TELL)),
                    (42, &tell(6, u32::MAX - 1, TELL + 2)),
                ],
            ),
        ];
        let known = Recall {
            seen: u32::MAX,
            ..Recall::read(&memory(0, Entity::new(8, 0), (1, 1), LOOSE, 0))
        };
        let mut writes = [column(Recall::WORDS as u32, &[(20, &known.to_words())])];
        let commands = run_system(
            system("perceive").as_ref(),
            &reads,
            &mut writes,
            100,
            &Map::new(),
        )
        .unwrap();
        let told: Vec<Recall> = spawned(&commands)
            .iter()
            .map(|(_, words)| Recall::read(words))
            .collect();
        assert_eq!(told.len(), 1, "{told:?}");
        assert_eq!(
            (told[0].what.slot, told[0].x, told[0].y, told[0].told.slot),
            (6, 5, 5, 7)
        );
        assert_eq!(
            Recall::read(writes[0].get(20).unwrap()).x,
            1,
            "it knew better"
        );
    }

    #[test]
    fn a_new_thing_in_the_slot_of_one_remembered_gone_is_seen_as_itself() {
        // Body 0 at (0, 0), with an eye, remembers its own pick, an old
        // thing of slot 6 (generation 1) that is no more; a new thing of
        // slot 6 (generation 0 here), a pick sharpened anew, say, lies at
        // (0, 2), in sight. It is remembered as itself. Before, the dead
        // memory took the sighting, the new thing was never remembered,
        // and in iteration 12's second run three miners searched for
        // their picks for an hour while the picks lay before them.
        let reads = [
            column(0, &[(2, &[])]),
            column(Walker::WORDS as u32, &[(0, &Walker::default().to_words())]),
            column(Tile::WORDS as u32, &[(6, &Tile::at(0, 2).to_words())]),
            column(
                Attached::WORDS as u32,
                &[(2, &link(0, PART)), (6, &link(0, LOOSE))],
            ),
            column(0, &[]),
            column(2, &[]),
            column(Lock::WORDS as u32, &[]),
        ];
        let mut writes = [column(
            Recall::WORDS as u32,
            &[(20, &memory(0, Entity::new(6, 1), (0, 2), LOOSE, 0))],
        )];
        let config = Map::from([("sight".to_string(), 6)]);
        let commands = run_system(
            system("perceive").as_ref(),
            &reads,
            &mut writes,
            30,
            &config,
        )
        .unwrap();
        let seen: Vec<Entity> = spawned(&commands)
            .iter()
            .map(|(_, words)| Recall::read(words).what)
            .collect();
        assert_eq!(seen, vec![Entity::new(6, 0)]);
    }

    #[test]
    fn a_body_looks_round_only_in_its_turn() {
        // Bodies 0 and 1 at (0, 0) and (0, 5), each with an eye, both near
        // coin 6 at (0, 2), and each remembering coin 7 at (0, 1), which is
        // gone from there. Looking every other tick, at tick 0 only body 0
        // looks: it sees coin 6 and finds coin 7 gone; body 1 does neither.
        let walker = |y| {
            Walker {
                y,
                ..Walker::default()
            }
            .to_words()
        };
        let reads = [
            column(0, &[(2, &[]), (3, &[])]),
            column(Walker::WORDS as u32, &[(0, &walker(0)), (1, &walker(5))]),
            column(
                Tile::WORDS as u32,
                &[
                    (6, &Tile::at(0, 2).to_words()),
                    (7, &Tile::at(9, 9).to_words()),
                ],
            ),
            column(
                Attached::WORDS as u32,
                &[
                    (2, &link(0, PART)),
                    (3, &link(1, PART)),
                    (6, &link(0, LOOSE)),
                    (7, &link(0, LOOSE)),
                ],
            ),
            column(0, &[]),
            column(2, &[]),
            column(Lock::WORDS as u32, &[]),
        ];
        let remembers = |who| {
            Recall {
                mine: false,
                ..Recall::read(&memory(who, Entity::new(7, 0), (0, 1), LOOSE, 0))
            }
            .to_words()
        };
        let mut writes = [column(
            Recall::WORDS as u32,
            &[(20, &remembers(0)), (21, &remembers(1))],
        )];
        let config = Map::from([("sight".to_string(), 6), ("turns".to_string(), 2)]);
        let commands = run_system(
            system("perceive").as_ref(),
            &reads,
            &mut writes,
            30,
            &config,
        )
        .unwrap();
        let seen: Vec<u32> = spawned(&commands)
            .iter()
            .map(|(_, words)| Recall::read(words).who.slot)
            .collect();
        assert_eq!(seen, vec![0]);
        let gone = |slot| Recall::read(writes[0].get(slot).unwrap()).gone;
        assert_eq!((gone(20), gone(21)), (true, false));
    }

    #[test]
    fn a_body_past_its_most_memories_forgets_those_it_saw_longest_ago() {
        // Body 0, eyeless at (0, 0), remembers coins 7, 8 and 9, last
        // seen at ticks 3, 1 and 5, and its own pick 10 from tick 0. It
        // holds one memory it may forget at most: it forgets coins 8 and
        // 7; its own pick and what is inside it, and coin 12, which it
        // saw at its last look, this tick, it holds besides.
        let reads = [
            column(0, &[]),
            column(Walker::WORDS as u32, &[(0, &Walker::default().to_words())]),
            column(
                Tile::WORDS as u32,
                &[7, 8, 9, 10]
                    .map(|slot| (slot, Tile::at(9, 9).to_words()))
                    .iter()
                    .map(|(slot, words)| (*slot, &words[..]))
                    .collect::<Vec<_>>(),
            ),
            column(Attached::WORDS as u32, &[]),
            column(0, &[]),
            column(2, &[]),
            column(Lock::WORDS as u32, &[]),
        ];
        let remembers = |what, seen, mine| {
            Recall {
                seen,
                mine,
                ..Recall::read(&memory(0, Entity::new(what, 0), (9, 9), LOOSE, 0))
            }
            .to_words()
        };
        // And coin 11 inside its own pick, seen before all: kept too.
        let inside_own = Recall {
            how: INSIDE,
            by: Entity::new(10, 0),
            ..Recall::read(&remembers(11, 0, false))
        }
        .to_words();
        let mut writes = [column(
            Recall::WORDS as u32,
            &[
                (20, &remembers(7, 3, false)),
                (21, &remembers(8, 1, false)),
                (22, &remembers(9, 5, false)),
                (23, &remembers(10, 0, true)),
                (24, &inside_own),
                (25, &remembers(12, 0, false)),
            ],
        )];
        let config = Map::from([("memories".to_string(), 1)]);
        let commands = run_system(
            system("perceive").as_ref(),
            &reads,
            &mut writes,
            30,
            &config,
        )
        .unwrap();
        let forgotten = despawned(&commands);
        assert_eq!(forgotten, vec![21, 20]);
    }

    #[test]
    fn a_body_past_its_most_memories_forgets_the_least_vivid_first() {
        // Body 0, eyeless at (0, 0), remembers things 7, 8, 9 and 10,
        // last seen at ticks 1, 2, 3 and 4. A game holds 7 the most
        // vividly, 9 a little; 8 and 10 have no Vivid. Holding two at
        // most, it forgets 8, then 10, though it saw 7 longest ago.
        let things = [7, 8, 9, 10].map(|slot| (slot, Tile::at(9, 9).to_words()));
        let tiles: Vec<(u32, &[u32])> = things
            .iter()
            .map(|(slot, words)| (*slot, &words[..]))
            .collect();
        let vivid = |amount| {
            Vivid {
                amount,
                ..Vivid::default()
            }
            .to_words()
        };
        let reads = [
            column(0, &[]),
            column(Walker::WORDS as u32, &[(0, &Walker::default().to_words())]),
            column(Tile::WORDS as u32, &tiles),
            column(Attached::WORDS as u32, &[]),
            column(0, &[]),
            column(2, &[]),
            column(Lock::WORDS as u32, &[]),
            column(0, &[]),
            column(0, &[]),
            column(0, &[]),
            column(0, &[]),
            column(0, &[]),
            column(Vivid::WORDS as u32, &[(20, &vivid(900)), (22, &vivid(5))]),
        ];
        let remembers = |what, seen| {
            Recall {
                seen,
                ..Recall::read(&memory(0, Entity::new(what, 0), (9, 9), LOOSE, 0))
            }
            .to_words()
        };
        let mut writes = [column(
            Recall::WORDS as u32,
            &[
                (20, &remembers(7, 1)),
                (21, &remembers(8, 2)),
                (22, &remembers(9, 3)),
                (23, &remembers(10, 4)),
            ],
        )];
        let config = Map::from([("memories".to_string(), 2)]);
        let commands = run_system(
            system("perceive").as_ref(),
            &reads,
            &mut writes,
            30,
            &config,
        )
        .unwrap();
        assert_eq!(despawned(&commands), vec![21, 23]);
    }

    #[test]
    fn a_body_feels_what_it_wears_and_what_is_inside() {
        // Body 0, eyeless at (0, 0), wears pack 5 with coin 6 in it, and
        // remembers only the pack: it comes to know the coin by touch.
        let reads = [
            column(0, &[]),
            column(Walker::WORDS as u32, &[(0, &Walker::default().to_words())]),
            column(Tile::WORDS as u32, &[]),
            column(
                Attached::WORDS as u32,
                &[(5, &link(0, WORN)), (6, &link(5, INSIDE))],
            ),
        ];
        let mut writes = [column(
            Recall::WORDS as u32,
            &[(20, &memory(0, Entity::new(5, 0), (0, 0), WORN, 0))],
        )];
        let commands = run_system(
            system("perceive").as_ref(),
            &reads,
            &mut writes,
            30,
            &Map::new(),
        )
        .unwrap();
        let felt: Vec<Recall> = spawned(&commands)
            .iter()
            .map(|(_, words)| Recall::read(words))
            .collect();
        assert_eq!(felt.len(), 1);
        assert_eq!((felt[0].what.slot, felt[0].how), (6, INSIDE));
    }
}

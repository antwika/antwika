//! Seeing and remembering things (D-78).
//!
//! A body with eyes sees things within `sight` tiles, across, down and
//! up through the levels, that neither rock nor anything solid stands
//! between, nor a floor: a body sees another level only through air
//! (D-89). It sees things lying there, held there, and, within its
//! reach on its own level, inside containers that are not locked
//! against it.
//! By touch, with or without eyes, it knows what its own parts hold and
//! what is inside what they hold. Each body that remembers anything, or
//! has eyes, keeps a Recall of every thing it has seen: updated while it
//! sees it, marked gone when it looks where it remembers the thing and
//! the thing is not there. A gone memory of a thing not its own is
//! forgotten; one of its own stays, for its mind to search from.

use antwika_abi::command_words::PluginCommand;
use antwika_abi::kernel::{CpuKernel, Kernel};
use antwika_domain::entity::Entity;
use antwika_domain::storage::ColumnRef;
use common_components::hold::{HELD, INSIDE, LOOSE, Links, PART, alive, near, works};
use common_components::rules::entity;
use common_components::terrain::{Spot, Terrain};
use common_components::{Lock, Recall, Tile, Walker};
use std::collections::{BTreeMap, BTreeSet};

/// The perceive kernel. Setting: `sight`, how far a body sees.
pub struct Perceive;

/// What the kernel knows of the world, to judge what a body sees.
struct World<'a> {
    links: Links,
    walkers: ColumnRef<'a>,
    tiles: ColumnRef<'a>,
    locks: ColumnRef<'a>,
    terrain: Terrain,
    generations: &'a [u32],
    sight: i32,
}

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

    /// Whether nothing blocks the sight between two tiles, not counting
    /// them: neither rock nor anything solid on the line between, and,
    /// where the line goes from one level to the next, no floor (D-89).
    fn clear(&self, from: Spot, to: Spot) -> bool {
        let delta = |a: i32, b: i32| i64::from(b).saturating_sub(i64::from(a));
        let (dx, dy, dz) = (
            delta(from.0, to.0),
            delta(from.1, to.1),
            delta(from.2, to.2),
        );
        let steps = dx.abs().max(dy.abs()).max(dz.abs());
        // The tile `i` of `steps` along, rounded to the nearest.
        let along = |start: i32, delta: i64, i: i64| {
            let twice = delta
                .saturating_mul(i)
                .saturating_mul(2)
                .saturating_add(steps);
            let offset = twice.div_euclid(steps.saturating_mul(2).max(1));
            i32::try_from(i64::from(start).saturating_add(offset)).unwrap_or(start)
        };
        let point = |i: i64| {
            (
                along(from.0, dx, i),
                along(from.1, dy, i),
                along(from.2, dz, i),
            )
        };
        let end = |at: Spot| at == from || at == to;
        (1..=steps).all(|i| {
            let (before, at) = (point(i.saturating_sub(1)), point(i));
            // Down or up a level, through the upper tile's missing floor.
            let upper = (at.0, at.1, before.2.min(at.2));
            let level = before.2 == at.2
                || (self.terrain.air(upper) && (end(upper) || self.terrain.open(upper)));
            level && (end(at) || self.terrain.open(at))
        })
    }

    /// Whether `senses` would see a thing at `at`, if it were there.
    fn in_view(&self, senses: Senses, at: Spot) -> bool {
        let range = self.sight.unsigned_abs();
        senses.eyes
            && at.0.abs_diff(senses.at.0) <= range
            && at.1.abs_diff(senses.at.1) <= range
            && at.2.abs_diff(senses.at.2) <= range
            && self.clear(senses.at, at)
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
            _ => self.spot(thing).is_some_and(|at| self.in_view(senses, at)),
        })
    }
}

impl CpuKernel for Perceive {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let sight = i32::try_from(kernel.setting("sight", 6)).unwrap_or(6);
        let [eyes, walkers, tiles, attached, solids, sizes, locks, chunks] =
            [0, 1, 2, 3, 4, 5, 6, 7].map(|index| kernel.read(index));
        let healths = kernel.read(9);
        let generations = kernel.generations();
        let tick = u32::try_from(kernel.tick() & u64::from(u32::MAX)).unwrap_or(0);
        let mut terrain = Terrain::new(chunks, solids.slots, tiles, sizes, &[], None);
        terrain.refresh_air(kernel.read(8));
        let world = World {
            links: Links::new(attached.slots, attached.values, generations),
            walkers,
            tiles,
            locks,
            terrain,
            generations,
            sight,
        };
        let [memories] = kernel.writes() else {
            return Err(1);
        };
        // Who perceives: bodies with eyes, and bodies that remember.
        let mut bodies: BTreeSet<u32> = eyes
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
        let senses: BTreeMap<u32, Senses> = bodies
            .into_iter()
            .filter_map(|body| {
                let at = world.spot(body)?;
                let eyes =
                    world.links.parts(body).iter().any(|&part| {
                        eyes.get(part).is_some() && works(&world.links, healths, part)
                    });
                Some((body, Senses { body, at, eyes }))
            })
            .collect();
        // What each body perceives now: every thing it sees or feels.
        let things: Vec<u32> = attached
            .slots
            .iter()
            .copied()
            .filter(|&slot| world.links.of(slot).is_some_and(|link| link.how != PART))
            .collect();
        let mut seen: BTreeMap<(u32, u32), Recall> = BTreeMap::new();
        for (&body, &sense) in &senses {
            for &thing in &things {
                let Some((x, y, z)) = world.spot(thing).filter(|_| world.sees(sense, thing, 8))
                else {
                    continue;
                };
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
                };
                seen.insert((body, thing), recall);
            }
        }
        let mut commands = Vec::new();
        for (slot, value) in memories.entries() {
            let mut memory = Recall::read(value);
            let key = (memory.who.slot, memory.what.slot);
            let Some(&sense) = senses.get(&memory.who.slot) else {
                continue;
            };
            match seen
                .remove(&key)
                .filter(|_| alive(generations, memory.what))
            {
                Some(now) => {
                    memory = Recall {
                        mine: memory.mine,
                        ..now
                    };
                }
                None => {
                    // Where it would be seen, if it were still there.
                    let looked = !alive(generations, memory.what)
                        || if memory.how == INSIDE {
                            world.looks_into(sense, memory.by.slot, 8)
                        } else {
                            world.in_view(sense, (memory.x, memory.y, memory.z))
                        };
                    memory.gone |= looked;
                }
            }
            if memory.gone && !memory.mine {
                commands.push(PluginCommand::Despawn(entity(generations, slot)));
            }
            memory.write(value);
        }
        // Things seen for the first time.
        commands.extend(
            seen.into_values()
                .map(|recall| PluginCommand::Spawn(vec![(0, recall.to_words())])),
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
    use antwika_test_kit::{column, run_system};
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
}

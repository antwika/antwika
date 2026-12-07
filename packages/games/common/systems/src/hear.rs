//! Hearing what is said (D-92).
//!
//! Each Utterance is heard once, the tick after it is said, by every
//! body with a working ear within `hearing` tiles of the speaker, every
//! way, where nothing blocks the sound: neither rock nor anything solid,
//! nor a floor, as for sight. Each who hears it keeps a Heard of it for
//! `remember` ticks, and, if `keep` is set, only so many, the newest,
//! but for cries for help (D-126); the Utterance itself lingers `linger`
//! ticks, to be seen, and is gone.

use antwika_abi::command_words::PluginCommand;
use antwika_abi::kernel::{CpuKernel, Kernel};
use antwika_domain::cores::side_by_side;
use common_components::hold::{Links, Living, works};
use common_components::places::Places;
use common_components::rules::entity;
use common_components::speech::HELP;
use common_components::terrain::{Spot, Terrain};
use common_components::{Heard, Tile, Utterance, Walker};
use std::collections::{BTreeMap, BTreeSet};

/// A slot as an index; a slot, 32 bits, always fits.
fn at(slot: u32) -> usize {
    usize::try_from(slot).unwrap_or_default()
}

/// The hear kernel. Settings: `hearing`, `linger`, `remember` and `keep`.
pub struct Hear;

antwika_abi::reads! {
    /// The components `hear` reads.
    pub struct HearReads {
        utterance: crate::Utterance,
        ear: crate::Ear,
        attached: crate::Attached,
        walker: crate::Walker,
        tile: crate::Tile,
        chunk: crate::Chunk,
        air: crate::Air,
        solid: crate::Solid,
        size: crate::Size,
        health: crate::Health,
        vital: crate::Vital,
    }
}

antwika_abi::writes! {
    /// The components `hear` writes.
    pub struct HearWrites {
        heard: crate::Heard,
    }
}

impl CpuKernel for Hear {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = HearReads::of(kernel);
        let setting = |key, default| u32::try_from(kernel.setting(key, default)).unwrap_or(0);
        let (hearing, linger, remember) = (
            setting("hearing", 5),
            setting("linger", 60),
            setting("remember", 600),
        );
        let keep = usize::try_from(setting("keep", 0)).unwrap_or(0);
        let tick = u32::try_from(kernel.tick() & u64::from(u32::MAX)).unwrap_or(0);
        let HearReads {
            utterance: utterances,
            ear: ears,
            attached,
            walker: walkers,
            tile: tiles,
            chunk: chunks,
            air: airs,
            solid: solids,
            size: sizes,
            health: healths,
            ..
        } = reading;
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), attached, generations);
        let places = Places::shared(kernel.frame(), &links, walkers, tiles, attached);
        let terrain = Terrain::sensed(kernel.frame(), chunks, solids.slots, tiles, sizes, airs);
        let spot = |slot: u32| -> Option<Spot> {
            walkers
                .get(slot)
                .map(Walker::read)
                .map(|walker| (walker.x, walker.y, walker.z))
                .or_else(|| {
                    tiles
                        .get(slot)
                        .map(Tile::read)
                        .map(|tile| (tile.x, tile.y, tile.z))
                })
        };
        // Who hears: bodies with an ear that works.
        let vitals = reading.vital;
        let living = Living::shared(kernel.frame(), &links, healths, vitals);
        let listeners: BTreeSet<u32> = ears
            .slots
            .iter()
            .filter(|&&ear| works(&links, healths, ear))
            .filter_map(|&ear| links.body(ear))
            // The dead hear nothing (D-95).
            .filter(|&body| living.lives(body))
            .collect();
        let listening = places.only(|slot| listeners.contains(&slot));
        let mut commands = Vec::new();
        // How many sayings each listener has heard this tick, by slot: no
        // more than it keeps are spawned, but cries for help, which it
        // always keeps (D-135, D-136).
        let size = listeners
            .last()
            .map_or(0, |&last| at(last).saturating_add(1));
        let mut heard_now: Vec<usize> = vec![0; size];
        let said: Vec<(u32, &[u32])> = utterances
            .slots
            .iter()
            .copied()
            .zip(utterances.values.chunks(Utterance::WORDS))
            .collect();
        // Only the listeners in the areas round the speaker can hear
        // (D-99), in slot order: asked for every saying side by side
        // (D-136).
        let near_each = side_by_side(&said, 16, |&(slot, words)| {
            let utterance = Utterance::read(words);
            let from = spot(utterance.speaker.slot).or_else(|| spot(slot));
            let fresh = tick.wrapping_sub(utterance.said) == 1;
            from.filter(|_| fresh)
                .map(|from| listening.near(from, hearing))
                .unwrap_or_default()
        });
        for ((slot, words), nearby) in said.into_iter().zip(near_each) {
            let utterance = Utterance::read(words);
            let from = spot(utterance.speaker.slot).or_else(|| spot(slot));
            let ago = tick.wrapping_sub(utterance.said);
            let always = utterance.topic == HELP || keep == 0;
            for (body, _) in nearby {
                // One who has heard all it keeps this tick spawns nothing
                // more but cries for help: not worth asking whether it
                // hears (D-136).
                let full = || heard_now.get(at(body)).is_some_and(|&count| count >= keep);
                if body == utterance.speaker.slot || (!always && full()) {
                    continue;
                }
                let near = |at: Spot, from: Spot| {
                    at.0.abs_diff(from.0) <= hearing
                        && at.1.abs_diff(from.1) <= hearing
                        && at.2.abs_diff(from.2) <= hearing
                        && terrain.sees(from, at)
                };
                let hears = spot(body)
                    .zip(from)
                    .is_some_and(|(at, from)| near(at, from));
                // Counted only once heard.
                let mut room = || {
                    let count = &mut heard_now[at(body)];
                    *count = count.saturating_add(1);
                    *count <= keep
                };
                if hears && (always || room()) {
                    let heard = Heard {
                        who: entity(generations, body),
                        speaker: utterance.speaker,
                        topic: utterance.topic,
                        about: utterance.about,
                        x: utterance.x,
                        y: utterance.y,
                        z: utterance.z,
                        feeling: utterance.feeling,
                        said: utterance.said,
                    };
                    commands.push(PluginCommand::Spawn(vec![(
                        HearWrites::heard,
                        heard.to_words(),
                    )]));
                }
            }
            if ago > linger {
                commands.push(PluginCommand::Despawn(entity(generations, slot)));
            }
        }
        let Some(HearWrites { heard: heards, .. }) = HearWrites::of(kernel) else {
            return Err(1);
        };
        // Each listener's sayings it may forget, newest first.
        let mut kept: BTreeMap<u32, Vec<(std::cmp::Reverse<u32>, u32)>> = BTreeMap::new();
        for (slot, words) in heards.entries() {
            let heard = Heard::read(words);
            if tick.wrapping_sub(heard.said) > remember {
                commands.push(PluginCommand::Despawn(entity(generations, slot)));
            } else if heard.topic != HELP {
                kept.entry(heard.who.slot)
                    .or_default()
                    .push((std::cmp::Reverse(heard.said), slot));
            }
        }
        for mut sayings in kept.into_values().filter(|_| keep > 0) {
            sayings.sort_unstable();
            commands.extend(
                sayings
                    .into_iter()
                    .skip(keep)
                    .map(|(_, slot)| PluginCommand::Despawn(entity(generations, slot))),
            );
        }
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
    use antwika_domain::entity::Entity;
    use antwika_test_kit::{column, run_system};
    use common_components::hold::PART;
    use common_components::{Attached, Health, Size, Solid};
    use std::collections::BTreeMap;

    #[test]
    fn bodies_with_working_ears_near_enough_hear_once_and_forget() {
        assert!(run_system(system("hear").as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        // Body 0 at (2, 2) said utterance 20 last tick; it said 21 long
        // ago. Body 1 at (4, 2) hears with ear 11; body 2 at (2, 9) is too
        // far; body 3 at (3, 2) has only a broken ear 13; body 4 at
        // (2, 5) is behind the solid thing 9 at (2, 4); body 5, which does
        // not walk, stands on its tile at (2, 1) and hears with ear 15.
        let walker = |x, y| {
            Walker {
                x,
                y,
                ..Walker::default()
            }
            .to_words()
        };
        let link = |to| {
            Attached {
                to: Entity::new(to, 0),
                how: PART,
            }
            .to_words()
        };
        let said = |said| {
            Utterance {
                speaker: Entity::new(0, 0),
                topic: 3,
                said,
                ..Utterance::default()
            }
            .to_words()
        };
        let reads = [
            column(
                Utterance::WORDS as u32,
                &[(20, &said(u32::MAX)), (21, &said(u32::MAX - 100))],
            ),
            column(
                0,
                &[
                    (10, &[]),
                    (11, &[]),
                    (12, &[]),
                    (13, &[]),
                    (14, &[]),
                    (15, &[]),
                ],
            ),
            column(
                Attached::WORDS as u32,
                &[
                    (10, &link(0)),
                    (11, &link(1)),
                    (12, &link(2)),
                    (13, &link(3)),
                    (14, &link(4)),
                    (15, &link(5)),
                ],
            ),
            column(
                Walker::WORDS as u32,
                &[
                    (0, &walker(2, 2)),
                    (1, &walker(4, 2)),
                    (2, &walker(2, 9)),
                    (3, &walker(3, 2)),
                    (4, &walker(2, 5)),
                ],
            ),
            column(
                Tile::WORDS as u32,
                &[
                    (5, &Tile::at(2, 1).to_words()),
                    (9, &Tile::at(2, 4).to_words()),
                ],
            ),
            column(0, &[]),
            column(0, &[]),
            column(Solid::WORDS as u32, &[(9, &[])]),
            column(Size::WORDS as u32, &[]),
            column(
                Health::WORDS as u32,
                &[(13, &Health { amount: 0, most: 9 }.to_words())],
            ),
        ];
        let old = Heard {
            said: u32::MAX - 700,
            ..Heard::default()
        }
        .to_words();
        let new = Heard {
            said: u32::MAX - 5,
            ..Heard::default()
        }
        .to_words();
        let mut writes = [column(Heard::WORDS as u32, &[(30, &old), (31, &new)])];
        let commands = run_system(
            system("hear").as_ref(),
            &reads,
            &mut writes,
            40,
            &BTreeMap::new(),
        )
        .unwrap();
        let heard: Vec<u32> = commands
            .iter()
            .filter_map(|command| match command {
                Command::Spawn(parts) => Some(Heard::read(&parts[0].1).who.slot),
                _ => None,
            })
            .collect();
        // Only bodies 1 and 5 hear; the speaker does not hear itself, and
        // the old one is not heard again.
        assert_eq!(heard, vec![1, 5]);
        let gone: Vec<u32> = commands
            .iter()
            .filter_map(|command| match command {
                Command::Despawn(entity) => Some(entity.slot),
                _ => None,
            })
            .collect();
        assert_eq!(gone, vec![21, 30]);
    }

    #[test]
    fn a_listener_keeps_only_its_newest_sayings_but_cries_for_help() {
        // Listener 5 heard sayings 30, 31 and 32, newest last, and a cry
        // for help, 33, before them all; it keeps one.
        let heard = |said, topic| {
            Heard {
                who: Entity::new(5, 0),
                said,
                topic,
                ..Heard::default()
            }
            .to_words()
        };
        let reads: Vec<_> = [
            Utterance::WORDS,
            0,
            Attached::WORDS,
            Walker::WORDS,
            Tile::WORDS,
            0,
            0,
            Solid::WORDS,
            Size::WORDS,
            Health::WORDS,
            0,
        ]
        .into_iter()
        .map(|words| column(words as u32, &[]))
        .collect();
        let mut writes = [column(
            Heard::WORDS as u32,
            &[
                (30, &heard(u32::MAX - 3, 1)),
                (31, &heard(u32::MAX - 2, 1)),
                (32, &heard(u32::MAX - 1, 1)),
                (33, &heard(u32::MAX - 4, HELP)),
            ],
        )];
        let config = BTreeMap::from([("keep".to_string(), 1)]);
        let commands =
            run_system(system("hear").as_ref(), &reads, &mut writes, 40, &config).unwrap();
        assert_eq!(antwika_test_kit::despawned(&commands), vec![31, 30]);
    }
}

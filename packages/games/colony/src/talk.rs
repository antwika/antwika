//! What dwarves say (D-92).
//!
//! A dwarf speaks with a working mouth that holds nothing, at most once
//! every so often. Spent, it cries for help. Talking with a friend beside
//! it, it talks for its own sake or, now and then, says what it feels
//! about another dwarf it feels strongly about. Otherwise, with another
//! dwarf in earshot, it tells where a mushroom or a coin lies, the latest
//! it saw itself or, knowing none, the latest it was told of, once. What
//! it was only told it passes on a tile off, as like as not, so news
//! loses its detail the further it goes (D-101). Each dwarf's want of
//! company runs down alone and fills as it talks and is talked to.

use crate::components::{Chatter, Dwarf, Regard};
use crate::mind::FOND;
use antwika_abi::command_words::PluginCommand;
use antwika_abi::kernel::{CpuKernel, Kernel};
use antwika_domain::entity::Entity;
use antwika_domain::rng::random_u32;
use common_components::hold::{LOOSE, Links, lives, works};
use common_components::rules::entity;
use common_components::speech::{CHAT, GOSSIP, HELP, TELL};
use common_components::terrain::Spot;
use common_components::{Energy, Heard, Position, Recall, Tile, Utterance, Walker};
use std::collections::BTreeMap;

/// How often a dwarf may speak, in ticks.
const SPEAK_EVERY: u32 = 30;
/// How often a dwarf's company runs down by one.
const LONELY_EVERY: u64 = 4;
/// How much company talk gives, said or heard.
const CHEER: u32 = 80;
/// How far a dwarf looks for someone to tell, every way.
const EARSHOT: u32 = 5;
/// The task of talking with a friend (D-92).
const TALKING: u32 = 5;

/// The talk kernel.
pub struct Talk;

antwika_abi::reads! {
    /// The components `talk` reads.
    pub struct TalkReads {
        dwarf: crate::Dwarf,
        walker: crate::Walker,
        recall: crate::Recall,
        regard: crate::Regard,
        heard: crate::Heard,
        attached: crate::Attached,
        mouth: crate::Mouth,
        health: crate::Health,
        energy: crate::Energy,
        food: crate::Food,
        coin: crate::Coin,
        vital: crate::Vital,
    }
}

antwika_abi::writes! {
    /// The components `talk` writes, and those it spawns with.
    pub struct TalkWrites {
        chatter: crate::Chatter,
    }
    spawns {
        utterance: crate::Utterance,
        tile: crate::Tile,
        position: crate::Position,
    }
}

impl CpuKernel for Talk {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = TalkReads::of(kernel);
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let now = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        let TalkReads {
            dwarf: dwarves,
            walker: walkers,
            recall: memories,
            regard: regards,
            heard: heards,
            attached,
            mouth: mouths,
            health: healths,
            energy: energies,
            food: foods,
            coin: coins,
            vital: vitals,
            ..
        } = reading;
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), attached, generations);
        let spot = |slot: u32| {
            walkers
                .get(slot)
                .map(Walker::read)
                .map(|walker| (walker.x, walker.y, walker.z))
        };
        // What each dwarf heard, remembers and feels, by whose it is.
        let mut heard: BTreeMap<u32, Vec<Heard>> = BTreeMap::new();
        for words in heards.values.chunks(Heard::WORDS) {
            let one = Heard::read(words);
            heard.entry(one.who.slot).or_default().push(one);
        }
        let mut recalled: BTreeMap<u32, Vec<Recall>> = BTreeMap::new();
        for words in memories.values.chunks(Recall::WORDS) {
            let one = Recall::read(words);
            recalled.entry(one.who.slot).or_default().push(one);
        }
        let mut felt: BTreeMap<u32, Vec<Regard>> = BTreeMap::new();
        for words in regards.values.chunks(Regard::WORDS) {
            let one = Regard::read(words);
            felt.entry(one.who.slot).or_default().push(one);
        }

        let Some(TalkWrites {
            chatter: chatters, ..
        }) = TalkWrites::of(kernel)
        else {
            return Err(1);
        };
        let mut commands = Vec::new();
        for (slot, words) in chatters.entries() {
            let mut chatter = Chatter::read(words);
            // Alone, company runs down; talk heard fills it.
            let lonely = u32::from(tick.is_multiple_of(LONELY_EVERY));
            let talked_to = heard.get(&slot).into_iter().flatten().filter(|heard| {
                (heard.topic == CHAT || heard.topic == GOSSIP) && now.wrapping_sub(heard.said) == 2
            });
            let cheered = u32::try_from(talked_to.count())
                .unwrap_or(0)
                .saturating_mul(CHEER);
            chatter.company = chatter
                .company
                .saturating_sub(lonely)
                .saturating_add(cheered)
                .min(chatter.most);
            // The dead say nothing (D-95).
            let alive = lives(&links, healths, vitals, slot);
            let mouth_free = alive
                && links.parts(slot).into_iter().any(|part| {
                    mouths.get(part).is_some()
                        && works(&links, healths, part)
                        && links.held_by(part).is_none()
                });
            let ready = mouth_free && now.wrapping_sub(chatter.spoke) >= SPEAK_EVERY;
            let (Some(at), Some(dwarf)) = (spot(slot), dwarves.get(slot).map(Dwarf::read)) else {
                chatter.write(words);
                continue;
            };
            let spent = energies
                .get(slot)
                .is_some_and(|words| Energy::read(words).amount == 0);
            let near = |other: Spot| {
                other.2 == at.2 && other.0.abs_diff(at.0) <= 1 && other.1.abs_diff(at.1) <= 1
            };
            let earshot = |other: Spot| {
                other.0.abs_diff(at.0) <= EARSHOT
                    && other.1.abs_diff(at.1) <= EARSHOT
                    && other.2 == at.2
            };
            let partner = (dwarf.task == TALKING)
                .then_some(dwarf.aid)
                .and_then(|aid| Some((aid, spot(aid.slot)?)))
                .filter(|&(_, there)| near(there));
            // What it feels most strongly about another, but its partner.
            let strongest = felt
                .get(&slot)
                .into_iter()
                .flatten()
                .filter(|regard| {
                    regard.warmth.unsigned_abs() >= FOND.unsigned_abs()
                        && partner.is_none_or(|(aid, _)| aid != regard.whom)
                })
                .max_by_key(|regard| (regard.warmth.unsigned_abs(), regard.whom.slot))
                .copied();
            // The latest thing it saw itself lying loose, not told of yet,
            // or, knowing none, the latest it was told of.
            let news = recalled
                .get(&slot)
                .into_iter()
                .flatten()
                .filter(|memory| {
                    !memory.gone
                        && memory.how == LOOSE
                        && memory.what != chatter.last
                        && (foods.get(memory.what.slot).is_some()
                            || coins.get(memory.what.slot).is_some())
                })
                .max_by_key(|memory| (memory.told == Entity::NONE, memory.seen, memory.what.slot))
                .copied();
            let listener = dwarves
                .slots
                .iter()
                .any(|&other| other != slot && spot(other).is_some_and(earshot));
            let gossip = now.wrapping_div(SPEAK_EVERY).is_multiple_of(2);
            let me = entity(generations, slot);
            // (topic, about, where, feeling)
            let said = if spent {
                Some((HELP, me, at, 0))
            } else if let Some((aid, there)) = partner {
                match strongest.filter(|_| gossip) {
                    Some(regard) => Some((
                        GOSSIP,
                        regard.whom,
                        spot(regard.whom.slot).unwrap_or(there),
                        regard.warmth,
                    )),
                    None => Some((CHAT, aid, there, 0)),
                }
            } else {
                news.filter(|_| listener).map(|memory| {
                    // Hearsay is passed on a tile off, as like as not.
                    let (dx, dy) = if memory.told == Entity::NONE {
                        (0, 0)
                    } else {
                        let random = random_u32(seed, tick, slot, 4);
                        let off = |shift: u32| {
                            i32::try_from((random >> shift).checked_rem(3).unwrap_or(1))
                                .unwrap_or(1)
                                .saturating_sub(1)
                        };
                        (off(0), off(8))
                    };
                    let at = (
                        memory.x.saturating_add(dx),
                        memory.y.saturating_add(dy),
                        memory.z,
                    );
                    (TELL, memory.what, at, 0)
                })
            };
            if let Some((topic, about, (x, y, z), feeling)) = said.filter(|_| ready) {
                let utterance = Utterance {
                    speaker: me,
                    topic,
                    about,
                    x,
                    y,
                    z,
                    feeling,
                    said: now,
                };
                // Drawn just above the speaker's head.
                let (bx, by, bz) = (at.0, at.1.saturating_sub(1), at.2);
                commands.push(PluginCommand::Spawn(vec![
                    (TalkWrites::utterance, utterance.to_words()),
                    (
                        2,
                        Tile {
                            x: bx,
                            y: by,
                            z: bz,
                        }
                        .to_words(),
                    ),
                    (
                        3,
                        Position {
                            x: bx,
                            y: by,
                            z: bz,
                            ..Position::default()
                        }
                        .to_words(),
                    ),
                ]));
                chatter.spoke = now;
                if topic == TELL {
                    chatter.last = about;
                }
                if topic == CHAT || topic == GOSSIP {
                    chatter.company = chatter.company.saturating_add(CHEER).min(chatter.most);
                }
            }
            chatter.write(words);
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use antwika_domain::storage::SparseSet;
    use antwika_host_static::load_alone;
    use antwika_test_kit::{column, run_system, spawned};
    use common_components::Attached;
    use common_components::hold::{HELD, PART};
    use std::collections::BTreeMap;

    /// What was said, by whom and of what; the company after; and where
    /// tellings have things lie.
    type Talked = (Vec<(u32, u32, u32)>, SparseSet, Vec<(i32, i32)>);

    fn pairs(values: &[(u32, Vec<u32>)]) -> Vec<(u32, &[u32])> {
        values
            .iter()
            .map(|(slot, words)| (*slot, words.as_slice()))
            .collect()
    }

    /// Body 0 lies spent; body 1 talks with body 2 beside it, and feels
    /// strongly about body 3 if `strong`; body 2 knows of mushroom 20,
    /// with body 1 in earshot; body 3, far off, knows of coin 21 with
    /// nobody near; body 4's mouth is full; body 5 spoke just now; body 6
    /// has company but no body. Body 2 was only told of mushroom 20 by
    /// body 3 if `hearsay`. What each says, its company after, and where
    /// each telling has a thing lie.
    fn talk(strong: bool, hearsay: bool) -> Talked {
        let system = load_alone(crate::descriptor)
            .unwrap()
            .systems
            .into_iter()
            .find(|system| system.descriptor().name == "talk")
            .unwrap();
        let place = [(5, 5), (10, 5), (11, 5), (30, 30), (12, 5), (12, 6)];
        let dwarf = |task, aid| {
            Dwarf {
                task,
                aid: Entity::new(aid, 0),
                ..Dwarf::default()
            }
            .to_words()
        };
        let dwarves: Vec<(u32, Vec<u32>)> = (0..6)
            .map(|slot| {
                (
                    slot,
                    if slot == 1 {
                        dwarf(TALKING, 2)
                    } else {
                        dwarf(0, 0)
                    },
                )
            })
            .collect();
        let walkers: Vec<(u32, Vec<u32>)> = place
            .iter()
            .enumerate()
            .map(|(slot, &(x, y))| {
                (
                    slot as u32,
                    Walker {
                        x,
                        y,
                        ..Walker::default()
                    }
                    .to_words(),
                )
            })
            .collect();
        let knows = |who, what, told| {
            Recall {
                who: Entity::new(who, 0),
                what: Entity::new(what, 0),
                by: Entity::NONE,
                told,
                seen: 1,
                x: 4,
                y: 4,
                ..Recall::default()
            }
            .to_words()
        };
        let teller = if hearsay {
            Entity::new(3, 0)
        } else {
            Entity::NONE
        };
        let regard = Regard {
            who: Entity::new(1, 0),
            whom: Entity::new(3, 0),
            warmth: 300,
        }
        .to_words();
        let regards = if strong {
            vec![(40, regard)]
        } else {
            Vec::new()
        };
        let heard = Heard {
            who: Entity::new(2, 0),
            speaker: Entity::new(1, 0),
            topic: CHAT,
            said: u32::MAX - 1,
            ..Heard::default()
        }
        .to_words();
        let link = |to, how| {
            Attached {
                to: Entity::new(to, 0),
                how,
            }
            .to_words()
        };
        let mut links: Vec<(u32, Vec<u32>)> =
            (0..6).map(|body| (10 + body, link(body, PART))).collect();
        links.push((22, link(14, HELD)));
        let mouths: Vec<(u32, Vec<u32>)> = (10..16).map(|mouth| (mouth, Vec::new())).collect();
        let reads = [
            column(Dwarf::WORDS as u32, &pairs(&dwarves)),
            column(Walker::WORDS as u32, &pairs(&walkers)),
            column(
                Recall::WORDS as u32,
                &pairs(&[
                    (30, knows(2, 20, teller)),
                    (31, knows(3, 21, Entity::NONE)),
                    (32, knows(4, 20, Entity::NONE)),
                ]),
            ),
            column(Regard::WORDS as u32, &pairs(&regards)),
            column(Heard::WORDS as u32, &[(50, &heard)]),
            column(Attached::WORDS as u32, &pairs(&links)),
            column(0, &pairs(&mouths)),
            column(2, &[]),
            column(
                Energy::WORDS as u32,
                &[(0, &Energy { amount: 0, most: 9 }.to_words())],
            ),
            column(0, &[(20, &[])]),
            column(0, &[(21, &[])]),
        ];
        let chatter = |spoke| {
            Chatter {
                company: 500,
                most: 1000,
                spoke,
                last: Entity::NONE,
            }
            .to_words()
        };
        let chatters: Vec<(u32, Vec<u32>)> = (0..7)
            .map(|slot| {
                (
                    slot,
                    chatter(if slot == 5 {
                        u32::MAX - 5
                    } else {
                        u32::MAX - 100
                    }),
                )
            })
            .collect();
        let mut writes = [column(Chatter::WORDS as u32, &pairs(&chatters))];
        let commands =
            run_system(system.as_ref(), &reads, &mut writes, 60, &BTreeMap::new()).unwrap();
        let utterances: Vec<Utterance> = spawned(&commands)
            .iter()
            .map(|(_, words)| Utterance::read(words))
            .collect();
        let places = utterances
            .iter()
            .filter(|utterance| utterance.topic == TELL)
            .map(|utterance| (utterance.x, utterance.y))
            .collect();
        let said = utterances
            .iter()
            .map(|utterance| {
                (
                    utterance.speaker.slot,
                    utterance.topic,
                    utterance.about.slot,
                )
            })
            .collect();
        let [chatters] = writes;
        (said, chatters, places)
    }

    #[test]
    fn dwarves_cry_for_help_gossip_talk_and_tell_what_they_know() {
        let (said, chatters, places) = talk(true, false);
        assert_eq!(said, vec![(0, HELP, 0), (1, GOSSIP, 3), (2, TELL, 20)]);
        assert_eq!(places, vec![(4, 4)], "where it saw it");
        let chatter = |slot| Chatter::read(chatters.get(slot).unwrap());
        // Talk said and talk heard both cheer; alone, company runs down.
        assert_eq!([1, 2, 3].map(|slot| chatter(slot).company), [579, 579, 499]);
        assert_eq!((chatter(2).last.slot, chatter(0).spoke), (20, 0));
        // Without anyone it feels strongly about, it talks for its own
        // sake.
        let (said, _, _) = talk(false, false);
        assert_eq!(said[1], (1, CHAT, 2));
    }

    #[test]
    fn what_a_dwarf_was_only_told_it_passes_on_a_tile_off_as_like_as_not() {
        let (said, _, places) = talk(true, true);
        assert_eq!(said[2], (2, TELL, 20));
        let (x, y) = places[0];
        assert!(x.abs_diff(4) <= 1 && y.abs_diff(4) <= 1, "{places:?}");
        assert_ne!(places[0], (4, 4), "this time, a tile off");
    }
}

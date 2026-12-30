//! The `talk` system.

use antwika_abi::command_words::PluginCommand;
use antwika_abi::kernel::{CpuKernel, Kernel};
use antwika_domain::entity::Entity;
use antwika_domain::rng::random_u32;
use colony_core::catalogue::{COIN, Catalogue};
use colony_core::components::{Barter, Chatter, Mind, Regard, Temper};
use colony_core::talk::{TALKING, THOUSANDTHS, TalkReads, TalkWrites, Urges};
#[allow(unused_imports)]
use colony_core::*;
use common_components::grouped::Grouped;
use common_components::hold::{LOOSE, Links, Living, works};
use common_components::rules::entity;
use common_components::speech::{CALL, CHAT, DEATH, FAREWELL, GOSSIP, HELP, OFFER, TELL, WANT};
use common_components::terrain::Spot;
use common_components::{Energy, Heard, Position, Recall, Rest, Tile, Utterance, Walker};

/// The talk kernel.
pub struct Talk;

impl CpuKernel for Talk {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = TalkReads::of(kernel);
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let now = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        // Every setting from the composition, none in the code (D-390).
        use colony_core::tuning::tuned;
        // An utterance takes as long as it lingers to be said: till then
        // the mouth says nothing else (D-409).
        let (speaking, lonely_every, cheer): (u32, u64, u32) = (
            tuned(kernel, "linger")?,
            tuned(kernel, "lonely_every")?,
            tuned(kernel, "cheer")?,
        );
        let remind_every: u32 = tuned(kernel, "remind_every")?;
        let call_again: u32 = tuned(kernel, "call_patience")?;
        // The urge to say each kind of thing, how it grows with silence,
        // how work hushes it, and what it must come to (D-409).
        let urge = Urges {
            help: tuned(kernel, "urge_help")?,
            bargain: tuned(kernel, "urge_bargain")?,
            tell: tuned(kernel, "urge_tell")?,
            chat: tuned(kernel, "urge_chat")?,
            silence: tuned(kernel, "urge_silence")?,
            hush: tuned(kernel, "hush_at_work")?,
            speak_at: tuned(kernel, "speak_at")?,
        };
        let even_talk: u32 = tuned(kernel, "even_talk")?;
        let earshot: u32 = tuned(kernel, "earshot")?;
        let fond: i32 = tuned(kernel, "fond")?;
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
            kind: kinds,
            stack: stacks,
            vital: vitals,
            edible: edibles,
            digs,
            rest: rests,
            ..
        } = reading;
        let catalogue = Catalogue::new(kinds, stacks, edibles, digs);
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), attached, generations);
        let living = Living::shared(kernel.frame(), &links, healths, vitals);
        let spot = |slot: u32| {
            walkers
                .get(slot)
                .map(Walker::read)
                .map(|walker| (walker.x, walker.y, walker.z))
        };
        // What each dwarf heard, remembers and feels, by whose it is, in
        // lookup tables built by counting (D-453).
        let heard = Grouped::by(heards.values, Heard::WORDS, |row| Heard::read(row).who.slot);
        let heard_of = |who: u32| heard.of(who, heards.values, Heard::WORDS).map(Heard::read);
        let recalled = Grouped::by(memories.values, Recall::WORDS, |row| {
            Recall::read(row).who.slot
        });
        let recalled_of = |who: u32| {
            recalled
                .of(who, memories.values, Recall::WORDS)
                .map(Recall::read)
        };
        let felt = Grouped::by(regards.values, Regard::WORDS, |row| {
            Regard::read(row).who.slot
        });
        let felt_of = |who: u32| {
            felt.of(who, regards.values, Regard::WORDS)
                .map(Regard::read)
        };

        let Some(TalkWrites {
            chatter: chatters, ..
        }) = TalkWrites::of(kernel)
        else {
            return Err(1);
        };
        // Where every dwarf is, by level, across and down, to find one in
        // earshot without asking all of them (D-136).
        let mut placed: Vec<(i32, i32, i32, u32)> = dwarves
            .slots
            .iter()
            .filter_map(|&other| spot(other).map(|(x, y, z)| (z, x, y, other)))
            .collect();
        placed.sort_unstable();
        // Who knows of which of the dead (D-532).
        let knows_dead: BTreeSet<(u32, u32)> = entries(reading.loss)
            .map(|(_, words)| Loss::read(words))
            .filter(|loss| !loss.missing)
            .map(|loss| (loss.who.slot, loss.of.slot))
            .collect();
        let mut commands = Vec::new();
        for (slot, words) in chatters.entries() {
            let mut chatter = Chatter::read(words);
            // Alone and awake, company runs down; asleep, it misses
            // nobody (D-196); talk heard fills it.
            let asleep = rests
                .get(slot)
                .is_some_and(|words| Rest::read(words).asleep);
            // As talkative as it is, it misses company: a quiet dwarf, as
            // it says less, wants less of it, its company running down the
            // slower (D-409).
            let talkative = reading
                .temper
                .get(slot)
                .map_or(even_talk, |words| Temper::read(words).talk);
            let lonely_every = lonely_every
                .saturating_mul(THOUSANDTHS)
                .checked_div(u64::from(talkative))
                .unwrap_or(u64::MAX)
                .max(1);
            let lonely = u32::from(tick.is_multiple_of(lonely_every) && !asleep);
            let talked_to = heard_of(slot).filter(|heard| {
                (heard.topic == CHAT || heard.topic == GOSSIP) && now.wrapping_sub(heard.said) == 2
            });
            let cheered = u32::try_from(talked_to.count())
                .unwrap_or(0)
                .saturating_mul(cheer);
            chatter.company = chatter
                .company
                .saturating_sub(lonely)
                .saturating_add(cheered)
                .min(chatter.most);
            // The dead say nothing (D-95).
            let alive = living.lives(slot);
            let mouth_free = alive
                && links.parts_of(slot).iter().copied().any(|part| {
                    mouths.get(part).is_some()
                        && works(&links, healths, part)
                        && links.held_by(part).is_none()
                });
            // Never having spoken (`spoke` none, as a dwarf comes), long
            // silent (D-409).
            let silent = if chatter.spoke == 0 {
                u32::MAX
            } else {
                now.wrapping_sub(chatter.spoke)
            };
            // Asleep, it says nothing, not even what it would trade
            // (D-424).
            let ready = mouth_free && silent >= speaking && !asleep;
            let (Some(at), Some(dwarf)) = (spot(slot), dwarves.get(slot).map(Mind::read)) else {
                chatter.write(words);
                continue;
            };
            let spent = energies
                .get(slot)
                .is_some_and(|words| Energy::read(words).amount == 0);
            let near = |other: Spot| {
                other.2 == at.2 && other.0.abs_diff(at.0) <= 1 && other.1.abs_diff(at.1) <= 1
            };
            // Those in earshot: on its level, a column within reach, then
            // a row.
            let listeners = || {
                let reach = i32::try_from(earshot).unwrap_or(i32::MAX);
                let low = (at.2, at.0.saturating_sub(reach), i32::MIN, 0);
                let high = (at.2, at.0.saturating_add(reach), i32::MAX, u32::MAX);
                let from = placed.partition_point(|&other| other < low);
                let to = placed.partition_point(|&other| other <= high);
                placed[from..to]
                    .iter()
                    .filter(move |&&(_, _, y, other)| other != slot && y.abs_diff(at.1) <= earshot)
                    .map(|&(.., other)| other)
            };
            // Whether saying `topic` about `about` tells one in earshot what
            // it does not remember hearing from it (D-408): before, a dwarf
            // said its offer, its want or its news every turn to those who
            // had just heard it, and the cave was all bubbles.
            // News, too, only to one that does not remember the thing
            // itself, seen or told of.
            let knows = |other: u32, what: Entity| {
                recalled_of(other).any(|memory| memory.what == what && !memory.gone)
            };
            let tells = |topic: u32, about: Entity| {
                listeners().any(|other| {
                    // What it does not remember hearing from it (D-408).
                    !heard_of(other).any(|heard| {
                        heard.speaker.slot == slot
                            && heard.topic == topic
                            && heard.about.slot == about.slot
                    }) && !(topic == TELL && knows(other, about))
                })
            };
            let listener = || listeners().next().is_some();
            let partner = (dwarf.task == TALKING)
                .then_some(dwarf.aid)
                .filter(|aid| {
                    // Only one that talks with it in turn (D-513).
                    let other = dwarves.get(aid.slot).map(Mind::read);
                    other.is_some_and(|it| it.task == TALKING && it.aid.slot == slot)
                })
                .and_then(|aid| Some((aid, spot(aid.slot)?)))
                .filter(|&(_, there)| near(there));
            // One it would talk with, in earshot and not talking with it: it
            // calls it, and is not heard to call again at once.
            // And a buyer, whoever has what it would deal for (D-519).
            let seller = (dwarf.task == DEAL)
                .then(|| links.root(dwarf.aid.slot).0)
                .filter(|&other| other != slot && dwarves.get(other).is_some())
                .map(|other| entity(generations, other));
            let called = (dwarf.task == TALKING && partner.is_none())
                .then_some(dwarf.aid)
                .or(seller)
                .filter(|aid| listeners().any(|other| other == aid.slot))
                .filter(|aid| {
                    !heard_of(aid.slot).any(|heard| {
                        heard.speaker.slot == slot
                            && heard.topic == CALL
                            && now.wrapping_sub(heard.said) < call_again
                    })
                });
            // What it feels most strongly about another, but its partner.
            let strongest = felt_of(slot)
                .filter(|regard| {
                    regard.warmth.unsigned_abs() >= fond.unsigned_abs()
                        && partner.is_none_or(|(aid, _)| aid != regard.whom)
                })
                .max_by_key(|regard| (regard.warmth.unsigned_abs(), regard.whom.slot));
            // The latest thing it saw itself lying loose, not told of yet,
            // or, knowing none, the latest it was told of.
            let news = recalled_of(slot)
                .filter(|memory| {
                    !memory.gone
                        && memory.how == LOOSE
                        && memory.what != chatter.last
                        && (catalogue.edible(memory.what.slot)
                            || catalogue.is(memory.what.slot, COIN))
                })
                .max_by_key(|memory| (memory.told == Entity::NONE, memory.seen, memory.what.slot));
            // As like as not (D-529). By turns of a clock, one whose talk
            // fell in with it only ever gossiped, and its partner never
            // warmed to it, however long they talked.
            let gossip = random_u32(seed, tick, slot, 5).is_multiple_of(2);
            let me = entity(generations, slot);
            // One dead that somebody in earshot has not heard of, and where
            // it lies (D-532), before all but its own cry.
            let death = || {
                let its = entries(reading.loss).map(|(_, words)| Loss::read(words));
                its.filter(|loss| loss.who.slot == slot && !loss.missing)
                    .filter(|loss| reading.buried.get(loss.of.slot).is_none())
                    .find(|loss| {
                        listeners().any(|other| {
                            living.lives(other)
                                && !knows_dead.contains(&(other, loss.of.slot))
                                && !rests
                                    .get(other)
                                    .is_some_and(|words| Rest::read(words).asleep)
                        })
                    })
                    .map(|loss| (loss.of, (loss.x, loss.y, loss.z)))
            };
            // (topic, about, where, feeling)
            let said = if spent {
                // Its cry, but not to those near who have all heard it
                // (D-408): with none near, one farther off may hear it.
                (listeners().next().is_none() || tells(HELP, me)).then_some((HELP, me, at, 0))
            } else if let Some((of, there)) = death() {
                Some((DEATH, of, there, 0))
            } else if dwarf.task == MOURN && dwarf.working {
                Some((FAREWELL, dwarf.aid, at, 0))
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
            } else if let Some(aid) = called {
                Some((CALL, aid, at, 0))
            } else {
                // What it would trade, if it would: the thing it offers,
                // while it still carries it, or else the kind it wants
                // (D-139); else its news. Not every other turn: the same
                // bargain waits `remind_every`, which lets its news through
                // (D-409).
                let bargain = reading
                    .barter
                    .get(slot)
                    .map(Barter::read)
                    .filter(|_| listener())
                    .and_then(|barter| {
                        let offered = common_components::hold::alive(generations, barter.offer)
                            && links.root(barter.offer.slot).0 == slot;
                        let ask = i32::try_from(barter.ask).unwrap_or(i32::MAX);
                        let bid = i32::try_from(barter.bid).unwrap_or(i32::MAX);
                        if offered {
                            Some((OFFER, barter.offer, at, ask))
                        } else {
                            catalogue
                                .entity(barter.want)
                                .filter(|_| barter.want != 0)
                                .map(|kind| (WANT, entity(generations, kind), at, bid))
                        }
                        // Only what one in earshot has not heard it say, and
                        // the same bargain once every `remind_every` ticks.
                        .filter(|&(topic, about, ..)| {
                            tells(topic, about)
                                && (about != chatter.bargain
                                    || now.wrapping_sub(chatter.bargained) >= remind_every)
                        })
                    });
                bargain.or_else(|| {
                    news.filter(|memory| tells(TELL, memory.what))
                        .map(|memory| {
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
                })
            };
            // Whether it would say it: the urge of what it is, and of its
            // silence, as talkative as it is, hushed at work (D-409).
            let busy = dwarf.working && dwarf.task != TALKING;
            let would = |topic: u32| urge.speaks(topic, silent, talkative, busy);
            if let Some((topic, about, (x, y, z), feeling)) =
                said.filter(|_| ready).filter(|&(topic, ..)| would(topic))
            {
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
                // At the first tick, as one: none is never having spoken.
                chatter.spoke = now.max(1);
                if topic == TELL {
                    chatter.last = about;
                }
                if topic == OFFER || topic == WANT {
                    (chatter.bargain, chatter.bargained) = (about, now);
                }
                if topic == CHAT || topic == GOSSIP {
                    chatter.company = chatter.company.saturating_add(cheer).min(chatter.most);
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
    /// `talk`'s setting `key`, as the composition gives it (D-390).
    fn talk_setting(key: &str) -> u32 {
        colony_core::tuning::given::setting("talk", key)
            .and_then(|value| u32::try_from(value).ok())
            .unwrap()
    }

    use super::*;
    use antwika_domain::storage::SparseSet;
    use antwika_host_static::load_alone;
    use antwika_test_kit::{column, run_system_at, spawned};
    use colony_core::components::{Digs, Edible};
    use common_components::hold::{HELD, PART};
    use common_components::{Attached, Health, Kind, Stack};

    /// The read columns of `talk`, by position, that the tests fill.
    const DWARF: usize = 0;
    const WALKER: usize = 1;
    const RECALL: usize = 2;
    const REGARD: usize = 3;
    const HEARD: usize = 4;
    const ATTACHED: usize = 5;
    const MOUTH: usize = 6;
    const ENERGY: usize = 8;
    const STACK: usize = 10;
    const BARTER: usize = 14;
    const REST: usize = 15;
    const TEMPER: usize = 16;
    /// The words of each read column.
    const WORDS: [usize; 17] = [
        Mind::WORDS,
        Walker::WORDS,
        Recall::WORDS,
        Regard::WORDS,
        Heard::WORDS,
        Attached::WORDS,
        0,
        Health::WORDS,
        Energy::WORDS,
        Kind::WORDS,
        Stack::WORDS,
        0,
        Edible::WORDS,
        Digs::WORDS,
        Barter::WORDS,
        Rest::WORDS,
        Temper::WORDS,
    ];

    /// What `talk` reads and the Chatter it writes, by slot.
    #[derive(Default)]
    struct Scene {
        reads: [BTreeMap<u32, Vec<u32>>; 17],
        chatters: BTreeMap<u32, Chatter>,
        /// The tick it speaks at.
        tick: u64,
    }

    /// Company half full; last spoke long ago, and told nothing.
    const CHATTER: Chatter = Chatter {
        company: 500,
        most: 1000,
        spoke: u32::MAX - 10_000,
        last: Entity::NONE,
        bargain: Entity::NONE,
        bargained: 0,
    };

    /// A tick of a turn not for gossip, when a bargain is said: the
    /// second utterance's length.
    fn bargain_tick() -> u32 {
        talk_setting("linger")
    }

    /// What one said: who, of what, about what, and where.
    type Said = (u32, u32, u32, (i32, i32));

    impl Scene {
        /// A dwarf in `slot` at (`x`, 0) doing `dwarf`'s task, with a free
        /// mouth in `10 + slot`.
        fn dwarf(self, slot: u32, x: i32, dwarf: Mind) -> Self {
            let walker = Walker {
                x,
                ..Walker::default()
            };
            let mouth = Attached {
                to: Entity::new(slot, 0),
                how: PART,
            };
            let mut scene = self
                .with(DWARF, slot, dwarf.to_words())
                .with(WALKER, slot, walker.to_words())
                .with(ATTACHED, 10 + slot, mouth.to_words())
                .with(MOUTH, 10 + slot, Vec::new());
            scene.chatters.insert(slot, CHATTER);
            scene
        }

        fn with(mut self, column: usize, slot: u32, words: Vec<u32>) -> Self {
            self.reads[column].insert(slot, words);
            self
        }

        /// The dwarf in `slot` `talk` thousandths as talkative as an
        /// even one.
        fn talkative(self, slot: u32, talk: u32) -> Self {
            let temper = Temper {
                talk,
                ..Temper::default()
            };
            self.with(TEMPER, slot, temper.to_words())
        }

        fn at(mut self, tick: u32) -> Self {
            self.tick = u64::from(tick);
            self
        }

        fn chatter(mut self, slot: u32, chatter: Chatter) -> Self {
            self.chatters.insert(slot, chatter);
            self
        }

        /// What each says, in a tick, and the Chatter after.
        fn run(self) -> (Vec<Said>, SparseSet) {
            let system = load_alone(crate::descriptor)
                .unwrap()
                .systems
                .into_iter()
                .find(|system| system.descriptor().name == "talk")
                .unwrap();
            let set = |words: usize, entries: &BTreeMap<u32, Vec<u32>>| {
                let pairs: Vec<(u32, &[u32])> = entries
                    .iter()
                    .map(|(&slot, words)| (slot, words.as_slice()))
                    .collect();
                column(words as u32, &pairs)
            };
            let reads: Vec<SparseSet> = WORDS
                .iter()
                .zip(&self.reads)
                .map(|(&words, entries)| set(words, entries))
                .collect();
            let chatters = self
                .chatters
                .iter()
                .map(|(&slot, chatter)| (slot, chatter.to_words()))
                .collect();
            let mut writes = [set(Chatter::WORDS, &chatters)];
            let commands = run_system_at(
                self.tick,
                system.as_ref(),
                &reads,
                &mut writes,
                40,
                &colony_core::tuning::given::config("talk"),
            )
            .unwrap();
            let said = spawned(&commands)
                .iter()
                .map(|(_, words)| Utterance::read(words))
                .map(|it| (it.speaker.slot, it.topic, it.about.slot, (it.x, it.y)))
                .collect();
            let [chatters] = writes;
            (said, chatters)
        }
    }

    fn idle() -> Mind {
        Mind::default()
    }

    /// Talking with the dwarf in `slot`.
    fn talking(slot: u32) -> Mind {
        Mind {
            task: TALKING,
            aid: Entity::new(slot, 0),
            ..Mind::default()
        }
    }

    /// Dwarves 1 and 2, talking with each other, `apart` tiles off.
    fn pair(apart: i32) -> Scene {
        Scene::default()
            .dwarf(1, 0, talking(2))
            .dwarf(2, apart, talking(1))
    }

    /// Dwarf 1 feels `warmth` for dwarf 3.
    fn feels(scene: Scene, warmth: i32) -> Scene {
        let regard = Regard {
            who: Entity::new(1, 0),
            whom: Entity::new(3, 0),
            warmth,
            through: Entity::NONE,
            ..Regard::default()
        };
        scene.with(REGARD, 40, regard.to_words())
    }

    /// Dwarf 2 saw coin 21 lying at (4, 4), or was told of it by
    /// `told`; dwarf 1 is `apart` tiles off.
    fn knows(apart: i32, told: Entity) -> Scene {
        let memory = Recall {
            who: Entity::new(2, 0),
            what: Entity::new(21, 0),
            x: 4,
            y: 4,
            told,
            ..Recall::default()
        };
        let coin = Stack {
            kind: COIN,
            count: 1,
        };
        Scene::default()
            .dwarf(1, apart, idle())
            .dwarf(2, 0, idle())
            .with(RECALL, 30, memory.to_words())
            .with(STACK, 21, coin.to_words())
    }

    fn company(chatters: &SparseSet, slot: u32) -> u32 {
        Chatter::read(chatters.get(slot).unwrap()).company
    }

    #[test]
    fn a_spent_dwarf_cries_for_help() {
        let spent = |amount| {
            let energy = Energy { amount, most: 9 };
            let scene = Scene::default()
                .dwarf(0, 0, idle())
                .with(ENERGY, 0, energy.to_words());
            scene.run().0
        };
        assert_eq!(spent(1), vec![]);
        assert_eq!(spent(0), vec![(0, HELP, 0, (0, 0))]);
    }

    #[test]
    fn a_dwarf_talks_with_a_friend_beside_it() {
        // Apart, each calls the other; beside each other, they talk.
        let calls = vec![(1, CALL, 2, (0, 0)), (2, CALL, 1, (2, 0))];
        assert_eq!(pair(2).run().0, calls);
        let talks = vec![(1, CHAT, 2, (1, 0)), (2, CHAT, 1, (0, 0))];
        assert_eq!(pair(1).run().0, talks);
    }

    #[test]
    fn a_dwarf_calls_one_busy_beside_it_and_not_twice_in_a_row() {
        // D-513: dwarf 2 is at work of its own.
        let scene = || Scene::default().dwarf(1, 0, talking(2)).dwarf(2, 1, idle());
        assert_eq!(scene().run().0, vec![(1, CALL, 2, (0, 0))]);
        let heard = Heard {
            who: Entity::new(2, 0),
            speaker: Entity::new(1, 0),
            topic: CALL,
            ..Heard::default()
        };
        assert_eq!(scene().with(HEARD, 50, heard.to_words()).run().0, vec![]);
    }

    #[test]
    fn talking_a_dwarf_gossips_about_another_it_feels_strongly_about() {
        let fond_at = i32::try_from(talk_setting("fond")).unwrap();
        let (warm, _) = feels(pair(1), fond_at - 1).run();
        let (fond, _) = feels(pair(1), fond_at).run();
        assert_eq!(warm[0], (1, CHAT, 2, (1, 0)));
        assert_eq!(fond[0], (1, GOSSIP, 3, (1, 0)));
    }

    #[test]
    fn a_dwarf_tells_one_in_earshot_where_it_saw_a_coin() {
        assert_eq!(
            knows(talk_setting("earshot") as i32 + 1, Entity::NONE)
                .run()
                .0,
            vec![]
        );
        assert_eq!(
            knows(talk_setting("earshot") as i32, Entity::NONE).run().0,
            vec![(2, TELL, 21, (4, 4))]
        );
    }

    #[test]
    fn a_dwarf_tells_only_of_food_or_coins() {
        let pick = Stack { kind: 2, count: 1 };
        let scene = knows(1, Entity::NONE).with(STACK, 21, pick.to_words());
        assert_eq!(scene.run().0, vec![]);
    }

    #[test]
    fn a_dwarf_tells_of_a_thing_once() {
        let told = Chatter {
            last: Entity::new(21, 0),
            ..CHATTER
        };
        let (said, chatters) = knows(1, Entity::NONE).run();
        assert_eq!(said.len(), 1);
        assert_eq!(Chatter::read(chatters.get(2).unwrap()).last, told.last);
        assert_eq!(knows(1, Entity::NONE).chatter(2, told).run().0, vec![]);
    }

    #[test]
    fn a_dwarf_tells_none_what_it_heard_from_it_or_knows_already() {
        // D-408: dwarf 1, in earshot, heard dwarf 2 tell of the coin, or
        // saw the coin itself: it is not told again.
        let heard = Heard {
            who: Entity::new(1, 0),
            speaker: Entity::new(2, 0),
            topic: TELL,
            about: Entity::new(21, 0),
            ..Heard::default()
        };
        let seen = Recall {
            who: Entity::new(1, 0),
            what: Entity::new(21, 0),
            ..Recall::default()
        };
        assert_eq!(
            knows(1, Entity::NONE)
                .with(HEARD, 50, heard.to_words())
                .run()
                .0,
            vec![]
        );
        assert_eq!(
            knows(1, Entity::NONE)
                .with(RECALL, 31, seen.to_words())
                .run()
                .0,
            vec![]
        );
    }

    /// Dwarf 2 holds coin 21 and offers it aloud; dwarf 1 is beside it.
    fn offering() -> Scene {
        let offer = Barter {
            offer: Entity::new(21, 0),
            ask: 3,
            ..Barter::default()
        };
        let coin = Stack {
            kind: COIN,
            count: 1,
        };
        let held = Attached {
            to: Entity::new(2, 0),
            how: HELD,
        };
        Scene::default()
            .dwarf(1, 1, idle())
            .dwarf(2, 0, idle())
            .with(BARTER, 2, offer.to_words())
            .with(STACK, 21, coin.to_words())
            .with(ATTACHED, 21, held.to_words())
            .at(bargain_tick())
    }

    #[test]
    fn a_dwarf_asleep_says_nothing() {
        // D-424: dwarf 2 asleep keeps its offer to itself.
        let asleep = Rest {
            amount: 100,
            most: 1000,
            asleep: true,
        };
        assert_eq!(offering().with(REST, 2, asleep.to_words()).run().0, vec![]);
    }

    #[test]
    fn a_dwarf_says_its_offer_to_one_that_has_not_heard_it_once_every_so_often() {
        // D-408: dwarf 2 offers its coin; not to dwarf 1 if it heard the
        // offer; nor again before `remind_every` ticks have passed.
        assert_eq!(offering().run().0, vec![(2, OFFER, 21, (0, 0))]);
        let heard = Heard {
            who: Entity::new(1, 0),
            speaker: Entity::new(2, 0),
            topic: OFFER,
            about: Entity::new(21, 0),
            ..Heard::default()
        };
        assert_eq!(offering().with(HEARD, 50, heard.to_words()).run().0, vec![]);
        let offered = |ago: u32| Chatter {
            bargain: Entity::new(21, 0),
            bargained: bargain_tick().wrapping_sub(ago),
            ..CHATTER
        };
        let remind = talk_setting("remind_every");
        assert_eq!(offering().chatter(2, offered(remind - 1)).run().0, vec![]);
        assert_eq!(offering().chatter(2, offered(remind)).run().0.len(), 1);
    }

    #[test]
    fn what_a_dwarf_was_only_told_it_passes_on_a_tile_off_as_like_as_not() {
        let (said, _) = knows(1, Entity::new(3, 0)).run();
        let (x, y) = said[0].3;
        assert!(x.abs_diff(4) <= 1 && y.abs_diff(4) <= 1, "{said:?}");
        assert_ne!((x, y), (4, 4), "this time, a tile off");
    }

    #[test]
    fn a_dwarf_with_its_mouth_full_says_nothing() {
        let food = Attached {
            to: Entity::new(12, 0),
            how: HELD,
        };
        let scene = knows(1, Entity::NONE).with(ATTACHED, 22, food.to_words());
        assert_eq!(scene.run().0, vec![]);
    }

    #[test]
    fn a_dwarf_says_one_thing_at_a_time_and_notes_when() {
        // D-409: what it said takes as long as it lingers to say; till
        // then, however much it would say, it says nothing else. A dwarf
        // ten times as talkative as an even one, so that its urge is no
        // matter.
        let spoke = |ago: u32| {
            let chatter = Chatter {
                spoke: 0u32.wrapping_sub(ago),
                ..CHATTER
            };
            knows(1, Entity::NONE)
                .talkative(2, 10_000)
                .chatter(2, chatter)
                .run()
        };
        let linger = talk_setting("linger");
        assert_eq!(spoke(linger - 1).0, vec![]);
        let (said, chatters) = spoke(linger);
        assert_eq!(said.len(), 1);
        // At the first tick, as one: none is never having spoken.
        assert_eq!(Chatter::read(chatters.get(2).unwrap()).spoke, 1);
    }

    #[test]
    fn a_dwarf_speaks_when_its_urge_outweighs_its_silence_as_talkative_as_it_is() {
        // D-409: news of a coin, `silent` ticks since it last spoke: an
        // even dwarf speaks once the news's urge and its silence come to
        // what it takes; a quiet one waits longer; at work, longer still.
        let tells = |silent: u32, talk: u32, working: bool| {
            let chatter = Chatter {
                spoke: 0u32.wrapping_sub(silent),
                ..CHATTER
            };
            let busy = Mind {
                working,
                ..Mind::default()
            };
            knows(1, Entity::NONE)
                .with(DWARF, 2, busy.to_words())
                .talkative(2, talk)
                .chatter(2, chatter)
                .run()
                .0
                .len()
        };
        let enough = talk_setting("speak_at") - talk_setting("urge_tell");
        assert_eq!(
            (tells(enough - 1, 1000, false), tells(enough, 1000, false)),
            (0, 1)
        );
        assert_eq!(tells(enough, 500, false), 0, "a quiet dwarf waits");
        assert_eq!(tells(2 * enough + talk_setting("urge_tell"), 500, false), 1);
        assert_eq!(tells(enough, 1000, true), 0, "hushed at work");
        assert_eq!(tells(enough + talk_setting("hush_at_work"), 1000, true), 1);
    }

    #[test]
    fn alone_company_runs_down() {
        let (_, chatters) = Scene::default().chatter(6, CHATTER).run();
        assert_eq!(company(&chatters, 6), 499);
    }

    #[test]
    fn a_quiet_dwarf_misses_company_the_slower() {
        // D-409: alone, at the tick an even dwarf's company runs down, a
        // dwarf half as talkative's does not yet; it does at twice that.
        let every = talk_setting("lonely_every");
        let company_at = |tick: u32, talk: u32| {
            let scene = Scene::default()
                .chatter(6, CHATTER)
                .talkative(6, talk)
                .at(tick);
            company(&scene.run().1, 6)
        };
        assert_eq!(
            (company_at(every, 1000), company_at(every, 500)),
            (499, 500)
        );
        assert_eq!(company_at(2 * every, 500), 499);
    }

    #[test]
    fn asleep_company_holds() {
        // Asleep, a dwarf misses nobody: its company holds where, awake
        // and alone, it runs down. Before, a dwarf woke from a long sleep
        // lonely enough for hardship, and its mood sank to -500.
        let rest = |asleep| {
            let rest = Rest {
                amount: 100,
                most: 1000,
                asleep,
            };
            let scene = Scene::default()
                .chatter(6, CHATTER)
                .with(REST, 6, rest.to_words());
            company(&scene.run().1, 6)
        };
        assert_eq!((rest(false), rest(true)), (499, 500));
    }

    #[test]
    fn talk_heard_last_tick_cheers() {
        let heard = |ago: u32| {
            let heard = Heard {
                who: Entity::new(6, 0),
                topic: CHAT,
                said: 0u32.wrapping_sub(ago),
                ..Heard::default()
            };
            let scene = Scene::default()
                .chatter(6, CHATTER)
                .with(HEARD, 50, heard.to_words());
            company(&scene.run().1, 6)
        };
        let cheer = talk_setting("cheer");
        assert_eq!((heard(3), heard(2)), (499, 499 + cheer));
    }

    #[test]
    fn talking_cheers_the_one_that_talks() {
        let (_, chatters) = pair(1).run();
        let cheer = talk_setting("cheer");
        assert_eq!(company(&chatters, 1), 499 + cheer);
    }
}

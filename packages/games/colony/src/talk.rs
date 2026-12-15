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
//! company runs down while it is alone and awake, not asleep (D-196), and
//! fills as it talks and is talked to.

use crate::catalogue::{COIN, Catalogue};
use crate::components::{Barter, Chatter, Mind, Regard};
use antwika_abi::command_words::PluginCommand;
use antwika_abi::kernel::{CpuKernel, Kernel};
use antwika_domain::entity::Entity;
use antwika_domain::rng::random_u32;
use common_components::hold::{LOOSE, Links, Living, works};
use common_components::rules::entity;
use common_components::speech::{CHAT, GOSSIP, HELP, OFFER, TELL, WANT};
use common_components::terrain::Spot;
use common_components::{Energy, Heard, Position, Recall, Rest, Tile, Utterance, Walker};
use std::collections::BTreeMap;

/// The task of talking with a friend (D-92).
/// Not tuning: a number that names it (D-390).
const TALKING: u32 = 5;

/// The talk kernel.
pub struct Talk;

antwika_abi::reads! {
    /// The components `talk` reads.
    pub struct TalkReads {
        dwarf: crate::Mind,
        walker: crate::Walker,
        recall: crate::Recall,
        regard: crate::Regard,
        heard: crate::Heard,
        attached: crate::Attached,
        mouth: crate::Mouth,
        health: crate::Health,
        energy: crate::Energy,
        kind: crate::Kind,
        stack: crate::Stack,
        vital: crate::Vital,
        edible: crate::Edible,
        digs: crate::Digs,
        barter: crate::Barter,
        rest: crate::Rest,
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
        // Every setting from the composition, none in the code (D-390).
        use crate::tuning::tuned;
        let (speak_every, lonely_every, cheer): (u32, u64, u32) = (
            tuned(kernel, "speak_every")?,
            tuned(kernel, "lonely_every")?,
            tuned(kernel, "cheer")?,
        );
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
        // Where every dwarf is, by level, across and down, to find one in
        // earshot without asking all of them (D-136).
        let mut placed: Vec<(i32, i32, i32, u32)> = dwarves
            .slots
            .iter()
            .filter_map(|&other| spot(other).map(|(x, y, z)| (z, x, y, other)))
            .collect();
        placed.sort_unstable();
        let mut commands = Vec::new();
        for (slot, words) in chatters.entries() {
            let mut chatter = Chatter::read(words);
            // Alone and awake, company runs down; asleep, it misses
            // nobody (D-196); talk heard fills it.
            let asleep = rests
                .get(slot)
                .is_some_and(|words| Rest::read(words).asleep);
            let lonely = u32::from(tick.is_multiple_of(lonely_every) && !asleep);
            let talked_to = heard.get(&slot).into_iter().flatten().filter(|heard| {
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
            let ready = mouth_free && now.wrapping_sub(chatter.spoke) >= speak_every;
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
            // One in earshot: on its level, a column within reach, then
            // a row.
            let listener = || {
                let reach = i32::try_from(earshot).unwrap_or(i32::MAX);
                let low = (at.2, at.0.saturating_sub(reach), i32::MIN, 0);
                let high = (at.2, at.0.saturating_add(reach), i32::MAX, u32::MAX);
                let from = placed.partition_point(|&other| other < low);
                let to = placed.partition_point(|&other| other <= high);
                placed[from..to]
                    .iter()
                    .any(|&(_, _, y, other)| other != slot && y.abs_diff(at.1) <= earshot)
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
                    regard.warmth.unsigned_abs() >= fond.unsigned_abs()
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
                        && (catalogue.edible(memory.what.slot)
                            || catalogue.is(memory.what.slot, COIN))
                })
                .max_by_key(|memory| (memory.told == Entity::NONE, memory.seen, memory.what.slot))
                .copied();
            let gossip = now.checked_div(speak_every).unwrap_or(0).is_multiple_of(2);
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
                // Every other turn, what it would trade, if it would: the
                // thing it offers, while it still carries it, or else the
                // kind it wants (D-139).
                let bargain = reading
                    .barter
                    .get(slot)
                    .map(Barter::read)
                    .filter(|_| !gossip && listener())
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
                    });
                bargain.or_else(|| {
                    news.filter(|_| listener()).map(|memory| {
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
        crate::tuning::given::setting("talk", key)
            .and_then(|value| u32::try_from(value).ok())
            .unwrap()
    }

    use super::*;
    use crate::components::{Digs, Edible};
    use antwika_domain::storage::SparseSet;
    use antwika_host_static::load_alone;
    use antwika_test_kit::{column, run_system, spawned};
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
    const REST: usize = 15;
    /// The words of each read column.
    const WORDS: [usize; 16] = [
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
    ];

    /// What `talk` reads and the Chatter it writes, by slot.
    #[derive(Default)]
    struct Scene {
        reads: [BTreeMap<u32, Vec<u32>>; 16],
        chatters: BTreeMap<u32, Chatter>,
    }

    /// Company half full; last spoke long ago, and told nothing.
    const CHATTER: Chatter = Chatter {
        company: 500,
        most: 1000,
        spoke: u32::MAX - 100,
        last: Entity::NONE,
    };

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
            let commands = run_system(
                system.as_ref(),
                &reads,
                &mut writes,
                40,
                &crate::tuning::given::config("talk"),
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

    /// Dwarf 1, talking with dwarf 2 `apart` tiles off.
    fn pair(apart: i32) -> Scene {
        Scene::default()
            .dwarf(1, 0, talking(2))
            .dwarf(2, apart, idle())
    }

    /// Dwarf 1 feels `warmth` for dwarf 3.
    fn feels(scene: Scene, warmth: i32) -> Scene {
        let regard = Regard {
            who: Entity::new(1, 0),
            whom: Entity::new(3, 0),
            warmth,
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
        assert_eq!(pair(2).run().0, vec![]);
        assert_eq!(pair(1).run().0, vec![(1, CHAT, 2, (1, 0))]);
    }

    #[test]
    fn talking_a_dwarf_gossips_about_another_it_feels_strongly_about() {
        let fond_at = i32::try_from(talk_setting("fond")).unwrap();
        let (warm, _) = feels(pair(1), fond_at - 1).run();
        let (fond, _) = feels(pair(1), fond_at).run();
        assert_eq!(warm, vec![(1, CHAT, 2, (1, 0))]);
        assert_eq!(fond, vec![(1, GOSSIP, 3, (1, 0))]);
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
    fn a_dwarf_speaks_at_most_once_every_so_often_and_notes_when() {
        let spoke = |ago: u32| {
            let chatter = Chatter {
                spoke: 0u32.wrapping_sub(ago),
                ..CHATTER
            };
            knows(1, Entity::NONE).chatter(2, chatter).run()
        };
        assert_eq!(spoke(talk_setting("speak_every") - 1).0, vec![]);
        let (said, chatters) = spoke(talk_setting("speak_every"));
        assert_eq!(said.len(), 1);
        assert_eq!(Chatter::read(chatters.get(2).unwrap()).spoke, 0);
    }

    #[test]
    fn alone_company_runs_down() {
        let (_, chatters) = Scene::default().chatter(6, CHATTER).run();
        assert_eq!(company(&chatters, 6), 499);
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
        assert_eq!((heard(3), heard(2)), (499, 579));
    }

    #[test]
    fn talking_cheers_the_one_that_talks() {
        let (_, chatters) = pair(1).run();
        assert_eq!(company(&chatters, 1), 579);
    }
}

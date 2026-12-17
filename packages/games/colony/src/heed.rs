//! What a mind heeds (D-105): how vividly each dwarf, and the trader,
//! holds each memory, which perceive forgets the least vivid of first.
//! Food weighs always, once ripe (D-153), and the more the hungrier the
//! one remembering it;
//! anything seen weighs what was felt seeing it, fading in time. A
//! dwarf's tool it holds as vividly as can be, never to lose track of it
//! (D-115).

use super::*;

/// The heed kernel. Settings, each defaulting to the constant of its
/// name: `food`, what a memory of food weighs; `hunger`, how much
/// hunger adds to it, as for `tasks`; `stirred`, how strongly a mood
/// makes what is seen felt; `fade`, the ticks a point of that takes to
/// fade, never at 0.
pub struct Heed;

antwika_abi::reads! {
    /// The components `heed` reads.
    pub struct HeedReads {
        recall: crate::Recall,
        mood: crate::Mood,
        energy: crate::Energy,
        stomach: crate::Stomach,
        attached: crate::Attached,
        kind: crate::Kind,
        stack: crate::Stack,
        edible: crate::Edible,
        digs: crate::Digs,
        dwarf: crate::Mind,
    }
}

antwika_abi::writes! {
    /// The components `heed` writes.
    pub struct HeedWrites {
        vivid: crate::Vivid,
    }
}

/// How a mind weighs what it remembers, from the system's settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Weights {
    pub(crate) food: u32,
    pub(crate) hunger: i32,
    pub(crate) stirred: u32,
    pub(crate) fade: u32,
}

impl Weights {
    /// The weights `setting` gives, each by the key of its field: the
    /// composition's, none in the code (D-390).
    pub(crate) fn of(setting: impl Fn(&str) -> Option<i64>) -> Result<Self, u32> {
        let get = |key: &str| {
            setting(key)
                .and_then(|value| u32::try_from(value).ok())
                .ok_or(crate::tuning::UNTUNED)
        };
        Ok(Self {
            food: get("food")?,
            hunger: setting("hunger")
                .and_then(|value| i32::try_from(value).ok())
                .ok_or(crate::tuning::UNTUNED)?,
            stirred: get("stirred")?,
            fade: get("fade")?,
        })
    }

    /// How strongly a mind at `mood` feels what it sees.
    pub(crate) fn felt(self, mood: i32) -> u32 {
        mood.unsigned_abs()
            .saturating_mul(self.stirred)
            .checked_div(1000)
            .unwrap_or(0)
    }

    /// How vivid a memory is at `now`: what was felt `since`, less what
    /// has faded of it, and, for food, what food weighs and how hungry
    /// (`starving`) the mind is.
    pub(crate) fn amount(self, vivid: Vivid, now: u32, food: bool, starving: i32) -> u32 {
        let faded = now
            .wrapping_sub(vivid.since)
            .checked_div(self.fade)
            .unwrap_or(0);
        let needed = if food {
            self.food
                .saturating_add(u32::try_from(starving).unwrap_or(0))
        } else {
            0
        };
        vivid.felt.saturating_sub(faded).saturating_add(needed)
    }
}

impl CpuKernel for Heed {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = HeedReads::of(kernel);
        let weights = Weights::of(|key| kernel.setting_given(key))?;
        // Ripe at so many hundredths of full, as `tasks` has it (D-153).
        let ripe_at: u32 = crate::tuning::tuned(kernel, "ripe_at")?;
        let now = u32::try_from(kernel.tick() & u64::from(u32::MAX)).unwrap_or(0);
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let HeedReads {
            recall: memories,
            mood: moods,
            energy: energies,
            stomach: stomachs,
            kind: kinds,
            stack: stacks,
            edible: edibles,
            digs,
            dwarf: dwarves,
            ..
        } = reading;
        let catalogue = Catalogue::new(kinds, stacks, edibles, digs);
        let tool = |who: u32| dwarves.get(who).map(|words| Mind::read(words).tool);
        // How hungry each mind is, counting what it is digesting, as
        // `tasks` has it.
        let starving = |body: u32| {
            let energy = energies
                .get(body)
                .map_or(Energy { amount: 1, most: 1 }, Energy::read);
            let digesting = links
                .parts_of(body)
                .iter()
                .copied()
                .filter(|&part| stomachs.get(part).is_some())
                .filter_map(|part| energies.get(part).map(|words| Energy::read(words).amount))
                .fold(0, u32::saturating_add);
            urgency(
                energy.amount.saturating_add(digesting).min(energy.most),
                energy.most,
                weights.hunger,
            )
        };
        let mut hungers: BTreeMap<u32, i32> = BTreeMap::new();
        let Some(HeedWrites { vivid: vivids, .. }) = HeedWrites::of(kernel) else {
            return Err(1);
        };
        let mut commands = Vec::new();
        for (slot, words) in entries(memories) {
            let memory = Recall::read(words);
            let who = memory.who.slot;
            let hunger = *hungers.entry(who).or_insert_with(|| starving(who));
            // Food not yet ripe, at `ripe_at` of its energy, as `tasks` has it,
            // weighs as any memory does, so that a mind full of crops still
            // growing keeps room for those ripe (D-153).
            let ripe = energies
                .get(memory.what.slot)
                .map(Energy::read)
                .is_none_or(|energy| ripe(energy, ripe_at));
            let food = catalogue.edible(memory.what.slot) && ripe;
            let held_dear = tool(who) == Some(memory.what);
            let dear = |vivid: &mut Vivid| {
                if held_dear {
                    vivid.amount = u32::MAX;
                }
            };
            match value_mut(vivids, slot) {
                Some(words) => {
                    let mut vivid = Vivid::read(words);
                    vivid.amount = weights.amount(vivid, now, food, hunger);
                    dear(&mut vivid);
                    vivid.write(words);
                }
                // A memory new since it last ran: felt as the mind feels
                // now.
                None => {
                    let mood = moods.get(who).map_or(0, |words| Mood::read(words).level);
                    let mut vivid = Vivid {
                        amount: 0,
                        felt: weights.felt(mood),
                        since: now,
                    };
                    vivid.amount = weights.amount(vivid, now, food, hunger);
                    dear(&mut vivid);
                    commands.push(PluginCommand::Insert {
                        entity: entity(generations, slot),
                        write: HeedWrites::vivid,
                        value: vivid.to_words(),
                    });
                }
            }
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use antwika_domain::command::Command;
    use antwika_domain::storage::SparseSet;
    use antwika_host_static::load_alone;
    use antwika_test_kit::{column, run_system};
    use common_components::hold::PART;

    /// The defaults.
    fn even() -> Weights {
        Weights::of(crate::tuning::given::of("heed")).unwrap()
    }

    /// What was felt, since tick 0.
    fn felt(felt: u32) -> Vivid {
        Vivid {
            amount: 0,
            felt,
            since: 0,
        }
    }

    #[test]
    fn weights_come_from_the_composition() {
        // D-390: `heed`'s settings, none in the code; one out of range, none.
        let weights = Weights {
            food: 600,
            hunger: 1000,
            stirred: 500,
            fade: 10,
        };
        assert_eq!(even(), weights);
        assert_eq!(Weights::of(|_| Some(i64::MIN)), Err(crate::tuning::UNTUNED));
    }

    #[test]
    fn a_mind_feels_what_it_sees_by_how_far_its_mood_is_from_nothing() {
        assert_eq!(
            (even().felt(0), even().felt(800), even().felt(-800)),
            (0, 400, 400)
        );
    }

    #[test]
    fn what_was_felt_fades_a_point_each_fade_ticks() {
        assert_eq!(
            (
                even().amount(felt(100), 9, false, 0),
                even().amount(felt(100), 10, false, 0)
            ),
            (100, 99)
        );
    }

    #[test]
    fn what_was_felt_fades_to_nothing_and_no_further() {
        assert_eq!(even().amount(felt(100), 5000, false, 0), 0);
    }

    #[test]
    fn at_a_fade_of_nothing_what_was_felt_never_fades() {
        let lasting = Weights { fade: 0, ..even() };
        assert_eq!(lasting.amount(felt(100), 5000, false, 0), 100);
    }

    #[test]
    fn food_weighs_what_food_does_and_the_hunger_of_its_mind() {
        assert_eq!(
            (
                even().amount(felt(0), 0, false, 300),
                even().amount(felt(0), 0, true, 300)
            ),
            (0, even().food + 300)
        );
    }

    #[test]
    fn food_weighs_no_less_than_food_does() {
        assert_eq!(even().amount(felt(0), 0, true, -1), even().food);
    }

    /// Runs `heed` over these of its read columns, by position, the rest
    /// empty, and these Vivid: the Vivid after and what it commanded.
    fn heed(given: Vec<(usize, SparseSet)>, vivid: SparseSet) -> (SparseSet, Vec<Command>) {
        let system = load_alone(crate::descriptor)
            .unwrap()
            .systems
            .into_iter()
            .find(|system| system.descriptor().name == "heed")
            .unwrap();
        let mut reads: Vec<SparseSet> = (0..10).map(|_| column(0, &[])).collect();
        for (index, set) in given {
            reads[index] = set;
        }
        let mut writes = [vivid];
        let commands = run_system(
            system.as_ref(),
            &reads,
            &mut writes,
            40,
            &crate::tuning::given::config("heed"),
        )
        .unwrap();
        let [vivid] = writes;
        (vivid, commands)
    }

    /// Body 1 remembers thing 30, in slot 20.
    fn memory() -> (usize, SparseSet) {
        let recall = Recall {
            who: Entity::new(1, 0),
            what: Entity::new(30, 0),
            ..Recall::default()
        };
        (0, column(Recall::WORDS as u32, &[(20, &recall.to_words())]))
    }

    /// Thing 30 is a mushroom, which is food.
    fn mushroom() -> [(usize, SparseSet); 3] {
        let kind = Kind {
            number: MUSHROOM,
            ..Kind::default()
        };
        let stack = Stack {
            kind: MUSHROOM,
            count: 1,
        };
        [
            (5, column(Kind::WORDS as u32, &[(40, &kind.to_words())])),
            (6, column(Stack::WORDS as u32, &[(30, &stack.to_words())])),
            (
                7,
                column(Edible::WORDS as u32, &[(40, &Edible::default().to_words())]),
            ),
        ]
    }

    fn held(vivid: Vivid) -> SparseSet {
        column(Vivid::WORDS as u32, &[(20, &vivid.to_words())])
    }

    #[test]
    fn a_mind_weighs_food_it_remembers_by_its_hunger_counting_what_it_digests() {
        // Body 1 has half its energy and a quarter more in stomach 5:
        // hungry by a quarter of a thousand.
        let energy = |amount| Energy { amount, most: 1000 }.to_words();
        let stomach = Attached {
            to: Entity::new(1, 0),
            how: PART,
        };
        let mut given = vec![
            memory(),
            (
                2,
                column(
                    Energy::WORDS as u32,
                    &[(1, &energy(500)), (5, &energy(250))],
                ),
            ),
            (3, column(0, &[(5, &[])])),
            (
                4,
                column(Attached::WORDS as u32, &[(5, &stomach.to_words())]),
            ),
        ];
        given.extend(mushroom());
        let (vivid, _) = heed(given, held(felt(100)));
        assert_eq!(
            Vivid::read(vivid.get(20).unwrap()).amount,
            100 + even().food + 62
        );
    }

    #[test]
    fn a_mind_without_energy_weighs_food_only_as_food() {
        let mut given = vec![memory()];
        given.extend(mushroom());
        let (vivid, _) = heed(given, held(felt(0)));
        assert_eq!(Vivid::read(vivid.get(20).unwrap()).amount, even().food);
    }

    #[test]
    fn a_dwarf_holds_its_tool_as_vividly_as_can_be() {
        let dwarf = |tool| {
            let dwarf = Mind {
                tool: Entity::new(tool, 0),
                ..Mind::default()
            };
            (9, column(Mind::WORDS as u32, &[(1, &dwarf.to_words())]))
        };
        let amount = |tool| {
            let (vivid, _) = heed(vec![memory(), dwarf(tool)], held(felt(0)));
            Vivid::read(vivid.get(20).unwrap()).amount
        };
        assert_eq!((amount(31), amount(30)), (0, u32::MAX));
    }

    #[test]
    fn a_new_memory_is_felt_as_its_mind_feels_now() {
        let inserted = |felt| Command::Insert {
            entity: Entity::new(20, 0),
            component: HeedWrites::vivid,
            value: Vivid {
                amount: felt,
                felt,
                since: 0,
            }
            .to_words(),
        };
        let none = column(Vivid::WORDS as u32, &[]);
        let (_, calm) = heed(vec![memory()], none.clone());
        let glad = Mood {
            level: 800,
            shown: 800,
        }
        .to_words();
        let moody = (1, column(Mood::WORDS as u32, &[(1, &glad)]));
        let (_, stirred) = heed(vec![memory(), moody], none);
        assert_eq!((calm, stirred), (vec![inserted(0)], vec![inserted(400)]));
    }
}

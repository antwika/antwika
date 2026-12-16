//! Wear (D-142): picks and tools wear with work. Each tick a dwarf digs
//! with a pick in hand, the pick wears a tick; each tick it crafts, the
//! best tool it works with there. A thing worn as long as its kind lasts
//! is worn through: it is gone, and the scrap of its metal, if it leaves
//! any, goes into its worker's pack. A thing is mended at a recipe that
//! mends it (`craft`), which gives it back as new.

use super::*;

/// The wear kernel.
pub struct Wearing;

antwika_abi::reads! {
    /// The components `wear` reads.
    pub struct WearReads {
        dwarf: crate::Mind,
        destination: crate::Destination,
        recipe: crate::Recipe,
        attached: crate::Attached,
        hand: crate::Hand,
        health: crate::Health,
        kind: crate::Kind,
        stack: crate::Stack,
        edible: crate::Edible,
        digs: crate::Digs,
        tool: crate::Tool,
        wears: crate::Wears,
        container: crate::Container,
        walker: crate::Walker,
    }
}

antwika_abi::writes! {
    /// The components `wear` writes, and those it spawns with.
    pub struct WearWrites {
        wear: crate::Wear,
    }
    spawns {
        stack: crate::Stack,
        attached: crate::Attached,
        tile: crate::Tile,
        position: crate::Position,
        note: crate::Note,
    }
}

/// How worn things are, and how long their kinds last.
#[derive(Clone, Copy)]
pub(crate) struct Worn<'a> {
    pub(crate) wear: ColumnRef<'a>,
    pub(crate) wears: ColumnRef<'a>,
    /// In hundredths of a thing's life, how worn it is worth mending, and
    /// soon to go, as the tuning's `worn_at` and `spent_at` (D-390).
    pub(crate) worn_at: u32,
    pub(crate) spent_at: u32,
}

impl Worn<'_> {
    /// How the kind numbered `kind` wears, if it does.
    pub(crate) fn wears(&self, catalogue: &Catalogue<'_>, kind: u32) -> Option<Wears> {
        self.wears.get(catalogue.entity(kind)?).map(Wears::read)
    }

    /// How worn the thing in `item` is, and how long it lasts, if it
    /// wears: none used if it is new.
    pub(crate) fn of(&self, catalogue: &Catalogue<'_>, item: u32) -> Option<(u32, u32)> {
        let wears = self.wears(catalogue, catalogue.kind(item)?)?;
        let used = self
            .wear
            .get(item)
            .map_or(0, |words| Wear::read(words).used);
        Some((used, wears.lasts.max(1)))
    }

    /// Whether the thing in `item` is worn `worn_at` through, worth
    /// mending.
    pub(crate) fn worn(&self, catalogue: &Catalogue<'_>, item: u32) -> bool {
        self.of(catalogue, item).is_some_and(|(used, lasts)| {
            used.saturating_mul(100) >= lasts.saturating_mul(self.worn_at)
        })
    }

    /// Whether the thing in `item` is worn `spent_at` through, soon to
    /// go: its worker counts on it no more.
    pub(crate) fn spent(&self, catalogue: &Catalogue<'_>, item: u32) -> bool {
        self.of(catalogue, item).is_some_and(|(used, lasts)| {
            used.saturating_mul(100) >= lasts.saturating_mul(self.spent_at)
        })
    }

    /// `value`, as much of it as the thing in `item` has left in it, a
    /// coin at least; all of it, for a thing that does not wear.
    pub(crate) fn left_of(&self, catalogue: &Catalogue<'_>, item: u32, value: u32) -> u32 {
        self.of(catalogue, item).map_or(value, |(used, lasts)| {
            let left = u64::from(lasts.saturating_sub(used));
            let share = u64::from(value)
                .saturating_mul(left)
                .checked_div(u64::from(lasts))
                .unwrap_or(0);
            u32::try_from(share).unwrap_or(u32::MAX).max(1)
        })
    }
}

impl CpuKernel for Wearing {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = WearReads::of(kernel);
        let generations = kernel.generations();
        let tick = kernel.tick();
        let when = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let WearReads {
            dwarf: dwarves,
            destination: destinations,
            recipe: recipes,
            hand: hands,
            health: healths,
            stack: stacks,
            container: containers,
            walker: walkers,
            ..
        } = reading;
        let catalogue = Catalogue::new(reading.kind, stacks, reading.edible, reading.digs);
        let recipe_of = |number: u32| {
            entries(recipes)
                .map(|(_, words)| Recipe::read(words))
                .find(|recipe| recipe.number == number)
        };
        // What each working dwarf works with this tick: the pick in the
        // hand that works, digging, or the best tool for the workshop it
        // crafts at.
        let mut worked: Vec<(u32, u32)> = Vec::new();
        for (slot, words) in entries(dwarves) {
            let dwarf = Mind::read(words);
            if !dwarf.working {
                continue;
            }
            let digging = dwarf.task == MINE
                && dwarf.act != STAIRS
                && destinations
                    .get(slot)
                    .is_some_and(|words| Destination::read(words).set);
            let with = if digging {
                links
                    .parts_of(slot)
                    .iter()
                    .copied()
                    .rev()
                    .find(|&part| hands.get(part).is_some() && works(&links, healths, part))
                    .and_then(|hand| links.held_by(hand))
                    .filter(|&pick| catalogue.digs(pick).is_some())
            } else if dwarf.task == CRAFT {
                recipe_of(dwarf.make).and_then(|recipe| {
                    craft::best_tool(&links, &catalogue, reading.tool, slot, recipe.at)
                        .map(|(tool, _)| tool)
                })
            } else {
                None
            };
            worked.extend(with.map(|thing| (slot, thing)));
        }
        let Some(WearWrites { wear, .. }) = WearWrites::of(kernel) else {
            return Err(1);
        };
        let mut commands = Vec::new();
        for (worker, thing) in worked {
            // What it is, and how it wears, if it does.
            let worn = catalogue.kind(thing).and_then(|kind| {
                let wears = reading.wears.get(catalogue.entity(kind)?)?;
                Some((kind, Wears::read(wears)))
            });
            let Some((kind, wears)) = worn else {
                continue;
            };
            let kept = value_mut(wear, thing);
            let used = kept
                .as_deref()
                .map_or(0, |words| Wear::read(words).used)
                .saturating_add(1);
            if used < wears.lasts {
                match kept {
                    Some(words) => Wear { used }.write(words),
                    None => commands.push(PluginCommand::Insert {
                        entity: entity(generations, thing),
                        write: WearWrites::wear,
                        value: Wear { used }.to_words(),
                    }),
                }
                continue;
            }
            // Worn through: gone, its scrap in its worker's pack, or else
            // where its worker stands.
            commands.push(PluginCommand::Despawn(entity(generations, thing)));
            let note = note(
                entity(generations, worker),
                chronicle::WORE_OUT,
                Entity::NONE,
                when,
                i32::try_from(kind).unwrap_or(i32::MAX),
            );
            commands.push(PluginCommand::Spawn(vec![(
                WearWrites::note,
                note.to_words(),
            )]));
            if wears.scraps == 0 {
                continue;
            }
            let scrap = Stack {
                kind: wears.scrap,
                count: wears.scraps,
            };
            let pack = links
                .worn(worker)
                .into_iter()
                .find(|&pack| containers.get(pack).is_some() && !catalogue.is(pack, BELT));
            let stands = walkers.get(worker).map(Walker::read);
            let (link, tile, position) = match (pack, stands) {
                (Some(pack), _) => (
                    Attached {
                        to: entity(generations, pack),
                        how: INSIDE,
                    },
                    Tile::default(),
                    Position::hidden(),
                ),
                (None, Some(walker)) => (
                    Attached::default(),
                    Tile {
                        x: walker.x,
                        y: walker.y,
                        z: walker.z,
                    },
                    Position {
                        z: walker.z,
                        ..Position::at(walker.x, walker.y)
                    },
                ),
                (None, None) => continue,
            };
            commands.push(PluginCommand::Spawn(vec![
                (WearWrites::stack, scrap.to_words()),
                (WearWrites::attached, link.to_words()),
                (WearWrites::tile, tile.to_words()),
                (WearWrites::position, position.to_words()),
            ]));
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::as_conversions)]
mod tests {
    use super::*;
    use antwika_domain::command::Command;
    use antwika_domain::storage::SparseSet;
    use antwika_host_static::load_alone;
    use antwika_test_kit::{column, despawned, run_system};
    use common_components::hold::{HELD, PART, WORN};

    /// How long kind 2 lasts, and the scrap it leaves: two of kind 7.
    const WEARS: Wears = Wears {
        lasts: 10,
        scrap: 7,
        scraps: 2,
    };

    /// What dwarf 0 works with, and where.
    #[derive(Clone, Copy)]
    struct Scene {
        /// Mining with a pick, 2, in its hand, 1; else crafting with a
        /// tool, 2, in its pack, 3, at recipe 0, at workshop 1.
        mining: bool,
        working: bool,
        /// How worn the thing is, if at all.
        used: Option<u32>,
        /// How its kind wears, if it does.
        wears: Option<Wears>,
        /// Whether it wears its pack, and where it stands, if it walks.
        pack: bool,
        stands: Option<(i32, i32)>,
    }

    const MINING: Scene = Scene {
        mining: true,
        working: true,
        used: None,
        wears: Some(WEARS),
        pack: true,
        stands: Some((4, 5)),
    };

    /// What the wear system does in `scene` in a tick: the commands, and
    /// the thing's wear after.
    fn wear(scene: Scene) -> (Vec<Command>, Option<u32>) {
        let system = load_alone(crate::descriptor)
            .unwrap()
            .systems
            .into_iter()
            .find(|system| system.descriptor().name == "wear")
            .unwrap();
        let dwarf = Mind {
            task: if scene.mining { MINE } else { CRAFT },
            working: scene.working,
            act: ROCK,
            make: 0,
            ..Mind::default()
        };
        let target = Destination {
            set: true,
            ..Destination::default()
        };
        let recipe = Recipe {
            at: 1,
            ..Recipe::default()
        };
        let link = |to, how| {
            Attached {
                to: Entity::new(to, 0),
                how,
            }
            .to_words()
        };
        let set = |words: usize, values: Vec<(u32, Vec<u32>)>| -> SparseSet {
            let refs: Vec<(u32, &[u32])> = values
                .iter()
                .map(|(slot, words)| (*slot, words.as_slice()))
                .collect();
            column(words as u32, &refs)
        };
        let mut attached = vec![
            (1, link(0, PART)),
            (
                2,
                if scene.mining {
                    link(1, HELD)
                } else {
                    link(3, INSIDE)
                },
            ),
        ];
        if scene.pack {
            attached.push((3, link(0, WORN)));
        }
        let kind = Kind {
            number: 2,
            weight: 100,
            stacks: false,
            hands: 1,
        };
        let walker = |(x, y)| Walker {
            x,
            y,
            ..Walker::default()
        };
        let reads = [
            set(Mind::WORDS, vec![(0, dwarf.to_words())]),
            set(Destination::WORDS, vec![(0, target.to_words())]),
            set(Recipe::WORDS, vec![(30, recipe.to_words())]),
            set(Attached::WORDS, attached),
            set(Hand::WORDS, vec![(1, Hand::default().to_words())]),
            set(Health::WORDS, vec![]),
            set(Kind::WORDS, vec![(40, kind.to_words())]),
            set(
                Stack::WORDS,
                vec![(2, Stack { kind: 2, count: 1 }.to_words())],
            ),
            set(Edible::WORDS, vec![]),
            set(
                Digs::WORDS,
                if scene.mining {
                    vec![(40, Digs { speed: 100 }.to_words())]
                } else {
                    vec![]
                },
            ),
            set(
                Tool::WORDS,
                if scene.mining {
                    vec![]
                } else {
                    vec![(
                        40,
                        Tool {
                            workshop: 1,
                            speed: 150,
                        }
                        .to_words(),
                    )]
                },
            ),
            set(
                Wears::WORDS,
                scene
                    .wears
                    .map(|wears| (40, wears.to_words()))
                    .into_iter()
                    .collect(),
            ),
            set(
                Container::WORDS,
                vec![(
                    3,
                    Container {
                        capacity: 6,
                        items: false,
                    }
                    .to_words(),
                )],
            ),
            set(
                Walker::WORDS,
                scene
                    .stands
                    .map(|at| (0, walker(at).to_words()))
                    .into_iter()
                    .collect(),
            ),
        ];
        let mut writes = [set(
            Wear::WORDS,
            scene
                .used
                .map(|used| (2, Wear { used }.to_words()))
                .into_iter()
                .collect(),
        )];
        let commands = run_system(
            system.as_ref(),
            &reads,
            &mut writes,
            50,
            &crate::tuning::given::config("wear"),
        )
        .unwrap();
        let after = writes[0].view().get(2).map(|words| Wear::read(words).used);
        (commands, after)
    }

    /// What `commands` spawn: each its components' words, in order.
    fn spawns(commands: &[Command]) -> Vec<Vec<Vec<u32>>> {
        commands
            .iter()
            .filter_map(|command| match command {
                Command::Spawn(parts) => {
                    Some(parts.iter().map(|(_, words)| words.clone()).collect())
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_pick_dug_with_wears_a_tick_and_is_given_its_wear_the_first_time() {
        let (commands, _) = wear(MINING);
        let first = Wear { used: 1 }.to_words();
        assert!(
            matches!(commands.as_slice(), [Command::Insert { entity, value, .. }]
                if entity.slot == 2 && *value == first),
            "{commands:?}"
        );
        let (commands, after) = wear(Scene {
            used: Some(5),
            ..MINING
        });
        assert_eq!((commands, after), (vec![], Some(6)));
    }

    #[test]
    fn the_best_tool_a_dwarf_crafts_with_wears_but_not_while_it_idles() {
        let crafting = Scene {
            mining: false,
            used: Some(5),
            ..MINING
        };
        assert_eq!(wear(crafting).1, Some(6));
        let idle = Scene {
            working: false,
            ..crafting
        };
        assert_eq!(wear(idle).1, Some(5));
        let unworn = Scene {
            wears: None,
            ..crafting
        };
        assert_eq!(wear(unworn), (vec![], Some(5)), "a kind that does not wear");
    }

    #[test]
    fn worn_through_a_pick_is_gone_its_scrap_in_the_pack_and_its_wearing_out_noted() {
        let (commands, _) = wear(Scene {
            used: Some(9),
            ..MINING
        });
        assert_eq!(despawned(&commands), vec![2]);
        let spawned = spawns(&commands);
        let note = Note::read(&spawned[0][0]);
        assert_eq!(
            (note.who.slot, note.what, note.amount),
            (0, chronicle::WORE_OUT, 2)
        );
        assert_eq!(spawned[1][0], Stack { kind: 7, count: 2 }.to_words());
        assert_eq!(Attached::read(&spawned[1][1]).to.slot, 3, "in its pack");
    }

    #[test]
    fn worn_through_without_a_pack_its_scrap_lies_where_its_dwarf_stands_or_nowhere() {
        let packless = Scene {
            used: Some(9),
            pack: false,
            ..MINING
        };
        let spawned = spawns(&wear(packless).0);
        assert_eq!(spawned[1][2], Tile { x: 4, y: 5, z: 0 }.to_words());
        let nowhere = Scene {
            stands: None,
            ..packless
        };
        assert_eq!(spawns(&wear(nowhere).0).len(), 1, "only the note");
        let scrapless = Scene {
            wears: Some(Wears { scraps: 0, ..WEARS }),
            used: Some(9),
            ..MINING
        };
        assert_eq!(spawns(&wear(scrapless).0).len(), 1, "only the note");
    }
}

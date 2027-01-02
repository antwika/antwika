//! How the game itself works, told now and then between two parts (D-631): how one
//! finds its way, what a mind weighs, a tick of the world, and what the core is
//! plugged into. All of it is worked out of the world as it is, once, as it is
//! about to be told.

use crate::broadcast::Eyes;
use crate::card::{Card, Mind, Search};
use crate::insight::{About, Insight};
use crate::report::{Pages, Says};
use crate::sheet::{bit, chunks, column, word};
use antwika_domain::entity::Entity;
use antwika_render_wgpu::appearance::{Tone, Works};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

/// What a step costs, across or down, and from corner to corner, as the walkers'
/// own (`common_components::terrain`); and how many tiles round the two ends the
/// search keeps to, which is how many a chunk is across.
const STRAIGHT: u32 = 10;
const DIAGONAL: u32 = 14;
const SIDE: i32 = 16;
/// How many steps a way must have to be worth showing, and at the most, for all of it
/// to be seen at once.
const STEPS: std::ops::RangeInclusive<usize> = 6..=44;
/// And how many tiles must have been tried for it.
const TRIED: usize = 20;
/// How many ticks ahead it is known which systems run.
const TICKS: u64 = 4;
/// What no rule is numbered.
const NONE: u32 = u32::MAX;

type At = (i32, i32);
/// Each tile looked at, in order, with what it costs from the goal; and the way.
type Found = (Vec<(At, u32)>, Vec<At>);

/// The least a way from one to the other can cost.
fn least(from: At, to: At) -> u32 {
    let (dx, dy) = (from.0.abs_diff(to.0), from.1.abs_diff(to.1));
    (dx.max(dy) - dx.min(dy)) * STRAIGHT + dx.min(dy) * DIAGONAL
}

/// The way from `from` to `to` over the tiles that are `open`, as the walkers' own
/// search finds it (`common_components::nav::step`): A* back from where it goes, a
/// corner cut by nobody. Each tile it looked at, in order, with what it costs from
/// there; and the way.
fn searched(from: At, to: At, open: &BTreeSet<At>) -> Option<Found> {
    let mut costs = BTreeMap::from([(to, 0)]);
    let mut came: BTreeMap<At, At> = BTreeMap::new();
    let mut next = BinaryHeap::from([Reverse((least(to, from), 0, to))]);
    let mut seen = Vec::new();
    while let Some(Reverse((_, cost, at))) = next.pop() {
        // Passed over when a cheaper way there was found since.
        if costs.get(&at) != Some(&cost) {
            continue;
        }
        seen.push((at, cost));
        if at == from {
            let on = std::iter::successors(Some(at), |at| came.get(at).copied());
            return Some((seen, on.collect()));
        }
        let round = (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy)));
        for (dx, dy) in round.filter(|&by| by != (0, 0)) {
            let to = (at.0 + dx, at.1 + dy);
            // Nor from a tile that is no way off: whoever stands there came somehow.
            let free = |at: At| open.contains(&at) || at == from;
            if !free(to) || !free((to.0, at.1)) || !free((at.0, to.1)) {
                continue;
            }
            let corner = dx != 0 && dy != 0;
            let total = cost + if corner { DIAGONAL } else { STRAIGHT };
            if costs.get(&to).is_none_or(|&known| total < known) {
                costs.insert(to, total);
                came.insert(to, at);
                next.push(Reverse((total + least(to, from), total, to)));
            }
        }
    }
    None
}

/// The gates between the chunks within `low` and `high`: the middle of each stretch of
/// a side that is `open` across it, as longer ways are planned from one to the next of
/// (`common_components::nav::gates`).
fn gates(low: At, high: At, open: &BTreeSet<At>) -> Vec<At> {
    let of = |at: i32| at.div_euclid(SIDE);
    let chunks = (of(low.1)..=of(high.1))
        .flat_map(|cy| (of(low.0)..=of(high.0)).map(move |cx| (cx * SIDE, cy * SIDE)));
    let sides = chunks.flat_map(|(x, y)| {
        let last = SIDE - 1;
        let east: Vec<(At, At)> = (0..SIDE)
            .map(|nth| ((x + last, y + nth), (x + SIDE, y + nth)))
            .collect();
        let south = (0..SIDE).map(|nth| ((x + nth, y + last), (x + nth, y + SIDE)));
        [east, south.collect()]
    });
    let mut gates = Vec::new();
    for side in sides {
        let whole = |it: &(At, At)| open.contains(&it.0) && open.contains(&it.1);
        for run in side.split(|it| !whole(it)) {
            gates.extend(run.get(run.len() / 2).map(|it| it.0));
        }
    }
    gates
}

type Teller = fn(&Eyes<'_>, Entity, usize) -> Option<Insight>;

impl Eyes<'_> {
    /// How `who` finds the way to where it is headed, or to where it leaves its level for
    /// that, if that has been found, and is not straight ahead: with nothing in the way none is looked
    /// for.
    pub(crate) fn search(&self, who: Entity, works: &Works) -> Option<Search> {
        let goal = crate::sheet::aim(self.world, self.inspect, who)?;
        let (_, (at, level)) = self.find(who)?;
        // By the gate it is on its way to, if it has planned that far already; and, to
        // another level, to that.
        let gate = self.headed(who, works, goal, level);
        let to = if goal.1 == level { goal.0 } else { gate? };
        let from = (at.0.round() as i32, at.1.round() as i32);
        let far = from.0.abs_diff(to.0).max(from.1.abs_diff(to.1)) as usize;
        (4..=*STEPS.end()).contains(&far).then_some(())?;
        let low = (from.0.min(to.0) - SIDE, from.1.min(to.1) - SIDE);
        let high = (from.0.max(to.0) + SIDE, from.1.max(to.1) + SIDE);
        let open = self.open((low, high), level, &works.air);
        // To it, or, if nobody can stand there, beside it.
        let beside = [(0, -1), (1, 0), (0, 1), (-1, 0)].map(|by| (to.0 + by.0, to.1 + by.1));
        let ends = if open.contains(&to) {
            vec![to]
        } else {
            beside.into()
        };
        let ends = ends.into_iter().filter(|end| open.contains(end));
        let end = ends.min_by_key(|&end| (least(from, end), end))?;
        let gate = gate.filter(|gate| *gate != end && *gate != from && open.contains(gate));
        let stops = [Some(end), gate, Some(from)];
        let stops: Vec<At> = stops.into_iter().flatten().collect();
        let (mut seen, mut way): Found = (Vec::new(), Vec::new());
        for leg in stops.windows(2) {
            let (looked, mut on) = searched(leg[1], leg[0], &open)?;
            let before = seen.last().map_or(0, |last: &(At, u32)| last.1);
            seen.extend(looked.into_iter().map(|(at, cost)| (at, cost + before)));
            // The first of them walked comes before those after it.
            on.extend(way.drain(..).skip(1));
            way = on;
        }
        let cost = seen.last().map_or(0, |last| last.1);
        // From gate to gate it may go a little round; by far, it is no good example.
        let straight = searched(from, end, &open)?
            .0
            .last()
            .map_or(0, |last| last.1);
        let round = cost > straight + straight / 3;
        let known = self.cast.known.as_ref();
        let known = known.map(|of| chunks(self.world, of, level));
        let lit = |at: &At| known.as_ref().is_none_or(|known| bit(known, *at));
        // What nobody has found is not given away (D-607).
        let looks = gate.is_some() || cost > least(from, end);
        // Nor back over its own steps.
        let back = way.iter().collect::<BTreeSet<_>>().len() < way.len();
        let long = seen.len() >= TRIED && STEPS.contains(&(way.len() - 1));
        let worth = looks && !round && !back && long;
        (worth && way.iter().all(lit)).then_some(())?;
        // A tile looked at on both legs is lit once.
        let mut once = BTreeSet::new();
        seen.retain(|it| once.insert(it.0));
        let gates = gates(low, high, &open);
        Some(Search {
            tried: seen.len(),
            seen: seen.into_iter().filter(|(at, _)| lit(at)).collect(),
            gates: gates.into_iter().filter(lit).collect(),
            way,
        })
    }

    /// Where `who` goes next on the way it has planned to `goal`, if that is on `level`.
    fn headed(&self, who: Entity, works: &Works, goal: (At, i32), level: i32) -> Option<At> {
        let (component, next, to, set) = &works.route;
        let get =
            |field: &String| Some(word(self.world, component, who.slot, field)?.cast_signed());
        let at = |of: &[String; 3]| Some(((get(&of[0])?, get(&of[1])?), get(&of[2])?));
        let (next, on) = at(next)?;
        (get(set)? != 0 && at(to)? == goal && on == level).then_some(next)
    }

    /// The tiles of `level` from `low` to `high` one can walk on, `air` being where there
    /// is no floor.
    fn open(&self, (low, high): (At, At), level: i32, air: &str) -> BTreeSet<At> {
        let round = (high.0 - low.0).max(high.1 - low.1);
        let middle = (i32::midpoint(low.0, high.0), i32::midpoint(low.1, high.1));
        let solid = self.solids(middle, round / 2 + 1, level);
        let bits = self.inspect.ground.iter().flat_map(|ground| &ground.bits);
        let rock = |level: i32| {
            let all = bits.clone();
            all.flat_map(|(component, _)| chunks(self.world, component, level))
                .collect::<Vec<_>>()
        };
        let (ground, under) = (rock(level), rock(level + 1));
        // Past the last chunk there is nothing to stand on.
        let there: BTreeSet<At> = ground.iter().map(|chunk| chunk.0).collect();
        let air = chunks(self.world, air, level);
        let all = (low.1..=high.1).flat_map(|y| (low.0..=high.0).map(move |x| (x, y)));
        all.filter(|at| there.contains(&(at.0.div_euclid(SIDE), at.1.div_euclid(SIDE))))
            .filter(|at| !solid.contains(at) && (!bit(&air, *at) || bit(&under, *at)))
            .collect()
    }

    /// How the rules of `who`'s mind are wired: which of the senses each reads; and
    /// those it weighed the most, the first what it does.
    fn mind(&self, who: Entity) -> Option<Mind> {
        let deeper = self.deeper()?;
        let weighs = &deeper.works.as_ref()?.mind;
        let (rule, number, species) = &weighs.rule;
        let (step, of, does, with) = &weighs.step;
        let get =
            |component: &str, slot: u32, field: &str| word(self.world, component, slot, field);
        let mut reads: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
        for (slot, expr) in column(self.world, step, of) {
            if get(step, slot, does) == Some(weighs.reads) {
                let sense = get(step, slot, with);
                reads.entry(expr).or_default().extend(sense);
            }
        }
        // Those of its own kind: the first there is, as it is one of the people.
        let rules = column(self.world, rule, number).into_iter();
        let rules = rules.filter(|&(slot, _)| get(rule, slot, species) == Some(0));
        let wired: BTreeMap<u32, BTreeSet<u32>> = rules
            .map(|(slot, number)| {
                let exprs = weighs.exprs.iter().filter_map(|it| get(rule, slot, it));
                let read = exprs.filter_map(|expr| reads.get(&expr)).flatten();
                (number, read.copied().collect())
            })
            .collect();
        // The senses any of them reads, one beside the next.
        let senses: BTreeSet<u32> = wired.values().flatten().copied().collect();
        let place = |sense: &u32| senses.range(..sense).count() as u16;
        let row = |number: u32| wired.range(..number).count() as u16;
        let (component, fields) = &deeper.wants;
        let names = self.labels(component, &fields.first()?.0);
        let wants = fields.iter().filter_map(|(want, score)| {
            let number = get(component, who.slot, want).filter(|&it| it != NONE)?;
            wired.contains_key(&number).then_some(())?;
            let name = names.get(usize::try_from(number).ok()?)?.clone();
            let score = get(component, who.slot, score)?.cast_signed();
            Some((row(number), name, i64::from(score)))
        });
        let wants: Vec<_> = wants.collect();
        // Not one that holds to what it does though it would sooner do another thing now.
        let clear = wants.len() > 1 && wants.iter().all(|want| want.2 <= wants[0].2);
        clear.then(|| Mind {
            who: who.slot,
            rules: wired.len() as u16,
            senses: senses.len() as u16,
            wires: wired
                .iter()
                .flat_map(|(&number, read)| read.iter().map(move |it| (row(number), place(it))))
                .collect(),
            wants,
        })
    }
}

/// What there is to tell of how the game works: of `last`, whom it was with, if it can
/// be. What was not `used`, or the longest ago, sooner than another; if there is nothing
/// to show of that now, the next.
pub(crate) fn told(
    eyes: &Eyes<'_>,
    last: Entity,
    used: impl Fn(About) -> Option<usize>,
    lot: usize,
) -> Option<Insight> {
    let mut tell: [(About, Teller); 4] = [
        (About::Search, search),
        (About::Mind, mind),
        (About::Tick, tick),
        (About::Ports, ports),
    ];
    tell.sort_by_key(|&(about, _)| used(about));
    tell.iter().find_map(|(_, tell)| tell(eyes, last, lot))
}

/// What is told with `card`, in the words of `key`, `with` what they name.
fn page(
    eyes: &Eyes<'_>,
    (about, who): (About, Entity),
    key: &str,
    lot: usize,
    with: &[(&str, String)],
    card: impl FnOnce(String) -> Card,
) -> Option<Insight> {
    let says = Says {
        report: eyes.report()?,
        lot,
    };
    let title = says.title(&format!("{key}_title"));
    let mut pages = Pages::default();
    let lines = ["", "_how", "_won", "_end"].map(|end| says.of(&format!("{key}{end}"), with));
    pages.add(card(title.clone()), lines.into());
    let told = pages.told(about, who, &title, 40)?;
    Some(Insight {
        tone: Tone::Grand,
        ..told
    })
}

/// How one of them finds the way it is on.
fn search(eyes: &Eyes<'_>, _: Entity, lot: usize) -> Option<Insight> {
    let people = eyes.people().into_iter().map(|slot| eyes.entity(slot));
    way(eyes, &people.collect::<Vec<_>>(), lot)
}

/// How one of `whom` finds the way it is on: the one with the most of it to see.
pub(crate) fn way(eyes: &Eyes<'_>, whom: &[Entity], lot: usize) -> Option<Insight> {
    let works = eyes.deeper()?.works.as_ref()?;
    let all = whom.iter().copied();
    let all = all.filter_map(|who| Some((eyes.search(who, works)?, who)));
    let (search, who) = all.max_by_key(|(search, who)| (search.seen.len(), *who))?;
    let with = [
        ("who", eyes.called(who.slot)),
        ("looked", search.tried.to_string()),
        ("steps", (search.way.len() - 1).to_string()),
    ];
    let told = page(eyes, (About::Search, who), "search", lot, &with, |title| {
        Card::Search { title, search }
    })?;
    // On the map itself, where it is.
    Some(Insight {
        studio: false,
        ..told
    })
}

fn mind(eyes: &Eyes<'_>, last: Entity, lot: usize) -> Option<Insight> {
    let people = eyes.people().into_iter().map(|slot| eyes.entity(slot));
    let (mind, who) = [last]
        .into_iter()
        .chain(people)
        .find_map(|who| Some((eyes.mind(who)?, who)))?;
    let first = mind.wants.first()?;
    let with = [
        ("who", eyes.called(who.slot)),
        ("rules", mind.rules.to_string()),
        ("senses", mind.senses.to_string()),
        ("first", first.1.clone()),
    ];
    page(eyes, (About::Mind, who), "mind", lot, &with, |title| {
        Card::Mind { title, mind }
    })
}

/// One that can be found, for what is of nobody.
fn anybody(eyes: &Eyes<'_>) -> Option<Entity> {
    eyes.people().first().map(|&slot| eyes.entity(slot))
}

fn tick(eyes: &Eyes<'_>, _: Entity, lot: usize) -> Option<Insight> {
    let now = eyes.world.tick();
    let systems = eyes.world.systems().iter().map(|system| {
        let runs = (now..now + TICKS).map(|tick| system.runs_at(tick));
        (system.name.clone(), runs.collect())
    });
    let systems: Vec<(String, Vec<bool>)> = systems.collect();
    let with = [
        ("systems", systems.len().to_string()),
        ("clock", eyes.cast.clock.to_string()),
    ];
    let who = anybody(eyes)?;
    page(eyes, (About::Tick, who), "tick", lot, &with, |title| {
        Card::Tick {
            title,
            tick: now,
            systems,
        }
    })
}

fn ports(eyes: &Eyes<'_>, _: Entity, lot: usize) -> Option<Insight> {
    let ports = eyes.deeper()?.works.as_ref()?.ports.clone();
    let who = anybody(eyes)?;
    page(eyes, (About::Ports, who), "ports", lot, &[], |title| {
        Card::Ports { title, ports }
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::broadcast::Director;
    use antwika_domain::command::Command;
    use antwika_domain::world::World;
    use antwika_ports::data_source::{DataError, DataSource};
    use antwika_render_wgpu::camera::Camera;
    use antwika_render_wgpu::overlay::Overlay;
    use antwika_storage_fs::FsData;

    /// The camp, whose dwarves are the same whatever the seed.
    struct Camp;

    impl DataSource for Camp {
        fn read(&self, path: &str) -> Result<Vec<u8>, DataError> {
            FsData.read(&path.replace("data/world.ron", "data/scenes/camp.ron"))
        }

        fn list(&self, dir: &str) -> Result<Vec<String>, DataError> {
            FsData.list(dir)
        }
    }

    /// The colony some ticks in, and how it looks.
    pub(crate) fn colony() -> (World, crate::Assets) {
        let dir = tempfile::tempdir().unwrap();
        let host = antwika_host_static::StaticHost::new()
            .with("common_systems", common_systems::descriptor)
            .with("game_colony", game_colony::descriptor);
        let mut session = crate::Session::new(
            Box::new(|| {
                antwika_runtime::Runtime::linked(antwika_engine::api(), antwika_composition::api())
            }),
            "../../packages/games/colony/compositions/colony.ron",
            &Camp,
            Box::new(host),
            Box::new(antwika_storage_fs::FsStorage::new(dir.path())),
        )
        .unwrap();
        session.run(300).unwrap();
        let path = session.manifest().appearance.as_deref();
        let assets = crate::load_assets(path, &Camp).unwrap();
        (session.world().clone(), assets)
    }

    pub(crate) fn looking<'a>(world: &'a World, assets: &'a crate::Assets) -> Eyes<'a> {
        let inspect = assets.appearance.inspect.as_ref();
        crate::eyes(world, inspect, &assets.appearance.position).unwrap()
    }

    /// Has `who` of `world` hold `fields` of `component`.
    pub(crate) fn set(world: &mut World, who: Entity, component: &str, fields: &[(&str, i32)]) {
        let id = world.component_id(component).unwrap();
        let schema = world.schemas()[id as usize].clone();
        let was = world.set(id).unwrap().get(who.slot);
        let mut words = was.map_or_else(|| vec![0; schema.words() as usize], <[u32]>::to_vec);
        for (field, value) in fields {
            words[schema.field(field).unwrap().0 as usize] = value.cast_unsigned();
        }
        world.apply(vec![Command::Insert {
            entity: who,
            component: id,
            value: words,
        }]);
    }

    /// `world` with one on its way to the farthest place there is a way to worth
    /// showing, all others where they are to be; and who that is.
    fn bound(mut world: World, assets: &crate::Assets) -> (World, Entity) {
        let people = looking(&world, assets).people();
        let everybody = people
            .iter()
            .map(|&slot| looking(&world, assets).entity(slot));
        for who in everybody.collect::<Vec<_>>() {
            set(&mut world, who, "Destination", &[("set", 0)]);
        }
        let who = looking(&world, assets).entity(people[0]);
        let (_, (at, level)) = looking(&world, assets).find(who).unwrap();
        let (x, y) = (at.0.round() as i32, at.1.round() as i32);
        let far = (-14..=14).flat_map(|dx| (-14..=14).map(move |dy| (x + dx, y + dy)));
        let goes = far.filter_map(|(x, y)| {
            let to = [("set", 1), ("x", x), ("y", y), ("z", level)];
            set(&mut world, who, "Destination", &to);
            let eyes = looking(&world, assets);
            let works = eyes.deeper()?.works.as_ref()?;
            Some((eyes.search(who, works)?.seen.len(), x, y))
        });
        let (_, x, y) = goes.max().expect("a way round something");
        let to = [("set", 1), ("x", x), ("y", y), ("z", level)];
        set(&mut world, who, "Destination", &to);
        (world, who)
    }

    #[test]
    fn the_way_found_in_any_maze_goes_from_tile_to_tile_and_looks_at_none_twice() {
        let mut found = 0;
        for maze in 0..60_u32 {
            let wall = |x: i32, y: i32| {
                let mixed = (x as u32 * 31 + y as u32 * 17 + maze * 101).wrapping_mul(0x9E37_79B9);
                (mixed >> 16) % 100 < 34
            };
            let all = (0..14).flat_map(|x| (0..14).map(move |y| (x, y)));
            let ends = [(0, 0), (13, 13)];
            let open = all.filter(|&(x, y)| ends.contains(&(x, y)) || !wall(x, y));
            let open: BTreeSet<At> = open.collect();
            let (seen, way) = searched(ends[0], ends[1], &open).unwrap_or_default();
            if way.is_empty() {
                continue;
            }
            found += 1;
            let once: BTreeSet<At> = seen.iter().map(|it| it.0).collect();
            assert_eq!(once.len(), seen.len(), "maze {maze}");
            assert_eq!((way.first(), way.last()), (Some(&ends[0]), Some(&ends[1])));
            let steps = way
                .windows(2)
                .map(|it| (it[0].0 - it[1].0, it[0].1 - it[1].1));
            assert!(steps.into_iter().all(|(x, y)| x.abs().max(y.abs()) == 1));
        }
        assert!(found > 5, "{found}");
    }

    #[test]
    fn a_way_is_shown_by_its_gate_and_to_where_it_leaves_its_level() {
        let (world, assets) = colony();
        let (mut world, who) = bound(world, &assets);
        let search = |world: &World| {
            let eyes = looking(world, &assets);
            eyes.search(who, eyes.deeper().unwrap().works.as_ref().unwrap())
        };
        let found = search(&world).unwrap();
        let last = *found.way.last().unwrap();
        assert_eq!(found.seen[0], (last, 0));
        assert!(found.tried >= found.seen.len() && !found.gates.is_empty());
        // Planned by a tile of that way, it goes by that.
        let goal = crate::sheet::aim(&world, looking(&world, &assets).inspect, who).unwrap();
        let by = found.way[found.way.len() / 2];
        let level = goal.1;
        let route = |to: At, goal: (At, i32)| {
            let (gate, (gx, gy), gz) = (to, goal.0, goal.1);
            [
                ("x", gate.0),
                ("y", gate.1),
                ("z", level),
                ("gx", gx),
                ("gy", gy),
                ("gz", gz),
                ("set", 1),
            ]
        };
        set(&mut world, who, "Route", &route(by, goal));
        assert!(search(&world).unwrap().way.contains(&by));
        // Bound for another level, it is shown as far as it goes on this.
        let below = [("z", level + 1)];
        set(&mut world, who, "Destination", &below);
        set(&mut world, who, "Route", &route(last, (goal.0, level + 1)));
        assert_eq!(search(&world).unwrap().way.last(), Some(&last));
        // With nothing planned yet, not at all.
        set(&mut world, who, "Route", &[("set", 0)]);
        assert_eq!(search(&world), None);
    }

    #[test]
    fn the_channel_shows_how_the_game_works_one_piece_after_another() {
        let (world, assets) = colony();
        let (mut world, who) = bound(world, &assets);
        // It weighs three things, the first the most.
        let thought = [
            ("first", 1),
            ("first_score", 90),
            ("second", 0),
            ("second_score", 40),
            ("third", -1),
        ];
        set(&mut world, who, "Thought", &thought);
        let eyes = looking(&world, &assets);
        let camera = Camera {
            center: (20.0, 15.0),
            zoom: 20.0,
        };
        for size in [(960.0, 540.0), (390.0, 844.0)] {
            let mut director = Director::new(&eyes, camera, 0);
            let mut shown: Vec<(About, usize, usize)> = Vec::new();
            let mut held = 0;
            for _ in 0..15 * 1800 {
                director.step(&eyes, 1.0 / 15.0, size, &|_| None);
                let shot = director.shot().unwrap();
                let crate::Of::Insight(about) = shot.event.of else {
                    continue;
                };
                let works = [About::Search, About::Mind, About::Tick, About::Ports];
                if !works.contains(&about) {
                    continue;
                }
                let mut overlay = Overlay::default();
                crate::view::aired(&mut overlay, &eyes, &director, size, &|_| Some(1));
                let quads = overlay.quads().len();
                // No more of it than a phone can draw.
                assert!(quads < 9000, "{about:?}: {quads}");
                held += u32::from(about == About::Search && director.tempo() == 0.0);
                if shown.last().is_none_or(|last| last.0 != about) {
                    shown.push((about, quads, quads));
                }
                let last = shown.last_mut().unwrap();
                last.2 = last.2.max(quads);
            }
            let about: Vec<About> = shown.iter().map(|it| it.0).collect();
            let first = [About::Search, About::Mind, About::Tick, About::Ports];
            assert!(
                about.len() >= 4 && about[..4] == first,
                "{size:?}: {about:?}"
            );
            // The last may only have begun as it stops.
            let whole = &shown[..shown.len() - 1];
            assert!(whole.iter().all(|it| it.2 > it.1 + 30), "{shown:?}");
            // The world waits while the way is looked for, and then it is walked.
            assert!(held > 30, "{held}");
        }
    }

    #[test]
    fn a_mind_is_shown_wired_as_it_is_if_it_knows_what_it_wants() {
        let (mut world, assets) = colony();
        let who = looking(&world, &assets);
        let who = who.entity(who.people()[0]);
        let weighs = |world: &mut World, scores: [i32; 2]| {
            let thought = [
                ("first", 1),
                ("first_score", scores[0]),
                ("second", 0),
                ("second_score", scores[1]),
                ("third", -1),
            ];
            set(world, who, "Thought", &thought);
            looking(world, &assets).mind(who)
        };
        let mind = weighs(&mut world, [90, 40]).unwrap();
        assert!(mind.rules > 40 && mind.senses > 30 && mind.wires.len() > 100);
        let wants: Vec<(u16, i64)> = mind.wants.iter().map(|it| (it.0, it.2)).collect();
        assert_eq!(wants, [(1, 90), (0, 40)]);
        let fits = |&(row, sense): &(u16, u16)| row < mind.rules && sense < mind.senses;
        assert!(mind.wires.iter().all(fits));
        assert_eq!(
            weighs(&mut world, [40, 90]),
            None,
            "it holds to what it does"
        );
    }

    /// The tiles of `rows` that are no `#`, and where the letter `of` is.
    fn ground(rows: &[&str]) -> (BTreeSet<At>, impl Fn(char) -> At) {
        let all: Vec<(At, char)> = (0..)
            .zip(rows)
            .flat_map(|(y, row)| (0..).zip(row.chars()).map(move |(x, it)| ((x, y), it)))
            .collect();
        let open = all.iter().filter(|it| it.1 != '#').map(|it| it.0).collect();
        let place = move |of: char| all.iter().find(|it| it.1 == of).unwrap().0;
        (open, place)
    }

    #[test]
    fn a_way_is_found_round_what_stands_in_it_and_cuts_no_corner() {
        let (open, at) = ground(&["a.#b", "..#.", "...."]);
        let (seen, way) = searched(at('a'), at('b'), &open).unwrap();
        // Two down, by the foot of the wall, and two up, no corner of it cut.
        assert_eq!((way[0], way[way.len() - 1]), (at('a'), at('b')));
        assert!(way.contains(&(1, 2)) && way.contains(&(2, 2)) && way.contains(&(3, 2)));
        assert_eq!(seen[0], (at('b'), 0), "back from where it goes");
        assert_eq!(seen[seen.len() - 1], (at('a'), 64));
        assert!(seen.len() <= open.len());
        let (open, at) = ground(&["a#b"]);
        assert_eq!(searched(at('a'), at('b'), &open), None);
    }

    #[test]
    fn there_is_a_gate_in_the_middle_of_each_stretch_that_is_open() {
        let mut open: BTreeSet<At> = (0..32).flat_map(|x| (0..5).map(move |y| (x, y))).collect();
        assert_eq!(gates((0, 0), (31, 4), &open), [(15, 2)]);
        open.remove(&(16, 3));
        open.insert((3, 15));
        open.insert((3, 16));
        assert_eq!(gates((0, 0), (31, 20), &open), [(15, 1), (15, 4), (3, 15)]);
    }
}

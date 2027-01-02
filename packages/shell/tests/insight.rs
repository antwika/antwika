//! What the channel works out of the colony (D-545), over a hall of six dwarves
//! whose feelings, kin, debts and deeds are set by hand.

use antwika_domain::command::Command;
use antwika_domain::entity::Entity;
use antwika_domain::world::World;
use antwika_host_static::StaticHost;
use antwika_ports::data_source::{DataError, DataSource};
use antwika_render_wgpu::overlay::Overlay;
use antwika_runtime::Runtime;
use antwika_shell::{
    About, Almanac, Assets, Card, Director, Event, Eyes, Insight, Of, Session, eyes, load_assets,
};
use antwika_storage_fs::{FsData, FsStorage};

struct Six;

impl DataSource for Six {
    fn read(&self, path: &str) -> Result<Vec<u8>, DataError> {
        FsData.read(&path.replace("data/world.ron", "data/scenes/roles-manager.ron"))
    }

    fn list(&self, dir: &str) -> Result<Vec<String>, DataError> {
        FsData.list(dir)
    }
}

/// The colony on its camp's ground, its five dwarves as they always are (D-647).
struct Camp;

impl DataSource for Camp {
    fn read(&self, path: &str) -> Result<Vec<u8>, DataError> {
        FsData.read(&path.replace("data/world.ron", "data/scenes/camp.ron"))
    }

    fn list(&self, dir: &str) -> Result<Vec<String>, DataError> {
        FsData.list(dir)
    }
}

const COLONY: &str = "../../packages/games/colony/compositions/colony.ron";

/// The hall, and what it is told of with.
struct Hall {
    world: World,
    assets: Assets,
    dwarves: Vec<Entity>,
}

impl Hall {
    fn new() -> Self {
        let hall = Self::of(&Six);
        assert_eq!(hall.dwarves.len(), 6);
        hall
    }

    fn of(data: &dyn DataSource) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let host = StaticHost::new()
            .with("common_systems", common_systems::descriptor)
            .with("game_colony", game_colony::descriptor);
        let session = Session::new(
            Box::new(|| Runtime::linked(antwika_engine::api(), antwika_composition::api())),
            COLONY,
            data,
            Box::new(host),
            Box::new(FsStorage::new(dir.path())),
        )
        .unwrap();
        let assets = load_assets(session.manifest().appearance.as_deref(), &FsData).unwrap();
        let world = session.world().clone();
        let named = world.set(world.component_id("Name").unwrap()).unwrap();
        let dwarves = named.slots().iter();
        let dwarves: Vec<Entity> = dwarves
            .map(|&slot| world.entities().entity_at(slot).unwrap())
            .collect();
        Self {
            world,
            assets,
            dwarves,
        }
    }

    fn eyes(&self) -> Eyes<'_> {
        let inspect = self.assets.appearance.inspect.as_ref();
        eyes(&self.world, inspect, &self.assets.appearance.position).unwrap()
    }

    /// The words of a `component` with `fields` set, over what `on` has.
    fn words(
        &self,
        component: &str,
        on: Option<Entity>,
        fields: &[(&str, u32)],
    ) -> (u32, Vec<u32>) {
        let id = self.world.component_id(component).unwrap();
        let schema = &self.world.schemas()[id as usize];
        let had = on.and_then(|on| self.world.set(id)?.get(on.slot));
        let mut words = had.map_or(vec![0; schema.words() as usize], <[u32]>::to_vec);
        for (field, value) in fields {
            words[schema.field(field).unwrap().0 as usize] = *value;
        }
        (id, words)
    }

    /// `component` on the dwarf `who` with `fields` so.
    fn set(&mut self, who: usize, component: &str, fields: &[(&str, u32)]) {
        let entity = self.dwarves[who];
        let (component, value) = self.words(component, Some(entity), fields);
        self.world.apply(vec![Command::Insert {
            entity,
            component,
            value,
        }]);
    }

    /// Something new with `component` with `fields` so.
    fn add(&mut self, component: &str, fields: &[(&str, u32)]) {
        let words = self.words(component, None, fields);
        self.world.apply(vec![Command::Spawn(vec![words])]);
    }

    /// All there is, a level farther down.
    fn sink(&mut self) {
        let schemas = self.world.schemas().to_vec();
        for (schema, set) in schemas.iter().zip(self.world.sets_mut()) {
            let words = schema.words() as usize;
            let z = schema.field("z").map(|it| it.0 as usize);
            z.into_iter().for_each(|z| {
                let all = set.values_mut().chunks_mut(words);
                all.for_each(|row| row[z] = row[z].wrapping_add(1));
            });
        }
    }

    fn slot(&self, who: usize) -> u32 {
        self.dwarves[who].slot
    }

    fn feels(&mut self, who: usize, whom: usize, warmth: i32) {
        let (who, whom) = (self.slot(who), self.slot(whom));
        let warmth = warmth.cast_unsigned();
        self.add(
            "Regard",
            &[("who", who), ("whom", whom), ("warmth", warmth)],
        );
    }

    fn note(&mut self, who: usize, what: u32, other: usize, when: u32) {
        let (who, other) = (self.slot(who), self.slot(other));
        self.add(
            "Note",
            &[
                ("who", who),
                ("what", what),
                ("other", other),
                ("when", when),
            ],
        );
    }

    fn at(&mut self, tick: u64) {
        self.world = World::from_parts(
            tick,
            self.world.seed(),
            self.world.schemas().to_vec(),
            self.world.entities().clone(),
            self.world.sets().to_vec(),
            self.world.systems().to_vec(),
            Vec::new(),
        )
        .unwrap();
    }

    fn found(&self, almanac: &Almanac, lot: usize) -> Vec<Insight> {
        let past = |_, _| Some(("they had a row".to_string(), "a minute ago".to_string()));
        almanac.insights(&self.eyes(), &past, lot)
    }
}

/// All that `insight` says.
fn all(insight: &Insight) -> String {
    insight.lines.join(" ")
}

fn of(found: &[Insight], about: About) -> &Insight {
    let it = found.iter().find(|it| it.about == about);
    it.unwrap_or_else(|| panic!("{about:?} in {found:?}"))
}

#[test]
fn a_fall_of_the_mood_is_told_with_what_lies_behind_it() {
    let mut hall = Hall::new();
    let mut almanac = Almanac::default();
    // Counted for three minutes, all well; then two sleep no more, one dies,
    // and the mood goes.
    for turn in 0..30_u64 {
        hall.at(100 + turn * 150);
        let bad = turn >= 18;
        for who in 0..6 {
            let mood = if bad { -300_i32 } else { 700 };
            hall.set(who, "Mood", &[("level", mood.cast_unsigned())]);
            let rest = if bad && who < 3 { 10 } else { 2500 };
            hall.set(who, "Rest", &[("amount", rest), ("most", 3000)]);
        }
        if turn == 18 {
            hall.note(5, 3, 5, 100 + 18 * 150);
        }
        almanac.count(&hall.eyes());
        // Not twice at once.
        almanac.count(&hall.eyes());
    }
    let found = hall.found(&almanac, 0);
    let turn = of(&found, About::Turn(0));
    let told = turn.lines.join(" ");
    assert!(told.contains("85%") && told.contains("35%"), "{told}");
    assert!(told.contains("3 of 6 are sleepy"), "{told}");
    assert!(told.contains("died"), "{told}");
    let Card::Graph { values, .. } = &turn.card else {
        panic!("{:?}", turn.card)
    };
    assert_eq!((values.len(), values[0], values[29]), (30, 85, 35));
    // Up again with nothing to be seen for it, nobody can say why.
    for turn in 30..70_u64 {
        hall.at(100 + turn * 150);
        for who in 0..6 {
            hall.set(who, "Mood", &[("level", 900)]);
        }
        almanac.count(&hall.eyes());
    }
    let found = hall.found(&almanac, 0);
    let told = of(&found, About::Turn(0)).lines.join(" ");
    assert!(told.contains("35%") && told.contains("95%"), "{told}");
    let puzzled = ["No idea", "Experts", "Ask the mountain", "Nobody knows"];
    assert!(puzzled.iter().any(|it| told.contains(it)), "{told}");
    // Rested, that is what is behind it.
    for turn in 70..130_u64 {
        hall.at(100 + turn * 150);
        for who in 0..6 {
            let rest = if turn > 90 { 2500 } else { 10 };
            hall.set(who, "Rest", &[("amount", rest)]);
            hall.set(who, "Mood", &[("level", if turn > 90 { 999 } else { 100 })]);
        }
        almanac.count(&hall.eyes());
    }
    let told = of(&hall.found(&almanac, 0), About::Turn(0)).lines.join(" ");
    assert!(told.contains("55%") && told.contains("99%"), "{told}");
    assert!(told.to_lowercase().contains("none are sleepy"), "{told}");
    // An earlier moment is another time: counted from nothing.
    hall.at(50);
    almanac.count(&hall.eyes());
    assert!(
        !hall
            .found(&almanac, 0)
            .iter()
            .any(|it| it.about == About::Turn(0))
    );
}

#[test]
fn what_runs_out_is_told_before_it_is_gone() {
    let mut hall = Hall::new();
    let mut almanac = Almanac::default();
    let food = |hall: &Hall| {
        let of = |name| {
            hall.world
                .set(hall.world.component_id(name).unwrap())
                .unwrap()
        };
        let slots = of("Stack").slots().iter().copied();
        slots
            .filter(|&slot| of("Energy").get(slot).is_some())
            .collect::<Vec<u32>>()
    };
    for _ in 0..100 {
        let (stack, energy) = (
            hall.words("Stack", None, &[]),
            hall.words("Energy", None, &[]),
        );
        let mut both = vec![stack, energy];
        both.sort_by_key(|it| it.0);
        hall.world.apply(vec![Command::Spawn(both)]);
    }
    for turn in 0..30_u64 {
        hall.at(100 + turn * 150);
        for eaten in food(&hall).into_iter().take(3) {
            let eaten = hall.world.entities().entity_at(eaten).unwrap();
            hall.world.apply(vec![Command::Despawn(eaten)]);
        }
        almanac.count(&hall.eyes());
    }
    let found = hall.found(&almanac, 0);
    // What is not of how they feel is told without a why.
    assert_eq!(of(&found, About::Turn(1)).lines.len(), 1);
    let end = of(&found, About::End(1));
    assert!(
        end.lines[0].contains("he food there is") && end.lines[0].contains("1 minute"),
        "{:?}",
        end.lines
    );
    assert!(!end.lines[0].contains("1 minutes"));
}

#[test]
fn who_cannot_stand_whom_whose_family_and_who_stole_are_worked_out() {
    let mut hall = Hall::new();
    let almanac = Almanac::default();
    // Nothing between them, no kin, no court: nothing to tell of those.
    let found = hall.found(&almanac, 0);
    for about in [About::Ties, About::Family, About::Court] {
        assert!(found.iter().all(|it| it.about != about), "{found:?}");
    }
    // One scorns another, and one is fond of a third.
    hall.feels(0, 1, -600);
    hall.feels(2, 3, 800);
    let found = hall.found(&almanac, 0);
    let ties = of(&found, About::Ties);
    assert!(
        ties.lines[0].contains("hates")
            || ties.lines[0].contains("bite")
            || ties.lines[0].contains("has a list"),
        "{:?}",
        ties.lines
    );
    assert!(ties.lines[1].contains("they had a row"), "{:?}", ties.lines);
    // Both ways, it is a feud; of three, a camp.
    hall.feels(1, 0, -700);
    let told = of(&hall.found(&almanac, 0), About::Ties).lines.clone();
    assert!(
        told[0].contains("Brakk") && told[0].contains("Dorna"),
        "{told:?}"
    );
    hall.feels(2, 1, -300);
    hall.feels(3, 1, -200);
    hall.feels(4, 5, 400);
    let found = hall.found(&almanac, 0);
    let ties = of(&found, About::Ties);
    assert!(ties.lines[0].starts_with("3 hate"), "{:?}", ties.lines);
    let Card::Web { nodes, links, .. } = &ties.card else {
        panic!("{:?}", ties.card)
    };
    assert_eq!(nodes[0].0, hall.slot(1), "whom it is about in the middle");
    assert!(links.iter().any(|link| link.2 < 0) && links.iter().any(|link| link.2 > 0));
    // Of many ties, the picture has the strongest.
    for (who, whom) in (0..6).flat_map(|who| (0..6).map(move |whom| (who, whom))) {
        if who != whom {
            hall.feels(who, whom, 150);
        }
    }
    let found = hall.found(&almanac, 0);
    let Card::Web { links, .. } = &of(&found, About::Ties).card else {
        panic!("{found:?}")
    };
    assert_eq!(links.len(), 12);
    // A family of three generations.
    for (parent, child) in [(0, 2), (1, 2), (0, 3), (1, 3), (2, 4)] {
        let (parent, child) = (hall.slot(parent), hall.slot(child));
        hall.add("Kin", &[("parent", parent), ("child", child)]);
    }
    let found = hall.found(&almanac, 0);
    let family = of(&found, About::Family);
    assert!(family.lines.len() == 2, "half of all: {:?}", family.lines);
    let Card::Tree {
        pair, below, dead, ..
    } = &family.card
    else {
        panic!("{:?}", family.card)
    };
    assert_eq!((pair.len(), below.len()), (2, 2));
    assert!(dead.is_empty(), "all of them live");
    assert!(
        below.iter().any(|child| child.2 == 1),
        "one has a child itself"
    );
    let next = hall.found(&almanac, 1);
    assert_eq!(of(&next, About::Family).lines.len(), 1, "not the largest");
    // One that steals again and again, in debt.
    hall.at(9000);
    for when in [100, 2000, 4000] {
        hall.note(0, 20, 1, when);
        hall.note(0, 21, 1, when + 50);
        let court = hall.found(&almanac, 0);
        let lines = of(&court, About::Court).lines.len();
        assert_eq!(lines > 1, when > 100, "again and again, from three on");
    }
    hall.set(0, "Account", &[("balance", (-40_i32).cast_unsigned())]);
    let found = hall.found(&almanac, 0);
    let court = of(&found, About::Court);
    assert!(court.lines[1].contains("6 times"), "{:?}", court.lines);
    assert!(court.lines.len() == 3, "and why: {:?}", court.lines);
    let Card::List { rows, .. } = &court.card else {
        panic!("{:?}", court.card)
    };
    assert_eq!(rows.len(), 6);
    assert!(rows[0].0.contains("minutes ago"));
    // A parent that died is in the family yet, and told to be dead (D-680).
    hall.set(1, "Dead", &[]);
    let found = hall.found(&almanac, 0);
    let Card::Tree { dead, .. } = &of(&found, About::Family).card else {
        panic!("{found:?}")
    };
    assert_eq!(dead[..], [hall.slot(1)]);
}

#[test]
fn how_a_thing_is_spread_is_shown_unless_all_are_alike() {
    let mut hall = Hall::new();
    let almanac = Almanac::default();
    for who in 0..6 {
        hall.set(who, "Mood", &[("level", 700)]);
        hall.set(who, "Account", &[("balance", 0)]);
        hall.set(who, "Role", &[("held", 1)]);
    }
    let shares = |found: &[Insight]| {
        let of = found.iter().filter_map(|it| match it.about {
            About::Share(at) => Some(at),
            _ => None,
        });
        of.collect::<Vec<usize>>()
    };
    let alike = shares(&hall.found(&almanac, 0));
    assert!(
        !alike.contains(&0) && !alike.contains(&2) && !alike.contains(&3),
        "{alike:?}"
    );
    for who in 0..6 {
        let far = 10 * i32::try_from(who).unwrap() - 30;
        hall.set(who, "Account", &[("balance", far.cast_unsigned())]);
    }
    hall.set(0, "Mood", &[("level", (-900_i32).cast_unsigned())]);
    hall.set(0, "Role", &[("held", 0b110)]);
    let found = hall.found(&almanac, 1);
    let ranks = of(&found, About::Share(2));
    let Card::Bars { bars, .. } = &ranks.card else {
        panic!("{:?}", ranks.card)
    };
    assert_eq!((bars.len(), bars[0].1, bars[5].1), (6, 20, -30));
    assert_eq!(ranks.who, hall.dwarves[5], "the richest is shown");
    assert!(shares(&found).contains(&0) && shares(&found).contains(&3));
    // With nobody to tell of, nothing is.
    let mut none = hall.assets.clone();
    none.appearance
        .inspect
        .as_mut()
        .unwrap()
        .broadcast
        .as_mut()
        .unwrap()
        .people = None;
    hall.assets = none;
    assert!(hall.found(&almanac, 0).is_empty());
    let mut almanac = almanac;
    almanac.count(&hall.eyes());
    assert!(hall.found(&almanac, 0).is_empty());
}

/// Lets the channel go on for `seconds` over `hall`: each shot's title, what it
/// is of, its words, and whether it has a picture.
fn aired(hall: &Hall, director: &mut Director, seconds: u32) -> Vec<(Event, String, Option<Card>)> {
    let eyes = hall.eyes();
    let mut shots: Vec<(Event, String, Option<Card>)> = Vec::new();
    for _ in 0..seconds * 30 {
        director.step(&eyes, 1.0 / 30.0, (640.0, 360.0), &|_| None);
        let Some(shot) = director.shot() else {
            continue;
        };
        if shots.last().is_none_or(|last| last.0 != shot.event) {
            shots.push((shot.event, shot.lines.join(" "), shot.card.clone()));
        }
    }
    shots
}

#[test]
fn the_channel_tells_why_and_what_was_before_and_shows_what_it_works_out() {
    let mut hall = Hall::new();
    let gone = Entity::new(1_000_000, 0);
    for who in 0..6 {
        hall.set(who, "Mood", &[("level", (-600_i32).cast_unsigned())]);
        hall.set(who, "Role", &[("held", 1)]);
        hall.set(who, "Rest", &[("amount", 10), ("most", 3000)]);
    }
    // Whatever a dwarf is at is something to show here.
    let cast = hall.assets.appearance.inspect.as_mut().unwrap();
    let cast = cast.broadcast.as_mut().unwrap();
    // In whatever order they stand, what one does is found.
    cast.shares.reverse();
    cast.scenes.truncate(1);
    let scene = &mut cast.scenes[0];
    scene.when = ("Mind".into(), "task".into(), (0..60).collect());
    scene.tone = antwika_render_wgpu::appearance::Tone::Plain;
    scene.weight = 10;
    scene.say = vec!["{who} is about.".into()];
    // At odds with two, the one more than the other; and a tie of one that is
    // gone, and one to one that is, which nothing is said of.
    hall.feels(0, 1, -600);
    hall.feels(0, 2, -300);
    let (lone, whom) = (hall.slot(3), hall.slot(1));
    let warmth = ("warmth", 900);
    hall.add("Regard", &[("who", gone.slot), ("whom", whom), warmth]);
    hall.add("Regard", &[("who", lone), ("whom", gone.slot), warmth]);
    hall.set(3, "Mood", &[("level", 900)]);
    // One that is neither glad nor sorry, and has no role.
    hall.set(4, "Mood", &[("level", 100)]);
    hall.set(4, "Role", &[("held", 0)]);
    hall.at(9000);
    let camera = antwika_render_wgpu::camera::Camera {
        center: (2.0, 2.0),
        zoom: 30.0,
    };
    let stories = &hall.eyes().cast.stories;
    let story = |what: u32, one: usize, when: u64| Event {
        of: Of::Story(stories.iter().position(|it| it.what == what).unwrap()),
        who: hall.dwarves[one],
        other: hall.dwarves[1],
        when,
        amount: 1,
        at: (8.0, 5.0),
        level: 0,
    };
    let mut director = Director::new(&hall.eyes(), camera, 0);
    let (stole, befriended) = (story(20, 0, 8900), story(18, 0, 8990));
    // A theft of one with no role, too; and, after all, friends.
    director.hear(&hall.eyes(), &[stole, story(20, 4, 8980), befriended]);
    let shots = aired(&hall, &mut director, 900);
    // The theft, with what moved it to it, and the thief's own card.
    let (_, told, card) = shots
        .iter()
        .find(|it| (it.0.of, it.0.who) == (stole.of, stole.who))
        .unwrap();
    assert!(told.contains(" and "), "{told}");
    let Some(Card::Profile {
        role, fares, lines, ..
    }) = card
    else {
        panic!("{shots:?}")
    };
    assert_eq!((role.as_str(), *fares), ("miner", -600));
    assert!(
        lines.iter().filter(|(good, _)| !good).count() >= 2,
        "{lines:?}"
    );
    let words = |event: &Event| {
        let told = shots.iter().filter(|it| it.0.of == event.of);
        told.map(|it| it.1.as_str()).collect::<Vec<_>>().join(" ")
    };
    assert!(words(&befriended).contains("stole from"), "{shots:?}");
    // Why whom it goes on to is as it is: the sorry and the glad.
    let analysis = &hall.eyes().cast.analysis;
    let starts = |lines: &[String]| {
        let firsts = lines.iter().map(|line| line.split('{').next().unwrap());
        let firsts: Vec<&str> = firsts.collect();
        shots
            .iter()
            .filter(|it| it.0.of == Of::Insight(About::One))
            .any(|it| firsts.iter().any(|first| it.1.contains(first)))
    };
    assert!(
        starts(&analysis.sorry) && starts(&analysis.glad),
        "{shots:?}"
    );
    // What it works out, each with its picture, and not the same twice running.
    let insights: Vec<_> = shots
        .iter()
        .filter(|it| matches!(it.0.of, Of::Insight(about) if about != About::One))
        .collect();
    assert!(insights.len() >= 2, "{shots:?}");
    assert!(insights.iter().all(|it| it.2.is_some()));
    assert!(
        insights.windows(2).all(|two| two[0].0.of != two[1].0.of),
        "{insights:?}"
    );
}

impl Hall {
    /// A thing of the kind called `kind`, `count` of it, hung `how` from `to`.
    fn thing(&mut self, kind: &str, count: u32, to: Entity, how: u32) -> Entity {
        let inspect = self.assets.appearance.inspect.as_ref().unwrap();
        let names = inspect.names.iter().find(|it| it.component == "Stack");
        let number = names
            .unwrap()
            .values
            .iter()
            .position(|it| it == kind)
            .unwrap();
        let stack = [("kind", number as u32), ("count", count)];
        let mut parts = vec![
            self.words("Stack", None, &stack),
            self.words("Attached", None, &[("to", to.slot), ("how", how)]),
            self.words("Tile", None, &[("x", 3), ("y", 4)]),
        ];
        parts.sort_by_key(|part| part.0);
        let before: Vec<u32> = self.slots("Stack");
        self.world.apply(vec![Command::Spawn(parts)]);
        let new = self
            .slots("Stack")
            .into_iter()
            .find(|it| !before.contains(it));
        self.world.entities().entity_at(new.unwrap()).unwrap()
    }

    fn slots(&self, component: &str) -> Vec<u32> {
        let id = self.world.component_id(component).unwrap();
        self.world.set(id).unwrap().slots().to_vec()
    }

    /// `component` on the entity `on` with `fields` so.
    fn put(&mut self, on: Entity, component: &str, fields: &[(&str, u32)]) {
        let (component, value) = self.words(component, Some(on), fields);
        self.world.apply(vec![Command::Insert {
            entity: on,
            component,
            value,
        }]);
    }

    /// The hand of `who` whose scene entity comes first: it hangs from the
    /// chest or an arm, not from the dwarf itself.
    fn hand(&self, who: usize) -> Entity {
        let id = self.world.component_id("Attached").unwrap();
        let set = self.world.set(id).unwrap();
        let root = |slot: u32| {
            let from = |slot: &u32| set.get(*slot).filter(|it| it[2] == 1).map(|it| it[0]);
            std::iter::successors(Some(slot), from).last().unwrap()
        };
        let mut hands = self.slots("Hand").into_iter();
        let slot = hands.find(|&hand| root(hand) == self.slot(who)).unwrap();
        self.world.entities().entity_at(slot).unwrap()
    }

    fn reports(&self, almanac: &Almanac, lot: usize) -> Vec<Insight> {
        almanac.reports(&self.eyes(), &|_, _| None, lot)
    }
}

#[test]
fn what_the_colony_has_where_it_is_and_what_became_of_it_is_reported() {
    let mut hall = Hall::new();
    let mut almanac = Almanac::default();
    hall.at(100);
    almanac.count(&hall.eyes());
    let none = Entity::NONE;
    let found = hall.reports(&almanac, 0);
    let stores = of(&found, About::Stores);
    assert!(stores.studio && matches!(stores.card, Card::Shelves { .. }));
    // Some minutes on there is more of one thing, and none of another.
    let logs = hall.thing("log", 5, none, 0);
    hall.at(400);
    almanac.count(&hall.eyes());
    hall.world.apply(vec![Command::Despawn(logs)]);
    hall.thing("plank", 30, none, 0);
    hall.at(700);
    almanac.count(&hall.eyes());
    let mut almanac_since = Almanac::default();
    hall.at(100);
    almanac_since.count(&hall.eyes());
    hall.at(4000);
    hall.thing("mushroom", 40, none, 0);
    let stores = of(&hall.reports(&almanac_since, 3), About::Stores).clone();
    let moved = stores.more.iter().find_map(|(_, card)| match card {
        Card::Moves { moves, .. } => Some(moves.clone()),
        _ => None,
    });
    assert!(moved.is_none(), "no count since: {moved:?}");
    almanac_since.count(&hall.eyes());
    let stores = of(&hall.reports(&almanac_since, 3), About::Stores).clone();
    let moved = stores.more.iter().find_map(|(_, card)| match card {
        Card::Moves { moves, .. } => Some(moves.clone()),
        _ => None,
    });
    let moved = moved.unwrap();
    assert_eq!((moved[0].1.as_str(), moved[0].2), ("mushroom", 40));
    assert!(all(&stores).contains("40") || all(&stores).contains("mushroom"));
    // Most of it lies about, and there is a stockpile to put it on.
    hall.add("Mark", &[("kind", 3)]);
    let slot = *hall.slots("Mark").last().unwrap();
    let pile = hall.world.entities().entity_at(slot).unwrap();
    hall.put(pile, "Tile", &[("x", 3), ("y", 4), ("z", 0)]);
    let whole = |hall: &Hall| {
        let found = hall.reports(&almanac_since, 0);
        let more = of(&found, About::Stores).more.clone();
        more.into_iter().find_map(|(_, card)| match card {
            Card::Whole { parts, .. } => Some(parts),
            _ => None,
        })
    };
    let parts = whole(&hall).unwrap();
    let count = |parts: &[(String, i64)], name: &str| {
        parts
            .iter()
            .find(|part| part.0 == name)
            .map_or(0, |part| part.1)
    };
    assert_eq!(count(&parts, "on the stockpiles"), 70, "{parts:?}");
    hall.put(pile, "Tile", &[("x", 9), ("y", 9), ("z", 0)]);
    let parts = whole(&hall).unwrap();
    assert_eq!(count(&parts, "lying about"), 70, "{parts:?}");
    // In a shop's store, what is in it; and most of all lying about, it says so.
    hall.add("Workshop", &[("number", 2)]);
    let bench = *hall.slots("Workshop").last().unwrap();
    let bench = hall.world.entities().entity_at(bench).unwrap();
    hall.thing("log", 9, bench, 3);
    hall.thing("plank", 400, none, 0);
    let parts = whole(&hall).unwrap();
    assert_eq!(count(&parts, "in the workshops"), 9, "{parts:?}");
    let told = |hall: &Hall| all(of(&hall.reports(&almanac_since, 0), About::Stores));
    let about = |told: &str| told.contains("What a mess") || told.contains("Trip hazard");
    assert!(about(&told(&hall)), "{}", told(&hall));
    hall.put(pile, "Tile", &[("x", 3), ("y", 4), ("z", 0)]);
    assert!(!about(&told(&hall)), "{}", told(&hall));
}

#[test]
fn what_one_carries_and_how_it_fares_is_told_of_it() {
    let mut hall = Hall::new();
    let almanac = Almanac::default();
    let past = |_, _| None;
    let one = hall.dwarves[0];
    let told = |hall: &Hall, lot: usize| almanac.insights_of(&hall.eyes(), &past, lot, one);
    // Its pack with some things in it, and a cut hand.
    let pack = hall.thing("bark pack", 1, one, 4);
    hall.put(pack, "Container", &[("capacity", 8000)]);
    // And all that wears worn through.
    for slot in hall.slots("Stack") {
        let thing = hall.world.entities().entity_at(slot).unwrap();
        hall.put(thing, "Wear", &[("used", 1_000_000)]);
    }
    hall.thing("log", 3, pack, 3);
    let hand = hall.hand(0);
    hall.thing("plank", 2, hand, 2);
    hall.put(hand, "Health", &[("amount", 30), ("most", 100)]);
    hall.put(hand, "Wound", &[("kind", 2)]);
    hall.set(0, "Water", &[("amount", 10), ("most", 100)]);
    for lot in 0..4 {
        let found = told(&hall, lot);
        let kit = all(of(&found, About::Kit));
        assert!(
            kit.contains("3 logs") && kit.to_lowercase().contains("all "),
            "{kit}"
        );
        let body = of(&found, About::Body);
        assert!(
            all(body).to_lowercase().contains("a cut")
                && all(body).to_lowercase().contains("only a little"),
            "{body:?}"
        );
        let Card::Body { needs, parts, .. } = &body.card else {
            panic!("{body:?}")
        };
        assert!(needs.iter().any(|need| need == &("water".to_string(), 10)));
        assert_eq!((parts[0].1, parts[0].2.as_str()), (30, "cut"));
    }
    // Only sore, and then well.
    hall.put(hand, "Wound", &[("kind", 0)]);
    assert!(!all(of(&told(&hall, 0), About::Body)).contains("a cut"));
    hall.put(hand, "Health", &[("amount", 100)]);
    let well = told(&hall, 0);
    let Card::Body { parts, .. } = &of(&well, About::Body).card else {
        panic!("a body")
    };
    assert!(parts.is_empty(), "{parts:?}");
    // The dead carry nothing worth telling.
    hall.set(0, "Dead", &[]);
    assert!(told(&hall, 0).iter().all(|it| it.about != About::Kit));
}

#[test]
fn all_that_came_between_two_is_told_with_what_is_to_come() {
    let mut hall = Hall::new();
    let almanac = Almanac::default();
    let one = hall.dwarves[0];
    let tie = |hall: &mut Hall, who: usize, whom: usize, warmth: i32, more: &[(&str, u32)]| {
        let (who, whom) = (hall.slot(who), hall.slot(whom));
        let mut fields = vec![
            ("who", who),
            ("whom", whom),
            ("warmth", warmth.cast_unsigned()),
            ("through", u32::MAX),
        ];
        fields.extend(more);
        hall.add("Regard", &fields);
    };
    let friend = hall.slot(2);
    // Friends once; then rows, a friend's side taken; two against one, and one
    // against the other; and they have a child.
    let more = [("best", 300), ("bad", 4), ("good", 1), ("through", friend)];
    tie(&mut hall, 0, 1, -700, &more);
    tie(&mut hall, 1, 0, 200, &[]);
    tie(&mut hall, 3, 1, -300, &[]);
    tie(&mut hall, 4, 0, -300, &[]);
    for parent in [0, 1] {
        let (parent, child) = (hall.slot(parent), hall.slot(5));
        hall.add("Kin", &[("parent", parent), ("child", child)]);
    }
    hall.at(9000);
    hall.note(0, 17, 1, 100);
    hall.note(1, 18, 0, 50);
    let past = |_, _| Some(("they had a row".to_string(), "a minute ago".to_string()));
    let thread = |hall: &Hall, lot: usize| {
        let found = almanac.insights_of(&hall.eyes(), &past, lot, one);
        of(&found, About::Thread).clone()
    };
    let cold = thread(&hall, 0);
    assert_eq!(cold.lines.len(), 10, "every layer: {:?}", cold.lines);
    let names = ["Dorna", "Brakk"].map(|name| all(&cold).contains(name));
    assert_eq!(names, [true, true]);
    assert!(
        cold.lines[0].contains("can hardly stand"),
        "{:?}",
        cold.lines
    );
    let Card::Thread { rows, warmth, .. } = &cold.card else {
        panic!("{cold:?}")
    };
    assert_eq!(*warmth, (-700, 200));
    assert_eq!(
        rows.iter().map(|row| row.2).collect::<Vec<_>>(),
        [true, false]
    );
    // Over the colony it is told beside it; and away from it by itself.
    assert!(!cold.studio);
    let found = hall.reports(&almanac, 0);
    assert!(of(&found, About::Thread).studio);
    // A small grudge, of one row, may pass: another end to the tale.
    let mut hall = Hall::new();
    tie(&mut hall, 0, 1, -200, &[("bad", 1)]);
    let small = thread(&hall, 0);
    assert_ne!(small.lines.last(), cold.lines.last());
    assert!(small.lines.last().unwrap().contains("calm days") || all(&small).contains("may pass"));
    // The warm, young and old, and one that does not know of it.
    let mut hall = Hall::new();
    tie(
        &mut hall,
        0,
        1,
        300,
        &[("worst", (-500_i32).cast_unsigned())],
    );
    let young = thread(&hall, 0);
    tie(&mut hall, 0, 2, 900, &[("good", 2)]);
    tie(&mut hall, 2, 0, 900, &[]);
    let dear = thread(&hall, 0);
    assert!(
        young.lines.len() > 3 && dear.lines.len() == 4,
        "{young:?} {dear:?}"
    );
    assert_ne!(young.lines.last(), dear.lines.last());
}

#[test]
fn what_is_new_is_told_with_what_it_is_made_of_and_what_comes_of_it() {
    let mut hall = Hall::new();
    let mut almanac = Almanac::default();
    hall.at(100);
    almanac.count(&hall.eyes());
    // Nothing is new yet: of a trade they have, if they have one.
    let shop = |hall: &mut Hall, number: u32| {
        hall.add("Workshop", &[("number", number)]);
    };
    for number in 0..27 {
        if hall
            .reports(&almanac, 0)
            .iter()
            .any(|it| it.about == About::Works)
        {
            break;
        }
        shop(&mut hall, number);
    }
    let old = of(&hall.reports(&almanac, 0), About::Works).clone();
    let Card::Path { middle, .. } = &old.card else {
        panic!("{old:?}")
    };
    assert!(middle.known && old.title == "What they can make");
    // A thing never made before, and what else is new with it.
    hall.thing("stone blocks", 1, Entity::NONE, 0);
    hall.thing("stool", 1, Entity::NONE, 0);
    hall.at(400);
    almanac.count(&hall.eyes());
    let new = of(&hall.reports(&almanac, 0), About::Works).clone();
    assert_eq!(new.title, "Something new", "{new:?}");
    let Card::Path {
        takes,
        middle,
        gives,
        done,
        ..
    } = &new.card
    else {
        panic!("{new:?}")
    };
    assert!(middle.known && !takes.is_empty() && done.0 >= 2 && done.1 >= 2);
    assert!(gives.len() <= 4);
    assert!(all(&new).to_lowercase().contains(&middle.name), "{new:?}");
    // And a place to make things in, sooner than any thing.
    let had = hall.slots("Workshop").len();
    shop(&mut hall, 3);
    assert!(hall.slots("Workshop").len() > had);
    hall.at(700);
    almanac.count(&hall.eyes());
    let new = of(&hall.reports(&almanac, 0), About::Works).clone();
    let Card::Path { middle, gives, .. } = &new.card else {
        panic!("{new:?}")
    };
    assert!(middle.name == "hearth" && gives.len() <= 4, "{new:?}");
    // What comes next is one there never was.
    let (_, next) = new.more.last().unwrap();
    let Card::Path { middle, .. } = next else {
        panic!("{next:?}")
    };
    assert!(!middle.known);
    // In time, it is no news.
    hall.at(90_000);
    almanac.count(&hall.eyes());
    let later = of(&hall.reports(&almanac, 0), About::Works).clone();
    assert_eq!(later.title, "What they can make");
}

#[test]
fn how_the_colony_is_governed_is_told_with_who_would_win() {
    let mut hall = Hall::new();
    let mut almanac = Almanac::default();
    let polity = hall.slots("Polity").first().copied();
    let polity = polity.unwrap_or_else(|| {
        hall.add("Polity", &[]);
        hall.slots("Polity")[0]
    });
    let polity = hall.world.entities().entity_at(polity).unwrap();
    let (one, two) = (hall.slot(0), hall.slot(1));
    let laws = [("tax", 100), ("treasurer", one), ("judge", two)];
    hall.put(polity, "Polity", &laws);
    hall.at(100);
    almanac.count(&hall.eyes());
    // Nobody likes anybody: no poll, only who holds what.
    let told = of(&hall.reports(&almanac, 0), About::Polity).clone();
    assert!(told.studio && told.more.is_empty(), "{told:?}");
    let Card::Laws { offices, laws, .. } = &told.card else {
        panic!("{told:?}")
    };
    assert_eq!((offices[0].1, offices[1].1), (one, two));
    assert_eq!((laws[0].1.as_str(), laws[0].2), ("10%", 0));
    // The tax goes up; and most come to like another than who holds the office.
    hall.put(polity, "Polity", &[("tax", 300)]);
    for who in [0, 1, 3] {
        hall.feels(who, 2, 500);
    }
    hall.feels(4, 0, 400);
    hall.feels(5, 0, 300);
    let told = of(&hall.reports(&almanac, 0), About::Polity).clone();
    let Card::Laws { laws, .. } = &told.card else {
        panic!("{told:?}")
    };
    assert_eq!((laws[0].1.as_str(), laws[0].2), ("30%", 200));
    assert!(all(&told).contains("10%"), "{told:?}");
    let Card::Vote { runs, holder, .. } = &told.more[0].1 else {
        panic!("{told:?}")
    };
    assert_eq!((runs[0].0, runs[0].2.len()), (hall.slot(2), 3));
    assert_eq!((runs[1].0, *holder), (one, Some(one)));
    // And down, the holder safe, and none too young has a vote.
    hall.put(
        polity,
        "Polity",
        &[("tax", 50), ("treasurer", hall.slot(2))],
    );
    hall.set(3, "Youth", &[("until", 90_000)]);
    let told = of(&hall.reports(&almanac, 1), About::Polity).clone();
    let Card::Vote { runs, .. } = &told.more[0].1 else {
        panic!("{told:?}")
    };
    assert_eq!(runs[0].2.len(), 2);
    // With nobody in an office, one of the people stands for them.
    hall.put(
        polity,
        "Polity",
        &[("treasurer", u32::MAX), ("judge", u32::MAX)],
    );
    assert!(all(of(&hall.reports(&almanac, 0), About::Polity)).contains("nobody"));
    // Without a report to go by, there is none.
    let inspect = hall.assets.appearance.inspect.as_mut().unwrap();
    inspect.broadcast.as_mut().unwrap().report = None;
    assert!(hall.reports(&almanac, 0).is_empty());
    let past = |_, _| None;
    let one = hall.dwarves[0];
    let own = almanac.insights_of(&hall.eyes(), &past, 0, one);
    assert!(own.iter().all(|it| it.about != About::Kit));
}

#[test]
fn a_colony_with_all_there_is_to_make_tells_what_it_lacks_and_what_is_made() {
    // The colony as it begins, with all its trades to learn.
    let mut hall = Hall::of(&Camp);
    let inspect = hall.assets.appearance.inspect.as_ref().unwrap();
    let names = inspect.names.iter().find(|it| it.component == "Stack");
    let names = names.unwrap().values.clone();
    let mut almanac = Almanac::default();
    hall.at(100);
    almanac.count(&hall.eyes());
    // With a mason's bench, a kiln wants stone; some shops lack parts.
    let mut shown = std::collections::BTreeSet::new();
    let mut lacks = false;
    for shop in [6, 2, 12, 8, 7, 1, 0] {
        hall.add("Workshop", &[("number", shop)]);
        for lot in 0..12 {
            let works = of(&hall.reports(&almanac, lot), About::Works).clone();
            let next = works.more.last().map(|(_, card)| card.clone());
            if let Some(Card::Path { middle, takes, .. }) = next {
                lacks |= takes.iter().any(|step| !step.known);
                shown.insert(middle.name);
            }
        }
    }
    assert!(lacks && shown.len() > 3, "{shown:?}");
    // All there are built, there is none to come.
    for shop in 0..60 {
        hall.add("Workshop", &[("number", shop)]);
    }
    let works = of(&hall.reports(&almanac, 0), About::Works).clone();
    assert!(works.more.is_empty(), "{works:?}");
    // One at a bench, half done: what it makes, of what, what for, and how many
    // there are; the director uses each line in its turn.
    let (id, set) = {
        let id = hall.world.component_id("Recipe").unwrap();
        (id, hall.world.set(id).unwrap())
    };
    let schema = &hall.world.schemas()[id as usize];
    let at = |words: &[u32], field: &str| words[schema.field(field).unwrap().0 as usize];
    let plank = names.iter().position(|name| name == "plank").unwrap() as u32;
    let recipe = set.slots().iter().map(|&slot| set.get(slot).unwrap());
    let recipe = recipe.filter(|it| at(it, "makes") == plank && at(it, "apart") == 0);
    let number = recipe.map(|it| at(it, "number")).next().unwrap();
    for who in 0..hall.dwarves.len() {
        let doing = [
            ("task", if who == 0 { 6 } else { 90 }),
            ("working", 1),
            ("make", number),
        ];
        hall.set(who, "Mind", &doing);
        hall.set(
            who,
            "Crafting",
            &[("progress", 50), ("needs", 100), ("what", number)],
        );
    }
    let camera = antwika_render_wgpu::camera::Camera {
        center: (2.0, 2.0),
        zoom: 30.0,
    };
    let mut director = Director::new(&hall.eyes(), camera, 0);
    // The world stands still, so that it is the same again and again: all that
    // is said of it.
    let told = |hall: &Hall, director: &mut Director, seconds: u32| {
        let eyes = hall.eyes();
        let mut said = std::collections::BTreeSet::new();
        for _ in 0..seconds * 10 {
            director.step(&eyes, 0.1, (640.0, 360.0), &|_| None);
            said.insert(director.shot().unwrap().line().0.to_string());
        }
        said.into_iter().collect::<Vec<_>>().join(" ")
    };
    let all = told(&hall, &mut director, 900);
    assert!(
        all.to_lowercase().contains("a plank") && all.to_lowercase().contains("about half done"),
        "{all}"
    );
    assert!(all.contains("not one plank"), "{all}");
    hall.thing("plank", 4, Entity::NONE, 0);
    // Hurt meanwhile, it is told of too.
    let hand = hall.hand(0);
    hall.put(hand, "Wound", &[("kind", 2)]);
    let more = told(&hall, &mut director, 1500);
    assert!(more.contains("a cut on the"), "{more}");
    assert!(more.contains("only 4 planks"), "{more}");
}

#[test]
fn a_new_workshop_is_told_of_as_soon_as_a_part_is_over() {
    let mut hall = Hall::of(&Camp);
    let camera = antwika_render_wgpu::camera::Camera {
        center: (2.0, 2.0),
        zoom: 30.0,
    };
    hall.at(100);
    let mut director = Director::new(&hall.eyes(), camera, 0);
    director.almanac.count(&hall.eyes());
    hall.add("Workshop", &[("number", 8)]);
    hall.at(400);
    director.almanac.count(&hall.eyes());
    let stories = &hall.eyes().cast.stories;
    let built = stories.iter().position(|it| it.what == 14).unwrap();
    let built = Event {
        of: Of::Story(built),
        who: hall.dwarves[0],
        other: Entity::NONE,
        when: 390,
        amount: 8,
        at: (3.0, 3.0),
        level: 0,
    };
    // One that has a history with another, for the report of the two.
    director.hear(&hall.eyes(), &[built]);
    let shots = aired(&hall, &mut director, 240);
    let works = shots.iter().find(|it| it.0.of == Of::Insight(About::Works));
    let (_, told, card) = works.unwrap();
    assert!(told.contains("kiln"), "{told}");
    assert!(matches!(card, Some(Card::Path { .. })));
    // Without the story, it is news all the same.
    let mut director = Director::new(&hall.eyes(), camera, 0);
    hall.at(100);
    let mut almanac = Almanac::default();
    almanac.count(&hall.eyes());
    hall.add("Workshop", &[("number", 7)]);
    hall.at(400);
    almanac.count(&hall.eyes());
    director.almanac = almanac;
    hall.feels(0, 1, 800);
    let shots = aired(&hall, &mut director, 400);
    assert!(shots.iter().any(|it| it.1.contains("smelter")), "{shots:?}");
}

impl Hall {
    fn of_one(&self, who: usize, lot: usize) -> Vec<Insight> {
        let almanac = Almanac::default();
        almanac.insights_of(&self.eyes(), &|_, _| None, lot, self.dwarves[who])
    }

    /// Something with `component` with `fields` so, on the tile `at`.
    fn stands(&mut self, component: &str, fields: &[(&str, u32)], at: (u32, u32, u32)) -> u32 {
        let (x, y, z) = at;
        let mut parts = vec![
            self.words(component, None, fields),
            self.words("Tile", None, &[("x", x), ("y", y), ("z", z)]),
            self.words("Position", None, &[("x", x), ("y", y), ("z", z)]),
        ];
        parts.sort_by_key(|part| part.0);
        let before = self.slots(component);
        self.world.apply(vec![Command::Spawn(parts)]);
        let new = self.slots(component).into_iter();
        let mut new = new.filter(|it| !before.contains(it));
        new.next().unwrap()
    }
}

#[test]
fn what_one_owns_is_counted_and_whether_that_is_much() {
    // D-563: cut gems of its own, and a room.
    let mut hall = Hall::new();
    let owner = [("by", hall.slot(2))];
    let gems = hall.thing("cut quartz", 5, Entity::NONE, 0);
    hall.put(gems, "Owner", &owner);
    let found = hall.of_one(2, 0);
    let estate = of(&found, About::Estate);
    let told = all(estate);
    // Its ten coins are worth ten, beside its gems.
    let worth = |card: &Card| match card {
        Card::Estate { total, .. } => *total,
        _ => 0,
    };
    assert!(worth(&estate.card) >= 50, "{:?}", estate.card);
    assert!(
        told.contains("Not one room") || told.contains("No door"),
        "{told}"
    );
    let door = hall.stands("Door", &[], (9, 9, 0));
    let door = hall.world.entities().entity_at(door).unwrap();
    hall.put(door, "Owner", &owner);
    hall.add("Room", &[("door", door.slot), ("worth", 40)]);
    let found = hall.of_one(2, 1);
    let estate = of(&found, About::Estate);
    let Card::Estate {
        rank, total, rows, ..
    } = &estate.card
    else {
        panic!("{:?}", estate.card);
    };
    assert_eq!(*rank, (0, 6));
    assert_eq!((rows[0].1.as_str(), rows[0].2), ("one room", 40));
    assert!(rows[1].1.contains("cut quartz") && *total > 40);
    let told = all(estate);
    assert!(told.contains("cut quartz"), "{told}");
    assert!(matches!(estate.more[0].1, Card::Focus { .. }));
    // Beside that, the rest are poor.
    let last = (0..6).map(|who| hall.of_one(who, 0));
    let standings = last.map(|found| match &of(&found, About::Estate).card {
        Card::Estate { rank, standing, .. } => (rank.0, standing.clone()),
        card => panic!("{card:?}"),
    });
    let mut standings: Vec<(usize, String)> = standings.collect();
    standings.sort();
    assert!(["One of the rich", "Well off"].contains(&standings[0].1.as_str()));
    assert!(["One of the poor", "Hard up"].contains(&standings[5].1.as_str()));
}

#[test]
fn a_channel_told_to_look_no_deeper_does_not_and_says_what_a_tool_is_for() {
    let mut hall = Hall::new();
    hall.at(4000);
    // A room nobody owns is nobody's.
    let door = hall.stands("Door", &[], (9, 9, 0));
    hall.add("Room", &[("door", door), ("worth", 40)]);
    assert!(hall.of_one(1, 0).iter().any(|it| it.about == About::Estate));
    // The kind of the pick made a tool of the first workshop.
    let kinds = hall.slots("Kind");
    let kind = hall.world.entities().entity_at(kinds[1]).unwrap();
    hall.put(kind, "Tool", &[("workshop", 1), ("speed", 200)]);
    let hand = hall.hand(4);
    hall.thing("purse", 1, hand, 2);
    let mut told = String::new();
    for lot in 0..8 {
        let found = hall.of_one(4, lot);
        told.push_str(&format!("{:?}", of(&found, About::Kit)));
    }
    assert!(told.contains("goes faster"), "{told}");
    let mut plain = hall;
    let inspect = plain.assets.appearance.inspect.as_mut().unwrap();
    let cast = inspect.broadcast.as_mut().unwrap();
    cast.deeper = None;
    let deep = [
        About::Estate,
        About::Fight,
        About::Choice,
        About::Inside,
        About::Map,
        About::Trivia,
    ];
    let almanac = Almanac::default();
    let mut found = plain.reports(&almanac, 1);
    found.extend(plain.found(&almanac, 1));
    found.extend(plain.of_one(0, 1));
    assert!(found.len() > 4 && found.iter().all(|it| !deep.contains(&it.about)));
    let mut director = Director::new(&plain.eyes(), camera(), 0);
    let all = shown(&plain, &mut director, 400);
    assert!(all.iter().all(|it| !it.1.contains("stop")), "{all:?}");
}

#[test]
fn a_fight_that_is_over_is_told_blow_by_blow() {
    let mut hall = Hall::new();
    let fight = |hall: &Hall| {
        let found = hall.reports(&Almanac::default(), 0);
        found.into_iter().find(|it| it.about == About::Fight)
    };
    let (one, other) = (hall.slot(0), hall.slot(1));
    let on = |side: u32, foe: u32| {
        let fight = [("fight", 7), ("side", side), ("over", 17), ("began", 100)];
        [&fight[..], &[("foe", foe)]].concat()
    };
    hall.at(400);
    hall.set(0, "Fighter", &on(1, other));
    hall.set(1, "Fighter", &on(2, one));
    assert!(fight(&hall).is_none(), "not over yet");
    let over = |hall: &mut Hall, own: usize, side: u32, came: [u32; 3]| {
        let [ended, struck, harm] = came;
        let mut words = on(side, 0);
        words.extend([("ended", ended), ("struck", struck), ("harm", harm)]);
        hall.set(own, "Fighter", &words);
    };
    over(&mut hall, 0, 1, [250, 5, 40]);
    over(&mut hall, 1, 2, [250, 3, 12]);
    let hand = hall.hand(1);
    hall.put(hand, "Wound", &[("kind", 3), ("left", 900)]);
    let told = fight(&hall).unwrap();
    let shown = pages(&told);
    let Card::Fight { struck, harm, .. } = shown[0] else {
        panic!("{:?}", told.card);
    };
    assert_eq!((*struck, *harm), ([5, 3], [40, 12]));
    // Then the wounds, and how it ended, with nobody by.
    let Card::List { rows, .. } = shown[1] else {
        panic!("{shown:?}");
    };
    assert!(
        rows.len() == 1 && rows[0].1.starts_with("deep cut: "),
        "{rows:?}"
    );
    assert_eq!(shown.len(), 3);
    let words = all(&told);
    assert!(
        words.to_lowercase().contains("a quarrel") && words.contains("10 seconds"),
        "{words}"
    );
    assert!(
        words.contains("Nobody saw") || words.contains("No one else"),
        "{words}"
    );
    // One of them did not live through it.
    hall.set(1, "Dead", &[]);
    let words = all(&fight(&hall).unwrap());
    assert!(
        words.contains("not getting up") || words.contains("Dead"),
        "{words}"
    );
    // Nor is it news for long; and a draw is one.
    hall.at(250 + 15 * 300);
    assert!(fight(&hall).is_none());
    over(&mut hall, 0, 1, [4700, 5, 9]);
    over(&mut hall, 1, 2, [4700, 3, 9]);
    let words = all(&fight(&hall).unwrap());
    assert!(
        words.contains("Nobody won") || words.contains("A draw"),
        "{words}"
    );
    // With a friend beside one, all are told of, by their sides, and their blows
    // together (D-687).
    over(&mut hall, 2, 2, [4700, 6, 30]);
    let told = fight(&hall).unwrap();
    let Card::Sides { sides, .. } = &told.card else {
        panic!("{:?}", told.card);
    };
    assert_eq!((sides[0].len(), sides[1].len()), (1, 2));
    let Card::Fight { struck, pair, .. } = pages(&told)[1] else {
        panic!("{told:?}");
    };
    assert_eq!(*struck, [5, 9]);
    assert!(pair[1].1.ends_with(" +1"), "{pair:?}");
    // Of many, the first two are named, and how many more there were.
    for who in 3..6 {
        over(&mut hall, who, 2, [4700, 1, 1]);
        hall.set(who, "Dead", &[]);
    }
    hall.set(2, "Dead", &[]);
    let words = all(&fight(&hall).unwrap());
    assert!(words.contains("3 more"), "{words}");
    for who in 3..6 {
        over(&mut hall, who, 2, [0, 0, 0]);
    }
    // One with the wild is not told of so.
    let hunted = [("fight", 8), ("over", 28), ("ended", 4710)];
    hall.set(3, "Fighter", &hunted);
    let told = fight(&hall).unwrap();
    assert!(matches!(&told.card, Card::Sides { .. }));
}

/// The pictures of `insight`, one after another.
fn pages(insight: &Insight) -> Vec<&Card> {
    let more = insight.more.iter().map(|it| &it.1);
    std::iter::once(&insight.card).chain(more).collect()
}

#[test]
fn a_fight_that_was_watched_is_told_of_with_all_who_were_in_it_and_by_it() {
    // D-687: who came into it when, what it left and not what was before, who was
    // maimed in it, and who stood by.
    let mut hall = Hall::new();
    let mut almanac = Almanac::default();
    let on = |hall: &mut Hall, who: usize, side: u32, foe: usize| {
        let foe = hall.slot(foe);
        let fight = [
            ("fight", 9),
            ("side", side),
            ("over", 20),
            ("began", 100),
            ("foe", foe),
        ];
        hall.set(who, "Fighter", &fight);
    };
    let old = hall.hand(1);
    hall.put(old, "Wound", &[("kind", 2)]);
    hall.at(101);
    // Who began it is who it was noted of, whichever side that is.
    hall.note(1, 35, 0, 100);
    on(&mut hall, 0, 1, 1);
    on(&mut hall, 1, 2, 0);
    hall.set(4, "Witness", &[("fight", 9), ("does", 1)]);
    hall.set(5, "Witness", &[("fight", 9), ("does", 3)]);
    hall.set(3, "Witness", &[("fight", 9), ("does", 1)]);
    almanac.count(&hall.eyes());
    // Two more, some seconds in, one of them of those who stood by.
    hall.at(190);
    on(&mut hall, 2, 2, 0);
    on(&mut hall, 3, 2, 0);
    almanac.count(&hall.eyes());
    hall.at(300);
    let hand = hall.hand(0);
    hall.put(hand, "Wound", &[("kind", 3)]);
    hall.put(hand, "Health", &[("amount", 10), ("most", 100)]);
    hall.set(0, "Maimed", &[("hand", 1)]);
    for (who, struck, harm) in [(0, 4, 20), (1, 2, 10), (2, 7, 60), (3, 0, 0)] {
        let way = if who == 0 { 3 } else { 0 };
        let came = [
            ("ended", 299),
            ("struck", struck),
            ("harm", harm),
            ("meant", 2),
            ("way", way),
        ];
        hall.set(who, "Fighter", &came);
    }
    almanac.count(&hall.eyes());
    let found = hall.reports(&almanac, 0);
    let told = of(&found, About::Fight);
    let pages = pages(told);
    let Card::Sides { sides, .. } = pages[0] else {
        panic!("{pages:?}");
    };
    let late: Vec<bool> = sides[1].iter().map(|it| it.2).collect();
    assert_eq!((sides[0].len(), late), (1, vec![true, false, true]));
    let words = all(told);
    let name = |who: usize| called(&hall, who);
    for (who, of) in [
        (1, "to hurt"),
        (1, "went for"),
        (0, "Gave in"),
        (2, "jumped in"),
        (2, "7 blows"),
        (0, "lost a hand"),
        (4, "saw it all"),
    ] {
        let line = told
            .lines
            .iter()
            .find(|line| line.contains(of) || line.contains("stood by") && of == "saw it all");
        assert!(
            line.is_some_and(|line| line.contains(&name(who))),
            "{of} {}: {words}",
            name(who)
        );
    }
    let Card::List { rows, .. } = pages[2] else {
        panic!("{pages:?}");
    };
    // The cut it had before is none of it.
    assert!(rows.len() == 1 && rows[0].0 == name(0), "{rows:?}");
    let Card::List { rows, .. } = pages[3] else {
        panic!("{pages:?}");
    };
    let what: Vec<&str> = rows.iter().map(|it| it.0.as_str()).collect();
    assert_eq!(
        what,
        [
            "It ended", "It took", "For good", "Gave in", "Watched", "Cheered"
        ]
    );
    assert!(
        rows[0].1.contains("had enough") && rows[1].1 == "13 seconds",
        "{rows:?}"
    );
    // And where no more is told of how such is read, no more is said of it.
    let cast = hall.assets.appearance.inspect.as_mut().unwrap();
    let fights = &mut cast
        .broadcast
        .as_mut()
        .unwrap()
        .deeper
        .as_mut()
        .unwrap()
        .fights;
    (fights.by, fights.lost) = (None, None);
    (fights.meant, fights.ways) = (None, None);
    let found = hall.reports(&Almanac::default(), 0);
    assert!(!all(of(&found, About::Fight)).contains("lost a hand"));
}

/// What the dwarf `who` is called.
fn called(hall: &Hall, who: usize) -> String {
    let eyes = hall.eyes();
    let sheet = antwika_shell::sheet(eyes.world, eyes.inspect, hall.dwarves[who], None);
    sheet.unwrap()[0].text.clone()
}

#[test]
fn however_much_happens_it_goes_to_somebody_else_no_faster() {
    // D-683: something grave of another every other second, for three minutes.
    let mut hall = Hall::new();
    hall.at(9000);
    let mut director = Director::new(&hall.eyes(), camera(), 0);
    let (mut turns, mut shots, mut last) = (0, 0, None);
    let mut shortest = f32::MAX;
    for second in 0..180_u32 {
        hall.at(9000 + u64::from(second) * 15);
        if second % 2 == 0 {
            let what = [22, 28, 29, 39, 40, 41][second as usize / 2 % 6];
            let who = (second as usize / 2 * 5) % 6;
            hall.note(who, what, who, 9000 + second * 15 - 1);
        }
        let now = hall.eyes().world.tick();
        let events = hall.eyes().events(now - 15, now);
        director.hear(&hall.eyes(), &events);
        let mut on = director.shot().unwrap().clone();
        for _ in 0..30 {
            director.step(&hall.eyes(), 1.0 / 30.0, (640.0, 360.0), &|_| None);
            let shot = director.shot().unwrap();
            let new = (shot.event.of, shot.event.who, shot.event.when)
                != (on.event.of, on.event.who, on.event.when);
            // Not one that only looks where something is about to be.
            if new && !on.lines.is_empty() {
                shortest = shortest.min(on.age);
                shots += 1;
            }
            if new && shot.event.who != Entity::NONE {
                turns += u32::from(last.is_some_and(|last| last != shot.event.who));
                last = Some(shot.event.who);
            }
            on = shot.clone();
        }
    }
    assert!((4..=9).contains(&turns), "{turns} turns in three minutes");
    assert!((12..=30).contains(&shots), "{shots} shots in three minutes");
    assert!(shortest >= 5.4, "{shortest}");
}

#[test]
fn the_colony_is_told_of_as_a_whole_early_and_then_now_and_then() {
    // D-685.
    let mut hall = Hall::new();
    hall.at(9000);
    hall.note(0, 35, 1, 300);
    hall.note(1, 35, 2, 900);
    // One death that was noted down twice is one.
    hall.note(4, 3, 4, 1000);
    hall.note(4, 36, 4, 1002);
    let eyes = hall.eyes();
    let mut director = Director::new(&eyes, camera(), 0);
    let mut told = Vec::new();
    for turn in 0..400 * 30 {
        director.step(&eyes, 1.0 / 30.0, (640.0, 360.0), &|_| None);
        let shot = director.shot().unwrap();
        let sum = shot.event.of == antwika_shell::Of::Insight(About::Colony);
        let new = told
            .last()
            .is_none_or(|last: &(u32, _, _)| last.0 + 10 < turn / 30);
        if sum && new {
            told.push((turn / 30, shot.card.clone(), shot.lines.join(" ")));
        }
    }
    assert!(told[0].0 < 20, "{}", told[0].0);
    assert!((2..=3).contains(&told.len()), "{}", told.len());
    assert!(told[1].0 - told[0].0 >= 170);
    let Some(Card::Figures { rows, .. }) = &told[0].1 else {
        panic!("{:?}", told[0]);
    };
    let of = |name: &str| rows.iter().find(|it| it.0 == name).unwrap().1;
    assert_eq!(
        (of("Dwarves"), of("Minutes old"), of("Fights"), of("Deaths")),
        (6, 10, 2, 1)
    );
    assert!(
        told[0].2.contains('6') && told[0].2.contains("2 fights"),
        "{}",
        told[0].2
    );
}

#[test]
fn why_one_does_what_it_does_is_read_from_what_it_weighed() {
    let mut hall = Hall::new();
    let wants = [
        ("first", 1),
        ("first_score", 500),
        ("second", 0),
        ("second_score", 320),
        ("third", u32::MAX),
    ];
    hall.set(3, "Thought", &wants);
    let found = hall.of_one(3, 0);
    let choice = of(&found, About::Choice);
    let Card::Choice { wants, .. } = &choice.card else {
        panic!("{:?}", choice.card);
    };
    assert_eq!(
        wants,
        &[("drink".to_string(), 500), ("work".to_string(), 320)]
    );
    // In words, and not how much as a bare number (D-686).
    let told = all(choice);
    assert!(
        told.contains("badly wants to") && !told.contains("500"),
        "{told}"
    );
}

#[test]
fn the_games_own_works_what_nobody_asked_and_its_maps_are_told_of() {
    let mut hall = Hall::new();
    hall.at(90_000);
    hall.set(4, "Age", &[("years", 81)]);
    hall.set(4, "Skill", &[("miner", 70)]);
    hall.set(0, "Fighter", &[("ended", 9)]);
    let almanac = Almanac::default();
    let found = hall.reports(&almanac, 0);
    let Card::Figures { rows, .. } = &of(&found, About::Inside).card else {
        panic!("no figures");
    };
    let count = |name: &str| rows.iter().find(|row| row.0 == name).unwrap().1;
    assert_eq!(count("ticks played"), 90_000);
    let counted = ["systems", "recipes", "wishes", "things", "kinds of parts"].map(count);
    assert!(counted.iter().all(|&count| count > 0), "{counted:?}");
    // Three facts at a time, all of them in turn.
    let mut told = String::new();
    for lot in 0..8 {
        let found = hall.reports(&almanac, lot);
        let trivia = of(&found, About::Trivia);
        assert_eq!(trivia.lines.len(), 4);
        told.push_str(&all(trivia));
    }
    for fact in ["81", "70", "100 minutes"] {
        assert!(told.contains(fact), "{fact} in {told}");
    }
    // A map, where there is any of it: here, what is trodden.
    let map = |hall: &Hall| {
        let found = (0..5).flat_map(|lot| hall.found(&almanac, lot));
        found
            .filter(|it| it.about == About::Map)
            .collect::<Vec<_>>()
    };
    let none = map(&hall).len();
    let level = 0;
    hall.stands("Footfall", &[("steps", 7), ("z", level)], (3, 3, 0));
    let maps = map(&hall);
    assert!(maps.len() >= none);
    assert!(maps.iter().all(|it| it.heat.is_some()), "{maps:?}");
    // The plan of a level, but not of the surface (D-623).
    let cells = [("cx", 0), ("cy", 0), ("z", 0), ("cell0", 0x0101_0101)];
    hall.add("District", &cells);
    let heats = &hall.assets.appearance.inspect.as_ref().unwrap().heats;
    let plan = heats.iter().position(|heat| heat.key == "z");
    let planned = |hall: &Hall| map(hall).iter().any(|it| it.heat == plan);
    assert!(!planned(&hall));
    hall.sink();
    assert!(planned(&hall));
}

/// What is shown over `seconds`, each once: its title, its link and its words.
fn shown(hall: &Hall, director: &mut Director, seconds: u32) -> Vec<(String, String, String)> {
    let eyes = hall.eyes();
    let mut all: Vec<(String, String, String)> = Vec::new();
    for _ in 0..seconds * 30 {
        director.step(&eyes, 1.0 / 30.0, (640.0, 360.0), &|_| None);
        let shot = director.shot().unwrap();
        let now = (shot.title.clone(), shot.link.clone(), shot.lines.join(" "));
        if all.last() != Some(&now) {
            all.push(now);
        }
    }
    all
}

fn camera() -> antwika_render_wgpu::camera::Camera {
    antwika_render_wgpu::camera::Camera {
        center: (5.0, 5.0),
        zoom: 20.0,
    }
}

#[test]
fn now_and_then_there_is_a_walk_round_the_colony_and_a_word_for_the_game() {
    let mut hall = Hall::new();
    for at in [(2, 2, 0), (3, 2, 0), (4, 4, 0), (30, 30, 0)] {
        hall.stands("Bed", &[], at);
        hall.stands("Workshop", &[("number", 2)], at);
        hall.stands("Tree", &[], at);
        hall.stands("Grave", &[], at);
        hall.stands("Fitted", &[], at);
        hall.stands("Mark", &[("kind", 3)], at);
        hall.stands("Pool", &[("clean", 1)], at);
    }
    // They are all at it: digging, and one building.
    for who in 0..6 {
        hall.set(
            who,
            "Mind",
            &[("task", if who == 3 { 10 } else { 0 }), ("working", 1)],
        );
    }
    // Another on a tile that has one, and one put away, count for none (D-616).
    hall.stands("Bed", &[], (3, 2, 0));
    hall.add("Bed", &[]);
    // Far below, where nobody lives, there is another.
    hall.stands("Bed", &[], (3, 3, 90));
    let mut cells = vec![("cx", 0), ("cy", 0), ("z", 0)];
    let kinds = [
        ("cell0", 0x0101_0101),
        ("cell1", 0x0202_0202),
        ("cell2", 0x0505_0505),
    ];
    cells.extend(kinds);
    hall.add("District", &cells);
    // All but the third kind is seen (D-575).
    let known = [("cx", 0), ("cy", 0), ("z", 0), ("row0", 0xffff)];
    hall.add("Known", &known);
    hall.sink();
    let eyes = hall.eyes();
    let mut director = Director::new(&eyes, camera(), 1);
    let all = shown(&hall, &mut director, 1500);
    let titles: Vec<&str> = all.iter().map(|it| it.0.as_str()).collect();
    let stop = all.iter().find(|it| it.0 == "WHERE THEY SLEEP");
    let walked = titles.contains(&"THE WORKSHOPS") && titles.contains(&"UP IN THE LIGHT");
    assert!(walked || stop.is_some(), "{titles:?}");
    // Those that are in view, not the one far off.
    assert!(stop.is_none_or(|it| it.2.contains("3 beds")), "{stop:?}");
    assert!(all.iter().any(|it| it.1 == "The last stop"), "{titles:?}");
    let quarters = ["THE LIVING QUARTER", "THE WORKS", "THE STORES"];
    assert!(quarters.iter().all(|it| titles.contains(it)), "{titles:?}");
    let adverts = eyes.cast.deeper.as_ref().unwrap().adverts.iter();
    let adverts: Vec<String> = adverts.map(|it| it.title.to_uppercase()).collect();
    assert!(
        titles.iter().any(|it| adverts.iter().any(|own| own == it)),
        "{titles:?}"
    );
    // What was shown before is told of by what is another now, or the same.
    let words = all
        .iter()
        .map(|it| it.2.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(!words.contains('{'), "{words}");
}

#[test]
fn what_a_part_of_the_place_is_for_is_written_over_it_a_moment_now_and_then() {
    // D-617.
    let mut hall = Hall::new();
    hall.at(3000);
    for who in 0..6 {
        hall.set(who, "Mind", &[("task", 0), ("working", 1)]);
    }
    hall.stands("Hospital", &[], (20, 14, 0));
    let mut cells = vec![("cx", 1), ("cy", 0), ("z", 0)];
    let names: Vec<String> = (0..64).map(|at| format!("cell{at}")).collect();
    let kinds = |at: usize| if at % 2 < 1 { 0x0101_0101 } else { 0x0202_0202 };
    cells.extend(
        names
            .iter()
            .enumerate()
            .map(|(at, name)| (name.as_str(), kinds(at))),
    );
    hall.add("District", &cells);
    let size = (640.0, 360.0);
    let run = |hall: &Hall, level: i32| {
        let eyes = hall.eyes();
        let mut director = Director::new(&eyes, camera(), level);
        let mut drawn = Vec::new();
        for _ in 0..400 * 30 {
            director.step(&eyes, 1.0 / 30.0, size, &|_| None);
            let (camera, level) = director.camera().unwrap();
            let mut overlay = Overlay::default();
            director.zoned(&mut overlay, (&camera, size, level));
            let word: String = overlay.quads().iter().filter_map(|it| it.glyph).collect();
            drawn.push((word, overlay.quads().len()));
        }
        drawn
    };
    // Nothing on the surface, which is laid out for nothing (D-623).
    assert!(run(&hall, 0).iter().all(|it| it.1 == 0));
    hall.sink();
    let drawn = run(&hall, 1);
    // As what the architect means it for (D-624).
    let plan = |it: &(String, usize)| it.1 == 0 || it.0.contains("Architect'splan:");
    assert!(drawn.iter().all(plan));
    let on = drawn.iter().filter(|it| it.1 > 0).count();
    assert!(on > 0 && on * 3 < drawn.len(), "{on} of {}", drawn.len());
    for name in ["LIVINGQUARTERS", "WORKSHOPS", "HOSPITAL"] {
        let told = |it: &(String, usize)| it.0.replace(' ', "").contains(name);
        assert!(drawn.iter().any(told), "{name}");
    }
}

#[test]
fn nothing_is_said_of_what_the_dead_are_at_or_want() {
    // D-621.
    let mut hall = Hall::new();
    hall.at(3000);
    for who in 0..6 {
        hall.set(who, "Mind", &[("task", 0), ("working", 1)]);
        hall.set(who, "Mood", &[("level", 700)]);
    }
    let of = |hall: &Hall, who: usize| {
        let own = hall.slot(who);
        let scenes = hall.eyes().scenes();
        scenes.iter().filter(|it| it.who.slot == own).count()
    };
    assert!(of(&hall, 2) > 0);
    for who in 0..5 {
        hall.set(who, "Dead", &[]);
    }
    assert_eq!(of(&hall, 2), 0);
    let eyes = hall.eyes();
    let mut director = Director::new(&eyes, camera(), 0);
    for _ in 0..300 * 30 {
        director.step(&eyes, 1.0 / 30.0, (640.0, 360.0), &|_| None);
        let shot = director.shot().unwrap();
        let dead = (0..5).any(|who| hall.slot(who) == shot.event.who.slot);
        assert!(!dead || shot.card.is_some(), "{shot:?}");
    }
}

#[test]
fn while_there_is_a_fight_nothing_is_told_away_from_the_colony() {
    // D-615.
    let mut hall = Hall::new();
    hall.at(3000);
    for who in 0..6 {
        hall.set(who, "Mind", &[("task", 0), ("working", 1)]);
    }
    let away = |hall: &Hall| {
        let eyes = hall.eyes();
        let mut director = Director::new(&eyes, camera(), 0);
        let mut away = false;
        let mut with = Vec::new();
        for _ in 0..400 * 30 {
            director.step(&eyes, 1.0 / 30.0, (640.0, 360.0), &|_| None);
            let shot = director.shot().unwrap();
            away |= shot.studio;
            with.push(shot.event.who);
        }
        (away, with)
    };
    assert!(away(&hall).0);
    let (one, other) = (hall.slot(4), hall.slot(5));
    hall.set(4, "Fighter", &[("fight", 7), ("side", 1), ("foe", other)]);
    hall.set(5, "Fighter", &[("fight", 7), ("side", 2), ("foe", one)]);
    let (told, with) = away(&hall);
    assert!(!told);
    let fights = with.iter().filter(|who| [one, other].contains(&who.slot));
    assert!(fights.count() > with.len() / 2, "it is where they fight");
    // Nor right after it; but once it is well over.
    for who in [4, 5] {
        hall.set(who, "Fighter", &[("ended", 2990)]);
    }
    assert!(!away(&hall).0);
    for who in [4, 5] {
        hall.set(who, "Fighter", &[("ended", 2000)]);
    }
    assert!(away(&hall).0);
}

#[test]
fn a_picture_shown_again_tells_what_has_changed_since() {
    // D-565.
    let mut hall = Hall::new();
    hall.at(3000);
    let mut director = Director::new(&hall.eyes(), camera(), 0);
    shown(&hall, &mut director, 400);
    hall.at(12_000);
    let same = shown(&hall, &mut director, 400);
    let any = |all: &[(String, String, String)], words: [&str; 3]| {
        all.iter()
            .any(|it| words.iter().any(|word| it.2.contains(word)))
    };
    let none = ["No change since", "Same as", "Zzz"];
    assert!(any(&same, none), "{same:?}");
    for who in 0..6 {
        hall.set(who, "Mood", &[("level", 700)]);
        hall.set(who, "Account", &[("balance", 30 + who as u32)]);
    }
    hall.thing("mushroom", 40, Entity::NONE, 0);
    hall.at(24_000);
    let turned = shown(&hall, &mut director, 500);
    assert!(
        any(&turned, ["minutes ago", "minutes ago.", "then, "]),
        "{turned:?}"
    );
}

#[test]
fn what_one_has_just_made_is_held_up() {
    let mut hall = Hall::new();
    let bench = |hall: &Hall| {
        let making = hall
            .assets
            .appearance
            .inspect
            .as_ref()
            .unwrap()
            .making
            .as_ref();
        making.unwrap().when.2[0]
    };
    let task = bench(&hall);
    // The first recipe that makes something, and how it is numbered.
    let recipe = hall.slots("Recipe")[3];
    let recipe = hall.world.entities().entity_at(recipe).unwrap();
    let id = hall.world.component_id("Recipe").unwrap();
    let schema = &hall.world.schemas()[id as usize];
    let field = |name: &str| schema.field(name).unwrap().0 as usize;
    let words = hall.world.set(id).unwrap().get(recipe.slot).unwrap();
    let (number, makes) = (words[field("number")], words[field("makes")]);
    let at_it = |hall: &mut Hall, progress: u32| {
        hall.set(
            0,
            "Mind",
            &[("task", task), ("working", 1), ("make", number)],
        );
        hall.set(0, "Crafting", &[("progress", progress), ("needs", 100)]);
    };
    // Nothing else to stay with: all the others are gone.
    for who in 1..6 {
        hall.set(who, "Dead", &[]);
    }
    at_it(&mut hall, 95);
    let mut director = Director::new(&hall.eyes(), camera(), 0);
    shown(&hall, &mut director, 30);
    // It is done, there is one more of it, and it begins another.
    let inspect = hall.assets.appearance.inspect.as_ref().unwrap();
    let names = inspect
        .names
        .iter()
        .find(|it| it.component == "Stack")
        .unwrap();
    let name = names.values[makes as usize].clone();
    hall.thing(&name, 1, Entity::NONE, 0);
    at_it(&mut hall, 2);
    let all = shown(&hall, &mut director, 20);
    let made = all.iter().find(|it| it.0 == "FRESH FROM THE BENCH");
    assert!(
        made.is_some_and(|it| it.2.contains(&name)),
        "{name} in {all:?}"
    );
    // So soon after, another is not told of.
    at_it(&mut hall, 95);
    shown(&hall, &mut director, 3);
    hall.thing(&name, 1, Entity::NONE, 0);
    at_it(&mut hall, 2);
    let all = shown(&hall, &mut director, 6);
    assert!(
        all.iter().skip(1).all(|it| it.0 != "FRESH FROM THE BENCH"),
        "{all:?}"
    );
}

#[test]
fn what_leaps_all_at_once_is_told_with_what_came_just_before_it() {
    // D-569: the mood creeps, and then falls off, right after a death.
    let mut hall = Hall::new();
    let mut almanac = Almanac::default();
    let mood = |hall: &mut Hall, level: i32| {
        for who in 0..6 {
            hall.set(who, "Mood", &[("level", level.cast_unsigned())]);
        }
    };
    let leaps = |hall: &Hall, almanac: &Almanac| {
        let found = hall.found(almanac, 0);
        found
            .into_iter()
            .find(|it| matches!(it.about, About::Leap(0)))
    };
    let mut at = 0;
    let mut count = |hall: &mut Hall, almanac: &mut Almanac, level: i32| {
        at += 150;
        mood(hall, level);
        hall.at(at);
        almanac.count(&hall.eyes());
        at
    };
    let mut when = 0;
    for step in 0..30 {
        when = count(&mut hall, &mut almanac, 600 - step);
    }
    assert!(leaps(&hall, &almanac).is_none(), "it only creeps");
    hall.note(2, 3, 1, when as u32);
    for step in 0..8 {
        count(&mut hall, &mut almanac, 100 - step);
    }
    let leap = leaps(&hall, &almanac).expect("a drop");
    let words = all(&leap);
    assert!(words.contains("78%") && words.contains("died"), "{words}");
    let Card::Graph {
        values,
        leap: marked,
        ..
    } = &leap.more[0].1
    else {
        panic!("{:?}", leap.more);
    };
    let (from, to) = marked.unwrap();
    assert!(values[from] > 75 && values[to] < 56 && values.len() < 38);
    // Up again, for no reason anybody knows.
    for step in 0..8 {
        count(&mut hall, &mut almanac, 900 + step);
    }
    let words = all(&leaps(&hall, &almanac).expect("a jump"));
    let says = &hall.eyes().cast.analysis;
    assert!(
        says.puzzled.iter().any(|it| {
            let first = it.split(['[', '.']).next().unwrap();
            words.contains(first)
        }),
        "{words}"
    );
}

#[test]
fn it_remembers_those_it_was_with_and_what_was_before() {
    // D-568.
    let mut hall = Hall::new();
    hall.at(9000);
    for who in 0..6 {
        hall.set(who, "Mind", &[("task", 0), ("working", 1)]);
        hall.set(who, "Mood", &[("level", 200)]);
    }
    // All of one family, it being the parent of each.
    for who in 1..6 {
        let (parent, child) = (hall.slot(0), hall.slot(who));
        hall.add("Kin", &[("parent", parent), ("child", child)]);
    }
    // It slipped before, twice, and so did another.
    hall.note(0, 15, 0, 400);
    hall.note(0, 15, 0, 2000);
    hall.note(1, 15, 1, 5000);
    let mut director = Director::new(&hall.eyes(), camera(), 0);
    shown(&hall, &mut director, 300);
    for who in 0..6 {
        hall.set(who, "Mood", &[("level", 640)]);
    }
    hall.note(0, 15, 0, 20_990);
    hall.note(3, 15, 3, 20_990);
    hall.at(21_000);
    let events = hall.eyes().events(20_000, 21_000);
    director.hear(&hall.eyes(), &events[..1]);
    let all = shown(&hall, &mut director, 400);
    let any = |words: &[&str]| {
        all.iter()
            .any(|it| words.iter().any(|word| it.2.contains(word)))
    };
    assert!(any(&["content"]), "{all:?}");
    let other = hall.eyes().events(20_000, 21_000)[1];
    // Rich since, each of them, and in no other mood.
    for who in 0..6 {
        let gems = hall.thing("cut quartz", 90, Entity::NONE, 0);
        let owner = [("by", hall.slot(who))];
        hall.put(gems, "Owner", &owner);
    }
    hall.at(30_000);
    director.hear(
        &hall.eyes(),
        &[Event {
            when: 29_990,
            ..other
        }],
    );
    let more = shown(&hall, &mut director, 900);
    assert!(more.iter().any(|it| it.2.contains("fortune")), "{more:?}");
    let told: Vec<_> = all
        .iter()
        .chain(&more)
        .filter(|it| it.0 == "WET FLOOR")
        .collect();
    assert!(
        told.iter()
            .any(|it| it.2.contains("third") || it.2.contains("fourth") || it.2.contains("fifth")),
        "{told:?}"
    );
}

#[test]
fn how_it_is_governed_is_told_again_only_once_that_is_another() {
    let mut hall = Hall::new();
    hall.at(4000);
    for who in 0..6 {
        hall.set(who, "Mind", &[("task", 0), ("working", 1)]);
    }
    let polity = hall.slots("Polity")[0];
    let polity = hall.world.entities().entity_at(polity).unwrap();
    let (one, other) = (hall.slot(0), hall.slot(1));
    hall.put(
        polity,
        "Polity",
        &[("treasurer", one), ("judge", other), ("tax", 100)],
    );
    let mut director = Director::new(&hall.eyes(), camera(), 0);
    let count = |all: &[(String, String, String)]| {
        all.iter().filter(|it| it.0 == "WHO RULES, AND HOW").count()
    };
    let first = shown(&hall, &mut director, 2400);
    assert_eq!(count(&first), 1);
    hall.put(polity, "Polity", &[("tax", 300)]);
    assert_eq!(count(&shown(&hall, &mut director, 1500)), 1);
}

#[test]
fn one_that_stands_far_apart_from_the_rest_is_pointed_out() {
    let mut hall = Hall::new();
    for who in 0..6 {
        let balance = if who == 4 { 90 } else { 5 + who as u32 };
        hall.set(who, "Account", &[("balance", balance)]);
    }
    let found = hall.found(&Almanac::default(), 0);
    let ranks = found
        .iter()
        .find(|it| all(it).contains("90"))
        .expect("ranks");
    let words = all(ranks);
    assert!(
        words.contains("Odd one out") || words.contains("Look at"),
        "{words}"
    );
}

#[test]
fn a_deep_cut_is_told_as_the_death_of_it_till_it_is_sewn() {
    // D-571.
    let mut hall = Hall::new();
    let hand = hall.hand(2);
    let bleeds = |hall: &Hall| {
        let words = &hall.eyes().cast.report.as_ref().unwrap().words;
        let says: Vec<String> = words["body_bleeds"].clone();
        let name = "{who}";
        let found = hall.of_one(2, 0);
        let told = all(of(&found, About::Body));
        says.iter()
            .any(|line| told.contains(line.split(name).next().unwrap()))
    };
    assert!(!bleeds(&hall));
    hall.put(hand, "Wound", &[("kind", 3), ("left", 900)]);
    assert!(bleeds(&hall));
    hall.put(hand, "Wound", &[("tended", 1)]);
    assert!(!bleeds(&hall));
    hall.put(hand, "Wound", &[("kind", 2), ("tended", 0)]);
    assert!(!bleeds(&hall));
}

#[test]
fn a_walk_round_the_districts_stops_only_where_there_is_something_to_see() {
    // D-575: a row of three kinds, and of the second only its last tile known.
    let quarters = |known: u32, level: i32| {
        let mut hall = Hall::new();
        let rows = [
            ("cell0", 0x0101_0101),
            ("cell1", 0x0202_0202),
            ("cell2", 0x0505_0505),
        ];
        let mut cells = vec![("cx", 0), ("cy", 0), ("z", 0)];
        cells.extend(rows);
        hall.add("District", &cells);
        for who in 0..6 {
            hall.set(who, "Mind", &[("task", 0), ("working", 1)]);
        }
        let had = hall.slots("Known");
        let entities = had
            .into_iter()
            .filter_map(|slot| hall.world.entities().entity_at(slot));
        let gone: Vec<Command> = entities.map(Command::Despawn).collect();
        hall.world.apply(gone);
        hall.add("Known", &[("cx", 0), ("cy", 0), ("z", 0), ("row0", known)]);
        (0..level).for_each(|_| hall.sink());
        let eyes = hall.eyes();
        let mut director = Director::new(&eyes, camera(), level);
        let mut stops = std::collections::BTreeMap::new();
        for _ in 0..1500 * 30 {
            director.step(&eyes, 1.0 / 30.0, (640.0, 360.0), &|_| None);
            let shot = director.shot().unwrap();
            stops.insert(shot.title.clone(), shot.event.at);
        }
        ["THE LIVING QUARTER", "THE WORKS"].map(|title| stops.get(title).copied())
    };
    let [living, works] = quarters(0xffff, 1);
    assert!(
        living.is_some_and(|at| at.0 < 4.0) && works.is_some_and(|at| at.0 < 8.0),
        "{living:?} {works:?}"
    );
    // Of the works, one tile: there it looks.
    let [_, works] = quarters(0b1111_1000_1111, 1);
    assert_eq!(works, Some((7.0, 0.0)));
    // And of three kinds one all in the dark, it does not go.
    assert_eq!(quarters(0b1111_0000_1111, 1), [None, None]);
    // Nor about the surface, which is laid out for nothing (D-623).
    assert_eq!(quarters(0xffff, 0), [None, None]);
}

#[test]
fn a_deal_shows_who_gives_what_and_a_site_what_it_will_be() {
    // D-575: the first buys a hammer that the second has on it.
    let mut hall = Hall::new();
    let deal = |hall: &mut Hall, price: u32, step: u32| {
        let ware = hall.thing("bronze hammer", 1, hall.dwarves[1], 2);
        let goods = hall.thing("roast", 2, hall.dwarves[0], 2);
        hall.set(
            0,
            "Mind",
            &[
                ("task", 15),
                ("working", 1),
                ("aid", ware.slot),
                ("price", price),
            ],
        );
        let errand = [("step", step), ("item", goods.slot)];
        hall.set(0, "Errand", &errand);
        let eyes = hall.eyes();
        let scene = eyes
            .scenes()
            .into_iter()
            .find(|it| it.who == hall.dwarves[0]);
        let mut director = Director::new(&eyes, camera(), 0);
        for _ in 0..3000 {
            director.step(&eyes, 0.1, (640.0, 360.0), &|_| None);
            let shot = director.shot().unwrap();
            if let Some(Card::Deal { pair, gives, .. }) = &shot.card {
                assert_eq!(pair.clone().map(|it| it.0), [hall.slot(0), hall.slot(1)]);
                return (scene.is_some(), gives.clone().map(|it| it.1));
            }
        }
        panic!("no deal shown");
    };
    let (there, gives) = deal(&mut hall, 3, 0);
    assert!(there);
    assert_eq!(gives, ["3 coins", "a bronze hammer"]);
    assert_eq!(deal(&mut hall, 0, 1).1[0], "2 roasts");
}

#[test]
fn a_trade_that_was_made_is_told_of_and_what_is_being_built_by_its_name() {
    // D-575: bought for three coins, and for goods.
    let mut hall = Hall::new();
    let hammer = hall.thing("bronze hammer", 1, Entity::NONE, 0);
    let stack = hall.world.component_id("Stack").unwrap();
    let kind = hall.world.set(stack).unwrap().get(hammer.slot).unwrap()[0];
    let told = |hall: &Hall, price: u32| {
        let eyes = hall.eyes();
        let stories = eyes.cast.stories.iter();
        let trade = Event {
            of: Of::Story(stories.map(|it| it.what).position(|it| it == 37).unwrap()),
            who: hall.dwarves[0],
            other: hall.dwarves[1],
            when: eyes.world.tick(),
            amount: i32::try_from(kind * 1000 + price).unwrap(),
            at: (3.0, 3.0),
            level: 0,
        };
        let mut director = Director::new(&eyes, camera(), 0);
        director.hear(&eyes, &[trade]);
        for _ in 0..3000 {
            director.step(&eyes, 0.1, (640.0, 360.0), &|_| None);
            let shot = director.shot().unwrap();
            if let Some(Card::Deal { gives, .. }) = &shot.card {
                let gives = gives.clone().map(|it| it.1);
                assert!(
                    gives
                        .iter()
                        .all(|it| shot.lines[0].to_lowercase().contains(it)),
                    "{shot:?}"
                );
                return gives;
            }
        }
        panic!("no trade shown");
    };
    assert_eq!(told(&hall, 3), ["3 coins", "a bronze hammer"]);
    assert_eq!(told(&hall, 0)[0], "goods of its own");
    // A door, and a mason's bench, half done.
    for (kind, what, name) in [(5, 0, "a door"), (2, 2, "a mason bench")] {
        let mut hall = Hall::new();
        let site = hall.stands("Mark", &[("kind", kind), ("what", what)], (4, 4, 0));
        hall.set(0, "Mind", &[("task", 10), ("working", 1)]);
        let job = [("on", site), ("progress", 50), ("needs", 100)];
        hall.set(0, "Crafting", &job);
        let mut director = Director::new(&hall.eyes(), camera(), 0);
        let all = shown(&hall, &mut director, 600);
        let said = |words: &str| all.iter().any(|it| it.2.to_lowercase().contains(words));
        assert!(said(name) && said("about half done"), "{name} {all:?}");
    }
}

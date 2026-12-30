//! What the channel works out of the colony (D-545), over a hall of six dwarves
//! whose feelings, kin, debts and deeds are set by hand.

use antwika_domain::command::Command;
use antwika_domain::entity::Entity;
use antwika_domain::world::World;
use antwika_host_static::StaticHost;
use antwika_ports::data_source::{DataError, DataSource};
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

const COLONY: &str = "../../packages/games/colony/compositions/colony.ron";

/// The hall, and what it is told of with.
struct Hall {
    world: World,
    assets: Assets,
    dwarves: Vec<Entity>,
}

impl Hall {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let host = StaticHost::new()
            .with("common_systems", common_systems::descriptor)
            .with("game_colony", game_colony::descriptor);
        let session = Session::new(
            Box::new(|| Runtime::linked(antwika_engine::api(), antwika_composition::api())),
            COLONY,
            &Six,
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
        assert_eq!(dwarves.len(), 6);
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
    assert!(told.contains("from 700 to -300"), "{told}");
    assert!(told.contains("3 of 6 have not slept enough"), "{told}");
    assert!(told.contains("died"), "{told}");
    let Card::Graph { values, .. } = &turn.card else {
        panic!("{:?}", turn.card)
    };
    assert_eq!((values.len(), values[0], values[29]), (30, 700, -300));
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
    assert!(told.contains("from -300 to 900"), "{told}");
    assert!(told.contains("Nobody we asked"), "{told}");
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
    assert!(told.contains("from 100 to 999"), "{told}");
    assert!(
        told.contains("there are none left who have not slept"),
        "{told}"
    );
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
        end.lines[0].contains("The food there is") && end.lines[0].contains("in 1 minute"),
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
    assert!(ties.lines[0].contains("cannot stand"), "{:?}", ties.lines);
    assert!(ties.lines[1].contains("they had a row"), "{:?}", ties.lines);
    // Both ways, it is a feud; of three, a camp.
    hall.feels(1, 0, -700);
    let told = of(&hall.found(&almanac, 0), About::Ties).lines.clone();
    assert!(told[0].contains("Each cannot stand the other"), "{told:?}");
    hall.feels(2, 1, -300);
    hall.feels(3, 1, -200);
    hall.feels(4, 5, 400);
    let found = hall.found(&almanac, 0);
    let ties = of(&found, About::Ties);
    assert!(ties.lines[0].starts_with("3 dwarves"), "{:?}", ties.lines);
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
    let Card::Tree { pair, below, .. } = &family.card else {
        panic!("{:?}", family.card)
    };
    assert_eq!((pair.len(), below.len()), (2, 2));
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

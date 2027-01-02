//! The alerts and the channel (D-540, D-541), over a colony whose hall is a
//! cavern nobody has found, with something fierce in it.

use antwika_domain::command::Command;
use antwika_domain::entity::Entity;
use antwika_domain::world::World;
use antwika_host_static::StaticHost;
use antwika_ports::data_source::{DataError, DataSource};
use antwika_runtime::Runtime;
use antwika_shell::{
    Action, Alerts, Assets, Controls, Director, Event, Eyes, Input, KeyName, Of, Session, View,
    eyes, load_assets, televised,
};
use antwika_storage_fs::{FsData, FsStorage};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// The colony, its world the lair's, a stalker in it for sure if it says so.
struct Lair(bool);

/// The same with both dwarves a level down.
struct Below;

impl DataSource for Below {
    fn read(&self, path: &str) -> Result<Vec<u8>, DataError> {
        let bytes = Lair(false).read(path)?;
        if !path.ends_with("data/world.ron") {
            return Ok(bytes);
        }
        let text = String::from_utf8(bytes).unwrap();
        let lines = text.lines().map(|line| {
            if !line.contains("(id: \"dwarf-") || !line.contains("\"Walker\": {") {
                return line.to_string();
            }
            line.replacen(r#""Walker": {"#, r#""Walker": {"z": Int(1), "#, 1)
                .replacen(r#""Position": {"#, r#""Position": {"z": Int(1), "#, 1)
        });
        let text = lines.collect::<Vec<_>>().join("\n");
        // And a light there, in the dark, after the dwarves.
        let light = r#"(id: "lit", at: (4, 4), components: {"Light": {"radius": Int(3), "fuel": Int(900), "most": Int(900)}, "Torch": {}, "Solid": {}, "Tile": {"x": X(0), "y": Y(0), "z": Int(1)}, "Position": {"x": X(0), "y": Y(0), "z": Int(1)}}),
        (id: "renown""#;
        Ok(text.replacen(r#"(id: "renown""#, light, 1).into_bytes())
    }

    fn list(&self, dir: &str) -> Result<Vec<String>, DataError> {
        FsData.list(dir)
    }
}

impl DataSource for Lair {
    fn read(&self, path: &str) -> Result<Vec<u8>, DataError> {
        let bytes = FsData.read(&path.replace("data/world.ron", "data/scenes/lair.ron"))?;
        if !path.ends_with("data/world.ron") {
            return Ok(bytes);
        }
        let text = String::from_utf8(bytes).unwrap();
        let was = r#"{"Breed": {"low": Int(1), "deep": Int(90), "least": Int(1), "most": Int(3), "species": Int(2), "odds": Int(550)"#;
        assert!(text.contains(was));
        if !self.0 {
            return Ok(text.into_bytes());
        }
        let sure = was
            .replace(r#""low": Int(1)"#, r#""low": Int(0)"#)
            .replace("550", "1000");
        Ok(text.replace(was, &sure).into_bytes())
    }

    fn list(&self, dir: &str) -> Result<Vec<String>, DataError> {
        FsData.list(dir)
    }
}

const COLONY: &str = "../../packages/games/colony/compositions/colony.ron";
const SCREEN: (u32, u32) = (640, 360);
const SIZE: (f32, f32) = (640.0, 360.0);

/// One test on the GPU at a time: a software driver used from several
/// threads at once crashes now and then.
fn gpu() -> MutexGuard<'static, ()> {
    static GPU: Mutex<()> = Mutex::new(());
    GPU.lock().unwrap_or_else(PoisonError::into_inner)
}

fn session(saves: &std::path::Path, stalked: bool) -> Session {
    session_of(saves, &Lair(stalked))
}

fn session_of(saves: &std::path::Path, data: &dyn DataSource) -> Session {
    let host = StaticHost::new()
        .with("common_systems", common_systems::descriptor)
        .with("game_colony", game_colony::descriptor);
    Session::new(
        Box::new(|| Runtime::linked(antwika_engine::api(), antwika_composition::api())),
        COLONY,
        data,
        Box::new(host),
        Box::new(FsStorage::new(saves)),
    )
    .unwrap()
}

fn assets(session: &Session) -> Assets {
    load_assets(session.manifest().appearance.as_deref(), &FsData).unwrap()
}

/// What the colony's stories are told with.
fn looking<'a>(session: &'a Session, assets: &'a Assets) -> Eyes<'a> {
    let inspect = assets.appearance.inspect.as_ref();
    eyes(session.world(), inspect, &assets.appearance.position).unwrap()
}

/// The place in the list of the story of the note `what`.
fn story(eyes: &Eyes<'_>, what: u32) -> Of {
    let stories = &eyes.cast.stories;
    Of::Story(stories.iter().position(|it| it.what == what).unwrap())
}

/// Lets `director` go on for `seconds`, a frame at a time: what it said in
/// that time, each with its title and how it came to it; and the farthest
/// the view went in a frame, of its own height.
fn on(director: &mut Director, eyes: &Eyes<'_>, seconds: f32) -> (Vec<[String; 3]>, f32) {
    let (mut said, mut farthest): (Vec<[String; 3]>, f32) = (Vec::new(), 0.0);
    let mut before = director.camera();
    for _ in 0..(seconds * 60.0) as u32 {
        director.step(eyes, 1.0 / 60.0, SIZE, &|_| None);
        let (camera, level) = director.camera().unwrap();
        if let Some((was, _)) = before.filter(|&(_, on)| on == level) {
            let gone = (camera.center.0 - was.center.0).hypot(camera.center.1 - was.center.1);
            farthest = farthest.max(gone * was.zoom / SIZE.1);
        }
        before = Some((camera, level));
        if let Some(shot) = director.shot() {
            let line = [shot.title.clone(), shot.link.clone(), shot.line().0.into()];
            if said.last() != Some(&line) {
                said.push(line);
            }
        }
    }
    (said, farthest)
}

#[test]
fn the_channel_stays_on_while_something_is_shown_again() {
    // D-581, D-584: what is shown again is an earlier moment of the same world.
    let _gpu = gpu();
    let dir = tempfile::tempdir().unwrap();
    let mut session = session(dir.path(), true);
    let mut assets = assets(&session);
    // Whatever happens, as soon as it can be.
    let inspect = assets.appearance.inspect.as_mut().unwrap();
    inspect.broadcast.as_mut().unwrap().replays = Some(antwika_render_wgpu::appearance::Replays {
        of: (0..60).map(|what| (what, 2)).collect(),
        apart: 1,
    });
    let (device, queue) = antwika_render_wgpu::headless().unwrap();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let world = session.world();
    let mut view = View::new(device.clone(), queue, format, &assets, world, SCREEN).unwrap();
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: SCREEN.0,
            height: SCREEN.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let seen = target.create_view(&Default::default());
    view.draw(session.world(), &seen, SCREEN, 1.0, "lair");
    view.toggle_channel(session.world());
    let (mut again, mut last) = (0, 0);
    for _ in 0..900 {
        view.foresee(&mut session);
        session.run(1).unwrap();
        view.passed(Duration::from_millis(66));
        view.draw(session.world(), &seen, SCREEN, 1.0, "lair");
        assert!(view.on_air(), "at {}", session.world().tick());
        let replays = view.director().unwrap().replaying().is_some();
        again += u32::from(replays);
        last = if replays { 0 } else { last + 1 };
        if again > 0 && last > 20 {
            break;
        }
    }
    assert!(
        again > 0 && last > 20,
        "shown again {again}, and over {last}"
    );
}

#[test]
fn what_is_said_and_what_is_seen_fall_together() {
    // D-585: with a stalker about, whatever happens is told of from a second
    // before it does, cut to if need be; and what goes on is, while it is told of.
    let _gpu = gpu();
    let dir = tempfile::tempdir().unwrap();
    let mut session = session(dir.path(), true);
    let assets = assets(&session);
    let said = televised(&assets, &mut session, (96, 54), (240.0, 240.0), |_, _| {
        Ok(())
    });
    let said = said.unwrap();
    let told = said
        .iter()
        .find(|line| line.starts_with("sync: ") && line.contains("events told"));
    let told = told.unwrap().split("after:").nth(1).unwrap();
    let late: Vec<f32> = told
        .split_whitespace()
        .map(|it| it.parse().unwrap())
        .collect();
    assert!(late.len() >= 3, "{said:?}");
    assert!(
        late.iter().all(|late| (-1.2..=1.0).contains(late)),
        "{late:?}"
    );
    // The first of those with the stalker is opened as a bout is (D-589), as it is
    // told of, and no other so soon after.
    let bouts: Vec<&String> = said.iter().filter(|line| line.contains(" VS ")).collect();
    assert!(!bouts.is_empty() && bouts.len() <= 3, "{said:#?}");
    assert!(bouts[0].contains("STALKER"), "{bouts:?}");
    let on = said.last().unwrap();
    let ticks: Vec<f32> = on
        .split_whitespace()
        .filter_map(|it| it.parse().ok())
        .collect();
    assert!(ticks[0] >= ticks[1] * 0.85, "{on}");
    // It went to some other moment for that, and said so.
    let links = &assets
        .appearance
        .inspect
        .as_ref()
        .unwrap()
        .broadcast
        .as_ref()
        .unwrap()
        .links;
    let leaps = links
        .earlier
        .iter()
        .chain(&links.later)
        .flat_map(|line| line.split('['));
    let leaps: Vec<&str> = leaps
        .filter(|line| line.len() > 8 && !line.contains('|'))
        .collect();
    assert!(
        said.iter()
            .any(|line| leaps.iter().any(|leap| line.contains(leap))),
        "{said:#?}"
    );
}

#[test]
fn a_player_is_alerted_goes_there_and_watches_the_channel() {
    let _gpu = gpu();
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path(), true);
    let assets = assets(&session);
    let (device, queue) = antwika_render_wgpu::headless().unwrap();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut view = View::new(
        device.clone(),
        queue,
        format,
        &assets,
        session.world(),
        SCREEN,
    )
    .unwrap();
    let mut controls = Controls::new(session);
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: SCREEN.0,
            height: SCREEN.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let play = |view: &mut View, controls: &mut Controls, ticks: u64| {
        for _ in 0..ticks {
            view.foresee(&mut controls.session);
            controls.session.run(1).unwrap();
            view.passed(Duration::from_millis(66));
            let seen = target.create_view(&Default::default());
            view.draw(controls.session.world(), &seen, SCREEN, 1.0, "lair");
        }
    };
    let press = |view: &mut View, controls: &mut Controls, key: &str| {
        assert!(controls.handle(Input::Key(KeyName::Char(key.into())), view, SCREEN));
    };
    // Nothing yet to go to.
    let seen = target.create_view(&Default::default());
    view.draw(controls.session.world(), &seen, SCREEN, 1.0, "lair");
    press(&mut view, &mut controls, "a");
    assert!(view.picked().is_none() && view.alert_boxes().is_empty());
    // Found, the cavern is told of; its box goes to who found it.
    play(&mut view, &mut controls, 20);
    let &(rect, Event { who, .. }) = view.alert_boxes().first().unwrap();
    let middle = (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
    controls.handle(Input::Click(middle), &mut view, SCREEN);
    assert_eq!(view.picked(), Some(who));
    controls.handle(Input::Key(KeyName::Escape), &mut view, SCREEN);
    assert!(view.picked().is_none());
    press(&mut view, &mut controls, "a");
    assert_eq!(view.picked(), Some(who));
    // Off the screen, it is pointed at from its edge.
    controls.handle(Input::Key(KeyName::Escape), &mut view, SCREEN);
    view.camera.center = (300.0, 300.0);
    play(&mut view, &mut controls, 40);
    controls.session.act(Action::Save).unwrap();
    // The channel comes on, all else put away, and is told of as on.
    press(&mut view, &mut controls, "h");
    press(&mut view, &mut controls, "c");
    assert!(view.on_air() && view.ui.open().is_none());
    assert!(view.active().contains(&"c".to_string()));
    play(&mut view, &mut controls, 200);
    assert!(view.director().unwrap().shot().is_some());
    // The wheel and the zoom's keys bring it closer, or not so close; the
    // pace is still the player's.
    let height = |view: &View| view.shown().zoom;
    controls.handle(
        Input::Wheel {
            lines: 6.0,
            at: (0.0, 0.0),
        },
        &mut view,
        SCREEN,
    );
    let before = height(&view);
    play(&mut view, &mut controls, 40);
    assert!(height(&view) > before);
    press(&mut view, &mut controls, "-");
    press(&mut view, &mut controls, "+");
    press(&mut view, &mut controls, "]");
    controls.handle(Input::Key(KeyName::F3), &mut view, SCREEN);
    controls.handle(Input::Hover((3.0, 3.0)), &mut view, SCREEN);
    assert!(view.on_air());
    // Whatever else a player does, the view is theirs again, where it was.
    let ends: [Input; 5] = [
        Input::Key(KeyName::Escape),
        Input::Key(KeyName::Left),
        Input::Key(KeyName::Char("c".into())),
        Input::Click((320.0, 180.0)),
        Input::Key(KeyName::Char("e".into())),
    ];
    for end in ends {
        assert!(view.on_air());
        let was = view.shown().center;
        assert!(controls.handle(end.clone(), &mut view, SCREEN));
        assert!(!view.on_air(), "{end:?}");
        assert!((view.camera.center.0 - was.0).abs() < 8.0);
        press(&mut view, &mut controls, "c");
    }
    // Off, nothing brings it closer; an earlier moment loaded, what was
    // told is of another time.
    assert!(view.off_air() && !view.off_air() && !view.closer(2.0));
    play(&mut view, &mut controls, 40);
    press(&mut view, &mut controls, "c");
    controls.session.act(Action::Load).unwrap();
    play(&mut view, &mut controls, 1);
    assert!(!view.on_air() && view.alert_boxes().is_empty());
}

#[test]
fn the_channel_stays_with_those_it_shows_and_what_weighs_more_cuts_in() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = session(dir.path(), false);
    let assets = assets(&session);
    session.run(1200).unwrap();
    let eyes = looking(&session, &assets);
    let tick = eyes.world.tick();
    // What it finds in the world: the cavern found, and what goes on.
    let past = eyes.events(0, tick);
    assert!(past.iter().any(|event| event.of == story(&eyes, 27)));
    assert!(eyes.events(tick, tick + 1).is_empty());
    let who = past[0].who;
    let named = eyes.world.component_id("Name").unwrap();
    let slots = eyes.world.set(named).unwrap().slots().iter();
    let other = slots.copied().find(|&slot| slot != who.slot).unwrap();
    let other = eyes.world.entities().entity_at(other).unwrap();
    let event = |what: u32, who: Entity, other: Entity, when: u64| Event {
        of: story(&eyes, what),
        who,
        other,
        when,
        amount: 3,
        at: (8.0, 5.0),
        level: 0,
    };
    let camera = antwika_render_wgpu::camera::Camera {
        center: (2.0, 2.0),
        zoom: 30.0,
    };
    let mut director = Director::new(&eyes, camera, 0);
    // It opens with a word of its own, and says what there was before.
    let (said, _) = on(&mut director, &eyes, 2.0);
    assert_eq!(said[0][0], "DEEP TV NEWS");
    assert!(said[0][2].contains("Deep TV News"), "{said:?}");
    assert!(director.headlines().iter().any(|it| it.contains("found")));
    // It stays with whom it goes on to, and shows nobody else for a good while
    // (D-551).
    director.hear(&eyes, &[event(15, who, Entity::NONE, tick - 1000)]);
    let mut led = Vec::new();
    let mut slow = 0.0_f32;
    let mut said = Vec::new();
    for _ in 0..46 {
        let (more, far) = on(&mut director, &eyes, 1.0);
        led.push(director.shot().unwrap().event.who);
        slow = slow.max(far);
        said.extend(more);
    }
    let begun = said.iter().position(|[title, ..]| title == "PORTRAIT");
    assert!(begun.is_some(), "{said:?}");
    led.dedup();
    // First the story so far, and the colony as a whole, which is of nobody.
    led.retain(|&led| led != Entity::NONE);
    assert!(led.len() <= 2 && led.last() == Some(&who), "{led:?}");
    // Then a cave-in cuts in.
    director.hear(
        &eyes,
        &[
            event(22, other, Entity::NONE, tick),
            // One of many at once stands for them.
            event(22, who, Entity::NONE, tick + 1),
        ],
    );
    let (said, quick) = on(&mut director, &eyes, 6.0);
    let cave = said.iter().find(|[title, ..]| title == "CAVE-IN").unwrap();
    assert!(eyes.cast.links.breaking.contains(&cave[1]), "{cave:?}");
    // However it goes, the view never leaps.
    assert!(slow < 0.1 && quick < 0.1, "{slow} {quick}");
    // What it has to do with the one that is on is told at once; and of one
    // shown before, what that was.
    director.hear(&eyes, &[event(18, who, other, tick)]);
    let (said, _) = on(&mut director, &eyes, 30.0);
    assert!(said.iter().any(|[title, ..]| title == "FRIENDS"));
    let mut lines = said.iter().map(|[.., line]| line);
    assert!(
        lines.any(|line| line.contains("Dorna slipped on") || line.contains("minute ago")),
        "{said:?}"
    );
    // One that is gone is shown where it was, on its level: through the dark.
    let gone = Entity::new(1_000_000, 0);
    let below = Event {
        level: 4,
        ..event(3, gone, Entity::NONE, tick)
    };
    director.hear(&eyes, &[below]);
    let mut darkest = 0.0_f32;
    for _ in 0..600 {
        director.step(&eyes, 1.0 / 60.0, SIZE, &|_| None);
        darkest = darkest.max(director.dark());
    }
    assert!(darkest > 0.9);
    assert_eq!(
        director.where_(&eyes).contains("level 4"),
        director.camera().unwrap().1 == 4
    );
}

#[test]
fn an_alert_counts_those_like_it_and_the_latest_is_gone_to_first() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = session(dir.path(), true);
    let assets = assets(&session);
    session.run(60).unwrap();
    let eyes = looking(&session, &assets);
    let found = eyes.events(0, eyes.world.tick())[0];
    let like = |what: u32| Event {
        of: story(&eyes, what),
        ..found
    };
    let mut alerts = Alerts::default();
    assert!(alerts.visit().is_none());
    // A row is no news; two cave-ins are one alert; a goat is no story.
    let goat = Event {
        of: Of::Scene(0),
        ..found
    };
    let lost = Event {
        of: Of::Story(999),
        ..found
    };
    // Whom a thief stole from is not known: there is nothing to say of it.
    let theft = Event {
        other: Entity::NONE,
        ..like(20)
    };
    alerts.hear(
        &eyes,
        &[like(17), like(22), like(22), like(3), goat, lost, theft],
    );
    let shown: Vec<_> = alerts
        .shown()
        .map(|alert| (alert.event.of, alert.more))
        .collect();
    assert_eq!(shown, [(like(3).of, 0), (like(22).of, 1)]);
    let mut next = || alerts.visit().unwrap().event.of;
    assert_eq!(
        [next(), next(), next()],
        [like(3).of, like(22).of, like(3).of]
    );
    alerts.wait(60.0);
    assert_eq!(alerts.shown().count(), 0);
    // As many are kept as one would go back to.
    for _ in 0..30 {
        alerts.hear(&eyes, &[like(3)]);
        alerts.wait(60.0);
    }
    let mut last = 0;
    while last < 40 && alerts.visit().is_some() {
        last += 1;
    }
    assert_eq!(last, 40, "round and round");
    alerts.clear();
    assert!(alerts.visit().is_none());
    assert!(Alerts::of_late(&eyes).shown().count() >= 1);
}

#[test]
fn the_channel_plays_without_a_window_and_says_what_it_said() {
    let _gpu = gpu();
    let dir = tempfile::tempdir().unwrap();
    let mut session = session(dir.path(), true);
    let assets = assets(&session);
    let mut pictures = Vec::new();
    // Tall, as a phone: the words as wide as it.
    let said = televised(
        &assets,
        &mut session,
        (180, 320),
        (60.0, 20.0),
        |at, image| {
            pictures.push((at, image.width, image.height));
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(pictures, [(0, 180, 320), (1, 180, 320), (2, 180, 320)]);
    let all = said.join("\n");
    assert!(
        all.contains("[DEEP TV NEWS]") && all.contains("[DISCOVERY]"),
        "{all}"
    );
    // No braces left unfilled, and nothing said of nobody.
    assert!(!all.contains('{') && !all.contains("nobody"), "{all}");
    // With no channel, it says so.
    let mut none = assets.clone();
    none.appearance.inspect.as_mut().unwrap().broadcast = None;
    let failed = televised(&none, &mut session, (180, 320), (1.0, 1.0), |_, _| Ok(()));
    assert!(failed.unwrap_err().contains("no channel"));
}

/// The longest part of `text` that is the same in all it stands for.
fn literal(text: &str) -> &str {
    let parts = text.split(['[', ']']).step_by(2);
    parts.max_by_key(|part| part.len()).unwrap()
}

/// How many ways `lines` have of saying a thing, every choice counted.
fn ways(lines: &[String]) -> usize {
    let of = |line: &String| {
        let choices = line.split('[').skip(1);
        let choices = choices.map(|it| it.split(']').next().unwrap().split('|').count());
        choices.product::<usize>()
    };
    lines.iter().map(of).sum()
}

#[test]
fn every_word_of_the_channel_is_one_it_can_fill() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path(), false);
    let assets = assets(&session);
    let cast = looking(&session, &assets).cast;
    let known = [
        "who", "other", "the", "level", "where", "amount", "ago", "recap", "holds", "pack",
        "packs", "worn", "wornby", "making", "takes", "done", "use", "stock", "years", "trade",
        "jobs", "coins", "debt", "friend", "foe", "hurt", "nth", "shop", "site", "ware", "pays",
        "seller",
    ];
    let stories = cast.stories.iter().flat_map(|it| {
        assert!(!it.title.is_empty() && !it.say.is_empty() && it.tiles > 3);
        assert!(ways(&it.say) >= 3, "{}: {:?}", it.title, it.say);
        it.say.iter().chain([&it.recap, &it.alert])
    });
    let scenes = cast.scenes.iter().flat_map(|it| {
        assert!(!it.title.is_empty() && !it.say.is_empty() && it.tiles > 3);
        // What names another says who that is.
        let other = it.say.iter().any(|line| line.contains("{other}"));
        assert!(!other || it.other.is_some(), "{}", it.title);
        it.say.iter().chain(&it.more)
    });
    let tied = &cast.links;
    let links = &cast.links;
    let links = [
        &links.still,
        &links.back,
        &links.level,
        &links.else_,
        &links.breaking,
        &links.recall,
        &links.nth_who,
        &links.nth_kind,
        &links.recap,
        &cast.opening,
    ];
    // And to what has to do with the last (D-684).
    for lines in [&tied.too, &tied.kin, &tied.dear, &tied.foe, &tied.near] {
        assert!(ways(lines) >= 4, "{lines:?}");
        assert!(lines.iter().all(|line| line.len() < 40), "{lines:?}");
    }
    // Many ways of saying each, so that none is soon heard again (D-555).
    for lines in links {
        assert!(ways(lines) >= 6, "{lines:?}");
    }
    assert!(ways(&cast.details) >= 20);
    let words = &cast.report.as_ref().unwrap().words;
    for (key, lines) in words {
        assert!(
            key.ends_with("title")
                || key.contains("_row_")
                || key.starts_with("colony_")
                || ["few_more", "fight_blows", "fight_harm", "fight_lost_one"]
                    .contains(&key.as_str())
                || key == "kit_empty"
                || ways(lines) >= 2,
            "{key}"
        );
    }
    let details = links.into_iter().flatten().chain(&cast.details);
    for line in stories.chain(scenes).chain(details) {
        let font = antwika_render_wgpu::font::Font::default();
        assert!(
            line.chars().all(|it| font.has(it)),
            "not in the font: {line}"
        );
        for part in line.split('{').skip(1) {
            let word = part.split('}').next().unwrap();
            assert!(known.contains(&word), "{word} in {line}");
        }
    }
}

#[test]
fn one_that_takes_the_stairs_is_followed_through_the_dark() {
    let dir = tempfile::tempdir().unwrap();
    let above = session(dir.path(), false);
    let below = session_of(dir.path(), &Below);
    let mut assets = assets(&above);
    let cast = assets.appearance.inspect.as_mut().unwrap();
    cast.broadcast.as_mut().unwrap().report = None;
    let (up, down) = (looking(&above, &assets), looking(&below, &assets));
    let named = up.world.component_id("Name").unwrap();
    let slot = up.world.set(named).unwrap().slots()[0];
    let who = up.world.entities().entity_at(slot).unwrap();
    let camera = antwika_render_wgpu::camera::Camera {
        center: (2.0, 2.0),
        zoom: 30.0,
    };
    let mut director = Director::new(&up, camera, 0);
    let slips = Event {
        of: story(&up, 15),
        who,
        other: Entity::NONE,
        when: 0,
        amount: 0,
        at: (1.0, 4.0),
        level: 0,
    };
    director.hear(&up, &[slips]);
    on(&mut director, &up, 7.0);
    assert_eq!(director.shot().unwrap().event.who, who);
    assert_eq!(director.camera().unwrap().1, 0);
    assert!(director.tempo() > 0.9, "the world at its own pace");
    on(&mut director, &down, 1.0);
    // On its way, closer than before, the world slowed, and told of (D-544).
    let travel = director.travel().unwrap();
    assert_eq!((travel.from, travel.to), (0, 1));
    assert!(director.tempo() < 0.5, "{}", director.tempo());
    on(&mut director, &down, 0.6);
    assert_eq!(director.camera().unwrap().1, 1);
    on(&mut director, &down, 4.0);
    assert!(director.travel().is_none());
    // Another, on another level than the view, is told of as that; one shown
    // a while ago, as gone back to.
    let far = Entity::new(1_000_000, 0);
    let other = Event {
        of: story(&up, 22),
        who: far,
        level: 3,
        ..slips
    };
    on(&mut director, &up, 4.0);
    director.hear(&up, &[other]);
    let (said, _) = on(&mut director, &up, 9.0);
    let link = |said: &[[String; 3]], of: &str| {
        let found = said.iter().find(|[title, ..]| title == of);
        found.unwrap_or_else(|| panic!("{of} in {said:?}"))[1].clone()
    };
    let told = link(&said, "CAVE-IN");
    assert!(up.cast.links.breaking.contains(&told), "{told}: {said:?}");
    let ails = Event {
        of: story(&up, 26),
        ..slips
    };
    director.hear(&up, &[ails]);
    let (said, _) = on(&mut director, &up, 30.0);
    let name = "Dorna";
    assert!(said.iter().any(|[title, ..]| title == "THE YEARS"));
    let back = link(&said, "THE YEARS");
    let backs = up.cast.links.back.iter();
    assert!(
        backs
            .map(|line| line.replace("{the}", name))
            .any(|line| line == back),
        "{back}"
    );
}

#[test]
fn an_appearance_with_no_channel_has_none_to_turn_on() {
    let _gpu = gpu();
    let dir = tempfile::tempdir().unwrap();
    let mut session = session(dir.path(), false);
    let mut assets = assets(&session);
    session.run(30).unwrap();
    // A screenshot has the alerts of late; on another level, not where.
    for level in [0, 1] {
        let framing = antwika_shell::Framing {
            size: (320, 180),
            level,
            ..Default::default()
        };
        let image = antwika_shell::screenshot(&assets, session.world(), &framing).unwrap();
        assert_eq!(image.width, 320);
    }
    // Below, in the dark, the channel shows it as dark as it is.
    let mut below = session_of(dir.path(), &Below);
    televised(&assets, &mut below, (64, 36), (9.0, 1.0), |_, _| Ok(())).unwrap();
    // An appearance that does not fit the world is told of.
    let mut torn = assets.clone();
    torn.appearance.position = "Nowhere".into();
    assert!(televised(&torn, &mut below, (64, 36), (1.0, 1.0), |_, _| Ok(())).is_err());
    assets.appearance.inspect.as_mut().unwrap().broadcast = None;
    let (device, queue) = antwika_render_wgpu::headless().unwrap();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let world = session.world();
    let mut view = View::new(device.clone(), queue, format, &assets, world, SCREEN).unwrap();
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: SCREEN.0,
            height: SCREEN.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    for _ in 0..2 {
        let seen = target.create_view(&Default::default());
        view.draw(session.world(), &seen, SCREEN, 1.0, "lair");
        session.run(1).unwrap();
    }
    view.toggle_channel(session.world());
    assert!(!view.on_air() && !view.broadcast_key(session.world(), "c"));
}

#[test]
fn when_nothing_happens_for_long_the_story_so_far_is_told_if_there_is_one() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path(), false);
    let mut assets = assets(&session);
    // Whatever a dwarf is at is something to show here.
    let cast = assets.appearance.inspect.as_mut().unwrap();
    let cast = cast.broadcast.as_mut().unwrap();
    cast.scenes.truncate(1);
    cast.report = None;
    let scene = &mut cast.scenes[0];
    scene.when = ("Mind".into(), "task".into(), (0..60).collect());
    scene.weight = 10;
    scene.say = vec!["{who} is about.".into()];
    let eyes = looking(&session, &assets);
    let camera = antwika_render_wgpu::camera::Camera {
        center: (2.0, 2.0),
        zoom: 30.0,
    };
    let mut director = Director::new(&eyes, camera, 0);
    let recaps = |said: &[[String; 3]]| {
        let told = said.iter().map(|[.., line]| line);
        let recap = |line: &&String| {
            let ways = eyes.cast.links.recap.iter();
            ways.map(|way| literal(way))
                .any(|way| way.len() > 6 && line.contains(way))
        };
        told.filter(recap).count()
    };
    let (said, _) = on(&mut director, &eyes, 80.0);
    assert_eq!(recaps(&said), 0, "nothing yet to tell: {said:?}");
    assert!(said.len() > 3, "{said:?}");
    let who = eyes.scenes()[0].who;
    let event = |what: u32| Event {
        of: story(&eyes, what),
        who,
        other: Entity::NONE,
        when: 0,
        amount: 0,
        at: (1.0, 4.0),
        level: 0,
    };
    director.hear(&eyes, &[event(15), event(26)]);
    let (said, _) = on(&mut director, &eyes, 500.0);
    assert!(recaps(&said) >= 1, "{said:?}");
}

#[test]
fn the_view_looks_ahead_of_one_that_walks_and_a_pointer_asks_what_a_thing_is() {
    let _gpu = gpu();
    let dir = tempfile::tempdir().unwrap();
    let hall = session(dir.path(), false);
    let mut assets = assets(&hall);
    // With no pictures, beside which it would look aside.
    let cast = assets.appearance.inspect.as_mut().unwrap();
    let cast = cast.broadcast.as_mut().unwrap();
    (cast.report, cast.people) = (None, None);
    let eyes = looking(&hall, &assets);
    let named = eyes.world.component_id("Name").unwrap();
    let slot = eyes.world.set(named).unwrap().slots()[0];
    let who = eyes.world.entities().entity_at(slot).unwrap();
    let camera = antwika_render_wgpu::camera::Camera {
        center: (2.0, 2.0),
        zoom: 30.0,
    };
    let mut director = Director::new(&eyes, camera, 0);
    let slips = Event {
        of: story(&eyes, 15),
        who,
        other: Entity::NONE,
        when: 0,
        amount: 0,
        at: (1.0, 4.0),
        level: 0,
    };
    director.hear(&eyes, &[slips]);
    on(&mut director, &eyes, 6.0);
    let stood = director.camera().unwrap().0.center.0;
    // Drawn walking east at three tiles a second, the view gets ahead of it,
    // but only just.
    let mut at = 1.0;
    let mut walk = |director: &mut Director, speed: f32, frames: u32| {
        for _ in 0..frames {
            at += speed / 60.0;
            director.step(&eyes, 1.0 / 60.0, SIZE, &|it| {
                (it == who).then_some((at, 4.0))
            });
        }
        // Beside a picture, it looks aside of whom it shows.
        let shot = director.shot().unwrap();
        let zoom = director.camera().unwrap().0.zoom;
        let aside = shot.card.as_ref().map_or(0.0, |_| SIZE.0 / zoom * 0.17);
        (director.camera().unwrap().0.center.0 - 0.5 - aside, at)
    };
    let (mut now, mut at) = walk(&mut director, 3.0, 240);
    // Once it is no longer on its way from beside a picture.
    for _ in 0..900 {
        let shot = director.shot().unwrap();
        if shot.card.is_none() && shot.age > 2.0 {
            break;
        }
        (now, at) = walk(&mut director, 3.0, 1);
    }
    assert!(now > stood && now > at && now < at + 1.0, "{now} by {at}");
    // Pacing to and fro, a second each way, the view sways no more than it (D-548).
    let (mut least, mut most) = (f32::MAX, f32::MIN);
    for turn in 0..6 {
        for _ in 0..60 {
            let speed = if turn % 2 == 0 { -3.0 } else { 3.0 };
            let (now, _) = walk(&mut director, speed, 1);
            if turn >= 2 {
                (least, most) = (least.min(now), most.max(now));
            }
        }
    }
    assert!(
        most - least < 3.2,
        "hardly more than it walks: {}",
        most - least
    );

    // On the channel, the pointer over a dwarf tells of it, and it goes on.
    let (device, queue) = antwika_render_wgpu::headless().unwrap();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut view = View::new(device.clone(), queue, format, &assets, hall.world(), SCREEN).unwrap();
    assert!(
        (view.tempo() - 1.0).abs() < 1e-6,
        "off, the world goes as it goes"
    );
    let mut controls = Controls::new(hall);
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: SCREEN.0,
            height: SCREEN.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let draw = |view: &mut View, controls: &Controls, frames: usize| {
        for _ in 0..frames {
            view.passed(Duration::from_millis(33));
            let seen = target.create_view(&Default::default());
            view.draw(controls.session.world(), &seen, SCREEN, 1.0, "lair");
        }
    };
    draw(&mut view, &controls, 1);
    view.toggle_channel(controls.session.world());
    draw(&mut view, &controls, 90);
    let camera = view.shown();
    let tile = view.drawn(who).unwrap();
    let over = (
        (tile.0 + 0.5 - camera.center.0) * camera.zoom + SIZE.0 / 2.0,
        (tile.1 + 0.5 - camera.center.1) * camera.zoom + SIZE.1 / 2.0,
    );
    for at in [over, (over.0 + camera.zoom * 3.0, over.1), (-900.0, -900.0)] {
        controls.handle(Input::Hover(at), &mut view, SCREEN);
        draw(&mut view, &controls, 1);
        assert!(view.on_air());
    }
}

#[test]
fn a_name_goes_with_whom_it_is_of_frame_by_frame() {
    // D-549: at each new tick, the names were for a frame where theirs had
    // been the tick before, and shook. Over the colony's own first steps.
    let _gpu = gpu();
    let dir = tempfile::tempdir().unwrap();
    let mut session = session_of(dir.path(), &FsData);
    let assets = assets(&session);
    let (device, queue) = antwika_render_wgpu::headless().unwrap();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let size = (64, 36);
    let world = session.world();
    let mut view = View::new(device.clone(), queue, format, &assets, world, size).unwrap();
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let seen = target.create_view(&Default::default());
    view.draw(session.world(), &seen, size, 1.0, "colony");
    view.toggle_channel(session.world());
    let mut walked = 0;
    for frame in 0..1600_u32 {
        if frame.is_multiple_of(4) {
            session.run(1).unwrap();
        }
        view.passed(Duration::from_millis(16));
        let seen = target.create_view(&Default::default());
        let blend = (frame % 4) as f32 / 4.0;
        view.draw(session.world(), &seen, size, blend, "colony");
        let shot = view.director().and_then(Director::shot).unwrap();
        let drawn = view.drawn(shot.event.who);
        if let Some(((_, named), drawn)) = shot.names.first().zip(drawn) {
            walked += u32::from(drawn.0.fract() + drawn.1.fract() != 0.0);
            assert_eq!(*named, drawn, "frame {frame}");
        }
    }
    assert!(walked > 20, "it saw some walk: {walked}");
}

#[test]
fn the_channel_is_there_before_a_grave_thing_happens() {
    // D-550, D-551: the engine a while ahead, a death is known of before it is
    // shown: the view is on whom it befalls by then, and nothing tells of it.
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path(), false);
    let assets = assets(&session);
    let eyes = looking(&session, &assets);
    let named = eyes.world.component_id("Name").unwrap();
    let slots = eyes.world.set(named).unwrap().slots().to_vec();
    let [one, other] = [0, 1].map(|at| eyes.world.entities().entity_at(slots[at]).unwrap());
    // The same world, some seconds on, with a note of each of those in it.
    let later = |tick: u64, notes: &[(u32, Entity, u32)]| {
        let id = eyes.world.component_id("Note").unwrap();
        let schema = &eyes.world.schemas()[id as usize];
        let mut world = World::from_parts(
            tick,
            eyes.world.seed(),
            eyes.world.schemas().to_vec(),
            eyes.world.entities().clone(),
            eyes.world.sets().to_vec(),
            eyes.world.systems().to_vec(),
            Vec::new(),
        )
        .unwrap();
        let spawned = notes.iter().map(|&(what, who, when)| {
            let mut words = vec![0; schema.words() as usize];
            for (field, value) in [("what", what), ("who", who.slot), ("when", when)] {
                words[schema.field(field).unwrap().0 as usize] = value;
            }
            words[schema.field("other").unwrap().0 as usize] = u32::MAX;
            Command::Spawn(vec![(id, words)])
        });
        world.apply(spawned.collect());
        // The other of them in a fight by then.
        let mind = eyes.world.component_id("Mind").unwrap();
        let task = eyes.world.schemas()[mind as usize].field("task").unwrap().0;
        let mut words = eyes
            .world
            .set(mind)
            .unwrap()
            .get(other.slot)
            .unwrap()
            .to_vec();
        words[task as usize] = 46;
        world.apply(vec![Command::Insert {
            entity: other,
            component: mind,
            value: words,
        }]);
        world
    };
    let inspect = assets.appearance.inspect.as_ref();
    let position = &assets.appearance.position;
    let camera = antwika_render_wgpu::camera::Camera {
        center: (2.0, 2.0),
        zoom: 30.0,
    };
    let after = |notes: &[(u32, Entity, u32)], seconds: f32| {
        let mut director = Director::new(&eyes, camera, 0);
        let world = later(600, notes);
        let ahead = antwika_shell::eyes(&world, inspect, position).unwrap();
        director.foresee(&ahead, 0);
        // Known already, nothing is looked at again; an earlier world is another.
        director.foresee(&ahead, 0);
        let (said, _) = on(&mut director, &eyes, seconds);
        (director.shot().unwrap().event.who, said)
    };
    // At the hundredth tick, some seven seconds on.
    let (who, said) = after(&[(3, other, 100)], 9.0);
    assert_eq!(who, other, "{said:?}");
    assert!(said.iter().all(|[title, ..]| title != "A LIGHT GOES OUT"));
    // And it stays, as long as the fight there will be lasts.
    let (who, said) = after(&[(3, other, 100)], 80.0);
    assert_eq!(who, other, "{said:?}");
    // What is only worth telling draws it too, the sooner the more it is; and
    // it says that something is to come.
    let (who, said) = after(&[(18, one, 300)], 20.0);
    assert_eq!(who, one, "{said:?}");
    let soon: Vec<String> = eyes.cast.follow.soon.clone();
    let hints = |line: &str| {
        // As far as it may be said one way or another.
        let plain = soon.iter().map(|hint| hint.split('[').next().unwrap());
        // Or, where that is how it begins, as far as it is said one way again.
        let ends = soon
            .iter()
            .filter_map(|hint| Some(hint.strip_prefix('[')?.split_once(']')?.1));
        let mut ends = ends.map(|end| end.replace("{who}", "Dorna"));
        let ended = ends.any(|end| end.len() > 4 && !end.contains('[') && line.ends_with(&end));
        ended
            || plain
                .filter(|hint| hint.len() > 4)
                .any(|hint| line.starts_with(&hint.replace("{who}", "Dorna")))
    };
    assert!(said.iter().any(|[.., line]| hints(line)), "{said:?}");
}

#[test]
fn what_is_told_away_from_the_colony_has_it_wait() {
    // D-554: the view slides aside, the world stands still, one picture comes
    // after another, and then it all goes on.
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path(), false);
    let assets = assets(&session);
    let eyes = looking(&session, &assets);
    let named = eyes.world.component_id("Name").unwrap();
    let slot = eyes.world.set(named).unwrap().slots()[0];
    let who = eyes.world.entities().entity_at(slot).unwrap();
    let camera = antwika_render_wgpu::camera::Camera {
        center: (2.0, 2.0),
        zoom: 30.0,
    };
    let mut director = Director::new(&eyes, camera, 0);
    // A judgement asks for how the colony is governed, once its part is over.
    let judged = Event {
        of: story(&eyes, 21),
        who,
        other: Entity::NONE,
        when: 0,
        amount: 3,
        at: (1.0, 4.0),
        level: 0,
    };
    director.hear(&eyes, &[judged]);
    let mut pages = std::collections::BTreeSet::new();
    let (mut still, mut titles) = (0, Vec::new());
    for _ in 0..60 * 600 {
        director.step(&eyes, 1.0 / 60.0, SIZE, &|_| None);
        let shot = director.shot().unwrap();
        if shot.studio {
            titles.push(shot.title.clone());
            pages.insert((shot.title.clone(), shot.page().unwrap().2.0));
            still += u32::from(director.tempo() == 0.0);
            assert!(shot.names.is_empty() && (0.0..=1.0).contains(&shot.away()));
        } else {
            assert!(shot.away() == 0.0);
        }
    }
    titles.dedup();
    // After the colony as a whole, which comes first of all (D-685).
    let first = ["THE COLONY SO FAR", "WHO RULES, AND HOW"];
    assert_eq!(titles[..2], first, "{titles:?}");
    assert!(titles.len() > 1, "{titles:?}");
    assert!(still > 600, "{still} frames of rest");
    // One picture of each at a time (D-608).
    assert!(pages.iter().all(|(_, page)| *page == 0), "{pages:?}");
    assert!(director.tempo() > 0.0 || director.shot().unwrap().studio);
    // And on a tall screen, where the view is over its picture and not beside.
    let mut director = Director::new(&eyes, camera, 0);
    director.hear(&eyes, &[judged]);
    let pictured = (0..60 * 60).any(|_| {
        director.step(&eyes, 1.0 / 60.0, (SIZE.1, SIZE.0), &|_| None);
        director.shot().unwrap().card.is_some()
    });
    assert!(pictured);
}

#[test]
fn what_is_told_away_from_the_colony_is_drawn_with_the_things_as_they_look() {
    let _gpu = gpu();
    let dir = tempfile::tempdir().unwrap();
    // The colony as it begins: some things, and a bench.
    let mut session = session_of(dir.path(), &FsData);
    let assets = assets(&session);
    let mut pictures = 0;
    let said = televised(&assets, &mut session, (96, 54), (480.0, 8.0), |_, _| {
        pictures += 1;
        Ok(())
    });
    let said = said.unwrap().join("\n");
    assert!(pictures >= 55);
    let away = [
        "[WHAT THE COLONY HAS]",
        "[WHO RULES, AND HOW]",
        "[SOMETHING NEW]",
    ];
    assert!(away.iter().any(|title| said.contains(title)), "{said}");
    // One looked at closer, a thing just made, and a walk round it all (D-563).
    for of in [" OWNS]", "[FRESH FROM THE BENCH]", "more stops"] {
        assert!(said.contains(of), "{of} in {said}");
    }
    assert!(
        said.contains("[SOMETHING NEW]") || said.contains("[WHAT THEY CAN MAKE]"),
        "{said}"
    );
}

/// Two who hate each other, one of them glum, side by side.
struct Foes;

impl DataSource for Foes {
    fn read(&self, path: &str) -> Result<Vec<u8>, DataError> {
        if !path.ends_with("data/world.ron") {
            let bytes = FsData.read(path)?;
            let text = String::from_utf8(bytes).unwrap();
            // Whatever the draw, they come to blows.
            return Ok(text.replace("\"odds\": 45", "\"odds\": 100").into_bytes());
        }
        let path = path.replace("data/world.ron", "data/scenes/minds-pair.ron");
        let text = String::from_utf8(FsData.read(&path)?).unwrap();
        let glum = |line: &str| {
            if line.contains("(id: \"dwarf-1\", ") {
                line.replace("\"Mood\": {}", "\"Mood\": {\"level\": Int(-300)}")
            } else {
                line.to_string()
            }
        };
        let text: Vec<String> = text.lines().map(glum).collect();
        let hates = |who: u32| {
            let whom = 1 - who;
            format!(
                "        (id: \"hates-{who}\", components: {{\"Regard\": {{\"who\": \
                 Signal(Entity(\"dwarf-{who}\")), \"whom\": Signal(Entity(\"dwarf-{whom}\")), \
                 \"warmth\": Int(-700)}}}}),\n"
            )
        };
        let text = text.join("\n");
        let end = text.find("\n    ],").unwrap() + 1;
        let (before, after) = text.split_at(end);
        Ok(format!("{before}{}{}{after}", hates(0), hates(1)).into_bytes())
    }

    fn list(&self, dir: &str) -> Result<Vec<String>, DataError> {
        FsData.list(dir)
    }
}

#[test]
fn two_that_come_to_blows_are_shown_in_blood_and_dust_and_what_came_of_it_counted() {
    let _gpu = gpu();
    let dir = tempfile::tempdir().unwrap();
    let mut session = session_of(dir.path(), &Foes);
    let assets = assets(&session);
    let mut bloody = 0;
    let red = |image: &antwika_shell::Image| {
        let pixels = image.rgba.chunks(4);
        pixels
            .filter(|it| it[0] > 120 && it[1] < 60 && it[2] < 70)
            .count()
    };
    let said = televised(
        &assets,
        &mut session,
        (320, 180),
        (60.0, 0.5),
        |_, image| {
            bloody = bloody.max(red(image));
            Ok(())
        },
    );
    let said = said.unwrap().join("\n");
    assert!(said.contains("[FISTS]"), "{said}");
    assert!(said.contains("[AFTER THE FIGHT]"), "{said}");
    // Not once more: the first blow is the least of it (D-606).
    assert!(!said.contains("[REPLAY]"), "{said}");
    assert!(bloody > 200, "{bloody} pixels of it");
}

#[test]
fn a_map_of_the_level_is_laid_over_it_and_what_just_happened_is_on_a_still() {
    let _gpu = gpu();
    let dir = tempfile::tempdir().unwrap();
    let mut session = session_of(dir.path(), &Foes);
    let mut assets = assets(&session);
    // Two at blows, on a still, with its alert.
    session.run(75).unwrap();
    let framing = antwika_shell::Framing {
        size: (320, 180),
        ..Default::default()
    };
    let still = antwika_shell::screenshot(&assets, session.world(), &framing).unwrap();
    let blood = still.rgba.chunks(4).filter(|it| it[0] > 120 && it[1] < 60);
    assert!(blood.count() > 20);
    // With nothing else to tell of them all, a map.
    let mut session = self::session(dir.path(), false);
    let inspect = assets.appearance.inspect.as_mut().unwrap();
    let cast = inspect.broadcast.as_mut().unwrap();
    (cast.measures, cast.shares, cast.sorrows) = (Vec::new(), Vec::new(), Vec::new());
    let deeper = cast.deeper.as_mut().unwrap();
    deeper.maps.retain(|map| map.0 == "t");
    deeper.adverts.clear();
    cast.people.as_mut().unwrap().ties.0 = "Nothing".into();
    let said = televised(&assets, &mut session, (96, 54), (600.0, 3.0), |_, _| Ok(()));
    let said = said.unwrap().join("\n");
    assert!(said.contains("[HOW IT SEES THE WORLD]"), "{said}");
    // And one with no deeper things to look into flies nothing of a brawl.
    let inspect = assets.appearance.inspect.as_mut().unwrap();
    inspect.broadcast.as_mut().unwrap().deeper = None;
    assert!(antwika_shell::screenshot(&assets, session.world(), &framing).is_ok());
}

#[test]
fn what_a_dwarf_shows_is_what_it_has_on_and_a_miner_faces_its_rock() {
    // D-571, D-572: told by the game's own figures, which read the tile being
    // dug and nothing painted on.
    let text = std::fs::read_to_string("../../packages/games/colony/data/figures.ron").unwrap();
    let figures = antwika_render_wgpu::figure::parse_figures(&text).unwrap();
    let dwarf = &figures.figures["dwarf"];
    let (component, x, y, clips) = dwarf.aims.as_ref().unwrap();
    assert_eq!(
        (component.as_str(), x.as_str(), y.as_str()),
        ("Toil", "x", "y")
    );
    assert_eq!(clips, &["dig"]);
    assert_eq!(dwarf.turned["craft"], 4);
    let looks = |name: &str| dwarf.looks.iter().find(|look| look.0 == name);
    assert_eq!(looks("hat").unwrap().3, ["none"], "bare, till it wears one");
    assert!(looks("helmet").is_none());
    let wears = &figures.gear.as_ref().unwrap().wears;
    let hat = |kind: &str| {
        let worn = wears
            .iter()
            .find(|worn| worn.of.iter().any(|it| it == kind));
        worn.and_then(|worn| worn.looks.get("hat")).cloned()
    };
    assert_eq!(hat("iron-helmet").as_deref(), Some("helm"));
    assert_eq!(hat("straw-hat").as_deref(), Some("wide"));
    assert_eq!(hat("cloth-cap").as_deref(), Some("cap"));
    assert_eq!(hat("miners-hood").as_deref(), Some("hood"));
}

/// The pixels of `picture`, drawn to on `device`.
fn pixels(device: &wgpu::Device, queue: &wgpu::Queue, picture: &wgpu::Texture) -> Vec<u8> {
    let (wide, high) = (picture.width() * 4, picture.height());
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(wide * high),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        picture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(wide),
                rows_per_image: None,
            },
        },
        picture.size(),
    );
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| ());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    buffer.slice(..).get_mapped_range().unwrap().to_vec()
}

/// What of the channel is on at a frame, in short.
fn doing(view: &View) -> Vec<&'static str> {
    let director = view.director().unwrap();
    let shot = director.shot();
    let covered = director.covered();
    let all = [
        (covered.0 > 0.3 && covered.1, "cut closing"),
        (covered.0 > 0.3 && !covered.1, "cut opening"),
        (director.replaying().is_some(), "replay"),
        (director.bout().is_some(), "bout"),
        (director.travel().is_some(), "level change"),
        (shot.is_some_and(|it| it.studio), "studio"),
        (shot.is_some_and(|it| it.line().1 > 0.5), "line"),
        (
            shot.is_some_and(|it| it.stamp.is_some() && it.age < 2.0),
            "stamp",
        ),
    ];
    all.iter().filter(|it| it.0).map(|it| it.1).collect()
}

/// The channel over the world of `data` for `frames` frames of `millis` each, as an app
/// plays it, `again` and again if so, the player pausing for a while at each of
/// `pauses`: of each frame the game was not paused, what the channel was, a picture of
/// it now and then, and what was on.
fn watched(
    (data, again): (&dyn DataSource, bool),
    (frames, millis): (usize, u64),
    pauses: &[usize],
) -> Vec<(u64, Vec<u8>, Vec<&'static str>)> {
    let size = (128, 72);
    let dir = tempfile::tempdir().unwrap();
    let mut session = session_of(dir.path(), data);
    let mut assets = assets(&session);
    let inspect = assets.appearance.inspect.as_mut().unwrap();
    let replays = antwika_render_wgpu::appearance::Replays {
        of: (0..60).map(|what| (what, 2)).collect(),
        apart: 1,
    };
    let cast = inspect.broadcast.as_mut().unwrap();
    cast.replays = again.then_some(replays);
    let (device, queue) = antwika_render_wgpu::headless().unwrap();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let world = session.world();
    let mut view = View::new(device.clone(), queue.clone(), format, &assets, world, size).unwrap();
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let seen = target.create_view(&Default::default());
    view.draw(session.world(), &seen, size, 0.0, "lair");
    view.toggle_channel(session.world());
    let frame = |view: &mut View, session: &mut Session, drawn: bool| {
        let passed = Duration::from_millis(millis);
        session.advance(passed.mul_f32(view.tempo())).unwrap();
        view.passed(passed);
        view.foresee(session);
        view.say(session.sayings());
        view.draw(session.world(), &seen, size, session.blend(), "lair");
        let state = format!(
            "{:?} {:?} {} {} {}",
            view.director().unwrap(),
            view.shown(),
            view.level(),
            session.blend(),
            session.world().tick()
        );
        use std::hash::{Hash, Hasher};
        let mut hasher = std::hash::DefaultHasher::new();
        state.hash(&mut hasher);
        let picture = if drawn {
            pixels(&device, &queue, &target)
        } else {
            Vec::new()
        };
        (hasher.finish(), picture, doing(view))
    };
    let mut all = Vec::new();
    for at in 0..frames {
        let drawn = at % 7 == 0 || pauses.iter().any(|pause| at.abs_diff(*pause) < 2);
        all.push(frame(&mut view, &mut session, drawn));
        if pauses.contains(&at) {
            session.act(Action::TogglePause).unwrap();
            // All but that what was first seen in it is drawn close up within a few
            // frames, one a frame (D-584).
            let stills: Vec<_> = (0..20)
                .map(|_| frame(&mut view, &mut session, true))
                .collect();
            for still in &stills {
                let is = (still.0, &still.2) == (all[at].0, &all[at].2);
                assert!(is, "still, at {at}: {:?}", still.2);
            }
            let drawn = stills.iter().skip(5).all(|still| still.1 == stills[5].1);
            assert!(drawn, "the picture, still, at {at}: {:?}", stills[5].2);
            session.act(Action::TogglePause).unwrap();
        }
    }
    all
}

#[test]
fn the_channel_paused_is_still_and_goes_on_as_if_it_had_not_been() {
    // D-630: whatever is on, no frame of it is another for the pauses between.
    let _gpu = gpu();
    let lair = Lair(true);
    type Play<'a> = (&'a dyn DataSource, bool, (usize, u64), &'a [&'a str]);
    let plays: [Play<'_>; 2] = [
        (
            &lair,
            true,
            (1400, 33),
            &[
                "cut closing",
                "cut opening",
                "replay",
                "bout",
                "line",
                "stamp",
            ],
        ),
        (&Below, false, (1400, 60), &["level change", "studio"]),
    ];
    for (data, again, frames, all) in plays {
        let straight = watched((data, again), frames, &[]);
        let mut pauses = Vec::new();
        for what in all {
            let on = (0..frames.0).filter(|&at| straight[at].2.contains(what));
            let on: Vec<usize> = on.collect();
            assert!(!on.is_empty(), "no {what}");
            pauses.extend([on[0], on[on.len() / 2]]);
        }
        let paused = watched((data, again), frames, &pauses);
        let mut others = 0;
        for (at, (one, other)) in straight.iter().zip(&paused).enumerate() {
            assert_eq!(
                (one.0, &one.2),
                (other.0, &other.2),
                "frame {at}, paused at {pauses:?}"
            );
            let both = one.1.len() == other.1.len();
            // But for what was first seen just before a pause, which is drawn by now.
            let off = one.1.chunks(4).zip(other.1.chunks(4));
            let off = off.filter(|(a, b)| a != b).count();
            assert!(!both || off < 64, "the picture of frame {at}: {off}");
            others += usize::from(both && off > 0);
        }
        assert!(others <= 3, "{others} pictures were others");
    }
}

#[test]
fn paused_the_channel_is_still_looked_at_closer_and_stepped_on() {
    // D-630.
    let _gpu = gpu();
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path(), false);
    let assets = assets(&session);
    let (device, queue) = antwika_render_wgpu::headless().unwrap();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let world = session.world();
    let mut view = View::new(device.clone(), queue, format, &assets, world, SCREEN).unwrap();
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: SCREEN.0,
            height: SCREEN.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let seen = target.create_view(&Default::default());
    let mut controls = Controls::new(session);
    let frames = |view: &mut View, controls: &mut Controls, many: usize| {
        for _ in 0..many {
            let passed = Duration::from_millis(33);
            controls.session.advance(passed).unwrap();
            view.passed(passed);
            view.foresee(&mut controls.session);
            let (world, blend) = (controls.session.world(), controls.session.blend());
            view.draw(world, &seen, SCREEN, blend, "lair");
        }
        view.director().map_or(0.0, |director| director.age)
    };
    frames(&mut view, &mut controls, 1);
    view.toggle_channel(controls.session.world());
    let age = frames(&mut view, &mut controls, 30);
    controls.handle(Input::Key(KeyName::Space), &mut view, SCREEN);
    assert_eq!(frames(&mut view, &mut controls, 30), age);
    // The wheel brings it closer at once, and it stays so.
    let zoom = view.shown().zoom;
    let at = (9.0, 9.0);
    controls.handle(Input::Wheel { lines: 1.0, at }, &mut view, SCREEN);
    assert_eq!(frames(&mut view, &mut controls, 3), age);
    assert!((view.shown().zoom / zoom - 1.2).abs() < 1e-3);
    // A tick stepped on is a tick's time for it too, and no more than that.
    let step = Input::Key(KeyName::Char(".".into()));
    controls.handle(step, &mut view, SCREEN);
    let stepped = frames(&mut view, &mut controls, 9);
    assert!((stepped - age - 1.0 / 15.0).abs() < 1e-4, "{age} {stepped}");
    // Off it, the view is the player's, paused as it is.
    let drag = Input::Drag {
        by: (40.0, 0.0),
        at,
    };
    controls.handle(drag, &mut view, SCREEN);
    assert!(!view.on_air() && controls.session.paused());
    let center = view.shown().center;
    frames(&mut view, &mut controls, 9);
    assert!(view.shown().center != center);
}

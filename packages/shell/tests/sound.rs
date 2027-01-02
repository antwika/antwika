//! The colony's sound (D-705): its sounds file loaded, what the player
//! does heard, and the world heard as it plays.

use antwika_host_static::StaticHost;
use antwika_ports::data_source::{DataError, DataSource};
use antwika_runtime::Runtime;
use antwika_shell::{Controls, Input, KeyName, RATE, Session, Sound, View, load_assets};
use antwika_storage_fs::{FsData, FsStorage};

const COLONY: &str = "../../packages/games/colony/compositions/colony.ron";
const SCREEN: (u32, u32) = (640, 360);

fn session(saves: &std::path::Path) -> Session {
    let host = StaticHost::new()
        .with("common_systems", common_systems::descriptor)
        .with("game_colony", game_colony::descriptor);
    Session::new(
        Box::new(|| Runtime::linked(antwika_engine::api(), antwika_composition::api())),
        COLONY,
        &FsData,
        Box::new(host),
        Box::new(FsStorage::new(saves)),
    )
    .unwrap()
}

/// The colony's files, its sounds file changed: `from` in it made `to`,
/// or, with no `from`, bytes that are no text.
struct Changed(&'static str, &'static str);

impl DataSource for Changed {
    fn read(&self, path: &str) -> Result<Vec<u8>, DataError> {
        let bytes = FsData.read(path)?;
        if !path.ends_with("sounds.ron") {
            return Ok(bytes);
        }
        if self.0.is_empty() {
            return Ok(vec![0xFF]);
        }
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.contains(self.0));
        Ok(text.replace(self.0, self.1).into_bytes())
    }

    fn list(&self, dir: &str) -> Result<Vec<String>, DataError> {
        FsData.list(dir)
    }
}

/// How often the slot `name` has been heard.
fn heard(sound: &Sound, name: &str) -> u64 {
    let counts = sound.counts();
    let slot = counts.iter().find(|(slot, ..)| *slot == name);
    slot.unwrap_or_else(|| panic!("no slot {name}")).1
}

#[test]
fn the_colony_is_heard_and_what_the_player_does() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());
    let assets = load_assets(session.manifest().appearance.as_deref(), &FsData).unwrap();
    let path = session.manifest().sounds.clone();
    let mut sound = Sound::load(path.as_deref(), &FsData, session.world(), RATE)
        .unwrap()
        .expect("the colony names its sounds");
    let (device, queue) = antwika_render_wgpu::headless().unwrap();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut view = View::new(device, queue, format, &assets, session.world(), SCREEN).unwrap();
    let mut controls = Controls::new(session);
    // The first frame: the listener under the sky, and nothing done yet.
    let told = sound.frame(&controls, &mut view);
    assert_eq!(told.room.open, 1.0);
    let act = |input: Input, sound: &mut Sound, controls: &mut Controls, view: &mut View| {
        sound.input(&input);
        assert!(controls.handle(input, view, SCREEN));
        sound.frame(controls, view);
    };
    let key = |key: &str| Input::Key(KeyName::Char(key.into()));
    // Each thing done, and the slot it is heard in.
    let done = [
        (Input::Key(KeyName::Space), "ui.pause"),
        (key("."), "ui.step"),
        (Input::Key(KeyName::Space), "ui.resume"),
        (key("]"), "ui.faster"),
        (key("["), "ui.slower"),
        (key(">"), "ui.level.down"),
        (key("<"), "ui.level.up"),
        (key("r"), "ui.open"),
        (Input::Key(KeyName::Escape), "ui.close"),
        (key("t"), "ui.overlay"),
        (key("b"), "ui.back"),
        (Input::Key(KeyName::F5), "ui.save"),
        (Input::Key(KeyName::F9), "ui.load"),
        (key("c"), "ui.channel.on"),
        (Input::Key(KeyName::Escape), "ui.channel.off"),
        (Input::Click((3.0, 3.0)), "ui.click"),
    ];
    for (input, slot) in done {
        let before = heard(&sound, slot);
        act(input, &mut sound, &mut controls, &mut view);
        assert_eq!(heard(&sound, slot), before + 1, "{slot}");
    }
    // What only its key tells of, and what tells of nothing.
    for (input, slot) in [
        (Input::Key(KeyName::F10), "ui.replay"),
        (Input::Key(KeyName::F6), "ui.reload"),
        (key("3"), "ui.skip"),
    ] {
        sound.input(&input);
        assert_eq!(heard(&sound, slot), 1, "{slot}");
    }
    sound.input(&key("q"));
    sound.input(&Input::Hover((1.0, 1.0)));
    // The colony plays on: its founders walk, and are heard.
    for _ in 0..200 {
        controls.session.run(1).unwrap();
        sound.frame(&controls, &mut view);
    }
    let steps: u64 = ["step.walk", "step.run", "step.goat"]
        .iter()
        .map(|slot| heard(&sound, slot))
        .sum();
    assert!(steps > 0, "{:?}", sound.counts());
    assert_eq!(heard(&sound, "bed.sky"), 1);
    let mut out = vec![0.0; 9600];
    sound.skip();
    sound.render(&mut out);
    assert!(out.iter().any(|sample| sample.abs() > 0.001));
    assert_eq!(sound.mixer().lock().unwrap().rate(), RATE);
}

#[test]
fn a_sounds_file_that_does_not_fit_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());
    let path = session.manifest().sounds.clone();
    let load = |data: &dyn DataSource, path: Option<&str>| {
        Sound::load(path, data, session.world(), RATE).map(|sound| sound.is_some())
    };
    assert_eq!(load(&FsData, None), Ok(false));
    assert!(load(&FsData, Some("no/such.ron")).is_err());
    let path = path.as_deref();
    assert!(
        load(&Changed("", ""), path)
            .unwrap_err()
            .ends_with("not UTF-8")
    );
    let unknown = load(&Changed("slots: [", "slot: ["), path).unwrap_err();
    assert!(unknown.contains("sounds.ron: "), "{unknown}");
    // A recorded sound is looked for in the folder beside the file.
    let named = Changed("\"kui-tick_002.ogg\"", "\"none.wav\"");
    let missing = load(&named, path).unwrap_err();
    assert!(missing.contains("data/sounds/none.wav"), "{missing}");
    let misfit = load(&Changed("Moved(\"Walker\")", "Moved(\"Nobody\")"), path).unwrap_err();
    assert!(misfit.ends_with("no component Nobody"), "{misfit}");
}

/// The names between quotes in the lines of `text` that have `mark`,
/// each line's first after it.
fn names(text: &str, mark: &str) -> Vec<String> {
    let lines = text.lines().filter_map(|line| line.split_once(mark));
    lines
        .filter_map(|(_, rest)| Some(rest.split('"').next()?.to_string()))
        .collect()
}

#[test]
fn its_tables_are_those_of_the_game() {
    let games = std::path::Path::new("../../packages/games");
    let read = |path: &str| std::fs::read_to_string(games.join(path)).unwrap();
    let sound = |path: &str| {
        let file = games.join("colony/data").join(path);
        std::fs::read(file).map_err(|error| format!("{path}: {error}"))
    };
    let bank = antwika_audio::Bank::load(&read("colony/data/sounds.ron"), &sound).unwrap();
    // Every recorded sound in the folder is some slot's, and is credited.
    let credits = read("colony/data/sounds/CREDITS.md");
    for entry in std::fs::read_dir(games.join("colony/data/sounds")).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().to_string();
        if name.ends_with(".ogg") || name.ends_with(".wav") {
            assert!(
                read("colony/data/sounds.ron").contains(&format!("\"{name}\"")),
                "{name} is no slot's"
            );
            assert!(
                credits.contains(&format!("`{name}`")),
                "{name} is not credited"
            );
        }
    }
    let named = |slot: &str, by: &str| {
        let by = Some(by);
        let cue = |cue: &&antwika_audio::Cue| {
            cue.slot == slot && cue.by.as_ref().map(|(component, _)| component.as_str()) == by
        };
        bank.cues.iter().find(cue).unwrap().names.clone()
    };
    // Workshops, by their place in the catalogue.
    let workshops = names(&read("colony/data/content/workshops.ron"), "(name: \"");
    assert_eq!(workshops.len(), 28);
    assert_eq!(named("work.{}", "Workshop"), workshops);
    assert_eq!(named("runs.{}", "Workshop"), workshops);
    // Tasks: each named as it is, or left out.
    let tasks = names(&read("colony/data/minds/tasks.ron"), "    (name: \"");
    let does = named("does.{}", "Mind");
    assert_eq!(does.len(), tasks.len());
    assert!(
        does.iter()
            .zip(&tasks)
            .all(|(does, task)| does.is_empty() || does == task)
    );
    // Species, moves, topics and notes, each from nought, which is none.
    let after = |mut own: Vec<String>| own.split_off(1);
    let vocabulary = read("colony/data/minds/vocabulary.ron");
    let species = vocabulary
        .lines()
        .find(|line| line.trim().starts_with("species: ["));
    let species: Vec<&str> = species.unwrap().split('"').skip(1).step_by(2).collect();
    assert_eq!(after(named("step.{}", "Species")), species[1..]);
    let moves = names(&read("colony/data/content/moves.ron"), "(name: \"");
    assert_eq!(after(named("fight.{}", "Fighter")), moves);
    let constants = |path: &str| {
        let lines = names(&read(path), "pub const ");
        let lower = |line: &String| {
            line.split(':')
                .next()
                .unwrap()
                .to_lowercase()
                .replace('_', "-")
        };
        lines.iter().map(lower).collect::<Vec<String>>()
    };
    let topics = constants("common/components/src/speech.rs");
    assert_eq!(after(named("say.{}", "Utterance")), topics);
    let notes = constants("common/components/src/chronicle.rs");
    assert_eq!(after(named("note.{}", "Note")), notes);
}

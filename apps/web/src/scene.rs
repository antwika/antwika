//! A scene test played back (D-316): a recording, as the scene tests
//! write one with `SCENE_RECORD` set, names the colony scene it was made
//! from and the lines its world and the colony's composition differ by;
//! put back together over the built-in files, the colony plays it as the
//! test did, for as many ticks, deterministic as it is.

use antwika_ports::data_source::{DataError, DataSource};
use antwika_runtime::Runtime;
use antwika_shell::Session;
use antwika_storage_web::MemoryStorage;
use serde::Deserialize;
use std::collections::BTreeMap;

/// The colony's composition and its world, as the built-in files have them.
const COMPOSITION: &str = "games/colony/compositions/colony.ron";
const WORLD: &str = "games/colony/data/world.ron";

/// A step of a line patch: keep so many lines of the original, drop so
/// many, or put these in.
#[derive(Debug, Deserialize, PartialEq, Eq)]
pub enum Step {
    Keep(usize),
    Drop(usize),
    Put(Vec<String>),
}

/// A scene a test played.
#[derive(Debug, Deserialize)]
pub struct Recording {
    /// The test, `scenes.MODULE.NAME`.
    pub test: String,
    /// Which of the test's plays, from 1.
    pub play: u32,
    /// The scene it was made from, of `data/scenes`.
    pub scene: String,
    /// The ticks it was played for.
    pub ticks: u64,
    /// What to watch for as it plays, and what to do then (D-403).
    #[serde(default)]
    pub watches: Vec<antwika_shell::Watch>,
    world: Vec<Step>,
    composition: Vec<Step>,
}

/// `original` with `patch` applied, line by line.
///
/// # Errors
///
/// A patch that keeps or drops more lines than there are.
pub fn apply(original: &str, patch: &[Step]) -> Result<String, String> {
    let mut lines = original.lines();
    let mut out: Vec<String> = Vec::new();
    for step in patch {
        match step {
            Step::Keep(count) => {
                for _ in 0..*count {
                    out.push(lines.next().ok_or("a patch past the end")?.to_string());
                }
            }
            Step::Drop(count) => {
                for _ in 0..*count {
                    lines.next().ok_or("a patch past the end")?;
                }
            }
            Step::Put(put) => out.extend(put.iter().cloned()),
        }
    }
    out.extend(lines.map(str::to_string));
    Ok(out.join("\n") + "\n")
}

/// Files with some laid over others: a recording's world and
/// composition over the built-in ones.
pub struct Overlay<D> {
    under: D,
    over: BTreeMap<String, String>,
}

impl<D> Overlay<D> {
    /// `under`, with the files of `over` in place of its own.
    #[must_use]
    pub fn new(under: D, over: BTreeMap<String, String>) -> Self {
        Self { under, over }
    }
}

impl<D: DataSource> DataSource for Overlay<D> {
    fn read(&self, path: &str) -> Result<Vec<u8>, DataError> {
        self.over.get(path).map_or_else(
            || self.under.read(path),
            |text| Ok(text.clone().into_bytes()),
        )
    }

    fn list(&self, dir: &str) -> Result<Vec<String>, DataError> {
        self.under.list(dir)
    }
}

impl Recording {
    /// The recording `text`.
    ///
    /// # Errors
    ///
    /// Text that is no recording.
    pub fn read(text: &str) -> Result<Recording, String> {
        ron::from_str(text).map_err(|error| format!("a recording: {error}"))
    }

    /// The files it plays: its world and composition over `under`.
    ///
    /// # Errors
    ///
    /// A scene or composition not in `under`, or a patch that does not
    /// fit it.
    pub fn files<D: DataSource>(&self, under: D) -> Result<Overlay<D>, String> {
        let text = |path: &str| {
            under
                .read(path)
                .map_err(|error| format!("{path}: {}", error.reason))
                .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        };
        let mut over = BTreeMap::new();
        let scene = text(&format!("games/colony/data/scenes/{}.ron", self.scene))?;
        over.insert(WORLD.to_string(), apply(&scene, &self.world)?);
        if !self.composition.is_empty() {
            over.insert(
                COMPOSITION.to_string(),
                apply(&text(COMPOSITION)?, &self.composition)?,
            );
        }
        Ok(Overlay { under, over })
    }

    /// A session of the colony playing it, over `under`.
    ///
    /// # Errors
    ///
    /// As [`Recording::files`], or a world that does not compose.
    pub fn session<D: DataSource>(&self, under: D) -> Result<Session, String> {
        let files = self.files(under)?;
        let loader =
            Box::new(|| Runtime::linked(antwika_engine::api(), antwika_composition::api()));
        Session::new(
            loader,
            COMPOSITION,
            &files,
            Box::new(crate::host()),
            Box::new(MemoryStorage::default()),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_patch_puts_back_the_lines_it_was_made_of() {
        let patch = [
            Step::Keep(1),
            Step::Drop(1),
            Step::Put(vec!["x".into()]),
            Step::Keep(1),
        ];
        assert_eq!(apply("a\nb\nc\nd\n", &patch).unwrap(), "a\nx\nc\nd\n");
        assert!(apply("a\n", &[Step::Keep(2)]).is_err());
        assert!(apply("a\n", &[Step::Drop(2)]).is_err());
    }

    #[test]
    fn a_recording_plays_its_scene_over_the_built_in_files() {
        // The treasury scene, its first dwarf's purse emptied by a line
        // put in its place, and the composition with no system changed.
        let scene = String::from_utf8(
            crate::data()
                .read("games/colony/data/scenes/treasury.ron")
                .unwrap(),
        )
        .unwrap();
        let first = scene.lines().next().unwrap();
        let text = format!(
            r#"(test: "scenes.polity.example", play: 1, scene: "treasury", ticks: 3, world: [Drop(1), Put([{first:?}])], composition: [])"#
        );
        let recording = Recording::read(&text).unwrap();
        assert_eq!((recording.play, recording.ticks), (1, 3));
        assert!(recording.watches.is_empty(), "none unless it says");
        // What it watches for, as the scene tests write it (D-403).
        let watched = Recording::read(&text.replace(
            "composition: [])",
            r#"composition: [], watches: [(when: Appears(component: "Stack", is: [("kind", 7)]), then: [Say(text: "Made!", seconds: 3.0), Pause(seconds: 3.0)])])"#,
        ))
        .unwrap();
        assert_eq!(watched.watches.len(), 1);
        assert_eq!(watched.watches[0].then.len(), 2);
        let files = recording.files(crate::data()).unwrap();
        // Its lines as the scene's, a Windows checkout's carriage returns
        // aside (D-317).
        assert_eq!(
            String::from_utf8(files.read(WORLD).unwrap()).unwrap(),
            scene.replace("\r\n", "\n")
        );
        assert!(files.read(COMPOSITION).is_ok());
        assert!(files.list("games/colony/data").is_ok());
        let mut session = recording.session(crate::data()).unwrap();
        session.run(3).unwrap();
        // A composition patched, and recordings that do not fit.
        let patched = text.replace("composition: []", "composition: [Keep(1)]");
        assert!(
            Recording::read(&patched)
                .unwrap()
                .files(crate::data())
                .is_ok()
        );
        assert!(Recording::read("(").is_err());
        let elsewhere = text.replace(r#"scene: "treasury""#, r#"scene: "nowhere""#);
        assert!(
            Recording::read(&elsewhere)
                .unwrap()
                .files(crate::data())
                .is_err()
        );
    }
}

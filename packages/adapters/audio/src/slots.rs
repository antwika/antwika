//! The sounds file: a game's slots, each a sound to be heard, and its
//! cues, each a change in the world that sounds one.
//!
//! A slot has a sound made here till recorded ones are put in it
//! (`files`), so that everything sounds from the first day and what
//! sounds how is a matter of the file alone.

use crate::sample::Sample;
use crate::sound::{Sound, Source};
use crate::synth::Kind;
use serde::Deserialize;
use std::collections::BTreeMap;

fn one() -> f32 {
    1.0
}

fn some() -> f32 {
    0.06
}

fn folder() -> String {
    "sounds".into()
}

/// A slot: one sound of the game.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slot {
    /// Its name, its family before a dot: `step.dwarf`.
    pub name: String,
    /// What it is for, for whoever chooses its sound.
    #[serde(default)]
    pub about: String,
    /// The sound made for it while it has no files.
    pub made: Kind,
    /// Its recorded sounds, Ogg Vorbis or WAV files in the folder, each
    /// played in its turn.
    #[serde(default)]
    pub files: Vec<String>,
    /// How loud it is, beside the others; at nought it is never played.
    #[serde(default = "one")]
    pub gain: f32,
    /// How many times as high as it is of itself.
    #[serde(default = "one")]
    pub pitch: f32,
    /// How much higher or lower each playing may be, as a share.
    #[serde(default = "some")]
    pub vary: f32,
    /// Whether it sounds as long as what sounds it is so, over and over;
    /// if not said, as its made sound does.
    #[serde(default)]
    pub lasts: Option<bool>,
    /// How many times as far as other sounds it carries.
    #[serde(default = "one")]
    pub carries: f32,
}

/// What in the world sounds a cue. A component is named as the world
/// has it, a field as its schema does.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum On {
    /// An entity of the component is on another tile than the tick before.
    Moved(String),
    /// The field is more than the tick before.
    Rose(String, String),
    /// The field is less.
    Fell(String, String),
    /// The field is other than it was.
    Changed(String, String),
    /// The field was nought and is not.
    Set(String, String),
    /// The field is nought and was not.
    Cleared(String, String),
    /// An entity has the component that had not, or is new with it.
    Came(String),
    /// An entity has it no longer, or is gone: heard where it was.
    Went(String),
    /// As long as an entity has the component: a sound that lasts.
    While(String),
    /// As long as the field is not nought.
    WhileSet(String, String),
    /// As long as the field keeps rising: work that comes on.
    Rising(String, String),
    /// Rock dug away, or fallen.
    Dug,
}

impl On {
    /// The component it looks at, and the field, if any.
    #[must_use]
    pub fn of(&self) -> (&str, Option<&str>) {
        match self {
            Self::Moved(component)
            | Self::Came(component)
            | Self::Went(component)
            | Self::While(component) => (component, None),
            Self::Rose(component, field)
            | Self::Fell(component, field)
            | Self::Changed(component, field)
            | Self::Set(component, field)
            | Self::Cleared(component, field)
            | Self::WhileSet(component, field)
            | Self::Rising(component, field) => (component, Some(field)),
            Self::Dug => ("", None),
        }
    }

    /// Whether it sounds as long as it is so.
    #[must_use]
    pub fn lasts(&self) -> bool {
        matches!(self, Self::While(_) | Self::WhileSet(..) | Self::Rising(..))
    }
}

/// A cue: a change in the world, and the slot it sounds.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cue {
    /// The slot; with `{}` in it, the name `by` picks is put there.
    pub slot: String,
    pub on: On,
    /// A component and a field whose value picks a name of `names`, the
    /// first for nought, read of the entity itself if it has the
    /// component, else of the one `at` names; an empty name is a value that does
    /// not sound.
    #[serde(default)]
    pub by: Option<(String, String)>,
    #[serde(default)]
    pub names: Vec<String>,
    /// The name for a value `names` has none for, or an entity without
    /// the component; with none, such an entity does not sound.
    #[serde(default)]
    pub other: Option<String>,
    /// Components the entity must have, and must not.
    #[serde(default)]
    pub with: Vec<String>,
    #[serde(default)]
    pub without: Vec<String>,
    /// Fields that must be one of these values, each a component, a
    /// field and the values.
    #[serde(default)]
    pub only: Vec<(String, String, Vec<u32>)>,
    /// Fields of the entity itself that must be one of these values,
    /// whatever `at` names.
    #[serde(default)]
    pub when: Vec<(String, String, Vec<u32>)>,
    /// For `Moved`: only onto a tile where something of this component
    /// stands, a door or a puddle.
    #[serde(default)]
    pub onto: Option<String>,
    /// A component and its field naming the entity it is heard at, and
    /// that `by`, `with`, `without` and `only` are asked of; else the
    /// entity itself.
    #[serde(default)]
    pub at: Option<(String, String)>,
    /// The ticks at least between two soundings of one entity.
    #[serde(default)]
    pub rest: u32,
    /// Heard wherever the listener is, as loud: news of the whole game.
    #[serde(default)]
    pub everywhere: bool,
}

/// What a bed of sound follows: how much of each the listener's place is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Where {
    /// Under the sky.
    Sky,
    /// Underground, between near walls.
    Close,
    /// Underground, the walls far off.
    Vast,
    /// Far below the surface, the more the deeper.
    Depth,
    /// Everywhere, always.
    Always,
}

/// A bed: a sound that lasts, heard by where the listener is.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bed {
    pub slot: String,
    pub when: Where,
}

/// The sounds file.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sounds {
    /// Where the recorded sounds are, from the file.
    #[serde(default = "folder")]
    pub folder: String,
    pub slots: Vec<Slot>,
    #[serde(default)]
    pub cues: Vec<Cue>,
    #[serde(default)]
    pub beds: Vec<Bed>,
}

/// A slot ready to play: its sounds, one for each file, or the one made.
#[derive(Clone, Debug, PartialEq)]
pub struct Ready {
    pub name: String,
    pub sounds: Vec<Sound>,
    pub carries: f32,
}

/// The slots of a sounds file, ready, and its cues and beds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bank {
    pub slots: Vec<Ready>,
    by_name: BTreeMap<String, usize>,
    pub cues: Vec<Cue>,
    pub beds: Vec<Bed>,
}

impl Cue {
    /// The slots it may sound: its own, or one for each name.
    #[must_use]
    pub fn slots(&self) -> Vec<String> {
        if !self.slot.contains("{}") {
            return vec![self.slot.clone()];
        }
        let names = self
            .names
            .iter()
            .chain(&self.other)
            .filter(|name| !name.is_empty());
        names.map(|name| self.slot.replace("{}", name)).collect()
    }
}

impl Bank {
    /// Reads a sounds file, its recorded sounds read by `read` from
    /// their path in its folder.
    ///
    /// # Errors
    ///
    /// A file that does not parse, a slot named twice, a cue or a bed
    /// for a slot there is none of, or a recorded sound that does not
    /// read.
    pub fn load(
        text: &str,
        read: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    ) -> Result<Self, String> {
        let file: Sounds = ron::from_str(text).map_err(|error| error.to_string())?;
        let mut bank = Self::default();
        for slot in file.slots {
            let lasts = slot.lasts.unwrap_or(slot.made.lasts());
            let sound = |source| Sound {
                source,
                gain: slot.gain,
                pitch: slot.pitch,
                vary: slot.vary,
                lasts,
            };
            let mut sounds = Vec::new();
            for name in &slot.files {
                let path = format!("{}/{name}", file.folder);
                let sample =
                    Sample::read(&read(&path)?).map_err(|error| format!("{path}: {error}"))?;
                sounds.push(sound(Source::Recorded(sample)));
            }
            if sounds.is_empty() {
                sounds.push(sound(Source::Made(slot.made)));
            }
            if bank
                .by_name
                .insert(slot.name.clone(), bank.slots.len())
                .is_some()
            {
                return Err(format!("the slot {} is there twice", slot.name));
            }
            bank.slots.push(Ready {
                name: slot.name,
                sounds,
                carries: slot.carries,
            });
        }
        // Each slot a cue or a bed sounds, and whether it is to last.
        let cued = file.cues.iter().flat_map(|cue| {
            let lasts = cue.on.lasts();
            cue.slots().into_iter().map(move |slot| (slot, lasts))
        });
        let bedded = file.beds.iter().map(|bed| (bed.slot.clone(), true));
        for (name, lasts) in cued.chain(bedded) {
            let slot = bank.slot(&name).ok_or(format!("there is no slot {name}"))?;
            if bank.slots[slot].sounds[0].lasts != lasts {
                let (is, asked) = if lasts {
                    ("ends", "lasts")
                } else {
                    ("lasts", "ends")
                };
                return Err(format!(
                    "the slot {name} {is}, and is sounded by what {asked}"
                ));
            }
        }
        (bank.cues, bank.beds) = (file.cues, file.beds);
        Ok(bank)
    }

    /// What of its cues does not fit `world`: a component or a field
    /// that the world has not.
    #[must_use]
    pub fn misfits(&self, world: &antwika_domain::world::World) -> Vec<String> {
        let mut misfits = Vec::new();
        let mut ask = |slot: &str, component: &str, field: Option<&str>| {
            let id = world.component_id(component);
            let schema = id.and_then(|id| world.schemas().get(usize::try_from(id).ok()?));
            match (schema, field) {
                (None, _) => misfits.push(format!("{slot}: no component {component}")),
                (Some(schema), Some(field)) if schema.field(field).is_none() => {
                    misfits.push(format!("{slot}: {component} has no field {field}"));
                }
                _ => {}
            }
        };
        for cue in &self.cues {
            let (component, field) = cue.on.of();
            if cue.on != On::Dug {
                ask(&cue.slot, component, field);
            }
            let pairs = cue
                .by
                .iter()
                .chain(&cue.at)
                .map(|(component, field)| (component, field));
            let fields = cue.only.iter().chain(&cue.when);
            let fields = fields.map(|(component, field, _)| (component, field));
            for (component, field) in pairs.chain(fields) {
                ask(&cue.slot, component, Some(field));
            }
            for component in cue.with.iter().chain(&cue.without).chain(&cue.onto) {
                ask(&cue.slot, component, None);
            }
        }
        misfits
    }

    /// The slot of the name, by its number.
    #[must_use]
    pub fn slot(&self, name: &str) -> Option<usize> {
        self.by_name.get(name).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wav::wav;

    const FILE: &str = r#"(
        slots: [
            (name: "step.dwarf", about: "a dwarf's foot", made: Step, gain: 0.5),
            (name: "step.other", made: Step, files: ["pad.wav"], lasts: Some(false), carries: 0.5),
            (name: "fire", made: Crackle),
            (name: "bed.sky", made: Wind),
        ],
        cues: [
            (slot: "step.{}", on: Moved("Walker"), by: Some(("Species", "kind")),
             names: ["dwarf"], other: Some("other"), rest: 4),
            (slot: "fire", on: WhileSet("Light", "fuel"), with: ["Tile"], without: ["Wing"],
             only: [("Tile", "z", [1])], when: [("Light", "lit", [1])], onto: Some("Door"),
             at: Some(("Light", "holder"))),
            (slot: "fire", on: Rising("Toil", "progress")),
            (slot: "step.dwarf", on: Dug),
        ],
        beds: [(slot: "bed.sky", when: Sky)],
    )"#;

    fn read(path: &str) -> Result<Vec<u8>, String> {
        match path {
            "sounds/pad.wav" => Ok(wav(&[0.5; 8], 48_000)),
            _ => Err(format!("{path}: no such file")),
        }
    }

    #[test]
    fn a_file_gives_its_slots_made_or_recorded() {
        let bank = Bank::load(FILE, &read).expect("the file");
        assert_eq!(
            (bank.slots.len(), bank.cues.len(), bank.beds.len()),
            (4, 4, 1)
        );
        let step = &bank.slots[bank.slot("step.dwarf").expect("a slot")];
        assert_eq!(
            step.sounds,
            vec![Sound {
                gain: 0.5,
                vary: 0.06,
                ..Sound::made(Kind::Step)
            }]
        );
        let pad = &bank.slots[bank.slot("step.other").expect("a slot")];
        assert!(matches!(pad.sounds[0].source, Source::Recorded(_)) && pad.carries == 0.5);
        assert!(bank.slots[2].sounds[0].lasts && bank.slot("none").is_none());
        assert_eq!(bank.cues[0].slots(), vec!["step.dwarf", "step.other"]);
        assert_eq!(bank.cues[0].on.of(), ("Walker", None));
        assert_eq!(bank.cues[1].on.of(), ("Light", Some("fuel")));
        assert!(bank.cues[1].on.lasts() && !bank.cues[0].on.lasts());
        assert_eq!(On::Dug.of(), ("", None));
        assert!(bank.cues[2].on.lasts());
    }

    #[test]
    fn what_does_not_fit_is_refused() {
        let wrong = |from: &str, to: &str| Bank::load(&FILE.replace(from, to), &read);
        assert!(wrong("slots:", "slot:").is_err());
        assert!(wrong("pad.wav", "none.wav").is_err());
        assert_eq!(
            wrong("\"fire\", made", "\"step.dwarf\", made").unwrap_err(),
            "the slot step.dwarf is there twice"
        );
        assert_eq!(
            wrong("Some(\"other\")", "Some(\"bat\")").unwrap_err(),
            "there is no slot step.bat"
        );
        assert_eq!(
            wrong("slot: \"bed.sky\"", "slot: \"bed.deep\"").unwrap_err(),
            "there is no slot bed.deep"
        );
        assert_eq!(
            wrong("on: Moved(\"Walker\")", "on: While(\"Walker\")").unwrap_err(),
            "the slot step.dwarf ends, and is sounded by what lasts"
        );
        assert_eq!(
            wrong("\"fire\", on: Rising", "\"fire\", on: Rose").unwrap_err(),
            "the slot fire lasts, and is sounded by what ends"
        );
        let bad = |_: &str| Ok(b"not a wav".to_vec());
        assert!(
            Bank::load(FILE, &bad)
                .unwrap_err()
                .starts_with("sounds/pad.wav: ")
        );
    }

    #[test]
    fn what_the_world_has_not_is_told_of() {
        use antwika_domain::schema::{ComponentSchema, FieldKind, FieldSchema};
        let schema = |name: &str, fields: &[&str]| ComponentSchema {
            name: name.into(),
            version: 1,
            fields: fields
                .iter()
                .map(|field| FieldSchema {
                    name: (*field).into(),
                    kind: FieldKind::U32,
                    merge: None,
                    conserved: false,
                })
                .collect(),
        };
        let bank = Bank::load(FILE, &read).expect("the file");
        let schemas = vec![
            schema("Walker", &[]),
            schema("Species", &["kind"]),
            schema("Light", &["fuel", "holder"]),
            schema("Tile", &["x"]),
            schema("Toil", &["progress"]),
            schema("Wing", &[]),
        ];
        let world = antwika_domain::world::World::new(schemas, 1).expect("a world");
        assert_eq!(
            bank.misfits(&world),
            vec![
                "fire: Tile has no field z",
                "fire: Light has no field lit",
                "fire: no component Door"
            ]
        );
    }
}

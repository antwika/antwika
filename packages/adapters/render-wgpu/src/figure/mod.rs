//! Creatures drawn of separate pieces (D-559): a head, a beard, a hat, hands
//! and what is in them, each of flat folded sheets (`sheet`, D-590), put where a
//! movement has them, and painted small, all at once (`paint`), with what is
//! drawn on them last, a face (`drawn`). What a figure is made of and how it moves is data; what
//! one looks like, wears and holds is asked of the world by the scene.

pub mod cast;
pub mod cells;
mod drawn;
pub mod large;
pub mod paint;
pub mod sheet;
mod stains;
pub mod tiles;

use crate::Image;
use crate::tileset::Tileset;
use paint::{Canvas, Paint, Picture, Shade, blend, tones};
use serde::Deserialize;
use sheet::{Cut, Form, Place, added, bright, mixed, seen, times, tipped};
use std::collections::BTreeMap;

/// The pixels a side of a finished picture: two tiles.
pub const SIDE: i32 = 64;
/// Where in it a creature stands.
pub const FEET: (i32, i32) = (32, 50);
/// Of a tile's thirty-two rows, the one furniture that is before one on it
/// reaches down to, and the highest it hides one from.
const FOOT: u32 = 27;
const WAIST: u32 = 14;
/// How dark the shadow under one is.
const SHADOW: u8 = 84;
/// A whole turn.
const TURN: f32 = std::f32::consts::TAU;

/// All figures, as their file has them.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Figures {
    /// The colours, each as `rrggbb`: its own, its shadows and lights made of it.
    pub ramps: BTreeMap<String, String>,
    /// What the line about a creature is drawn with, and its eyes.
    pub ink: String,
    /// The file of the models artists make (D-593), relative to this one: pieces of
    /// its figures, and shapes, besides its own. None, if empty.
    #[serde(default)]
    pub models: String,
    /// The shapes of things held or worn, each about where it is held.
    #[serde(default)]
    pub shapes: BTreeMap<String, Vec<Sheet>>,
    pub figures: BTreeMap<String, Figure>,
    /// How what one has on it is read.
    #[serde(default)]
    pub gear: Option<Gear>,
    /// Those who fight, and how each move of it looks (D-584).
    #[serde(default)]
    pub fights: Option<Fights>,
    /// What shows on one that is wounded (D-562): the component of a wound, on
    /// a part of it, its field, how bad it must be, and the look it makes, `on`.
    #[serde(default)]
    pub wounds: Option<(String, String, u32, String)>,
    /// How they walk over open ground off the tiles they go by (D-670).
    #[serde(default)]
    pub strolls: Option<Strolls>,
}

/// How it is read where one that walks is to go straight, and what is in its way
/// (D-670).
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Strolls {
    /// A component of one that walks, and its fields: where it goes straight to,
    /// across, down and its level, and whether it does.
    pub way: String,
    pub to: (String, String, String),
    pub set: String,
    /// The components whose bits say where there is rock, or no floor.
    pub ground: Vec<String>,
    /// The components of what stands on a tile and is not walked over but where the
    /// way leads.
    pub stands: Vec<String>,
}

/// What artists have modelled (D-593), made of their files by
/// `scripts/art/models.py`.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Models {
    /// Colours of their own, besides the figures'.
    pub ramps: BTreeMap<String, String>,
    /// The pieces of each figure.
    pub figures: BTreeMap<String, Vec<Piece>>,
    /// The shapes of things held.
    pub shapes: BTreeMap<String, Vec<Sheet>>,
}

impl Figures {
    /// These with the pieces, shapes and colours of `models`.
    ///
    /// # Errors
    ///
    /// Pieces of a figure there is none of, or a colour or shape there is already.
    pub fn with(mut self, models: Models) -> Result<Self, String> {
        for (name, pieces) in models.figures {
            let figure = self.figures.get_mut(&name);
            let figure = figure.ok_or_else(|| format!("a model of no figure: {name}"))?;
            figure.pieces.extend(pieces);
        }
        for (name, color) in models.ramps {
            if self.ramps.insert(name.clone(), color).is_some() {
                return Err(format!("a colour twice: {name}"));
            }
        }
        for (name, sheets) in models.shapes {
            if self.shapes.insert(name.clone(), sheets).is_some() {
                return Err(format!("a shape twice: {name}"));
            }
        }
        Ok(self)
    }
}

/// How it is read what one in a fight is at (D-584): a component on it, and its
/// fields: `ended`, nothing while it goes on; the one it is at; the number of its
/// move, nothing while it stands on its guard; the tick it began that, the one it
/// lands at, and the one it is through at; and the thing it does it with.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Fights {
    pub component: String,
    pub ended: String,
    pub foe: String,
    pub act: String,
    pub since: String,
    pub lands: String,
    pub until: String,
    pub what: String,
    /// By a move's number, its guard first: its clip; how far toward its foe it
    /// goes with it, and how far aside, both of the way there.
    pub moves: Vec<(String, f32, f32)>,
    /// The number of the move that lets the thing fly.
    pub throws: u32,
    /// Those by it (D-600): a component, its field of whom each looks at, that of
    /// what it does, and the clip of each, by its number; none, that it stands.
    #[serde(default)]
    pub by: Option<(String, String, String, Vec<String>)>,
}

/// What something is from so much up, the most first.
pub type Bands = Vec<(i32, String)>;

/// A creature: its pieces, where they are, and how it moves.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Figure {
    /// Another it is made and moves as, but for what it says itself.
    pub like: String,
    /// The places that move, each where it is at rest.
    pub rest: BTreeMap<String, Place>,
    /// The places that go with another, each by whose name.
    pub rides: BTreeMap<String, String>,
    pub pieces: Vec<Piece>,
    /// The shape keys its looks put on (D-595), such as an eye shut: of each list
    /// the first whose look, by its name, is what it is to be; none, if empty.
    pub poses: Vec<Vec<(String, String, String)>>,
    /// The places nothing is drawn at while a look is so (D-620), each the look, what it
    /// is and the place; but for what is held there, and what is there for that look.
    pub gone: Vec<(String, String, String)>,
    pub clips: BTreeMap<String, Clip>,
    /// How wide and deep its shadow is.
    pub shadow: (f32, f32),
    /// The place its portrait is of.
    pub portrait: Place,
    /// Its looks: each a name, the component and field it is by, and what it
    /// is by the field's value, round the list.
    pub looks: Vec<(String, String, String, Vec<String>)>,
    /// Its looks by how much there is of something (D-590): each a name, the
    /// component and field it is by, and what it is from so much up, the most
    /// first.
    pub bands: Vec<(String, String, String, Bands)>,
    /// What it is at: a component and its field, and the movement for each
    /// value, the last for all above.
    pub acts: Option<(String, String, Vec<String>)>,
    /// The field of that component set once it is where it does it.
    pub there: String,
    /// The component and field that say it sleeps.
    pub sleeps: Option<(String, String)>,
    /// How it goes about (D-604): a component, its field of that, and the clip of
    /// each way by its number, walking first.
    pub gaits: Option<(String, String, Vec<String>)>,
    /// The component of one that is dead.
    pub falls: String,
    /// The tile it works: a component, its fields across and down, and the
    /// movements it is looked at in.
    pub aims: Option<(String, String, String, Vec<String>)>,
    /// The movements it is drawn nearer at to what it works, and how much, in tiles
    /// (D-672).
    pub leans: Option<(f32, Vec<String>)>,
    /// Whom or what it turns to first, at what it does: a component and the
    /// field that names it.
    pub minds: Option<(String, String)>,
    /// The way it faces at some movements, whatever it works at (D-571).
    pub turned: BTreeMap<String, u8>,
    /// The figure one is drawn as while it has a component: one not grown yet
    /// (D-580).
    pub young: Option<(String, String)>,
    /// Whether it has hands and wears things, read as the gear says.
    pub geared: bool,
}

/// A piece of a creature.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Piece {
    /// The place it goes with, and where from there it is.
    pub on: String,
    pub at: Place,
    /// The angle it is tipped by, by its name in the clips.
    pub tips: String,
    /// The looks it is there in, each its name and what it may be; `!` before
    /// a name, what it may not.
    pub when: Vec<(String, Vec<String>)>,
    pub sheets: Vec<Sheet>,
    /// Whether it is drawn on what is behind it, as an eye is (D-595): fitted to
    /// whole pixels, in its plain colours, and seen from its front alone.
    pub drawn: bool,
    /// Whether it is drawn on what else is drawn so: a patch on an eye (D-620).
    pub over: bool,
    /// How much larger it is, a step of fullness.
    pub grows: f32,
    /// A shape held or worn, by the look that names it.
    pub shape: String,
    /// An arm or a leg, from a place on `on` to another.
    pub limb: Option<Limb>,
}

/// A sheet, or some alike, and its colour.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Sheet {
    pub form: Form,
    /// The ramp it is in; with `-` or `+` after it, darker or lighter.
    pub ramp: String,
    /// The ramp of every other one of a ring, if not the same.
    #[serde(default)]
    pub then: String,
    #[serde(default)]
    pub shade: Shade,
    #[serde(default)]
    pub glows: bool,
}

/// An arm or a leg: from `at` of its piece to the place `to`, so thick at each
/// end, and what is at the end of it, a hand.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Limb {
    pub to: String,
    pub thick: (f32, f32),
    pub ramp: String,
    #[serde(default)]
    pub cut: Cut,
    #[serde(default)]
    pub end: Option<(f32, String)>,
}

/// A movement: over so many seconds, or as many pixels walked, its frames, and
/// where the places that move are at some of them, by share of the whole.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Clip {
    pub lasts: f32,
    #[serde(default)]
    pub walked: bool,
    pub frames: u32,
    /// Whether it lies: tipped so far, and so high above the ground.
    #[serde(default)]
    pub lies: Option<(f32, Place)>,
    /// From when to when its eyes are shut, by share of the whole: a frame more.
    #[serde(default)]
    pub blinks: Option<(f32, f32)>,
    #[serde(default)]
    pub keys: Vec<(f32, Key)>,
}

/// Where some places are, and how far things are tipped, at a moment.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Key {
    pub places: BTreeMap<String, Place>,
    pub tips: BTreeMap<String, f32>,
    /// How much its shape keys are on (D-595), besides what its looks put on.
    pub shapes: BTreeMap<String, f32>,
}

/// How what one has on it is read (D-559).
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Gear {
    /// What a thing hangs from, and how: a component, its fields, and what
    /// they are for a part, a thing held, inside, or worn.
    pub links: (String, String, String),
    pub part: u32,
    pub held: u32,
    pub inside: u32,
    pub worn: u32,
    /// What a hand has.
    pub hand: String,
    /// The component and field of a thing's kind.
    pub kind: (String, String),
    /// How many things fit in what is worn.
    pub room: (String, String),
    /// The shape a thing held is drawn with, by its kind's tile; its ramps; and
    /// whether it is carried in both arms. One of none is drawn as it lies.
    pub holds: Vec<Held>,
    /// What wearing a thing makes of a look, by its kind's tile.
    pub wears: Vec<Worn>,
}

/// Things held that are drawn alike.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Held {
    pub of: Vec<String>,
    pub shape: String,
    pub ramps: BTreeMap<String, String>,
    pub both: bool,
}

/// Things worn that are drawn alike: each look it makes, by its name.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Worn {
    pub of: Vec<String>,
    pub looks: BTreeMap<String, String>,
}

/// What is in a hand, or in both arms: a shape in its ramps, or a tile.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Thing {
    Shape(String, Vec<(String, String)>),
    Tile(u16),
}

/// How a creature looks and what it is at, all its picture depends on but the
/// frame and the way it faces.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Stance {
    pub figure: String,
    /// Each look, by its name: `hat`, `hair`, `pack`.
    pub looks: BTreeMap<String, String>,
    /// What it holds, by the look that shows it: `right`, `left`, `load`.
    pub holds: BTreeMap<String, Thing>,
    /// How full its pack is, in steps.
    pub full: u8,
    pub clip: String,
    /// What it was at just before, as it goes over to this (D-614): that clip, the
    /// frame it was in, and how far over it is, in quarters.
    pub after: Option<(String, u32, u8)>,
}

impl Clip {
    /// Which of its frames is on after so long: seconds, or pixels walked.
    #[must_use]
    pub fn frame(&self, gone: f32) -> u32 {
        let frames = self.frames.max(1);
        let share = (gone / self.lasts.max(1e-3)).rem_euclid(1.0);
        match self.blinks {
            Some((from, to)) if (from..to).contains(&share) => frames,
            _ => ((share * frames as f32) as u32).min(frames - 1),
        }
    }

    /// How far through it `frame` is, and whether it blinks in it.
    fn share(&self, frame: u32) -> (f32, bool) {
        let frames = self.frames.max(1);
        match self.blinks {
            Some((from, _)) if frame >= frames => {
                ((from * frames as f32).floor() / frames as f32, true)
            }
            _ => (frame as f32 / frames as f32, false),
        }
    }

    /// `value` of the keys, `share` of the way through: eased from the last
    /// that has it to the next, round again.
    fn at<T: Copy>(
        &self,
        share: f32,
        value: impl Fn(&Key) -> Option<T>,
        between: impl Fn(T, T, f32) -> T,
    ) -> Option<T> {
        let keys = self.keys.iter();
        let keys: Vec<(f32, T)> = keys
            .filter_map(|(at, key)| Some((*at, value(key)?)))
            .collect();
        let next = keys.iter().position(|key| key.0 > share);
        let (first, last) = (*keys.first()?, *keys.last()?);
        let (from, to) = match next {
            Some(0) => ((last.0 - 1.0, last.1), first),
            Some(at) => (keys[at - 1], keys[at]),
            None => (last, (first.0 + 1.0, first.1)),
        };
        let along = ((share - from.0) / (to.0 - from.0).max(1e-4)).clamp(0.0, 1.0);
        Some(between(from.1, to.1, along * along * (3.0 - 2.0 * along)))
    }
}

/// All there is to draw figures with: their file, its colours read, and the
/// pictures of things that are drawn as they lie.
#[derive(Debug)]
pub struct Book {
    pub file: Figures,
    ramps: BTreeMap<String, [u8; 3]>,
    ink: [u8; 3],
    /// The tiles' pixels, for a thing of no shape of its own.
    atlas: Image,
    columns: u32,
}

/// Parses a file of figures.
///
/// # Errors
///
/// Text that is not one.
pub fn parse_figures(text: &str) -> Result<Figures, String> {
    ron::from_str(text).map_err(|error| error.to_string())
}

/// Parses a file of models (D-593).
///
/// # Errors
///
/// Text that is not one.
pub fn parse_models(text: &str) -> Result<Models, String> {
    ron::from_str(text).map_err(|error| error.to_string())
}

fn color(text: &str) -> Option<[u8; 3]> {
    let part = |at: usize| u8::from_str_radix(text.get(at..at + 2)?, 16).ok();
    (text.len() == 6).then_some([part(0)?, part(2)?, part(4)?])
}

impl Book {
    /// The figures of `file`, in its colours as `shown` shows them, with the
    /// tiles of `atlas` for what has no shape of its own.
    ///
    /// # Errors
    ///
    /// A colour that is none, or a name nothing has: of a ramp, a place, a
    /// shape or a movement.
    pub fn new(
        mut file: Figures,
        tileset: &Tileset,
        atlas: &Image,
        shown: impl Fn(u8) -> u8,
    ) -> Result<Self, String> {
        let read = |text: &str| {
            let color = color(text).ok_or_else(|| format!("no colour: {text}"))?;
            Ok::<_, String>(color.map(&shown))
        };
        let mut ramps = BTreeMap::new();
        for (name, color) in &file.ramps {
            ramps.insert(name.clone(), read(color)?);
        }
        let ink = read(&file.ink)?;
        // One like another has what that has and it does not say.
        let all = file.figures.clone();
        for (name, figure) in file.figures.iter_mut().filter(|it| !it.1.like.is_empty()) {
            let of = all.get(&figure.like);
            let of = of.ok_or_else(|| format!("{name}: like no figure {}", figure.like))?;
            let own = std::mem::replace(figure, of.clone());
            figure.looks = own.looks;
            figure.bands = own.bands;
            figure.acts = own.acts.or_else(|| of.acts.clone());
            figure.geared = own.geared;
            figure.young = own.young;
        }
        let book = Self {
            ramps,
            ink,
            atlas: atlas.clone(),
            columns: tileset.columns.max(1),
            file,
        };
        book.checked()?;
        Ok(book)
    }

    /// Whether all its names are of something.
    fn checked(&self) -> Result<(), String> {
        let ramp = |name: &str| {
            let name = name.trim_end_matches(['-', '+']);
            // Of a look, what it is when not told of.
            let or = name
                .strip_prefix('$')
                .map(|it| it.split_once('|').map_or("", |it| it.1));
            let of = or.unwrap_or(name);
            let known = of.is_empty() || self.ramps.contains_key(of);
            known.then_some(()).ok_or(format!("no ramp {of}"))
        };
        let sheet = |sheet: &Sheet| {
            ramp(&sheet.ramp)?;
            ramp(&sheet.then)
        };
        self.file.shapes.values().flatten().try_for_each(sheet)?;
        for (name, figure) in &self.file.figures {
            let young = figure.young.as_ref().map(|it| &it.1);
            let missing = young.filter(|&young| !self.file.figures.contains_key(young));
            missing.map_or(Ok(()), |young| Err(format!("{name}: no figure {young}")))?;
            let place = |of: &str| {
                let known = of.is_empty() || figure.rest.contains_key(of);
                known.then_some(()).ok_or(format!("{name}: no place {of}"))
            };
            for piece in &figure.pieces {
                piece.sheets.iter().try_for_each(sheet)?;
                place(&piece.on)?;
                piece.limb.iter().try_for_each(|limb| place(&limb.to))?;
            }
            for (from, to) in &figure.rides {
                place(from)?;
                place(to)?;
            }
            let acts = figure.acts.iter().flat_map(|acts| &acts.2);
            for clip in acts.map(String::as_str).chain(["stand", "walk"]) {
                let known = figure.clips.contains_key(clip);
                known
                    .then_some(())
                    .ok_or(format!("{name}: no movement {clip}"))?;
            }
        }
        let holds = self.file.gear.iter().flat_map(|gear| &gear.holds);
        for held in holds {
            let known = self.file.shapes.contains_key(&held.shape);
            known
                .then_some(())
                .ok_or(format!("no shape {}", held.shape))?;
            held.ramps.values().try_for_each(|name| ramp(name))?;
        }
        Ok(())
    }

    /// The movement `stance` is at, if there is one of that name.
    #[must_use]
    pub fn clip(&self, stance: &Stance) -> Option<&Clip> {
        self.file
            .figures
            .get(&stance.figure)?
            .clips
            .get(&stance.clip)
    }

    /// The colour called `name`, grey if there is none; one that begins with `$`,
    /// as `looks` have it, or as stands after it: `$belt|leather`; darker or
    /// lighter, if it ends so.
    fn color(&self, name: &str, looks: &dyn Fn(&str) -> Option<String>) -> [u8; 3] {
        let (own, turns) = name.split_at(name.trim_end_matches(['-', '+']).len());
        let named = match own.strip_prefix('$') {
            Some(look) => {
                let (look, or) = look.split_once('|').unwrap_or((look, ""));
                looks(look).unwrap_or_else(|| or.to_string())
            }
            None => own.to_string(),
        };
        let color = self.ramps.get(&named).copied().unwrap_or([128; 3]);
        turns.chars().fold(color, |color, turn| match turn {
            '-' => blend(color, [40, 22, 58], 0.2),
            _ => blend(color, [255, 240, 210], 0.16),
        })
    }

    /// The tile numbered `tile` as it lies, its picture alone.
    fn lying(&self, tile: u16) -> Vec<[u8; 4]> {
        let tile = u32::from(tile);
        let (left, top) = (tile % self.columns * 32, tile / self.columns * 32);
        let pixel = |index: u32| {
            let pixel = self.atlas.pixel(left + index % 32, top + index / 32);
            // Not the shadow it has on the floor.
            if pixel[3] == 255 { pixel } else { [0; 4] }
        };
        (0..32 * 32).map(pixel).collect()
    }

    /// The one pose `over` of the way from one of `figure`'s movements to another,
    /// each so far through (D-614).
    fn between(
        figure: &Figure,
        (from, was): (&Clip, f32),
        (to, is): (&Clip, f32),
        over: f32,
    ) -> Clip {
        let even = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let places = figure.rest.iter().map(|(name, rest)| {
            let of = |clip: &Clip, share| {
                let at = clip.at(share, |key| key.places.get(name).copied(), mixed);
                at.unwrap_or(*rest)
            };
            (name.clone(), mixed(of(from, was), of(to, is), over))
        });
        let much = |of: fn(&Key) -> &BTreeMap<String, f32>| {
            let keys = from.keys.iter().chain(&to.keys);
            let names = keys.flat_map(|(_, key)| of(key).keys().cloned());
            let value = |name: String| {
                let at = |clip: &Clip, share| {
                    let at = clip.at(share, |key| of(key).get(&name).copied(), even);
                    at.unwrap_or(0.0)
                };
                let value = even(at(from, was), at(to, is), over);
                (name, value)
            };
            names.map(value).collect::<BTreeMap<String, f32>>()
        };
        let key = Key {
            places: places.collect(),
            tips: much(|key| &key.tips),
            shapes: much(|key| &key.shapes),
        };
        // It sinks down and gets up, too.
        let lies = (from.lies.is_some() || to.lies.is_some()).then(|| {
            let (a, b) = (from.lies.unwrap_or_default(), to.lies.unwrap_or_default());
            (even(a.0, b.0, over), mixed(a.1, b.1, over))
        });
        Clip {
            lasts: 1.0,
            frames: 1,
            lies,
            keys: vec![(0.0, key)],
            ..Clip::default()
        }
    }

    /// Where each place of `figure` is, `share` of the way through `clip`.
    fn places(figure: &Figure, clip: &Clip, share: f32) -> BTreeMap<String, Place> {
        let own = |name: &String, rest: &Place| {
            let moved = clip.at(share, |key| key.places.get(name).copied(), mixed);
            moved.unwrap_or(*rest)
        };
        let own: BTreeMap<String, Place> = figure
            .rest
            .iter()
            .map(|(name, rest)| (name.clone(), own(name, rest)))
            .collect();
        // With whatever each goes with, and that with its own.
        let whole = |name: &String| {
            let mut at = own[name];
            let mut on = name;
            for _ in 0..4 {
                let Some(next) = figure.rides.get(on) else {
                    break;
                };
                (at, on) = (added(at, own[next]), next);
            }
            at
        };
        own.keys().map(|name| (name.clone(), whole(name))).collect()
    }

    /// One that stands so, at the frame `frame` of what it is at, facing `way`,
    /// with nothing under it: `by` pixels to an art pixel.
    fn painted(&self, stance: &Stance, frame: u32, way: u8, by: i32) -> Picture {
        let mut canvas = Canvas::new(SIDE, by);
        let figure = self.file.figures.get(&stance.figure);
        let clip = figure.and_then(|figure| figure.clips.get(&stance.clip));
        let Some((figure, clip)) = figure.zip(clip) else {
            return canvas.painted(self.ink);
        };
        let (share, blinks) = clip.share(frame);
        let after = stance.after.as_ref();
        let after = after.and_then(|after| Some((figure.clips.get(&after.0)?, after)));
        let over = after.map(|(from, &(_, was, over))| {
            let was = (from, from.share(was).0);
            Self::between(figure, was, (clip, share), f32::from(over) / 4.0)
        });
        let (clip, share, blinks) = match &over {
            Some(over) => (over, 0.0, false),
            None => (clip, share, blinks),
        };
        let places = Self::places(figure, clip, share);
        let rest = Self::places(figure, &Clip::default(), 0.0);
        let (lies, lifted) = clip.lies.unwrap_or_default();
        let scale = by as f32;
        // Where a place of its own is in the picture, and how near it is.
        let shown = |at: Place| {
            let (x, y, near) = seen(added(tipped(at, lies), lifted), way);
            let feet = (FEET.0 as f32, FEET.1 as f32);
            ((x + feet.0) * scale, (y + feet.1) * scale, near * scale)
        };
        // What goes with a place goes by whole pixels, and looks no other for it.
        let moved = |on: &str| {
            let of = |all: &BTreeMap<String, Place>| all.get(on).copied().unwrap_or_default();
            let (at, from) = (shown(of(&places)), shown(of(&rest)));
            let whole = |to: f32, from: f32| {
                let by = (to - from) / scale;
                (by.round() - by) * scale
            };
            (of(&places), (whole(at.0, from.0), whole(at.1, from.1)))
        };
        let mut own_looks = stance.looks.clone();
        own_looks.extend(blinks.then(|| ("eyes".to_string(), "shut".to_string())));
        let looks = |name: &str| own_looks.get(name).cloned();
        // How much a shape key is on: by how it looks, or as the movement has it.
        let poses = figure.poses.iter().filter_map(|all| {
            let mut all = all.iter();
            all.find(|(look, is, _)| own_looks.get(look).map_or("", String::as_str) == is)
        });
        let poses: Vec<&str> = poses.map(|(_, _, key)| key.as_str()).collect();
        let much = |name: &str| {
            let moved = clip.at(
                share,
                |key| key.shapes.get(name).copied(),
                |a, b, t| a + (b - a) * t,
            );
            let posed = if poses.contains(&name) { 1.0 } else { 0.0 };
            moved.unwrap_or(0.0).max(posed)
        };
        let lost = |piece: &Piece| {
            let at = piece.limb.as_ref().map_or(&piece.on, |limb| &limb.to);
            figure.gone.iter().any(|(look, is, place)| {
                let so = own_looks.get(look) == Some(is) && place == at;
                so && piece.shape.is_empty() && !piece.when.iter().any(|it| it.0 == *look)
            })
        };
        let there = |piece: &&Piece| {
            !lost(piece)
                && piece.when.iter().all(|(name, may)| {
                    let (name, not) = match name.strip_prefix('!') {
                        Some(name) => (name, true),
                        None => (name.as_str(), false),
                    };
                    let own = own_looks.get(name).map_or("", String::as_str);
                    may.iter().any(|may| may == own) != not
                })
        };
        let mut lay = |sheet: &Sheet,
                       looks: &dyn Fn(&str) -> Option<String>,
                       put: &dyn Fn(Place) -> Place,
                       off: (f32, f32)| {
            let paint = |name: &str| {
                let tones = tones(self.color(name, looks));
                Paint {
                    tones,
                    line: blend(tones[0], self.ink, 0.5),
                    shade: sheet.shade,
                    glows: sheet.glows,
                }
            };
            let first = paint(&sheet.ramp);
            let then = if sheet.then.is_empty() {
                first
            } else {
                paint(&sheet.then)
            };
            let posed = sheet.form.posed(&much);
            let form = posed.as_ref().unwrap_or(&sheet.form);
            form.faces(&mut |corners, nth| {
                let corners: Vec<Place> = corners.into_iter().map(put).collect();
                let light = bright(
                    &corners
                        .iter()
                        .map(|&at| tipped(at, lies))
                        .collect::<Vec<_>>(),
                    way,
                );
                let corners: Vec<Place> = corners
                    .into_iter()
                    .map(|at| added(shown(at), (off.0, off.1, 0.0)))
                    .collect();
                canvas.lay(&corners, light, if nth % 2 == 0 { first } else { then });
            });
        };
        // What is drawn on it: where each piece is seen, and its colour. One that
        // stands has all of a piece as high as the middle of its face is seen, or one
        // eye would be lower than the other.
        let drawn = |sheets: &[Sheet], put: &dyn Fn(Place) -> Place, off: (f32, f32)| {
            let mut parts: Vec<drawn::Part> = Vec::new();
            for sheet in sheets {
                let color = self.color(&sheet.ramp, &looks);
                let posed = sheet.form.posed(&much);
                let form = posed.as_ref().unwrap_or(&sheet.form);
                form.faces(&mut |corners, _| {
                    parts.push((corners.into_iter().map(put).collect(), color));
                });
            }
            let all = parts.iter().flat_map(|part| &part.0);
            let ahead = all.clone().map(|at| at.1).sum::<f32>() / all.count().max(1) as f32;
            for at in parts.iter_mut().flat_map(|part| &mut part.0) {
                let level = shown((0.0, ahead, at.2)).1;
                let (x, y, near) = shown(*at);
                let y = if clip.lies.is_some() { y } else { level };
                *at = (x + off.0, y + off.1, near);
            }
            parts
        };
        let mut lying = Vec::new();
        let mut face = Vec::new();
        for piece in figure.pieces.iter().filter(there) {
            let (on, off) = moved(&piece.on);
            let tip = clip.at(
                share,
                |key| key.tips.get(&piece.tips).copied(),
                |a, b, t| a + (b - a) * t,
            );
            let tip = tip.unwrap_or(0.0);
            let at = added(on, piece.at);
            let grown = 1.0 + piece.grows * f32::from(stance.full);
            let put = |own: Place| added(at, tipped(times(own, grown), tip));
            if let Some(limb) = &piece.limb {
                let to = places.get(&limb.to).copied().unwrap_or_default();
                let end = limb.end.as_ref().map_or(0.0, |end| end.0);
                let long = seen(added(to, times(at, -1.0)), 0);
                let long = (long.0.hypot(long.1)).hypot(long.2).max(0.1);
                let short = mixed(at, to, 1.0 - (end * 0.6 / long).min(0.5));
                let past = mixed(at, to, 1.0 + end / long);
                let arm = |from, to, thick, ramp: &str, cut| {
                    let leaves = Form::limb(from, to, thick, cut).into_iter();
                    leaves
                        .map(|form| Sheet {
                            form,
                            ramp: ramp.to_string(),
                            then: String::new(),
                            shade: Shade::Lit,
                            glows: false,
                        })
                        .collect::<Vec<Sheet>>()
                };
                let mut sheets = arm(at, short, limb.thick, &limb.ramp, limb.cut);
                if let Some((size, ramp)) = &limb.end {
                    let hand = mixed(at, to, 1.0 - size / long);
                    sheets.extend(arm(hand, past, (size * 0.6, size * 0.4), ramp, Cut::Leaf));
                }
                for sheet in &sheets {
                    lay(sheet, &looks, &|own| own, (0.0, 0.0));
                }
            }
            if piece.drawn {
                face.push((piece.over, drawn(&piece.sheets, &put, off)));
            } else {
                for sheet in &piece.sheets {
                    lay(sheet, &looks, &put, off);
                }
            }
            match stance.holds.get(&piece.shape) {
                Some(Thing::Shape(shape, ramps)) => {
                    let sheets = self.file.shapes.get(shape).map_or(&[][..], Vec::as_slice);
                    let own = |name: &str| {
                        let found = ramps.iter().find(|ramp| ramp.0 == name);
                        found.map(|ramp| ramp.1.clone())
                    };
                    for sheet in sheets {
                        lay(sheet, &own, &put, off);
                    }
                }
                Some(Thing::Tile(tile)) => {
                    lying.push((*tile, added(shown(at), (off.0, off.1, 0.0))))
                }
                _ => {}
            }
        }
        let mut picture = canvas.painted(self.ink);
        face.sort_by_key(|(over, _)| *over);
        for (_, parts) in face {
            drawn::lay(&mut picture, parts, by);
        }
        stains::lay(&mut picture, &stance.looks, self.ink, by);
        // Toward the viewer from the hand, and a little over it.
        for (tile, at) in lying {
            let (left, top) = (at.0.round() as i32 - 16 * by, at.1.round() as i32 - 19 * by);
            let own = self.lying(tile);
            for index in 0..(32 * by) * (32 * by) {
                let (x, y) = (index % (32 * by), index / (32 * by));
                let pixel = own[(y / by * 32 + x / by) as usize];
                let to = picture.index(left + x, top + y).filter(|_| pixel[3] > 0);
                if let Some(to) = to.filter(|&to| at.2 + 1.6 * scale > picture.near[to]) {
                    picture.pixels[to] = pixel;
                    picture.near[to] = at.2;
                }
            }
        }
        picture
    }

    /// One that stands so as a picture `SIDE` pixels each way, its feet at
    /// `FEET`: at each pixel the nearest of all its pieces, over its shadow.
    #[must_use]
    pub fn drawn(&self, stance: &Stance, frame: u32, way: u8) -> Vec<u8> {
        let mut rgba = vec![0_u8; (SIDE * SIDE * 4) as usize];
        let shadow = self.file.figures.get(&stance.figure);
        let (wide, deep) = shadow.map_or((0.0, 0.0), |figure| figure.shadow);
        for index in 0..SIDE * SIDE {
            let across = ((index % SIDE - FEET.0) as f32 + 0.5) / wide.max(0.1);
            let down = (index / SIDE - FEET.1) as f32 / deep.max(0.1);
            if across * across + down * down <= 1.0 {
                let at = index as usize * 4;
                rgba[at..at + 3].copy_from_slice(&self.ink);
                rgba[at + 3] = SHADOW;
            }
        }
        let picture = self.painted(stance, frame, way, 1);
        for (to, pixel) in rgba.as_chunks_mut::<4>().0.iter_mut().zip(&picture.pixels) {
            if pixel[3] > 0 {
                to.copy_from_slice(pixel);
            }
        }
        rgba
    }

    /// What of the tile `tile`, a piece of furniture on its floor, is before
    /// one that stands on it, placed as a creature's picture is: what is solid
    /// of its lower half, if it reaches down past the feet.
    #[must_use]
    pub fn front(&self, tile: u16) -> Vec<u8> {
        let mut rgba = vec![0; (SIDE * SIDE * 4) as usize];
        let tile = u32::from(tile);
        let (left, top) = (tile % self.columns * 32, tile / self.columns * 32);
        for x in 0..32 {
            let solid = |y: &u32| self.atlas.pixel(left + x, top + y)[3] == 255;
            // Up from the tile's foot, as far as it is solid.
            let from = (0..32).rev().find(solid).filter(|&foot| foot >= FOOT);
            let down = from.map_or(0..0, |foot| WAIST..foot + 1).rev();
            for y in down.take_while(solid) {
                let to = ((y + 22) * SIDE as u32 + x + 16) as usize * 4;
                rgba[to..to + 4].copy_from_slice(&self.atlas.pixel(left + x, top + y));
            }
        }
        rgba
    }

    /// Its portrait: the thirty-two pixels round its head as it stands facing
    /// the viewer, twice as large, on nothing.
    #[must_use]
    pub fn portrait(&self, stance: &Stance) -> Vec<u8> {
        let stance = Stance {
            clip: "stand".into(),
            holds: BTreeMap::new(),
            ..stance.clone()
        };
        let whole = self.drawn(&stance, 0, 0);
        let figure = self.file.figures.get(&stance.figure);
        let (x, y, _) = seen(figure.map_or(Place::default(), |it| it.portrait), 0);
        let (left, top) = (FEET.0 + x as i32 - 16, FEET.1 + y as i32 - 16);
        let mut rgba = vec![0; whole.len()];
        for index in 0..SIDE * SIDE {
            let (x, y) = (left + index % SIDE / 2, top + index / SIDE / 2);
            if (0..SIDE).contains(&x) && (0..SIDE).contains(&y) {
                let (from, to) = ((y * SIDE + x) as usize * 4, index as usize * 4);
                rgba[to..to + 4].copy_from_slice(&whole[from..from + 4]);
            }
        }
        rgba
    }
}

/// The way one looks that goes, or is to look, so far east and south; none, if
/// it is nowhere.
#[must_use]
pub fn way(east: f32, south: f32) -> Option<u8> {
    if east == 0.0 && south == 0.0 {
        return None;
    }
    let turn = east.atan2(south) / TURN * 8.0;
    Some((turn.round() as i32).rem_euclid(8) as u8)
}

/// `from` turned one step toward `to`, the shorter way round.
#[must_use]
pub fn toward(from: u8, to: u8) -> u8 {
    match (to + 8 - from) % 8 {
        0 => from,
        1..=4 => (from + 1) % 8,
        _ => (from + 7) % 8,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::tileset::parse_tileset;

    /// A man of a body, a head with an eye, an arm, a hat and a pack; one like
    /// him; and what he may hold and wear.
    pub(crate) const FILE: &str = r##"(
        ramps: {"red": "a01010", "blue": "1010a0", "grey": "808080"},
        ink: "010203",
        shapes: {"stick": [(form: Leaf(from: (0.0, 0.0, -4.0), to: (0.0, 0.0, 9.0), wide: 1.5, out: (0.0, 1.0, 0.0), cut: Limb), ramp: "$metal|grey")]},
        figures: {
            "man": (
                rest: {"body": (0.0, 0.0, 0.0), "head": (0.0, 0.0, 16.0), "hand": (9.0, 2.0, 6.0), "off": (-9.0, 2.0, 6.0), "load": (0.0, 9.0, 8.0)},
                rides: {"head": "body", "hand": "body"},
                poses: [[("eyes", "shut", "shut"), ("mood", "glad", "")]],
                pieces: [
                    (on: "body", at: (0.0, 0.0, 7.0), sheets: [
                        (form: Ring(count: 7, from: (5.0, 3.0), to: (-4.0, 6.0), wide: 4.0), ramp: "$coat", then: "$coat-"),
                        (form: Ring(count: 7, from: (-2.0, 4.0), to: (-7.0, 4.0), wide: 3.0), ramp: "$legs|red"),
                    ]),
                    (on: "head", sheets: [
                        (form: Oval(at: (0.0, 5.0, 0.0), size: (6.0, 6.0), out: (0.0, 1.0, 0.0)), ramp: "grey", shade: Even),
                        (form: Ring(count: 8, from: (5.0, 1.0), to: (-5.0, 5.0), wide: 4.0, arc: Some((1.1, 5.2))), ramp: "red"),
                    ]),
                    (on: "head", drawn: true, sheets: [(form: Mesh(
                        points: [(4, 5, 2), (4, 5, 0), (2, 5, 0), (2, 5, 2), (-2, 5, 2), (-2, 5, 0), (-4, 5, 0), (-4, 5, 2)],
                        faces: [[0, 1, 2, 3], [4, 5, 6, 7]],
                        keys: {"shut": [(0, (0, 0, -2)), (3, (0, 0, -2)), (4, (0, 0, -2)), (7, (0, 0, -2))]},
                    ), ramp: "blue")]),
                    (on: "head", at: (0.0, 0.0, 5.0), when: [("!hat", ["", "none"])], sheets: [(form: Ring(count: 6, from: (4.0, 0.5), to: (0.0, 6.0), wide: 4.0), ramp: "$hat+")]),
                    (on: "body", at: (0.0, -6.0, 8.0), when: [("pack", ["on"])], grows: 0.2, sheets: [(form: Flat([(-4.0, -1.0, -4.0), (4.0, -1.0, -4.0), (4.0, -1.0, 4.0), (-4.0, -1.0, 4.0)]), ramp: "blue")]),
                    (on: "body", at: (6.0, 0.0, 10.0), limb: Some((to: "hand", thick: (2.0, 1.5), ramp: "$coat", end: Some((2.0, "grey"))))),
                    (on: "hand", shape: "right", tips: "right"),
                    (on: "off", shape: "left"),
                    (on: "load", shape: "load"),
                ],
                clips: {
                    "stand": (lasts: 2.0, frames: 2, keys: [(0.25, (tips: {"right": 0.0})), (0.5, (places: {"body": (0.0, 0.0, 2.0)}))]),
                    "stand-load": (lasts: 2.0, frames: 1),
                    "walk": (lasts: 16.0, walked: true, frames: 4, keys: [(0.0, (places: {"hand": (9.0, 4.0, 6.0)}, tips: {"right": 1.0})), (0.5, (places: {"hand": (9.0, -4.0, 6.0)}, tips: {"right": 0.0}))]),
                    "dig": (lasts: 1.0, frames: 4),
                    "craft": (lasts: 1.0, frames: 1),
                    "punch": (lasts: 1.0, frames: 4),
                    "eat": (lasts: 1.0, frames: 1, keys: [(0.0, (places: {"hand": (9.0, 9.0, 16.0)}, tips: {"right": 1.0}))]),
                    "eat~1": (lasts: 1.0, frames: 1),
                    "sleep": (lasts: 1.0, frames: 1, lies: Some((-1.5708, (0.0, 8.0, 5.0)))),
                    "dead": (lasts: 1.0, frames: 1, lies: Some((-1.5708, (0.0, 8.0, 5.0)))),
                },
                shadow: (7.0, 3.0),
                portrait: (0.0, 0.0, 14.0),
                bands: [("mood", "Mood", "level", [(500, "glad"), (-99, "calm"), (-100000, "worried")])],
                looks: [("coat", "Name", "index", ["red", "blue"]), ("hat", "", "", ["none"])],
                acts: Some(("Mind", "task", ["dig", "stand", "sleep", "craft"])),
                turned: {"craft": 4},
                gone: [("lost", "on", "hand")],
                there: "working",
                sleeps: Some(("Rest", "asleep")),
                falls: "Dead",
                aims: Some(("Mind", "wx", "wy", ["dig"])),
                leans: Some((0.25, ["dig"])),
                minds: Some(("Mind", "aid")),
                geared: true,
            ),
            "stone": (rest: {"body": (0.0, 0.0, 0.0)}, clips: {"stand": (lasts: 1.0, frames: 1), "walk": (lasts: 1.0, frames: 1)}),
            "guest": (like: "man", looks: [("coat", "", "", ["grey"])]),
        },
        fights: Some((
            component: "Fighter", ended: "ended", foe: "foe", act: "act",
            since: "since", lands: "lands", until: "until", what: "what",
            moves: [("guard", 0.0, 0.0), ("punch", 0.4, 0.0), ("throw", 0.0, 0.0), ("weave", 0.0, 0.5)],
            throws: 2,
            by: Some(("Watch", "of", "does", ["", "punch"])),
        )),
        wounds: Some(("Wound", "kind", 2, "gore")),
        gear: Some((
            links: ("Attached", "to", "how"), part: 1, held: 2, inside: 3, worn: 4,
            hand: "Hand", kind: ("Stack", "kind"), room: ("Container", "capacity"),
            holds: [(of: ["wire-on"], shape: "stick", ramps: {"metal": "red"}), (of: ["wire-off"], shape: "stick", both: true)],
            wears: [(of: ["nand-on"], looks: {"pack": "on", "hat": "red"})],
        )),
    )"##;

    pub(crate) fn tileset() -> Tileset {
        let mut tileset = parse_tileset(include_str!("../../tests/data/tiles.ron")).unwrap();
        tileset.tile_size = 32;
        tileset
    }

    /// Every tile a white square, its left half faint.
    fn atlas() -> Image {
        let pixel = |at: usize| [255, 255, 255, if at % 32 < 16 { 90 } else { 255 }];
        Image {
            width: 512,
            height: 32,
            rgba: (0..512 * 32).flat_map(pixel).collect(),
        }
    }

    pub(crate) fn book() -> Book {
        let file = parse_figures(FILE).unwrap();
        Book::new(file, &tileset(), &atlas(), |tone| tone).unwrap()
    }

    pub(crate) fn man(clip: &str) -> Stance {
        Stance {
            figure: "man".into(),
            looks: [("coat".to_string(), "red".to_string())].into(),
            clip: clip.into(),
            ..Stance::default()
        }
    }

    fn at(rgba: &[u8], x: i32, y: i32) -> [u8; 4] {
        let at = (y * SIDE + x) as usize * 4;
        [rgba[at], rgba[at + 1], rgba[at + 2], rgba[at + 3]]
    }

    /// The pixels of `rgba` that are more of one colour than of the others.
    fn count(rgba: &[u8], of: impl Fn(&[u8]) -> bool) -> usize {
        let whole = rgba.chunks(4).filter(|it| it[3] == 255);
        whole.filter(|it| of(it)).count()
    }

    fn red(it: &[u8]) -> bool {
        it[0] > it[1] && it[0] > it[2]
    }

    fn blue(it: &[u8]) -> bool {
        it[2] > it[0].max(it[1]).saturating_add(40)
    }

    #[test]
    fn it_goes_over_from_one_movement_to_another_and_lacks_what_it_lost() {
        // D-614: a quarter of the way is not yet the half, nor either end.
        let book = book();
        let over = |from: &str, to: &str, quarters: u8| {
            let after = (quarters > 0).then(|| (from.to_string(), 0, quarters));
            let stance = Stance { after, ..man(to) };
            book.drawn(&stance, 0, 1)
        };
        let all: Vec<_> = (0..4).map(|nth| over("stand", "eat", nth)).collect();
        let differ = |a: usize, b: usize| all[a] != all[b];
        assert!(differ(0, 1) && differ(1, 2) && differ(2, 3) && differ(3, 0));
        // It sinks down: neither upright nor lying.
        let falls = over("stand", "dead", 2);
        assert!(falls != over("", "stand", 0) && falls != over("", "dead", 0));
        // One of no such movement is as it is.
        assert_eq!(over("none", "eat", 2), over("", "eat", 0));
        // D-620: with its hand lost there is no arm.
        let mut lost = man("stand");
        lost.looks.insert("lost".into(), "on".into());
        let red = |stance: &Stance| count(&book.drawn(stance, 0, 1), red);
        assert!(red(&lost) < red(&man("stand")));
    }

    #[test]
    fn a_creature_is_its_pieces_the_nearest_shown() {
        let book = book();
        let mut stance = man("stand");
        stance.looks.insert("pack".into(), "on".into());
        let from = |way| book.drawn(&stance, 0, way);
        // Its eyes before it and its pack behind: each seen from its side, and
        // hidden by the rest of it from the other.
        let (front, back) = (from(0), from(4));
        assert!((1..20).contains(&count(&front, blue)));
        assert!(count(&back, blue) > 25);
        let mut blind = stance.clone();
        blind.looks.insert("eyes".into(), "shut".into());
        assert_eq!(count(&book.drawn(&blind, 0, 0), blue), 0);
        assert_eq!(book.drawn(&blind, 0, 4), back);
        // Over its shadow, which is on the ground alone.
        assert_eq!(at(&front, 37, 51), [1, 2, 3, SHADOW]);
        assert_eq!(at(&front, 2, 2), [0; 4]);
        // A fuller pack is larger.
        stance.full = 3;
        assert!(count(&book.drawn(&stance, 0, 4), blue) > count(&back, blue));
        // In a hat, there is a hat.
        stance = blind.clone();
        stance.looks.remove("pack");
        stance.looks.insert("hat".into(), "blue".into());
        assert!(count(&book.drawn(&stance, 0, 0), blue) > 10);
        stance.looks.insert("hat".into(), "none".into());
        assert_eq!(count(&book.drawn(&stance, 0, 0), blue), 0);
        // Legs of another colour.
        stance.looks.insert("legs".into(), "blue".into());
        assert!(count(&book.drawn(&stance, 0, 0), blue) > 10);
    }

    #[test]
    fn what_it_holds_is_before_it_from_the_front_and_behind_it_from_the_back() {
        let book = book();
        let empty = man("stand");
        let white = |rgba: &[u8]| count(rgba, |it| it == [255; 4]);
        let mut stance = empty.clone();
        // A tile as it lies, but for its shadow, in either hand.
        stance.holds.insert("load".into(), Thing::Tile(1));
        assert!(white(&book.drawn(&stance, 0, 0)) > 100);
        assert!(white(&book.drawn(&stance, 0, 4)) < white(&book.drawn(&stance, 0, 0)));
        // A shape in its own ramps, or as it is without them.
        let stick = |ramps| Thing::Shape("stick".into(), ramps);
        let mut coat = |thing| {
            stance.holds = [("right".to_string(), thing)].into();
            book.drawn(&stance, 0, 0)
        };
        let plain = coat(stick(Vec::new()));
        let own = coat(stick(vec![("metal".into(), "red".into())]));
        assert!(count(&own, red) > count(&plain, red));
        let bare = book.drawn(&empty, 0, 0);
        assert_eq!(coat(Thing::Shape("none".into(), Vec::new())), bare);
    }

    #[test]
    fn it_moves_by_its_keys_and_lies_when_it_is_to() {
        let book = book();
        let walk = man("walk");
        let clip = book.clip(&walk).unwrap();
        // By the pixels walked, round and round.
        assert_eq!(
            [0.0, 5.0, 15.9, 17.0].map(|gone| clip.frame(gone)),
            [0, 1, 3, 0]
        );
        assert_ne!(book.drawn(&walk, 0, 2), book.drawn(&walk, 2, 2));
        // Between two keys, before the first and after the last.
        let hand = |share| {
            let hand = |key: &Key| key.places.get("hand").copied();
            clip.at(share, hand, mixed).unwrap().1
        };
        assert!((hand(0.25)).abs() < 1e-3 && (hand(0.75)).abs() < 1e-3);
        let late = Clip {
            keys: vec![(
                0.5,
                Key {
                    tips: [("a".to_string(), 1.0)].into(),
                    ..Key::default()
                },
            )],
            ..Clip::default()
        };
        let tip = |key: &Key| key.tips.get("a").copied();
        assert_eq!(late.at(0.1, tip, |a, _, _| a), Some(1.0));
        // Lying, it is lower than it is standing.
        let top = |stance: &Stance| {
            let drawn = book.drawn(stance, 0, 2);
            drawn.chunks(4).position(|it| it[3] == 255).unwrap() / 64
        };
        assert!(top(&man("sleep")) > top(&man("stand")) + 4);
        // One there is no figure or no movement of is nothing.
        let stone = Stance {
            figure: "stone".into(),
            ..man("stand")
        };
        // Nor of one with neither pieces nor a face.
        for none in [man("none"), Stance::default(), stone] {
            assert_eq!(count(&book.drawn(&none, 0, 0), |_| true), 0);
        }
    }

    #[test]
    fn models_add_pieces_shapes_and_colours_and_none_twice() {
        // D-593.
        let models = |text: &str| parse_models(text).unwrap();
        let hat = r#"(
            ramps: {"lime": "40ff40"},
            figures: {"man": [(on: "head", sheets: [(form: Mesh(
                points: [(-4, 7, 9), (4, 7, 9), (4, 7, 4), (-4, 7, 4)],
                faces: [[0, 1, 2, 3]],
            ), ramp: "lime")])]},
            shapes: {"ball": []},
        )"#;
        let file = parse_figures(FILE).unwrap().with(models(hat)).unwrap();
        let made = Book::new(file, &tileset(), &atlas(), |tone| tone).unwrap();
        let lime = |book: &Book| {
            let drawn = book.drawn(&man("stand"), 0, 0);
            count(&drawn, |it| it[1] > it[0].max(it[2]).saturating_add(60))
        };
        assert!(lime(&made) > 20 && lime(&book()) == 0);
        let wrong = |text: &str| {
            let file = parse_figures(FILE).unwrap();
            file.with(models(text)).unwrap_err()
        };
        assert_eq!(
            wrong(r#"(figures: {"cat": []})"#),
            "a model of no figure: cat"
        );
        assert_eq!(
            wrong(r#"(ramps: {"red": "ffffff"})"#),
            "a colour twice: red"
        );
        assert_eq!(wrong(r#"(shapes: {"stick": []})"#), "a shape twice: stick");
        assert!(parse_models("(").is_err());
    }

    #[test]
    fn it_blinks_in_a_frame_of_its_own() {
        let mut file = parse_figures(FILE).unwrap();
        let clips = &mut file.figures.get_mut("man").unwrap().clips;
        clips.get_mut("stand").unwrap().blinks = Some((0.9, 1.0));
        let book = Book::new(file, &tileset(), &atlas(), |tone| tone).unwrap();
        let stance = man("stand");
        let clip = book.clip(&stance).unwrap();
        // Of two seconds, the last fifth of one: after its two other frames.
        assert_eq!([0.0, 1.0, 1.9].map(|gone| clip.frame(gone)), [0, 1, 2]);
        let eyes = |frame| count(&book.drawn(&stance, frame, 0), blue);
        assert!(eyes(1) > 0);
        assert_eq!(eyes(2), 0);
        // Or as the keys of a movement have it: half shut, half as high.
        let mut file = parse_figures(FILE).unwrap();
        let clips = &mut file.figures.get_mut("man").unwrap().clips;
        let half = Key {
            shapes: [("shut".to_string(), 0.5)].into(),
            ..Key::default()
        };
        clips.get_mut("stand").unwrap().keys = vec![(0.0, half)];
        let drowsy = Book::new(file, &tileset(), &atlas(), |tone| tone).unwrap();
        let drowsy = count(&drowsy.drawn(&stance, 0, 0), blue);
        assert!(drowsy > 0 && drowsy < eyes(0));
        // It stands as it does in the frame it blinks in.
        assert_eq!(book.drawn(&stance, 2, 4), book.drawn(&stance, 1, 4));
    }

    #[test]
    fn furniture_that_reaches_past_the_feet_hides_the_legs() {
        // Solid in its right half, faint in its left.
        let front = book().front(1);
        assert_eq!(at(&front, 40, 40), [255; 4]);
        assert_eq!([at(&front, 20, 40), at(&front, 40, 22 + 13)], [[0; 4]; 2]);
        // What ends higher up is behind.
        let mut book = book();
        for x in 0..512 {
            for y in 20..32 {
                book.atlas.rgba[(y * 512 + x) * 4 + 3] = 0;
            }
        }
        assert_eq!(count(&book.front(1), |_| true), 0);
    }

    #[test]
    fn a_portrait_is_its_head_twice_as_large() {
        let book = book();
        let mut stance = man("walk");
        stance.holds.insert("load".into(), Thing::Tile(1));
        let face = book.portrait(&stance);
        assert_eq!(at(&face, 32, 28)[3], 255);
        assert_eq!(at(&face, 32, 28), at(&face, 33, 29));
        assert_eq!(count(&face, |it| it == [255; 4]), 0);
        // Of none, nothing.
        assert_eq!(count(&book.portrait(&Stance::default()), |_| true), 0);
    }

    #[test]
    fn a_way_is_the_nearest_of_eight_and_turned_to_a_step_at_a_time() {
        assert_eq!(way(0.0, 0.0), None);
        let ways = [(0.0, 1.0), (1.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.1)];
        let ways = ways.map(|(east, south)| way(east, south).unwrap());
        assert_eq!(ways, [0, 1, 2, 4, 6]);
        assert_eq!([toward(3, 3), toward(7, 2), toward(1, 6)], [3, 0, 0]);
    }

    #[test]
    fn a_file_with_a_name_of_nothing_is_refused() {
        assert!(parse_figures("(").is_err());
        let wrong = |from: &str, to: &str| {
            assert!(FILE.contains(from), "{from}");
            let file = parse_figures(&FILE.replacen(from, to, 1)).unwrap();
            Book::new(file, &tileset(), &atlas(), |tone| tone).unwrap_err()
        };
        assert_eq!(wrong("\"010203\"", "\"0102\""), "no colour: 0102");
        assert_eq!(wrong("a01010", "a010zz"), "no colour: a010zz");
        assert_eq!(wrong("$metal|grey", "$metal|none"), "no ramp none");
        assert_eq!(wrong("then: \"$coat-\"", "then: \"cot-\""), "no ramp cot");
        assert_eq!(
            wrong("), ramp: \"blue\"", "), ramp: \"blau\""),
            "no ramp blau"
        );
        assert_eq!(
            wrong("\"head\": \"body\"", "\"head\": \"tail\""),
            "guest: no place tail"
        );
        assert_eq!(
            wrong("(on: \"head\"", "(on: \"hed\""),
            "guest: no place hed"
        );
        assert_eq!(
            wrong("to: \"hand\"", "to: \"hoof\""),
            "guest: no place hoof"
        );
        assert_eq!(
            wrong("[\"dig\", \"stand\"", "[\"dog\", \"stand\""),
            "guest: no movement dog"
        );
        assert_eq!(
            wrong("like: \"man\"", "like: \"men\""),
            "guest: like no figure men"
        );
        assert_eq!(
            wrong("shape: \"stick\"", "shape: \"stock\""),
            "no shape stock"
        );
        assert_eq!(
            wrong("{\"metal\": \"red\"}", "{\"metal\": \"rod\"}"),
            "no ramp rod"
        );
    }
}

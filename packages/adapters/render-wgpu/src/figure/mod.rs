//! Creatures drawn of separate pieces (D-559): a head, a beard, a hat, hands
//! and what is in them, each a solid form of its own (`shade`), put where a
//! movement has them, and joined pixel by pixel, the nearest shown. What a
//! figure is made of and how it moves is data; what one looks like, wears and
//! holds is asked of the world by the scene.

pub mod cast;
pub mod cells;
pub mod large;
pub mod shade;

use crate::Image;
use crate::tileset::Tileset;
use serde::Deserialize;
use shade::{CLEAR, Picture, Place, Ramp, Ready, Solid, seen, shade, tipped};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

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
    /// The colours, each ramp's five, from shadow to highlight, as `rrggbb`.
    pub ramps: BTreeMap<String, String>,
    /// What each piece is rimmed in.
    pub ink: String,
    /// The shapes of things held or worn, each about where it is held.
    #[serde(default)]
    pub shapes: BTreeMap<String, Vec<Solid>>,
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
}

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
    pub clips: BTreeMap<String, Clip>,
    /// How wide and deep its shadow is.
    pub shadow: (f32, f32),
    /// The place its portrait is of.
    pub portrait: Place,
    /// Its looks: each a name, the component and field it is by, and what it
    /// is by the field's value, round the list.
    pub looks: Vec<(String, String, String, Vec<String>)>,
    /// What it is at: a component and its field, and the movement for each
    /// value, the last for all above.
    pub acts: Option<(String, String, Vec<String>)>,
    /// The field of that component set once it is where it does it.
    pub there: String,
    /// The component and field that say it sleeps.
    pub sleeps: Option<(String, String)>,
    /// The component of one that is dead.
    pub falls: String,
    /// The tile it works: a component, its fields across and down, and the
    /// movements it is looked at in.
    pub aims: Option<(String, String, String, Vec<String>)>,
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
    pub solids: Vec<Solid>,
    /// A shape held or worn, by the look that names it.
    pub shape: String,
    /// An arm or a leg, from a place on `on` to another.
    pub limb: Option<Limb>,
    /// The most pixels it is from its middle.
    pub half: i32,
    /// Whether it has no rim of ink: an eye.
    pub bare: bool,
}

/// An arm or a leg: from `at` of its piece to the place `to`, so thick at each
/// end, and what is at the end of it, a hand.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Limb {
    pub to: String,
    pub thick: (f32, f32),
    pub ramp: String,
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
    #[serde(default)]
    pub keys: Vec<(f32, Key)>,
}

/// Where some places are, and how far things are tipped, at a moment.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Key {
    pub places: BTreeMap<String, Place>,
    pub tips: BTreeMap<String, f32>,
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
}

impl Clip {
    /// Which of its frames is on after so long: seconds, or pixels walked.
    #[must_use]
    pub fn frame(&self, gone: f32) -> u32 {
        let frames = self.frames.max(1);
        let share = (gone / self.lasts.max(1e-3)).rem_euclid(1.0);
        ((share * frames as f32) as u32).min(frames - 1)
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

/// Between two places, so far along.
fn mixed(from: Place, to: Place, along: f32) -> Place {
    let mix = |a: f32, b: f32| a + (b - a) * along;
    (mix(from.0, to.0), mix(from.1, to.1), mix(from.2, to.2))
}

fn added(a: Place, b: Place) -> Place {
    (a.0 + b.0, a.1 + b.1, a.2 + b.2)
}

/// A place to the nearest half pixel, so that a limb is drawn a few ways and
/// not anew each frame.
fn halved(at: Place) -> Place {
    let half = |value: f32| (value * 2.0).round() / 2.0;
    (half(at.0), half(at.1), half(at.2))
}

/// A piece put somewhere: its picture, and where its middle is.
struct Put {
    picture: Rc<Picture>,
    at: (f32, f32, f32),
}

/// All there is to draw figures with: their file, its colours read, and the
/// pictures of things that are drawn as they lie.
#[derive(Debug)]
pub struct Book {
    pub file: Figures,
    ramps: BTreeMap<String, Ramp>,
    ink: [u8; 3],
    /// The tiles' pixels, for a thing of no shape of its own.
    atlas: Image,
    columns: u32,
    /// All the figures and shapes, larger (D-589).
    large: Figures,
    /// How many pieces more may be drawn now, if not any number; and whether that
    /// was too few.
    spare: Cell<Option<usize>>,
    short: Cell<bool>,
    /// Pieces drawn before, by all they are drawn from.
    kept: RefCell<BTreeMap<String, Rc<Picture>>>,
}

/// The most pieces kept: each a few kilobytes. All are let go of at once.
const KEPT: usize = 4000;

/// Parses a file of figures.
///
/// # Errors
///
/// Text that is not one.
pub fn parse_figures(text: &str) -> Result<Figures, String> {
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
        for (name, colors) in &file.ramps {
            let colors: Vec<[u8; 3]> = colors
                .split_whitespace()
                .map(read)
                .collect::<Result<_, _>>()?;
            let ramp = Ramp::try_from(colors).map_err(|_| format!("not five colours: {name}"))?;
            ramps.insert(name.clone(), ramp);
        }
        let ink = read(&file.ink)?;
        // One like another has what that has and it does not say.
        let all = file.figures.clone();
        for (name, figure) in file.figures.iter_mut().filter(|it| !it.1.like.is_empty()) {
            let of = all.get(&figure.like);
            let of = of.ok_or_else(|| format!("{name}: like no figure {}", figure.like))?;
            let own = std::mem::replace(figure, of.clone());
            figure.looks = own.looks;
            figure.acts = own.acts.or_else(|| of.acts.clone());
            figure.geared = own.geared;
            figure.young = own.young;
        }
        let book = Self {
            ramps,
            ink,
            atlas: atlas.clone(),
            columns: tileset.columns.max(1),
            large: large::enlarged(&file),
            spare: Cell::new(None),
            short: Cell::new(false),
            kept: RefCell::default(),
            file,
        };
        book.checked()?;
        Ok(book)
    }

    /// Whether all its names are of something.
    fn checked(&self) -> Result<(), String> {
        let ramp = |name: &str| {
            // Of a look, what it is when not told of.
            let or = name
                .strip_prefix('$')
                .map(|it| it.split_once('|').map_or("", |it| it.1));
            let of = or.unwrap_or(name);
            let known = of.is_empty() || of == CLEAR || self.ramps.contains_key(of);
            known.then_some(()).ok_or(format!("no ramp {of}"))
        };
        let solid = |solid: &Solid| {
            ramp(&solid.ramp)?;
            solid.marks.iter().try_for_each(|mark| ramp(&mark.ramp))
        };
        self.file.shapes.values().flatten().try_for_each(solid)?;
        for (name, figure) in &self.file.figures {
            let young = figure.young.as_ref().map(|it| &it.1);
            let missing = young.filter(|&young| !self.file.figures.contains_key(young));
            missing.map_or(Ok(()), |young| Err(format!("{name}: no figure {young}")))?;
            let place = |of: &str| {
                let known = of.is_empty() || figure.rest.contains_key(of);
                known.then_some(()).ok_or(format!("{name}: no place {of}"))
            };
            for piece in &figure.pieces {
                piece.solids.iter().try_for_each(solid)?;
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

    /// The ramp called `name`, `own` if it is empty; one that begins with `$`,
    /// as `looks` have it, or as stands after it: `$belt|leather`.
    fn ramp(&self, name: &str, looks: &dyn Fn(&str) -> Option<String>, own: Ramp) -> Ramp {
        let named = match name.strip_prefix('$') {
            Some(look) => {
                let (look, or) = look.split_once('|').unwrap_or((look, ""));
                looks(look).unwrap_or_else(|| or.to_string())
            }
            None => name.to_string(),
        };
        self.ramps.get(&named).copied().unwrap_or(own)
    }

    /// The picture `key` names, drawn by `draw` if it was not before.
    fn kept(&self, key: String, draw: impl FnOnce() -> Picture) -> Rc<Picture> {
        if let Some(kept) = self.kept.borrow().get(&key) {
            return Rc::clone(kept);
        }
        if self.spare.get() == Some(0) {
            self.short.set(true);
            return Rc::new(large::blank());
        }
        self.spare.set(self.spare.get().map(|spare| spare - 1));
        let drawn = Rc::new(draw());
        let mut kept = self.kept.borrow_mut();
        if kept.len() >= KEPT {
            kept.clear();
        }
        kept.insert(key, Rc::clone(&drawn));
        drawn
    }

    /// `solids` in their ramps, seen from `way`, tipped by `angle`.
    fn solids(
        &self,
        solids: &[Solid],
        looks: &dyn Fn(&str) -> Option<String>,
        full: u8,
        (angle, way, half, bare): (f32, u8, i32, bool),
    ) -> Picture {
        let grown = f32::from(full);
        let ready: Vec<Ready<'_>> = solids
            .iter()
            .map(|solid| {
                let ramp = self.ramp(&solid.ramp, looks, [[128; 3]; 5]);
                let marks = solid.marks.iter();
                Ready {
                    solid,
                    ramp,
                    marks: marks
                        .map(|mark| {
                            (mark.ramp != CLEAR).then(|| self.ramp(&mark.ramp, looks, ramp))
                        })
                        .collect(),
                    more: (
                        solid.grows.0 * grown,
                        solid.grows.1 * grown,
                        solid.grows.2 * grown,
                    ),
                }
            })
            .collect();
        shade(&ready, angle, way, half, (!bare).then_some(self.ink))
    }

    /// The tile numbered `tile` as it lies, its picture alone, all as near.
    fn lying(&self, tile: u16) -> Picture {
        let tile = u32::from(tile);
        let (left, top) = (tile % self.columns * 32, tile / self.columns * 32);
        let half = 16;
        let side = half * 2 + 1;
        let mut picture = Picture {
            half,
            pixels: vec![[0; 4]; (side * side) as usize],
            near: vec![f32::MIN; (side * side) as usize],
        };
        for y in 0..32 {
            for x in 0..32 {
                let pixel = self.atlas.pixel(left + x, top + y);
                // Not the shadow it has on the floor.
                if pixel[3] == 255 {
                    let index = (y * side as u32 + x) as usize;
                    picture.pixels[index] = pixel;
                    picture.near[index] = 0.0;
                }
            }
        }
        picture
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

    /// The pieces of one that stands so, at the frame `frame` of what it is
    /// at, facing `way`.
    fn pieces(&self, file: &Figures, stance: &Stance, frame: u32, way: u8) -> Vec<Put> {
        let figure = file.figures.get(&stance.figure);
        let clip = figure.and_then(|figure| figure.clips.get(&stance.clip));
        let Some((figure, clip)) = figure.zip(clip) else {
            return Vec::new();
        };
        // How large it is drawn, and so which of two alike is meant.
        let by = if std::ptr::eq(file, &self.large) {
            large::BY
        } else {
            1
        };
        let share = frame as f32 / clip.frames.max(1) as f32;
        let places = Self::places(figure, clip, share);
        let place = |name: &str| places.get(name).copied().unwrap_or_default();
        let (lies, lifted) = clip.lies.unwrap_or_default();
        let looks = |name: &str| stance.looks.get(name).cloned();
        let there = |piece: &&Piece| {
            piece.when.iter().all(|(name, may)| {
                let (name, not) = match name.strip_prefix('!') {
                    Some(name) => (name, true),
                    None => (name.as_str(), false),
                };
                let own = stance.looks.get(name).map_or("", String::as_str);
                may.iter().any(|may| may == own) != not
            })
        };
        let mut put = Vec::new();
        for (index, piece) in figure.pieces.iter().enumerate().filter(|it| there(&it.1)) {
            let at = added(place(&piece.on), piece.at);
            let tip = clip.at(
                share,
                |key| key.tips.get(&piece.tips).copied(),
                |a, b, t| a + (b - a) * t,
            );
            // Tipped in few steps, so that each is drawn once.
            let tip = (tip.unwrap_or(0.0) * 6.0).round() / 6.0;
            let half = if piece.half > 0 { piece.half } else { 14 * by };
            let how = (tip + lies, way, half, piece.bare);
            let mut add = |key: String, at: Place, draw: &dyn Fn() -> Picture| {
                let picture = self.kept(format!("{key}|{tip}|{lies}|{way}|{by}"), draw);
                let at = added(tipped(at, lies), lifted);
                put.push(Put {
                    picture,
                    at: seen(at, way),
                });
            };
            if let Some(limb) = &piece.limb {
                let to = place(&limb.to);
                let middle = mixed(at, to, 0.5);
                let from_middle =
                    |at: Place| halved((at.0 - middle.0, at.1 - middle.1, at.2 - middle.2));
                let (from, to) = (from_middle(at), from_middle(to));
                let short = mixed(from, to, 0.86);
                let arm = |form, ramp: &str| Solid {
                    form,
                    ramp: ramp.to_string(),
                    marks: Vec::new(),
                    grows: Place::default(),
                };
                let (thick, thin) = limb.thick;
                let mut solids = vec![arm(shade::Form::Rod(from, short, thick, thin), &limb.ramp)];
                solids.extend(
                    limb.end.iter().map(|(size, ramp)| {
                        arm(shade::Form::Ball(to, (*size, *size, *size)), ramp)
                    }),
                );
                let ramps: Vec<_> = stance.looks.iter().collect();
                let key = format!("{}|limb{index}|{from:?}{to:?}|{ramps:?}", stance.figure);
                add(key, middle, &|| self.solids(&solids, &looks, 0, how));
            }
            if !piece.solids.is_empty() {
                let key = format!(
                    "{}|{index}|{}|{:?}",
                    stance.figure, stance.full, stance.looks
                );
                add(key, at, &|| {
                    self.solids(&piece.solids, &looks, stance.full, how)
                });
            }
            match stance.holds.get(&piece.shape) {
                Some(Thing::Shape(shape, ramps)) => {
                    let solids = file.shapes.get(shape).map_or(&[][..], Vec::as_slice);
                    let own = |name: &str| {
                        let found = ramps.iter().find(|ramp| ramp.0 == name);
                        found.map(|ramp| ramp.1.clone())
                    };
                    let how = (tip + lies, way, half.max(20 * by), piece.bare);
                    add(format!("{shape}|{ramps:?}"), at, &|| {
                        self.solids(solids, &own, 0, how)
                    });
                }
                Some(Thing::Tile(tile)) => {
                    // Toward the viewer from the hand, and a little over it.
                    add(format!("tile{tile}"), at, &|| self.lying(*tile));
                    put.last_mut().into_iter().for_each(|put| {
                        put.at.1 -= 3.0;
                        put.at.2 += 1.6;
                    });
                }
                _ => {}
            }
        }
        put
    }

    /// One that stands so as a picture `SIDE` pixels each way, its feet at
    /// `FEET`: at each pixel the nearest of all its pieces, over its shadow.
    #[must_use]
    pub fn drawn(&self, stance: &Stance, frame: u32, way: u8) -> Vec<u8> {
        let count = (SIDE * SIDE) as usize;
        let mut near = vec![f32::MIN; count];
        let mut rgba = vec![0_u8; count * 4];
        let shadow = self.file.figures.get(&stance.figure);
        let (wide, deep) = shadow.map_or((0.0, 0.0), |figure| figure.shadow);
        for index in 0..SIDE * SIDE {
            let across = (index % SIDE - FEET.0 - 1) as f32 / wide.max(0.1);
            let down = (index / SIDE - FEET.1) as f32 / deep.max(0.1);
            if across * across + down * down <= 1.0 {
                let at = index as usize * 4;
                rgba[at..at + 3].copy_from_slice(&self.ink);
                rgba[at + 3] = SHADOW;
            }
        }
        for put in self.pieces(&self.file, stance, frame, way) {
            let (picture, side) = (&put.picture, put.picture.half * 2 + 1);
            let left = FEET.0 + put.at.0.round() as i32 - picture.half;
            let top = FEET.1 + put.at.1.round() as i32 - picture.half;
            for (index, pixel) in picture.pixels.iter().enumerate() {
                let (x, y) = (left + index as i32 % side, top + index as i32 / side);
                if pixel[3] == 0 || !(0..SIDE).contains(&x) || !(0..SIDE).contains(&y) {
                    continue;
                }
                let at = (y * SIDE + x) as usize;
                let nearer = picture.near[index] + put.at.2;
                if nearer > near[at] {
                    near[at] = nearer;
                    rgba[at * 4..at * 4 + 4].copy_from_slice(pixel);
                }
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
        ramps: {
            "red": "200000 400000 600000 800000 a00000",
            "blue": "000020 000040 000060 000080 0000a0",
            "grey": "202020 404040 606060 808080 a0a0a0",
        },
        ink: "010203",
        shapes: {"stick": [(form: Rod((0.0, 0.0, -4.0), (0.0, 0.0, 8.0), 1.0, 1.0), ramp: "$metal|grey")]},
        figures: {
            "man": (
                rest: {"body": (0.0, 0.0, 0.0), "head": (0.0, 0.0, 14.0), "hand": (9.0, 2.0, 6.0), "off": (-9.0, 2.0, 6.0), "load": (0.0, 9.0, 8.0)},
                rides: {"head": "body", "hand": "body"},
                pieces: [
                    (on: "body", at: (0.0, 0.0, 7.0), solids: [(form: Ball((0.0, 0.0, 0.0), (6.0, 5.0, 6.0)), ramp: "$coat", marks: [(form: Block((0.0, 0.0, -4.0), (9.0, 9.0, 2.0), 0.1), ramp: "$legs"), (form: Block((0.0, 5.0, 3.0), (1.0, 2.0, 1.0), 0.1), ramp: "clear")])]),
                    (on: "head", half: 9, solids: [(form: Ball((0.0, 0.0, 0.0), (4.0, 4.0, 4.0)), ramp: "grey")]),
                    (on: "head", bare: true, when: [("eyes", [""])], solids: [(form: Ball((0.0, 4.0, 0.0), (1.5, 1.0, 1.5)), ramp: "blue")]),
                    (on: "head", at: (0.0, 0.0, 4.0), when: [("!hat", ["", "none"])], solids: [(form: Ball((0.0, 0.0, 0.0), (5.0, 5.0, 2.0)), ramp: "$hat")]),
                    (on: "body", at: (0.0, -7.0, 8.0), when: [("pack", ["on"])], solids: [(form: Block((0.0, 0.0, 0.0), (3.0, 2.0, 3.0), 0.5), ramp: "blue", grows: (1.0, 0.0, 1.0))]),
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
                    "sleep": (lasts: 1.0, frames: 1, lies: Some((-1.5708, (0.0, 8.0, 5.0)))),
                    "dead": (lasts: 1.0, frames: 1, lies: Some((-1.5708, (0.0, 8.0, 5.0)))),
                },
                shadow: (7.0, 3.0),
                portrait: (0.0, 0.0, 14.0),
                looks: [("coat", "Name", "index", ["red", "blue"]), ("hat", "", "", ["none"])],
                acts: Some(("Mind", "task", ["dig", "stand", "sleep", "craft"])),
                turned: {"craft": 4},
                there: "working",
                sleeps: Some(("Rest", "asleep")),
                falls: "Dead",
                aims: Some(("Mind", "wx", "wy", ["dig"])),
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
        it[2] > it[0] && it[2] > 5
    }

    #[test]
    fn a_creature_is_its_pieces_the_nearest_shown() {
        let book = book();
        let mut stance = man("stand");
        stance.looks.insert("pack".into(), "on".into());
        let from = |way| book.drawn(&stance, 0, way);
        // Its eye before it and its pack behind: each seen from its side, and
        // hidden by the rest of it from the other.
        let (front, back) = (from(0), from(4));
        assert!(count(&front, blue) > 0);
        assert!(count(&back, blue) > 25);
        let mut blind = stance.clone();
        blind.looks.insert("eyes".into(), "shut".into());
        assert_eq!(count(&book.drawn(&blind, 0, 0), blue), 0);
        assert_eq!(book.drawn(&blind, 0, 4), back);
        assert!(count(&front, red) > count(&back, red));
        // Over its shadow, which is on the ground alone.
        assert_eq!(at(&front, 38, 51), [1, 2, 3, SHADOW]);
        assert_eq!(at(&front, 2, 2), [0; 4]);
        // A fuller pack is larger.
        stance.full = 3;
        assert!(count(&book.drawn(&stance, 0, 4), blue) > count(&back, blue));
        // With its eyes shut, there is none; in a hat, there is a hat.
        stance = man("stand");
        stance.looks.insert("eyes".into(), "shut".into());
        assert_eq!(count(&book.drawn(&stance, 0, 0), blue), 0);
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
        for none in [man("none"), Stance::default()] {
            assert_eq!(count(&book.drawn(&none, 0, 0), |_| true), 0);
        }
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
        assert_eq!(at(&face, 32, 24)[3], 255);
        assert_eq!(at(&face, 32, 24), at(&face, 33, 25));
        assert_eq!(count(&face, |it| it == [255; 4]), 0);
        // Of none, nothing.
        assert_eq!(count(&book.portrait(&Stance::default()), |_| true), 0);
    }

    #[test]
    fn pieces_drawn_before_are_kept_till_there_are_too_many() {
        let book = book();
        for at in 0..=KEPT {
            let picture = || Picture {
                half: 0,
                pixels: vec![[0; 4]],
                near: vec![0.0],
            };
            book.kept(at.to_string(), picture);
        }
        assert_eq!(book.kept.borrow().len(), 1);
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
        assert_eq!(wrong("200000 ", "2000zz "), "no colour: 2000zz");
        assert_eq!(wrong("200000 ", ""), "not five colours: red");
        assert_eq!(wrong("$metal|grey", "$metal|none"), "no ramp none");
        assert_eq!(wrong("ramp: \"clear\"", "ramp: \"cleer\""), "no ramp cleer");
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

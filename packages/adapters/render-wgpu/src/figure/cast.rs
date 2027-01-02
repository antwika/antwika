//! The creatures on the level shown as figures (D-559): what each looks like,
//! wears, holds and is at, read from the world each tick; which way it looks,
//! turning a step at a time; and, each frame, the picture of it as it is then,
//! those nearer the viewer over those behind.

use super::cells::{Cells, Of};
use super::large::{Large, part};
use super::sheet::faces;
use super::{Bands, Book, Fights, Figure, Gear, Stance, Thing, toward, way};
use crate::scene::{SceneError, Sprite, field_index};
use antwika_domain::entity::Entity;
use antwika_domain::world::World;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// The ticks a second the movements are timed by.
const TICKS: f32 = 15.0;
/// The pixels of a tile.
const TILE: f32 = 32.0;
/// How far up and left of its tile a figure's picture is, in tiles: its feet a
/// little above the tile's foot, in the middle.
const CORNER: (f32, f32) = (-0.5, -0.6875);
/// The ticks one not moving is still in its stride: it waits a tick or two
/// between tiles.
const STRIDE: u32 = 3;
/// The ticks one stands idle before it turns to the viewer.
const IDLE: u32 = 20;
/// The most new pictures a frame, those of creatures not seen before aside: a
/// few milliseconds on a phone, whose frames a brawl of five a frame held up
/// (D-584).
const NEW: usize = 1;
/// The most that walk at once in all the frames of their gait; with more about, each
/// in every other, which are half as many to draw and to keep (D-671).
const FEW: usize = 16;
/// The ticks it takes to go over from one movement to another (D-614).
const OVER: f32 = 4.0;
/// The ticks it does what it is at one way, before it may another (D-614).
const WAYS: u64 = 66;
/// How high a thing thrown flies, in tiles.
const ARC: f32 = 0.7;
/// The steps a pack swells in.
const FULL: u32 = 3;

/// How one goes: from one place to another this very tick, in its stride but
/// not just now, or not at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gait {
    Goes,
    Strides,
    Stands,
}

/// A component and the word of a field in it.
type Word = (u32, usize);

fn word(world: &World, (component, at): Word, slot: u32) -> Option<u32> {
    world.set(component)?.get(slot)?.get(at).copied()
}

/// The entity a field names, if it lives.
fn named(world: &World, (component, at): Word, slot: u32) -> Option<Entity> {
    let of = Entity::new(
        word(world, (component, at), slot)?,
        word(world, (component, at + 1), slot)?,
    );
    world.entities().is_alive(of).then_some(of)
}

/// The fields a figure is read by.
#[derive(Clone, Debug)]
struct Reads {
    /// Each look, by its name: a field, or nothing for one it always has.
    looks: Vec<(String, Option<Word>, Vec<String>)>,
    bands: Vec<(String, Word, Bands)>,
    acts: Option<(Word, Vec<String>)>,
    there: Option<Word>,
    sleeps: Option<Word>,
    gaits: Option<(Word, Vec<String>)>,
    falls: Option<u32>,
    aims: Option<(Word, Word, Vec<String>)>,
    minds: Option<Word>,
    turned: BTreeMap<String, u8>,
    leans: Option<(f32, Vec<String>)>,
    young: Option<(u32, String)>,
    geared: bool,
}

impl Reads {
    fn new(world: &World, figure: &Figure) -> Result<Self, SceneError> {
        let field = |component: &str, field: &str| field_index(world, component, field);
        let mut looks = Vec::new();
        for (name, component, of, values) in &figure.looks {
            let by = (!component.is_empty()).then(|| field(component, of));
            looks.push((name.clone(), by.transpose()?, values.clone()));
        }
        let bands = figure.bands.iter().map(|(name, component, of, bands)| {
            Ok::<_, SceneError>((name.clone(), field(component, of)?, bands.clone()))
        });
        let bands = bands.collect::<Result<_, _>>()?;
        let of = |it: &(String, String)| field(&it.0, &it.1);
        let acts = figure.acts.as_ref();
        let there = acts.filter(|_| !figure.there.is_empty());
        let falls = (!figure.falls.is_empty()).then(|| {
            let id = world.component_id(&figure.falls);
            id.ok_or_else(|| SceneError::UnknownComponent(figure.falls.clone()))
        });
        let aims = figure.aims.as_ref().map(|(component, x, y, clips)| {
            Ok::<_, SceneError>((field(component, x)?, field(component, y)?, clips.clone()))
        });
        let gaits = figure.gaits.as_ref();
        let gaits = gaits.map(|(component, of, clips)| {
            Ok::<_, SceneError>((field(component, of)?, clips.clone()))
        });
        let mut at_it = None;
        if let Some((component, of, clips)) = acts {
            at_it = Some((field(component, of)?, clips.clone()));
        }
        let mut arrived = None;
        if let Some((component, ..)) = there {
            arrived = Some(field(component, &figure.there)?);
        }
        let young = figure.young.as_ref().map(|(component, young)| {
            let id = world.component_id(component);
            let id = id.ok_or_else(|| SceneError::UnknownComponent(component.clone()))?;
            Ok::<_, SceneError>((id, young.clone()))
        });
        Ok(Self {
            looks,
            bands,
            acts: at_it,
            young: young.transpose()?,
            there: arrived,
            sleeps: figure.sleeps.as_ref().map(of).transpose()?,
            gaits: gaits.transpose()?,
            falls: falls.transpose()?,
            aims: aims.transpose()?,
            minds: figure.minds.as_ref().map(of).transpose()?,
            turned: figure.turned.clone(),
            leans: figure.leans.clone(),
            geared: figure.geared,
        })
    }
}

/// The fields what one has on it is read by, and how each kind is drawn.
#[derive(Clone, Debug)]
struct Links {
    gear: Gear,
    to: Word,
    how: Word,
    hand: u32,
    kind: Word,
    room: Word,
    /// Each kind's tile, and its name.
    kinds: Vec<(String, u16)>,
}

/// What one has on it.
#[derive(Clone, Debug, Default)]
struct Has {
    holds: BTreeMap<String, Thing>,
    looks: BTreeMap<String, String>,
    full: u8,
}

/// A creature on the level shown, as the scene has found it.
#[derive(Clone, Debug)]
pub struct Stage {
    pub entity: Entity,
    /// Its figure.
    pub figure: String,
    /// Where its tile is drawn at the tick before, and now.
    pub from: (f32, f32),
    pub to: (f32, f32),
    /// Whether it goes there on its feet, and is not only drawn nearer to what
    /// it works at, or back (D-672).
    pub goes: bool,
    pub hop: (f32, f32),
}

/// One as it was last seen.
#[derive(Clone, Debug)]
struct Actor {
    stage: Stage,
    stance: Rc<Stance>,
    way: u8,
    /// The tick it was read at, and the one it took up what it is at.
    read: u64,
    since: u64,
    /// The pixels it had walked at the tick before, and walks in this.
    walked: (f32, f32),
    still: u32,
    /// What it was last drawn as, and in which frame of its movement.
    shown: Option<Of>,
    frame: u32,
    /// The movement it was at before this, and the frame it was in then.
    after: Option<(String, u32)>,
    /// The pictures of its gait it was drawn as last, by the frame and the way it
    /// faced, for when there is no time for the one it should be (D-671).
    steps: BTreeMap<(u32, u8), (Rc<Stance>, Of)>,
    /// The frames it has waited for the picture it should be.
    waits: u32,
    /// How many of the pictures of its round there are, from the one it is in.
    ahead: u32,
}

/// The ways it may face instead, and the frames of its gait it may be in: first as
/// it should, and then as near to that as there is (D-671).
const LIKE: [(u32, u8); 8] = [
    (0, 0),
    (7, 0),
    (1, 0),
    (0, 1),
    (0, 7),
    (7, 1),
    (7, 7),
    (6, 0),
];

/// How much there is no time for a picture: one never drawn is drawn at once, one
/// that would stand still as it walks before all else, and one that only goes over
/// from one pose to another last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Want {
    New,
    Stiff,
    Other,
    Like,
    Over,
}

impl Actor {
    /// The picture of it in its gait nearest to the one it should be, if there is
    /// any: in an older coat, a frame off, or turned a little.
    fn like(&self, frames: u32, cells: &mut Cells) -> Option<(u16, Of)> {
        LIKE.iter().find_map(|(on, turns)| {
            let at = ((self.frame + on) % frames.max(1), (self.way + turns) % 8);
            let (stance, of) = self.steps.get(&at)?;
            // In another gait, or with another thing in its hands, it is not as it was.
            let own = &self.stance;
            (stance.clip == own.clip && stance.holds == own.holds).then_some(())?;
            Some((cells.found(of)?, of.clone()))
        })
    }

    /// The next picture of its round there is none of, if it walks, and how soon it
    /// is to be it.
    fn next(&mut self, book: &Book, cells: &mut Cells, each: u32) -> Option<(u32, Of)> {
        let clip = book.clip(&self.stance)?;
        let rounds = clip.walked && self.walked.1 > 0.0 && self.ahead < clip.frames;
        let frame = (self.frame + self.ahead) % clip.frames.max(1);
        let of = rounds.then(|| Of::Pose(Rc::clone(&self.stance), frame, self.way))?;
        let none = cells.found(&of).is_none();
        self.ahead += if none { 0 } else { each };
        none.then_some((self.ahead, of))
    }

    /// What it is drawn as, which should be `of`: that, or, if there is none yet,
    /// what is most like it; or as it was, a frame longer.
    fn picture(&mut self, book: &Book, cells: &mut Cells, of: Of) -> (u16, Of) {
        let gait = book.clip(&self.stance).filter(|clip| clip.walked);
        if let Some(cell) = cells.found(&of) {
            self.waits = 0;
            if gait.is_some() && self.after.is_none() {
                let own = (Rc::clone(&self.stance), of.clone());
                self.steps.insert((self.frame, self.way), own);
            }
            return (cell, of);
        }
        self.waits += 1;
        let like = gait.and_then(|clip| self.like(clip.frames, cells));
        // Not over from one pose to another, but at the other at once.
        let at = Of::Pose(Rc::clone(&self.stance), self.frame, self.way);
        let like = like.or_else(|| Some((cells.found(&at)?, at)));
        let was = like.or_else(|| {
            let was = self.shown.take()?;
            Some((cells.found(&was)?, was))
        });
        was.unwrap_or_else(|| (cells.cell(book, &of), of))
    }
}

/// What one in a fight is at (D-584): the one it is at, the number of its move,
/// when it began that, when it lands and when it is through, and what with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Bout {
    foe: Option<Entity>,
    act: u32,
    since: u32,
    lands: u32,
    until: u32,
    what: Option<Entity>,
    /// What that is drawn as.
    tile: Option<u16>,
}

impl Bout {
    /// How far through its move it is at `now`, and how far out it is with it:
    /// all the way as it lands.
    fn out(&self, now: f32) -> (f32, f32) {
        let gone = (now - self.since as f32).max(0.0);
        let all = self.until.saturating_sub(self.since).max(1) as f32;
        let lands = self.lands.saturating_sub(self.since) as f32;
        let out = if gone < lands {
            gone / lands
        } else {
            1.0 - ((gone - lands) / (all - lands).max(1.0)).min(1.0)
        };
        ((gone / all).min(0.999), out * out * (3.0 - 2.0 * out))
    }
}

/// All of them, and the pictures they are drawn with.
#[derive(Clone, Debug)]
pub struct Cast {
    book: Rc<Book>,
    reads: BTreeMap<String, Reads>,
    links: Option<Links>,
    /// Each thing's words of place, across and down.
    position: (u32, usize, usize),
    /// How those who fight are read, and each who does.
    fights: Option<(Fights, [Word; 7])>,
    bouts: BTreeMap<u32, Bout>,
    /// Those by a fight: where it is read whom each looks at and what it does, and
    /// the clip of each thing it may do.
    by: Option<(Word, Word, Vec<String>)>,
    /// Who bleeds, by a wound how bad, and the look that makes.
    wounds: Option<(Word, u32, String)>,
    has: BTreeMap<u32, Has>,
    /// Things in a hand or worn, drawn with who has them.
    hidden: BTreeSet<u32>,
    actors: BTreeMap<Entity, Actor>,
    /// The tiles of furniture walked through, and where each is.
    fronts: Vec<((f32, f32), u16)>,
    tick: u64,
    cells: RefCell<Cells>,
    /// Those asked for close up, each with whether it strikes, as it was when it
    /// first was; and, once it is drawn, where its cells are among each other
    /// (D-589).
    close: RefCell<BTreeMap<(u32, bool), Close>>,
}

/// One close up: how it stands, and, drawn, what of it there is.
#[derive(Clone, Debug)]
struct Close {
    stance: Rc<Stance>,
    /// The frame of it, and the way it faces.
    how: (u32, u8),
    drawn: Option<Large>,
}

impl Cast {
    /// The figure the one in `slot`, a `figure` once it is grown, is drawn as
    /// (D-580).
    #[must_use]
    pub fn grown<'a>(&'a self, world: &World, figure: &'a String, slot: u32) -> &'a String {
        let young = self
            .reads
            .get(figure)
            .and_then(|reads| reads.young.as_ref());
        let is = |of: u32| world.set(of).is_some_and(|set| set.contains(slot));
        young
            .filter(|young| is(young.0))
            .map_or(figure, |young| &young.1)
    }

    /// Reads `book`'s figures from `world`, whose places are in `position`;
    /// `kinds` the tiles things are drawn as, each its name, by their kind.
    ///
    /// # Errors
    ///
    /// A component or a field the world has not.
    pub fn new(
        world: &World,
        book: Rc<Book>,
        position: (u32, usize, usize),
        kinds: impl Fn(&str) -> Vec<(String, u16)>,
    ) -> Result<Self, SceneError> {
        let mut reads = BTreeMap::new();
        for (name, figure) in &book.file.figures {
            reads.insert(name.clone(), Reads::new(world, figure)?);
        }
        let links = book.file.gear.as_ref().map(|gear| {
            let (component, to, how) = &gear.links;
            let hand = world.component_id(&gear.hand);
            Ok::<_, SceneError>(Links {
                to: field_index(world, component, to)?,
                how: field_index(world, component, how)?,
                hand: hand.ok_or_else(|| SceneError::UnknownComponent(gear.hand.clone()))?,
                kind: field_index(world, &gear.kind.0, &gear.kind.1)?,
                room: field_index(world, &gear.room.0, &gear.room.1)?,
                kinds: kinds(&gear.kind.0),
                gear: gear.clone(),
            })
        });
        let wounds = book.file.wounds.as_ref();
        let wounds = wounds.map(|(component, field, least, look)| {
            let by = field_index(world, component, field)?;
            Ok::<_, SceneError>((by, *least, look.clone()))
        });
        let fights = book.file.fights.as_ref().map(|by| {
            let field = |field: &str| field_index(world, &by.component, field);
            let words = [
                field(&by.ended)?,
                field(&by.foe)?,
                field(&by.act)?,
                field(&by.since)?,
                field(&by.lands)?,
                field(&by.until)?,
                field(&by.what)?,
            ];
            Ok::<_, SceneError>((by.clone(), words))
        });
        let by = book.file.fights.as_ref().and_then(|it| it.by.as_ref());
        let by = by.map(|(component, of, does, clips)| {
            let field = |field: &str| field_index(world, component, field);
            Ok::<_, SceneError>((field(of)?, field(does)?, clips.clone()))
        });
        Ok(Self {
            by: by.transpose()?,
            fights: fights.transpose()?,
            wounds: wounds.transpose()?,
            bouts: BTreeMap::new(),
            links: links.transpose()?,
            reads,
            book,
            position,
            has: BTreeMap::new(),
            hidden: BTreeSet::new(),
            actors: BTreeMap::new(),
            fronts: Vec::new(),
            tick: 0,
            cells: RefCell::default(),
            close: RefCell::default(),
        })
    }

    /// Whether the thing in `slot` is drawn with who has it.
    #[must_use]
    pub fn hides(&self, slot: u32) -> bool {
        self.hidden.contains(&slot)
    }

    /// Reads what each creature holds and wears; `drawn` whether the one in a
    /// slot is drawn as a figure.
    pub fn read(&mut self, world: &World, drawn: impl Fn(u32) -> bool) {
        self.tick = world.tick();
        self.bouts = self.fighting(world);
        (self.has, self.hidden) = (BTreeMap::new(), BTreeSet::new());
        // What one lets fly is drawn as it flies.
        let throws = self.fights.as_ref().map_or(0, |(by, _)| by.throws);
        let flying = self.bouts.values().filter(|bout| bout.act == throws);
        let flying = flying.filter(|bout| self.tick > u64::from(bout.lands));
        self.hidden
            .extend(flying.filter_map(|bout| Some(bout.what?.slot)));
        let Some(links) = &self.links else { return };
        let slots = world.set(links.to.0).map_or(&[][..], |set| set.slots());
        let gear = &links.gear;
        let how = |slot: u32| word(world, links.how, slot).unwrap_or(0);
        // The body a part is of.
        let body = |slot: u32| {
            let up = |&at: &u32| {
                let of = named(world, links.to, at).filter(|_| how(at) == gear.part);
                of.map(|of| of.slot)
            };
            // An arm of a chest of a body: few.
            std::iter::successors(Some(slot), up)
                .take(16)
                .last()
                .unwrap_or(slot)
        };
        let mut packed: BTreeMap<u32, u32> = BTreeMap::new();
        let mut on = Vec::new();
        for &slot in slots {
            let Some(to) = named(world, links.to, slot) else {
                continue;
            };
            let how = how(slot);
            if how == gear.inside {
                *packed.entry(to.slot).or_default() += 1;
            } else if how == gear.held || how == gear.worn {
                on.push((slot, to.slot, how == gear.held));
            }
        }
        // Which hand is which, the first of each body its right.
        let mut hands: BTreeMap<u32, u32> = BTreeMap::new();
        for &slot in world.set(links.hand).map_or(&[][..], |set| set.slots()) {
            let first = hands.entry(body(slot)).or_insert(slot);
            *first = slot.min(*first);
        }
        if let Some((by, least, look)) = &self.wounds {
            for &part in world.set(by.0).map_or(&[][..], |set| set.slots()) {
                let bad = word(world, *by, part).unwrap_or(0) >= *least;
                let whose = body(part);
                if bad && drawn(whose) {
                    let looks = &mut self.has.entry(whose).or_default().looks;
                    looks.insert(look.clone(), "on".into());
                }
            }
        }
        for (slot, to, held) in on {
            let whose = body(to);
            if !drawn(whose) {
                continue;
            }
            self.hidden.insert(slot);
            let kind = word(world, links.kind, slot).unwrap_or(0) as usize;
            let Some((name, tile)) = links.kinds.get(kind) else {
                continue;
            };
            let has = self.has.entry(whose).or_default();
            if held {
                let shape = gear.holds.iter().find(|held| held.of.contains(name));
                let right = hands.get(&whose).is_none_or(|&first| first == to);
                let hand = match shape {
                    Some(held) if held.both => "load",
                    _ if right => "right",
                    _ => "left",
                };
                let thing = shape.map_or(Thing::Tile(*tile), |held| {
                    let ramps = held
                        .ramps
                        .iter()
                        .map(|(of, ramp)| (of.clone(), ramp.clone()));
                    Thing::Shape(held.shape.clone(), ramps.collect())
                });
                has.holds.insert(hand.into(), thing);
            } else if let Some(worn) = gear.wears.iter().find(|worn| worn.of.contains(name)) {
                has.looks.extend(worn.looks.clone());
                let room = word(world, links.room, slot).unwrap_or(0);
                let share = packed.get(&slot).unwrap_or(&0) * FULL;
                let full = share.checked_div(room).unwrap_or(0).min(FULL);
                has.full = has.full.max(u8::try_from(full).unwrap_or(0));
            }
        }
    }

    /// Each who fights, and what it is at in it.
    fn fighting(&self, world: &World) -> BTreeMap<u32, Bout> {
        let mut bouts = BTreeMap::new();
        for (_, [ended, foe, act, since, lands, until, what]) in self.fights.iter() {
            let slots = world.set(ended.0).map_or(&[][..], |set| set.slots());
            for &slot in slots {
                let of = |by: &Word| word(world, *by, slot).unwrap_or(0);
                if of(ended) != 0 {
                    continue;
                }
                let what = named(world, *what, slot);
                let bout = Bout {
                    foe: named(world, *foe, slot),
                    act: of(act),
                    since: of(since),
                    lands: of(lands),
                    until: of(until),
                    what,
                    tile: what.and_then(|what| {
                        let links = self.links.as_ref()?;
                        let kind = word(world, links.kind, what.slot)? as usize;
                        Some(links.kinds.get(kind)?.1)
                    }),
                };
                bouts.insert(slot, bout);
            }
        }
        bouts
    }

    /// How the move of `bout` looks: its clip, and how far it goes with it.
    fn moves(&self, bout: &Bout) -> Option<&(String, f32, f32)> {
        self.fights.as_ref()?.0.moves.get(bout.act as usize)
    }

    /// How the one in `slot` looks as `figure`, and what it is at, by how it
    /// goes.
    fn stance(&self, world: &World, figure: &str, slot: u32, gait: Gait) -> Stance {
        let mut stance = Stance {
            figure: figure.into(),
            clip: "stand".into(),
            ..Stance::default()
        };
        let Some(reads) = self.reads.get(figure) else {
            return stance;
        };
        for (name, by, values) in &reads.looks {
            let value = by.and_then(|by| word(world, by, slot)).unwrap_or(0) as usize;
            let value = values.get(value.checked_rem(values.len()).unwrap_or(0));
            stance
                .looks
                .extend(value.map(|value| (name.clone(), value.clone())));
        }
        for (name, by, bands) in &reads.bands {
            let much = word(world, *by, slot).unwrap_or(0).cast_signed();
            let band = bands.iter().find(|band| much >= band.0);
            stance
                .looks
                .extend(band.map(|band| (name.clone(), band.1.clone())));
        }
        if let Some(has) = self.has.get(&slot).filter(|_| reads.geared) {
            stance.looks.extend(has.looks.clone());
            stance.holds.clone_from(&has.holds);
            // The one thing it holds, or its tool, is in the hand that does the
            // work: a pick in the other hung there while the bare one dug
            // (D-576).
            let tool = |hand: &str| matches!(stance.holds.get(hand), Some(Thing::Shape(..)));
            if stance.holds.contains_key("left")
                && (tool("left") || !stance.holds.contains_key("right"))
                && !tool("right")
            {
                let (left, right) = (stance.holds.remove("left"), stance.holds.remove("right"));
                stance
                    .holds
                    .extend(left.map(|thing| ("right".into(), thing)));
                stance
                    .holds
                    .extend(right.map(|thing| ("left".into(), thing)));
            }
            stance.full = has.full;
        }
        let set = |by: Option<Word>| by.and_then(|by| word(world, by, slot)).unwrap_or(0) != 0;
        let fell = |&of: &u32| world.set(of).is_some_and(|set| set.contains(slot));
        // What it does in a fight, but for its steps between one blow and the next.
        let bout = self.bouts.get(&slot);
        let bout = bout.filter(|bout| bout.act > 0 || gait == Gait::Stands);
        let blow = bout.and_then(|bout| self.moves(bout));
        let goes = reads.gaits.as_ref();
        let goes = goes.and_then(|(by, clips)| clips.get(word(world, *by, slot)? as usize));
        let goes = goes.map(String::as_str);
        let clip = if reads.falls.as_ref().is_some_and(fell) {
            stance.looks.insert("eyes".into(), "shut".into());
            stance.holds.clear();
            "dead"
        } else if set(reads.sleeps) && gait != Gait::Goes {
            stance.looks.insert("eyes".into(), "shut".into());
            stance.holds.clear();
            "sleep"
        } else if let Some((clip, ..)) = blow {
            clip.as_str()
        } else if gait != Gait::Stands {
            goes.unwrap_or("walk")
        } else if let Some(down @ ("sit" | "nurse")) = goes {
            down
        } else if let Some(clip) = self.stands_by(world, slot) {
            clip
        } else if let Some((by, clips)) = reads.acts.as_ref().filter(|_| set(reads.there)) {
            let task = word(world, *by, slot).unwrap_or(0) as usize;
            let clip = clips.get(task).or(clips.last());
            clip.map_or("stand", String::as_str)
        } else {
            "stand"
        };
        stance.clip = clip.into();
        // One with no such blow strikes as it does, or stands.
        for other in ["strike", "stand"] {
            if blow.is_some() && self.book.clip(&stance).is_none() {
                stance.clip = other.into();
            }
        }
        // Something in both arms, or in a hand or each, if it has a way to bear it:
        // before it, not out to its side (D-604).
        let has = |hand: &str| stance.holds.contains_key(hand);
        let bears = match (has("load"), has("right"), has("left")) {
            (true, ..) => "load",
            (_, true, true) => "both",
            (_, true, _) => "held",
            _ => {
                stance
                    .clip
                    .extend(blow.is_none().then(|| self.another(&stance, slot)));
                return stance;
            }
        };
        let own = std::mem::replace(&mut stance.clip, format!("{clip}-{bears}"));
        if self.book.clip(&stance).is_none() {
            stance.clip = own;
        }
        stance
    }

    /// The other way the one in `slot` does what it is at for now, by what its
    /// movement's name ends in, if there are any: one after another, its own of all
    /// the most often (D-614).
    fn another(&self, stance: &Stance, slot: u32) -> String {
        let figure = self.book.file.figures.get(&stance.figure);
        let named = |nth: &u32| format!("{}~{nth}", stance.clip);
        let has = |nth: &u32| figure.is_some_and(|it| it.clips.contains_key(&named(nth)));
        let many = (1..).take_while(has).count() as u32;
        let turn = (self.tick + u64::from(slot) * 23) / WAYS;
        let draw = (turn as u32 ^ slot.rotate_left(7)).wrapping_mul(0x9e37_79b9) >> 16;
        match draw % (many + 2) {
            nth if nth > 0 && nth <= many => format!("~{nth}"),
            _ => String::new(),
        }
    }

    /// What one by a fight does about it, by the name of its clip.
    fn stands_by(&self, world: &World, slot: u32) -> Option<&str> {
        let (_, does, clips) = self.by.as_ref()?;
        let does = word(world, *does, slot)? as usize;
        let clip = clips.get(does).filter(|clip| !clip.is_empty());
        Some(clip.map_or("stand", String::as_str))
    }

    /// Which way one at something looks: at whom or what it minds, or at the
    /// tile it works; none, if at nothing.
    fn looks_at(&self, world: &World, stage: &Stage, clip: &str) -> Option<u8> {
        let reads = self.reads.get(&stage.figure)?;
        let clip = clip.split('~').next().unwrap_or(clip);
        let turned = reads.turned.get(clip).copied();
        turned.or_else(|| {
            let (east, south) = self.minds(world, reads, stage.entity.slot, clip)?;
            way(east, south)
        })
    }

    /// How much nearer the one in `slot`, a `figure`, is drawn to what it works at
    /// than it stands, across and down in tiles (D-672): beside that, and at work that
    /// is done so.
    pub fn nearer(&self, world: &World, figure: &str, slot: u32) -> Option<(f32, f32)> {
        let reads = self.reads.get(figure)?;
        let (by, clips) = reads.leans.as_ref()?;
        let ((component, at), acts) = reads.acts.as_ref()?;
        let there = word(world, reads.there?, slot)? != 0;
        let act = acts.get(word(world, (*component, *at), slot)? as usize)?;
        let leans = there && clips.contains(act);
        let (east, south) = self.minds(world, reads, slot, act).filter(|_| leans)?;
        let far = east.hypot(south);
        (far > 0.0 && far < 1.5).then(|| (east / far * by, south / far * by))
    }

    /// How far east and south of the one in `slot` is whom or what it minds, or the
    /// tile it works, at the movement `clip`.
    fn minds(&self, world: &World, reads: &Reads, slot: u32, clip: &str) -> Option<(f32, f32)> {
        let to = |x: u32, y: u32| {
            let (id, across, down) = self.position;
            let own = |at| Some(word(world, (id, at), slot)?.cast_signed());
            let east = x.cast_signed().saturating_sub(own(across)?);
            let south = y.cast_signed().saturating_sub(own(down)?);
            Some((east as f32, south as f32))
        };
        // Whom it fights before all.
        let fights = self.bouts.get(&slot).and_then(|bout| bout.foe);
        let by = || named(world, self.by.as_ref()?.0, slot);
        let whom = fights
            .or_else(by)
            .or_else(|| reads.minds.and_then(|by| named(world, by, slot)));
        let whom = whom.and_then(|whom| {
            let (id, across, down) = self.position;
            let at = world.set(id)?.get(whom.slot)?;
            to(at[across], at[down])
        });
        whom.or_else(|| {
            let aims = reads.aims.as_ref();
            let (x, y, _) = aims.filter(|(_, _, clips)| clips.iter().any(|it| it == clip))?;
            to(word(world, *x, slot)?, word(world, *y, slot)?)
        })
    }

    /// Notes those on the level shown, as they are at this tick, and the
    /// furniture they may walk behind, each tile where it is.
    pub fn enter(&mut self, world: &World, stages: Vec<Stage>, fronts: Vec<((f32, f32), u16)>) {
        self.fronts = fronts;
        let mut before = std::mem::take(&mut self.actors);
        for stage in stages {
            let (east, south) = (stage.to.0 - stage.from.0, stage.to.1 - stage.from.1);
            let was = before.remove(&stage.entity);
            // Along between two ways, it keeps to the one it faces (D-670).
            let own = was.as_ref().map_or(0, |was| was.way);
            let (x, y) = faces(own);
            let along = x * east + y * south > 0.86 * east.hypot(south);
            let went = way(east, south).filter(|_| stage.goes);
            let went = went.map(|went| if along { own } else { went });
            if let Some(mut was) = was.clone().filter(|was| was.read == self.tick) {
                was.stage = stage;
                self.actors.insert(was.stage.entity, was);
                continue;
            }
            let still = match (went, &was) {
                (Some(_), _) => 0,
                (None, Some(was)) => was.still.saturating_add(1),
                (None, None) => IDLE,
            };
            let walks = still < STRIDE;
            let gait = match (went, walks) {
                (Some(_), _) => Gait::Goes,
                (_, true) => Gait::Strides,
                _ => Gait::Stands,
            };
            let mut stance = self.stance(world, &stage.figure, stage.entity.slot, gait);
            // In its stride, but where it is to do something: it does that.
            if walks && went.is_none() {
                let there = self.stance(world, &stage.figure, stage.entity.slot, Gait::Stands);
                if !there.clip.starts_with("stand") {
                    stance = there;
                }
            }
            let clip = self.book.clip(&stance);
            // One that is struck back a tile still faces whom it fights.
            let fights = self.bouts.get(&stage.entity.slot);
            let strikes = fights.is_some_and(|bout| bout.act > 0);
            let by = self.stands_by(world, stage.entity.slot).is_some();
            let to = if clip.is_some_and(|clip| clip.lies.is_some()) {
                // Across, its head to one side: along, it is all soles.
                if (1..=4).contains(&own) { 2 } else { 6 }
            } else if let Some(went) = went.filter(|_| !strikes) {
                went
            } else if stance.clip.starts_with("stand") && fights.is_none() && !by {
                if still < IDLE { own } else { 0 }
            } else {
                let at = self.looks_at(world, &stage, &stance.clip);
                at.unwrap_or(if still < IDLE { own } else { 0 })
            };
            // One not seen before looks where it is to at once.
            let way = if was.is_some() { toward(own, to) } else { to };
            let step = (east * east + south * south).sqrt() * TILE;
            let walked = was.as_ref().map_or(0.0, |was| was.walked.0 + was.walked.1);
            let since = match &was {
                Some(was) if was.stance.clip == stance.clip => was.since,
                Some(_) => self.tick,
                // Not all in step.
                None => self
                    .tick
                    .saturating_sub(u64::from(stage.entity.slot * 7 % 60)),
            };
            // Over from what it was at to what it is at; but a blow is sudden.
            let (frame, after) = match &was {
                Some(was) if was.stance.clip == stance.clip => (was.frame, was.after.clone()),
                Some(was) if !strikes => (0, Some((was.stance.clip.clone(), was.frame))),
                _ => (0, None),
            };
            let stance = match &was {
                Some(was) if *was.stance == stance => Rc::clone(&was.stance),
                _ => Rc::new(stance),
            };
            let entity = stage.entity;
            let same = |was: &&Actor| Rc::ptr_eq(&was.stance, &stance) && was.way == way;
            let ahead = was.as_ref().filter(same).map_or(0, |was| was.ahead);
            let (shown, steps, waits) =
                was.map_or_else(Default::default, |was| (was.shown, was.steps, was.waits));
            let actor = Actor {
                steps,
                waits,
                ahead,
                stage,
                way,
                read: self.tick,
                since,
                walked: (walked % 4096.0, step),
                still,
                shown,
                frame,
                after,
                stance,
            };
            self.actors.insert(entity, actor);
        }
    }

    /// Each as it is drawn `blend` of the way from the tick before to now:
    /// those that lie first, then those farther from the viewer before those
    /// nearer, who so stand before them.
    pub fn sprites(&mut self, blend: f32) -> Vec<Sprite> {
        let mut cells = self.cells.borrow_mut();
        cells.turn();
        // Where each that fights is with what it does: toward the one it is at
        // and back, or out of its way; and what flies from the one to the other.
        let now = self.tick as f32 - 1.0 + blend;
        let throws = self.fights.as_ref().map_or(0, |(by, _)| by.throws);
        let mut fights_at: BTreeMap<Entity, (f32, (f32, f32))> = BTreeMap::new();
        let mut flying = Vec::new();
        for (entity, actor) in &self.actors {
            let bout = self.bouts.get(&entity.slot).filter(|bout| bout.act > 0);
            let foe = bout.and_then(|bout| self.actors.get(&bout.foe?));
            let Some(((bout, foe), looks)) = bout.zip(foe).zip(bout.and_then(|it| self.moves(it)))
            else {
                continue;
            };
            let (own, its) = (actor.stage.to, foe.stage.to);
            let (east, south) = (its.0 - own.0, its.1 - own.1);
            // No farther than to the next tile.
            let near = 1.5 / east.hypot(south).max(1.5);
            let (east, south) = (east * near, south * near);
            let (share, out) = bout.out(now);
            let side = if (bout.since + entity.slot) % 2 == 0 {
                1.0
            } else {
                -1.0
            };
            let (ahead, aside) = (looks.1 * out, looks.2 * out * side);
            let by = (east * ahead - south * aside, south * ahead + east * aside);
            fights_at.insert(*entity, (share, by));
            if bout.act == throws && now >= bout.lands as f32 {
                let all = bout.until.saturating_sub(bout.lands).max(1) as f32;
                let way = ((now - bout.lands as f32) / all).min(1.0);
                let up = ARC * 4.0 * way * (1.0 - way) + 0.3 * (1.0 - way);
                let across = own.0 + (its.0 - own.0) * way;
                let at = (across, own.1 + (its.1 - own.1) * way - up);
                flying.extend(bout.tile.map(|tile| (tile, at)));
            }
        }
        // What each should be drawn as, and who there is no such picture of.
        let mut wants: BTreeMap<Entity, Of> = BTreeMap::new();
        let mut late: Vec<(Want, std::cmp::Reverse<u32>, Entity)> = Vec::new();
        let walking = self.actors.values().filter(|it| it.walked.1 > 0.0).count();
        let each = if walking > FEW { 2 } else { 1 };
        for (entity, actor) in &mut self.actors {
            let clip = self.book.clip(&actor.stance);
            let walks = clip.is_some_and(|clip| clip.walked);
            let gone = if walks {
                actor.walked.0 + actor.walked.1 * blend
            } else {
                ((self.tick - actor.since.min(self.tick)) as f32 + blend) / TICKS
            };
            let fights = fights_at.get(entity);
            let frame = clip.map_or(0, |clip| {
                clip.frame(fights.map_or(gone, |(share, _)| share * clip.lasts))
            });
            let frame = if walks { frame - frame % each } else { frame };
            actor.frame = frame;
            let long = self.tick.saturating_sub(actor.since) as f32 + blend;
            let after = actor.after.take_if(|_| long < OVER);
            let over = after.is_some();
            let stance = after.as_ref().map_or_else(
                || Rc::clone(&actor.stance),
                |(from, was)| {
                    let over = 1 + (long / OVER * 3.0) as u8;
                    Rc::new(Stance {
                        after: Some((from.clone(), *was, over.min(3))),
                        ..(*actor.stance).clone()
                    })
                },
            );
            actor.after = after;
            let of = Of::Pose(stance, frame, actor.way);
            if cells.found(&of).is_none() {
                let want = if actor.shown.is_none() {
                    Want::New
                } else if over {
                    Want::Over
                } else if !walks {
                    Want::Other
                } else if actor
                    .like(clip.map_or(1, |clip| clip.frames), &mut cells)
                    .is_some()
                {
                    Want::Like
                } else {
                    Want::Stiff
                };
                late.push((want, std::cmp::Reverse(actor.waits), *entity));
            }
            wants.insert(*entity, of);
        }
        // So many of them a frame, those that want it most and have waited the
        // longest first: by who came first, the last of many never walked (D-671).
        late.sort_unstable();
        for (want, _, entity) in late {
            if want == Want::New || cells.drawn() < NEW {
                wants.get(&entity).map(|of| cells.cell(&self.book, of));
            }
        }
        // With none to draw, one a walker is to come to next.
        let idle = cells.drawn() < NEW;
        let next = self.actors.values_mut().filter(|_| idle);
        let next = next.filter_map(|actor| actor.next(&self.book, &mut cells, each));
        let next = next.min_by_key(|next| next.0);
        next.map(|(_, of)| cells.cell(&self.book, &of));
        let mut sprites: Vec<((bool, f32), Sprite)> = Vec::new();
        for (entity, of) in wants {
            let actor = self.actors.get_mut(&entity).expect("wanted by one of them");
            let clip = self.book.clip(&actor.stance);
            let fights = fights_at.get(&entity).copied();
            let (cell, is) = actor.picture(&self.book, &mut cells, of);
            actor.shown = Some(is);
            // At work or on the floor it does not hop: at a bench it did with
            // each thing it took up (D-571).
            let idle = |clip: &str| clip.starts_with("stand") || clip.starts_with("walk");
            let hops = fights.is_none() && idle(&actor.stance.clip);
            let hop = if hops { actor.stage.hop } else { (0.0, 0.0) };
            let by = fights.map_or((0.0, 0.0), |(_, by)| by);
            let at = |at: (f32, f32)| (at.0 + CORNER.0 + by.0, at.1 + CORNER.1 + by.1);
            let sprite = Sprite {
                tile: cell,
                from: at(actor.stage.from),
                to: at(actor.stage.to),
                scale: 2.0,
                offset: CORNER,
                hop,
                still: false,
            };
            let stands = clip.is_none_or(|clip| clip.lies.is_none());
            sprites.push(((stands, sprite.at(blend).1), sprite));
        }
        for (tile, at) in flying {
            let sprite = Sprite {
                tile,
                from: at,
                to: at,
                scale: 1.0,
                offset: (0.0, 0.0),
                hop: (0.0, 0.0),
                still: false,
            };
            sprites.push(((true, at.1 + 1.0), sprite));
        }
        // Before one on its tile, or coming to it from behind; and behind one
        // that has stepped out before it.
        let stand: Vec<(f32, f32)> = sprites.iter().map(|it| it.1.at(blend)).collect();
        for &((x, y), tile) in &self.fronts {
            let (left, top) = (x + CORNER.0, y + CORNER.1);
            let by = |at: &(f32, f32)| (at.0 - left).abs() < 1.5 && (at.1 - top).abs() < 1.0;
            if stand.iter().any(by) {
                let sprite = Sprite {
                    tile: cells.cell(&self.book, &Of::Front(tile)),
                    from: (left, top),
                    to: (left, top),
                    scale: 2.0,
                    offset: CORNER,
                    hop: (0.0, 0.0),
                    still: false,
                };
                sprites.push(((true, top + 0.02), sprite));
            }
        }
        sprites.sort_by(|a, b| a.0.0.cmp(&b.0.0).then(a.0.1.total_cmp(&b.0.1)));
        sprites.into_iter().map(|(_, sprite)| sprite).collect()
    }

    /// The cell with the portrait of the one in `slot`, drawn as `figure`.
    #[must_use]
    pub fn portrait(&self, world: &World, figure: &str, slot: u32) -> u16 {
        let mut stance = self.stance(world, figure, slot, Gait::Stands);
        stance.clip = "stand".into();
        stance.holds.clear();
        stance.full = 0;
        let of = Of::Portrait(Rc::new(stance));
        self.cells.borrow_mut().cell(&self.book, &of)
    }

    /// The one in `slot`, a `figure`, close up (D-589), on its guard or as it
    /// `strikes`, facing `way`: none the first time this is asked, when it is
    /// drawn.
    #[must_use]
    pub fn large(
        &self,
        world: &World,
        figure: &str,
        (slot, strikes): (u32, bool),
        way: u8,
    ) -> Option<Large> {
        let mut close = self.close.borrow_mut();
        let own = close.entry((slot, strikes)).or_insert_with(|| {
            let mut stance = self.stance(world, figure, slot, Gait::Stands);
            // On its guard nothing it holds is before its face.
            super::large::shapes_only(&mut stance, strikes);
            stance.looks.insert("brows".into(), "angry".into());
            stance.looks.remove("eyes");
            // As it strikes at what it is before it, whichever way it does.
            let clips: &[&str] = if strikes {
                &["punch", "bite", "strike", "guard", "stand"]
            } else {
                &["guard", "stand"]
            };
            let has = |clip: &&&str| {
                stance.clip = (**clip).into();
                self.book.clip(&stance).is_some()
            };
            let found = clips.iter().find(has).copied().unwrap_or("stand");
            stance.clip = found.into();
            let frames = self.book.clip(&stance).map_or(1, |clip| clip.frames);
            Close {
                stance: Rc::new(stance),
                how: (if strikes { frames / 2 } else { 0 }, way),
                drawn: None,
            }
        });
        let (stance, (frame, way)) = (Rc::clone(&own.stance), own.how);
        let mut cells = self.cells.borrow_mut();
        // All of it there yet, and used now. Two that look alike are of one picture,
        // so where that is, is asked anew.
        let there = own.drawn.as_mut().is_some_and(|drawn| {
            drawn.cells.iter_mut().all(|(cell, at)| {
                let found = cells.found(&part(&stance, (frame, way), *at));
                *cell = found.unwrap_or(*cell);
                found.is_some()
            })
        });
        if there {
            return own.drawn.clone();
        }
        let close = self.book.close_up(&stance, frame, way);
        let put = close.cells.into_iter().map(|(at, rgba)| {
            let of = part(&stance, (frame, way), at);
            let cell = cells.found(&of);
            (cell.unwrap_or_else(|| cells.put(&of, rgba)), at)
        });
        own.drawn = Some(Large {
            cells: put.collect(),
            from: close.from,
            to: close.to,
        });
        // Some milliseconds: it is there the next time, and whoever asks for more
        // than one stops at the first that is not, so that no frame does two.
        None
    }

    /// Lets go of those that were asked for close up.
    pub fn let_go(&self) {
        self.close.borrow_mut().clear();
    }

    /// The pictures made since this was last asked, each with its cell.
    #[must_use]
    pub fn fresh(&self) -> Vec<(u16, Vec<u8>)> {
        self.cells.borrow_mut().fresh()
    }

    /// All the pictures used since the last frame began, each with its cell.
    #[must_use]
    pub fn used(&self) -> Vec<(u16, Vec<u8>)> {
        self.cells.borrow().used(&self.book)
    }
}

#[cfg(test)]
mod tests {
    use super::super::cells::FIGURE;
    use super::super::parse_figures;
    use super::super::tests::{FILE, book, tileset};
    use super::*;
    use crate::appearance::{Appearance, parse_appearance};
    use crate::scene::Scene;
    use antwika_domain::command::Command;
    use antwika_domain::schema::{ComponentSchema, FieldKind, FieldSchema};

    const RULES: &str = r#"(
        position: "Position", tileset: "", dynamic: true, background: (0, 0, 0),
        bounds: Some((0, 0, 20, 20)),
        tiles: [
            (component: "Mind", field: "task", values: ["nand-off"], figures: ["man", "guest"],
             over: [(tile: "nand-off", rule: "Bed", draws: "nand-on")]),
            (component: "Stack", field: "kind", values: ["wire-on", "wire-off", "nand-on", "segment-on"]),
            (component: "Bed", field: "", on: "wire-off"),
            (component: "Hand", field: "", on: "segment-on", behind: true),
        ],
    )"#;

    fn schema(name: &str, fields: &[&str]) -> ComponentSchema {
        let kind = |name: &str| match name {
            "aid" | "to" | "foe" | "what" | "of" => FieldKind::Entity,
            _ => FieldKind::I32,
        };
        let field = |name: &&str| FieldSchema {
            name: (*name).into(),
            kind: kind(name),
            merge: None,
            conserved: false,
        };
        ComponentSchema {
            name: name.into(),
            version: 1,
            fields: fields.iter().map(field).collect(),
        }
    }

    fn world() -> World {
        let schemas = vec![
            schema("Position", &["x", "y", "z"]),
            schema("Mind", &["task", "working", "wx", "wy", "aid"]),
            schema("Name", &["index"]),
            schema("Rest", &["asleep"]),
            schema("Mood", &["level"]),
            schema("Dead", &[]),
            schema("Attached", &["to", "how"]),
            schema("Hand", &[]),
            schema("Stack", &["kind"]),
            schema("Container", &["capacity"]),
            schema("Bed", &[]),
            schema(
                "Fighter",
                &["ended", "foe", "act", "since", "lands", "until", "what"],
            ),
            schema("Watch", &["of", "does"]),
            schema("Wound", &["kind"]),
            schema("Said", &["of", "when"]),
        ];
        World::new(schemas, 0).unwrap()
    }

    fn id(world: &World, name: &str) -> u32 {
        world.component_id(name).unwrap()
    }

    /// One at a place, at a task or not.
    fn man(world: &mut World, (x, y): (u32, u32), task: u32) -> Entity {
        let words = vec![task, 0, 0, 0, u32::MAX, 0];
        let parts = [
            ("Position", vec![x, y, 0]),
            ("Mind", words),
            ("Rest", vec![0]),
            ("Name", vec![0]),
            ("Mood", vec![0]),
        ];
        let parts = parts.map(|(name, words)| (id(world, name), words));
        world.spawn(parts.into()).unwrap()
    }

    /// A thing of a kind that hangs so from another.
    fn thing(world: &mut World, kind: u32, to: Entity, how: u32) -> Entity {
        let [slot, generation] = to.to_words();
        let parts = [
            ("Position", vec![5, 5, 0]),
            ("Stack", vec![kind]),
            ("Container", vec![2]),
            ("Attached", vec![slot, generation, how]),
        ];
        let parts = parts.map(|(name, words)| (id(world, name), words));
        world.spawn(parts.into()).unwrap()
    }

    fn part(world: &mut World, name: Option<&str>, to: Entity) -> Entity {
        let [slot, generation] = to.to_words();
        let mut parts = vec![(id(world, "Attached"), vec![slot, generation, 1])];
        parts.extend(name.map(|name| (id(world, name), Vec::new())));
        world.spawn(parts).unwrap()
    }

    fn put(world: &mut World, name: &str, of: Entity, at: usize, value: u32) {
        let id = id(world, name) as usize;
        let set = &mut world.sets_mut()[id];
        let words = set.words() as usize;
        let row = set.view().dense_index(of.slot).unwrap() as usize;
        set.values_mut()[row * words + at] = value;
    }

    fn appearance() -> Appearance {
        parse_appearance(RULES).unwrap()
    }

    fn scene(world: &World) -> Scene {
        let scene = Scene::new(world, &appearance(), &tileset()).unwrap();
        let book = Rc::new(book());
        scene
            .figured(world, &appearance(), &tileset(), book)
            .unwrap()
    }

    fn cast(world: &World) -> Cast {
        let kinds = |_: &str| {
            let names = ["wire-on", "wire-off", "nand-on", "segment-on"];
            names.iter().map(|name| ((*name).to_string(), 7)).collect()
        };
        let position = (id(world, "Position"), 0, 1);
        Cast::new(world, Rc::new(book()), position, kinds).unwrap()
    }

    fn stage(of: Entity, from: (f32, f32), to: (f32, f32)) -> Stage {
        Stage {
            entity: of,
            figure: "man".into(),
            from,
            to,
            goes: from != to,
            hop: (0.0, 0.0),
        }
    }

    /// The next tick, `of` having gone so.
    fn tick(cast: &mut Cast, world: &mut World, of: Entity, from: (f32, f32), to: (f32, f32)) {
        world.set_tick(world.tick() + 1);
        cast.read(world, |_| true);
        cast.enter(world, vec![stage(of, from, to)], Vec::new());
    }

    #[test]
    fn what_is_said_over_one_goes_with_it_frame_by_frame_and_not_up_and_down() {
        // D-622: one that walks south, a fifth of a tile a tick, and says another
        // thing every third tick; a bubble on each rule, one over the other.
        let rules = RULES.replace(
            "        tiles: [",
            r#"        tiles: [
            (component: "Said", field: "", on: "nand-on", follow: Some((field: "of", up: 54, newest: "when"))),
            (component: "Said", field: "", on: "nand-off", follow: Some((field: "of", up: 23, newest: "when"))),"#,
        );
        let rules = rules.replace(r#"position: "Position","#, r#"position: "Place","#);
        let rules = parse_appearance(&rules).unwrap();
        let mut schemas = world().schemas().to_vec();
        schemas.push(schema("Place", &["x", "y", "z", "dx", "dy"]));
        let mut world = World::new(schemas, 0).unwrap();
        let of = man(&mut world, (3, 3), 0);
        let place = id(&world, "Place");
        let put_at = |world: &mut World, of: Entity, y: f32| {
            let fine = ((y - 3.0) * 65536.0) as i32;
            let words = vec![3, 3, 0, 0, fine.cast_unsigned()];
            let command = Command::Insert {
                entity: of,
                component: place,
                value: words,
            };
            world.apply(vec![command]);
        };
        put_at(&mut world, of, 3.0);
        let scene = Scene::new(&world, &rules, &tileset()).unwrap();
        let mut scene = scene
            .figured(&world, &rules, &tileset(), Rc::new(book()))
            .unwrap();
        let mut heights = Vec::new();
        for tick in 0..30_u32 {
            world.set_tick(u64::from(tick));
            put_at(&mut world, of, 3.0 + (tick as f32 * 0.2).min(3.0));
            if tick % 3 == 0 {
                let [slot, generation] = of.to_words();
                let said = vec![
                    (place, vec![9, 9, 0, 0, 0]),
                    (id(&world, "Said"), vec![slot, generation, tick]),
                ];
                world.spawn(said).unwrap();
            }
            scene.update(&world);
            for blend in [0.0, 0.25, 0.5, 0.75, 1.0] {
                let body = scene.drawn_at(of, blend).unwrap().1;
                let over = scene.sprites().iter().flatten();
                let over = over.filter(|it| it.tile & FIGURE == 0);
                let over: Vec<f32> = over.map(|it| it.at(blend).1 - it.bob(blend)).collect();
                assert_eq!(over.len(), 2, "the newest alone");
                heights.extend(over.iter().map(|at| body - at));
            }
        }
        let near = |up: f32| {
            let up = up / 32.0;
            heights.iter().filter(|at| (**at - up).abs() < 1e-4).count()
        };
        assert_eq!(near(54.0) + near(23.0), heights.len(), "{heights:?}");
    }

    #[test]
    fn what_hangs_on_its_hands_and_back_is_read_as_it_is_drawn() {
        let mut world = world();
        let of = man(&mut world, (3, 3), 1);
        let arm = part(&mut world, None, of);
        let right = part(&mut world, Some("Hand"), arm);
        let left = part(&mut world, Some("Hand"), of);
        let stick = thing(&mut world, 0, right, 2);
        let odd = thing(&mut world, 3, left, 2);
        let pack = thing(&mut world, 2, of, 4);
        let inside = thing(&mut world, 0, pack, 3);
        // One worn that is not drawn, and one of a kind of no picture.
        thing(&mut world, 3, of, 4);
        thing(&mut world, 9, of, 4);
        let mut cast = cast(&world);
        cast.read(&world, |slot| slot == of.slot);
        assert!([stick, odd, pack].iter().all(|it| cast.hides(it.slot)));
        assert!(!cast.hides(inside.slot));
        let stance = cast.stance(&world, "man", of.slot, Gait::Stands);
        let red = vec![("metal".to_string(), "red".to_string())];
        assert_eq!(stance.holds["right"], Thing::Shape("stick".into(), red));
        assert_eq!(stance.holds["left"], Thing::Tile(7));
        assert_eq!((stance.looks["pack"].as_str(), stance.full), ("on", 1));
        assert_eq!(stance.looks["hat"], "red");
        // A guest shows none of it.
        assert!(
            cast.stance(&world, "guest", of.slot, Gait::Stands)
                .holds
                .is_empty()
        );
        assert_eq!(
            cast.stance(&world, "none", of.slot, Gait::Stands).clip,
            "stand"
        );
        // Carried in both arms, it stands otherwise, and walks as it does.
        put(&mut world, "Stack", stick, 0, 1);
        cast.read(&world, |_| true);
        let borne = |gait| cast.stance(&world, "man", of.slot, gait);
        assert!(borne(Gait::Stands).holds.contains_key("load"));
        assert_eq!(
            (borne(Gait::Stands).clip, borne(Gait::Strides).clip),
            ("stand-load".into(), "walk".into())
        );
        // Not drawn itself, what it has is drawn as it lies.
        cast.read(&world, |_| false);
        assert!(!cast.hides(stick.slot));
    }

    #[test]
    fn a_tool_in_the_other_hand_is_drawn_in_the_one_that_works() {
        // D-576: whichever hand has it, it is the right that swings.
        let mut world = world();
        let of = man(&mut world, (3, 3), 0);
        let arm = part(&mut world, None, of);
        let right = part(&mut world, Some("Hand"), arm);
        let left = part(&mut world, Some("Hand"), of);
        let stick = thing(&mut world, 0, left, 2);
        let mut cast = cast(&world);
        let holds = |cast: &mut Cast, world: &World| {
            cast.read(world, |_| true);
            let stance = cast.stance(world, "man", of.slot, Gait::Stands);
            let is = |hand: &str| {
                stance
                    .holds
                    .get(hand)
                    .map(|it| matches!(it, Thing::Shape(..)))
            };
            (is("right"), is("left"))
        };
        assert_eq!(holds(&mut cast, &world), (Some(true), None));
        // And before what is no tool.
        thing(&mut world, 3, right, 2);
        assert_eq!(holds(&mut cast, &world), (Some(true), Some(false)));
        assert!(cast.hides(stick.slot));
    }

    #[test]
    fn one_on_its_way_to_bed_walks_there_and_a_young_one_is_drawn_as_such() {
        let mut world = world();
        let of = man(&mut world, (3, 3), 0);
        put(&mut world, "Rest", of, 0, 1);
        let mut cast = cast(&world);
        let clip = |cast: &Cast, gait| cast.stance(&world, "man", of.slot, gait).clip;
        // D-576: asleep already, it is still over its last tile.
        assert_eq!(clip(&cast, Gait::Goes), "walk");
        assert_eq!(clip(&cast, Gait::Strides), "sleep");
        // D-580.
        let man = "man".to_string();
        assert_eq!(cast.grown(&world, &man, of.slot), "man");
        let young = world.component_id("Rest").unwrap();
        cast.reads.get_mut("man").unwrap().young = Some((young, "guest".into()));
        assert_eq!(cast.grown(&world, &man, of.slot), "guest");
        assert_eq!(cast.grown(&world, &man, 900), "man", "it has none of it");
    }

    #[test]
    fn it_does_what_it_is_at_where_it_is_to_and_looks_at_it() {
        let mut world = world();
        let of = man(&mut world, (3, 3), 0);
        let other = man(&mut world, (3, 1), 1);
        let mut cast = cast(&world);
        let (here, east) = ((3.0, 3.0), (3.5, 3.0));
        let seen = |cast: &Cast| {
            let actor = &cast.actors[&of];
            (actor.stance.clip.clone(), actor.way)
        };
        // Not there yet, it stands, to the viewer.
        tick(&mut cast, &mut world, of, here, here);
        assert_eq!(seen(&cast), ("stand".into(), 0));
        // It walks east, turning a step a tick, and is in its stride a while.
        tick(&mut cast, &mut world, of, here, east);
        assert_eq!(seen(&cast), ("walk".into(), 1));
        tick(&mut cast, &mut world, of, here, east);
        assert_eq!(seen(&cast), ("walk".into(), 2));
        assert!((cast.actors[&of].walked.0 - 16.0).abs() < 1e-3);
        tick(&mut cast, &mut world, of, east, east);
        assert_eq!(seen(&cast), ("walk".into(), 2));
        // There, it digs at once, turned to the tile it works, to its south.
        put(&mut world, "Mind", of, 1, 1);
        put(&mut world, "Mind", of, 2, 3);
        put(&mut world, "Mind", of, 3, 4);
        tick(&mut cast, &mut world, of, east, east);
        assert_eq!(seen(&cast), ("dig".into(), 1));
        // Seen again in the same tick, it is as it was.
        cast.enter(&world, vec![stage(of, east, east)], Vec::new());
        assert_eq!(seen(&cast), ("dig".into(), 1));
        // Whom it minds before that: the other, to its north.
        put(&mut world, "Mind", of, 4, other.to_words()[0]);
        put(&mut world, "Mind", of, 5, other.to_words()[1]);
        for _ in 0..4 {
            tick(&mut cast, &mut world, of, east, east);
        }
        assert_eq!(seen(&cast).1, 4);
        // Working its own tile, it looks as it did, and then to the viewer.
        put(&mut world, "Mind", of, 4, u32::MAX);
        put(&mut world, "Mind", of, 3, 3);
        tick(&mut cast, &mut world, of, east, east);
        assert_eq!(seen(&cast).1, 4);
        for _ in 0..20 {
            tick(&mut cast, &mut world, of, east, east);
        }
        assert_eq!(seen(&cast), ("dig".into(), 0));
        // At a bench, its back to the viewer, whatever it minds; and it does
        // not hop there with each thing it takes up (D-571).
        put(&mut world, "Mind", of, 0, 3);
        for _ in 0..5 {
            tick(&mut cast, &mut world, of, east, east);
        }
        assert_eq!(seen(&cast), ("craft".into(), 4));
        let hops = |cast: &mut Cast| {
            let actor = cast.actors.get_mut(&of).unwrap();
            actor.stage.hop = (0.2, 0.4);
            cast.sprites(1.0)[0].hop
        };
        assert_eq!(hops(&mut cast), (0.0, 0.0));
        put(&mut world, "Mind", of, 0, 0);
        for _ in 0..25 {
            tick(&mut cast, &mut world, of, east, east);
        }
        // Standing idle, the same.
        put(&mut world, "Mind", of, 1, 0);
        tick(&mut cast, &mut world, of, here, east);
        for _ in 0..5 {
            tick(&mut cast, &mut world, of, east, east);
        }
        assert_eq!(seen(&cast), ("stand".into(), 1));
        assert_eq!(hops(&mut cast), (0.2, 0.4));
        // Asleep it lies across, its eyes shut.
        put(&mut world, "Rest", of, 0, 1);
        tick(&mut cast, &mut world, of, east, east);
        assert_eq!(seen(&cast), ("sleep".into(), 2));
        assert_eq!(cast.actors[&of].stance.looks["eyes"], "shut");
        // Facing the other way, its head is to the other side.
        cast.actors.clear();
        tick(&mut cast, &mut world, of, east, east);
        assert_eq!(seen(&cast).1, 6);
        let parts = [
            ("Dead", Vec::new()),
            ("Mind", vec![0, 1, 0, 0, u32::MAX, 0]),
        ];
        let parts = parts.map(|(name, words)| (id(&world, name), words));
        let dead = world.spawn(parts.into()).unwrap();
        assert_eq!(
            cast.stance(&world, "man", dead.slot, Gait::Strides).clip,
            "dead"
        );
    }

    #[test]
    fn those_nearer_stand_before_those_behind_and_over_those_that_lie() {
        let mut world = world();
        let near = man(&mut world, (3, 5), 1);
        let far = man(&mut world, (3, 4), 1);
        let asleep = man(&mut world, (3, 6), 1);
        put(&mut world, "Rest", asleep, 0, 1);
        let mut scene = scene(&world);
        scene.update(&world);
        scene.pose(1.0);
        let rows = |scene: &Scene| -> Vec<f32> {
            let sprites = scene.sprites().iter().flatten();
            sprites.map(|it| it.to.1 - CORNER.1).collect()
        };
        assert_eq!(rows(&scene), [6.0, 4.0, 5.0]);
        // Two alike share a picture; asked again, there are no more.
        assert_eq!((scene.fresh().len(), scene.pictured().len()), (2, 2));
        scene.pose(0.5);
        assert_eq!((rows(&scene).len(), scene.fresh().len()), (3, 0));
        let sprite = scene.sprites().iter().flatten().next().unwrap();
        assert!(sprite.tile & FIGURE != 0 && sprite.bob(0.3) == 0.0);
        // Passing each other, who is before whom changes.
        put(&mut world, "Position", far, 1, 6);
        put(&mut world, "Position", near, 1, 4);
        world.set_tick(1);
        scene.update(&world);
        scene.pose(0.0);
        assert_eq!(
            scene
                .sprites()
                .iter()
                .flatten()
                .map(|it| it.from.1 - CORNER.1)
                .collect::<Vec<_>>(),
            [6.0, 4.0, 5.0]
        );
        scene.pose(1.0);
        assert_eq!(rows(&scene), [6.0, 4.0, 6.0]);
    }

    #[test]
    fn those_who_fight_go_for_each_other_and_what_is_thrown_flies() {
        // D-584.
        let mut world = world();
        let one = man(&mut world, (3, 5), 0);
        let other = man(&mut world, (4, 5), 0);
        let hand = part(&mut world, Some("Hand"), one);
        let stick = thing(&mut world, 0, hand, 2);
        // What each is at: the one a move, the other on its guard.
        let fights = |world: &mut World, of: Entity, foe: Entity, act: [u32; 4], what: Entity| {
            let ([foe, its], [what, own]) = (foe.to_words(), what.to_words());
            let [act, since, lands, until] = act;
            let words = [0, foe, its, act, since, lands, until, what, own];
            for (at, word) in words.into_iter().enumerate() {
                put(world, "Fighter", of, at, word);
            }
        };
        let id = id(&world, "Fighter");
        for of in [one, other] {
            let value = vec![0; 9];
            let command = Command::Insert {
                entity: of,
                component: id,
                value,
            };
            world.apply(vec![command]);
        }
        fights(&mut world, one, other, [1, 10, 14, 20], Entity::NONE);
        fights(&mut world, other, one, [0; 4], Entity::NONE);
        let mut cast = cast(&world);
        let stages = || {
            let at = |of, x| stage(of, (x, 5.0), (x, 5.0));
            vec![at(one, 3.0), at(other, 4.0)]
        };
        let mut see = |world: &mut World, tick: u64, blend: f32| -> Vec<(u16, f32, f32)> {
            world.set_tick(tick);
            cast.read(world, |_| true);
            cast.enter(world, stages(), Vec::new());
            let clips = [&cast.actors[&one], &cast.actors[&other]];
            let clips = clips.map(|it| it.stance.clip.clone());
            // The one's blow is drawn; the other, whose kind has no guard of
            // its own, strikes as it does, or stands.
            assert_eq!(clips[1], "stand");
            assert!(["punch", "stand"].contains(&clips[0].as_str()), "{clips:?}");
            // Each to the other; over, they turn to the viewer.
            let ways = (cast.actors[&one].way, cast.actors[&other].way);
            assert_eq!(ways, if tick < 60 { (2, 6) } else { (1, 7) });
            assert_eq!(cast.hides(stick.slot), tick < 60);
            let sprites = cast.sprites(blend).into_iter();
            sprites
                .map(|it| (it.tile, it.to.0 - it.offset.0, it.to.1 - it.offset.1))
                .collect()
        };
        // As it lands it is out the farthest, and then back.
        let far = |all: &[(u16, f32, f32)]| {
            let own = all.iter().map(|it| it.1).filter(|x| *x < 3.9);
            own.fold(0.0, f32::max)
        };
        assert!(far(&see(&mut world, 11, 0.0)) < 3.01);
        assert!((far(&see(&mut world, 15, 0.0)) - 3.4).abs() < 1e-3);
        assert!(far(&see(&mut world, 21, 0.0)) < 3.01);
        // Out of the way, it goes aside.
        fights(&mut world, one, other, [3, 30, 32, 40], Entity::NONE);
        let aside = see(&mut world, 33, 0.0);
        assert!(aside.iter().any(|it| (it.2 - 5.0).abs() > 0.4), "{aside:?}");
        // It lets fly what it holds: from it to the other, in an arc.
        fights(&mut world, one, other, [2, 50, 52, 56], stick);
        assert_eq!(see(&mut world, 52, 0.0).len(), 2);
        let sprites = see(&mut world, 55, 0.0);
        let flown = sprites.iter().find(|it| it.0 == 7).unwrap();
        assert!((flown.1 - 3.5).abs() < 1e-3 && flown.2 < 4.4, "{flown:?}");
        // Over, they stand, and the thing is where it lies.
        for of in [one, other] {
            put(&mut world, "Fighter", of, 0, 57);
        }
        put(&mut world, "Attached", stick, 2, 0);
        assert_eq!(see(&mut world, 60, 0.0).len(), 2);
    }

    #[test]
    fn one_does_a_thing_now_this_way_and_now_that() {
        // D-614: its own way the most often, and none at once with another.
        let world = world();
        let mut cast = cast(&world);
        let of = |cast: &Cast, clip: &str, slot: u32| {
            let stance = crate::figure::tests::man(clip);
            cast.another(&stance, slot)
        };
        let mut ways = Vec::new();
        for turn in 0..200 {
            cast.tick = turn * WAYS;
            ways.push((of(&cast, "eat", 1), of(&cast, "eat", 2)));
            assert_eq!(of(&cast, "dig", 1), "");
        }
        let other = ways.iter().filter(|it| it.0 == "~1").count();
        assert!((30..100).contains(&other), "{other}");
        assert!(ways.iter().any(|it| it.0 != it.1));
    }

    #[test]
    fn one_goes_about_as_it_will_and_bears_what_it_has_before_it() {
        // D-604: the game's own dwarf, by what its figure names.
        let text = include_str!("../../../../games/colony/data/figures.ron");
        let file: crate::figure::Figures = ron::from_str(text).unwrap();
        for of in ["dwarf", "child"] {
            let figure = &file.figures[of];
            let (_, _, ways) = figure.gaits.as_ref().unwrap();
            assert_eq!(ways[3..], ["sit", "nurse"]);
            for clip in ways[..3].iter().map(String::as_str).chain(["stand"]) {
                let clips: Vec<String> = ["", "-held", "-both", "-load"]
                    .map(|bears| format!("{clip}{bears}"))
                    .into();
                assert!(
                    clips.iter().all(|it| figure.clips.contains_key(it)),
                    "{clips:?}"
                );
            }
        }
    }

    #[test]
    fn one_by_a_fight_looks_at_it_and_does_as_it_will_about_it() {
        // D-600.
        let mut world = world();
        let one = man(&mut world, (3, 5), 0);
        let other = man(&mut world, (4, 5), 0);
        let [foe, its] = other.to_words();
        let mut cast = cast(&world);
        for (tick, does, clip) in [(1, 0, "stand"), (2, 1, "punch")] {
            let command = Command::Insert {
                entity: one,
                component: id(&world, "Watch"),
                value: vec![foe, its, does],
            };
            world.apply(vec![command]);
            world.set_tick(tick);
            cast.read(&world, |_| true);
            let stages = vec![stage(one, (3.0, 5.0), (3.0, 5.0))];
            cast.enter(&world, stages, Vec::new());
            let actor = &cast.actors[&one];
            assert_eq!((actor.stance.clip.as_str(), actor.way), (clip, 2));
        }
    }

    #[test]
    fn those_asked_for_close_up_are_drawn_once_and_kept() {
        // D-589.
        let mut world = world();
        let [one, other] = [3, 5].map(|x| man(&mut world, (x, 5), 0));
        let scene = scene(&world);
        // The tries till it is there.
        let close = |of: Entity, strikes: bool| {
            let all = (0..8).map(|_| scene.large(&world, (of.slot, strikes), 1));
            all.enumerate().find_map(|(at, large)| Some((at, large?)))
        };
        let (tries, still) = close(one, false).unwrap();
        assert!(tries == 1 && still.cells.len() > 1, "{tries}");
        // Again it is there at once; and one that looks alike is of its cells.
        assert_eq!(close(one, false).unwrap(), (0, still.clone()));
        assert_eq!(close(other, false).unwrap().1.cells, still.cells);
        let (_, strikes) = close(one, true).unwrap();
        assert_ne!(strikes.cells, still.cells);
        // Drawn anew for a screen that has lost them, they are the same.
        let pictured = scene.pictured();
        let fresh = scene.fresh();
        let of = |all: &[(u16, Vec<u8>)], cell: u16| {
            let found = all.iter().find(|it| it.0 | FIGURE == cell);
            found.map(|it| it.1.clone())
        };
        for (cell, _) in &still.cells {
            assert!(of(&fresh, *cell).is_some());
            assert_eq!(of(&pictured, *cell), of(&fresh, *cell));
        }
        // Let go of, they are asked for anew; and what is no creature is none.
        scene.let_go();
        assert_eq!(close(one, false).unwrap().0, 1);
        assert_eq!(scene.large(&world, (9999, false), 1), None);
    }

    #[test]
    fn how_it_feels_shows_by_how_much_it_does() {
        // D-590.
        let mut world = world();
        let of = man(&mut world, (3, 5), 0);
        let cast = cast(&world);
        for (level, mood) in [(600_i32, "glad"), (0, "calm"), (-200, "worried")] {
            put(&mut world, "Mood", of, 0, level.cast_unsigned());
            let stance = cast.stance(&world, "man", of.slot, Gait::Stands);
            assert_eq!(stance.looks["mood"], mood);
        }
        // One like it that says nothing of it shows none.
        let guest = cast.stance(&world, "guest", of.slot, Gait::Stands);
        assert!(!guest.looks.contains_key("mood"));
    }

    #[test]
    fn a_wound_shows_and_a_graze_does_not() {
        // D-562.
        let mut world = world();
        let of = man(&mut world, (3, 5), 0);
        let mut cast = cast(&world);
        for (kind, shows) in [(1, false), (3, true)] {
            let [slot, generation] = of.to_words();
            let hurt = [
                ("Attached", vec![slot, generation, 1]),
                ("Wound", vec![kind]),
            ];
            let hurt = hurt.map(|(name, words)| (id(&world, name), words));
            world.spawn(hurt.into()).unwrap();
            tick(&mut cast, &mut world, of, (3.0, 5.0), (3.0, 5.0));
            assert_eq!(cast.actors[&of].stance.looks.contains_key("gore"), shows);
        }
    }

    #[test]
    fn furniture_is_before_one_on_its_tile_and_behind_one_that_stepped_out() {
        let mut world = world();
        let of = man(&mut world, (3, 5), 1);
        for x in [3, 9] {
            let bench = [("Position", vec![x, 5, 0]), ("Hand", Vec::new())];
            let bench = bench.map(|(name, words)| (id(&world, name), words));
            world.spawn(bench.into()).unwrap();
        }
        let mut scene = scene(&world);
        let order = |scene: &mut Scene, world: &World| -> Vec<f32> {
            scene.update(world);
            scene.pose(1.0);
            let sprites = scene.sprites().iter().flatten();
            sprites.map(|it| it.to.1 - CORNER.1).collect()
        };
        // The bench by it is drawn over it, and the one far off not anew.
        assert_eq!(order(&mut scene, &world), [5.0, 5.0]);
        let face = scene.face(&world, of.slot).unwrap();
        let tiles: Vec<u16> = scene.sprites().iter().flatten().map(|it| it.tile).collect();
        assert_eq!((tiles[0], tiles[1], face), (FIGURE, FIGURE | 1, FIGURE | 2));
        // A tile off to the south, it is before it, and the bench not drawn.
        put(&mut world, "Position", of, 1, 6);
        world.set_tick(1);
        assert_eq!(order(&mut scene, &world), [6.0]);
        scene.pose(0.5);
        let rows: Vec<f32> = scene
            .sprites()
            .iter()
            .flatten()
            .map(|it| it.to.1 - CORNER.1)
            .collect();
        assert_eq!(rows, [5.0, 6.0]);
    }

    #[test]
    fn one_in_a_bed_is_drawn_as_the_bed_has_it_and_a_thing_in_hand_with_who_has_it() {
        let mut world = world();
        let of = man(&mut world, (3, 5), 1);
        let hand = part(&mut world, Some("Hand"), of);
        let stick = thing(&mut world, 0, hand, 2);
        let mut scene = scene(&world);
        let tiles = tileset();
        let there = |scene: &Scene, name: &str| {
            let key = crate::key(tiles.index(name).unwrap());
            scene.layers().iter().flatten().any(|it| *it == key)
        };
        scene.update(&world);
        // Not lying on the floor, though its place is still known.
        assert!(!there(&scene, "wire-on"));
        assert_eq!(scene.drawn_at(stick, 1.0), Some((5.0, 5.0)));
        assert!(scene.face(&world, of.slot).unwrap() & FIGURE != 0);
        let bed = [("Position", vec![3, 5, 0]), ("Bed", Vec::new())];
        let bed = bed.map(|(name, words)| (id(&world, name), words));
        world.spawn(bed.into()).unwrap();
        world.set_tick(1);
        scene.update(&world);
        scene.pose(1.0);
        assert!(there(&scene, "nand-on"));
        assert_eq!(scene.sprites().iter().flatten().count(), 0);
    }

    #[test]
    fn many_new_pictures_wait_a_frame() {
        let mut world = world();
        let all: Vec<Entity> = (0..8).map(|at| man(&mut world, (at, 5), 1)).collect();
        let mut cast = cast(&world);
        // Each off its own way.
        let enter = |cast: &mut Cast, world: &mut World| {
            world.set_tick(world.tick() + 1);
            cast.read(world, |_| true);
            let own = |(way, of): (u8, &Entity)| {
                let (east, south) = super::super::sheet::faces(way);
                stage(*of, (5.0, 5.0), (5.0 + east / 32.0, 5.0 + south / 32.0))
            };
            cast.enter(world, (0..).zip(&all).map(own).collect(), Vec::new());
        };
        let drawn = |cast: &mut Cast| (cast.sprites(1.0).len(), cast.fresh().len());
        // All that were not seen before at once.
        enter(&mut cast, &mut world);
        assert_eq!(drawn(&mut cast), (8, 8));
        // In another coat, each is new: some as they were, a frame longer.
        for of in &all {
            put(&mut world, "Name", *of, 0, 1);
        }
        enter(&mut cast, &mut world);
        let each = [(); 9].map(|()| drawn(&mut cast));
        assert_eq!((each[0], each[7], each[8]), ((8, NEW), (8, NEW), (8, 0)));
    }

    #[test]
    fn those_that_walk_keep_walking_while_their_pictures_are_drawn() {
        // D-671: many at once in another coat, and there is time for one a frame.
        let mut world = world();
        let all: Vec<Entity> = (0..20).map(|at| man(&mut world, (at, 5), 1)).collect();
        let mut cast = cast(&world);
        let enter = |cast: &mut Cast, world: &mut World, stands: usize| {
            world.set_tick(world.tick() + 1);
            cast.read(world, |_| true);
            let own = |(nth, of): (usize, &Entity)| {
                let (east, south) = faces(nth as u8);
                let by = if nth < stands { 0.0 } else { 0.1 };
                stage(*of, (5.0, 5.0), (5.0 + east * by, 5.0 + south * by))
            };
            let stages = all.iter().enumerate().map(own).collect();
            cast.enter(world, stages, Vec::new());
        };
        // Whether all who walk were drawn in the step they are in, and how many in
        // the coat they have on.
        let seen = |cast: &mut Cast, stands: usize| {
            assert_eq!(cast.sprites(1.0).len(), all.len());
            let own = all[stands..].iter().map(|of| &cast.actors[of]);
            let own = own.map(|actor| {
                let shown = actor.shown.as_ref();
                let step = |of: &Of| matches!(of, Of::Pose(_, frame, _) if *frame == actor.frame);
                let coat = |of: &Of| matches!(of, Of::Pose(it, ..) if *it == actor.stance);
                (shown.is_some_and(step), shown.is_some_and(coat))
            });
            let own: Vec<(bool, bool)> = own.collect();
            (
                own.iter().all(|it| it.0),
                own.iter().filter(|it| it.1).count(),
            )
        };
        // So many walk in every other frame, and all of those are drawn ahead.
        for _ in 0..60 {
            enter(&mut cast, &mut world, 0);
            seen(&mut cast, 0);
            assert!(cast.actors.values().all(|it| it.frame % 2 == 0));
        }
        assert_eq!(cast.cells.borrow().drawn(), 0, "all there");
        for of in &all {
            put(&mut world, "Name", *of, 0, 1);
        }
        enter(&mut cast, &mut world, 0);
        let coats: Vec<usize> = (0..12)
            .map(|_| {
                let (steps, coats) = seen(&mut cast, 0);
                assert!(steps, "none is still");
                coats
            })
            .collect();
        assert!(coats[0] < 5 && coats.is_sorted(), "{coats:?}");
        assert_eq!(coats[11], all.len());
        // One that stands waits behind those whose step there is no picture of: with
        // a stick in its hand now, none is as it was.
        let hands: Vec<Entity> = all
            .iter()
            .map(|of| part(&mut world, Some("Hand"), *of))
            .collect();
        for _ in 0..30 {
            enter(&mut cast, &mut world, 1);
            seen(&mut cast, 1);
        }
        hands.iter().for_each(|hand| {
            thing(&mut world, 0, *hand, 2);
        });
        enter(&mut cast, &mut world, 1);
        for _ in 0..7 {
            seen(&mut cast, 1);
            assert!(cast.actors[&all[0]].waits > 0);
        }
        (0..8).for_each(|_| {
            seen(&mut cast, 1);
        });
        assert_eq!(seen(&mut cast, 1), (true, all.len() - 1));
        assert_eq!(cast.actors[&all[0]].waits, 0);
    }

    #[test]
    fn one_goes_straight_over_open_ground_and_stands_close_to_its_rock() {
        // D-670, D-672: by tiles that slant, and then at the rock south of it.
        let strolls = r#"strolls: Some((
            way: "Way", to: ("x", "y", "z"), set: "set", ground: ["Ground"], stands: ["Bed"],
        )),
        wounds"#;
        let file = FILE.replacen("wounds", strolls, 1);
        let rules = RULES.replace(r#"position: "Position","#, r#"position: "Place","#);
        let hangs = r#"inspect: Some((links: (component: "Attached", to: "to", how: "how", part: 1,
            held: 2, inside: 3, worn: 4), select: [], names: [], sections: [])), tiles: ["#;
        let rules = rules.replacen("tiles: [", hangs, 1);
        let rules = parse_appearance(&rules).unwrap();
        let mut schemas = world().schemas().to_vec();
        schemas.push(schema("Place", &["x", "y", "z", "dx", "dy"]));
        schemas.push(schema("Way", &["x", "y", "z", "set"]));
        let rows: Vec<String> = (0..16).map(|row| format!("row{row}")).collect();
        let mut fields = vec!["cx", "cy", "z"];
        fields.extend(rows.iter().map(String::as_str));
        schemas.push(schema("Ground", &fields));
        let mut world = World::new(schemas, 0).unwrap();
        let of = man(&mut world, (3, 3), 0);
        let insert = |world: &mut World, entity: Entity, name: &str, value: Vec<u32>| {
            let component = id(world, name);
            world.apply(vec![Command::Insert {
                entity,
                component,
                value,
            }]);
        };
        // Rock on the eighth row, and a bed on its own far from there.
        let mut rock = vec![0; 19];
        rock[3 + 8] = 0xffff;
        world.spawn(vec![(id(&world, "Ground"), rock)]).unwrap();
        let bed = vec![
            (id(&world, "Place"), vec![15, 2, 0, 0, 0]),
            (id(&world, "Bed"), Vec::new()),
        ];
        world.spawn(bed).unwrap();
        let hand = part(&mut world, Some("Hand"), of);
        let stick = thing(&mut world, 0, hand, 2);
        insert(&mut world, of, "Place", vec![3, 3, 0, 0, 0]);
        insert(&mut world, stick, "Place", vec![3, 3, 0, 0, 0]);
        let scene = |world: &World, file: &str| {
            let blank = crate::Image {
                width: 0,
                height: 0,
                rgba: Vec::new(),
            };
            let book = Book::new(parse_figures(file).unwrap(), &tileset(), &blank, |tone| {
                tone
            });
            let scene = Scene::new(world, &rules, &tileset()).unwrap();
            scene.figured(world, &rules, &tileset(), Rc::new(book.unwrap()))
        };
        // A name nothing has is refused.
        for (was, is) in [
            (r#"way: "Way""#, r#"way: "Path""#),
            (r#"["Bed"]"#, r#"["Cot"]"#),
        ] {
            assert!(file.contains(was) && scene(&world, &file.replace(was, is)).is_err());
        }
        let mut scene = scene(&world, &file).unwrap();
        scene.update(&world);
        let tiles: [(i32, i32); 9] = [
            (3, 3),
            (4, 3),
            (5, 4),
            (6, 4),
            (7, 5),
            (8, 5),
            (9, 6),
            (10, 6),
            (11, 7),
        ];
        insert(&mut world, of, "Way", vec![11, 7, 0, 1]);
        let mut off = 0.0_f32;
        for pair in tiles.windows(2) {
            for left in (0..5_i32).rev() {
                let back = |from: i32, to: i32| ((from - to) * 65536 * left / 5).cast_unsigned();
                let [(x, y), (u, v)] = [pair[0], pair[1]];
                let place = vec![
                    u.cast_unsigned(),
                    v.cast_unsigned(),
                    0,
                    back(x, u),
                    back(y, v),
                ];
                insert(&mut world, of, "Place", place.clone());
                insert(&mut world, stick, "Place", place);
                world.set_tick(world.tick() + 1);
                scene.update(&world);
                let at = scene.drawn_at(of, 1.0).unwrap();
                assert_eq!(scene.drawn_at(stick, 1.0), Some(at), "what it holds too");
                let share = left as f32 / 5.0;
                let own = u as f32 + (x - u) as f32 * share;
                off = off.max((at.0 - own).abs());
            }
            // Out of the first tile, on the line.
            let at = scene.drawn_at(of, 1.0).unwrap();
            assert!((at.1 - 3.0 - (at.0 - 3.0) / 2.0).abs() < 0.1, "{at:?}");
        }
        assert!(off > 0.1, "off its tiles: {off}");
        // At its rock, a little a tick, and not as if it walked there.
        insert(&mut world, of, "Mind", vec![0, 1, 11, 8, u32::MAX, 0]);
        let mut rows = Vec::new();
        for _ in 0..12 {
            world.set_tick(world.tick() + 1);
            scene.update(&world);
            rows.push(scene.drawn_at(of, 1.0).unwrap().1);
        }
        assert!(rows.is_sorted() && rows[3] < 7.25, "{rows:?}");
        assert_eq!(rows[11], 7.25);
    }

    #[test]
    fn a_scene_without_figures_poses_none_and_one_with_a_wrong_name_is_refused() {
        let mut world = world();
        let of = man(&mut world, (3, 5), 1);
        let mut plain = Scene::new(&world, &appearance(), &tileset()).unwrap();
        plain.update(&world);
        plain.pose(1.0);
        assert!(plain.fresh().is_empty() && plain.pictured().is_empty());
        assert!(plain.face(&world, of.slot).unwrap() & FIGURE == 0);
        let figured = |rules: &str, file: &str| {
            let appearance = parse_appearance(rules).unwrap();
            let blank = crate::Image {
                width: 0,
                height: 0,
                rgba: Vec::new(),
            };
            let file = parse_figures(file).unwrap();
            let book = Book::new(file, &tileset(), &blank, |tone| tone).unwrap();
            let scene = Scene::new(&world, &appearance, &tileset()).unwrap();
            let scene = scene.figured(&world, &appearance, &tileset(), Rc::new(book));
            scene.map(|_| ()).unwrap_err()
        };
        let none = SceneError::UnknownTile("woman".into());
        assert_eq!(figured(&RULES.replace("guest", "woman"), FILE), none);
        let lacks = |from: &str, to: &str| figured(RULES, &FILE.replacen(from, to, 1));
        let component = |name: &str| SceneError::UnknownComponent(name.into());
        assert_eq!(lacks("\"Hand\"", "\"Paw\""), component("Paw"));
        assert_eq!(lacks("\"Dead\"", "\"Gone\""), component("Gone"));
        assert_eq!(lacks("\"Rest\"", "\"Bunk\""), component("Bunk"));
    }
}

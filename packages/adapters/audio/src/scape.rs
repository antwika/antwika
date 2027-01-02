//! A world, heard: what its cues find changed since the last look, and
//! where.

use crate::flood::{Flood, Heard, Spread};
use crate::mixer::{Mixer, Place, Room, Tap};
use crate::probe::{Probe, RANGE, probe};
use crate::slots::{Bank, Cue, On, Where};
use crate::space::{Column, Space, Spot, spot};
use antwika_domain::world::World;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

/// A tile's side, in metres, and how fast sound goes, in metres a second.
const TILE: f32 = 1.5;
const SPEED: f32 = 343.0;
/// How far off a sound is half as loud, in tiles.
const NEAR: f32 = 4.0;
/// How far from the middle of the screen the ear looks for an open tile.
const SNAP: i32 = 6;
/// The most lasting sounds heard at once, beside the beds, and of one
/// slot, the nearest: a hall of torches leaves room for who snores in
/// it. And the most falls of rock from one look.
const HELD: usize = 16;
const ALIKE: usize = 3;
const FALLS: usize = 6;
/// The levels down at which the depth is all there.
const DEPTH: f32 = 20.0;
/// More ticks than these between two looks, or fewer than none, and what
/// changed is not sounded: the world was loaded, or played on unheard.
const LEAP: u64 = 40;
/// The keys of the beds, from the top; a cue's lasting sounds have its
/// number above its entity's slot.
const BEDS: u64 = u64::MAX - (1 << 16);
/// The ticks a field that rose is taken to be rising still.
const RUN: u64 = 20;
/// How many ticks apart the ground is looked at (D-718): what falls is heard as
/// soon as makes no difference.
const GROUND: u64 = 3;
/// The ticks a lasting sound goes on after what sounds it is so no more:
/// one that drinks sip by sip is heard drinking, not starting over.
const LINGER: u64 = 12;

/// Where the player listens from: the middle of the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Listener {
    /// The tile at the middle of the screen, and the level shown.
    pub at: (f32, f32),
    pub level: i32,
    /// Pixels a tile: the farther out, the farther above the ground.
    pub zoom: f32,
}

/// What a look heard, to tell of.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Told {
    /// The tile listened from.
    pub ear: Spot,
    /// The tiles sound can come from.
    pub reached: usize,
    /// The room there.
    pub room: Probe,
    /// The short sounds played, and those too far off to hear.
    pub played: u32,
    pub unheard: u32,
    /// The lasting sounds heard, beside the beds.
    pub held: usize,
}

/// An entity as a cue last saw it: its field, where it was, and the tick
/// it last sounded.
#[derive(Clone, Copy, Debug)]
struct Seen {
    value: u32,
    at: Option<Spot>,
    fired: Option<u64>,
}

/// A world's sound.
pub struct Soundscape {
    mixer: Arc<Mutex<Mixer>>,
    bank: Arc<Bank>,
    spread: Spread,
    space: Space,
    flood: Option<Flood>,
    probes: HashMap<Spot, Probe>,
    /// The tick last looked at, and each cue's entities as they were.
    tick: Option<u64>,
    /// The tick the ground was last looked at.
    ground: Option<u64>,
    seen: Vec<HashMap<u32, Seen>>,
    /// How often each slot was heard, and was too far off.
    counts: Vec<(u64, u64)>,
    /// The keys of the lasting sounds heard at the last look.
    holding: HashSet<u64>,
    /// The lasting sounds that were so of late: each key's slot, where it
    /// is, and the tick it was last so.
    lasted: HashMap<u64, (usize, Option<Spot>, u64)>,
}

/// How much of a room is closed, and how much of a cavern it is.
fn closed(room: &Probe) -> f32 {
    1.0 - room.open
}

fn vast(room: &Probe) -> f32 {
    ((room.free - 2.0) / 10.0).clamp(0.0, 1.0)
}

/// How a sound that comes as `heard`, from the room `there` to the room
/// `here`, the listener `above` the ground, is placed.
fn placed(heard: &Heard, there: &Probe, here: &Probe, above: f32, reach: f32) -> Place {
    let far = heard.far.hypot(above);
    let gain = NEAR / (NEAR + far) * (1.0 - heard.far / reach).clamp(0.0, 1.0);
    // Rock takes most of the highs, a door some, each corner turned a
    // little, and the air the rest.
    let detour = (heard.far / heard.straight.max(1.0)).max(1.0);
    let cutoff =
        16_000.0 * 0.12f32.powi(i32::from(heard.thick)) * 0.55f32.powi(i32::from(heard.doors))
            / detour.powf(1.5)
            / (1.0 + far / 40.0);
    let (dx, dy, dz) = heard.from;
    let wide = (dx * dx + dy * dy + dz * dz + above * above * 0.25).sqrt();
    // The farther, the more of it is the rooms' and the less its own.
    let wet = (0.15 + 0.6 * heard.far / reach) * (closed(there) + closed(here)) * 0.5;
    let large = (vast(there) + vast(here)) * 0.5;
    Place {
        gain,
        pan: if wide > 0.0 { dx / wide } else { 0.0 },
        cutoff: cutoff.max(180.0),
        small: wet * (1.0 - large),
        large: wet * large,
    }
}

/// A sound heard as it is, wherever the listener is.
fn flat(gain: f32) -> Place {
    Place {
        gain,
        pan: 0.0,
        cutoff: 16_000.0,
        small: 0.0,
        large: 0.0,
    }
}

/// The room the listener is in, from its probe.
fn room(here: &Probe) -> Room {
    let sides = [1.0, 0.0, -1.0, 0.0];
    let mut taps = [Tap::default(); 4];
    for ((tap, &wall), pan) in taps.iter_mut().zip(&here.axes).zip(sides) {
        if wall < RANGE {
            *tap = Tap {
                late: 2.0 * wall * TILE / SPEED,
                gain: 0.5 / (1.0 + wall * 0.5) * closed(here),
                pan,
            };
        }
    }
    Room {
        small: (0.25 + 0.06 * here.free).min(0.9),
        large: (0.7 + 0.2 * here.free).min(4.0),
        taps,
    }
}

/// How many times a thing is looked for on what it is attached to: a
/// hand on an arm on a body.
const WITHIN: usize = 4;

/// A world as the cues read it.
struct Reader<'a> {
    world: &'a World,
    /// What has a place of its own: walkers, things on tiles, things
    /// lying loose.
    places: Vec<Column<'a>>,
    /// The tiles where something of a component stands, for the cues
    /// that ask what is stepped onto.
    onto: HashMap<&'a str, HashSet<Spot>>,
}

impl<'a> Reader<'a> {
    fn of(world: &'a World, cues: &'a [Cue]) -> Self {
        let places = ["Walker", "Tile", "Position"];
        let places: Vec<Column<'a>> = places
            .iter()
            .filter_map(|name| Column::of(world, name))
            .collect();
        let mut reader = Self {
            world,
            places,
            onto: HashMap::new(),
        };
        for name in cues.iter().filter_map(|cue| cue.onto.as_deref()) {
            let column = Column::of(world, name);
            let slots = column.iter().flat_map(|column| column.set.slots());
            let stood = slots.filter_map(|&slot| reader.place(slot)).collect();
            reader.onto.insert(name, stood);
        }
        reader
    }

    /// A field of an entity's component.
    fn value(&self, slot: u32, component: &str, field: &str) -> Option<u32> {
        let column = Column::of(self.world, component)?;
        column.set.get(slot)?.get(column.word(field)?).copied()
    }

    fn has(&self, slot: u32, component: &str) -> bool {
        Column::of(self.world, component).is_some_and(|column| column.set.contains(slot))
    }

    /// Where an entity is: itself, or what it is attached to, a part to
    /// its body and a thing to the hand that holds it.
    fn place(&self, slot: u32) -> Option<Spot> {
        let mut slot = slot;
        for _ in 0..WITHIN {
            let own = self.places.iter().find_map(|column| spot(column, slot));
            if own.is_some() {
                return own;
            }
            slot = self.value(slot, "Attached", "to")?;
        }
        None
    }

    /// Whom `cue` is about, for the entity `slot` of its component:
    /// itself, or the entity a field of it names.
    fn about(&self, cue: &Cue, slot: u32) -> Option<u32> {
        match &cue.at {
            Some((component, field)) => self.value(slot, component, field),
            None => Some(slot),
        }
    }

    /// Where it is heard: where its own component has it, if that tells,
    /// else where whom it is about is.
    fn at(&self, cue: &Cue, own: Option<&Column<'_>>, slot: u32) -> Option<Spot> {
        match (own, &cue.at) {
            (Some(own), None) => spot(own, slot),
            _ => self.about(cue, slot).and_then(|about| self.place(about)),
        }
    }

    /// Whether every one of `fields` of the entity is one of its values.
    fn all(&self, slot: u32, fields: &[(String, String, Vec<u32>)]) -> bool {
        fields.iter().all(|(component, field, values)| {
            self.value(slot, component, field)
                .is_some_and(|value| values.contains(&value))
        })
    }

    /// The slot `cue` sounds for the entity, if it is one the cue is for.
    fn slot(&self, cue: &Cue, slot: u32) -> Option<String> {
        let about = self.about(cue, slot)?;
        let fits = self.all(slot, &cue.when)
            && self.all(about, &cue.only)
            && cue.with.iter().all(|component| self.has(about, component))
            && !cue
                .without
                .iter()
                .any(|component| self.has(about, component));
        let Some((component, field)) = cue.by.as_ref().filter(|_| fits) else {
            return fits.then(|| cue.slot.clone());
        };
        let value = self
            .value(slot, component, field)
            .or_else(|| self.value(about, component, field));
        let name = value.and_then(|value| cue.names.get(usize::try_from(value).ok()?));
        let name = name
            .or(cue.other.as_ref())
            .filter(|name| !name.is_empty())?;
        Some(cue.slot.replace("{}", name))
    }
}

/// Something to sound: the slot, and where, or everywhere.
type Sounded = (usize, Option<Spot>);

impl Soundscape {
    /// A soundscape of the slots and cues of `bank`, mixing at `rate`
    /// samples a second.
    #[must_use]
    pub fn new(rate: u32, bank: Bank) -> Self {
        Self {
            mixer: Arc::new(Mutex::new(Mixer::new(rate))),
            seen: vec![HashMap::new(); bank.cues.len()],
            counts: vec![(0, 0); bank.slots.len()],
            holding: HashSet::new(),
            lasted: HashMap::new(),
            bank: Arc::new(bank),
            spread: Spread::default(),
            space: Space::default(),
            flood: None,
            probes: HashMap::new(),
            tick: None,
            ground: None,
        }
    }

    /// Its mixer, for whatever plays it.
    #[must_use]
    pub fn mixer(&self) -> Arc<Mutex<Mixer>> {
        Arc::clone(&self.mixer)
    }

    /// Fills `out` from its mixer.
    pub fn render(&self, out: &mut [f32]) {
        let mut mixer = self.mixer.lock().unwrap_or_else(PoisonError::into_inner);
        mixer.render(out);
    }

    /// Lets what is to be heard next go by unheard.
    pub fn skip(&self) {
        let mut mixer = self.mixer.lock().unwrap_or_else(PoisonError::into_inner);
        mixer.skip();
    }

    /// Each slot by its name: how often it was heard, and how often it
    /// sounded too far off.
    #[must_use]
    pub fn counts(&self) -> Vec<(&str, u64, u64)> {
        let slots = self.bank.slots.iter().zip(&self.counts);
        slots
            .map(|(slot, &(heard, far))| (slot.name.as_str(), heard, far))
            .collect()
    }

    /// What one cue finds changed in `world`, its entities kept as they
    /// are now. `quiet` at the first look: nothing has changed yet.
    fn cued(&mut self, reader: &Reader<'_>, index: usize, tick: u64, quiet: bool) -> Vec<Sounded> {
        let bank = Arc::clone(&self.bank);
        let cue = &bank.cues[index];
        let (component, field) = cue.on.of();
        let column = Column::of(reader.world, component);
        let word = column
            .as_ref()
            .zip(field)
            .and_then(|(column, field)| column.word(field));
        let own = column.as_ref().filter(|column| column.word("x").is_some());
        let mut now = HashMap::with_capacity(self.seen[index].len());
        let mut sounded = Vec::new();
        for (slot, words) in column.iter().flat_map(Column::rows) {
            let value = word.and_then(|word| words.get(word)).copied().unwrap_or(0);
            let at = reader.at(cue, own, slot);
            let before = self.seen[index].get(&slot).copied();
            let was = before.map(|seen| seen.value);
            let onto =
                |name: &String| at.is_some_and(|at| reader.onto[name.as_str()].contains(&at));
            let sounds = match &cue.on {
                On::Moved(_) => {
                    before.is_some_and(|seen| seen.at.is_some() && seen.at != at)
                        && cue.onto.as_ref().is_none_or(onto)
                }
                On::Rose(..) => was.is_some_and(|was| value > was),
                On::Fell(..) => was.is_some_and(|was| value < was),
                On::Changed(..) => was.is_some_and(|was| value != was),
                On::Set(..) => was.unwrap_or(0) == 0 && value != 0,
                On::Cleared(..) => was.is_some_and(|was| was != 0) && value == 0,
                On::Came(_) => before.is_none(),
                _ => false,
            };
            // What rises is kept with the tick it last rose, and sounds
            // as long as that is not long ago.
            let risen = matches!(cue.on, On::Rising(..)) && was.is_some_and(|was| value > was);
            let mut fired = before.and_then(|seen| seen.fired);
            let rested =
                fired.is_none_or(|fired| tick.saturating_sub(fired) >= u64::from(cue.rest));
            let named = || reader.slot(cue, slot).and_then(|name| bank.slot(&name));
            if let Some(to) = (sounds && rested && !quiet).then(named).flatten() {
                fired = Some(tick);
                sounded.push((to, at.filter(|_| !cue.everywhere)));
            }
            if risen {
                fired = Some(tick);
            }
            now.insert(slot, Seen { value, at, fired });
        }
        if matches!(cue.on, On::Went(_)) && !quiet {
            // What is gone is asked nothing: it sounds its slot as it is,
            // or its other name's.
            let name = cue.slot.replace("{}", cue.other.as_deref().unwrap_or(""));
            let gone = self.seen[index]
                .iter()
                .filter(|(slot, _)| !now.contains_key(slot));
            let to = bank.slot(&name);
            sounded.extend(
                gone.filter_map(|(_, seen)| Some((to?, seen.at.filter(|_| !cue.everywhere)))),
            );
        }
        self.seen[index] = now;
        sounded
    }

    /// What sounded in `world` since the last look.
    fn sounded(&mut self, world: &World) -> Vec<Sounded> {
        let tick = world.tick();
        let apart = self.tick.map(|before| tick.checked_sub(before));
        let quiet = !apart.is_some_and(|apart| apart.is_some_and(|apart| apart <= LEAP));
        let mut sounded = Vec::new();
        // The ground is read all over for it: now and then, as it seldom changes.
        let since = self.ground.and_then(|last| tick.checked_sub(last));
        let looks = quiet || since.is_none_or(|since| since >= GROUND);
        if looks {
            self.ground = Some(tick);
        }
        let space = looks.then(|| Space::of(world));
        if let Some(space) = space.filter(|space| *space != self.space) {
            let fell: Vec<Spot> = self.space.dug(&space).into_iter().take(FALLS).collect();
            self.space = space;
            self.flood = None;
            self.probes.clear();
            let dug = |cue: &&Cue| cue.on == On::Dug && !quiet;
            let slots = self
                .bank
                .cues
                .iter()
                .filter(dug)
                .filter_map(|cue| self.bank.slot(&cue.slot));
            sounded.extend(slots.flat_map(|slot| fell.iter().map(move |&at| (slot, Some(at)))));
        }
        let bank = Arc::clone(&self.bank);
        let reader = Reader::of(world, &bank.cues);
        for (index, cue) in bank.cues.iter().enumerate() {
            // What lasts by rising is watched as what sounds once is.
            if !cue.on.lasts() || matches!(cue.on, On::Rising(..)) {
                sounded.extend(self.cued(&reader, index, tick, quiet));
            }
        }
        self.tick = Some(tick);
        sounded
    }

    /// The sounds of `world` that last, each with its key, its slot and
    /// where it is.
    fn lasting(&self, world: &World) -> Vec<(u64, usize, Option<Spot>)> {
        let reader = Reader::of(world, &self.bank.cues);
        let mut lasting = Vec::new();
        let cues = self.bank.cues.iter().enumerate();
        for (index, cue) in cues.filter(|(_, cue)| cue.on.lasts()) {
            let (component, field) = cue.on.of();
            let column = Column::of(world, component);
            let word = column
                .as_ref()
                .zip(field)
                .and_then(|(column, field)| column.word(field));
            let own = column.as_ref().filter(|column| column.word("x").is_some());
            // A field asked for that the component has not, is never set.
            let set = |words: &[u32]| match (field, word) {
                (None, _) => true,
                (Some(_), word) => word
                    .and_then(|word| words.get(word))
                    .is_some_and(|&value| value != 0),
            };
            let rising = |slot: u32| {
                let rose = self.seen[index].get(&slot).and_then(|seen| seen.fired);
                let ago = rose
                    .zip(self.tick)
                    .map(|(rose, now)| now.saturating_sub(rose));
                ago.is_some_and(|ago| ago <= RUN)
            };
            let goes = |slot: u32, words: &[u32]| match cue.on {
                On::Rising(..) => rising(slot),
                _ => set(words),
            };
            let rows = column.iter().flat_map(Column::rows);
            let rows = rows.filter(|&(slot, words)| goes(slot, words));
            for (slot, _) in rows {
                let to = reader
                    .slot(cue, slot)
                    .and_then(|name| self.bank.slot(&name));
                let at = reader.at(cue, own, slot).filter(|_| !cue.everywhere);
                let key = (index as u64) << 32 | u64::from(slot);
                lasting.extend(to.map(|to| (key, to, at)));
            }
        }
        lasting
    }

    fn probed(&mut self, at: Spot) -> Probe {
        let space = &self.space;
        *self.probes.entry(at).or_insert_with(|| probe(space, at))
    }

    /// Where a sound of the slot `slot` on `at` is heard, if it is; one
    /// with no place, everywhere.
    fn place(&mut self, slot: usize, at: Option<Spot>, above: f32) -> Option<Place> {
        let Some(at) = at else {
            return Some(flat(1.0));
        };
        let carries = self.bank.slots[slot].carries.max(0.01);
        let flood = self.flood.as_ref()?;
        let (mut heard, ear) = (flood.heard(at)?, flood.origin());
        heard.far /= carries;
        let (there, here) = (self.probed(at), self.probed(ear));
        let place = placed(&heard, &there, &here, above, self.spread.reach as f32);
        // Carried to nothing, it is not heard.
        (place.gain > 0.0).then_some(place)
    }

    /// Plays the slot `ui.NAME`, if there is one: the player's own
    /// doings, heard as they are. Says whether there is.
    pub fn ui(&mut self, name: &str) -> bool {
        let Some(slot) = self.bank.slot(&format!("ui.{name}")) else {
            return false;
        };
        self.play(slot, flat(1.0));
        true
    }

    /// Plays one of the slot's sounds, each in its turn.
    fn play(&mut self, slot: usize, place: Place) {
        let sounds = &self.bank.slots[slot].sounds;
        self.counts[slot].0 += 1;
        // A slot that is to be silent takes no voice.
        if sounds[0].gain <= 0.0 {
            return;
        }
        let turn = usize::try_from(self.counts[slot].0).unwrap_or(0) % sounds.len();
        let mut mixer = self.mixer.lock().unwrap_or_else(PoisonError::into_inner);
        mixer.play(&sounds[turn], place);
    }

    /// Looks at `world` and has the mixer play what `listener` hears of
    /// it. Once a frame; a world whose tick has not changed sounds
    /// nothing new, but the listener may have moved.
    pub fn hear(&mut self, world: &World, listener: Listener) -> Told {
        let fresh = self.tick != Some(world.tick());
        let sounded = if !fresh {
            Vec::new()
        } else {
            self.sounded(world)
        };
        let middle = (
            listener.at.0.floor() as i32,
            listener.at.1.floor() as i32,
            listener.level,
        );
        let ear = self.space.nearest_open(middle, SNAP).unwrap_or(middle);
        if self
            .flood
            .as_ref()
            .is_none_or(|flood| flood.origin() != ear)
        {
            self.flood = Some(Flood::from(&self.space, ear, self.spread));
        }
        let above = (160.0 / listener.zoom.max(1.0)).clamp(1.0, 30.0);
        let here = self.probed(ear);
        let mut told = Told {
            ear,
            reached: self.flood.as_ref().map_or(0, Flood::len),
            room: here,
            ..Told::default()
        };
        for (slot, at) in sounded {
            match self.place(slot, at, above) {
                Some(place) => {
                    told.played += 1;
                    self.play(slot, place);
                }
                None => {
                    told.unheard += 1;
                    self.counts[slot].1 += 1;
                }
            }
        }
        let tick = world.tick();
        // What lasts is as it was while the world is (D-718).
        let lasting = fresh.then(|| self.lasting(world));
        for (key, slot, at) in lasting.into_iter().flatten() {
            self.lasted.insert(key, (slot, at, tick));
        }
        self.lasted
            .retain(|_, &mut (.., last)| tick.checked_sub(last).is_some_and(|ago| ago <= LINGER));
        let lasted: Vec<(u64, usize, Option<Spot>)> = self
            .lasted
            .iter()
            .map(|(&key, &(slot, at, _))| (key, slot, at))
            .collect();
        let mut held: Vec<(u64, usize, Place)> = lasted
            .into_iter()
            .filter_map(|(key, slot, at)| Some((key, slot, self.place(slot, at, above)?)))
            .collect();
        held.sort_by(|a, b| b.2.gain.total_cmp(&a.2.gain).then(a.0.cmp(&b.0)));
        let mut alike: HashMap<usize, usize> = HashMap::new();
        held.retain(|&(_, slot, _)| {
            let count = alike.entry(slot).or_insert(0);
            *count += 1;
            *count <= ALIKE
        });
        held.truncate(HELD);
        told.held = held.len();
        let depth = ((ear.2 - self.space.top()) as f32 / DEPTH).clamp(0.0, 1.0);
        for (index, bed) in self.bank.beds.iter().enumerate() {
            let gain = match bed.when {
                Where::Sky => here.open,
                Where::Close => closed(&here) * (1.0 - vast(&here)),
                Where::Vast => closed(&here) * vast(&here),
                Where::Depth => closed(&here) * depth,
                Where::Always => 1.0,
            };
            let place = Place {
                large: 0.3 * closed(&here),
                ..flat(gain)
            };
            let slot = self.bank.slot(&bed.slot).unwrap_or(0);
            held.push((BEDS + index as u64, slot, place));
        }
        let mut mixer = self.mixer.lock().unwrap_or_else(PoisonError::into_inner);
        mixer.room(room(&here));
        for &(key, slot, place) in &held {
            mixer.hold(key, &self.bank.slots[slot].sounds[0], place);
        }
        mixer.keep(|key| held.iter().any(|&(kept, ..)| kept == key));
        // One that lasts counts once, as it begins to be heard.
        for &(key, slot, _) in &held {
            self.counts[slot].0 += u64::from(!self.holding.contains(&key));
        }
        self.holding = held.iter().map(|&(key, ..)| key).collect();
        told
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antwika_domain::schema::{ComponentSchema, FieldKind, FieldSchema};

    const SOUNDS: &str = r#"(
        slots: [
            (name: "step", made: Step), (name: "step.bat", made: Blip, carries: 0.05),
            (name: "work.mine", made: Strike), (name: "work.other", made: Thud),
            (name: "say", made: Speech), (name: "said", made: Blip, gain: 0.0),
            (name: "done", made: Chime), (name: "begun", made: Blip),
            (name: "dimmer", made: Blip), (name: "turned", made: Blip),
            (name: "fire", made: Crackle), (name: "snore", made: Snore),
            (name: "rock", made: Crumble), (name: "news", made: Chime),
            (name: "ui.click", made: Blip),
            (name: "bed.sky", made: Wind), (name: "bed.close", made: Deep),
            (name: "bed.vast", made: Deep), (name: "bed.depth", made: Deep),
            (name: "bed.always", made: Hum),
        ],
        cues: [
            (slot: "step", on: Moved("Walker"), without: ["Wing"], rest: 2),
            (slot: "step.bat", on: Moved("Walker"), with: ["Wing"]),
            (slot: "work.{}", on: Rose("Toil", "progress"), by: Some(("Toil", "act")),
             names: ["", "mine"], other: Some("other")),
            (slot: "work.{}", on: Rose("Toil", "progress"), by: Some(("Toil", "act")), names: ["mine"]),
            (slot: "done", on: Set("Toil", "done")),
            (slot: "begun", on: Cleared("Toil", "done")),
            (slot: "turned", on: Changed("Toil", "act")),
            (slot: "dimmer", on: Fell("Light", "fuel")),
            (slot: "say", on: Came("Utterance")),
            (slot: "said", on: Went("Utterance")),
            (slot: "news", on: Came("Note"), at: Some(("Note", "who")), everywhere: true,
             only: [("Walker", "z", [1])]),
            (slot: "fire", on: WhileSet("Light", "fuel"), with: ["Tile"]),
            (slot: "snore", on: While("Walker"), at: Some(("Walker", "x")), with: ["Nothing"]),
            (slot: "snore", on: WhileSet("Light", "none")),
            (slot: "fire", on: Rising("Toil", "progress")),
            (slot: "rock", on: Dug),
        ],
        beds: [
            (slot: "bed.sky", when: Sky), (slot: "bed.close", when: Close),
            (slot: "bed.vast", when: Vast), (slot: "bed.depth", when: Depth),
            (slot: "bed.always", when: Always),
        ],
    )"#;

    fn schema(name: &str, fields: &[(&str, FieldKind)]) -> ComponentSchema {
        ComponentSchema {
            name: name.into(),
            version: 1,
            fields: fields
                .iter()
                .map(|&(name, kind)| FieldSchema {
                    name: name.into(),
                    kind,
                    merge: None,
                    conserved: false,
                })
                .collect(),
        }
    }

    /// A world of one chunk: a room from (2, 2) to (12, 12) on level 1,
    /// under a level of rock, and a walker in it.
    fn world() -> World {
        use FieldKind::{Bool, Entity, I32, U32};
        let mut chunk = vec![("cx", I32), ("cy", I32), ("z", I32), ("version", U32)];
        let rows: Vec<String> = (0..16).map(|row| format!("row{row}")).collect();
        chunk.extend(rows.iter().map(|row| (row.as_str(), U32)));
        let mut air = vec![("cx", I32), ("cy", I32), ("z", I32)];
        air.extend(rows.iter().map(|row| (row.as_str(), U32)));
        let place = [("x", I32), ("y", I32), ("z", I32)];
        let saying = [
            ("speaker", Entity),
            ("x", I32),
            ("y", I32),
            ("z", I32),
            ("said", U32),
        ];
        let toil = [
            ("progress", U32),
            ("x", I32),
            ("y", I32),
            ("z", I32),
            ("act", U32),
            ("done", U32),
        ];
        let schemas = vec![
            schema("Chunk", &chunk),
            schema("Air", &air),
            schema("Walker", &place),
            schema("Tile", &place),
            schema("Utterance", &saying),
            schema("Toil", &toil),
            schema("Note", &[("who", Entity), ("what", U32)]),
            schema("Light", &[("radius", U32), ("fuel", U32)]),
            schema("Pool", &[("clean", Bool)]),
            schema("Size", &[("w", U32), ("h", U32)]),
            schema("Solid", &[]),
            schema("Stair", &[]),
            schema("Door", &[]),
            schema("Wing", &[]),
        ];
        let mut world = World::new(schemas, 1).expect("a world");
        let rock = |level: u32, open: bool| {
            let mut words = vec![0, 0, level, 0];
            words.extend((0..16).map(|row| match open && (2..=12).contains(&row) {
                true => 0xFFFF & !0x1FFC,
                false => 0xFFFF,
            }));
            words
        };
        put(&mut world, &[("Chunk", rock(0, false))]);
        put(&mut world, &[("Chunk", rock(1, true))]);
        put(&mut world, &[("Walker", vec![4, 4, 1])]);
        world
    }

    /// An entity of these components put in `world`; its slot.
    fn put(world: &mut World, components: &[(&str, Vec<u32>)]) -> u32 {
        let components = components
            .iter()
            .map(|(name, words)| {
                (
                    world.component_id(name).expect("a component"),
                    words.clone(),
                )
            })
            .collect();
        world.spawn(components).expect("an entity").to_words()[0]
    }

    /// The words of the entities of the component `name`.
    fn words<'a>(world: &'a mut World, name: &str) -> &'a mut [u32] {
        let id = world.component_id(name).expect("a component");
        world.sets_mut()[id as usize].values_mut()
    }

    fn listener(x: f32) -> Listener {
        Listener {
            at: (x, 7.5),
            level: 1,
            zoom: 32.0,
        }
    }

    fn scape() -> Soundscape {
        let bank = Bank::load(SOUNDS, &|path: &str| Err(path.to_string()));
        Soundscape::new(48_000, bank.expect("the sounds"))
    }

    /// How often the slot `name` was heard, and was too far off.
    fn count(scape: &Soundscape, name: &str) -> (u64, u64) {
        let counts = scape.counts();
        let found = counts
            .iter()
            .find(|(slot, ..)| *slot == name)
            .expect("a slot");
        (found.1, found.2)
    }

    #[test]
    fn a_step_and_a_saying_are_heard_once_and_the_room_is_known() {
        let mut world = world();
        let mut scape = scape();
        let told = scape.hear(&world, listener(7.5));
        assert_eq!(
            (told.ear, told.played),
            ((7, 7, 1), 0),
            "nothing at the first look"
        );
        assert!(
            told.room.open == 0.0 && (4.0..8.0).contains(&told.room.free),
            "{:?}",
            told.room
        );
        // The walker steps, someone speaks, and one steps too far off to
        // hear; one with wings sounds another slot, that carries less far.
        put(&mut world, &[("Walker", vec![200, 200, 1])]);
        put(&mut world, &[("Walker", vec![9, 9, 1]), ("Wing", vec![])]);
        world.advance();
        scape.hear(&world, listener(7.5));
        let walkers = words(&mut world, "Walker");
        (walkers[0], walkers[3], walkers[6]) = (5, 201, 10);
        put(&mut world, &[("Utterance", vec![0, 0, 9, 9, 1, 0])]);
        world.advance();
        let told = scape.hear(&world, listener(7.5));
        assert_eq!((told.played, told.unheard), (2, 2));
        assert_eq!(count(&scape, "step"), (1, 1));
        assert_eq!(
            (count(&scape, "say"), count(&scape, "step.bat")),
            ((1, 0), (0, 1))
        );
        // The same tick again sounds nothing more; nor does a step before
        // the walker has rested, but the next does.
        assert_eq!(scape.hear(&world, listener(7.5)).played, 0);
        for (x, steps) in [(6, 1), (7, 2)] {
            words(&mut world, "Walker")[0] = x;
            world.advance();
            scape.hear(&world, listener(7.5));
            assert_eq!(count(&scape, "step").0, steps);
        }
        // The saying gone is heard where it was.
        let saying = world.entities().entity_at(5).expect("the saying");
        world.apply(vec![antwika_domain::command::Command::Despawn(saying)]);
        world.advance();
        scape.hear(&world, listener(7.5));
        assert_eq!(count(&scape, "said"), (1, 0));
        let mut out = vec![0.0; 9600];
        scape.render(&mut out);
        assert!(out.iter().any(|sample| sample.abs() > 0.01));
        assert!(scape.ui("click") && !scape.ui("none"));
        assert_eq!(count(&scape, "ui.click"), (1, 0));
    }

    #[test]
    fn work_sounds_by_what_it_is_and_fields_by_how_they_change() {
        let mut world = world();
        let mut scape = scape();
        put(&mut world, &[("Toil", vec![0, 9, 9, 1, 1, 0])]);
        put(&mut world, &[("Toil", vec![0, 8, 8, 1, 7, 1])]);
        put(
            &mut world,
            &[("Tile", vec![6, 6, 1]), ("Light", vec![3, 10])],
        );
        scape.hear(&world, listener(7.5));
        // Mining comes on, and so does work there is no name for; the
        // first is done, the second begun anew, and turns to other work.
        let toils = words(&mut world, "Toil");
        (toils[0], toils[5], toils[6], toils[10], toils[11]) = (1, 1, 1, 8, 0);
        words(&mut world, "Light")[1] = 9;
        world.advance();
        scape.hear(&world, listener(7.5));
        // The second cue has no name for either, and sounds nothing.
        assert_eq!(
            (count(&scape, "work.mine").0, count(&scape, "work.other").0),
            (1, 1)
        );
        assert_eq!((count(&scape, "done").0, count(&scape, "begun").0), (1, 1));
        // Work that rose is heard as long as it keeps on, the torch with
        // it; and no longer once it has stood still a while.
        assert_eq!(scape.hear(&world, listener(7.5)).held, 3);
        world.set_tick(world.tick() + RUN);
        assert_eq!(scape.hear(&world, listener(7.5)).held, 3);
        world.set_tick(world.tick() + 1);
        assert_eq!(scape.hear(&world, listener(7.5)).held, 3, "it lingers");
        world.set_tick(world.tick() + LINGER + 1);
        assert_eq!(scape.hear(&world, listener(7.5)).held, 1);
        assert_eq!(
            (count(&scape, "turned").0, count(&scape, "dimmer").0),
            (1, 1)
        );
    }

    #[test]
    fn rock_dug_falls_and_the_ear_leaves_the_rock() {
        let mut world = world();
        let mut scape = scape();
        // The middle of the screen in the rock left of the room: the ear
        // is at the room's edge.
        assert_eq!(scape.hear(&world, listener(0.5)).ear, (2, 7, 1));
        // Row 7 of the second chunk: the tile at x = 13 dug.
        words(&mut world, "Chunk")[20 + 4 + 7] &= !(1 << 13);
        // Within a few ticks (D-718).
        for _ in 0..GROUND {
            world.advance();
            scape.hear(&world, listener(0.5));
        }
        assert_eq!(count(&scape, "rock"), (1, 0));
        // After a leap of many ticks, what changed meanwhile is not told.
        words(&mut world, "Chunk")[20 + 4 + 8] &= !(1 << 13);
        words(&mut world, "Walker")[0] = 9;
        world.set_tick(world.tick() + LEAP + 1);
        assert_eq!(scape.hear(&world, listener(0.5)).played, 0);
    }

    #[test]
    fn fires_last_news_is_everywhere_and_things_stand_in_the_space() {
        let mut world = world();
        let at = |x: u32, y: u32| ("Tile", vec![x, y, 1]);
        // A torch that burns and one burnt out, a lamp carried, a chest
        // two tiles wide, a door, a stair, a hole in the floor; and air
        // and a thing where no ground is.
        put(&mut world, &[at(6, 6), ("Light", vec![3, 10])]);
        put(&mut world, &[at(8, 8), ("Light", vec![3, 0])]);
        put(&mut world, &[("Light", vec![3, 10])]);
        put(
            &mut world,
            &[at(4, 8), ("Solid", vec![]), ("Size", vec![2, 1])],
        );
        put(&mut world, &[at(5, 5), ("Solid", vec![]), ("Door", vec![])]);
        put(&mut world, &[at(3, 3), ("Stair", vec![])]);
        put(&mut world, &[at(100, 100), ("Solid", vec![])]);
        let mut air = vec![0, 0, 1];
        air.extend((0..16).map(|row| u32::from(row == 4) << 4));
        put(&mut world, &[("Air", air)]);
        let mut nowhere = vec![5, 5, 1];
        nowhere.extend([u32::MAX; 16]);
        put(&mut world, &[("Air", nowhere)]);
        let space = Space::of(&world);
        assert!(space.wall((4, 8, 1)) && space.wall((5, 8, 1)) && !space.wall((6, 8, 1)));
        assert!(space.door((5, 5, 1)) && !space.wall((5, 5, 1)));
        assert!(space.down((3, 3, 1)) && space.down((4, 4, 1)) && !space.down((5, 4, 1)));
        let mut scape = scape();
        let told = scape.hear(&world, listener(7.5));
        assert_eq!(told.held, 1);
        // The fire, and the five beds.
        assert_eq!(scape.mixer().lock().expect("the mixer").voices(), 6);
        // News of the walker, who is on level 1, is heard though it is
        // far; of one on another level, or of nobody, not.
        let walker = 2;
        words(&mut world, "Walker")[0] = 300;
        put(&mut world, &[("Note", vec![walker, 0, 1])]);
        put(&mut world, &[("Note", vec![900, 0, 1])]);
        world.advance();
        assert_eq!(scape.hear(&world, listener(7.5)).unheard, 1);
        assert_eq!(count(&scape, "news"), (1, 0));
        words(&mut world, "Walker")[2] = 0;
        put(&mut world, &[("Note", vec![walker, 0, 1])]);
        world.advance();
        scape.hear(&world, listener(7.5));
        assert_eq!(count(&scape, "news"), (1, 0));
    }

    #[test]
    fn a_world_without_ground_is_silent_but_for_its_beds() {
        let world = World::new(vec![schema("Chunk", &[])], 1).expect("a world");
        let mut scape = scape();
        let told = scape.hear(&world, listener(7.5));
        assert_eq!((told.ear, told.held), ((7, 7, 1), 0));
    }

    #[test]
    fn far_sounds_are_quieter_duller_and_wetter() {
        let here = Probe {
            free: 3.0,
            open: 0.0,
            axes: [3.0; 4],
        };
        let heard = |far: f32, thick: u8| Heard {
            far,
            straight: far,
            thick,
            doors: 0,
            from: (1.0, 0.0, 0.0),
        };
        let near = placed(&heard(2.0, 0), &here, &here, 1.0, 40.0);
        let far = placed(&heard(20.0, 0), &here, &here, 1.0, 40.0);
        let through = placed(&heard(2.0, 1), &here, &here, 1.0, 40.0);
        assert!(near.gain > far.gain * 3.0 && near.cutoff > far.cutoff);
        assert!(far.small + far.large > near.small + near.large);
        assert!(through.cutoff < near.cutoff * 0.2);
        assert!(near.pan > 0.5);
        // A wall near echoes sooner than one far, and none, not at all.
        let walls = Probe {
            axes: [1.0, 8.0, RANGE, 2.0],
            ..here
        };
        let taps = room(&walls).taps;
        assert!(taps[0].late < taps[1].late && taps[0].gain > taps[1].gain);
        assert_eq!((taps[2].gain, taps[0].pan, taps[2].pan), (0.0, 1.0, 0.0));
    }
}

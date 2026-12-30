//! The world told as it happens (D-540, D-541): alerts of what is out of
//! the ordinary, and a channel that shows the world as live television.
//! What is worth telling, and in which words, the game's appearance says
//! (`Broadcast`); here a [`Director`] picks what to show of it, one thing
//! after another, so that whoever watches can follow: it stays with those
//! it has shown, goes back to them, and says what they have been through.
//! Nothing here needs a window; it is told how much time has passed.

use crate::card::Card;
use crate::insight::{About, Almanac, Insight};
use crate::sheet::{column, locate, name, named, told};
use antwika_domain::entity::Entity;
use antwika_domain::world::World;
use antwika_render_wgpu::appearance::{Broadcast, Happening, Inspect, Spread, Story, Tone};
use antwika_render_wgpu::camera::Camera;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Where a thing is drawn, if it is, between the ticks.
pub type Drawn<'a> = &'a dyn Fn(Entity) -> Option<(f32, f32)>;

/// What of the broadcast a thing told is: a story, or what goes on, by its
/// place in its list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Of {
    /// `stories`.
    Story(usize),
    /// `scenes`.
    Scene(usize),
    /// What was worked out of the world (D-545).
    Insight(About),
}

/// Something to tell of: what it is, whom it is about, with whom, and when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    /// What of the broadcast it is.
    pub of: Of,
    /// Whom it happened to.
    pub who: Entity,
    /// With whom, or [`Entity::NONE`].
    pub other: Entity,
    /// On which tick.
    pub when: u64,
    /// How much of it.
    pub amount: i32,
    /// Where it was when it was read.
    pub at: (f32, f32),
    /// And on which level.
    pub level: i32,
}

/// The most a view is off by one frame's time, in seconds: a world that
/// stopped for a moment does not make the camera leap.
const LONGEST_FRAME: f32 = 0.1;

/// What the world is read with.
#[derive(Clone, Copy)]
pub struct Eyes<'a> {
    /// The world.
    pub world: &'a World,
    /// What is told of it.
    pub cast: &'a Broadcast,
    /// How it names things.
    pub inspect: &'a Inspect,
    /// The component things have a place by.
    pub position: &'a str,
}

impl Eyes<'_> {
    /// Where `entity` is, and what holds it.
    fn find(&self, entity: Entity) -> Option<(Entity, crate::sheet::Place)> {
        locate(self.world, self.inspect, self.position, entity)
    }

    /// The story `event` is of, if it is of one.
    pub(crate) fn story(&self, event: &Event) -> Option<&Story> {
        match event.of {
            Of::Story(at) => self.cast.stories.get(at),
            _ => None,
        }
    }

    /// The scene `event` is, if it is one, and its place among them.
    fn scene(&self, event: &Event) -> Option<(usize, &Happening)> {
        match event.of {
            Of::Scene(at) => Some((at, self.cast.scenes.get(at)?)),
            _ => None,
        }
    }

    /// What `who` does, by the words of the first share told by its bits.
    pub(crate) fn does(&self, who: u32) -> Option<String> {
        let shares = self.cast.shares.iter();
        let (component, field, words) = shares.into_iter().find_map(|share| match &share.of {
            Spread::Flags(component, field, words) => Some((component, field, words)),
            _ => None,
        })?;
        let held = crate::sheet::word(self.world, component, who, field)?;
        let of = (0..).zip(words).filter(|(bit, _)| (held >> bit) & 1 == 1);
        let of: Vec<String> = of.map(|(_, word)| word.clone()).take(3).collect();
        Some(crate::insight::joined(&of)).filter(|told| !told.is_empty())
    }

    /// Whether `slot` has `component`.
    pub(crate) fn has(&self, component: &str, slot: u32) -> bool {
        let id = self.world.component_id(component);
        let set = id.and_then(|id| self.world.set(id));
        set.is_some_and(|set| set.get(slot).is_some())
    }

    /// What of the notes written on tick `from` or after, and before `to`,
    /// there is a story of, the oldest first.
    #[must_use]
    pub fn events(&self, from: u64, to: u64) -> Vec<Event> {
        let notes = &self.cast.notes;
        let whens = column(self.world, &notes.component, &notes.when);
        let recent: Vec<(u32, u64)> = whens
            .into_iter()
            .map(|(slot, when)| (slot, u64::from(when)))
            .filter(|&(_, when)| (from..to).contains(&when))
            .collect();
        if recent.is_empty() {
            return Vec::new();
        }
        let whats: BTreeMap<u32, u32> = column(self.world, &notes.component, &notes.what)
            .into_iter()
            .collect();
        let amounts: BTreeMap<u32, u32> = column(self.world, &notes.component, &notes.amount)
            .into_iter()
            .collect();
        let mut events: Vec<Event> = recent
            .into_iter()
            .filter_map(|(slot, when)| {
                let what = whats.get(&slot)?;
                let who = named(self.world, &notes.component, slot, &notes.who)?;
                let story = self.cast.stories.iter().position(|it| {
                    it.what == *what && !it.without.iter().any(|of| self.has(of, who.slot))
                })?;
                let other = named(self.world, &notes.component, slot, &notes.other);
                let (_, (at, level)) = self.find(who)?;
                Some(Event {
                    of: Of::Story(story),
                    who,
                    other: other.unwrap_or(Entity::NONE),
                    when,
                    amount: amounts.get(&slot).map_or(0, |word| word.cast_signed()),
                    at,
                    level,
                })
            })
            .collect();
        events.sort_by_key(|event| event.when);
        events
    }

    /// What goes on in the world now that there are words for.
    #[must_use]
    pub fn scenes(&self) -> Vec<Event> {
        let mut read: BTreeMap<(&str, &str), Vec<(u32, u32)>> = BTreeMap::new();
        for scene in &self.cast.scenes {
            let also = scene.also.iter();
            for (component, field, _) in [&scene.when].into_iter().chain(also) {
                read.entry((component, field))
                    .or_insert_with(|| column(self.world, component, field));
            }
        }
        let holds = |(component, field, values): &(String, String, Vec<u32>), slot: u32| {
            let found = read.get(&(component.as_str(), field.as_str()));
            found.is_some_and(|rows| {
                rows.binary_search_by_key(&slot, |&(slot, _)| slot)
                    .is_ok_and(|at| values.contains(&rows[at].1))
            })
        };
        let mut events = Vec::new();
        for (at, scene) in self.cast.scenes.iter().enumerate() {
            let rows = read.get(&(scene.when.0.as_str(), scene.when.1.as_str()));
            let slots = rows.into_iter().flatten().map(|&(slot, _)| slot);
            for slot in slots.filter(|&slot| holds(&scene.when, slot)) {
                if !scene.also.iter().all(|also| holds(also, slot))
                    || scene
                        .without
                        .iter()
                        .any(|component| self.has(component, slot))
                {
                    continue;
                }
                let who = self.world.entities().entity_at(slot);
                let found = who.and_then(|who| Some((who, self.find(who)?.1)));
                let other = scene.other.as_ref();
                let other = other.and_then(|(of, field)| named(self.world, of, slot, field));
                events.extend(found.map(|(who, (place, level))| Event {
                    of: Of::Scene(at),
                    who,
                    other: other.filter(|&other| other != who).unwrap_or(Entity::NONE),
                    when: self.world.tick(),
                    amount: 0,
                    at: place,
                    level,
                }));
            }
        }
        events
    }

    /// What `who` thought last, since tick `from`, in its own words.
    fn quote(&self, who: Entity, from: u64) -> Option<String> {
        let quotes = self.cast.quotes.as_ref()?;
        let whose: BTreeMap<u32, u32> = column(self.world, &quotes.component, &quotes.who)
            .into_iter()
            .collect();
        let (when, slot) = column(self.world, &quotes.component, &quotes.when)
            .into_iter()
            .filter(|(slot, _)| whose.get(slot) == Some(&who.slot))
            .map(|(slot, when)| (when, slot))
            .max()?;
        (u64::from(when) >= from).then_some(())?;
        told(
            self.world,
            self.inspect,
            &quotes.component,
            slot,
            &quotes.when,
        )
    }

    /// What the place at `at` on `level` is called, if it has a name.
    fn place(&self, at: (f32, f32), level: i32) -> Option<String> {
        let of = self.cast.places.as_str();
        let field = |name: &str| column(self.world, of, name);
        let (xs, ys, zs) = (field("x"), field("y"), field("z"));
        let (rxs, rys, highs) = (field("rx"), field("ry"), field("high"));
        let number = |rows: &[(u32, u32)], row: usize| {
            rows.get(row).map_or(0, |&(_, word)| word.cast_signed())
        };
        (0..xs.len())
            .find(|&row| {
                let share = |at: f32, middle: i32, reach: i32| {
                    ((at - middle as f32) / reach.max(1) as f32).powi(2)
                };
                let (top, high) = (number(&zs, row), number(&highs, row));
                (top..top.saturating_add(high)).contains(&level)
                    && share(at.0, number(&xs, row), number(&rxs, row))
                        + share(at.1, number(&ys, row), number(&rys, row))
                        <= 1.0
            })
            .and_then(|row| self.world.entities().entity_at(xs[row].0))
            .map(|place| name(self.world, self.inspect, place))
    }

    /// `text` with what its braces stand for, of `event`; none if it names
    /// another and there is none.
    pub(crate) fn fill(&self, text: &str, event: &Event) -> Option<String> {
        if event.other == Entity::NONE && text.contains("{other}") {
            return None;
        }
        let called = |entity: Entity| name(self.world, self.inspect, entity);
        let filled = text
            .replace("{who}", &called(event.who))
            .replace("{the}", &definite(&called(event.who)))
            .replace("{level}", &event.level.to_string())
            .replace("{where}", &whereabouts(event.level))
            .replace("{amount}", &event.amount.to_string())
            .replace(
                "{ago}",
                &ago(self.world.tick(), event.when, self.cast.clock),
            );
        let filled = if filled.contains("{other}") {
            filled.replace("{other}", &called(event.other))
        } else {
            filled
        };
        Some(sentence(&filled))
    }
}

/// `name` as one of its kind already spoken of: one with no name of its own
/// is `the` one.
fn definite(name: &str) -> String {
    let own = name.starts_with("the ") || name.starts_with(char::is_uppercase);
    if own {
        name.into()
    } else {
        format!("the {name}")
    }
}

/// Where a level is, in words.
fn whereabouts(level: i32) -> String {
    if level == 0 {
        "up on the surface".into()
    } else {
        format!("down on level {level}")
    }
}

/// `text`, its first letter a capital.
pub(crate) fn sentence(text: &str) -> String {
    let mut characters = text.chars();
    characters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(characters).collect()
    })
}

/// How long before `now` the tick `when` was, at `clock` ticks a second.
pub(crate) fn ago(now: u64, when: u64, clock: u32) -> String {
    let seconds = now.saturating_sub(when) / u64::from(clock.max(1));
    match seconds {
        0..=20 => "just now".into(),
        21..=89 => "a minute ago".into(),
        90..=3599 => format!("{} minutes ago", (seconds + 30) / 60),
        _ => "long ago".into(),
    }
}

/// One of `lines`, by how many times one of them was used, so that none is
/// heard again before all have been.
fn in_turn(lines: &[String], used: usize) -> Option<&String> {
    lines.get(used.checked_rem(lines.len())?)
}

/// How long it takes to read `text`, in seconds.
fn reading(text: &str) -> f32 {
    (1.5 + text.chars().count() as f32 * 0.055).max(2.6)
}

/// An alert of something out of the ordinary (D-540).
#[derive(Clone, Debug, PartialEq)]
pub struct Alert {
    /// What it is of.
    pub event: Event,
    /// Its title, and what it says.
    pub title: String,
    /// What it says.
    pub text: String,
    /// Its tone.
    pub tone: Tone,
    /// How many more like it there were while it was shown.
    pub more: u32,
    /// How long it has been shown, in seconds.
    pub age: f32,
}

/// How long an alert is shown, in seconds, and how many at once.
pub const ALERT_LASTS: f32 = 14.0;
const ALERTS: usize = 4;
/// How many alerts can be gone back to once they are shown no more.
const ALERTS_KEPT: usize = 12;

/// The alerts of what has happened since it first looked, the newest last.
#[derive(Clone, Debug, Default)]
pub struct Alerts {
    kept: Vec<Alert>,
    /// How far back the last visit went, and how long since.
    visited: Option<usize>,
}

impl Alerts {
    /// Takes note of `events`: an alert for each that has one, or one more
    /// on an alert of the same still shown.
    pub fn hear(&mut self, eyes: &Eyes<'_>, events: &[Event]) {
        for event in events {
            let Of::Story(at) = event.of else { continue };
            let Some(story) = eyes.cast.stories.get(at) else {
                continue;
            };
            if story.alert.is_empty() {
                continue;
            }
            let shown = self
                .kept
                .iter_mut()
                .find(|alert| alert.event.of == event.of && alert.age < ALERT_LASTS);
            if let Some(alert) = shown {
                alert.more = alert.more.saturating_add(1);
                continue;
            }
            let Some(text) = eyes.fill(&story.alert, event) else {
                continue;
            };
            self.kept.push(Alert {
                event: *event,
                title: story.title.clone(),
                text,
                tone: story.tone,
                more: 0,
                age: 0.0,
            });
            self.visited = None;
            let over = self.kept.len().saturating_sub(ALERTS_KEPT);
            self.kept.drain(..over);
        }
    }

    /// The alerts shown now to one that has watched `eyes`' world all along
    /// at its own pace.
    #[must_use]
    pub fn of_late(eyes: &Eyes<'_>) -> Self {
        let (now, clock) = (eyes.world.tick(), eyes.cast.clock.max(1));
        let lasts = (ALERT_LASTS * clock as f32) as u64;
        let mut alerts = Self::default();
        for event in eyes.events(now.saturating_sub(lasts), now) {
            alerts.hear(eyes, &[event]);
            let age = now.saturating_sub(event.when) as f32 / clock as f32;
            let last = alerts.kept.iter_mut().last();
            last.into_iter()
                .filter(|alert| alert.event == event)
                .for_each(|alert| alert.age = age);
        }
        alerts
    }

    /// Lets `passed` seconds go by.
    pub fn wait(&mut self, passed: f32) {
        self.kept.iter_mut().for_each(|alert| alert.age += passed);
    }

    /// Those shown, the newest first.
    pub fn shown(&self) -> impl Iterator<Item = &Alert> {
        let fresh = self.kept.iter().rev();
        fresh.filter(|alert| alert.age < ALERT_LASTS).take(ALERTS)
    }

    /// The alert to go to now: the latest, or, just been to one, the one
    /// before it, round again from the first.
    pub fn visit(&mut self) -> Option<&Alert> {
        let back = self.visited.map_or(0, |back| back.saturating_add(1));
        let back = back.checked_rem(self.kept.len())?;
        self.visited = Some(back);
        self.kept.iter().rev().nth(back)
    }

    /// Forgets them all, another world shown.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// Something shown before.
#[derive(Clone, Debug, PartialEq)]
struct Shown {
    event: Event,
    /// What it was, in short, if there are words for it.
    recap: String,
    /// Whether it has been recalled of the one it happened to.
    recalled: bool,
}

/// What is on air: a thing, and the words on it, one after another.
#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    /// What it is of.
    pub event: Event,
    /// Over the words.
    pub title: String,
    /// How it came to it from the one before.
    pub link: String,
    /// The words, one after another.
    pub lines: Vec<String>,
    /// Its tone.
    pub tone: Tone,
    /// Those it is about, each by name and where it is on the shown level.
    pub names: Vec<(String, (f32, f32))>,
    /// The picture beside its words, if it has one (D-545).
    pub card: Option<Card>,
    /// What pops up over the one it shows, as it begins (D-546).
    pub stamp: Option<String>,
    /// Whether it cut in on another.
    pub breaking: bool,
    /// How long till the view is there, in seconds, from another level: what
    /// pops up and its picture wait for it.
    pub lands: f32,
    /// How many tiles high the view is.
    tiles: f32,
    weight: i32,
    shake: f32,
    /// How long it has been on, and how long it stays, in seconds.
    pub age: f32,
    lasts: f32,
}

impl Shot {
    /// The words on now, and for how long they have been.
    #[must_use]
    pub fn line(&self) -> (&str, f32) {
        let mut age = self.age;
        for (at, line) in self.lines.iter().enumerate() {
            let last = at.saturating_add(1) == self.lines.len();
            if last || age < reading(line) {
                return (line, age);
            }
            age -= reading(line);
        }
        ("", age)
    }
}

/// A move of the camera from where it was to where it looks now.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Glide {
    from: Camera,
    level: i32,
    age: f32,
    lasts: f32,
    /// How far it pulls back on the way, of all; less than nothing, how much
    /// closer it goes.
    pull: f32,
}

/// The view on its way from one level to another (D-544), told of till a
/// little after it is there.
#[derive(Clone, Debug, PartialEq)]
pub struct Travel {
    /// The level it leaves.
    pub from: i32,
    /// The level it comes to.
    pub to: i32,
    /// How long it has been on its way, in seconds, and how long that takes.
    pub age: f32,
    /// See `age`.
    pub lasts: f32,
    /// What the place there is called, if it has a name.
    pub place: String,
}

/// How long the way to another level takes, in seconds, how much closer the
/// view goes on it, and how long it is told of once there.
const DIVES: f32 = 2.1;
const CLOSER: f32 = -0.45;
const LANDED: f32 = 1.5;
/// How fast the world goes meanwhile, and while the view goes far across a
/// level, as many tiles as this; and at a blow.
const SLOW: f32 = 0.3;
const SLOWER_ACROSS: f32 = 0.55;
const ACROSS: f32 = 9.0;
const AT_A_BLOW: f32 = 0.4;
/// How many shots there are at the least from one insight to the next.
const INSIGHT_AFTER: usize = 3;
/// What a scene weighs in which much is at stake, a fight or a flight.
const STAKES: i32 = 70;
/// For how many seconds of play the same of the same one is no news.
const AGAIN: u64 = 300;
/// How many insights it remembers, not to tell of the same again.
const INSIGHTS: usize = 6;
/// For how many seconds of play what one's reasons are is not told again.
const REASONED: u64 = 420;
/// How far ahead of one that walks it looks, in seconds of its way, and the
/// most, in tiles.
const LEADS: f32 = 1.1;
const LEAD_MOST: f32 = 3.2;

/// How long, in seconds, the director waits before something weightier cuts in, how much
/// weightier it must be, and how long a story waits to be told.
const HOLD: f32 = 2.6;
const CUTS_IN: i32 = 20;
/// What a story weighs that cuts in on a sentence.
const GRAVE: i32 = 90;
const WAITS: f32 = 30.0;
/// How often, in seconds, it looks at what goes on for something that would
/// cut in.
const LOOKS: f32 = 0.7;
/// After how many things that just go on it tells the story so far.
const RECAP_AFTER: usize = 7;
/// How many shots it remembers, to vary what it shows; and how many
/// stories, to go back to.
const VARIES: usize = 6;
const REMEMBERS: usize = 40;

/// Who picks what is on the channel, and the camera that shows it (D-541).
#[derive(Clone, Debug, Default)]
pub struct Director {
    /// What is on.
    shot: Option<Shot>,
    /// What has happened and is not told yet, and for how long.
    waiting: Vec<(Event, f32)>,
    /// What was shown last, the newest last.
    lately: VecDeque<(Of, Entity, Entity)>,
    /// What those shown have been through, the newest last.
    log: Vec<Shown>,
    /// How many times each kind of text was used.
    used: BTreeMap<(u8, usize), usize>,
    /// How many shots since the last story was told.
    quiet: usize,
    looked: f32,
    camera: Option<(Camera, i32)>,
    glide: Option<Glide>,
    /// Its way to another level, if it is on one or just was.
    pub(crate) travel: Option<Travel>,
    /// The world counted over time, for what lies behind it (D-545).
    pub almanac: Almanac,
    /// How many shots since the last insight, and those told lately.
    plain: usize,
    insights: VecDeque<About>,
    /// Those shown already since the channel came on, and when whose reasons
    /// were told.
    met: BTreeSet<Entity>,
    reasoned: BTreeMap<Entity, u64>,
    /// Where the one shown was, and how fast it goes, in tiles a second.
    seen: Option<(Entity, (f32, f32))>,
    speed: (f32, f32),
    /// How fast the world goes, of its own pace.
    tempo: f32,
    /// How long the channel has been on.
    pub age: f32,
    /// Closer or farther than it would look, as the wheel says.
    pub close: f32,
}

impl Director {
    /// The channel turned on, looking as `camera` does on `level`: what has
    /// been told of `eyes`' world till now it knows of already.
    #[must_use]
    pub fn new(eyes: &Eyes<'_>, camera: Camera, level: i32) -> Self {
        let mut director = Self {
            camera: Some((camera, level)),
            close: 1.0,
            tempo: 1.0,
            ..Self::default()
        };
        // An hour of play back: what there is to recall.
        let now = eyes.world.tick();
        let hour = u64::from(eyes.cast.clock).saturating_mul(3600);
        let past = eyes.events(now.saturating_sub(hour), now);
        for event in past {
            director.remember(eyes, &event);
        }
        director.open(eyes);
        director
    }

    /// What is on.
    #[must_use]
    pub fn shot(&self) -> Option<&Shot> {
        self.shot.as_ref()
    }

    /// What those shown have been through, the newest first, in short.
    #[must_use]
    pub fn headlines(&self) -> Vec<&str> {
        let mut told: Vec<&str> = Vec::new();
        for shown in self.log.iter().rev() {
            let recap = shown.recap.as_str();
            if !recap.is_empty() && !told.contains(&recap) {
                told.push(recap);
            }
        }
        told
    }

    /// Takes note of `events`, to be told in their turn.
    pub fn hear(&mut self, eyes: &Eyes<'_>, events: &[Event]) {
        for event in events {
            // One of many alike at once stands for them all.
            let alike = self.waiting.iter().any(|(other, _)| {
                other.of == event.of && event.when.saturating_sub(other.when) < 60
            });
            // Nor is the same of the same one news again so soon.
            let since = event
                .when
                .saturating_sub(u64::from(eyes.cast.clock) * AGAIN);
            let again = self.log.iter().any(|shown| {
                (shown.event.of, shown.event.who) == (event.of, event.who)
                    && shown.event.when >= since
                    && shown.event.when < event.when
            });
            let grave = eyes.story(event).is_some_and(|story| story.weight >= GRAVE);
            if !alike && (grave || !again) {
                self.waiting.push((*event, 0.0));
            }
            self.remember(eyes, event);
        }
    }

    fn remember(&mut self, eyes: &Eyes<'_>, event: &Event) {
        let Of::Story(at) = event.of else { return };
        let recap = eyes.cast.stories.get(at).map(|story| story.recap.as_str());
        let recap = recap.and_then(|recap| eyes.fill(recap, event));
        self.log.push(Shown {
            event: *event,
            recap: recap.unwrap_or_default(),
            recalled: false,
        });
        let over = self.log.len().saturating_sub(REMEMBERS);
        self.log.drain(..over);
    }

    /// The next of `lines`, in turn; `kind` and `of` say which lines.
    fn turn<'a>(&mut self, kind: u8, of: usize, lines: &'a [String]) -> Option<&'a String> {
        let used = self.used.entry((kind, of)).or_insert(0);
        let line = in_turn(lines, *used);
        *used = used.saturating_add(1);
        line
    }

    /// The show opens: what it is, and what has happened lately.
    fn open(&mut self, eyes: &Eyes<'_>) {
        // Not the same words each time it is turned on.
        let nth = usize::try_from(eyes.world.tick() / 64).unwrap_or(0);
        let opening = in_turn(&eyes.cast.opening, nth).cloned();
        self.recap(eyes, opening);
    }

    /// The story so far, over a wide view, after `opening`'s words or its
    /// own.
    fn recap(&mut self, eyes: &Eyes<'_>, opening: Option<String>) {
        let link = opening.is_none();
        let first = opening.or_else(|| self.turn(2, 6, &eyes.cast.links.recap).cloned());
        let told = self.headlines().into_iter().take(3);
        let mut told: Vec<String> = told.map(|recap| format!("{}.", sentence(recap))).collect();
        told.reverse();
        if link && told.len() < 2 {
            return;
        }
        // Where most goes on.
        let scenes = eyes.scenes();
        let near = |event: &Event| {
            let close = |other: &&Event| {
                other.level == event.level
                    && (other.at.0 - event.at.0).abs() < 8.0
                    && (other.at.1 - event.at.1).abs() < 8.0
            };
            scenes.iter().filter(close).count()
        };
        // Nothing going on anywhere yet, where it looks.
        let (camera, level) = self.camera.unwrap_or((
            Camera {
                center: (0.0, 0.0),
                zoom: 1.0,
            },
            0,
        ));
        let still = Event {
            of: Of::Scene(usize::MAX),
            who: Entity::NONE,
            other: Entity::NONE,
            when: eyes.world.tick(),
            amount: 0,
            at: camera.center,
            level,
        };
        let busiest = scenes.iter().max_by_key(|&event| near(event));
        let busiest = busiest.unwrap_or(&still);
        let lines: Vec<String> = first.into_iter().chain(told).collect();
        let lasts = lines.iter().map(|line| reading(line)).sum();
        self.air(Shot {
            event: Event {
                other: Entity::NONE,
                ..*busiest
            },
            title: eyes.cast.channel.to_uppercase(),
            link: String::new(),
            lines,
            tone: Tone::Grand,
            names: Vec::new(),
            card: None,
            stamp: None,
            breaking: false,
            lands: 0.0,
            tiles: 24.0,
            weight: 30,
            shake: 0.0,
            age: 0.0,
            lasts,
        });
        self.quiet = 0;
    }

    /// How much `event` would be worth showing next: what it weighs, less
    /// what has been shown lately, more what it has to do with those shown.
    fn worth(&self, eyes: &Eyes<'_>, event: &Event) -> i32 {
        let scene = eyes.scene(event).map(|(_, it)| it.weight);
        let weight = eyes.story(event).map(|it| it.weight).or(scene);
        let (weight, scene) = (weight.unwrap_or(0), scene.is_some());
        let about = |entity: Entity| {
            entity != Entity::NONE && (entity == event.who || entity == event.other)
        };
        let again = self
            .lately
            .iter()
            .filter(|(of, ..)| *of == event.of)
            .count();
        let seen = self
            .lately
            .iter()
            .filter(|(_, who, _)| *who == event.who)
            .count();
        let many = |count: usize| i32::try_from(count).unwrap_or(i32::MAX);
        // On from the one just shown to the other in it, or on with one who
        // has just been through something.
        let last = self.lately.back();
        let on = last.is_some_and(|&(_, _, other)| about(other));
        let still = last.is_some_and(|&(of, who, _)| about(who) && matches!(of, Of::Story(_)));
        let known = self.log.iter().any(|shown| about(shown.event.who));
        // A little by lot, so that it does not go down a list.
        let lot = (event.who.slot.wrapping_mul(2_654_435_761) ^ (self.age.to_bits() >> 12))
            .wrapping_mul(2_654_435_761)
            >> 28;
        let varied = if scene {
            // What much is at stake in is stayed with.
            many(again)
                .saturating_mul(if weight >= STAKES { 6 } else { 18 })
                .saturating_add(many(seen).saturating_mul(9))
        } else {
            many(again).saturating_mul(14)
        };
        weight
            .saturating_sub(varied)
            .saturating_add(if on { 14 } else { 0 })
            .saturating_add(if still { 16 } else { 0 })
            .saturating_add(if known { 7 } else { 0 })
            .saturating_add(i32::try_from(lot).unwrap_or(0))
    }

    /// Puts `event` on, with what there is to say of it.
    fn show(&mut self, eyes: &Eyes<'_>, event: Event, cut: bool) -> Option<()> {
        let story = match event.of {
            Of::Story(at) => eyes.cast.stories.get(at).map(|it| {
                (
                    0, at, &it.title, it.tone, &it.say, it.tiles, it.weight, it.shake,
                )
            }),
            _ => None,
        };
        let scene = eyes
            .scene(&event)
            .map(|(at, it)| (1, at, &it.title, it.tone, &it.say, it.tiles, it.weight, 0));
        let (kind, at, title, tone, say, tiles, weight, shake) = story.or(scene)?;
        let fits: Vec<String> = say
            .iter()
            .filter_map(|line| eyes.fill(line, &event))
            .collect();
        let mut lines: Vec<String> = self.turn(kind, at, &fits).cloned().into_iter().collect();
        // How it comes to it.
        let about = |entity: Entity| entity == event.who || entity == event.other;
        let links = &eyes.cast.links;
        let last = self.lately.back().copied();
        let level = self.camera.map_or(event.level, |(_, level)| level);
        let met = self.lately.iter().any(|&(_, who, _)| who == event.who)
            || self
                .log
                .iter()
                .any(|shown| shown.event.who == event.who && shown.event.when != event.when);
        let (which, said) = if cut {
            (0, &links.breaking)
        } else if last.is_some_and(|(_, who, other)| about(who) || event.who == other) {
            (1, &links.still)
        } else if met {
            (2, &links.back)
        } else if event.level != level {
            (3, &links.level)
        } else {
            (4, &links.else_)
        };
        let link = self.turn(2, which, said).cloned();
        let link = link
            .and_then(|link| eyes.fill(&link, &event))
            .unwrap_or_default();
        // With no time to look back while something is at stake.
        let calm = tone != Tone::Tense;
        // What lies behind it (D-545): what the two have been through, what may
        // have moved it, or why it is as it is.
        let deeper = self.deeper(eyes, &event, calm);
        let card = deeper.iter().any(|it| it.1).then(|| {
            let role = eyes.does(event.who.slot);
            eyes.profile(event.who, role)
        });
        let told = !deeper.is_empty();
        lines.extend(deeper.into_iter().map(|(line, _)| line));
        // What it has been through before, unless that was just told.
        // Not what is hardly over.
        let since = eyes
            .world
            .tick()
            .saturating_sub(u64::from(eyes.cast.clock) * 45);
        let before = self.log.iter_mut().rev().find(|shown| {
            shown.event.who == event.who
                && shown.event.when <= since
                && !shown.recap.is_empty()
                && !shown.recalled
                && (shown.event.of, shown.event.when) != (event.of, event.when)
                && last.is_none_or(|(of, who, _)| of != shown.event.of || who != event.who)
        });
        let before = before.filter(|_| calm && !told).map(|shown| {
            shown.recalled = true;
            shown.clone()
        });
        if let Some(before) = before {
            let recall = self.turn(2, 5, &links.recall).cloned().unwrap_or_default();
            let ago = ago(eyes.world.tick(), before.event.when, eyes.cast.clock);
            lines.push(sentence(
                &recall
                    .replace("{recap}", &before.recap)
                    .replace("{ago}", &ago),
            ));
        }
        // And what it makes of it, itself.
        let lately = eyes
            .world
            .tick()
            .saturating_sub(u64::from(eyes.cast.clock) * 40);
        lines.extend(
            calm.then_some(event.who)
                .and_then(|who| eyes.quote(who, lately))
                .map(|quote| format!("\"{quote}\"")),
        );
        let lasts = lines.iter().map(|line| reading(line)).sum::<f32>().max(4.0);
        self.quiet = if kind == 0 {
            0
        } else {
            self.quiet.saturating_add(1)
        };
        self.shown(&event);
        self.plain = self.plain.saturating_add(1);
        let stamps = eyes.cast.stamps.iter().find(|stamps| stamps.0 == tone);
        // Over what happened, and now and then over what goes on.
        let popping = kind == 0 || self.plain % 3 == 1;
        let stamps = stamps
            .filter(|_| popping)
            .map_or(&[][..], |stamps| &stamps.1[..]);
        let stamp = self.turn(3, tone as usize, stamps).cloned();
        self.air(Shot {
            event,
            title: title.to_uppercase(),
            link,
            lines,
            tone,
            names: Vec::new(),
            card,
            stamp,
            breaking: cut,
            lands: 0.0,
            tiles: tiles as f32,
            weight,
            shake: shake as f32 / 100.0,
            age: 0.0,
            lasts,
        });
        Some(())
    }

    /// Keeps in mind that `event` was shown.
    fn shown(&mut self, event: &Event) {
        self.met.insert(event.who);
        self.lately.push_back((event.of, event.who, event.other));
        let over = self.lately.len().saturating_sub(VARIES);
        self.lately.drain(..over);
    }

    /// What `one` and `other` have been through before `now`, in short, and how
    /// long ago: the last there is of them both.
    fn past(
        &self,
        eyes: &Eyes<'_>,
        (one, other): (Entity, Entity),
        now: u64,
    ) -> Option<(String, String)> {
        let both = |event: &Event| {
            (event.who, event.other) == (one, other) || (event.who, event.other) == (other, one)
        };
        let fits = |shown: &&Shown| {
            other != Entity::NONE
                && both(&shown.event)
                && shown.event.when < now
                && !shown.recap.is_empty()
        };
        let shown = self.log.iter().rev().find(fits)?;
        let ago = ago(eyes.world.tick(), shown.event.when, eyes.cast.clock);
        Some((shown.recap.clone(), ago))
    }

    /// What lies behind `event`, each a line and whether the one it is of is
    /// shown with it: what the two have been through before; what may have moved
    /// it to it; and, of one at its day's work, why it is as it is, now and then.
    fn deeper(&mut self, eyes: &Eyes<'_>, event: &Event, calm: bool) -> Vec<(String, bool)> {
        let lot = self.used.values().sum::<usize>();
        let says = &eyes.cast.analysis;
        let now = eyes.world.tick();
        let mut lines = Vec::new();
        let past = self.past(eyes, (event.who, event.other), event.when);
        let before = in_turn(&says.before, lot).filter(|_| calm);
        lines.extend(before.zip(past).map(|(line, (recap, ago))| {
            let line = line.replace("{recap}", &recap).replace("{ago}", &ago);
            (sentence(&line), false)
        }));
        if eyes.story(event).is_some_and(|story| story.why) {
            lines.extend(eyes.motive(event.who, lot).map(|line| (line, true)));
        }
        let since = now.saturating_sub(u64::from(eyes.cast.clock) * REASONED);
        let told = self.reasoned.get(&event.who).is_some_and(|&at| at > since);
        // Each the first time it is seen, and then every other time.
        let due = !self.met.contains(&event.who) || self.plain % 2 == 1;
        if lines.is_empty() && calm && due && !told && matches!(event.of, Of::Scene(_)) {
            lines.extend(eyes.why(event.who, lot).map(|line| (line, true)));
        }
        if lines.iter().any(|it| it.1) {
            self.reasoned.insert(event.who, now);
        }
        lines
    }

    /// Tells of what was worked out of the world, if there is anything to: what
    /// was not told of lately, the weightiest first (D-545).
    fn explain(&mut self, eyes: &Eyes<'_>) -> bool {
        let lot = self.used.values().sum::<usize>();
        let now = eyes.world.tick();
        let past = |one: Entity, other: Entity| self.past(eyes, (one, other), now);
        let found = self.almanac.insights(eyes, &past, lot);
        let fresh = found
            .into_iter()
            .filter(|it| !self.insights.contains(&it.about))
            // One that is nowhere cannot be shown: the next is told of.
            .filter_map(|it| Some((eyes.find(it.who)?.1, it)))
            .max_by_key(|(_, it)| (it.weight, it.about));
        let Some(((at, level), it)) = fresh else {
            return false;
        };
        let Insight {
            about,
            who,
            title,
            tone,
            lines,
            card,
            ..
        } = it;
        self.insights.push_back(about);
        let over = self.insights.len().saturating_sub(INSIGHTS);
        self.insights.drain(..over);
        self.used
            .entry((4, 0))
            .and_modify(|it| *it += 1)
            .or_insert(1);
        let lasts = lines.iter().map(|line| reading(line)).sum::<f32>().max(9.0);
        let event = Event {
            of: Of::Insight(about),
            who,
            other: Entity::NONE,
            when: now,
            amount: 0,
            at,
            level,
        };
        self.shown(&event);
        self.plain = 0;
        self.air(Shot {
            event,
            title: title.to_uppercase(),
            link: String::new(),
            lines,
            tone,
            names: Vec::new(),
            card: Some(card),
            stamp: None,
            breaking: false,
            lands: 0.0,
            tiles: 13.0,
            weight: 48,
            shake: 0.0,
            age: 0.0,
            lasts,
        });
        true
    }

    /// The way to another level it is on, or was till just now.
    #[must_use]
    pub fn travel(&self) -> Option<&Travel> {
        self.travel.as_ref()
    }

    /// How fast the world should go, of its own pace (D-544): slower while the
    /// view is on its way, and for a moment at a blow, so that nothing is
    /// missed.
    #[must_use]
    pub fn tempo(&self) -> f32 {
        self.tempo.clamp(SLOW, 1.0)
    }

    /// Lets the tempo follow where the view is on its way.
    fn paced(&mut self, passed: f32) {
        let shot = self.shot.as_ref();
        let to = shot.map(|shot| shot.event);
        let gliding = self.glide.as_ref().zip(to).map_or(1.0, |(glide, to)| {
            let far = (to.at.0 - glide.from.center.0).hypot(to.at.1 - glide.from.center.1);
            if glide.level != to.level {
                SLOW
            } else if far > ACROSS {
                SLOWER_ACROSS
            } else {
                1.0
            }
        });
        let struck = shot.is_some_and(|shot| shot.shake >= 0.6 && (0.8..2.0).contains(&shot.age));
        let wanted = gliding.min(if struck { AT_A_BLOW } else { 1.0 });
        self.tempo += (wanted - self.tempo) * (1.0 - (-7.0 * passed).exp());
    }

    /// Goes over to `shot`.
    fn air(&mut self, shot: Shot) {
        self.glide = self.camera.map(|(from, level)| {
            let (dx, dy) = (
                shot.event.at.0 - from.center.0,
                shot.event.at.1 - from.center.1,
            );
            let far = dx.hypot(dy);
            Glide {
                from,
                level,
                age: 0.0,
                lasts: if level == shot.event.level {
                    (0.9 + far / 22.0).min(2.6)
                } else {
                    DIVES
                },
                pull: if level == shot.event.level {
                    (far / 60.0).min(0.45)
                } else {
                    CLOSER
                },
            }
        });
        self.shot = Some(shot);
    }

    /// What is next, once what is on is over, or something cuts in.
    fn direct(&mut self, eyes: &Eyes<'_>, passed: f32) {
        let on = self.shot.as_ref();
        let over = on.is_none_or(|shot| shot.age >= shot.lasts);
        let weight = on.map_or(0, |shot| shot.weight);
        // What it began to say it says out, but for the gravest.
        let weighs = |at: usize| eyes.cast.stories.get(at).map_or(0, |it| it.weight);
        let mut waiting = self.waiting.iter();
        let grave =
            waiting.any(|(event, _)| matches!(event.of, Of::Story(at) if weighs(at) >= GRAVE));
        let held = on.is_none_or(|shot| {
            let said = shot.lines.first().map_or(0.0, |line| reading(line));
            shot.age >= if grave { HOLD } else { HOLD.max(said) }
        });
        self.looked += passed;
        if !over && (!held || self.looked < LOOKS) {
            return;
        }
        self.looked = 0.0;
        // Now and then, with nothing grave to tell, what lies behind it all.
        let quiet = self
            .waiting
            .iter()
            .all(|(event, _)| eyes.story(event).is_none_or(|story| story.weight < 60));
        // Nor while much is at stake somewhere.
        let scenes = eyes.scenes();
        let stakes = |event: &Event| eyes.scene(event).is_some_and(|(_, it)| it.weight >= STAKES);
        let quiet = quiet && !scenes.iter().any(stakes);
        let wait = INSIGHT_AFTER + self.used.len() % 2;
        if over && quiet && self.plain >= wait && self.explain(eyes) {
            return;
        }
        let on = self.shot.as_ref();
        let current = on.map(|shot| (shot.event.of, shot.event.who));
        // Told where it is now, not where it was when it happened.
        let waiting = self.waiting.iter().map(|&(event, _)| {
            let now = eyes.find(event.who).map(|(_, at)| at);
            let (at, level) = now.unwrap_or((event.at, event.level));
            Event { at, level, ..event }
        });
        let going = scenes.into_iter();
        let best = waiting
            .chain(going.filter(|event| Some((event.of, event.who)) != current))
            .map(|event| (self.worth(eyes, &event), event))
            .max_by_key(|&(worth, event)| (worth, std::cmp::Reverse(event.who.slot)));
        let Some((worth, event)) = best else {
            // Nothing goes on at all: time to look back.
            if over {
                self.recap(eyes, None);
            }
            return;
        };
        let cuts = worth >= weight.saturating_add(CUTS_IN);
        if !over && !cuts {
            return;
        }
        if over && self.quiet >= RECAP_AFTER && matches!(event.of, Of::Scene(_)) {
            self.recap(eyes, None);
            // Nothing to recall: on with what goes on.
            if self.quiet == 0 {
                return;
            }
        }
        self.waiting
            .retain(|(other, _)| (other.of, other.when) != (event.of, event.when));
        self.show(eyes, event, !over && matches!(event.of, Of::Story(_)));
    }

    /// Lets `passed` seconds go by: where the camera looks then, on a screen
    /// of `screen` pixels, and which level it shows.
    pub fn step(
        &mut self,
        eyes: &Eyes<'_>,
        passed: f32,
        screen: (f32, f32),
        drawn: Drawn<'_>,
    ) -> Option<(Camera, i32)> {
        let passed = passed.min(LONGEST_FRAME);
        self.age += passed;
        self.waiting.iter_mut().for_each(|(_, age)| *age += passed);
        self.waiting.retain(|(_, age)| *age < WAITS);
        self.almanac.count(eyes);
        self.shot.iter_mut().for_each(|shot| shot.age += passed);
        self.travel
            .iter_mut()
            .for_each(|travel| travel.age += passed);
        self.travel = self.travel.take().filter(|it| it.age < it.lasts + LANDED);
        let aired = self.shot.as_ref().map(|shot| shot.event);
        self.direct(eyes, passed);
        self.paced(passed);
        let (now, level) = self.camera?;
        // Off to another level with something new.
        let next = self.shot.as_ref().map(|shot| shot.event);
        if let Some(next) = next.filter(|next| {
            aired.is_none_or(|was| (was.of, was.who, was.when) != (next.of, next.who, next.when))
        }) {
            let way = way(eyes, (level, next.level), next.at, DIVES);
            let lands = if way.is_some() { DIVES + 0.7 } else { 0.0 };
            self.shot.iter_mut().for_each(|shot| shot.lands = lands);
            self.travel = way.or(self.travel.take());
        }
        let close = self.close;
        let shot = self.shot.as_mut()?;
        // Where those it is about are, or were last seen.
        let place = |entity: Entity| {
            let (holder, (at, level)) = eyes.find(entity)?;
            Some((drawn(holder).unwrap_or(at), level))
        };
        if let Some((at, level)) = place(shot.event.who) {
            (shot.event.at, shot.event.level) = (at, level);
        }
        let (at, on) = (shot.event.at, shot.event.level);
        // Which way it goes, and how fast; not when it is another, nor when it
        // was moved at once.
        let who = shot.event.who;
        let gone = self
            .seen
            .filter(|seen| seen.0 == who)
            .map(|(_, was)| (at.0 - was.0, at.1 - was.1));
        let gone = gone.filter(|gone| gone.0.hypot(gone.1) < 1.5);
        self.seen = Some((who, at));
        let share = 1.0 - (-3.0 * passed).exp();
        let heads = gone.map_or((0.0, 0.0), |gone| {
            (gone.0 / passed.max(1e-3), gone.1 / passed.max(1e-3))
        });
        self.speed.0 += (heads.0 - self.speed.0) * share;
        self.speed.1 += (heads.1 - self.speed.1) * share;
        let lead = |speed: f32| (speed * LEADS).clamp(-LEAD_MOST, LEAD_MOST);
        let other = Some(shot.event.other).filter(|&other| other != Entity::NONE);
        let (mut middle, mut tiles) = (at, shot.tiles);
        let called = |entity: Entity| name(eyes.world, eyes.inspect, entity);
        shot.names = if shot.title == eyes.cast.channel.to_uppercase() {
            Vec::new()
        } else {
            vec![(called(shot.event.who), at)]
        };
        let other = other.and_then(place).filter(|&(_, level)| level == on);
        let other = other.map(|(other, _)| other);
        shot.names
            .extend(other.map(|other| (called(shot.event.other), other)));
        // Both in view, if they are not too far apart for it.
        let apart = |other: &(f32, f32)| (other.0 - at.0).abs().max((other.1 - at.1).abs());
        if let Some(other) = other.filter(|other| apart(other) < 14.0) {
            middle = (f32::midpoint(at.0, other.0), f32::midpoint(at.1, other.1));
            tiles = tiles.max(apart(&other) + 6.0);
        }
        // It creeps closer while it looks; and, at something that matters or
        // that is funny, jumps closer all at once (D-546).
        let creep = 1.0 - 0.08 * (shot.age / shot.lasts.max(1.0)).min(1.5);
        let jumps = shot.stamp.is_some() && matches!(shot.tone, Tone::Tense | Tone::Funny);
        let jumped = ((shot.age - shot.lands - 2.2) / 0.16).clamp(0.0, 1.0);
        let creep = creep * if jumps { 1.0 - 0.2 * jumped } else { 1.0 };
        let tiles = (tiles * creep / close).max(3.0);
        let zoom = (screen.1 / tiles).min(screen.0 / (tiles * 0.75));
        // Beside its picture on a wide screen, under it on a tall one.
        let beside = match (&shot.card, screen.0 > screen.1) {
            (None, _) => (0.0, 0.0),
            (Some(_), true) => (screen.0 / zoom * 0.17, 0.0),
            (Some(_), false) => (0.0, screen.1 / zoom * -0.12),
        };
        let target = Camera {
            // Over the words along the foot, and ahead of one that walks.
            center: (
                middle.0 + 0.5 + beside.0 + lead(self.speed.0),
                middle.1 + 0.5 + tiles * 0.07 + beside.1 + lead(self.speed.1),
            ),
            zoom,
        };
        let (camera, shown) = match self.glide.as_mut() {
            Some(glide) => {
                glide.age += passed;
                let along = (glide.age / glide.lasts).clamp(0.0, 1.0);
                let camera = glided(glide.from, target, along, glide.pull);
                let shown = if along < 0.5 { glide.level } else { on };
                if along >= 1.0 {
                    self.glide = None;
                }
                (camera, shown)
            }
            // It took the stairs: after it, through the dark.
            None if on != level => {
                self.glide = Some(Glide {
                    from: now,
                    level,
                    age: 0.0,
                    lasts: DIVES * 0.75,
                    pull: CLOSER,
                });
                self.travel = way(eyes, (level, on), at, DIVES * 0.75);
                (now, level)
            }
            None => (toward(now, target, passed), on),
        };
        self.camera = Some((camera, shown));
        Some((shaken(camera, shot.shake, shot.age), shown))
    }

    /// Where it looks, and on which level.
    #[must_use]
    pub fn camera(&self) -> Option<(Camera, i32)> {
        self.camera
    }

    /// How dark the view is, from none to all: while it goes from one level
    /// to another, and as the channel comes on.
    #[must_use]
    pub fn dark(&self) -> f32 {
        let level = self.shot.as_ref().map(|shot| shot.event.level);
        self.glide.as_ref().map_or(0.0, |glide| {
            // The level it leaves, in the first half, and the one it comes
            // to are told apart by the one it left.
            if Some(glide.level) == level {
                return 0.0;
            }
            let along = (glide.age / glide.lasts).clamp(0.0, 1.0);
            ((0.3 - (along - 0.5).abs()) / 0.12).clamp(0.0, 1.0)
        })
    }

    /// Where the view is: its level, and the name of the place, if it has
    /// one.
    #[must_use]
    pub fn where_(&self, eyes: &Eyes<'_>) -> String {
        self.camera.map_or_else(String::new, |(camera, level)| {
            Self::named(eyes, camera, level)
        })
    }

    /// See [`Self::where_`]: what `camera` looks at on `level`.
    fn named(eyes: &Eyes<'_>, camera: Camera, level: i32) -> String {
        let place = eyes.place(camera.center, level);
        let under = if level == 0 {
            "the surface".to_string()
        } else {
            format!("level {level}")
        };
        place.map_or(under.clone(), |place| {
            format!("{} - {under}", sentence(&place))
        })
    }
}

/// The way from the level `from` to `to`, `at` there, taking `lasts` seconds;
/// none, if they are one.
fn way(eyes: &Eyes<'_>, (from, to): (i32, i32), at: (f32, f32), lasts: f32) -> Option<Travel> {
    (from != to).then(|| Travel {
        from,
        to,
        age: 0.0,
        lasts,
        place: eyes
            .place(at, to)
            .map_or(String::new(), |place| sentence(&place)),
    })
}

/// `from` on its way to `to`, `along` of it, slow at both ends, and drawn
/// back by `pull` in the middle.
fn glided(from: Camera, to: Camera, along: f32, pull: f32) -> Camera {
    let s = along * along * (3.0 - 2.0 * along);
    let between = |a: f32, b: f32| a + (b - a) * s;
    let back = 1.0 - pull * (std::f32::consts::PI * s).sin();
    Camera {
        center: (
            between(from.center.0, to.center.0),
            between(from.center.1, to.center.1),
        ),
        zoom: between(from.zoom.ln(), to.zoom.ln()).exp() * back,
    }
}

/// `now`, `passed` seconds nearer `target`, as if on a loose string.
fn toward(now: Camera, target: Camera, passed: f32) -> Camera {
    let share = 1.0 - (-3.5 * passed).exp();
    Camera {
        center: (
            now.center.0 + (target.center.0 - now.center.0) * share,
            now.center.1 + (target.center.1 - now.center.1) * share,
        ),
        zoom: now.zoom * (target.zoom / now.zoom).powf(share),
    }
}

/// `camera` shaken by `hard`, `age` seconds after the blow.
fn shaken(camera: Camera, hard: f32, age: f32) -> Camera {
    // Once it is there, for a second or so.
    let since = age - 1.0;
    if hard <= 0.0 || !(0.0..1.6).contains(&since) {
        return camera;
    }
    let swing = hard * 0.35 * (-2.5 * since).exp();
    Camera {
        center: (
            camera.center.0 + swing * (since * 47.0).sin(),
            camera.center.1 + swing * (since * 61.0).cos(),
        ),
        ..camera
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Shot {
        /// A shot that says `lines`, on for `age` seconds.
        pub(crate) fn of(tone: Tone, lines: &[&str], age: f32) -> Self {
            Self {
                event: Event {
                    of: Of::Scene(0),
                    who: Entity::NONE,
                    other: Entity::NONE,
                    when: 0,
                    amount: 0,
                    at: (0.0, 0.0),
                    level: 0,
                },
                title: "A TITLE".into(),
                link: "Meanwhile".into(),
                card: None,
                stamp: None,
                breaking: false,
                lands: 0.0,
                lines: lines.iter().map(ToString::to_string).collect(),
                tone,
                names: vec![("Dorna".into(), (0.0, 0.0))],
                tiles: 9.0,
                weight: 0,
                shake: 0.0,
                age,
                lasts: 20.0,
            }
        }
    }

    impl Director {
        /// A director with `shot` on, looking at its middle.
        pub(crate) fn airing(shot: Shot) -> Self {
            Self {
                camera: Some((
                    Camera {
                        center: (0.5, 0.5),
                        zoom: 30.0,
                    },
                    0,
                )),
                shot: Some(shot),
                tempo: 1.0,
                age: 5.0,
                ..Self::default()
            }
        }
    }

    #[test]
    fn how_long_ago_a_thing_was_is_said_in_words() {
        let said = |seconds: u64| ago(1_000_000 + seconds * 15, 1_000_000, 15);
        assert_eq!(said(0), "just now");
        assert_eq!(said(60), "a minute ago");
        assert_eq!(said(300), "5 minutes ago");
        assert_eq!(said(7200), "long ago");
    }

    #[test]
    fn a_shot_says_its_lines_one_after_another() {
        assert_eq!(Shot::of(Tone::Plain, &[], 3.0).line().0, "");
        let at = |age| {
            Shot::of(Tone::Plain, &["one", "two"], age)
                .line()
                .0
                .to_string()
        };
        assert_eq!(
            (at(0.0), at(3.0), at(30.0)),
            ("one".into(), "two".into(), "two".into())
        );
    }
}

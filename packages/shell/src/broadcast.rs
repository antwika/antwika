//! The world told as it happens (D-540, D-541): alerts of what is out of
//! the ordinary, and a channel that shows the world as live television.
//! What is worth telling, and in which words, the game's appearance says
//! (`Broadcast`); here a [`Director`] picks what to show of it, one thing
//! after another, so that whoever watches can follow: it stays with those
//! it has shown, goes back to them, and says what they have been through.
//! Nothing here needs a window; it is told how much time has passed.

mod bonds;
mod bouts;
mod cut;
mod plan;

use crate::card::{Card, Search, Since};
use crate::insight::{About, Almanac, Insight};
use crate::sheet::{column, locate, name, named, told};
use antwika_domain::entity::Entity;
use antwika_domain::world::World;
use antwika_render_wgpu::appearance::{Broadcast, Burst, Happening, Inspect, Spread, Story, Tone};
use antwika_render_wgpu::camera::Camera;
use antwika_render_wgpu::tongue::{fill, say, settle};
use bonds::Bond;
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
    pub(crate) fn find(&self, entity: Entity) -> Option<(Entity, crate::sheet::Place)> {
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
                // What nobody has seen is not told of (D-607).
                (self.ours(who) || self.lit((at, level))).then_some(())?;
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

    /// Whether `at` on its level lies under no fog: what nobody has found is neither
    /// shown nor spoken of (D-607).
    pub(crate) fn lit(&self, (at, level): ((f32, f32), i32)) -> bool {
        self.known((at.0.round() as i32, at.1.round() as i32), level)
    }

    /// Whether `who` is one of the people there, whom everybody knows of.
    fn ours(&self, who: Entity) -> bool {
        let people = self.cast.people.as_ref();
        people.is_none_or(|people| {
            let not = people
                .without
                .iter()
                .any(|of| of != "Dead" && self.has(of, who.slot));
            self.has(&people.with, who.slot) && !not
        })
    }

    /// Whether `who` is dead: it does, thinks and wants nothing any more, whatever it
    /// was about when it died (D-621).
    pub(crate) fn dead(&self, who: Entity) -> bool {
        self.has("Dead", who.slot)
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
                let over = scene.when.0 != "Dead" && self.has("Dead", slot);
                if over
                    || !scene.also.iter().all(|also| holds(also, slot))
                    || scene
                        .without
                        .iter()
                        .any(|component| self.has(component, slot))
                {
                    continue;
                }
                let who = self.world.entities().entity_at(slot);
                let found = who.and_then(|who| Some((who, self.find(who)?.1)));
                let found = found.filter(|(who, place)| self.ours(*who) || self.lit(*place));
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
        let quotes = self.cast.quotes.as_ref().filter(|_| !self.dead(who))?;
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
            // Which place for work was built (D-575).
            .replace(
                "{shop}",
                &self.shop_name(u32::try_from(event.amount).unwrap_or(0)),
            )
            .replace(
                "{ago}",
                &ago(self.world.tick(), event.when, self.cast.clock),
            );
        let mut filled = if filled.contains("{other}") {
            filled.replace("{other}", &called(event.other))
        } else {
            filled
        };
        // Who gave what to whom, in a trade (D-575).
        if let Some(deal) = self.traded(event) {
            filled = filled
                .replace("{ware}", &deal.ware.1)
                .replace("{pays}", &deal.pays.1)
                .replace("{seller}", &self.called(deal.seller));
        }
        // What more it names, each if it is so of whom it is of (D-554).
        while let Some((before, rest)) = filled.split_once('{') {
            let (key, after) = rest.split_once('}')?;
            filled = format!("{before}{}{after}", self.fact(key, event.who)?);
        }
        // One of a thing as one.
        Some(sentence(&filled).replace(" 1 votes", " 1 vote"))
    }
}

/// `name` as one of its kind already spoken of: one with no name of its own
/// is `the` one.
fn definite(name: &str) -> String {
    let own = name.starts_with("the ") || name.starts_with(char::is_uppercase);
    if own {
        name.into()
    } else {
        fill("the {name}", &[("name", name)])
    }
}

/// Where a level is, in words.
fn whereabouts(level: i32) -> String {
    if level == 0 {
        say("up on the surface")
    } else {
        fill("down on level {level}", &[("level", &level.to_string())])
    }
}

/// `recap` as it is said in the middle of a sentence.
pub(crate) fn amid(recap: String) -> String {
    match recap.strip_prefix("A ") {
        Some(rest) => format!("a {rest}"),
        None => recap,
    }
}

/// `text`, each of its sentences with its first letter a capital, and its endings as its
/// words ask, in a language that has such.
pub(crate) fn sentence(text: &str) -> String {
    let capital = |text: &str| {
        let mut characters = text.chars();
        characters.next().map_or_else(String::new, |first| {
            first.to_uppercase().chain(characters).collect()
        })
    };
    let text = [". ", "? ", "! "]
        .iter()
        .fold(text.to_string(), |text, end| {
            let parts: Vec<String> = text.split(end).map(capital).collect();
            parts.join(end)
        });
    settle(text)
}

/// `many` as one counts to it: third, 21st.
fn nth(many: usize) -> String {
    const FIRST: [&str; 10] = [
        "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth",
        "tenth",
    ];
    let word = many.checked_sub(1).and_then(|at| FIRST.get(at));
    word.map_or_else(
        || {
            let end = match (many % 100, many % 10) {
                (11..=13, _) => "th",
                (_, 1) => "st",
                (_, 2) => "nd",
                (_, 3) => "rd",
                _ => "th",
            };
            fill(&format!("{{many}}{end}"), &[("many", &many.to_string())])
        },
        |word| say(word),
    )
}

/// How long before `now` the tick `when` was, at `clock` ticks a second.
pub(crate) fn ago(now: u64, when: u64, clock: u32) -> String {
    let seconds = now.saturating_sub(when) / u64::from(clock.max(1));
    match seconds {
        0..=20 => say("just now"),
        21..=89 => say("a minute ago"),
        90..=3599 => {
            let minutes = (seconds + 30) / 60;
            fill(
                "{minutes} minutes ago",
                &[("minutes", &minutes.to_string())],
            )
        }
        _ => say("long ago"),
    }
}

/// A text that names nothing.
fn as_it_is(text: &str) -> Option<String> {
    Some(text.to_string())
}

/// One of the pictures of `it`, the `turn`th, with no more than two of its lines: the
/// first, and another of them in its turn.
fn one_piece(mut it: Insight, turn: usize) -> Insight {
    let mut pages = vec![(0, it.card)];
    pages.append(&mut it.more);
    let (from, card) = pages.swap_remove(turn % pages.len());
    let next = pages.iter().map(|page| page.0).filter(|at| *at > from);
    let to = next.min().unwrap_or(it.lines.len());
    let mut lines: Vec<String> = it.lines.drain(from..to).collect();
    if lines.len() > 2 {
        let other = 1 + turn / 2 % (lines.len() - 1);
        lines = vec![lines.swap_remove(0), lines.swap_remove(other - 1)];
    }
    Insight { card, lines, ..it }
}

/// The most lines a report has.
const SAYS: usize = 3;

/// How long it takes to read `text` at ease, in seconds, and to look at what it is on
/// (D-683): the same whatever goes on.
pub(crate) fn reading(text: &str) -> f32 {
    (1.3 + antwika_gui::cells(text) as f32 * 0.055).max(2.4)
}

/// How long the last word said of a thing stays, for one to take it in, and how long a
/// thing is on at the least, in seconds.
const BREATH: f32 = 1.0;
const ON: f32 = 5.5;
/// The most lines there are on one thing.
const TOLD: usize = 3;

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
    /// The tones of those come since last asked, to be heard (D-705).
    fresh: Vec<Tone>,
}

impl Alerts {
    /// The tones of the alerts come since this was last asked, and forgets
    /// them: to be heard (D-705).
    pub fn fresh(&mut self) -> Vec<Tone> {
        std::mem::take(&mut self.fresh)
    }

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
            self.fresh.push(story.tone);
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

/// What one is making, as it was last looked at (D-563).
#[derive(Clone, Debug, PartialEq)]
struct Making {
    who: Entity,
    kind: u32,
    takes: Vec<(u32, u32)>,
    done: u16,
    had: i64,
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
    /// The pictures that come after it, each from which line on (D-554).
    pub more: Vec<(usize, Card)>,
    /// Whether it is told away from the colony, which waits meanwhile.
    pub studio: bool,
    /// What pops up over the one it shows, as it begins (D-546).
    pub stamp: Option<String>,
    /// Whether it cut in on another.
    pub breaking: bool,
    /// How long till the view is there, in seconds, from another level: what
    /// pops up and its picture wait for it.
    pub lands: f32,
    /// The map laid over the level it shows, by its place among them, and the
    /// kind of thing held up over whom it is of (D-563).
    pub heat: Option<usize>,
    pub gift: Option<u32>,
    /// What has changed in each of its pictures since it was last shown.
    pub since: Vec<Since>,
    /// For how many seconds of play what its first line is on goes on yet, if
    /// that is known (D-585).
    runs: Option<f32>,
    /// Whether where it is was seen before it was spoken of.
    pub stood: bool,
    /// What the one it is of feels, by the names of drawings; and who saw it, and
    /// has what to say to that (D-587).
    pub feels: Vec<String>,
    pub gasp: Option<(Entity, String)>,
    /// How many tiles high the view is.
    tiles: f32,
    weight: i32,
    shake: f32,
    /// How much blood there is in it: none, or up to one and more (D-603).
    pub gore: f32,
    /// How long it has been on, and how long it stays, in seconds.
    pub age: f32,
    lasts: f32,
}

impl Shot {
    /// Whether it is something to shout about.
    #[must_use]
    pub fn loud(&self) -> bool {
        self.weight >= 50
    }

    /// The words on now, and for how long they have been.
    #[must_use]
    pub fn line(&self) -> (&str, f32) {
        let (at, age) = self.at();
        (self.lines.get(at).map_or("", String::as_str), age)
    }

    /// Which of its lines is on, and for how long it has been.
    fn at(&self) -> (usize, f32) {
        let mut age = self.age;
        for (at, line) in self.lines.iter().enumerate() {
            let last = at.saturating_add(1) == self.lines.len();
            if last || age < reading(line) {
                return (at, age);
            }
            age -= reading(line);
        }
        (0, age)
    }

    /// The picture on now, for how long it has been, and which of how many it
    /// is.
    #[must_use]
    pub fn page(&self) -> Option<(&Card, f32, (usize, usize))> {
        let first = self.card.as_ref()?;
        let (on, _) = self.at();
        let past = self.more.iter().rposition(|(from, _)| *from <= on);
        let many = self.more.len() + 1;
        let Some(at) = past else {
            return Some((first, self.age, (0, many)));
        };
        let (from, card) = &self.more[at];
        let before = self.lines.iter().take(*from).map(|line| reading(line));
        Some((card, self.age - before.sum::<f32>(), (at + 1, many)))
    }

    /// The search for a way it shows, if it shows one (D-631).
    #[must_use]
    pub fn search(&self) -> Option<&Search> {
        match &self.card {
            Some(Card::Search { search, .. }) => Some(search),
            _ => None,
        }
    }

    /// Whether the world waits for one to find its way: then it walks it.
    fn seeks(&self) -> bool {
        self.search().is_some() && Search::goes_on(self.age - self.lands)
    }

    /// How far the colony has made way for what is told away from it, from
    /// none to all.
    #[must_use]
    pub fn away(&self) -> f32 {
        if !self.studio {
            return 0.0;
        }
        let share = (self.age / ASIDE).min((self.lasts - self.age) / ASIDE);
        let share = share.clamp(0.0, 1.0);
        share * share * (3.0 - 2.0 * share)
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
    /// Whether it goes after one it is with: that is told of in small.
    pub follows: bool,
}

/// How long the way to another level takes, in seconds, how much closer the
/// view goes on it, and how long it is told of once there.
const DIVES: f32 = 1.6;
const CLOSER: f32 = -0.45;
const LANDED: f32 = 1.0;
/// How long the colony takes to make way for what is told away from it.
const ASIDE: f32 = 0.35;
/// How fast the world goes meanwhile, and while the view goes far across a
/// level, as many tiles as this; and at a blow.
const SLOW: f32 = 0.3;
const SLOWER_ACROSS: f32 = 0.55;
const ACROSS: f32 = 9.0;
const AT_A_BLOW: f32 = 0.4;
/// For how many seconds of play the same of the same one is no news.
const AGAIN: u64 = 300;
/// How near one must be to have seen a thing, in tiles.
const SEES: f32 = 9.0;
/// How long a line more on what goes on takes, about, in seconds.
const MORE: f32 = 4.0;
/// How slow the world goes at the most, for what a line is on to last as long as
/// the line does.
const STRETCHES: f32 = 0.55;
/// How many others are told of between two that tell of what is new.
const PASSED: usize = 9;
/// How many insights it remembers, not to tell of the same again.
const INSIGHTS: usize = 12;
/// For how many seconds of play what one's reasons are is not told again.
const REASONED: u64 = 420;
/// How far ahead of one that walks it looks, in seconds of its way, and the
/// most, in tiles: hardly more than it lags behind by its easing, some 0.3 s.
/// And how fast it takes up a new way, as a share a second: slowly, or it
/// sways at each turn, which made whoever watched sick (D-548).
const LEADS: f32 = 0.45;
const LEAD_MOST: f32 = 1.4;
const TURNS: f32 = 1.0;

/// How far the engine is ahead of what the channel shows, in seconds of play
/// (D-550): as long as a part of the show is, and a little more.
pub const DELAY: u32 = 45;
/// How long a story waits to be told, in seconds: it may be a part's length.
const WAITS: f32 = 90.0;
/// How many shots it remembers, to vary what it shows; and how many
/// stories, to go back to.
const VARIES: usize = 6;
const REMEMBERS: usize = 1200;

/// What is shown again once it is told (D-581, D-587): what, and in which tone;
/// when the last was over; and, while it is on, how it goes.
#[derive(Clone, Debug, Default)]
struct Replay {
    of: Option<(Event, Tone)>,
    last: Option<f32>,
    on: Option<Again>,
}

/// Something being shown again: for how long it has been this time, from which
/// tick to which, which time it is of how many, what is said to that, and the tick
/// it goes on from after.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Again {
    pub(crate) age: f32,
    from: u64,
    until: u64,
    pub(crate) time: usize,
    pub(crate) times: usize,
    pub(crate) told: String,
    then: u64,
}

/// How long before and after it what is shown again begins and ends, in seconds
/// of play; how fast it goes and how many tiles high it is seen, once, or, the
/// second time there is, nearer and slower (D-606).
const AROUND: (f32, f32) = (1.2, 1.3);
const SLOWLY: (f32, f32) = (0.5, 5.0);
const NEARER: (f32, f32) = (0.4, 3.4);

impl Again {
    /// One that is on for `age` seconds, for the `time`th time of `times`.
    #[cfg(test)]
    pub(crate) fn of(age: f32, time: usize, times: usize) -> Self {
        Self {
            age,
            from: 0,
            until: 0,
            time,
            times,
            told: "ONE MORE TIME!".into(),
            then: 0,
        }
    }

    /// How fast it goes, and how many tiles high it is seen.
    fn looks(&self) -> (f32, f32) {
        if self.time == 0 { SLOWLY } else { NEARER }
    }
}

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
    /// When each text was used last, by how many were used before it: whichever
    /// was used the longest ago is used next (D-555).
    used: BTreeMap<String, usize>,
    /// What the draws begin with, another each time it is turned on.
    seed: u32,
    /// The report that is to come next, a story having asked for it (D-554).
    owes: String,
    /// The place found that is to be walked through, and what is left of a walk
    /// (D-564); and what the one it is with is making, how far along, and how
    /// many of it there were before.
    /// How each it was with was when it left it: when, its mood and what it was
    /// worth (D-568); and how the colony was governed when that was last told.
    left: BTreeMap<Entity, (u64, i64, i64)>,
    governed: String,
    /// The figures of each picture shown, and when that was (D-565).
    figures: BTreeMap<String, (u64, Vec<(String, i64)>)>,
    /// What is shown again, or is to be (D-581).
    replay: Replay,
    /// The first and the last tick that can be shown; what is to be said once a
    /// moment has come; the cut to another moment it is at; and what has been
    /// told, or is about to be (D-585).
    reel: Option<(u64, u64)>,
    cue: Option<cut::Cue>,
    splice: Option<cut::Splice>,
    aired: BTreeSet<(Of, Entity, u64)>,
    /// How many seconds of play it last cut back, or on, if nothing was said
    /// since.
    leapt: f32,
    /// Whom it spoke of last.
    spoke: Option<Entity>,
    /// Who are on each side of the fights to come, by what is told of each; the one
    /// that is to be opened as a bout, or is; and when the last was (D-589).
    bills: BTreeMap<(Entity, u64), bouts::Sides>,
    bout: Option<bouts::Opens>,
    opened: Option<f32>,
    /// Who have come into which fight since it was opened, and when it last told of that
    /// (D-690); and when it last had one counted, and the colony (D-685).
    joins: bouts::Joins,
    counted: Option<f32>,
    summed: Option<f32>,
    /// What whom it goes on to has to do with whom it was with, and who that was.
    bond: Option<(Bond, Entity)>,
    /// On which level whom it is with was last, and for how long it has been there.
    steady: (i32, f32),
    found: Option<Entity>,
    walk: VecDeque<crate::deeper::Stopover>,
    making: Option<Making>,
    /// When it last told of something made, not to do little else.
    cheered: Option<u64>,
    /// What it is on, and stays with; what is to come; those it stayed with,
    /// the newest last; the last of them, and with whom; and how many.
    part: Option<plan::Part>,
    coming: plan::Coming,
    led: VecDeque<Entity>,
    last: (Entity, Entity),
    parts: usize,
    /// After how many of them it last showed how the game itself works.
    revealed: usize,
    looked: f32,
    camera: Option<(Camera, i32)>,
    glide: Option<Glide>,
    /// Its way to another level, if it is on one or just was.
    pub(crate) travel: Option<Travel>,
    /// The world counted over time, for what lies behind it (D-545).
    pub almanac: Almanac,
    /// How long it has waited for anything to go on at all.
    watched: f32,
    /// The last thought told, not to tell of it again.
    quoted: Option<String>,
    /// How many shots there were, and the insights told lately, each with whom
    /// it was of, if with one.
    plain: usize,
    insights: VecDeque<(About, Entity)>,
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
    /// What a part of the place is for, written over it now and then (D-617).
    hints: crate::zones::Hints,
    /// How large what it is seen on is, in pixels.
    screen: (f32, f32),
}

impl Director {
    /// The channel turned on, looking as `camera` does on `level`: what has
    /// been told of `eyes`' world till now it knows of already.
    #[must_use]
    pub fn new(eyes: &Eyes<'_>, camera: Camera, level: i32) -> Self {
        let mut director = Self {
            camera: Some((camera, level)),
            close: 1.0,
            hints: crate::zones::Hints::default(),
            screen: (1280.0, 720.0),
            tempo: 1.0,
            seed: crate::vary::mixed(eyes.world.tick() as u32),
            ..Self::default()
        };
        // All there is in the colony's book: what there is to recall.
        let now = eyes.world.tick();
        let past = eyes.events(0, now);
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

    /// How many were on before it.
    pub(crate) fn nth(&self) -> usize {
        self.plain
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
            if !alike && self.news(eyes, event) {
                self.waiting.push((*event, 0.0));
            }
            self.remember(eyes, event);
        }
    }

    /// Whether `event` is worth telling: not told already, nor the same of the
    /// same one so soon again, unless it is grave.
    fn news(&self, eyes: &Eyes<'_>, event: &Event) -> bool {
        let alike = |(of, who, when): &(Of, Entity, u64)| {
            let near = event.when.abs_diff(*when);
            *of == event.of && (near < 60 || (*who == event.who && near == 0))
        };
        if self.aired.iter().any(alike) {
            return false;
        }
        // Nor what was before its death, once that is told: it is not shown about its day
        // again (D-684).
        let after = |&(of, who, when): &(Of, Entity, u64)| {
            let ends = eyes.story(&Event { of, ..*event });
            who == event.who && when > event.when && ends.is_some_and(|story| story.ends)
        };
        if self.aired.iter().any(after) {
            return false;
        }
        let since = event
            .when
            .saturating_sub(u64::from(eyes.cast.clock) * AGAIN);
        let again = self.log.iter().any(|shown| {
            (shown.event.of, shown.event.who) == (event.of, event.who)
                && (since..event.when).contains(&shown.event.when)
        });
        let story = eyes.story(event);
        !again || story.is_some_and(|story| story.weight >= plan::GRAVE)
    }

    fn remember(&mut self, eyes: &Eyes<'_>, event: &Event) {
        let Of::Story(at) = event.of else { return };
        let recap = eyes.cast.stories.get(at).map(|story| story.recap.as_str());
        let recap = recap.and_then(|recap| eyes.fill(recap, event));
        self.log.push(Shown {
            event: *event,
            recap: recap.map(amid).unwrap_or_default(),
            recalled: false,
        });
        let over = self.log.len().saturating_sub(REMEMBERS);
        self.log.drain(..over);
    }

    /// A number for the next draw: another each time a text was used.
    fn lot(&self) -> u32 {
        let used = u32::try_from(self.used.len()).unwrap_or(0);
        let last = self.used.values().max().copied().unwrap_or(0);
        crate::vary::mixed(self.seed ^ used.wrapping_mul(0x9e37) ^ (last as u32).rotate_left(16))
    }

    /// One of `lines`, as `fill` has it, of those it can fill (D-555): the one
    /// used the longest ago, of those never used any; and one of the many ways
    /// it leaves open.
    fn turn(&mut self, lines: &[String], fill: impl Fn(&str) -> Option<String>) -> Option<String> {
        let lot = self.lot();
        let mut order: Vec<(usize, u32, &String)> = (0_u32..)
            .zip(lines)
            .map(|(at, line)| {
                let used = self.used.get(line).copied().unwrap_or(0);
                (used, crate::vary::mixed(lot ^ at), line)
            })
            .collect();
        order.sort_unstable();
        let (line, told) = order
            .into_iter()
            .find_map(|(_, draw, line)| Some((line, fill(&crate::vary::varied(line, draw))?)))?;
        let next = self.used.values().max().copied().unwrap_or(0) + 1;
        self.used.insert(line.clone(), next);
        Some(told)
    }

    /// The show opens: what it is, and what has happened lately.
    fn open(&mut self, eyes: &Eyes<'_>) {
        let opening = self.turn(&eyes.cast.opening, as_it_is);
        self.recap(eyes, opening);
    }

    /// The story so far, over a wide view, after `opening`'s words or its
    /// own.
    fn recap(&mut self, eyes: &Eyes<'_>, opening: Option<String>) -> bool {
        let link = opening.is_none();
        let first = opening.or_else(|| self.turn(&eyes.cast.links.recap, as_it_is));
        let told = self.headlines().into_iter().take(3);
        let mut told: Vec<String> = told.map(|recap| format!("{}.", sentence(recap))).collect();
        told.reverse();
        if link && told.len() < 2 {
            return false;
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
        let lasts = lines.iter().map(|line| reading(line)).sum::<f32>() + BREATH;
        let lasts = lasts.max(ON);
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
            more: Vec::new(),
            studio: false,
            heat: None,
            gift: None,
            since: Vec::new(),
            stamp: None,
            breaking: false,
            lands: 0.0,
            runs: None,
            stood: false,
            feels: Vec::new(),
            gasp: None,
            tiles: 24.0,
            weight: 30,
            shake: 0.0,
            gore: 0.0,
            age: 0.0,
            lasts,
        });
        true
    }

    /// Puts `event` on, with what there is to say of it.
    fn show(&mut self, eyes: &Eyes<'_>, event: Event, cut: bool) -> Option<()> {
        let story = match event.of {
            Of::Story(at) => eyes.cast.stories.get(at).map(|it| {
                (
                    0, &it.title, it.tone, &it.say, it.tiles, it.weight, it.shake,
                )
            }),
            _ => None,
        };
        let scene = eyes
            .scene(&event)
            .map(|(_, it)| (1, &it.title, it.tone, &it.say, it.tiles, it.weight, 0));
        let (kind, title, tone, say, tiles, weight, shake) = story.or(scene)?;
        let mut lines: Vec<String> = Vec::new();
        lines.extend(self.turn(say, |line| eyes.fill(line, &event)));
        // How it comes to it, if not from the same one.
        let still = self.spoke == Some(event.who);
        let link = self.link(eyes, &event, cut, still);
        let last = self.lately.back().copied();
        let links = &eyes.cast.links;
        // With no time to look back while something is at stake.
        let calm = tone != Tone::Tense;
        // What lies behind it (D-545): what the two have been through, what may
        // have moved it, or why it is as it is.
        let deeper = self.deeper(eyes, &event, calm);
        let card = deeper.iter().any(|it| it.1).then(|| {
            let role = eyes.does(event.who.slot);
            eyes.profile(event.who, role)
        });
        // Who gives what to whom, while two deal (D-575).
        let deal = eyes.deal(event.who.slot).filter(|_| kind == 1);
        let deal = deal.or_else(|| eyes.traded(&event));
        let card = deal.map(|deal| deal.card(eyes, event.who.slot)).or(card);
        // And what more there is to tell of what it is at, and of itself
        // (D-554).
        // How long what it is at goes on yet; more is said of that only while it
        // does (D-585).
        let runs = self.runs(&event, eyes.world.tick(), eyes.cast.clock);
        let said = lines.iter().map(|line| reading(line)).sum::<f32>();
        let on = runs.is_none_or(|runs| runs >= said + MORE);
        if calm && on {
            let more = eyes.scene(&event).map_or(&[][..], |(_, it)| &it.more[..]);
            lines.extend(self.turn(more, |line| eyes.fill(line, &event)));
            if kind == 1 && deeper.is_empty() {
                lines.extend(self.turn(&eyes.cast.details, |line| eyes.fill(line, &event)));
            }
        }
        // Not in place of what a fight came to.
        let asks = |it: &&Story| !it.report.is_empty() && self.owes != plan::FIGHT;
        if let Some(story) = eyes.story(&event).filter(asks) {
            self.owes.clone_from(&story.report);
            if story.report == "found" {
                self.owes.clear();
                self.found = Some(event.other);
            }
        }
        let told = !deeper.is_empty();
        lines.extend(deeper.into_iter().map(|(line, _)| line));
        // What it has been through before, unless that was just told.
        // Not what is hardly over.
        let since = eyes
            .world
            .tick()
            .saturating_sub(u64::from(eyes.cast.clock) * 45);
        let before = self.log.iter().rev().find(|shown| {
            shown.event.who == event.who
                && shown.event.when <= since
                && !shown.recap.is_empty()
                && !shown.recalled
                && (shown.event.of, shown.event.when) != (event.of, event.when)
                && last.is_none_or(|(of, who, _)| of != shown.event.of || who != event.who)
        });
        // Once in a part (D-551).
        let once = self.part.as_ref().is_none_or(|part| !part.recalled);
        let before = before.filter(|_| calm && !told && once).cloned();
        if let Some(before) = before {
            self.part.iter_mut().for_each(|part| part.recalled = true);
            // Nor again, whatever else was the same.
            let same = self.log.iter_mut();
            same.filter(|shown| shown.recap == before.recap)
                .for_each(|shown| shown.recalled = true);
            let ago = ago(eyes.world.tick(), before.event.when, eyes.cast.clock);
            lines.extend(self.turn(&links.recall, |line| {
                let line = line.replace("{recap}", &before.recap);
                Some(sentence(&line.replace("{ago}", &ago)))
            }));
        }
        // Or, how often such has been before (D-568).
        let related = lines.len() < 4 && kind == 0;
        lines.extend(related.then(|| self.relates(eyes, &event)).flatten());
        // And what it makes of it, itself.
        let lately = eyes
            .world
            .tick()
            .saturating_sub(u64::from(eyes.cast.clock) * 40);
        lines.extend(
            calm.then_some(event.who)
                .and_then(|who| eyes.quote(who, lately))
                .filter(|quote| self.quoted.replace(quote.clone()).as_ref() != Some(quote))
                .map(|quote| format!("\"{quote}\"")),
        );
        lines.truncate(TOLD);
        self.fit(eyes, &mut lines);
        let lasts = lines.iter().map(|line| reading(line)).sum::<f32>() + BREATH;
        let lasts = lasts.max(ON);
        self.shown(&event);
        self.plain = self.plain.saturating_add(1);
        let stamps = eyes.cast.stamps.iter().find(|stamps| stamps.0 == tone);
        // Over what happened, and now and then over what goes on.
        let popping = kind == 0 || self.plain % 3 == 1;
        let stamps = stamps
            .filter(|_| popping)
            .map_or(&[][..], |stamps| &stamps.1[..]);
        // Of much blood it says another thing (D-603).
        let gore = gore(eyes, &event) / 100.0;
        let gory = Some(&eyes.cast.gory[..]).filter(|all| gore >= 0.3 && !all.is_empty());
        let stamp = self.turn(gory.unwrap_or(stamps), as_it_is);
        let own = eyes.story(&event).map_or(&[][..], |story| &story.feels);
        let feels = if own.is_empty() && popping {
            self.feeling(eyes, tone)
        } else {
            own.to_vec()
        };
        let gasp = (kind == 0).then(|| self.witness(eyes, &event, tone));
        self.air(Shot {
            event,
            title: title.to_uppercase(),
            link,
            lines,
            tone,
            names: Vec::new(),
            card,
            more: Vec::new(),
            studio: false,
            heat: None,
            gift: None,
            since: Vec::new(),
            stamp,
            breaking: cut,
            lands: 0.0,
            runs,
            stood: false,
            feels,
            gasp: gasp.flatten(),
            tiles: tiles as f32,
            weight,
            shake: shake as f32 / 100.0,
            gore,
            age: 0.0,
            lasts,
        });
        Some(())
    }

    /// The drawings that say what one feels at something of `tone`: another lot
    /// each time (D-587).
    fn feeling(&self, eyes: &Eyes<'_>, tone: Tone) -> Vec<String> {
        let lots = eyes.cast.variety.feels.iter().find(|it| it.0 == tone);
        let lots = lots.map_or(&[][..], |it| &it.1);
        let at = (self.lot() as usize).checked_rem(lots.len());
        at.map_or_else(Vec::new, |at| lots[at].clone())
    }

    /// Who saw `event`, the nearest by, or else the other it is of, and what that
    /// one has to say to it.
    fn witness(&mut self, eyes: &Eyes<'_>, event: &Event, tone: Tone) -> Option<(Entity, String)> {
        let people = eyes.people();
        let far = |at: (f32, f32)| (at.0 - event.at.0).hypot(at.1 - event.at.1);
        let near = people.iter().filter_map(|&slot| {
            let who = eyes.entity(slot);
            let (_, (at, level)) = eyes.find(who)?;
            let by = level == event.level && far(at) < SEES;
            (by && who != event.who && who != event.other).then(|| (far(at), who))
        });
        let near = near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|it| it.1);
        let other = Some(event.other).filter(|other| people.contains(&other.slot));
        let who = near.or(other)?;
        let gasps = eyes.cast.variety.gasps.iter().find(|it| it.0 == tone);
        let told = self.turn(gasps.map_or(&[][..], |it| &it.1), as_it_is)?;
        Some((who, told))
    }

    /// What `event` is among all it remembers: the how manieth of its kind to
    /// happen to the same one, or, of a few, to anybody, and the last there was
    /// (D-568).
    fn relates(&mut self, eyes: &Eyes<'_>, event: &Event) -> Option<String> {
        let alike = |shown: &&Shown| {
            shown.event.of == event.of && shown.event.when < event.when && !shown.recap.is_empty()
        };
        let before: Vec<&Shown> = self.log.iter().filter(alike).collect();
        let own = before.iter().filter(|shown| shown.event.who == event.who);
        let own: Vec<&&Shown> = own.collect();
        let links = &eyes.cast.links;
        let (lines, many, last) = match own.last() {
            Some(last) => (&links.nth_who, own.len(), **last),
            None => (&links.nth_kind, before.len(), *before.last()?),
        };
        let last = last.clone();
        let ago = ago(eyes.world.tick(), last.event.when, eyes.cast.clock);
        self.turn(lines, |line| {
            let line = line.replace("{nth}", &nth(many + 1));
            let line = line.replace("{recap}", &last.recap).replace("{ago}", &ago);
            eyes.fill(&line, event)
        })
    }

    /// How it comes to `event`: cutting in, on with the same one, back to one
    /// it has been with, on another level, or elsewhere.
    fn link(&mut self, eyes: &Eyes<'_>, event: &Event, cut: bool, still: bool) -> String {
        let links = &eyes.cast.links;
        let level = self.camera.map_or(event.level, |(_, level)| level);
        // With no new part begun, it may be of another it has to do with.
        let lead = self.part.as_ref().map(|part| part.lead);
        let both = lead.filter(|&lead| lead != event.who && lead == event.other);
        let bond = self.bond.take().or(both.map(|lead| (Bond::Too, lead)));
        let (bond, from) = bond.unwrap_or((Bond::Far, Entity::NONE));
        let tied = match bond {
            Bond::Too => &links.too,
            Bond::Kin => &links.kin,
            Bond::Dear => &links.dear,
            Bond::Foe => &links.foe,
            _ => &Vec::new(),
        };
        let from = match from {
            Entity::NONE => String::new(),
            from => definite(&eyes.called(from.slot)),
        };
        let met = self.met.contains(&event.who);
        // Back by more than is noticed, or on with the same one: that is said
        // (D-585).
        let leapt = std::mem::take(&mut self.leapt);
        let ways = [
            (leapt < -3.0 && !links.earlier.is_empty(), &links.earlier),
            (cut, &links.breaking),
            (
                leapt > 4.0 && still && !links.later.is_empty(),
                &links.later,
            ),
            (still, &links.still),
            // What it has to do with the last, if anything (D-684).
            (!tied.is_empty(), tied),
            (met, &links.back),
            (event.level != level, &links.level),
            (bond == Bond::Near && !links.near.is_empty(), &links.near),
        ];
        let said = ways.iter().find(|way| way.0);
        let said = said.map_or(&links.else_, |way| way.1);
        self.turn(said, |link| {
            eyes.fill(&link.replace("{from}", &from), event)
        })
        .unwrap_or_default()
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
        let lot = self.lot() as usize;
        let says = &eyes.cast.analysis;
        let now = eyes.world.tick();
        let mut lines = Vec::new();
        let past = self.past(eyes, (event.who, event.other), event.when);
        if let Some((recap, ago)) = past.filter(|_| calm) {
            let before = self.turn(&says.before, |line| {
                let line = line.replace("{recap}", &recap).replace("{ago}", &ago);
                Some(sentence(&line))
            });
            lines.extend(before.map(|line| (line, false)));
        }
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
    /// Of `whom`, if given: what is between it and others, its family, what the
    /// court had to do with it.
    fn explain(&mut self, eyes: &Eyes<'_>, whom: Option<Entity>) -> bool {
        let lot = self.lot() as usize;
        let now = eyes.world.tick();
        let past = |one: Entity, other: Entity| self.past(eyes, (one, other), now);
        let found = match whom {
            Some(whom) => self.almanac.insights_of(eyes, &past, lot, whom),
            None => self.almanac.insights(eyes, &past, lot),
        };
        let of = whom.unwrap_or(Entity::NONE);
        let bonds = self.bonds(eyes);
        let fresh = found
            .into_iter()
            .filter(|it| !self.insights.contains(&(it.about, of)))
            // Of one after another, not each time the same kind: they are of
            // one family, as often as not.
            .filter(|it| {
                let mut lately = self.insights.iter().rev().take(2);
                !lately.any(|(about, _)| *about == it.about)
            })
            // Over the one it is with; and what is of nobody, over whoever
            // it was with last, so that the view need not go anywhere.
            .map(|it| {
                let last = Some(self.last.0).filter(|&last| eyes.find(last).is_some());
                let ones = matches!(it.about, About::Ties | About::Family | About::Court);
                let who = whom.or(last.filter(|_| !ones)).unwrap_or(it.who);
                Insight { who, ..it }
            })
            // One that is nowhere cannot be shown: the next is told of. And not
            // always the weightiest.
            .filter_map(|it| Some((eyes.find(it.who)?.1, it)))
            // Sooner of one that has to do with whom it was with (D-684).
            .max_by_key(|(place, it)| {
                let bond = bonds.of((it.who, Entity::NONE), *place).worth().min(0);
                (it.weight + self.whim(it.about, lot) + bond, it.about)
            });
        let Some((place, it)) = fresh else {
            return false;
        };
        self.present(eyes, it, of, place);
        true
    }

    /// How much more or less `about` weighs this time.
    fn whim(&self, about: About, lot: usize) -> i32 {
        let salt = self.insights.iter().filter(|(it, _)| *it == about).count();
        let of = format!("{about:?}");
        let of = of.bytes().fold(lot as u32, |sum, byte| {
            sum.wrapping_mul(31).wrapping_add(u32::from(byte))
        });
        let again = i32::try_from(salt).unwrap_or(0) * 9;
        i32::try_from(crate::vary::mixed(of) % 14).unwrap_or(0) - again
    }

    /// Tells of the colony away from it, if there is anything new to tell of
    /// (D-554): what a story has asked for first, then what is new, then what
    /// was not told of for the longest.
    fn feature(&mut self, eyes: &Eyes<'_>) -> bool {
        // Not away from a fight (D-615); but, one being over, to what it came to, at once
        // (D-687).
        let counts = self.owes == plan::FIGHT;
        if self.brawls(eyes) || (self.fights(eyes) && !counts) {
            return false;
        }
        let lot = self.lot() as usize;
        let now = eyes.world.tick();
        let past = |one: Entity, other: Entity| self.past(eyes, (one, other), now);
        let owes = match self.owes.as_str() {
            "works" => Some(About::Works),
            "polity" => Some(About::Polity),
            plan::FIGHT => Some(About::Fight),
            _ => None,
        };
        let new = self.urgent(eyes);
        let mut lately = self.insights.iter().rev().take(3).map(|it| it.0);
        let lately: Vec<About> = lately.by_ref().collect();
        let told = |about: About| {
            let asked = owes == Some(about) || (new && about == About::Works);
            // A fight only while it is news: as it is over (D-687).
            !asked && (about == About::Fight || lately.contains(&about))
        };
        let found = self.almanac.reports(eyes, &past, lot);
        // How it is governed, only if that is another than when last told of.
        let governs = |it: &Insight| format!("{:?}{:?}", it.card, it.more);
        let same = |it: &Insight| it.about == About::Polity && governs(it) == self.governed;
        let found = found.into_iter().filter(|it| !told(it.about) && !same(it));
        let next = found
            .filter_map(|it| Some((eyes.find(it.who)?.1, it)))
            .max_by_key(|(_, it)| {
                let asked = if owes == Some(it.about) { 100 } else { 0 };
                it.weight + asked + self.whim(it.about, lot)
            });
        self.owes.clear();
        let Some((place, it)) = next else {
            return false;
        };
        if it.about == About::Works {
            self.almanac.fresh.clear();
        }
        if it.about == About::Polity {
            self.governed = governs(&it);
        }
        self.present(eyes, it, Entity::NONE, place);
        true
    }

    /// Whether there is something to tell of away from the colony that will not
    /// wait: something new, or what a story asked for.
    fn urgent(&self, eyes: &Eyes<'_>) -> bool {
        let now = eyes.world.tick();
        let new = crate::report::news(&self.almanac, now, eyes.cast.clock);
        // A thing never made before waits its turn, if such was told of of late;
        // a place to make things in does not.
        let mut lately = self.insights.iter().rev().take(PASSED);
        let lately = lately.any(|(about, _)| *about == About::Works);
        let shop = |new| matches!(new, crate::report::Novel::Shop(_));
        !self.owes.is_empty() || new.is_some_and(|(new, _)| shop(new) || !lately)
    }

    /// Puts `it` on, of `of` alone if that is anybody, at the place whom it
    /// shows is.
    fn present(
        &mut self,
        eyes: &Eyes<'_>,
        it: Insight,
        of: Entity,
        (at, level): ((f32, f32), i32),
    ) {
        self.insights.push_back((it.about, of));
        let over = self.insights.len().saturating_sub(INSIGHTS);
        self.insights.drain(..over);
        let mut it = it;
        let since = self.compared(eyes, &mut it);
        // Short: who wants it all has the boards (D-603).
        // And away from the colony but one piece of it, another each time (D-608).
        // But of a fight all of it, page by page (D-687).
        if it.about == About::Fight {
            self.counted = Some(self.age);
            self.all_known();
        } else if it.studio {
            // The first of them, the first time: that is the news.
            let first = !self.used.contains_key(&format!("{:?}", it.about));
            let turn = self.used.values().max().copied().unwrap_or(0);
            it = one_piece(it, if first { 0 } else { turn });
        }
        if it.about != About::Fight {
            it.lines.truncate(SAYS);
            it.more.retain(|more| more.0 < SAYS);
        }
        // Another draw the next time.
        let next = self.used.values().max().copied().unwrap_or(0) + 1;
        self.used.insert(format!("{:?}", it.about), next);
        let read = it.lines.iter().map(|line| reading(line)).sum::<f32>();
        let lasts = (read + BREATH).max(ON) + if it.studio { ASIDE * 2.0 } else { 0.0 };
        // Long enough for what moves in it to come to its end (D-631).
        let lasts = match it.about {
            About::Search => lasts.max(8.5),
            About::Mind | About::Tick | About::Ports => lasts.max(7.0),
            _ => lasts,
        };
        // Told away from the colony, the view stays where it is.
        let (at, level) = match self.camera.filter(|_| it.studio) {
            Some((camera, on)) => (camera.center, on),
            None => (at, level),
        };
        let event = Event {
            of: Of::Insight(it.about),
            who: if it.studio { Entity::NONE } else { it.who },
            other: Entity::NONE,
            when: eyes.world.tick(),
            amount: 0,
            at,
            level,
        };
        self.shown(&event);
        // Something made is held up, and cheered at.
        let stamps = eyes.cast.stamps.iter().find(|stamps| stamps.0 == it.tone);
        let stamps = stamps.filter(|_| it.gift.is_some());
        let stamp = stamps.and_then(|stamps| self.turn(&stamps.1, as_it_is));
        self.air(Shot {
            event,
            title: it.title.to_uppercase(),
            link: String::new(),
            lines: it.lines,
            tone: it.tone,
            names: Vec::new(),
            card: Some(it.card),
            more: it.more,
            studio: it.studio,
            heat: it.heat,
            gift: it.gift,
            since,
            stamp,
            breaking: false,
            lands: 0.0,
            runs: None,
            stood: false,
            feels: Vec::new(),
            gasp: None,
            tiles: if it.heat.is_some() { 26.0 } else { 13.0 },
            weight: 48,
            shake: 0.0,
            gore: 0.0,
            age: 0.0,
            lasts,
        });
    }

    /// What has changed in each picture of `it` since it was last shown (D-565),
    /// and, of the one it is told of, a line more: of the first with any change,
    /// what changed the most; keeps the figures for the next time.
    fn compared(&mut self, eyes: &Eyes<'_>, it: &mut Insight) -> Vec<Since> {
        let now = eyes.world.tick();
        // A minute at the least, for there to be anything to tell.
        let least = u64::from(eyes.cast.clock) * 60;
        let mut all = Vec::new();
        let mut told: Option<(usize, String)> = None;
        let pages = 1 + it.more.len();
        for page in 0..pages {
            let card = page.checked_sub(1).map_or(&it.card, |at| &it.more[at].1);
            let (key, figures, sign) = (card.same(), card.figures(), card.sign());
            let mut since = Since {
                sign,
                ..Since::default()
            };
            let before = self.figures.get(&key).filter(|_| !figures.is_empty());
            if let Some((when, was)) = before.filter(|(when, _)| now >= when + least) {
                since.ago = ago(now, *when, eyes.cast.clock);
                let was = |name: &str| was.iter().find(|it| it.0 == name).map(|it| it.1);
                let turned = figures.iter().filter_map(|(name, value)| {
                    let was = was(name)?;
                    (*value != was).then(|| (name.clone(), was, *value))
                });
                let mut turned: Vec<(String, i64, i64)> = turned.collect();
                turned.sort_by_key(|(_, was, now)| std::cmp::Reverse((now - was).abs()));
                let key = if turned.is_empty() {
                    "since_none"
                } else {
                    "since"
                };
                let (name, from, to) = turned.first().cloned().unwrap_or_default();
                since.by = turned
                    .into_iter()
                    .map(|(name, was, now)| (name, now - was))
                    .collect();
                let with = [
                    ("ago", since.ago.clone()),
                    ("name", name),
                    ("from", format!("{from}{sign}")),
                    ("to", format!("{to}{sign}")),
                ];
                let words = eyes.report().and_then(|report| report.words.get(key));
                let lot = self.lot() as usize;
                let line = words.and_then(|words| crate::insight::said(words, lot, &with));
                told = told.or_else(|| Some((page, line?)));
            }
            if before.is_none_or(|(when, _)| now >= when + least) {
                self.figures.insert(key, (now, figures));
            }
            all.push(since);
        }
        // Last of what is said of that picture, before the next comes; that the colony is
        // older says nothing.
        if let Some((page, line)) = told.filter(|_| it.about != About::Colony) {
            let end = it.more.get(page).map_or(it.lines.len(), |next| next.0);
            it.lines.insert(end, line);
            it.more.iter_mut().skip(page).for_each(|next| next.0 += 1);
        }
        all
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
        if let Some(on) = &self.replay.on {
            return on.looks().0;
        }
        // Nothing goes on while a fight is opened (D-589).
        if self.bout().is_some() {
            return 0.0;
        }
        // Still, all but: nothing goes on behind what is told away from it.
        if self.tempo < 0.04 {
            0.0
        } else {
            self.tempo.min(1.0)
        }
    }

    /// What is shown again, if anything is (D-581).
    #[must_use]
    pub fn replaying(&self) -> Option<(Event, f32)> {
        let of = self.replay.of.map(|of| of.0);
        of.zip(self.replay.on.as_ref().map(|on| on.age))
    }

    /// How it is, and the tone of what is shown (D-587).
    pub(crate) fn again(&self) -> Option<(&Again, Tone)> {
        self.replay.on.as_ref().zip(self.replay.of.map(|of| of.1))
    }

    /// Has `event`, being told of now, shown again after, if it is of those in which
    /// something is plain to see, and nothing was for a while (D-606).
    fn picks(&mut self, eyes: &Eyes<'_>, event: Event) {
        // With nothing said of it, nothing is.
        let replays = eyes.cast.replays.as_ref();
        let last = self.replay.last;
        let apart = replays.map_or(0, |it| it.apart);
        let rested = last.is_none_or(|last| self.age >= last + apart as f32);
        let shows = |what: u32| replays.is_some_and(|it| it.of.iter().any(|of| of.0 == what));
        let story = eyes.story(&event).filter(|story| shows(story.what));
        self.replay.of = story.filter(|_| rested).map(|story| (event, story.tone));
    }

    /// The tick to go back to, if what was picked has been told, and is to be shown
    /// again now: as its first words have been read.
    pub(crate) fn recalls(&self, clock: u32) -> Option<u64> {
        let (of, _) = self.replay.of.filter(|_| self.replay.on.is_none())?;
        let shot = self.shot.as_ref().filter(|shot| {
            shot.event == of || {
                let event = shot.event;
                (event.of, event.who, event.when) == (of.of, of.who, of.when)
            }
        })?;
        let read = shot.lines.first().map_or(0.0, |line| reading(line));
        // Nor before all that bursts out at it has.
        let read = read.max(shot.lands + 2.6);
        let due = shot.age >= read.min(shot.lasts - 0.1);
        let from = of.when.saturating_sub((AROUND.0 * clock as f32) as u64);
        let free = self.splice.is_none() && self.cue.is_none() && self.bout().is_none();
        (due && free).then_some(from)
    }

    /// Shows it again from `from`, and then goes on from `then`; or, if that is not
    /// on the tape any more, not at all.
    pub(crate) fn replays(&mut self, could: bool, (from, then): (u64, u64), eyes: &Eyes<'_>) {
        let again = self.turn(&eyes.cast.variety.again, as_it_is);
        let of = self.replay.of.filter(|_| could);
        self.replay.on = of.map(|(of, _)| {
            let what = eyes.story(&of).map(|story| story.what);
            let replays = eyes.cast.replays.iter().flat_map(|it| &it.of);
            let times = replays.filter(|it| Some(it.0) == what).map(|it| it.1).max();
            let until = of.when + (AROUND.1 * eyes.cast.clock.max(1) as f32) as u64;
            Again {
                age: 0.0,
                from,
                until: until.min(then),
                time: 0,
                times: times.unwrap_or(1).max(1) as usize,
                told: again.unwrap_or_default(),
                then,
            }
        });
        self.replay.of = of;
    }

    /// The tick to go on from, if what is shown again has been: once more from its
    /// beginning, or, that having been the last time, from where it was.
    pub(crate) fn resumes(&mut self, eyes: &Eyes<'_>) -> Option<u64> {
        let on = self.replay.on.as_mut()?;
        (eyes.world.tick() >= on.until && on.age > 0.4).then_some(())?;
        if on.time + 1 < on.times {
            (on.time, on.age) = (on.time + 1, 0.0);
            let from = on.from;
            let again = self.turn(&eyes.cast.variety.again, as_it_is);
            let on = self.replay.on.iter_mut().zip(again);
            on.for_each(|(on, again)| on.told = again);
            return Some(from);
        }
        let then = on.then;
        self.replay = Replay {
            last: Some(self.age),
            ..Replay::default()
        };
        Some(then)
    }

    /// Where the view is while something is shown again: over where it happens,
    /// near, and nearer still. None, once it is over.
    fn replayed(
        &mut self,
        eyes: &Eyes<'_>,
        passed: f32,
        screen: (f32, f32),
        drawn: Drawn<'_>,
    ) -> Option<(Camera, i32)> {
        let of = self.replay.of?.0;
        let on = self.replay.on.as_mut()?;
        on.age += passed;
        let (age, high) = (on.age, on.looks().1);
        let place = |entity: Entity| {
            let (holder, (at, level)) = eyes.find(entity)?;
            Some((drawn(holder).unwrap_or(at), level))
        };
        let (at, level) = place(of.who).unwrap_or((of.at, of.level));
        let other = place(of.other)
            .filter(|it| it.1 == level)
            .map_or(at, |it| it.0);
        let near = (other.0 - at.0).abs().max((other.1 - at.1).abs()) < 5.0;
        let other = if near { other } else { at };
        let tiles = high * (1.0 - 0.05 * age).max(0.7);
        let camera = Camera {
            center: (
                f32::midpoint(at.0, other.0) + 0.5,
                f32::midpoint(at.1, other.1) + 0.4,
            ),
            zoom: screen.1 / tiles,
        };
        Some((camera, level))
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
        // As slow as it takes for what the first line is on to last as long
        // (D-585).
        let stretched = shot.and_then(|shot| {
            let read = shot.lines.first().map(|line| reading(line))?;
            let runs = shot.runs.filter(|_| shot.age < read)?;
            Some((runs / read).clamp(STRETCHES, 1.0))
        });
        let wanted = wanted.min(stretched.unwrap_or(1.0));
        let wanted = wanted * (1.0 - shot.map_or(0.0, Shot::away));
        let wanted = if shot.is_some_and(Shot::seeks) {
            0.0
        } else {
            wanted
        };
        self.tempo += (wanted - self.tempo) * (1.0 - (-7.0 * passed).exp());
    }

    /// Goes over to `shot`; in a part, as close as all of it is (D-551).
    fn air(&mut self, mut shot: Shot) {
        if let Some(part) = &self.part {
            shot.tiles = part.tiles(shot.weight, shot.tiles);
        }
        if !shot.lines.is_empty() {
            self.spoke = Some(shot.event.who);
        }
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
                    (0.65 + far / 28.0).min(1.9)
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

    /// Looks `by` times as close at once, the game being paused (D-630).
    pub(crate) fn nears(&mut self, by: f32) {
        self.camera
            .iter_mut()
            .for_each(|(camera, _)| camera.zoom *= by);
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
        self.screen = screen;
        if let Some(seen) = self.replayed(eyes, passed, screen, drawn) {
            return Some(seen);
        }
        if self.opens(eyes, passed) {
            return self.camera();
        }
        self.waiting.iter_mut().for_each(|(_, age)| *age += passed);
        self.waiting.retain(|(_, age)| *age < WAITS);
        self.almanac.count(eyes);
        self.shot.iter_mut().for_each(|shot| shot.age += passed);
        self.travel
            .iter_mut()
            .for_each(|travel| travel.age += passed);
        self.travel = self.travel.take().filter(|it| it.age < it.lasts + LANDED);
        let aired = self.shot.as_ref().map(|shot| shot.event);
        self.spliced(eyes, passed);
        // Cut to, it is there at once.
        let cuts = self.splice.as_ref().is_some_and(cut::Splice::opens);
        if self.splice.as_ref().is_none_or(cut::Splice::landed) {
            self.direct(eyes, passed);
        }
        self.paced(passed);
        let (now, level) = self.camera?;
        self.stands_still(eyes, passed);
        // Off to another level with something new.
        let next = self.shot.as_ref().map(|shot| shot.event);
        if let Some(next) = next.filter(|next| {
            aired.is_none_or(|was| (was.of, was.who, was.when) != (next.of, next.who, next.when))
        }) {
            // One on its way down is waited for where that ends (D-689).
            let stop = self.stops(eyes, next.who, next.level);
            let (at, to) = stop.unwrap_or((next.at, next.level));
            let way = way(eyes, (level, to), at, DIVES);
            let lands = if way.is_some() { DIVES + 0.7 } else { 0.0 };
            self.shot.iter_mut().for_each(|shot| shot.lands = lands);
            self.travel = way.or(self.travel.take());
        }
        let close = self.close;
        let gliding = self.glide.is_some();
        let who = self
            .shot
            .as_ref()
            .map_or(Entity::NONE, |shot| shot.event.who);
        let found = eyes
            .find(who)
            .map(|(holder, (at, on))| (drawn(holder).unwrap_or(at), on));
        // Down several levels one after another it is gone with once, to where it stops
        // (D-689).
        let found = found.and_then(|(at, on)| {
            let stop = (on != level).then(|| self.stops(eyes, who, on)).flatten();
            let waits = on != level && !gliding && stop.is_none() && !self.stays(eyes);
            (!waits).then(|| stop.unwrap_or((at, on)))
        });
        let shot = self.shot.as_mut()?;
        // Where those it is about are, or were last seen.
        let place = |entity: Entity| {
            let (holder, (at, level)) = eyes.find(entity)?;
            Some((drawn(holder).unwrap_or(at), level))
        };
        if let Some((at, level)) = found {
            (shot.event.at, shot.event.level) = (at, level);
        }
        let (at, on) = (shot.event.at, shot.event.level);
        // Which way it goes, and how fast; not when it is another, nor when it
        // was moved at once.
        let gone = self
            .seen
            .filter(|seen| seen.0 == who)
            .map(|(_, was)| (at.0 - was.0, at.1 - was.1));
        let gone = gone.filter(|gone| gone.0.hypot(gone.1) < 1.5);
        self.seen = Some((who, at));
        let share = 1.0 - (-TURNS * passed).exp();
        let heads = gone.map_or((0.0, 0.0), |gone| {
            (gone.0 / passed.max(1e-3), gone.1 / passed.max(1e-3))
        });
        self.speed.0 += (heads.0 - self.speed.0) * share;
        self.speed.1 += (heads.1 - self.speed.1) * share;
        let lead = |speed: f32| (speed * LEADS).clamp(-LEAD_MOST, LEAD_MOST);
        let other = Some(shot.event.other).filter(|&other| other != Entity::NONE);
        let (mut middle, mut tiles) = (at, shot.tiles);
        let called = |entity: Entity| name(eyes.world, eyes.inspect, entity);
        let nobody = shot.event.who == Entity::NONE;
        shot.names = if nobody || shot.title == eyes.cast.channel.to_uppercase() {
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
        // All of a way that is looked for, beside its picture, or under it.
        if let Some(search) = shot.search() {
            let (at, (wide, high)) = search.round();
            let over = if screen.0 > screen.1 { 0.5 } else { 1.0 };
            let across = (wide + 4.0) / over * screen.1 / screen.0;
            (middle, tiles) = (at, across.max((high + 3.0) / 0.7));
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
        // Aside, as far as it makes way for what is told away from it (D-554).
        let aside = shot.away() * screen.0 / zoom * 0.5;
        let target = Camera {
            // Over the words along the foot, and ahead of one that walks.
            center: (
                middle.0 + 0.5 + beside.0 + aside + lead(self.speed.0),
                middle.1 + 0.5 + tiles * 0.07 + beside.1 + lead(self.speed.1),
            ),
            zoom,
        };
        if cuts {
            (self.glide, self.travel) = (None, None);
        }
        let (camera, shown) = match self.glide.as_mut() {
            _ if cuts => (target, on),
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
                self.travel.iter_mut().for_each(|way| way.follows = true);
                (now, level)
            }
            None => (toward(now, target, passed), on),
        };
        self.camera = Some((camera, shown));
        // Nothing else going on over it, it is said what the place is for.
        let shot = self.shot.as_ref();
        let plain = shot.is_some_and(|it| !it.studio && it.heat.is_none() && it.age > it.lands);
        let calm = plain && self.glide.is_none() && !self.fights(eyes);
        let view = (screen.0 / camera.zoom / 2.0, screen.1 / camera.zoom / 2.0);
        self.hints.step(eyes, passed, (&camera, shown, view), calm);
        self.camera()
    }

    /// Draws what the part of the place in view is for, if that is said now (D-617), as
    /// `camera` sees `level` on a screen of `size`.
    pub fn zoned(
        &self,
        overlay: &mut antwika_render_wgpu::overlay::Overlay,
        (camera, size, level): (&Camera, (f32, f32), i32),
    ) {
        self.hints.draw(overlay, (camera, size, level));
    }

    /// Where it looks, and on which level: shaken by a blow, as all it shows
    /// is, the names too.
    #[must_use]
    pub fn camera(&self) -> Option<(Camera, i32)> {
        let (camera, level) = self.camera?;
        let (hard, age) = self
            .shot
            .as_ref()
            .map_or((0.0, 0.0), |shot| (shot.shake, shot.age));
        Some((shaken(camera, hard, age), level))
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
            say("the surface")
        } else {
            fill("level {level}", &[("level", &level.to_string())])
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
        follows: false,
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

/// How many drops of blood fly as `event` happens.
fn gore(eyes: &Eyes<'_>, event: &Event) -> f32 {
    let what = eyes.story(event).map(|story| story.what);
    let all = eyes.cast.bursts.iter();
    let all = all.filter(|it| Some(it.0) == what && it.1 == Burst::Blood);
    all.map(|it| crate::burst::bled(eyes, event, it.2) as f32)
        .sum()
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
                more: Vec::new(),
                studio: false,
                heat: None,
                gift: None,
                since: Vec::new(),
                stamp: None,
                breaking: false,
                lands: 0.0,
                runs: None,
                stood: false,
                feels: Vec::new(),
                gasp: None,
                lines: lines.iter().map(ToString::to_string).collect(),
                tone,
                names: vec![("Dorna".into(), (0.0, 0.0))],
                tiles: 9.0,
                weight: 0,
                shake: 0.0,
                gore: 0.0,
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
    fn what_is_shown_again_is_slow_and_the_second_time_nearer() {
        assert_eq!(Again::of(0.0, 0, 1).looks(), SLOWLY);
        assert_eq!(Again::of(0.0, 1, 2).looks(), NEARER);
    }

    #[test]
    fn one_counts_as_one_says_it() {
        let said = [1, 3, 10, 11, 12, 21, 22, 43, 24].map(nth);
        let words = [
            "first", "third", "tenth", "11th", "12th", "21st", "22nd", "43rd", "24th",
        ];
        assert_eq!(said, words);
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

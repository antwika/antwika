//! What lies behind what happens (D-545): the world counted over time, the
//! reasons its people have to be glad or sorry, what is between them, and
//! what follows from it all, in words and in a picture. What to count, what
//! is a reason and how it is said, the game's appearance says; here it is put
//! together. A reason is something seen in the world now, never made up.

use crate::brawl::Brawl;
use crate::broadcast::{Eyes, sentence};
use crate::card::Card;
use crate::deeper;
use crate::report::{self, Novel};
use crate::sheet::{column, counted, name, named};
use antwika_domain::entity::Entity;
use antwika_render_wgpu::appearance::{Measure, People, Reason, Sign, Spread, Tone};
use antwika_render_wgpu::tongue::{fill, say};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// The seconds of play between two counts, and how many are kept.
const EVERY: u64 = 10;
const KEPT: usize = 240;
/// How many counts back a turn is looked for, and the fewest there must be.
const TURN: usize = 60;
const FEWEST: usize = 12;
/// Over how many counts something changes all at once, half a minute; for how
/// many counts after it is news; and how many times its usual change it is at
/// the least (D-569).
const LEAP: usize = 3;
const LEAPT: usize = 90;
const LEAPS: i64 = 5;
/// And how many times what is in the middle one has that stands apart.
const APART: i64 = 3;
/// How many reasons are given at once.
const REASONS: usize = 2;
/// How many new things are remembered to have been new.
const FRESH: usize = 12;

/// The world as it was counted once.
#[derive(Clone, Debug, Default, PartialEq)]
struct Count {
    tick: u64,
    /// Each measure's value.
    values: Vec<i64>,
    /// How many had each sorrow.
    sorrows: Vec<usize>,
    /// How many there were.
    people: usize,
    /// How many there were of each kind of thing, and the laws (D-554).
    stock: BTreeMap<u32, i64>,
    laws: Vec<i64>,
}

/// The counts of a world, the newest last.
#[derive(Clone, Debug, Default)]
pub struct Almanac {
    counts: VecDeque<Count>,
    /// The kinds of things that have been seen, and the places where things are
    /// made, and what of them was new, and when.
    kinds: BTreeSet<u32>,
    shops: BTreeSet<u32>,
    pub(crate) fresh: Vec<(Novel, u64)>,
    /// The fights that were seen (D-687); and how often each thing that is counted in
    /// the sum of it all has happened (D-685), up to which tick.
    pub(crate) brawls: Vec<Brawl>,
    tallied: BTreeMap<String, i64>,
    heard: Option<u64>,
}

/// What of it an insight is, so that the next is of something else.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum About {
    /// A measure's turn, by its place.
    Turn(usize),
    /// A measure running out.
    End(usize),
    /// One changed all at once (D-569).
    Leap(usize),
    /// What is between the people.
    Ties,
    /// A family.
    Family,
    /// What the court has done.
    Court,
    /// How something is spread, by its place.
    Share(usize),
    /// How one fares, and why.
    One,
    /// The colony in a few figures (D-685).
    Colony,
    /// What the colony has (D-554), and what one has on it.
    Stores,
    Kit,
    /// How one's body fares.
    Body,
    /// All that came between two.
    Thread,
    /// What there is to learn to make.
    Works,
    /// What ails the colony.
    Ails,
    /// How it is governed (D-556).
    Polity,
    /// What one owns; a fight that is over; why one does what it does; the
    /// game's own works; a map of a level; a word for the game; what one has
    /// just made; a walk through the place; and
    /// what else there is to know of it (D-563).
    Estate,
    Fight,
    Choice,
    Inside,
    Map,
    Advert,
    Made,
    Tour,
    Trivia,
    /// How the game itself works (D-631): how one finds its way, what it weighs,
    /// a tick of the world, and what the core is plugged into.
    Search,
    Mind,
    Tick,
    Ports,
}

/// Something worked out: what it is of, whom it shows, its words, its picture,
/// and how much it is worth telling.
#[derive(Clone, Debug, PartialEq)]
pub struct Insight {
    /// What it is of.
    pub about: About,
    /// Whom it shows.
    pub who: Entity,
    /// Over its words.
    pub title: String,
    /// Its tone.
    pub tone: Tone,
    /// Its words, one after another.
    pub lines: Vec<String>,
    /// Its picture.
    pub card: Card,
    /// The pictures that come after it, each from which of its words on
    /// (D-554).
    pub more: Vec<(usize, Card)>,
    /// Whether it is told away from the colony, which waits meanwhile.
    pub studio: bool,
    /// How much it is worth telling.
    /// The map laid over the level meanwhile, by its place among them, and the
    /// kind of thing held up over the one it is of (D-563).
    pub heat: Option<usize>,
    pub gift: Option<u32>,
    pub weight: i32,
}

/// `parts` as one phrase: a, b and c.
pub fn joined(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => {
            let first = first.join(&say(", "));
            fill("{first} and {last}", &[("first", &first), ("last", last)])
        }
    }
}

/// `template` with each of `with` put for its name in braces.
fn put(template: &str, with: &[(&str, String)]) -> String {
    let filled = with
        .iter()
        .fold(template.to_string(), |text, (key, value)| {
            text.replace(&format!("{{{key}}}"), value)
        });
    // One of a thing as one.
    [
        "minutes", "levels", "blows", "trees", "wells", "beds", "tiles", "cairns", "seconds",
        "fights", "coins", "dwarves",
    ]
    .iter()
    .fold(sentence(&filled), |text, many| {
        let one = if *many == "dwarves" {
            "dwarf"
        } else {
            &many[..many.len() - 1]
        };
        let text = text.replace(&format!(" 1 {many}"), &format!(" 1 {one}"));
        let first = text.strip_prefix(&format!("1 {many}"));
        first.map_or(text.clone(), |rest| format!("1 {one}{rest}"))
    })
}

/// One of `lines` by `lot`, filled with `with`.
pub(crate) fn said(lines: &[String], lot: usize, with: &[(&str, String)]) -> Option<String> {
    let line = lines.get(lot.checked_rem(lines.len())?)?;
    let line = crate::vary::varied(line, u32::try_from(lot).unwrap_or(0));
    Some(put(&line, with))
}

/// What `value` of `measure` is as it is shown: how one fares, from -1000 to 1000, in
/// hundredths (D-686), and all else as it is.
fn shown(measure: &Measure, value: i64) -> i64 {
    if measure.felt {
        (value + 1000) / 20
    } else {
        value
    }
}

/// And as it is said.
fn told(measure: &Measure, value: i64) -> String {
    let sign = if measure.felt { "%" } else { "" };
    format!("{}{sign}", shown(measure, value))
}

/// One reason of somebody's: whom it has to do with, if anybody.
type Bearers = BTreeMap<u32, Entity>;

impl Eyes<'_> {
    /// The people there are, if it is said who they are.
    pub(crate) fn people(&self) -> Vec<u32> {
        let Some(people) = &self.cast.people else {
            return Vec::new();
        };
        let without = |slot: u32| !people.without.iter().any(|it| self.has(it, slot));
        let id = self.world.component_id(&people.with);
        let set = id.and_then(|id| self.world.set(id));
        let slots = set.map_or(&[][..], |set| set.slots());
        slots
            .iter()
            .copied()
            .filter(|&slot| without(slot))
            .collect()
    }

    pub(crate) fn entity(&self, slot: u32) -> Entity {
        self.world
            .entities()
            .entity_at(slot)
            .unwrap_or(Entity::NONE)
    }

    pub(crate) fn called(&self, slot: u32) -> String {
        name(self.world, self.inspect, self.entity(slot))
    }

    fn values(&self, component: &str, field: &str) -> BTreeMap<u32, i64> {
        let rows = column(self.world, component, field).into_iter();
        rows.map(|(slot, word)| (slot, i64::from(word.cast_signed())))
            .collect()
    }

    /// Those of `people` that `sign` is seen on, each with whom it has to do
    /// with, if with anybody.
    fn bearers(&self, sign: &Sign, people: &BTreeSet<u32>) -> Bearers {
        let of = |slots: Vec<u32>| -> Bearers {
            let there = slots.into_iter().filter(|slot| people.contains(slot));
            there.map(|slot| (slot, Entity::NONE)).collect()
        };
        let past = |component: &str, field: &str, fits: &dyn Fn(i64) -> bool| {
            let values = self.values(component, field).into_iter();
            of(values
                .filter(|&(_, it)| fits(it))
                .map(|(slot, _)| slot)
                .collect())
        };
        match sign {
            Sign::Low(component, field, most, share) => {
                let mosts = self.values(component, most);
                let values = self.values(component, field).into_iter();
                let low = values.filter(|(slot, value)| {
                    let most = mosts.get(slot).copied().unwrap_or(0);
                    value.saturating_mul(1000) < most.saturating_mul(*share)
                });
                of(low.map(|(slot, _)| slot).collect())
            }
            Sign::Under(component, field, most) => past(component, field, &|it| it <= *most),
            Sign::Over(component, field, least) => past(component, field, &|it| it >= *least),
            Sign::Tie(component, by, with, between) => {
                let id = self.world.component_id(component);
                let set = id.and_then(|id| self.world.set(id));
                let rows = set.map_or(&[][..], |set| set.slots());
                let much = between
                    .as_ref()
                    .map(|(field, ..)| self.values(component, field));
                let mut found: BTreeMap<u32, (i64, Entity)> = BTreeMap::new();
                for &row in rows {
                    let Some(who) = named(self.world, component, row, by) else {
                        continue;
                    };
                    let value = much.as_ref().and_then(|much| much.get(&row)).copied();
                    let fits = between.as_ref().is_none_or(|&(_, least, most)| {
                        value.is_some_and(|value| (least..=most).contains(&value))
                    });
                    if !fits || !people.contains(&who.slot) {
                        continue;
                    }
                    let other = named(self.world, component, row, with);
                    // The strongest of them, if there are more.
                    let strong = value.unwrap_or(0).abs();
                    let held = found.get(&who.slot).is_some_and(|(had, _)| *had >= strong);
                    if !held {
                        found.insert(who.slot, (strong, other.unwrap_or(Entity::NONE)));
                    }
                }
                found
                    .into_iter()
                    .map(|(slot, (_, other))| (slot, other))
                    .collect()
            }
        }
    }

    /// The reasons of `reasons` that `who` has, the weightiest first, each as it
    /// is said of it.
    pub(crate) fn reasons(&self, reasons: &[Reason], who: Entity) -> Vec<String> {
        let only = BTreeSet::from([who.slot]);
        let mut has: Vec<(i32, String)> = reasons
            .iter()
            .filter_map(|reason| {
                let other = *self.bearers(&reason.sign, &only).get(&who.slot)?;
                if other == Entity::NONE && reason.say.contains("{other}") {
                    return None;
                }
                let called = name(self.world, self.inspect, other);
                // One way of saying it or another, by who it is.
                let ways: Vec<&str> = reason.say.split('|').collect();
                let at = usize::try_from(who.slot).unwrap_or(0) / 7 % ways.len();
                Some((reason.weight, ways[at].replace("{other}", &called)))
            })
            .collect();
        has.sort_by_key(|&(weight, _)| std::cmp::Reverse(weight));
        has.into_iter().map(|(_, say)| say).collect()
    }

    /// How `who` fares, from -1000 to 1000.
    pub(crate) fn fares(&self, who: u32) -> Option<i64> {
        let (component, field) = &self.cast.people.as_ref()?.mood;
        let word = crate::sheet::word(self.world, component, who, field)?;
        Some(i64::from(word.cast_signed()))
    }

    /// `who`'s own card: how it fares, and what for.
    pub(crate) fn profile(&self, who: Entity, role: Option<String>) -> Card {
        let few = |reasons: &[Reason]| {
            let mut all = self.reasons(reasons, who);
            all.truncate(3);
            all
        };
        let lines = few(&self.cast.sorrows)
            .into_iter()
            .map(|say| (false, say))
            .chain(few(&self.cast.joys).into_iter().map(|say| (true, say)));
        Card::Profile {
            who: who.slot,
            name: name(self.world, self.inspect, who),
            role: role.unwrap_or_default(),
            fares: self.fares(who.slot).unwrap_or(0),
            lines: lines.collect(),
        }
    }

    /// Why `who` is as it is, in a sentence, if it is far from the middle and
    /// there is a reason to be seen for it.
    pub(crate) fn why(&self, who: Entity, lot: usize) -> Option<String> {
        let fares = self.fares(who.slot).filter(|_| !self.dead(who))?;
        let says = &self.cast.analysis;
        let (reasons, lines) = match fares {
            ..=-150 => (&self.cast.sorrows, &says.sorry),
            450.. => (&self.cast.joys, &says.glad),
            _ => return None,
        };
        let mut has = self.reasons(reasons, who);
        has.truncate(REASONS);
        let with = [
            ("who", name(self.world, self.inspect, who)),
            ("reasons", joined(&has)),
        ];
        (!has.is_empty()).then(|| said(lines, lot, &with)).flatten()
    }

    /// What may have moved `who` to what it did, in a sentence.
    pub(crate) fn motive(&self, who: Entity, lot: usize) -> Option<String> {
        let sorrows = (!self.dead(who)).then_some(&self.cast.sorrows[..]);
        let mut has = self.reasons(sorrows.unwrap_or_default(), who);
        has.truncate(2);
        let with = [
            ("who", name(self.world, self.inspect, who)),
            ("reasons", joined(&has)),
        ];
        let lines = &self.cast.analysis.motive;
        (!has.is_empty()).then(|| said(lines, lot, &with)).flatten()
    }
}

/// What two have been through before, in short, and how long ago, newest first.
pub type Past<'a> = &'a dyn Fn(Entity, Entity) -> Option<(String, String)>;

impl Almanac {
    /// Counts the world, if it is time to; another world, or an earlier moment
    /// of it, is counted from nothing.
    pub fn count(&mut self, eyes: &Eyes<'_>) {
        let tick = eyes.world.tick();
        let every = EVERY.saturating_mul(u64::from(eyes.cast.clock));
        let last = self.counts.back().map(|count| count.tick);
        // Cut back to a moment ago (D-585), it has been counted; longer ago, it is
        // another world.
        let ago = |last: u64| last.saturating_sub(tick) > crate::ahead::KEEPS * 3;
        if last.is_some_and(ago) {
            *self = Self::default();
        }
        eyes.brawls(&mut self.brawls);
        let last = last.filter(|_| !self.counts.is_empty());
        if last.is_some_and(|last| tick < last.saturating_add(every)) {
            return;
        }
        self.tallied = self.tally(eyes).into_iter().collect();
        self.heard = Some(self.heard.map_or(tick, |heard| heard.max(tick)));
        let people: BTreeSet<u32> = eyes.people().into_iter().collect();
        let moods: Vec<i64> = people.iter().filter_map(|&who| eyes.fares(who)).collect();
        let many = i64::try_from(moods.len()).unwrap_or(1).max(1);
        let fare = moods.iter().sum::<i64>() / many;
        let value = |measure: &Measure| {
            measure.stat.as_ref().map_or(fare, |stat| {
                counted(eyes.world, std::iter::once(stat))
                    .first()
                    .map_or(0, |it| it.1)
            })
        };
        let sorrows = eyes.cast.sorrows.iter();
        let (stock, shops) = (eyes.stock(), eyes.shops());
        // What was there from the first is nothing new; nor is what nobody made.
        let first = self.counts.is_empty();
        let new = stock.keys().filter(|kind| !self.kinds.contains(kind));
        let new: Vec<u32> = new.copied().collect();
        if !first && !new.is_empty() {
            let recipes = eyes.recipes();
            let made = |kind: &&u32| recipes.iter().any(|it| it.makes(**kind));
            let made = new
                .iter()
                .filter(made)
                .map(|&kind| (Novel::Kind(kind), tick));
            self.fresh.extend(made);
        }
        self.kinds.extend(new);
        for &shop in shops.keys() {
            if self.shops.insert(shop) && !first {
                self.fresh.push((Novel::Shop(shop), tick));
            }
        }
        let over = self.fresh.len().saturating_sub(FRESH);
        self.fresh.drain(..over);
        self.counts.push_back(Count {
            stock,
            laws: report::laws(eyes),
            tick,
            values: eyes.cast.measures.iter().map(value).collect(),
            sorrows: sorrows
                .map(|reason| eyes.bearers(&reason.sign, &people).len())
                .collect(),
            people: people.len(),
        });
        let over = self.counts.len().saturating_sub(KEPT);
        self.counts.drain(..over);
    }

    /// How often each thing that is counted in the sum of it all has happened, by its
    /// name (D-685): of what was before it was first looked at, what is still known.
    pub(crate) fn tally(&self, eyes: &Eyes<'_>) -> Vec<(String, i64)> {
        let from = self.heard.map_or(0, |heard| heard + 1);
        let now = eyes.world.tick() + 1;
        let events = if from < now {
            eyes.events(from, now)
        } else {
            Vec::new()
        };
        let counts = eyes.report().into_iter().flat_map(|report| &report.tally);
        let all = counts.map(|(name, _, whats)| {
            let is = |event: &&crate::Event| {
                eyes.story(event)
                    .is_some_and(|story| whats.contains(&story.what))
            };
            // One thing that was noted down twice at once is one.
            let mut last: BTreeMap<Entity, u64> = BTreeMap::new();
            let new = events.iter().filter(is).filter(|event| {
                let before = last.insert(event.who, event.when);
                before.is_none_or(|before| event.when > before + 60)
            });
            let new = i64::try_from(new.count()).unwrap_or(0);
            let had = self.tallied.get(name).copied().unwrap_or(0);
            (name.clone(), had + new)
        });
        all.collect()
    }

    /// What there was of each kind so many counts ago, or at the first there is,
    /// and how many minutes ago that was; none, of the count there is now.
    pub(crate) fn stock_before(&self, back: usize) -> Option<(BTreeMap<u32, i64>, u64)> {
        let last = self.counts.len().checked_sub(1)?;
        let at = last.saturating_sub(back);
        let was = self.counts.get(at).filter(|_| at < last)?;
        // Each `EVERY` seconds of play.
        let minutes = (last - at) as u64 * EVERY / 60;
        Some((was.stock.clone(), minutes))
    }

    /// The laws as they were at the first count there is.
    pub(crate) fn laws_before(&self) -> Option<&[i64]> {
        self.counts.front().map(|count| &count.laws[..])
    }

    /// How many have each sorrow, as counted last, and of how many.
    pub(crate) fn ails(&self) -> Option<(&[usize], usize)> {
        self.counts
            .back()
            .map(|count| (&count.sorrows[..], count.people))
    }

    /// The kinds of things seen so far, with what there is now.
    pub(crate) fn known(&self, eyes: &Eyes<'_>) -> BTreeSet<u32> {
        self.kinds
            .iter()
            .copied()
            .chain(eyes.stock().into_keys())
            .collect()
    }

    /// The places where things are made that there are or were.
    pub(crate) fn shops(&self, eyes: &Eyes<'_>) -> BTreeSet<u32> {
        self.shops
            .iter()
            .copied()
            .chain(eyes.shops().into_keys())
            .collect()
    }

    /// The reports of the colony that are told away from it (D-554): what it
    /// has, how it is governed, what it can make, and what is new.
    #[must_use]
    pub fn reports(&self, eyes: &Eyes<'_>, past: Past<'_>, lot: usize) -> Vec<Insight> {
        let new = report::news(self, eyes.world.tick(), eyes.cast.clock);
        let new = new.map(|(new, _)| new);
        // The two there is the most between.
        let ties = |people: &People| {
            let (component, from, _, warmth) = &people.ties;
            let much = column(eyes.world, component, warmth).into_iter();
            let much = much.max_by_key(|it| (it.1.cast_signed().unsigned_abs(), it.0))?;
            let who = named(eyes.world, component, much.0, from)?;
            let there = eyes.people().contains(&who.slot);
            there.then(|| report::thread(eyes, people, past, who, lot))?
        };
        [
            report::works(eyes, self, new, lot),
            report::stores(eyes, self, lot),
            report::govern(eyes, self, lot),
            deeper::fight(eyes, &self.brawls, lot),
            deeper::inside(eyes, lot),
            deeper::trivia(eyes, lot),
            eyes.cast.people.as_ref().and_then(ties),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// What there is to say of `whom` and of those it has to do with (D-551):
    /// what is between them, its family, and what the court had to do with it.
    #[must_use]
    pub fn insights_of(
        &self,
        eyes: &Eyes<'_>,
        past: Past<'_>,
        lot: usize,
        whom: Entity,
    ) -> Vec<Insight> {
        let all = eyes.people();
        let of = |people: &People| {
            // What it has on it and how it fares; and all that came between
            // it and another, over the colony as it goes on (D-554).
            let own = [
                report::kit(eyes, whom, lot),
                report::body(eyes, whom, lot),
                deeper::estate(eyes, whom, lot),
                deeper::choice(eyes, whom, lot),
                report::thread(eyes, people, past, whom, lot).map(|it| Insight {
                    studio: false,
                    ..it
                }),
            ];
            let own = own.into_iter().flatten().filter(|_| eyes.is_one(whom.slot));
            own.chain(ties(eyes, people, &all, past, lot, Some(whom)))
                .chain(family(eyes, people, &all, lot, Some(whom)))
                .chain(court(eyes, people, lot, Some(whom)))
                .collect()
        };
        eyes.cast.people.as_ref().map_or_else(Vec::new, of)
    }

    /// All there is to say of the world now, `past` being what two of its
    /// people have been through, and `lot` which words are used.
    #[must_use]
    pub fn insights(&self, eyes: &Eyes<'_>, past: Past<'_>, lot: usize) -> Vec<Insight> {
        let Some(people) = &eyes.cast.people else {
            return Vec::new();
        };
        let all = eyes.people();
        let mut found = Vec::new();
        for at in 0..eyes.cast.measures.len() {
            found.extend(self.turn(eyes, at, &all, lot));
            found.extend(self.leap(eyes, at, &all, lot));
            found.extend(self.end(eyes, at, &all, lot));
        }
        found.extend(report::ails(eyes, self, lot));
        found.extend(deeper::map(eyes, lot));
        found.extend(ties(eyes, people, &all, past, lot, None));
        found.extend(family(eyes, people, &all, lot, None));
        found.extend(court(eyes, people, lot, None));
        for (at, share) in eyes.cast.shares.iter().enumerate() {
            found.extend(shared(eyes, at, share, &all, lot));
        }
        found
    }

    /// A measure's values, oldest first, as a graph has them.
    fn graph(&self, eyes: &Eyes<'_>, at: usize) -> Card {
        let clock = u64::from(eyes.cast.clock.max(1));
        let first = self.counts.front().map_or(0, |count| count.tick);
        let last = self.counts.back().map_or(0, |count| count.tick);
        let measure = &eyes.cast.measures[at];
        let value = |count: &Count| shown(measure, count.values.get(at).copied().unwrap_or(0));
        Card::Graph {
            title: measure.title.clone(),
            values: self.counts.iter().map(value).collect(),
            share: measure.felt,
            minutes: last.saturating_sub(first) / clock / 60,
            leap: self.leapt(eyes, at).map(|(from, to, _)| (from, to)),
        }
    }

    /// Where a measure changed all at once of late, from which count to which,
    /// and how many times its usual change that is (D-569).
    fn leapt(&self, eyes: &Eyes<'_>, at: usize) -> Option<(usize, usize, i64)> {
        let measure = eyes.cast.measures.get(at)?;
        let value = |count: &Count| count.values.get(at).copied().unwrap_or(0);
        let values: Vec<i64> = self.counts.iter().map(value).collect();
        (values.len() >= FEWEST * 2).then_some(())?;
        let steps = (LEAP..values.len()).map(|to| (to, (values[to] - values[to - LEAP]).abs()));
        let steps: Vec<(usize, i64)> = steps.collect();
        let mut usual: Vec<i64> = steps.iter().map(|step| step.1).collect();
        usual.sort_unstable();
        let usual = usual[usual.len() / 2].max(1);
        let late = steps.iter().filter(|step| step.0 + LEAPT >= values.len());
        let &(to, by) = late.max_by_key(|step| (step.1, step.0))?;
        let least = (measure.least / 2).max(usual * LEAPS);
        (by >= least).then_some((to - LEAP, to, by / usual))
    }

    /// A measure that jumped or dropped all at once, with the graph where it did
    /// larger after it, and the gravest that happened just then.
    fn leap(&self, eyes: &Eyes<'_>, at: usize, all: &[u32], lot: usize) -> Option<Insight> {
        let (from, to, times) = self.leapt(eyes, at)?;
        let measure = eyes.cast.measures.get(at)?;
        let value = |nth: usize| self.counts[nth].values.get(at).copied().unwrap_or(0);
        let says = &eyes.cast.analysis;
        let (then, when) = (self.counts[from].tick, self.counts[to].tick);
        let with = [
            ("name", measure.name.clone()),
            ("from", told(measure, value(from))),
            ("to", told(measure, value(to))),
            ("times", times.to_string()),
            (
                "ago",
                crate::broadcast::ago(eyes.world.tick(), when, eyes.cast.clock),
            ),
        ];
        let falls = value(to) < value(from);
        let first = said(if falls { &says.drops } else { &says.jumps }, lot, &with)?;
        // A little before it, too: a cause comes first.
        let before = then.saturating_sub(u64::from(eyes.cast.clock) * 20);
        let events = eyes.events(before, when.saturating_add(1));
        let told = events.iter().filter_map(|event| {
            // What is bad for a drop, and good for a jump.
            let good = |tone| matches!(tone, Tone::Warm | Tone::Grand);
            let fits = |story: &&_| -> bool {
                let story: &antwika_render_wgpu::appearance::Story = story;
                !story.recap.is_empty() && good(story.tone) != falls
            };
            let story = eyes.story(event).filter(fits)?;
            Some((story.weight, event.when, eyes.fill(&story.recap, event)?))
        });
        let cause = told.max_by_key(|it| (it.0, it.1));
        let why = match cause {
            Some((_, _, recap)) => {
                let recap = crate::broadcast::amid(recap);
                said(&says.after, lot, &[("recap", recap)])
            }
            None => said(&says.puzzled, lot, &[]),
        };
        // Closer: as much on either side of it as it is long.
        let (first_, last) = (
            from.saturating_sub(LEAP * 3),
            (to + LEAP * 3).min(self.counts.len() - 1),
        );
        let clock = u64::from(eyes.cast.clock.max(1));
        let seconds = (eyes.world.tick() - self.counts[first_].tick) / clock;
        let closer = Card::Graph {
            title: measure.title.clone(),
            values: (first_..=last)
                .map(|at| shown(measure, value(at)))
                .collect(),
            share: measure.felt,
            minutes: seconds.div_ceil(60),
            leap: Some((from - first_, to - first_)),
        };
        let who = all.first().map_or(Entity::NONE, |&who| eyes.entity(who));
        Some(Insight {
            about: About::Leap(at),
            who,
            title: says.title.clone(),
            tone: if falls { Tone::Tense } else { Tone::Grand },
            lines: std::iter::once(first).chain(why).collect(),
            card: self.graph(eyes, at),
            more: vec![(1, closer)],
            studio: false,
            heat: None,
            gift: None,
            weight: 46 + i32::try_from(times.min(20)).unwrap_or(20),
        })
    }

    /// Whether the measure at `at` has turned, and why.
    fn turn(&self, eyes: &Eyes<'_>, at: usize, all: &[u32], lot: usize) -> Option<Insight> {
        let measure = eyes.cast.measures.get(at)?;
        let lately = self.counts.len().saturating_sub(TURN);
        let counts: Vec<&Count> = self.counts.iter().skip(lately).collect();
        let now = *counts.last()?;
        (counts.len() >= FEWEST).then_some(())?;
        let value = |count: &Count| count.values.get(at).copied().unwrap_or(0);
        // From where it stood farthest from now.
        let then = *counts
            .iter()
            .max_by_key(|count| (value(count).abs_diff(value(now)), count.tick))?;
        let by = value(now).saturating_sub(value(then));
        (by.abs() >= measure.least.max(1)).then_some(())?;
        let clock = u64::from(eyes.cast.clock.max(1));
        let minutes = (now.tick.saturating_sub(then.tick) / clock)
            .div_ceil(60)
            .max(1);
        let says = &eyes.cast.analysis;
        let with = [
            ("name", measure.name.clone()),
            ("from", told(measure, value(then))),
            ("to", told(measure, value(now))),
            ("minutes", minutes.to_string()),
        ];
        let falls = by < 0;
        let first = said(if falls { &says.falls } else { &says.rises }, lot, &with)?;
        let mut lines = vec![first];
        if measure.felt {
            lines.extend(self.behind(eyes, (then, now), falls, all.len(), lot));
        }
        let mut moods: Vec<(i64, u32)> = all
            .iter()
            .filter_map(|&who| Some((eyes.fares(who)?, who)))
            .collect();
        moods.sort_unstable();
        let shown = if falls { moods.first() } else { moods.last() };
        let strength = by.abs().saturating_mul(12) / measure.least.max(1);
        let told = Insight {
            about: About::Turn(at),
            who: shown.map_or(Entity::NONE, |&(_, who)| eyes.entity(who)),
            title: says.title.clone(),
            tone: if falls { Tone::Sad } else { Tone::Warm },
            lines,
            card: self.graph(eyes, at),
            more: Vec::new(),
            studio: false,
            heat: None,
            gift: None,
            weight: 30 + i32::try_from(strength.min(40)).unwrap_or(40),
        };
        // And, of how they fare, the one who does the worst or the best, closer
        // (D-563).
        let whom = shown.filter(|_| measure.felt);
        Some(match whom {
            Some(&(_, who)) => deeper::whose(eyes, told, who, lot),
            None => told,
        })
    }

    /// What lies behind how the people fare having changed between two counts:
    /// the sorrows that more of them have now, or fewer, and what happened.
    fn behind(
        &self,
        eyes: &Eyes<'_>,
        (then, now): (&Count, &Count),
        falls: bool,
        all: usize,
        lot: usize,
    ) -> Vec<String> {
        let says = &eyes.cast.analysis;
        let share = |count: &Count, at: usize| {
            let has = count.sorrows.get(at).copied().unwrap_or(0);
            has.saturating_mul(1000) / count.people.max(1)
        };
        let mut grown: Vec<(usize, usize)> = (0..eyes.cast.sorrows.len())
            .map(|at| {
                let (before, after) = (share(then, at), share(now, at));
                let more = if falls {
                    after.saturating_sub(before)
                } else {
                    before.saturating_sub(after)
                };
                (more, at)
            })
            .filter(|&(more, _)| more >= 100)
            .collect();
        grown.sort_unstable_by_key(|&(more, at)| (std::cmp::Reverse(more), at));
        let told: Vec<String> = grown
            .iter()
            .take(2)
            .map(|&(_, at)| {
                let count = now.sorrows.get(at).copied().unwrap_or(0);
                let many = &eyes.cast.sorrows[at].many;
                if count == 0 {
                    fill("none {many} now", &[("many", many)])
                } else {
                    let (count, all) = (count.to_string(), all.to_string());
                    let with = [("count", &*count), ("all", &all), ("many", many)];
                    fill("{count} of {all} {many}", &with)
                }
            })
            .collect();
        let mut lines = Vec::new();
        if !told.is_empty() {
            let with = [("reasons", joined(&told))];
            lines.extend(said(&says.because, lot, &with));
        }
        // And the gravest that happened since.
        let events = eyes.events(then.tick, now.tick.saturating_add(1));
        let grave = events
            .iter()
            .filter_map(|event| Some((eyes.story(event)?, event)))
            .filter(|(story, _)| story.weight >= 66 && !story.recap.is_empty())
            .filter(|(story, _)| (story.tone == Tone::Warm || story.tone == Tone::Grand) != falls)
            .max_by_key(|(story, event)| (story.weight, event.when));
        lines.extend(grave.and_then(|(story, event)| {
            let recap = eyes.fill(&story.recap, event)?;
            said(
                &says.after,
                lot,
                &[("recap", crate::broadcast::amid(recap))],
            )
        }));
        if lines.is_empty() {
            lines.extend(said(&says.puzzled, lot, &[]));
        }
        lines
    }

    /// When the measure at `at` is used up, going on as it has.
    fn end(&self, eyes: &Eyes<'_>, at: usize, all: &[u32], lot: usize) -> Option<Insight> {
        let measure = eyes.cast.measures.get(at).filter(|it| it.scarce)?;
        let lately = self.counts.len().saturating_sub(TURN / 2);
        let (then, now) = (self.counts.get(lately)?, self.counts.back()?);
        let value = |count: &Count| count.values.get(at).copied().unwrap_or(0);
        let gone = value(then).saturating_sub(value(now));
        let ticks = i64::try_from(now.tick.saturating_sub(then.tick)).ok()?;
        (gone > 0 && self.counts.len() >= FEWEST).then_some(())?;
        let seconds = value(now).saturating_mul(ticks) / gone / i64::from(eyes.cast.clock.max(1));
        let minutes = seconds / 60;
        (minutes <= 30).then_some(())?;
        let with = [
            ("name", measure.name.clone()),
            ("to", value(now).to_string()),
            ("minutes", minutes.max(1).to_string()),
            ("all", all.len().to_string()),
        ];
        Some(Insight {
            about: About::End(at),
            who: all.first().map_or(Entity::NONE, |&who| eyes.entity(who)),
            title: eyes.cast.analysis.title.clone(),
            tone: Tone::Tense,
            lines: vec![said(&eyes.cast.analysis.ends, lot, &with)?],
            card: self.graph(eyes, at),
            more: Vec::new(),
            studio: false,
            heat: None,
            gift: None,
            weight: 58 - i32::try_from(minutes).unwrap_or(30),
        })
    }
}

/// What is between the people: the one most cannot stand, or two at odds.
fn ties(
    eyes: &Eyes<'_>,
    people: &People,
    all: &[u32],
    past: Past<'_>,
    lot: usize,
    of: Option<Entity>,
) -> Option<Insight> {
    let (component, from, to, warmth) = &people.ties;
    let much = eyes.values(component, warmth);
    let mut felt: Vec<(i64, u32, u32)> = much
        .into_iter()
        .filter_map(|(row, value)| {
            let who = named(eyes.world, component, row, from)?;
            let whom = named(eyes.world, component, row, to)?;
            let both = all.contains(&who.slot) && all.contains(&whom.slot);
            let about = of.is_none_or(|of| of == who || of == whom);
            (both && about).then_some((value, who.slot, whom.slot))
        })
        .collect();
    felt.sort_unstable();
    let bad: Vec<(i64, u32, u32)> = felt.iter().copied().filter(|it| it.0 <= -100).collect();
    let &(worst, who, whom) = bad.first()?;
    let says = &eyes.cast.analysis;
    let back = bad.iter().find(|&&(_, by, of)| (by, of) == (whom, who));
    let mut against: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for &(_, by, of) in &bad {
        against.entry(of).or_default().push(by);
    }
    let most = against.iter().max_by_key(|(of, by)| (by.len(), **of));
    let called = |slot: u32| eyes.called(slot);
    let mut lines = Vec::new();
    let shown = if let Some((&of, by)) = most.filter(|(_, by)| by.len() >= 3) {
        let with = [
            ("who", called(of)),
            ("count", by.len().to_string()),
            ("names", deeper::few(eyes, by)),
        ];
        lines.extend(said(&says.outcast, lot, &with));
        of
    } else {
        who
    };
    let with = [("who", called(who)), ("other", called(whom))];
    let which = if back.is_some() {
        &says.feud
    } else {
        &says.scorn
    };
    lines.extend(said(which, lot, &with));
    let (one, other) = (eyes.entity(who), eyes.entity(whom));
    lines.extend(
        past(one, other)
            .and_then(|(recap, ago)| said(&says.before, lot, &[("recap", recap), ("ago", ago)])),
    );
    // Those most taken up with each other, good and bad.
    let mut links: Vec<(u32, u32, i64)> = Vec::new();
    let strong = felt.iter().filter(|it| it.0.abs() >= 100);
    let mut strong: Vec<_> = strong.copied().collect();
    strong.sort_by_key(|&(value, by, of)| {
        (
            std::cmp::Reverse(value.abs() + if value < 0 { 400 } else { 0 }),
            by,
            of,
        )
    });
    let mut nodes: Vec<u32> = vec![shown];
    for (value, by, of) in strong {
        let new = [by, of]
            .into_iter()
            .filter(|it| !nodes.contains(it))
            .count();
        if nodes.len() + new > 7 || links.len() >= 12 {
            continue;
        }
        for slot in [by, of] {
            if !nodes.contains(&slot) {
                nodes.push(slot);
            }
        }
        links.push((by, of, value));
    }
    Some(Insight {
        about: About::Ties,
        who: eyes.entity(shown),
        title: says.ties_title.clone(),
        tone: Tone::Funny,
        lines,
        card: Card::Web {
            title: says.ties_title.to_uppercase(),
            nodes: nodes.into_iter().map(|slot| (slot, called(slot))).collect(),
            links,
        },
        more: Vec::new(),
        studio: false,
        heat: None,
        gift: None,
        weight: 26 + i32::try_from((worst.abs() / 50).min(16)).unwrap_or(0),
    })
}

/// A family: the parents, the children and theirs, of whoever has the most.
fn family(
    eyes: &Eyes<'_>,
    people: &People,
    all: &[u32],
    lot: usize,
    of: Option<Entity>,
) -> Option<Insight> {
    let (component, parent, child) = &people.kin;
    let id = eyes.world.component_id(component)?;
    let kin: Vec<(u32, u32)> = eyes
        .world
        .set(id)?
        .slots()
        .iter()
        .filter_map(|&row| {
            let parent = named(eyes.world, component, row, parent)?;
            let child = named(eyes.world, component, row, child)?;
            Some((parent.slot, child.slot))
        })
        .collect();
    let children = |of: u32| -> Vec<u32> {
        let mut own: Vec<u32> = kin.iter().filter(|it| it.0 == of).map(|it| it.1).collect();
        own.sort_unstable();
        own.dedup();
        own
    };
    let below = |of: u32| -> usize {
        let own = children(of);
        own.len()
            + own
                .iter()
                .map(|&child| children(child).len())
                .sum::<usize>()
    };
    // Whoever has the most, turn about among those that have any.
    let mut heads: Vec<(usize, u32)> = all
        .iter()
        .map(|&who| (below(who), who))
        .filter(|&(many, _)| many > 0)
        // Its own, or, with no child, that of a parent.
        .filter(|&(_, who)| of.is_none_or(|of| of.slot == who || kin.contains(&(who, of.slot))))
        .collect();
    heads.sort_unstable_by(|a, b| b.cmp(a));
    let turn = lot.checked_rem(heads.len().min(3))?;
    let &(many, who) = heads.get(turn)?;
    let own = children(who);
    let parents =
        |of: u32| -> Vec<u32> { kin.iter().filter(|it| it.1 == of).map(|it| it.0).collect() };
    let mut partners: Vec<u32> = own.iter().flat_map(|&child| parents(child)).collect();
    partners.sort_unstable();
    partners.dedup();
    partners.retain(|&it| it != who);
    let names = |slots: &[u32]| {
        joined(
            &slots
                .iter()
                .map(|&slot| eyes.called(slot))
                .collect::<Vec<_>>(),
        )
    };
    let says = &eyes.cast.analysis;
    let with = [
        ("who", eyes.called(who)),
        ("count", own.len().to_string()),
        ("names", names(&own)),
        ("other", names(&partners)),
        ("many", many.to_string()),
        ("all", all.len().to_string()),
    ];
    let mut lines: Vec<String> = said(&says.family, lot, &with).into_iter().collect();
    if turn == 0 && many * 4 >= all.len() {
        lines.extend(said(&says.founder, lot, &with));
    }
    let node = |slot: u32| (slot, eyes.called(slot));
    let shown = [&parents(who)[..], &[who], &partners, &own].concat();
    let gone = shown.into_iter();
    let dead = gone.filter(|&slot| eyes.dead(eyes.entity(slot))).collect();
    Some(Insight {
        about: About::Family,
        who: eyes.entity(who),
        title: says.family_title.clone(),
        tone: Tone::Warm,
        lines,
        card: Card::Tree {
            title: format!("{}: {}", says.family_title, eyes.called(who)).to_uppercase(),
            above: parents(who).into_iter().map(node).collect(),
            pair: std::iter::once(who)
                .chain(partners.iter().copied().take(2))
                .map(node)
                .collect(),
            below: own
                .into_iter()
                .take(6)
                .map(|slot| (slot, eyes.called(slot), children(slot).len()))
                .collect(),
            dead,
        },
        more: Vec::new(),
        studio: false,
        heat: None,
        gift: None,
        weight: 27,
    })
}

/// What the court has had to do of late.
fn court(eyes: &Eyes<'_>, people: &People, lot: usize, of: Option<Entity>) -> Option<Insight> {
    let now = eyes.world.tick();
    let events = eyes.events(0, now.saturating_add(1));
    let of_court = |event: &&crate::Event| {
        eyes.story(event)
            .is_some_and(|story| people.court.contains(&story.what))
    };
    let its = |event: &&crate::Event| of.is_none_or(|of| of == event.who);
    let cases = events.iter().filter(of_court).filter(its);
    let cases: Vec<&crate::Event> = cases.collect();
    // One is no matter to go through the book for.
    let last = cases.last().filter(|_| cases.len() > 1)?;
    let mut times: BTreeMap<Entity, usize> = BTreeMap::new();
    for case in &cases {
        *times.entry(case.who).or_default() += 1;
    }
    let (&most, &many) = times.iter().max_by_key(|&(who, many)| (many, who.slot))?;
    let says = &eyes.cast.analysis;
    let with = [
        ("count", cases.len().to_string()),
        ("who", eyes.called(most.slot)),
        ("times", many.to_string()),
        ("last", eyes.called(last.who.slot)),
    ];
    let mut lines: Vec<String> = said(&says.court, lot, &with).into_iter().collect();
    if many >= 3 {
        lines.extend(said(&says.again, lot, &with));
        lines.extend(eyes.motive(most, lot));
    }
    let row = |case: &&crate::Event| {
        let story = eyes.story(case)?;
        let recap = eyes.fill(&story.recap, case)?;
        Some((
            crate::broadcast::ago(now, case.when, eyes.cast.clock),
            recap,
        ))
    };
    Some(Insight {
        about: About::Court,
        who: most,
        title: says.court_title.clone(),
        tone: Tone::Grand,
        lines,
        card: Card::List {
            title: says.court_title.to_uppercase(),
            rows: cases.iter().rev().take(6).filter_map(row).collect(),
        },
        more: Vec::new(),
        studio: false,
        heat: None,
        gift: None,
        weight: 28,
    })
}

/// How something is spread over the people, by bars.
fn shared(
    eyes: &Eyes<'_>,
    at: usize,
    share: &antwika_render_wgpu::appearance::Share,
    all: &[u32],
    lot: usize,
) -> Option<Insight> {
    let bars: Vec<(String, i64, Option<u32>)> = match &share.of {
        Spread::Bands(component, field, bands) => {
            let values = eyes.values(component, field);
            let mut many = vec![0_i64; bands.len()];
            for value in all.iter().filter_map(|who| values.get(who)) {
                let band = bands.iter().position(|it| *value >= i64::from(it.0));
                many.iter_mut()
                    .skip(band.unwrap_or(0))
                    .take(1)
                    .for_each(|it| *it += 1);
            }
            let names = bands.iter().map(|it| it.1.clone());
            names
                .zip(many)
                .map(|(name, many)| (name, many, None))
                .collect()
        }
        Spread::Flags(component, field, names) => {
            let values = eyes.values(component, field);
            let mut many: Vec<(i64, String)> = names
                .iter()
                .enumerate()
                .map(|(bit, name)| {
                    let has = all.iter().filter_map(|who| values.get(who));
                    let has = has.filter(|value| (**value >> bit) & 1 == 1).count();
                    (i64::try_from(has).unwrap_or(0), name.clone())
                })
                .filter(|it| it.0 > 0)
                .collect();
            many.sort_by_key(|it| std::cmp::Reverse(it.0));
            let few = many.into_iter().take(7);
            few.map(|(many, name)| (name, many, None)).collect()
        }
        Spread::Ranks(component, field) => {
            let values = eyes.values(component, field);
            let mut each: Vec<(i64, u32)> = all
                .iter()
                .filter_map(|&who| Some((*values.get(&who)?, who)))
                .collect();
            each.sort_unstable_by(|a, b| b.cmp(a));
            let long = each.len();
            // The first and the last of many.
            let shown = each
                .into_iter()
                .enumerate()
                .filter(|&(rank, _)| long <= 7 || rank < 4 || rank + 3 >= long);
            shown
                .map(|(_, (value, who))| (eyes.called(who), value, Some(who)))
                .collect()
        }
    };
    let most = bars.iter().max_by_key(|bar| bar.1)?;
    let least = bars.iter().min_by_key(|bar| bar.1)?;
    // Nothing to see where all are alike, or all of one band.
    let some = bars.iter().filter(|bar| bar.1 != 0).count();
    (most.1 != least.1 && some > 1).then_some(())?;
    let with = [
        ("top", most.0.clone()),
        ("high", most.1.to_string()),
        ("bottom", least.0.clone()),
        ("low", least.1.to_string()),
        ("all", all.len().to_string()),
    ];
    // One that stands far apart from the middle of them (D-569).
    let mut middle: Vec<i64> = bars.iter().map(|bar| bar.1.abs()).collect();
    middle.sort_unstable();
    let times = most.1 / middle[middle.len() / 2].max(1);
    let with_times = [("top", most.0.clone()), ("times", times.to_string())];
    let apart = (times >= APART && bars.len() > 2)
        .then(|| said(&eyes.cast.analysis.apart, lot, &with_times));
    let shown = most.2.or(all.get(lot.checked_rem(all.len())?).copied())?;
    let told = Insight {
        about: About::Share(at),
        who: eyes.entity(shown),
        title: eyes.cast.analysis.title.clone(),
        tone: Tone::Plain,
        lines: std::iter::once(said(&share.say, lot, &with)?)
            .chain(apart.flatten())
            .collect(),
        card: Card::Bars {
            title: share.title.clone(),
            bars,
        },
        more: Vec::new(),
        studio: false,
        heat: None,
        gift: None,
        weight: 24,
    };
    // And then one of them, closer (D-563).
    Some(deeper::whose(eyes, told, shown, lot))
}

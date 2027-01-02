//! What the channel shows next (D-551). It goes on in parts: it stays with one
//! dwarf for half a minute or more, says who it is, what it is at, what comes
//! of it and what lies behind it, and only then goes on, to one that has to do
//! with it if there is one. It knows what comes, the engine being some way
//! ahead of what is shown (D-550), as those who make live television do: it is
//! there before a thing happens, and not on its way when it does.

use super::{Director, Event, Eyes, Making, Of, Shot, reading};
use crate::insight::About;
use antwika_domain::entity::Entity;
use antwika_render_wgpu::appearance::Tone;
use antwika_render_wgpu::tongue::{fill, say};
use std::collections::BTreeMap;

/// How long a part lasts, in seconds: at the least, unless there is nothing
/// more to show of it; and at the most, but for what is under way.
const LEAST: f32 = 34.0;
const MOST: f32 = 75.0;
const STAKES_MOST: f32 = 110.0;
/// How long it stays on after the last there was to tell of it.
const AFTER: f32 = 9.0;
/// How long it watches on without a word at a time, and in all.
const WATCHES: f32 = 2.2;
const IDLE: f32 = 8.0;
/// How long till what one is at is told of again.
const AGAIN: f32 = 14.0;
/// How long before a grave thing it goes there, and how long before any it
/// does not leave.
const EVE: f32 = 9.0;
const SOON: f32 = 14.0;
/// What a story weighs that is worth waiting for, and that cuts in on a
/// word said of the same one.
pub(super) const TELLING: i32 = 40;
/// What a story weighs that is worth cutting in on another's part.
pub(super) const GRAVE: i32 = 90;
/// What a scene weighs in which much is at stake, a fight or a flight.
const STAKES: i32 = 70;
/// How often it looks for what would cut in, in seconds.
const LOOKS: f32 = 0.7;
/// How long it stays with one before something grave of another takes it away from it
/// (D-683): so much time, however much happens. Of what comes meanwhile the weightiest is
/// told of, and the rest runs by along the foot.
const SETTLED: f32 = 22.0;
/// How long after it came on, and how often, in seconds, the colony as a whole is told
/// of (D-685); and how long there is between two fights that are counted, unless one
/// was of many.
const SUMS: (f32, f32) = (5.0, 170.0);
const COUNTS: f32 = 100.0;
/// How soon one that goes up or down goes on doing so, for it to be one way, in seconds
/// of play; and how long one must be on a level to have stopped there, if what comes is
/// not known.
const GOES_ON: f32 = 5.0;
const STOPPED: f32 = 0.6;
/// How little time there is before something happens to say anything else first,
/// and how much there must be to look behind the one it is with, in seconds.
pub(super) const SHORT: f32 = 3.0;
const BEHIND: f32 = 12.0;
/// How near the other of the two must be to be shown with it, in tiles.
const NEAR: f32 = 14.0;
/// How high the view is in a part, in tiles: the same all through it.
const TILES: f32 = 10.0;
/// How many insights a part has at the most, and after how many parts comes
/// one that is of them all, or the story so far.
const INSIGHTS: usize = 2;
const BETWEEN: usize = 2;
/// How many it remembers to have stayed with, not to go back to so soon.
const LED: usize = 6;
/// After how many parts comes a word for the game, and after how many a walk
/// round it all (D-563).
const ADVERTS: usize = 5;
const TOURS: usize = 6;
/// And after how many comes how the game itself works (D-631).
const WORKS: usize = 6;
/// How high the view is on a walk, in tiles, and how far along what one makes
/// must have been to be done when it is gone, in thousandths.
const WALKS: f32 = 15.0;
/// How many seconds of play there are between two things made that it tells of.
const CHEERS: u64 = 120;
/// What a story asks for that has a fight counted once it is over.
pub(super) const FIGHT: &str = "fight";
const NEARLY: u16 = 600;
/// How long before a fight, and how long after one, it does not leave the colony for
/// anything else, in seconds of play (D-615).
const BRACES: f32 = 12.0;
const SETTLES: f32 = 9.0;
/// How often the world to come is looked at, in seconds of play.
const SAMPLED: u64 = 1;

/// A part of the show: whom it stays with.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Part {
    pub(super) lead: Entity,
    /// Who else it is about, if anybody.
    with: Entity,
    age: f32,
    lasts: f32,
    /// How long it has watched on with nothing to say.
    idle: f32,
    beats: usize,
    insights: usize,
    /// Whether it was told what the one was through before.
    pub(super) recalled: bool,
    /// What each was at that was told of, and how long ago.
    told: BTreeMap<(Of, Entity), f32>,
}

impl Part {
    /// How high the view is, in tiles, for something of `weight`.
    pub(super) fn tiles(&self, weight: i32, wants: f32) -> f32 {
        if weight >= STAKES { wants } else { TILES }
    }

    fn has(&self, who: Entity) -> bool {
        who != Entity::NONE && (who == self.lead || who == self.with)
    }

    /// Whether `event` is of whom it stays with.
    fn of(&self, event: &Event) -> bool {
        event.who == self.lead || event.other == self.lead
    }
}

/// What is known of the world to come.
#[derive(Clone, Debug, Default)]
pub(super) struct Coming {
    /// What will have happened, the first first.
    pub(super) events: Vec<Event>,
    /// Up to when it is known, and when it was last looked at what goes on.
    known: u64,
    sampled: u64,
    /// Since when it is known what goes on.
    since: u64,
    /// Until when each is in something where much is at stake.
    stakes: BTreeMap<Entity, u64>,
    /// What each is at, from when till when (D-585).
    pub(super) runs: Vec<Run>,
    /// To which level, and where on it, each comes when (D-689), the first first.
    levels: BTreeMap<Entity, Vec<Comes>>,
}

/// One that comes to another level: when, where, and to which.
type Comes = (u64, (f32, f32), i32);

/// Something that goes on for a while: as it was first seen, and the last tick it
/// was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Run {
    pub(super) event: Event,
    pub(super) to: u64,
}

impl Coming {
    /// Whether all that goes on for any while at `tick` is known.
    pub(super) fn covers(&self, tick: u64) -> bool {
        (self.since + 1..self.sampled).contains(&tick)
    }
}

impl Eyes<'_> {
    /// Those who fight, or did till a while ago, where it can be seen: each, whom it
    /// is at, and when it was over, if it is.
    fn fighters(&self) -> Vec<(Entity, Entity, Option<u64>)> {
        let Some(deeper) = self.deeper() else {
            return Vec::new();
        };
        let fights = &deeper.fights;
        let of = fights.component.as_str();
        let all = crate::sheet::column(self.world, of, &fights.ended).into_iter();
        let all = all.filter_map(|(slot, ended)| {
            let who = self.entity(slot);
            let lit = self.find(who).is_some_and(|(_, place)| self.lit(place));
            let foe = crate::sheet::word(self.world, of, slot, &fights.foe);
            let foe = foe.map_or(Entity::NONE, |foe| self.entity(foe));
            lit.then(|| (who, foe, (ended > 0).then_some(u64::from(ended))))
        });
        all.collect()
    }
}

impl Director {
    /// Whether there is a fight on, about to be or only just over: the view stays with
    /// the colony for it (D-615).
    pub(super) fn fights(&self, eyes: &Eyes<'_>) -> bool {
        let now = eyes.world.tick();
        let soon = now + self.ticks(eyes, BRACES);
        let past = self.ticks(eyes, SETTLES);
        let comes = self
            .bills
            .keys()
            .any(|(_, when)| (now..=soon).contains(when));
        let was = |ended: Option<u64>| ended.is_none_or(|at| now < at + past);
        comes || eyes.fighters().into_iter().any(|(.., ended)| was(ended))
    }

    /// Whether there is a fight on now.
    pub(super) fn brawls(&self, eyes: &Eyes<'_>) -> bool {
        eyes.fighters().iter().any(|it| it.2.is_none())
    }

    /// Those in a fight that is on and not shown, if none is: where the view is to be.
    fn missed(&self, eyes: &Eyes<'_>) -> Option<(Entity, Entity)> {
        let on = eyes.fighters().into_iter().filter(|it| it.2.is_none());
        let on: Vec<(Entity, Entity)> = on.map(|(who, foe, _)| (who, foe)).collect();
        let part = self.part.as_ref();
        let with = on.iter().any(|it| part.is_some_and(|part| part.has(it.0)));
        on.first().copied().filter(|_| !with)
    }

    /// Takes note of what comes, `ahead` being the world some way on from the
    /// tick `now` that is shown.
    pub fn foresee(&mut self, ahead: &Eyes<'_>, now: u64) {
        let to = ahead.world.tick();
        let coming = &mut self.coming;
        if coming.known < now || coming.known > to {
            *coming = Coming {
                known: now,
                sampled: now,
                since: to,
                ..Coming::default()
            };
        }
        let kept = now.saturating_sub(crate::ahead::KEEPS);
        coming.events.retain(|event| event.when >= kept);
        coming.runs.retain(|run| run.to >= kept);
        coming.stakes.retain(|_, until| *until >= now);
        // The last of each is where it is.
        for comes in coming.levels.values_mut() {
            let old = comes.iter().rposition(|it| it.0 < kept).unwrap_or(0);
            comes.drain(..old);
        }
        for slot in ahead.people() {
            let who = ahead.entity(slot);
            let Some((_, (at, level))) = ahead.find(who) else {
                continue;
            };
            let all = coming.levels.entry(who).or_default();
            if all.last().is_none_or(|last| last.2 != level) {
                all.push((to, at, level));
            }
        }
        let every = SAMPLED.saturating_mul(u64::from(ahead.cast.clock.max(1)));
        if to < coming.sampled.saturating_add(every) {
            return;
        }
        let news = ahead.events(coming.known, to);
        coming.events.extend(news);
        let last = coming.sampled;
        (coming.known, coming.sampled) = (to, to);
        for scene in ahead.scenes() {
            let mut runs = coming.runs.iter_mut().rev();
            let is = |run: &&mut Run| {
                run.to >= last && (run.event.of, run.event.who) == (scene.of, scene.who)
            };
            match runs.find(is) {
                Some(run) => run.to = to,
                None => coming.runs.push(Run { event: scene, to }),
            }
            let weight = ahead.scene(&scene).map_or(0, |(_, it)| it.weight);
            if weight >= STAKES {
                coming.stakes.insert(scene.who, to);
            }
        }
        self.bills(ahead, now);
    }

    /// What is next, once what is on is over, or something cuts in.
    pub(super) fn direct(&mut self, eyes: &Eyes<'_>, passed: f32) {
        self.part.iter_mut().for_each(|part| {
            part.age += passed;
            part.told.values_mut().for_each(|age| *age += passed);
        });
        // What is to be said as something happens waits for that (D-585).
        if let Some(cue) = self.cue.clone() {
            self.cued(eyes, cue);
            return;
        }
        let on = self.shot.as_ref();
        let over = on.is_none_or(|shot| shot.age >= shot.lasts);
        // What it began to say it says out.
        let held = on.is_none_or(|shot| {
            let said = shot.lines.first().map_or(0.0, |line| reading(line));
            shot.age >= super::ON.max(said)
        });
        self.looked += passed;
        // Nor is it called away from what is told away from the colony, which waits.
        let studio = on.is_some_and(|shot| shot.studio);
        if !over && (studio || !held || self.looked < LOOKS) {
            return;
        }
        self.looked = 0.0;
        let weighs = |event: &Event| eyes.story(event).map_or(0, |it| it.weight);
        let part = self.part.clone();
        let settled = part.as_ref().is_none_or(|part| part.age >= SETTLED);
        let mine = |event: &Event| part.as_ref().is_some_and(|part| part.of(event));
        // Something grave, of another: a part of its own; as it is about to
        // happen, or, that being missed, back to when it did.
        let now = eyes.world.tick();
        let soon = now + self.ticks(eyes, super::cut::BEFORE + 1.0);
        let untold = self.untold(eyes);
        let grave = untold.iter().copied();
        let grave =
            grave.filter(|event| event.when <= soon && !mine(event) && weighs(event) >= GRAVE);
        let best = grave.max_by_key(weighs);
        let shown = on.map_or(0, |shot| shot.weight);
        // Between two lines, not amid one.
        let between = over || on.is_none_or(|shot| shot.at().1 < LOOKS * 1.5);
        let best = best.filter(|event| settled && between && weighs(event) > shown);
        if let Some(event) = best {
            // Whether it leaves another's part before that is over.
            let amid = part.as_ref().is_some_and(|part| part.age < part.lasts);
            self.begin(eyes, event.who, event.other);
            self.stage(eyes, event, !over || amid);
            return;
        }
        // On with the walk it is on, through the place just found or all of it.
        let walking = !self.walk.is_empty() || self.found.is_some();
        if walking && (!over || self.walks(eyes)) {
            return;
        }
        // What a fight came to, as soon as it is over (D-563).
        if over && self.owes == FIGHT && self.counts(eyes) {
            return;
        }
        // What the one it is with has just made.
        if self.made(eyes) {
            return;
        }
        if !over {
            return;
        }
        // Something of the one it is with, about to happen or just missed.
        let stakes = self.at_stake(eyes);
        let own = self
            .own(eyes, stakes)
            .filter(|event| self.room(eyes, event) < SHORT);
        if let Some(event) = own {
            self.stage(eyes, event, false);
            return;
        }
        // About to happen to another: it is there before it does.
        let within = now + self.ticks(eyes, EVE);
        let mut eve = untold.into_iter();
        let eve = eve.find(|event| {
            let grave = !mine(event) && event.when <= within && weighs(event) >= GRAVE;
            grave && eyes.find(event.who).is_some()
        });
        if let Some(event) = eve.filter(|_| !stakes && settled) {
            self.begin(eyes, event.who, event.other);
            self.enters(eyes);
            return;
        }
        // A fight goes on elsewhere: to that (D-615).
        if let Some((who, foe)) = self.missed(eyes).filter(|_| !stakes && settled) {
            self.begin(eyes, who, foe);
            self.goes_on(eyes, true);
            return;
        }
        if self.goes_on(eyes, stakes) || self.sums_up(eyes) {
            return;
        }
        if self.part.take().is_some() {
            self.parts = self.parts.saturating_add(1);
            // Between two, what will not wait; and every other time what is of
            // them all: away from the colony, or over it.
            // None of it while there is a fight (D-615).
            let free = !self.fights(eyes);
            let turn = self.parts.checked_rem(BETWEEN) == Some(0);
            // And, now and then, a word for the game; or a walk round.
            if self.parts.checked_rem(TOURS) == Some(TOURS / 2) && free && self.sets_out(eyes) {
                return;
            }
            if self.parts.checked_rem(ADVERTS) == Some(ADVERTS - 1) && free && self.advertises(eyes)
            {
                return;
            }
            let due = self.parts >= self.revealed + WORKS;
            let whom = if due { Vec::new() } else { eyes.people() };
            let whom: Vec<Entity> = whom.into_iter().map(|slot| eyes.entity(slot)).collect();
            if (due || self.seeks()) && free && self.reveals(eyes, &whom) {
                return;
            }
            if (self.urgent(eyes) || turn) && self.feature(eyes) {
                return;
            }
            let other = free && self.parts.checked_rem(BETWEEN + 1) == Some(1);
            if other && self.parts > 1 && (self.explain(eyes, None) || self.recap(eyes, None)) {
                return;
            }
        }
        match self.next(eyes) {
            Some((who, other)) => {
                self.begin(eyes, who, other);
                // Still with the same one, it needs no telling who that is.
                let same = self.spoke == Some(who);
                if !same || !self.goes_on(eyes, stakes) {
                    self.enters(eyes);
                }
            }
            // Nothing goes on at all: time to look back, once, and wait over
            // the colony; never away from it, where it stands still.
            None => {
                let on = self.shot.as_ref();
                let looked = on.is_some_and(|it| it.event.who == Entity::NONE && !it.studio);
                let away = on.is_some_and(|it| it.studio);
                if looked && self.watched < IDLE {
                    self.watched += WATCHES;
                    self.shot
                        .iter_mut()
                        .for_each(|shot| shot.lasts = shot.age + WATCHES);
                    return;
                }
                self.watched = 0.0;
                // What was worked out of the colony, before what was told is
                // told once more.
                let more = (!away && self.feature(eyes)) || self.explain(eyes, None);
                if !more && !self.recap(eyes, None) {
                    self.open(eyes);
                }
            }
        }
    }

    /// Counts the fight that is over, if it is time to: one of many always, one of two
    /// not if another was just counted. Whether it did.
    fn counts(&mut self, eyes: &Eyes<'_>) -> bool {
        let told = crate::deeper::fight(eyes, &self.almanac.brawls, 0);
        let crowd = |it: &crate::insight::Insight| matches!(it.card, crate::Card::Sides { .. });
        let rested = self.counted.is_none_or(|last| self.age >= last + COUNTS);
        match told {
            Some(it) if rested || crowd(&it) => self.feature(eyes),
            // It is let go of: that is no news any more by then.
            Some(_) => {
                self.owes.clear();
                false
            }
            None => false,
        }
    }

    /// Tells of the colony as a whole, if it is time to (D-685): soon after the channel
    /// came on, and then now and then.
    fn sums_up(&mut self, eyes: &Eyes<'_>) -> bool {
        let due = self.summed.map_or(SUMS.0, |last| last + SUMS.1);
        if self.age < due || self.fights(eyes) {
            return false;
        }
        let lot = self.lot() as usize;
        let told = crate::deeper::colony(eyes, &self.almanac, lot);
        let told = told.and_then(|it| Some((eyes.find(it.who)?.1, it)));
        let any = told.is_some();
        told.into_iter().for_each(|(place, it)| {
            self.summed = Some(self.age);
            self.present(eyes, it, Entity::NONE, place);
        });
        any
    }

    /// Where `who`, on `level` and on its way through more, comes to stop, as far as that
    /// is known: the last of the levels it comes to one right after another.
    pub(super) fn stops(
        &self,
        eyes: &Eyes<'_>,
        who: Entity,
        level: i32,
    ) -> Option<((f32, f32), i32)> {
        let now = eyes.world.tick();
        let (soon, hence) = (self.ticks(eyes, GOES_ON), self.ticks(eyes, 0.7));
        let all = self.coming.levels.get(&who)?;
        // From where it is: what is ahead is looked at every few ticks.
        let on = all
            .iter()
            .rposition(|it| it.0 <= now + hence && it.2 == level)?;
        let mut last = all[on];
        let mut from = now.max(last.0);
        for next in &all[on + 1..] {
            if next.0 > from + soon {
                break;
            }
            (last, from) = (*next, next.0);
        }
        Some((last.1, last.2)).filter(|it| it.1 != level)
    }

    /// Lets `passed` seconds go by of whom it is with being on its level.
    pub(super) fn stands_still(&mut self, eyes: &Eyes<'_>, passed: f32) {
        let who = self.shot.as_ref().map(|shot| shot.event.who);
        let level = who.and_then(|who| eyes.find(who)).map(|it| it.1.1);
        self.steady = match level {
            Some(level) if level == self.steady.0 => (level, self.steady.1 + passed),
            level => (level.unwrap_or(self.steady.0), 0.0),
        };
    }

    /// Whether whom it is with has stopped on the level it is on: what comes says so, or,
    /// that not being known, it has been there for a moment.
    pub(super) fn stays(&self, eyes: &Eyes<'_>) -> bool {
        let who = self.shot.as_ref().map(|shot| shot.event.who);
        let known = who.is_some_and(|who| self.coming.levels.contains_key(&who));
        let ahead = self.coming.known > eyes.world.tick() + self.ticks(eyes, GOES_ON);
        (known && ahead) || self.steady.1 >= STOPPED
    }

    /// Says a word for the game, if there is any.
    fn advertises(&mut self, eyes: &Eyes<'_>) -> bool {
        // One after another, not the same twice.
        let lot = self.parts / ADVERTS + self.seed as usize;
        let advert = crate::deeper::advert(eyes, lot);
        let place = advert.and_then(|it| Some((eyes.find(it.who)?.1, it)));
        let told = place.is_some();
        place
            .into_iter()
            .for_each(|(place, it)| self.present(eyes, it, Entity::NONE, place));
        told
    }

    /// Shows how the game itself works, one piece of it after another (D-631), or, of
    /// `whom`, if that is anybody, how one finds its way: whether there was any to show.
    fn reveals(&mut self, eyes: &Eyes<'_>, whom: &[Entity]) -> bool {
        let lot = self.lot() as usize;
        let told = if whom.is_empty() {
            crate::works::told(eyes, self.last.0, |about| self.told_at(about), lot)
        } else {
            crate::works::way(eyes, whom, lot)
        };
        let told = told.and_then(|it| Some((eyes.find(it.who)?.1, it)));
        let any = told.is_some();
        told.into_iter().for_each(|(place, it)| {
            self.revealed = self.parts;
            let of = if it.studio { Entity::NONE } else { it.who };
            self.present(eyes, it, of, place);
        });
        any
    }

    /// When `about` was last told of, by how much was before it, if it was.
    fn told_at(&self, about: About) -> Option<usize> {
        self.used.get(&format!("{about:?}")).copied()
    }

    /// Whether it is time to show how one finds its way, as soon as the one it is with
    /// has far to go: seldom is anybody on a long way just as a part ends.
    fn seeks(&self) -> bool {
        let others = [About::Mind, About::Tick, About::Ports];
        let turn = others.map(|about| self.told_at(about)).into_iter().min();
        turn.is_some_and(|others| self.told_at(About::Search) <= others)
            && self.parts >= self.revealed + WORKS / 2
    }

    /// How far from its middle the view reaches on a walk, across and down, in tiles.
    fn walks_by(&self) -> (f32, f32) {
        let tiles = WALKS / self.close;
        let (wide, high) = self.screen;
        let zoom = (high / tiles).min(wide / (tiles * 0.75)).max(1e-3);
        (wide / zoom / 2.0 - 0.5, high / zoom / 2.0 - 0.5)
    }

    /// Sets out on a walk round the place, if there is enough of it.
    fn sets_out(&mut self, eyes: &Eyes<'_>) -> bool {
        let lot = self.lot() as usize;
        // From sight to sight, or from district to district, in turn.
        let sights = crate::deeper::tour(eyes, self.walks_by(), lot);
        let districts = crate::deeper::districts(eyes, self.walks_by(), lot);
        let walk = if self.parts / TOURS % 2 == 1 {
            districts.or(sights)
        } else {
            sights.or(districts)
        };
        self.walk = walk.unwrap_or_default().into();
        self.walks(eyes)
    }

    /// Goes on to the next stop of the walk; or sets out through the place that
    /// was found, once what there was to tell of finding it is told.
    fn walks(&mut self, eyes: &Eyes<'_>) -> bool {
        if let Some(found) = self.found.take() {
            let lot = self.lot() as usize;
            let walk = crate::deeper::found(eyes, found, self.walks_by(), lot);
            self.walk = walk.unwrap_or_default().into();
            self.part = None;
        }
        let Some(stop) = self.walk.pop_front() else {
            return false;
        };
        let left = self.walk.len();
        let event = Event {
            of: Of::Insight(About::Tour),
            who: Entity::NONE,
            other: Entity::NONE,
            when: eyes.world.tick(),
            amount: i32::try_from(left).unwrap_or(0),
            at: stop.at,
            level: stop.level,
        };
        self.shown(&event);
        let lasts = reading(&stop.line).max(4.0) + super::BREATH;
        self.air(Shot {
            event,
            title: stop.title.to_uppercase(),
            link: match left {
                0 => say("The last stop"),
                1 => say("One more stop"),
                left => fill("{left} more stops", &[("left", &left.to_string())]),
            },
            lines: vec![stop.line],
            tone: Tone::Warm,
            names: Vec::new(),
            card: None,
            more: Vec::new(),
            studio: false,
            heat: stop.heat,
            gift: None,
            since: Vec::new(),
            stamp: None,
            breaking: false,
            lands: 0.0,
            runs: None,
            stood: false,
            feels: Vec::new(),
            gasp: None,
            tiles: WALKS,
            weight: 48,
            shake: 0.0,
            gore: 0.0,
            age: 0.0,
            lasts,
        });
        true
    }

    /// Whether the one it is with has just made something, which it then tells
    /// of: what it was making is gone, nearly done, and there is more of it.
    fn made(&mut self, eyes: &Eyes<'_>) -> bool {
        let Some(who) = self.part.as_ref().map(|part| part.lead) else {
            self.making = None;
            return false;
        };
        let now = crate::sheet::making(eyes.world, eyes.inspect, who);
        let now = now.and_then(|now| Some((now.makes.first()?.0, now.takes, now.done?)));
        let stock = |kind: u32| eyes.stock().get(&kind).copied().unwrap_or(0);
        let was = self.making.take().filter(|was| was.who == who);
        let on = now.as_ref();
        let ended = was.as_ref().filter(|was| {
            let gone = on.is_none_or(|(kind, _, done)| *kind != was.kind || *done < was.done);
            gone && was.done >= NEARLY && stock(was.kind) > was.had
        });
        let ended = ended.cloned();
        // The same it was at, a little farther; or something else, or anew.
        self.making = now.map(|(kind, takes, done)| {
            let same = was.filter(|was| was.kind == kind && was.done <= done);
            let had = same.map_or_else(|| stock(kind), |was| was.had);
            Making {
                who,
                kind,
                takes,
                done,
                had,
            }
        });
        let Some(ended) = ended else { return false };
        let now = eyes.world.tick();
        let every = CHEERS * u64::from(eyes.cast.clock.max(1));
        if self.cheered.is_some_and(|last| now < last + every) {
            return false;
        }
        self.cheered = Some(now);
        let lot = self.lot() as usize;
        let told = crate::deeper::made(eyes, who, ended.kind, &ended.takes, lot);
        let place = eyes.find(who).map(|it| it.1);
        let told = told.zip(place);
        let any = told.is_some();
        told.into_iter()
            .for_each(|(it, place)| self.present(eyes, it, who, place));
        any
    }

    /// What is known to happen after the tick `from`, up to `to`.
    pub(super) fn coming(&self, from: u64, to: u64) -> Vec<Event> {
        let coming = self.coming.events.iter();
        let soon = coming.filter(|event| event.when > from && event.when <= to);
        soon.copied().collect()
    }

    /// Whether much is at stake for the one it is with, now or right after.
    fn at_stake(&self, eyes: &Eyes<'_>) -> bool {
        let Some(part) = &self.part else {
            return false;
        };
        let soon = eyes.world.tick() + u64::from(eyes.cast.clock) * 6;
        let until = self.coming.stakes.get(&part.lead);
        let scenes = eyes.scenes();
        let now = scenes.iter().any(|it| {
            it.who == part.lead && eyes.scene(it).is_some_and(|(_, it)| it.weight >= STAKES)
        });
        now || until.is_some_and(|&until| until >= soon)
    }

    /// Goes on with the part that is on: whether there is more of it.
    fn goes_on(&mut self, eyes: &Eyes<'_>, stakes: bool) -> bool {
        let Some(part) = self.part.clone() else {
            return false;
        };
        // What is to come of it, soon enough to wait for.
        let own = self
            .own(eyes, stakes)
            .filter(|event| eyes.story(event).is_some_and(|it| it.weight >= TELLING));
        let waits = own.is_some_and(|event| self.room(eyes, &event) <= SOON);
        let most = if stakes || waits {
            STAKES_MOST
        } else {
            part.lasts
        };
        if part.age >= most || eyes.find(part.lead).is_none() {
            return false;
        }
        if self.beat(eyes, &part, stakes) {
            return true;
        }
        // Nothing to say till then: on to that.
        if let Some(event) = own {
            self.stage(eyes, event, false);
            return true;
        }
        // Nothing to say: it watches on, for a while.
        if !stakes && !waits && part.idle >= IDLE {
            return false;
        }
        self.part.iter_mut().for_each(|part| part.idle += WATCHES);
        self.shot
            .iter_mut()
            .for_each(|shot| shot.lasts = shot.age + WATCHES);
        true
    }

    /// The next there is to show in `part`: what it is at, or, turn about,
    /// what lies behind it. Whether there was any.
    fn beat(&mut self, eyes: &Eyes<'_>, part: &Part, stakes: bool) -> bool {
        self.part.iter_mut().for_each(|part| part.beats += 1);
        // Nor right after something grave: first what comes of it.
        let grave = self.shot.as_ref().is_some_and(|shot| shot.weight >= STAKES);
        let room = self.until(eyes, stakes);
        let calm = !stakes && !grave && room >= BEHIND && !self.fights(eyes);
        if calm && self.seeks() && self.reveals(eyes, &[part.lead]) {
            return true;
        }
        let behind = !stakes && !grave && part.insights < INSIGHTS && room >= BEHIND;
        if behind && part.beats % 2 == 1 && self.behind(eyes, part.lead) {
            return true;
        }
        let place = |who: Entity| eyes.find(who).map(|(_, place)| place);
        let by = place(part.lead);
        let near = |event: &Event| {
            by.is_some_and(|((x, y), level)| {
                level == event.level && (event.at.0 - x).hypot(event.at.1 - y) < NEAR
            })
        };
        let fresh = |it: &Event| {
            let told = part.told.get(&(it.of, it.who));
            part.has(it.who) && near(it) && told.is_none_or(|&age| age >= AGAIN)
        };
        let weight = |it: &Event| {
            let own = if it.who == part.lead { 12 } else { 0 };
            eyes.scene(it).map_or(0, |(_, it)| it.weight) + own
        };
        if let Some((scene, at)) = self.pick(eyes, room, fresh, weight) {
            self.part.iter_mut().for_each(|part| {
                part.told.insert((scene.of, scene.who), 0.0);
                part.idle = 0.0;
            });
            self.turns_to(eyes, scene, at);
            return true;
        }
        behind && self.behind(eyes, part.lead)
    }

    /// Shows something that lies behind `lead`: its family, its quarrels, what
    /// the court had to do with it.
    fn behind(&mut self, eyes: &Eyes<'_>, lead: Entity) -> bool {
        let told = !eyes.dead(lead) && self.explain(eyes, Some(lead));
        let more = usize::from(told);
        self.part.iter_mut().for_each(|part| part.insights += more);
        told
    }

    /// The part goes on for a while after something of it is told.
    pub(super) fn lengthens(&mut self) {
        self.part.iter_mut().for_each(|part| {
            part.lasts = part.lasts.max((part.age + AFTER).min(MOST));
            part.idle = 0.0;
        });
    }

    /// Opens the part that is on: at once with what is to come of it, if that is
    /// soon, or was just missed; else with who it is with.
    fn enters(&mut self, eyes: &Eyes<'_>) {
        let own = self.own(eyes, false);
        match own.filter(|event| self.opens_with(eyes, event)) {
            Some(event) => {
                self.last = (event.who, event.other);
                self.stage(eyes, event, false);
            }
            None => {
                self.meet(eyes);
            }
        }
    }

    /// Begins a part with `lead`, and with `with`, if that is anybody.
    fn begin(&mut self, eyes: &Eyes<'_>, lead: Entity, with: Entity) {
        // What it has to do with whom it was with (D-684).
        let place = eyes.find(lead).map(|it| it.1);
        let from = Some(self.last.0).filter(|&from| from != lead && eyes.find(from).is_some());
        self.bond = place
            .zip(from)
            .map(|(at, from)| (self.bonds(eyes).of((lead, with), at), from));
        self.led.push_back(lead);
        let over = self.led.len().saturating_sub(LED);
        self.led.drain(..over);
        let mut part = Part {
            lead,
            with,
            age: 0.0,
            lasts: LEAST,
            idle: 0.0,
            beats: 0,
            insights: 0,
            recalled: false,
            told: BTreeMap::new(),
        };
        // Till after the last that is to come of it.
        let now = eyes.world.tick();
        let last = self.coming.events.iter().rev().find(|event| {
            part.of(event) && eyes.story(event).is_some_and(|it| it.weight >= TELLING)
        });
        let last = last.map_or(0, |event| event.when.saturating_sub(now));
        let last = last as f32 / eyes.cast.clock.max(1) as f32;
        part.lasts = (last + AFTER).clamp(LEAST, MOST);
        self.part = Some(part);
    }

    /// Whom to go on with, and with whom: those with the most to show, now and
    /// soon; sooner one that has to do with the last, or is close by; and not
    /// one it has just been with.
    fn next(&self, eyes: &Eyes<'_>) -> Option<(Entity, Entity)> {
        let weight = |event: &Event| {
            let scene = eyes.scene(event).map(|(_, it)| it.weight);
            eyes.story(event).map(|it| it.weight).or(scene).unwrap_or(0)
        };
        let mut best: BTreeMap<Entity, (i32, i32, Entity)> = BTreeMap::new();
        let untold = self.untold(eyes).into_iter();
        let going = eyes.scenes().into_iter();
        for event in untold.chain(going) {
            let weight = weight(&event);
            let it = best.entry(event.who).or_insert((0, 0, Entity::NONE));
            it.1 = it.1.saturating_add(weight);
            if weight > it.0 {
                (it.0, it.2) = (weight, event.other);
            }
        }
        let bonds = self.bonds(eyes);
        // An animal has no life to tell of, only what it does to others.
        let people = eyes.people();
        let known = |who: Entity, most: i32| most >= TELLING || people.contains(&who.slot);
        let scored = best.into_iter().filter_map(|(who, (most, sum, other))| {
            known(who, most).then_some(())?;
            let bond = bonds.of((who, other), eyes.find(who)?.1).worth();
            // Nothing is too far off for what is grave.
            let bond = if most >= GRAVE { bond.max(0) } else { bond };
            // The later it was, the more it is held against it.
            let led = self.led.iter().rposition(|&it| it == who);
            let led = led.map_or(0, |at| {
                let since = self.led.len().saturating_sub(at);
                48_i32 >> i32::try_from(since.min(6)).unwrap_or(6).saturating_sub(1)
            });
            let score = most + sum.saturating_sub(most).min(100) / 5 + bond - led;
            Some((score, std::cmp::Reverse(who.slot), who, other))
        });
        scored
            .max_by_key(|&(score, slot, ..)| (score, slot))
            .map(|(_, _, who, other)| (who, other))
    }

    /// Opens the part that is on: who it is with, how that one is, and, if
    /// something is to come of it, a hint to stay.
    fn meet(&mut self, eyes: &Eyes<'_>) -> Option<()> {
        let (lead, with) = self.part.as_ref().map(|part| (part.lead, part.with))?;
        let last = self.spoke;
        self.last = (lead, with);
        let (_, (at, level)) = eyes.find(lead).filter(|_| !eyes.dead(lead))?;
        let event = Event {
            of: Of::Insight(About::One),
            who: lead,
            other: Entity::NONE,
            when: eyes.world.tick(),
            amount: 0,
            at,
            level,
        };
        let follow = &eyes.cast.follow;
        let role = eyes.does(lead.slot);
        let known = self.met.contains(&lead);
        let meets = if known { &follow.again } else { &follow.meet };
        let fills = |line: &str| {
            let line = match &role {
                Some(role) => line.replace("{role}", role),
                None => line.to_string(),
            };
            eyes.fill(&line, &event)
        };
        let mut lines: Vec<String> = self.turn(meets, fills).into_iter().collect();
        // How it has fared since it was last with it (D-568).
        let now = eyes.world.tick();
        let fares = eyes.fares(lead.slot).unwrap_or(0);
        let fortunes = eyes.fortunes();
        let worth = fortunes.iter().find(|it| it.0 == lead.slot);
        let worth = worth.map_or(0, |it| it.1);
        let left = self.left.insert(lead, (now, fares, worth));
        if let Some((when, was, had)) = left.filter(|_| known) {
            // By whichever has turned the more, a coin as ten of the other.
            // How it feels in words (D-686).
            let mood = (fares - was).abs() >= (worth - had).abs() * 10;
            let (what, from, to) = if mood {
                let feels = |fares: i64| eyes.scale("mood", fares);
                (say("mood"), feels(was), feels(fares))
            } else {
                let coins = |much: i64| crate::report::many(much, "coin");
                (say("fortune"), coins(had), coins(worth))
            };
            let ago = super::ago(now, when, eyes.cast.clock);
            let turned = from != to;
            let since = if turned { &follow.since[..] } else { &[] };
            lines.extend(self.turn(since, |line| {
                let line = line.replace("{what}", &what).replace("{ago}", &ago);
                let line = line.replace("{from}", &from);
                eyes.fill(&line.replace("{to}", &to), &event)
            }));
        }
        // Something of its own, before how it is.
        lines.extend(self.turn(&eyes.cast.details, |line| eyes.fill(line, &event)));
        let lot = self.lot() as usize;
        let why = eyes.why(lead, lot);
        if why.is_some() {
            self.reasoned.insert(lead, eyes.world.tick());
        }
        lines.extend(why);
        let comes = self.coming.events.iter().any(|event| {
            event.who == lead && eyes.story(event).is_some_and(|it| it.weight >= TELLING)
        });
        // In its own words, if it has thought of anything of late.
        let lately = u64::from(eyes.cast.clock) * 60;
        let lately = eyes.world.tick().saturating_sub(lately);
        let quote = eyes.quote(lead, lately);
        if let Some(quote) = quote.filter(|it| self.quoted.as_ref() != Some(it)) {
            lines.push(format!("\"{quote}\""));
            self.quoted = Some(quote);
        }
        if comes {
            lines.extend(self.turn(&follow.soon, |line| eyes.fill(line, &event)));
        }
        let link = self.link(eyes, &event, false, last == Some(lead));
        // Who it is, what matters of it, and its own words or what is to come.
        while lines.len() > super::TOLD + 1 {
            lines.remove(super::TOLD - 1);
        }
        self.fit(eyes, &mut lines);
        self.shown(&event);
        let lasts = lines.iter().map(|line| reading(line)).sum::<f32>() + super::BREATH;
        let lasts = lasts.max(super::ON);
        // As it fares: glad, sorry, or neither.
        let glad = (fares >= 400).then_some(Tone::Warm);
        let felt = glad.or((fares <= -250).then_some(Tone::Sad));
        let feels = felt.map_or_else(Vec::new, |tone| self.feeling(eyes, tone));
        let card = Some(eyes.profile(lead, role));
        self.air(Shot {
            event,
            title: follow.title.to_uppercase(),
            link,
            lines,
            tone: Tone::Plain,
            names: Vec::new(),
            card,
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
            feels,
            gasp: None,
            tiles: TILES,
            weight: 20,
            shake: 0.0,
            gore: 0.0,
            age: 0.0,
            lasts,
        });
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::works::tests::{colony, looking, set};

    /// How often the view went to another level, and where it is in the end, while one
    /// goes down three levels, each `each` seconds after the last, what comes being
    /// `known` or not.
    fn goes_down(each: f32, known: bool) -> (u32, i32, u32) {
        let (mut world, assets) = colony();
        let who = looking(&world, &assets);
        let who = who.entity(who.people()[0]);
        let began = world.tick();
        let (_, (at, level)) = looking(&world, &assets).find(who).unwrap();
        let mut shot = Shot::of(Tone::Plain, &["A line."], 0.0);
        shot.event.who = who;
        (shot.event.at, shot.event.level, shot.lasts) = (at, level, 99.0);
        let mut director = Director::airing(shot);
        if known {
            let comes = (0..4).map(|down| {
                let when = began + (down as f32 * each * 15.0) as u64;
                (when, at, level + down)
            });
            director.coming.levels.insert(who, comes.collect());
            director.coming.known = began + 900;
        }
        let (mut ways, mut on, mut seen) = (0, false, 0);
        for frame in 0..(each * 3.0 + 6.0) as u32 * 15 {
            world.set_tick(began + u64::from(frame));
            let down = ((frame as f32 / 15.0 / each) as i32).min(3);
            for component in ["Position", "Walker"] {
                set(&mut world, who, component, &[("z", level + down)]);
            }
            let eyes = looking(&world, &assets);
            director.step(&eyes, 1.0 / 15.0, (640.0, 360.0), &|_| None);
            let goes = director.travel.as_ref().is_some_and(|it| it.age < it.lasts);
            ways += u32::from(goes && !on);
            on = goes;
            seen += u32::from(director.camera().unwrap().1 == level + 3);
        }
        (ways, director.camera().unwrap().1 - level, seen)
    }

    #[test]
    fn down_many_levels_at_once_it_is_gone_with_once_to_where_it_stops() {
        // D-689: known, the view is there before it; not, once it has stopped.
        let (ways, last, seen) = goes_down(1.0, true);
        assert_eq!((ways, last), (1, 3));
        assert!(seen > 6 * 15, "{seen}");
        let (ways, last, later) = goes_down(0.4, false);
        assert_eq!((ways, last), (1, 3));
        assert!(later < seen);
        // With a good while on each, it is gone with each time.
        assert_eq!(goes_down(7.0, true).0, 3);
    }
}

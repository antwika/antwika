//! What is said, and what is seen meanwhile (D-585), put together as a film is
//! cut. The world shown is a tape, some way of it known before it is shown, and
//! some kept after (`ahead`): so what happens is told of as it does. The channel
//! goes to a moment a little before it, there or back, lets it be seen where that
//! is, and speaks so that the words and the blow fall together; of what goes on
//! it speaks while that does, and what else there is to say fits in between.

use super::plan::{GRAVE, TELLING};
use super::{Director, Event, Eyes, Of, Shot, WAITS, reading};
use antwika_render_wgpu::appearance::Tone;

/// How long before a thing happens the first word on it comes, in seconds of
/// play: it is written by the time it does.
const HITS: f32 = 0.8;
/// And how long before that it is seen where it will.
const SETTLES: f32 = 1.2;
/// Both.
pub(super) const BEFORE: f32 = HITS + SETTLES;
/// How long it waits for a thing where it is, sooner than cut to it.
const PATIENT: f32 = 3.5;
/// How long after it a thing may be told of without going back to it.
const LATE: f32 = 0.8;
/// How little there must be till something of one happens for it to begin with
/// that and not with who it is.
const MEETS: f32 = 5.5;
/// How long what goes on must go on yet to be told of, in seconds of play; how
/// much each second it lies ahead counts against it; and how far from now it is
/// before it is cut to.
const LINGERS: f32 = 3.2;
const SKIPS: f32 = 1.2;
const NEXT: f32 = 1.5;
/// How long a cut takes to close, and to open again.
const SHUTS: f32 = 0.24;
const OPENS: f32 = 0.34;
/// How long the way over to where a thing will happen takes at the most, with no
/// cut, in seconds of play.
const COMES: f32 = 1.4;

/// What is to be said once the world shown is at the tick `at`.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Cue {
    pub(super) event: Event,
    at: u64,
    cut: bool,
}

/// A cut to the tick `to`, and what is to be said there.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Splice {
    age: f32,
    to: u64,
    /// Whether it is there, and whether that has been seen to.
    done: bool,
    stood: bool,
    /// How many seconds of play it goes back, or on.
    leapt: f32,
    cue: Cue,
}

impl Splice {
    /// Whether it is at the very frame it opens.
    pub(super) fn opens(&self) -> bool {
        self.done && self.age <= 0.0
    }

    /// Whether what is to be shown there is.
    pub(super) fn landed(&self) -> bool {
        self.done && self.stood
    }
}

impl Director {
    /// `seconds` of play, in ticks.
    pub(super) fn ticks(&self, eyes: &Eyes<'_>, seconds: f32) -> u64 {
        (seconds * eyes.cast.clock.max(1) as f32) as u64
    }

    /// What there is to tell of that has not been, the first first: what has
    /// happened, and what is known to come.
    pub(super) fn untold(&self, eyes: &Eyes<'_>) -> Vec<Event> {
        let now = eyes.world.tick();
        let waiting = self.waiting.iter().map(|&(event, _)| event);
        let coming = self.coming(now, u64::MAX).into_iter();
        let mut all: Vec<Event> = waiting
            .chain(coming)
            .filter(|event| self.news(eyes, event))
            .collect();
        all.sort_by_key(|event| (event.when, event.of, event.who));
        all.dedup_by_key(|event| (event.when, event.of, event.who));
        all
    }

    /// The next to tell of the one it is with: what is grave before all, and
    /// nothing small while much is at stake, nor of another's than that one's
    /// own, nor once it is over.
    pub(super) fn own(&self, eyes: &Eyes<'_>, stakes: bool) -> Option<Event> {
        let lead = self.part.as_ref()?.lead;
        let now = eyes.world.tick();
        let weighs = |event: &Event| eyes.story(event).map_or(0, |it| it.weight);
        let late = now.saturating_sub(self.ticks(eyes, LATE));
        let (first, last) = self.reel.map_or((0, u64::MAX), |reel| {
            (reel.0 + self.ticks(eyes, HITS), reel.1)
        });
        let all = self.untold(eyes);
        let mut own = all.iter().filter(|event| {
            let its = event.who == lead || event.other == lead;
            let small = !stakes && event.who == lead && event.when >= late;
            // What was before the tape begins is old news, and cannot be shown.
            let shown = (event.when >= first || event.when >= late) && event.when <= last;
            its && (weighs(event) >= TELLING || small) && shown
        });
        let missed = all.iter().filter(|event| {
            (event.who == lead || event.other == lead) && event.when < now && weighs(event) >= GRAVE
        });
        missed
            .max_by_key(|event| weighs(event))
            .or_else(|| own.next())
            .copied()
    }

    /// How many seconds there are till it is to be seen where `event` is to
    /// happen: less than none, if that is past.
    pub(super) fn room(&self, eyes: &Eyes<'_>, event: &Event) -> f32 {
        let now = eyes.world.tick();
        let ticks = event.when.cast_signed() - now.cast_signed();
        ticks as f32 / eyes.cast.clock.max(1) as f32 - BEFORE
    }

    /// How many seconds there are to say something else in: what was missed has
    /// no hurry any more.
    pub(super) fn until(&self, eyes: &Eyes<'_>, stakes: bool) -> f32 {
        let own = self.own(eyes, stakes);
        let room = own.map(|event| self.room(eyes, &event));
        room.filter(|&room| room > -BEFORE).unwrap_or(f32::MAX)
    }

    /// Leaves off as many of `lines`, the last first, as do not fit in before the
    /// next thing happens to the one it is with.
    pub(super) fn fit(&self, eyes: &Eyes<'_>, lines: &mut Vec<String>) {
        let room = self.until(eyes, false);
        let mut read: f32 = lines.iter().map(|line| reading(line)).sum();
        while lines.len() > 1 && read > room {
            read -= lines.pop().map_or(0.0, |line| reading(&line));
        }
    }

    /// For how many seconds of play yet what `event` is on goes on, if it is known.
    pub(super) fn runs(&self, event: &Event, now: u64, clock: u32) -> Option<f32> {
        let mut runs = self.coming.runs.iter();
        let run = runs.find(|run| {
            let is = (run.event.of, run.event.who) == (event.of, event.who);
            is && (run.event.when..=run.to).contains(&now)
        })?;
        Some((run.to - now) as f32 / clock.max(1) as f32)
    }

    /// What goes on, now or before `room` seconds are over, that is best told of
    /// next, and from when it does: of those that are `fresh`, the weightiest that
    /// goes on for long enough, sooner one that need not be cut to.
    pub(super) fn pick(
        &self,
        eyes: &Eyes<'_>,
        room: f32,
        fresh: impl Fn(&Event) -> bool,
        weight: impl Fn(&Event) -> i32,
    ) -> Option<(Event, u64)> {
        let now = eyes.world.tick();
        let clock = eyes.cast.clock.max(1) as f32;
        let lingers = self.ticks(eyes, LINGERS);
        // Of what goes on now how long it will is known, unless it has only begun
        // to look ahead.
        let blind = !self.coming.covers(now);
        let here = eyes.scenes().into_iter().filter(|_| blind);
        let here = here.map(|event| (event, now));
        let last = self.reel.map_or(now, |reel| reel.1);
        let runs = self.coming.runs.iter().filter_map(|run| {
            let from = run.event.when.max(now);
            let long = run.to >= from + lingers || (run.to >= last && from == now);
            (long && from <= last).then_some((run.event, from))
        });
        let ahead = |from: u64| (from - now) as f32 / clock;
        // While there is a fight, only of what goes on as it does.
        let most = if self.brawls(eyes) { now } else { u64::MAX };
        let may = here
            .chain(runs)
            .filter(|(_, from)| *from <= most)
            .filter(|(event, from)| fresh(event) && ahead(*from) + LINGERS <= room.max(LINGERS));
        may.max_by_key(|(event, from)| {
            let skips = (ahead(*from) * SKIPS) as i32;
            (weight(event) - skips, std::cmp::Reverse((*from, event.who)))
        })
    }

    /// Goes to the tick `from`, if that is not now, and tells of `scene` there.
    pub(super) fn turns_to(&mut self, eyes: &Eyes<'_>, scene: Event, from: u64) {
        let now = eyes.world.tick();
        let cue = Cue {
            event: scene,
            at: from,
            cut: false,
        };
        if from <= now + self.ticks(eyes, NEXT) || !self.cuts_to(eyes, from, cue.clone()) {
            self.says(eyes, &Cue { at: now, ..cue });
        }
    }

    /// Tells of `event` as it happens (D-585): from where it is, if that is soon;
    /// else it cuts to a little before it, there or back; and of what is on the
    /// tape no more, at once.
    pub(super) fn stage(&mut self, eyes: &Eyes<'_>, event: Event, cut: bool) {
        let now = eyes.world.tick();
        self.waiting
            .retain(|(other, _)| (other.of, other.when) != (event.of, event.when));
        let old = now.saturating_sub(self.ticks(eyes, WAITS * 4.0));
        self.aired.retain(|(_, _, when)| *when >= old);
        self.aired.insert((event.of, event.who, event.when));
        self.lengthens();
        let words = event.when.saturating_sub(self.ticks(eyes, HITS));
        let cue = Cue {
            event,
            at: words,
            cut,
        };
        let there = eyes.find(event.who).map(|it| it.1);
        let near = there
            .zip(self.camera)
            .is_some_and(|((at, level), (camera, on))| {
                let far = (at.0 - camera.center.0).hypot(at.1 - camera.center.1);
                level == on && far < 9.0
            });
        let from = words.saturating_sub(self.ticks(eyes, SETTLES));
        let comes = if near { 0.0 } else { COMES };
        let soon = now + self.ticks(eyes, comes) <= words;
        if soon && words <= now + self.ticks(eyes, PATIENT) {
            self.stands(eyes, &event);
            self.cue = Some(cue);
            return;
        }
        // With no tape to cut on, it waits there, however long.
        // Nor is a fight cut short for it (D-615).
        if words > now && (!self.on_tape(from) || self.brawls(eyes)) {
            self.stands(eyes, &event);
            self.cue = Some(cue);
            return;
        }
        let just = near && now <= event.when + self.ticks(eyes, LATE) && now >= words;
        if just || !self.cuts_to(eyes, from, cue.clone()) {
            self.says(eyes, &cue);
        }
    }

    /// Whether the tick `to` can be cut to.
    fn on_tape(&self, to: u64) -> bool {
        self.reel
            .is_some_and(|(first, last)| (first..=last).contains(&to))
    }

    /// Whether the part that is on had best begin with `event`: it is soon, or was
    /// just missed, and can be shown as it happens.
    pub(super) fn opens_with(&self, eyes: &Eyes<'_>, event: &Event) -> bool {
        let room = self.room(eyes, event);
        let from = event.when.saturating_sub(self.ticks(eyes, BEFORE));
        room < MEETS && self.on_tape(from) || room.abs() < super::plan::SHORT
    }

    /// Cuts to the tick `to`, if that is on the tape, for `cue`.
    fn cuts_to(&mut self, eyes: &Eyes<'_>, to: u64, cue: Cue) -> bool {
        let now = eyes.world.tick();
        let to = to.max(self.reel.map_or(0, |reel| reel.0));
        // Back to after it happened is no use.
        let may = self.on_tape(to) && (to <= cue.at || to >= now);
        let leapt = to.cast_signed() - now.cast_signed();
        let splice = Splice {
            age: 0.0,
            to,
            done: false,
            stood: false,
            leapt: leapt as f32 / eyes.cast.clock.max(1) as f32,
            cue,
        };
        self.splice = may.then_some(splice);
        may
    }

    /// Lets `passed` seconds of a cut go by; and has it look at what it is to tell
    /// of, once it is there.
    pub(super) fn spliced(&mut self, eyes: &Eyes<'_>, passed: f32) {
        let Some(mut splice) = self.splice.take() else {
            return;
        };
        if splice.done && !splice.stood {
            splice.stood = true;
            self.making = None;
            self.leapt = splice.leapt;
            self.stands(eyes, &splice.cue.event);
            self.cue = Some(splice.cue.clone());
        } else {
            splice.age += passed;
        }
        self.splice = Some(splice).filter(|it| !it.done || it.age < OPENS);
    }

    /// What it is about to tell of, if it is.
    pub(super) fn staged(&self) -> Option<Event> {
        let splice = self.splice.as_ref().map(|splice| &splice.cue);
        let shot = self.shot.as_ref().map(|shot| shot.event);
        let cue = self.cue.as_ref().or(splice).map(|cue| cue.event);
        cue.or(shot)
    }

    /// The tick the world is to be shown at now, if it cuts to one.
    pub(crate) fn cuts(&self) -> Option<u64> {
        let splice = self.splice.as_ref()?;
        (!splice.done && splice.age >= SHUTS).then_some(splice.to)
    }

    /// The world is shown at the tick it cut to, if it `could` be.
    pub(crate) fn cut(&mut self, could: bool) {
        let splice = self.splice.take();
        // If not, it is told of from here.
        let lost = splice.as_ref().filter(|_| !could);
        self.cue = lost.map(|splice| splice.cue.clone());
        self.splice = splice.filter(|_| could).map(|splice| Splice {
            done: true,
            age: 0.0,
            ..splice
        });
    }

    /// What there is to show, the first and the last tick of it.
    pub(crate) fn reels(&mut self, reel: Option<(u64, u64)>) {
        self.reel = reel;
    }

    /// Whether both `one` and `other` are on the tape: moments of one world.
    pub(crate) fn has_both(&self, one: u64, other: u64) -> bool {
        self.on_tape(one) && self.on_tape(other)
    }

    /// How far a cut covers the view, from none to all, and whether it closes.
    #[must_use]
    pub fn covered(&self) -> (f32, bool) {
        self.splice.as_ref().map_or((0.0, false), |splice| {
            if splice.done {
                ((1.0 - splice.age / OPENS).clamp(0.0, 1.0), false)
            } else {
                ((splice.age / SHUTS).clamp(0.0, 1.0), true)
            }
        })
    }

    /// Says what `cue` is for once its moment has come; or, its words naming what
    /// is not so before it has happened, as it does.
    pub(super) fn cued(&mut self, eyes: &Eyes<'_>, cue: Cue) {
        let now = eyes.world.tick();
        let waited = self.shot.as_ref().map_or(0.0, |shot| shot.age);
        let unsaid = now <= cue.event.when && !self.sayable(eyes, &cue.event);
        if now < cue.at || (unsaid && waited < PATIENT * 2.0) {
            return;
        }
        self.cue = None;
        self.says(eyes, &cue);
    }

    /// Whether there are words for `event` as the world is.
    fn sayable(&self, eyes: &Eyes<'_>, event: &Event) -> bool {
        let named = eyes.traded(event).is_none() && eyes.find(event.who).is_some();
        let fills = |line: &String| eyes.fill(&crate::vary::varied(line, 0), event).is_some();
        let story = eyes.story(event);
        story.is_none_or(|story| named && story.say.iter().any(fills))
    }

    /// Says what `cue` is for: where it is now, not where it was.
    fn says(&mut self, eyes: &Eyes<'_>, cue: &Cue) {
        let event = cue.event;
        let place = eyes.find(event.who).map(|(_, at)| at);
        let (at, level) = place.unwrap_or((event.at, event.level));
        let when = match event.of {
            Of::Story(_) => event.when,
            _ => eyes.world.tick(),
        };
        let event = Event {
            at,
            level,
            when,
            ..event
        };
        let stood = self.shot.as_ref().is_some_and(|it| it.lines.is_empty());
        self.show(eyes, event, cue.cut);
        self.picks(eyes, event);
        self.shot.iter_mut().for_each(|shot| shot.stood = stood);
    }

    /// Looks at where `event` is to happen, without a word yet.
    fn stands(&mut self, eyes: &Eyes<'_>, event: &Event) {
        let place = eyes.find(event.who).or_else(|| eyes.find(event.other));
        let (at, level) = place.map_or((event.at, event.level), |(_, at)| at);
        let story = eyes.story(event).map(|it| (it.tiles, it.weight));
        let scene = eyes.scene(event).map(|(_, it)| (it.tiles, it.weight));
        let (tiles, weight) = story.or(scene).unwrap_or_default();
        self.air(Shot {
            event: Event {
                of: Of::Scene(usize::MAX),
                at,
                level,
                ..*event
            },
            title: String::new(),
            link: String::new(),
            lines: Vec::new(),
            tone: Tone::Plain,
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
            tiles: tiles as f32,
            weight,
            shake: 0.0,
            gore: 0.0,
            age: 0.0,
            lasts: PATIENT * 2.0,
        });
    }
}

//! Which fights are opened as a bout is (D-589), and who are on each side of them:
//! known from the world to come, in time for each to be drawn close up.

use super::{Director, Event, Eyes, Of};
use crate::sheet::{column, word};
use crate::versus::{Bill, LASTS, called};
use antwika_domain::entity::Entity;

/// How long before it a fight is made ready for, in seconds of play; and for how long
/// after it began others still join it.
const EVE: f32 = 30.0;
const JOINS: f32 = 3.0;

/// The sides of a fight, by its number.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Sides {
    fight: u32,
    of: [Vec<Entity>; 2],
}

/// The fight that is to be opened, or is: what is told of it, who are in it; whether
/// all of them are drawn close up; and, once it is on, for how long.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Opens {
    event: Event,
    bill: Bill,
    ready: bool,
    on: Option<f32>,
}

impl Eyes<'_> {
    /// Who are in the fight `who` is in now or was last, `who`'s own side first, itself
    /// first of all, and `other` first of those against it.
    fn sides(&self, who: Entity, other: Entity) -> Option<Sides> {
        let fights = &self.deeper()?.fights;
        let of = fights.component.as_str();
        let fight = word(self.world, of, who.slot, &fights.fight)?;
        let own = word(self.world, of, who.slot, &fights.side)?;
        let mut sides = [vec![who], Vec::new()];
        let all = column(self.world, of, &fights.fight).into_iter();
        for (slot, _) in all.filter(|&(slot, its)| its == fight && slot != who.slot) {
            let its = word(self.world, of, slot, &fights.side);
            sides[usize::from(its != Some(own))].push(self.entity(slot));
        }
        sides[1].sort_by_key(|&it| (it != other, it));
        (!sides[1].is_empty()).then_some(Sides { fight, of: sides })
    }

    /// The worse of what `one` and `other` feel for each other.
    fn hate(&self, one: Entity, other: Entity) -> i32 {
        let Some(people) = &self.cast.people else {
            return 0;
        };
        let (component, from, to, warmth) = &people.ties;
        let all = column(self.world, component, warmth).into_iter();
        let between = all.filter(|&(row, _)| {
            let end = |field: &str| word(self.world, component, row, field);
            let ends = (end(from), end(to));
            let (one, other) = (Some(one.slot), Some(other.slot));
            ends == (one, other) || ends == (other, one)
        });
        let felt = between.map(|(_, warmth)| warmth.cast_signed());
        felt.min().unwrap_or(0)
    }
}

impl Director {
    /// Takes note of who are in the fights that come, `ahead` being the world some way
    /// on: as one begins, and who joins it right after.
    pub(super) fn bills(&mut self, ahead: &Eyes<'_>, now: u64) {
        let Some(bouts) = &ahead.cast.variety.versus else {
            return;
        };
        let old = now.saturating_sub(crate::ahead::KEEPS);
        self.bills.retain(|(_, when), _| *when >= old);
        let to = ahead.world.tick();
        let joins = self.ticks(ahead, JOINS);
        for event in &self.coming.events {
            let told = ahead.story(event).map(|story| story.what);
            let is = told.is_some_and(|what| bouts.what.contains(&what));
            if !is || event.when > to || event.when + joins < to {
                continue;
            }
            let Some(sides) = ahead.sides(event.who, event.other) else {
                continue;
            };
            let had = self.bills.entry((event.who, event.when));
            let had = had.or_insert_with(|| sides.clone());
            // More of the same fight: not whatever it has gone on to since.
            if had.fight == sides.fight && sides.of.concat().len() >= had.of.concat().len() {
                *had = sides;
            }
        }
    }

    /// Whether `event`, a fight between `sides`, is one to be opened as a bout: of many,
    /// with one of the wild, or between two who hate each other, or have fought
    /// before.
    fn grand(&self, eyes: &Eyes<'_>, event: &Event, sides: &Sides) -> bool {
        let Some(bouts) = &eyes.cast.variety.versus else {
            return false;
        };
        let last = self.opened;
        let rested = last.is_none_or(|last| self.age >= last + bouts.apart as f32);
        let people = eyes.people();
        let all = sides.of.concat();
        let wild = all.iter().any(|who| !people.contains(&who.slot));
        let pair = |event: &Event| [event.who.min(event.other), event.who.max(event.other)];
        let before = self.log.iter().any(|shown| {
            let of = shown.event;
            of.of == event.of && of.when < event.when && pair(&of) == pair(event)
        });
        let hate = || eyes.hate(event.who, event.other) <= bouts.hate;
        rested && (wild || all.len() > 2 || before || hate())
    }

    /// The next fight to be opened, if there is any soon: from then on those in it are
    /// drawn close up.
    pub(super) fn books(&mut self, eyes: &Eyes<'_>) {
        let now = eyes.world.tick();
        // One missed is let go of.
        let late = self.ticks(eyes, JOINS);
        let stale = self
            .bout
            .as_ref()
            .is_some_and(|bout| bout.on.is_none() && bout.event.when + late < now);
        if stale {
            self.bout = None;
        }
        if self.bout.is_some() || self.bills.is_empty() {
            return;
        }
        let soon = now + self.ticks(eyes, EVE);
        let cued = self.staged().into_iter();
        let untold = self.untold(eyes).into_iter();
        let mut all = cued.chain(untold).filter(|event| {
            matches!(event.of, Of::Story(_)) && event.when + late >= now && event.when <= soon
        });
        let next = all.find_map(|event| {
            let sides = self.bills.get(&(event.who, event.when))?;
            self.grand(eyes, &event, sides)
                .then(|| (event, sides.of.clone()))
        });
        self.bout = next.map(|(event, sides)| {
            let names = [0, 1].map(|side: usize| {
                let names = sides[side].iter().map(|who| eyes.called(who.slot));
                called(&names.collect::<Vec<String>>())
            });
            Opens {
                event,
                bill: Bill { sides, names },
                ready: false,
                on: None,
            }
        });
    }

    /// Lets `passed` seconds go by of the fight that is opened, or opens it, as its
    /// first blow is about to land: whether one is.
    pub(super) fn opens(&mut self, eyes: &Eyes<'_>, passed: f32) -> bool {
        self.books(eyes);
        // Once the view is there.
        let there = self
            .shot
            .as_ref()
            .filter(|shot| self.glide.is_none() && shot.age >= shot.lands + 0.6);
        let told = there.map(|shot| shot.event);
        let Some(bout) = &mut self.bout else {
            return false;
        };
        let told = told.is_some_and(|told| {
            let is = |event: &Event| (event.of, event.who, event.when);
            is(&told) == is(&bout.event)
        });
        let begins = told && bout.ready && eyes.world.tick() >= bout.event.when;
        let age = match bout.on {
            Some(age) => age + passed,
            None if begins => 0.0,
            None => return false,
        };
        bout.on = Some(age);
        if age >= LASTS {
            self.bout = None;
            self.opened = Some(self.age);
        }
        true
    }

    /// The fight that is being opened, and for how long it has been.
    #[must_use]
    pub fn bout(&self) -> Option<(&Bill, f32)> {
        let bout = self.bout.as_ref()?;
        Some((&bout.bill, bout.on?))
    }

    /// Who are to be drawn close up, if a fight is to be opened or is.
    pub(crate) fn bill(&self) -> Option<&Bill> {
        self.bout.as_ref().map(|bout| &bout.bill)
    }

    /// Whether all of them are.
    pub(crate) fn drawn(&mut self, ready: bool) {
        self.bout.iter_mut().for_each(|bout| bout.ready = ready);
    }
}

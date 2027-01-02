//! Which fights are opened as a bout is (D-589), and who are on each side of them:
//! known from the world to come, in time for each to be drawn close up.

use super::{Director, Event, Eyes, Of};
use crate::sheet::{column, word};
use crate::versus::{Bill, called};
use antwika_domain::entity::Entity;
use std::collections::BTreeSet;

/// How long before it a fight is made ready for, in seconds of play; and for how long
/// after it began others still join it.
const EVE: f32 = 30.0;
const JOINS: f32 = 3.0;
/// How long after one jumps in others that do are shown with it, in seconds, and how
/// long that is news at the most (D-690).
const GATHERS: f32 = 0.9;
const FRESH: f32 = 6.0;

/// Who have been seen to come into a fight that is on, by its number; for how long those
/// there are have been waited for; and when such was last shown.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Joins {
    known: BTreeSet<(u32, Entity)>,
    waits: f32,
    last: Option<f32>,
}

/// The sides of a fight, by its number.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Sides {
    fight: u32,
    of: [Vec<Entity>; 2],
}

impl Sides {
    /// These, or `later` once more are in the same fight: not whatever it has gone on
    /// to since.
    fn joined(self, later: Self) -> Self {
        let count = |sides: &Self| sides.of.iter().map(Vec::len).sum::<usize>();
        let grown = self.fight == later.fight && count(&later) >= count(&self);
        if grown { later } else { self }
    }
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
        let between = self.cast.people.iter().flat_map(|people| {
            let (component, from, to, warmth) = &people.ties;
            let all = column(self.world, component, warmth).into_iter();
            all.filter(move |&(row, _)| {
                let end = |field: &str| word(self.world, component, row, field);
                let ends = (end(from), end(to));
                let (one, other) = (Some(one.slot), Some(other.slot));
                ends == (one, other) || ends == (other, one)
            })
        });
        let felt = between.map(|(_, warmth)| warmth.cast_signed());
        felt.min().unwrap_or(0)
    }
}

impl Director {
    /// Takes note of who are in the fights that come, `ahead` being the world some way
    /// on: as one begins, and who joins it right after.
    pub(super) fn bills(&mut self, ahead: &Eyes<'_>, now: u64) {
        let old = now.saturating_sub(crate::ahead::KEEPS);
        self.bills.retain(|(_, when), _| *when >= old);
        let to = ahead.world.tick();
        let joins = self.ticks(ahead, JOINS);
        let bouts = ahead.cast.variety.versus.as_ref();
        let news = self.coming.events.iter().filter(|event| {
            let told = ahead.story(event).map(|story| story.what);
            let is = |what: u32| bouts.is_some_and(|bouts| bouts.what.contains(&what));
            told.is_some_and(is) && event.when <= to && event.when + joins >= to
        });
        let news = news.filter_map(|it| Some((it, ahead.sides(it.who, it.other)?)));
        for (event, sides) in news {
            let key = (event.who, event.when);
            let sides = match self.bills.remove(&key) {
                Some(had) => had.joined(sides),
                None => sides,
            };
            self.bills.insert(key, sides);
        }
    }

    /// Whether `event`, a fight between `sides`, is one to be opened as a bout: of many,
    /// with one of the wild, or between two who hate each other, or have fought
    /// before.
    fn grand(&self, eyes: &Eyes<'_>, event: &Event, sides: &Sides) -> bool {
        let bouts = eyes.cast.variety.versus.as_ref();
        let last = self.opened;
        let rested = bouts
            .is_some_and(|bouts| last.is_none_or(|last| self.age >= last + bouts.apart as f32));
        let people = eyes.people();
        let all = sides.of.concat();
        let wild = all.iter().any(|who| !people.contains(&who.slot));
        let pair = |event: &Event| [event.who.min(event.other), event.who.max(event.other)];
        let before = self.log.iter().any(|shown| {
            let of = shown.event;
            of.of == event.of && of.when < event.when && pair(&of) == pair(event)
        });
        let felt = || eyes.hate(event.who, event.other);
        let hate = || bouts.is_some_and(|bouts| felt() <= bouts.hate);
        rested && (wild || all.len() > 2 || before || hate())
    }

    /// The next fight to be opened, if there is any soon: from then on those in it are
    /// drawn close up.
    pub(super) fn books(&mut self, eyes: &Eyes<'_>) {
        let now = eyes.world.tick();
        // One missed is let go of.
        let late = self.ticks(eyes, JOINS);
        self.bout
            .take_if(|bout| bout.on.is_none() && bout.event.when + late < now);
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
                bill: Bill {
                    sides,
                    names,
                    cry: None,
                },
                ready: false,
                on: None,
            }
        });
    }

    /// Lets `passed` seconds go by of the fight that is opened, or opens it, as its
    /// first blow is about to land: whether one is.
    pub(super) fn opens(&mut self, eyes: &Eyes<'_>, passed: f32) -> bool {
        self.books(eyes);
        self.jump_in(eyes, passed);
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
        // One that is on already needs no word said of it first.
        let told = told || bout.bill.cry.is_some();
        let begins = told && bout.ready && eyes.world.tick() >= bout.event.when;
        let age = match bout.on {
            Some(age) => age + passed,
            None if begins => 0.0,
            None => return false,
        };
        bout.on = Some(age);
        if age >= bout.bill.lasts() {
            if bout.bill.cry.is_none() {
                self.opened = Some(self.age);
            }
            self.bout = None;
            self.joins.last = Some(self.age);
        }
        true
    }

    /// Those who came into any fight till now leap into none any more: it is told of.
    pub(super) fn all_known(&mut self) {
        let brawls = self.almanac.brawls.iter();
        let all = brawls.flat_map(|it| it.members.iter().map(|member| (it.fight, member.who)));
        self.joins.known.extend(all);
    }

    /// Has those who have just come into the fight that is shown leap into it (D-690):
    /// all that do at about the same time at once, and with a rest before the next.
    fn jump_in(&mut self, eyes: &Eyes<'_>, passed: f32) {
        let bouts = eyes.cast.variety.versus.as_ref();
        let bouts = bouts.filter(|it| !it.joins.is_empty());
        let now = eyes.world.tick();
        let shown = self.shot.as_ref().map(|shot| shot.event);
        let fight = self.almanac.brawls.iter().rev().find(|it| {
            let on = |who: Entity| it.members.iter().any(|member| member.who == who);
            shown.is_some_and(|shown| on(shown.who) || on(shown.other))
        });
        let fight = fight.filter(|_| self.brawls(eyes) && self.bout.is_none());
        let Some((bouts, fight)) = bouts.zip(fight) else {
            self.joins.waits = 0.0;
            return;
        };
        let (late, fresh) = (self.ticks(eyes, JOINS), self.ticks(eyes, FRESH));
        let new = fight.late(late).filter(|it| {
            it.since <= now
                && it.since + fresh > now
                && !self.joins.known.contains(&(fight.fight, it.who))
        });
        let new: Vec<(Entity, u32)> = new.map(|it| (it.who, it.side)).collect();
        if new.is_empty() {
            self.joins.waits = 0.0;
            return;
        }
        self.joins.waits += passed;
        let last = self.joins.last;
        let rested = last.is_none_or(|last| self.age >= last + bouts.rests as f32);
        if self.joins.waits < GATHERS || !rested {
            return;
        }
        // The side it is told of from first, as it was opened.
        let first = fight.members.iter().map(|it| it.side).min();
        let sides = [true, false].map(|own| {
            let of = new.iter().filter(|it| (Some(it.1) == first) == own);
            of.map(|it| it.0).collect::<Vec<Entity>>()
        });
        let names = [0, 1].map(|side: usize| {
            let names = sides[side].iter().map(|who| eyes.called(who.slot));
            called(&names.collect::<Vec<String>>())
        });
        let number = fight.fight;
        self.joins.known.extend(new.iter().map(|it| (number, it.0)));
        self.joins.waits = 0.0;
        let Some(event) = shown else { return };
        let cry = self.turn(&bouts.joins, super::as_it_is);
        self.bout = Some(Opens {
            event: Event { when: now, ..event },
            bill: Bill { sides, names, cry },
            ready: false,
            on: None,
        });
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn those_who_join_a_fight_are_in_it_and_those_of_the_next_are_not() {
        let who = |slot| Entity {
            slot,
            generation: 0,
        };
        let of = |fight, against: &[u32]| Sides {
            fight,
            of: [
                vec![who(1)],
                against.iter().map(|&slot| who(slot)).collect(),
            ],
        };
        let first = of(7, &[2]);
        assert_eq!(first.clone().joined(of(7, &[2, 3])), of(7, &[2, 3]));
        assert_eq!(first.clone().joined(of(8, &[4, 5])), first, "another fight");
        assert_eq!(of(7, &[2, 3]).joined(first), of(7, &[2, 3]), "one fell");
    }
}

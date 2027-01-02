//! What a fight was (D-687): kept as it goes on, as the world does not say when each
//! came into it, nor what was wrong with them before, nor who stood by once they have
//! gone back to their own.

use crate::broadcast::Eyes;
use crate::sheet::{column, word};
use antwika_domain::entity::Entity;
use std::collections::{BTreeMap, BTreeSet};

/// How many fights are kept.
const KEPT: usize = 12;

/// One in a fight: on which side, since when it was seen in it, what was wrong with it
/// then, and what it had lost for good.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Member {
    pub(crate) who: Entity,
    pub(crate) side: u32,
    pub(crate) since: u64,
    hurts: BTreeSet<(String, String)>,
    lost: BTreeSet<String>,
}

/// A fight, by its number: when it began, all who were in it, in the order they came,
/// and who stood by, each with what it did.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Brawl {
    pub(crate) fight: u32,
    pub(crate) began: u64,
    pub(crate) members: Vec<Member>,
    pub(crate) by: BTreeMap<Entity, u32>,
}

impl Brawl {
    /// Those in it who came later than `after` ticks from its beginning.
    pub(crate) fn late(&self, after: u64) -> impl Iterator<Item = &Member> {
        let from = self.began + after;
        self.members.iter().filter(move |it| it.since > from)
    }
}

impl Member {
    /// What is wrong with it that was not before.
    pub(crate) fn wounds(&self, eyes: &Eyes<'_>) -> Vec<(String, u32, String)> {
        let hurts = eyes.hurts(self.who.slot).into_iter();
        let new = hurts.filter(|(part, _, what)| {
            !what.is_empty() && !self.hurts.contains(&(part.clone(), what.clone()))
        });
        new.collect()
    }

    /// What it has lost for good in it.
    pub(crate) fn lost(&self, eyes: &Eyes<'_>) -> Vec<String> {
        let now = eyes.lost(self.who.slot).into_iter();
        now.filter(|it| !self.lost.contains(it)).collect()
    }
}

impl Eyes<'_> {
    /// What `who` has lost for good.
    fn lost(&self, who: u32) -> Vec<String> {
        let lost = self.deeper().and_then(|it| it.fights.lost.as_ref());
        let lost = lost.into_iter().flat_map(|(component, parts)| {
            let gone = parts.iter().filter(move |(field, _)| {
                word(self.world, component, who, field).is_some_and(|it| it > 0)
            });
            gone.map(|(_, told)| told.clone())
        });
        lost.collect()
    }

    /// Takes note in `all` of who is in which fight now, and who is by it.
    pub(crate) fn brawls(&self, all: &mut Vec<Brawl>) {
        let Some(fights) = self.deeper().map(|deeper| &deeper.fights) else {
            return;
        };
        let of = fights.component.as_str();
        let now = self.world.tick();
        for (slot, fight) in column(self.world, of, &fights.fight) {
            let get = |field: &str| word(self.world, of, slot, field).unwrap_or(0);
            let at = all.iter().position(|it| it.fight == fight);
            let at = at.unwrap_or_else(|| {
                let began = u64::from(get(&fights.began));
                all.push(Brawl {
                    fight,
                    began,
                    ..Brawl::default()
                });
                all.len() - 1
            });
            let who = self.entity(slot);
            let had = all[at].members.iter_mut().find(|it| it.who == who);
            if let Some(had) = had {
                had.since = had.since.min(now);
                continue;
            }
            // Over when it is first seen, all that is wrong with it may be of it.
            let over = get(&fights.ended) > 0;
            let hurts = self.hurts(slot).into_iter().filter(|_| !over);
            let lost = self.lost(slot).into_iter().filter(|_| !over);
            let began = all[at].began;
            all[at].members.push(Member {
                who,
                side: get(&fights.side),
                since: if over { began } else { now },
                hurts: hurts.map(|(part, _, what)| (part, what)).collect(),
                lost: lost.collect(),
            });
        }
        if let Some((component, fight, does, _)) = &fights.by {
            for (slot, of) in column(self.world, component, fight) {
                let does = word(self.world, component, slot, does).unwrap_or(0);
                let it = all.iter_mut().find(|it| it.fight == of);
                it.into_iter().for_each(|it| {
                    it.by.insert(self.entity(slot), does);
                });
            }
        }
        let over = all.len().saturating_sub(KEPT);
        all.drain(..over);
    }
}

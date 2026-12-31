//! Bodies made of parts, and things held and put away (D-76).
//!
//! Every thing that can be carried, and every part of a body, has an
//! [`Attached`]: loose on its tile, a part of a body, held in a hand, or
//! inside a container. [`Links`] reads them all and answers what a hand
//! holds, what a container holds, which parts a body has, and what a
//! thing finally hangs from. A part may grow from another part, a hand
//! from a forearm, and works only while every part between it and the
//! body is whole (D-90).

use crate::{Attached, Brawn, Energy, Health, Rest};
use antwika_abi::kernel::Shared;
use antwika_domain::entity::Entity;
use antwika_domain::storage::ColumnRef;
use std::collections::BTreeMap;
use std::sync::Arc;

/// How a thing is attached.
pub const LOOSE: u32 = 0;
pub const PART: u32 = 1;
pub const HELD: u32 = 2;
pub const INSIDE: u32 = 3;
/// Worn by the body it is attached to, on no hand: a backpack (D-111).
pub const WORN: u32 = 4;

/// What a hand is asked to do.
pub const TAKE: u32 = 1;
pub const PUT: u32 = 2;
/// To bear part of the weight of a thing another hand takes or holds,
/// beside it (D-265).
pub const BEAR: u32 = 3;
/// To let go of what it holds so that it comes down where another is, no
/// farther than [`THROWN`] tiles off on its level (D-584).
pub const THROW: u32 = 4;
pub const THROWN: u32 = 6;

/// The longest chain followed from a thing to what it hangs from.
const DEPTH: usize = 8;

/// How many attachments a core reads at a time, building the links
/// (D-455). Not tuning: how work is shared among cores.
const ROWS: usize = 16384;

/// The links of the frame being run, worked out once (D-99).
static LINKS: Shared<Links> = Shared::new();

/// Every thing's attachment, by slot, and the same read the other way:
/// what each slot is attached to, and what each hand holds, in arrays by
/// slot; what is in, part of or worn by each, in slot order (D-135).
#[derive(Clone, Debug, Default)]
pub struct Links {
    /// Each slot's attachment, packed: what it is attached to, its slot
    /// and generation, and how, one more than its word, nothing for a
    /// slot with none: an array made all nothing at once (D-455).
    of: Vec<[u32; 3]>,
    held: Vec<u32>,
    inside: Lists,
    parts: Lists,
    worn: Lists,
    /// Every part of each body, however deep, worked out with the rest
    /// and kept while nothing is attached anew (D-136); not of a part,
    /// asked for seldom.
    body_parts: Option<Lists>,
}

/// Lists of slots, each in slot order, by the slot they belong to: all
/// in one array, as they were read at once (D-136), and apart, those
/// changed since.
#[derive(Clone, Debug, Default)]
struct Lists {
    /// Where the list of each slot starts in `flat`, and the end of the
    /// last.
    start: Vec<u32>,
    flat: Vec<u32>,
    changed: BTreeMap<u32, Vec<u32>>,
}

impl Lists {
    /// The lists of the pairs `(key, slot)` of `runs`, one after another,
    /// in any order: sorted only if some list did not come in order, as
    /// those read in slot order do (D-455).
    fn of_runs(runs: &[&[(u32, u32)]]) -> Self {
        let pairs = || runs.iter().flat_map(|run| run.iter());
        let keys = pairs()
            .map(|&(key, _)| index(key).saturating_add(1))
            .max()
            .unwrap_or(0);
        // How many each has, then where each starts: a pass each, with no
        // sorting but within a list.
        let mut start = vec![0_u32; keys.saturating_add(1)];
        for &(key, _) in pairs() {
            let after = &mut start[index(key).saturating_add(1)];
            *after = after.saturating_add(1);
        }
        for at in 1..start.len() {
            start[at] = start[at].saturating_add(start[at.saturating_sub(1)]);
        }
        let mut fill = start.clone();
        let mut flat = vec![0; index(start.last().copied().unwrap_or(0))];
        let mut ordered = true;
        for &(key, slot) in pairs() {
            let next = &mut fill[index(key)];
            let at = index(*next);
            ordered &= at == index(start[index(key)]) || flat[at.saturating_sub(1)] < slot;
            flat[at] = slot;
            *next = next.saturating_add(1);
        }
        if !ordered {
            for ends in start.windows(2) {
                flat[index(ends[0])..index(ends[1])].sort_unstable();
            }
        }
        Self {
            start,
            flat,
            changed: BTreeMap::new(),
        }
    }

    /// The list of `key`.
    fn get(&self, key: u32) -> &[u32] {
        if let Some(list) = self.changed.get(&key) {
            return list;
        }
        let at = index(key);
        match (self.start.get(at), self.start.get(at.saturating_add(1))) {
            (Some(&from), Some(&to)) => &self.flat[index(from)..index(to)],
            _ => &[],
        }
    }

    /// Puts `slot` in the list of `key`, in slot order.
    fn insert(&mut self, key: u32, slot: u32) {
        let mut list = self.get(key).to_vec();
        let at = list.partition_point(|&other| other < slot);
        list.insert(at, slot);
        self.changed.insert(key, list);
    }

    /// Takes `slot` out of the list of `key`.
    fn remove(&mut self, key: u32, slot: u32) {
        let list = self
            .get(key)
            .iter()
            .copied()
            .filter(|&other| other != slot)
            .collect();
        self.changed.insert(key, list);
    }
}

/// A slot as an index; a slot, 32 bits, always fits.
fn index(slot: u32) -> usize {
    usize::try_from(slot).unwrap_or_default()
}

/// No attachment, packed.
const NO_LINK: [u32; 3] = [0; 3];

/// An attachment, packed for the array by slot.
fn packed(attached: Attached) -> [u32; 3] {
    [
        attached.to.slot,
        attached.to.generation,
        attached.how.saturating_add(1),
    ]
}

/// The attachment packed as `link`, if it is one.
fn unpacked([slot, generation, how]: [u32; 3]) -> Option<Attached> {
    Some(Attached {
        to: Entity::new(slot, generation),
        how: how.checked_sub(1)?,
    })
}

/// No slot: a hand holding nothing.
const NOTHING: u32 = u32::MAX;

/// The entry of `slot` in an array by slot, grown to hold it.
fn at_slot<T: Clone>(array: &mut Vec<T>, slot: u32, empty: T) -> &mut T {
    // A slot, 32 bits, always fits.
    let at = usize::try_from(slot).unwrap_or_default();
    if array.len() <= at {
        array.resize(at.saturating_add(1), empty);
    }
    &mut array[at]
}

/// The entry of `slot` in an array by slot, if it has one.
fn get_slot<T>(array: &[T], slot: u32) -> Option<&T> {
    array.get(usize::try_from(slot).ok()?)
}

impl Links {
    /// Reads the attachments of `slots` from their `values`, each
    /// [`Attached::WORDS`] long. One to an entity that is gone counts as
    /// loose.
    #[must_use]
    pub fn new(slots: &[u32], values: &[u32], generations: &[u32]) -> Self {
        let mut links = Self::default();
        let size = slots
            .iter()
            .map(|&slot| index(slot).saturating_add(1))
            .max()
            .unwrap_or(0);
        links.of = vec![NO_LINK; size];
        // Read in runs of rows, side by side (D-455): the slots are in
        // order, so each run has a stretch of the array by slot to itself.
        let runs: Vec<&[u32]> = slots.chunks(ROWS).collect();
        let mut rest: &mut [[u32; 3]] = &mut links.of;
        let mut from = 0;
        let mut jobs = Vec::with_capacity(runs.len());
        for (at, run) in runs.iter().enumerate() {
            let next = runs.get(at.saturating_add(1)).copied().unwrap_or(&[]);
            let upto = next.first().map_or(size, |&next| index(next));
            let (stretch, after) = rest.split_at_mut(upto.saturating_sub(from));
            let words = values
                .get(at.saturating_mul(ROWS).saturating_mul(Attached::WORDS)..)
                .unwrap_or(&[]);
            jobs.push(std::sync::Mutex::new((stretch, from, *run, words)));
            (rest, from) = (after, upto);
        }
        let read = antwika_domain::cores::side_by_side(&jobs, 1, |job| {
            let mut job = job
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let (stretch, from, run, words) = &mut *job;
            let mut held: Vec<(u32, u32)> = Vec::new();
            let mut lists: [Vec<(u32, u32)>; 3] = [Vec::new(), Vec::new(), Vec::new()];
            for (&slot, words) in run.iter().zip(words.chunks(Attached::WORDS)) {
                let mut attached = Attached::read(words);
                if attached.how != LOOSE && !alive(generations, attached.to) {
                    attached = Attached {
                        to: Entity::NONE,
                        how: LOOSE,
                    };
                }
                stretch[index(slot).saturating_sub(*from)] = packed(attached);
                let to = attached.to.slot;
                match attached.how {
                    HELD => held.push((to, slot)),
                    INSIDE => lists[0].push((to, slot)),
                    PART => lists[1].push((to, slot)),
                    WORN => lists[2].push((to, slot)),
                    _ => {}
                }
            }
            (held, lists)
        });
        // In the order read: of two things held by one hand, the later.
        for &(to, slot) in read.iter().flat_map(|(held, _)| held) {
            *at_slot(&mut links.held, to, NOTHING) = slot;
        }
        // Each list built at once, rather than a slot at a time, the
        // three side by side, each from the runs as they were read.
        // Only for more than one run of rows: for a few things, a thread
        // costs more than the lists.
        let apart = if read.len() > 1 { 1 } else { 3 };
        let built = antwika_domain::cores::side_by_side(&[0_usize, 1, 2], apart, |&list| {
            let runs: Vec<&[(u32, u32)]> = read
                .iter()
                .map(|(_, lists)| lists[list].as_slice())
                .collect();
            Lists::of_runs(&runs)
        });
        let mut built = built.into_iter();
        let mut next = || built.next().unwrap_or_default();
        let (inside, parts, worn) = (next(), next(), next());
        links.inside = inside;
        links.parts = parts;
        links.worn = worn;
        // Every part of each body, by the body it grows from at last
        // (D-136), found from each part upward, side by side (D-455):
        // each body's list as searching down from it finds it, without a
        // search for each body.
        let part_runs: Vec<&[(u32, u32)]> =
            read.iter().map(|(_, lists)| lists[1].as_slice()).collect();
        let of_bodies = antwika_domain::cores::side_by_side(&part_runs, 1, |run| {
            run.iter()
                .filter_map(|&(to, part)| Some((links.grown_from(to)?, part)))
                .collect::<Vec<(u32, u32)>>()
        });
        let body_runs: Vec<&[(u32, u32)]> = of_bodies.iter().map(Vec::as_slice).collect();
        links.body_parts = Some(Lists::of_runs(&body_runs));
        links
    }

    /// The links of a tick's frozen Attached column, worked out once a
    /// frame and shared by every system of the plugin that reads it
    /// (D-99), where [`Links::new`] works them out for each.
    #[must_use]
    pub fn shared(frame: u64, attached: ColumnRef<'_>, generations: &[u32]) -> Arc<Self> {
        LINKS.get(frame, || {
            Self::new(attached.slots, attached.values, generations)
        })
    }

    /// How `slot` is attached, if it can be.
    #[must_use]
    pub fn of(&self, slot: u32) -> Option<Attached> {
        get_slot(&self.of, slot).copied().and_then(unpacked)
    }

    /// Attaches `slot` anew.
    pub fn set(&mut self, slot: u32, attached: Attached) {
        // What is kept of the bodies' parts may change.
        self.body_parts = None;
        let entry = at_slot(&mut self.of, slot, NO_LINK);
        let old = unpacked(*entry);
        *entry = packed(attached);
        if let Some(old) = old {
            let to = old.to.slot;
            match old.how {
                HELD => {
                    *at_slot(&mut self.held, to, NOTHING) = NOTHING;
                }
                INSIDE => self.inside.remove(to, slot),
                PART => self.parts.remove(to, slot),
                WORN => self.worn.remove(to, slot),
                _ => {}
            }
        }
        let to = attached.to.slot;
        match attached.how {
            HELD => {
                *at_slot(&mut self.held, to, NOTHING) = slot;
            }
            INSIDE => self.inside.insert(to, slot),
            PART => self.parts.insert(to, slot),
            WORN => self.worn.insert(to, slot),
            _ => {}
        }
    }

    /// What the body in `slot` wears, in slot order (D-111).
    #[must_use]
    pub fn worn(&self, body: u32) -> Vec<u32> {
        self.worn.get(body).to_vec()
    }

    /// What the hand in `slot` holds.
    #[must_use]
    pub fn held_by(&self, hand: u32) -> Option<u32> {
        get_slot(&self.held, hand)
            .copied()
            .filter(|&held| held != NOTHING)
    }

    /// What is inside the container in `slot`, in slot order.
    #[must_use]
    pub fn inside(&self, container: u32) -> Vec<u32> {
        self.inside.get(container).to_vec()
    }

    /// What is inside the container in `slot`, in slot order, without a
    /// copy.
    #[must_use]
    pub fn inside_of(&self, container: u32) -> &[u32] {
        self.inside.get(container)
    }

    /// The parts of the body in `slot`, and theirs in turn, a hand on a
    /// forearm on an arm on a chest (D-90), in slot order.
    #[must_use]
    pub fn parts(&self, body: u32) -> Vec<u32> {
        self.parts_of(body).into_owned()
    }

    /// The parts of the body in `slot`, as [`Self::parts`] has them,
    /// without a copy when they are kept.
    #[must_use]
    pub fn parts_of(&self, body: u32) -> std::borrow::Cow<'_, [u32]> {
        match &self.body_parts {
            Some(kept) if self.parent(body).is_none() => std::borrow::Cow::Borrowed(kept.get(body)),
            _ => std::borrow::Cow::Owned(self.find_parts(body)),
        }
    }

    /// The body a part attached to `to` grows from at last: `to`, or what
    /// it grows from, as far up as a body's parts are found down
    /// (D-455); none for a chain longer than that, or one with no end.
    fn grown_from(&self, to: u32) -> Option<u32> {
        let mut at = to;
        for _ in 1..DEPTH {
            match self.parent(at) {
                Some(up) => at = up,
                None => break,
            }
        }
        self.parent(at).is_none().then_some(at)
    }

    fn find_parts(&self, body: u32) -> Vec<u32> {
        let mut parts: Vec<u32> = self.parts.get(body).to_vec();
        // Each level of parts in turn, while there is one.
        let mut from = 0;
        for _ in 1..DEPTH {
            let level = parts.len();
            for at in from..level {
                parts.extend_from_slice(self.parts.get(parts[at]));
            }
            if parts.len() == level {
                break;
            }
            from = level;
        }
        parts.sort_unstable();
        parts
    }

    /// What a part is attached to as a part: the part it grows from, or
    /// the body.
    #[must_use]
    pub fn parent(&self, part: u32) -> Option<u32> {
        self.of(part)
            .filter(|attached| attached.how == PART)
            .map(|attached| attached.to.slot)
    }

    /// A part and the parts it grows from, up to its body.
    #[must_use]
    pub fn chain(&self, part: u32) -> Vec<u32> {
        let mut chain = vec![part];
        let mut at = part;
        for _ in 0..DEPTH {
            match self.parent(at).filter(|&up| self.parent(up).is_some()) {
                Some(up) => {
                    chain.push(up);
                    at = up;
                }
                None => break,
            }
        }
        chain
    }

    /// The body a part belongs to, however many parts lie between.
    #[must_use]
    pub fn body(&self, part: u32) -> Option<u32> {
        let mut body = self.parent(part)?;
        for _ in 0..DEPTH {
            match self.parent(body) {
                Some(up) => body = up,
                None => break,
            }
        }
        Some(body)
    }

    /// What `slot` finally hangs from, and whether it is shut away
    /// inside something on the way: a coin in a purse in a hand hangs
    /// from the dwarf, out of sight.
    #[must_use]
    pub fn root(&self, slot: u32) -> (u32, bool) {
        let (mut at, mut hidden) = (slot, false);
        for _ in 0..DEPTH {
            match self.of(at).filter(|attached| attached.how != LOOSE) {
                Some(attached) => {
                    hidden |= attached.how == INSIDE;
                    at = attached.to.slot;
                }
                None => break,
            }
        }
        (at, hidden)
    }

    /// What a thing attached as `link` would hang from: the hand or mouth
    /// holding it, or holding what it is inside, however deep, and the
    /// body that bears it, whose part that is or who wears it (D-107,
    /// D-111). Neither, for a thing lying loose or in what lies loose.
    #[must_use]
    pub fn carried_by(&self, link: Attached) -> (Option<u32>, Option<u32>) {
        let mut link = link;
        for _ in 0..DEPTH {
            match link.how {
                HELD => return (Some(link.to.slot), self.body(link.to.slot)),
                WORN => return (None, Some(link.to.slot)),
                INSIDE => match self.of(link.to.slot) {
                    Some(up) => link = up,
                    None => break,
                },
                _ => break,
            }
        }
        (None, None)
    }

    /// What `slot` hangs from, as [`Self::carried_by`] has it.
    #[must_use]
    pub fn carrier(&self, slot: u32) -> (Option<u32>, Option<u32>) {
        self.of(slot)
            .map_or((None, None), |link| self.carried_by(link))
    }

    /// The part that bears `slot`: the hand or mouth holding it, or
    /// holding what it is inside, however deep (D-107).
    #[must_use]
    pub fn bearer(&self, slot: u32) -> Option<u32> {
        self.carrier(slot).0
    }

    /// What `slot` weighs with everything inside it, however deep, each
    /// thing weighing what `weight` says (D-107).
    #[must_use]
    pub fn load(&self, slot: u32, weight: &impl Fn(u32) -> u64) -> u64 {
        let mut total = weight(slot);
        let mut next = vec![slot];
        for _ in 0..DEPTH {
            if next.is_empty() {
                break;
            }
            next = next
                .iter()
                .flat_map(|&at| self.inside_of(at).iter().copied())
                .collect();
            total = next
                .iter()
                .map(|&at| weight(at))
                .fold(total, u64::saturating_add);
        }
        total
    }

    /// What the body `body` bears: all its parts hold and all it wears,
    /// with everything inside them (D-107, D-111).
    #[must_use]
    pub fn borne(&self, body: u32, weight: &impl Fn(u32) -> u64) -> u64 {
        self.parts_of(body)
            .iter()
            .copied()
            .filter_map(|part| self.held_by(part))
            .chain(self.worn(body))
            .map(|item| self.load(item, weight))
            .fold(0, u64::saturating_add)
    }

    /// Whether `slot` hangs, at any depth, from `from`.
    #[must_use]
    pub fn within(&self, slot: u32, from: u32) -> bool {
        let mut at = slot;
        (0..DEPTH).any(
            |_| match self.of(at).filter(|attached| attached.how != LOOSE) {
                Some(attached) => {
                    at = attached.to.slot;
                    at == from
                }
                None => false,
            },
        )
    }
}

/// Whether a part works (D-90): it, and every part between it and its
/// body, has health left. A part with no Health always works.
#[must_use]
pub fn works(links: &Links, healths: ColumnRef<'_>, part: u32) -> bool {
    works_with(links, &whole(healths), part)
}

/// Whether a part works, by `whole`, which says whether one part has
/// health left.
#[must_use]
pub fn works_with(links: &Links, whole: &impl Fn(u32) -> bool, part: u32) -> bool {
    links.chain(part).iter().all(|&at| whole(at))
}

/// Whether the part in a slot has health left, by its Health: a part
/// with none has.
fn whole(healths: ColumnRef<'_>) -> impl Fn(u32) -> bool + '_ {
    move |part| {
        healths
            .get(part)
            .is_none_or(|words| Health::read(words).amount > 0)
    }
}

/// Whether each body with vital parts lives, as the frozen world of a
/// frame has it, worked out once and shared (D-133).
static LIVING: Shared<Living> = Shared::new();

/// Which bodies live, of those with vital parts; any other lives.
#[derive(Debug, Default)]
pub struct Living {
    bodies: BTreeMap<u32, bool>,
}

impl Living {
    /// Whether the body `body` lives, as [`lives`] says.
    #[must_use]
    pub fn lives(&self, body: u32) -> bool {
        self.bodies.get(&body).copied().unwrap_or(true)
    }

    /// Which bodies live, worked out once a frame for every system of the
    /// plugin that asks, from the frozen `healths` and `vitals`.
    #[must_use]
    pub fn shared(
        frame: u64,
        links: &Links,
        healths: ColumnRef<'_>,
        vitals: ColumnRef<'_>,
    ) -> Arc<Self> {
        LIVING.get(frame, || {
            // Each body once, however many vital parts it has.
            let mut of: Vec<u32> = vitals
                .slots
                .iter()
                .map(|&part| body_of(links, part))
                .collect();
            of.sort_unstable();
            of.dedup();
            // Side by side, as every system waits on it (D-135).
            let lived = antwika_domain::cores::side_by_side(&of, 64, |&body| {
                lives(links, healths, vitals, body)
            });
            let bodies = of.into_iter().zip(lived).collect();
            Self { bodies }
        })
    }
}

/// Whether the body `body` lives (D-95): every vital part of it works.
/// A body with no vital parts at all lives.
#[must_use]
pub fn lives(links: &Links, healths: ColumnRef<'_>, vitals: ColumnRef<'_>, body: u32) -> bool {
    lives_with(links, &whole(healths), vitals, body)
}

/// Whether a body lives, by `whole`, as [`works_with`] has it.
#[must_use]
pub fn lives_with(
    links: &Links,
    whole: &impl Fn(u32) -> bool,
    vitals: ColumnRef<'_>,
    body: u32,
) -> bool {
    links
        .parts_of(body)
        .iter()
        .copied()
        .filter(|&part| vitals.get(part).is_some())
        .all(|part| works_with(links, whole, part))
}

/// What a body's strength to carry comes from (D-107, D-108): each
/// part's Brawn, whether it is whole, how fed it is, and how rested the
/// body is.
#[derive(Clone, Copy)]
pub struct Strength<'a> {
    pub healths: ColumnRef<'a>,
    pub brawns: ColumnRef<'a>,
    pub energies: ColumnRef<'a>,
    pub rests: ColumnRef<'a>,
}

/// The most the body `body` can bear (D-107): the Brawn of its parts
/// that work, or no limit if none of its parts has any. Hunger and
/// tiredness weaken it (D-108), each by a quarter at most: a part lends
/// its brawn times two and how full of energy it is and how rested its
/// body is, together, in quarters, so a part empty in a body with no
/// rest left lends half. A part without Energy, a body without Rest, is
/// as strong as can be.
#[must_use]
pub fn carry(links: &Links, strength: &Strength<'_>, body: u32) -> Option<u64> {
    let strong: Vec<(u32, u32)> = links
        .parts_of(body)
        .iter()
        .copied()
        .filter_map(|part| Some((part, Brawn::read(strength.brawns.get(part)?).amount)))
        .collect();
    // How full of something a thing is, from its amount and most: all of
    // it if it holds none.
    let full = |words: Option<&[u32]>, read: fn(&[u32]) -> (u32, u32)| {
        words
            .map(read)
            .filter(|&(_, most)| most > 0)
            .map_or((1, 1), |(amount, most)| {
                (u64::from(amount.min(most)), u64::from(most))
            })
    };
    let energy = |words: &[u32]| {
        let energy = Energy::read(words);
        (energy.amount, energy.most)
    };
    let rest = |words: &[u32]| {
        let rest = Rest::read(words);
        (rest.amount, rest.most)
    };
    let (rested, rest_most) = full(strength.rests.get(body), rest);
    (!strong.is_empty()).then(|| {
        strong
            .into_iter()
            .filter(|&(part, _)| works(links, strength.healths, part))
            .map(|(part, amount)| {
                let (fed, fed_most) = full(strength.energies.get(part), energy);
                // (2 + fed / fed_most + rested / rest_most) / 4, in whole
                // numbers.
                let both = fed_most.saturating_mul(rest_most);
                let quarters = both
                    .saturating_mul(2)
                    .saturating_add(fed.saturating_mul(rest_most))
                    .saturating_add(rested.saturating_mul(fed_most));
                u64::from(amount)
                    .saturating_mul(quarters)
                    .checked_div(both.saturating_mul(4))
                    .unwrap_or(0)
            })
            .fold(0, u64::saturating_add)
    })
}

/// The body a part is of, or the thing itself if it is no part.
#[must_use]
pub fn body_of(links: &Links, slot: u32) -> u32 {
    links.body(slot).unwrap_or(slot)
}

/// How often a part with energy mends a point of health, and the
/// energy each point costs it (D-90).
pub const MEND_EVERY: u64 = 20;
pub const MEND: u32 = 2;
/// How often a part with no energy left loses a point of health.
pub const STARVE_EVERY: u64 = 10;

/// Whether a part with `health` and `energy` left, of a body that
/// `lives`, mends at `tick`: the energy system and the health system both
/// ask, so the cost is paid exactly when the health comes back. Nothing
/// of a dead body mends (D-95).
#[must_use]
pub fn mends(health: Health, energy: u32, tick: u64, lives: bool) -> bool {
    lives && health.amount < health.most && energy >= MEND && tick.is_multiple_of(MEND_EVERY)
}

/// Whether `entity` is alive at the generation the kernel sees.
#[must_use]
pub fn alive(generations: &[u32], entity: Entity) -> bool {
    usize::try_from(entity.slot)
        .ok()
        .and_then(|index| generations.get(index))
        .is_some_and(|&generation| generation == entity.generation)
}

/// Whether two tiles are the same or touch, corners too: within reach.
#[must_use]
pub fn near(a: (i32, i32), b: (i32, i32)) -> bool {
    a.0.abs_diff(b.0) <= 1 && a.1.abs_diff(b.1) <= 1
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects)]
mod tests {
    use super::*;

    fn link(to: u32, how: u32) -> Vec<u32> {
        Attached {
            to: Entity::new(to, 0),
            how,
        }
        .to_words()
    }

    #[test]
    fn the_living_shared_say_as_lives_does() {
        // Body 0 with a broken vital part 1; body 2 with a whole one, 3;
        // body 4 with none.
        let links = Links::new(&[1, 3], &[0, 0, PART, 2, 0, PART], &[0; 5]);
        let health = |amount| Health { amount, most: 9 }.to_words();
        let healths = antwika_domain::storage::SparseSet::from_parts(
            u32::try_from(Health::WORDS).unwrap(),
            vec![1, 3],
            [health(0), health(9)].concat(),
        )
        .unwrap();
        let vitals = antwika_domain::storage::SparseSet::from_parts(0, vec![1, 3], vec![]).unwrap();
        let living = Living::shared(0, &links, healths.view(), vitals.view());
        assert_eq!(
            (living.lives(0), living.lives(2), living.lives(4)),
            (false, true, true)
        );
    }

    #[test]
    fn follows_what_holds_what() {
        // Body 0 has hands 1 and 2; hand 1 holds purse 3, with coin 4
        // inside; coin 5 is loose; 6 hangs from 9, which is gone.
        let values: Vec<u32> = [
            link(0, PART),
            link(0, PART),
            link(1, HELD),
            link(3, INSIDE),
            link(0, LOOSE),
            link(9, HELD),
        ]
        .concat();
        let mut links = Links::new(&[1, 2, 3, 4, 5, 6], &values, &[0; 7]);
        assert_eq!(links.parts(0), vec![1, 2]);
        assert_eq!(links.body(1), Some(0));
        assert_eq!(links.body(3), None);
        assert_eq!(links.held_by(1), Some(3));
        assert_eq!(links.held_by(2), None);
        assert_eq!(links.inside(3), vec![4]);
        assert_eq!(links.root(4), (0, true));
        assert_eq!(links.root(3), (0, false));
        assert_eq!(links.root(5), (5, false));
        assert_eq!(links.of(6).unwrap().how, LOOSE, "its holder is gone");
        assert!(links.within(4, 1) && !links.within(1, 4));
        // The purse moves to the other hand, and the coin onto the ground.
        links.set(3, Attached::read(&link(2, HELD)));
        links.set(4, Attached::read(&link(0, LOOSE)));
        assert_eq!((links.held_by(1), links.held_by(2)), (None, Some(3)));
        assert!(links.inside(3).is_empty());
        links.set(1, Attached::read(&link(7, LOOSE)));
        assert_eq!(links.parts(0), vec![2]);
        // The chest grows back, and the body's parts are asked anew.
        links.set(1, Attached::read(&link(0, PART)));
        assert_eq!(links.parts_of(0).as_ref(), [1, 2]);
        assert!(near((1, 1), (2, 0)) && !near((1, 1), (3, 1)));
        assert!(!alive(&[0], Entity::NONE));
    }

    #[test]
    fn parts_grow_from_parts_and_work_while_all_between_are_whole() {
        // Body 0: chest 1, arm 2 on the chest, hand 3 on the arm, and eye
        // 4 straight on the body; the arm is broken.
        let values: Vec<u32> =
            [link(0, PART), link(1, PART), link(2, PART), link(0, PART)].concat();
        let links = Links::new(&[1, 2, 3, 4], &values, &[0; 5]);
        assert_eq!(links.parts(0), vec![1, 2, 3, 4]);
        assert_eq!(links.body(3), Some(0));
        assert_eq!(links.parent(3), Some(2));
        assert_eq!(links.chain(3), vec![3, 2, 1]);
        assert_eq!(links.chain(4), vec![4]);
        let health = |amount| Health { amount, most: 9 }.to_words();
        let healths = antwika_domain::storage::SparseSet::from_parts(
            2,
            vec![1, 2, 3],
            [health(9), health(0), health(9)].concat(),
        )
        .unwrap();
        let works = |part| works(&links, healths.view(), part);
        assert!(
            works(1) && !works(2) && !works(3),
            "the hand hangs from the broken arm"
        );
        assert!(works(4), "no Health: it works");
        // The arm vital, the body dies; the eye vital and whole, it lives.
        let vital =
            |slot| antwika_domain::storage::SparseSet::from_parts(0, vec![slot], vec![]).unwrap();
        assert!(!lives(&links, healths.view(), vital(2).view(), 0));
        assert!(lives(&links, healths.view(), vital(4).view(), 0));
    }

    #[test]
    fn a_hand_bears_what_it_holds_with_all_inside_and_a_body_its_brawn() {
        // Body 0: chest 1, arm 2, hand 3 on the arm, hand 4 on the chest.
        // Hand 3 holds purse 5, with pouch 6 in it and coins 7 in that;
        // hand 4 holds pick 8; coin 9 lies loose. Each weighs its slot.
        let values: Vec<u32> = [
            link(0, PART),
            link(1, PART),
            link(2, PART),
            link(1, PART),
            link(3, HELD),
            link(5, INSIDE),
            link(6, INSIDE),
            link(4, HELD),
            link(0, LOOSE),
        ]
        .concat();
        let links = Links::new(&[1, 2, 3, 4, 5, 6, 7, 8, 9], &values, &[0; 10]);
        let weight = |slot: u32| u64::from(slot);
        assert_eq!(links.bearer(7), Some(3));
        assert_eq!((links.bearer(8), links.bearer(9)), (Some(4), None));
        assert_eq!(links.bearer(1), None, "a part is borne by none");
        assert_eq!(links.load(5, &weight), 5 + 6 + 7);
        assert_eq!(links.borne(0, &weight), 5 + 6 + 7 + 8);
        // Chest and arm lend brawn; the arm is broken. A body with no
        // brawn at all carries anything.
        let set = |slots: Vec<u32>, values: Vec<Vec<u32>>, words| {
            antwika_domain::storage::SparseSet::from_parts(words, slots, values.concat()).unwrap()
        };
        let brawns = set(
            vec![1, 2],
            vec![
                Brawn { amount: 900 }.to_words(),
                Brawn { amount: 40 }.to_words(),
            ],
            1,
        );
        let healths = set(vec![2], vec![Health { amount: 0, most: 9 }.to_words()], 2);
        let empty = set(vec![], vec![], 2);
        let strength = Strength {
            healths: healths.view(),
            brawns: brawns.view(),
            energies: empty.view(),
            rests: empty.view(),
        };
        assert_eq!(carry(&links, &strength, 0), Some(900));
        let none = set(vec![], vec![], 1);
        let weak = Strength {
            brawns: none.view(),
            ..strength
        };
        assert_eq!(carry(&links, &weak, 0), None);
        // Hunger and tiredness (D-108): the chest, empty of energy, in a
        // body rested by half, lends (2 + 0 + 1/2) / 4 of its brawn.
        let energies = set(
            vec![1],
            vec![
                Energy {
                    amount: 0,
                    most: 60,
                }
                .to_words(),
            ],
            2,
        );
        let rests = set(
            vec![0],
            vec![
                Rest {
                    amount: 50,
                    most: 100,
                    asleep: false,
                }
                .to_words(),
            ],
            3,
        );
        let tired = Strength {
            energies: energies.view(),
            rests: rests.view(),
            ..strength
        };
        assert_eq!(carry(&links, &tired, 0), Some(900 * 5 / 8));
        // A store of nothing, at most nothing, counts as full.
        let nothing = set(vec![1], vec![Energy { amount: 5, most: 0 }.to_words()], 2);
        let odd = Strength {
            energies: nothing.view(),
            ..strength
        };
        assert_eq!(carry(&links, &odd, 0), Some(900));
        // Body 0 wears pack 10, with coin 9 put in it: it bears both, on
        // no hand; then takes it off.
        let mut links = links;
        links.set(10, Attached::read(&link(0, WORN)));
        links.set(9, Attached::read(&link(10, INSIDE)));
        assert_eq!(links.worn(0), vec![10]);
        assert_eq!(links.carrier(9), (None, Some(0)));
        assert_eq!(links.borne(0, &weight), 5 + 6 + 7 + 8 + 10 + 9);
        links.set(10, Attached::read(&link(0, LOOSE)));
        assert!(links.worn(0).is_empty());
        assert_eq!(links.carrier(9), (None, None));
        // Deeper than it follows, nothing more is borne.
        let deep: Vec<u32> = (1..=12)
            .flat_map(|slot| link(slot - 1, if slot == 1 { HELD } else { INSIDE }))
            .collect();
        let chain = Links::new(&(1..=12).collect::<Vec<_>>(), &deep, &[0; 13]);
        assert_eq!(chain.bearer(12), None);
    }

    #[test]
    fn every_body_keeps_the_parts_a_search_down_from_it_finds() {
        // D-455: bodies 1 and 20; 1 with an arm 2, a hand 3 on it and a
        // finger 4 on that; 20 with a part 21 and, on a chain longer than
        // is followed, 22 on 21, 23 on 22 and so on to 31; and a ring of
        // parts, 40 on 41 on 40, of no body. Read in runs out of order
        // too, each list comes out in order.
        let mut pairs: Vec<(u32, u32, u32)> = vec![(2, 1, PART), (3, 2, PART), (4, 3, PART)];
        pairs.extend((21..=31).map(|part| (part, part - 1, PART)));
        pairs.extend([
            (40, 41, PART),
            (41, 40, PART),
            (50, 1, INSIDE),
            (51, 1, PART),
        ]);
        pairs.sort_unstable();
        let slots: Vec<u32> = pairs.iter().map(|&(slot, ..)| slot).collect();
        let values: Vec<u32> = pairs
            .iter()
            .flat_map(|&(_, to, how)| link(to, how))
            .collect();
        let links = Links::new(&slots, &values, &[0; 60]);
        for body in [1, 20, 40, 41, 2, 99] {
            let kept = links.body_parts.as_ref().unwrap().get(body).to_vec();
            let found = if links.parent(body).is_none() {
                links.find_parts(body)
            } else {
                Vec::new()
            };
            assert_eq!(kept, found, "body {body}");
            assert_eq!(links.parts_of(body).to_vec(), links.find_parts(body));
        }
        assert_eq!(links.parts_of(1).to_vec(), vec![2, 3, 4, 51]);
        assert_eq!(links.parts_of(20).len(), DEPTH);
        let unordered = Lists::of_runs(&[&[(1, 9), (2, 5)], &[(1, 3), (1, 7)]]);
        assert_eq!(unordered.get(1), &[3, 7, 9]);
        assert_eq!(unordered.get(2), &[5]);
        // Values short of the slots read as far as they go.
        assert!(Links::new(&[1, 2], &link(0, PART), &[0; 3]).of(2).is_none());
    }
}

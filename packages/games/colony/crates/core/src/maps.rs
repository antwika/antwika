//! The colony's maps (D-245): fields over its tiles that its architect
//! plans with, and a later mind may walk by.
//!
//! - **Distance fields.** The walk from each tile to the nearest of some
//!   places, water, food, a bed, a workshop, the stockpile or a stair, on
//!   every level the ground is known of and through the stairs between
//!   them: a tile a step, a level a climb's tiles (the setting
//!   `climb`). A search
//!   from all the places at once over the [`Ways`], worked out again only
//!   when the ground or the places change; derived, never saved.
//! - **The traffic map** and **the need map**, a [`Footfall`] on each
//!   tile with any: how often the dwarves step on it, and the walk their
//!   thirst, hunger and tiredness cost them from it, and how long they
//!   are at work crafting on it (D-407). History, and so the
//!   world's own state, saved with it; the `maps` system keeps them and
//!   halves them every `fade_every` ticks.

use super::*;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// The ground the distance fields are worked out over: which tiles of
/// each of its levels a dwarf may stand on, and where a stair goes down
/// from a tile to the one below it; each level's tiles in a row, the
/// levels in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ways {
    pub width: i32,
    pub height: i32,
    pub levels: Vec<i32>,
    pub open: Vec<bool>,
    pub down: Vec<bool>,
}

/// The walk from each tile to the nearest of some places (D-245), on each
/// level of the [`Ways`] it was worked out over; a tile none of them can
/// be walked to from has none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Field {
    pub width: i32,
    pub height: i32,
    pub levels: Vec<i32>,
    pub walk: Vec<u32>,
}

/// No walk: a tile no place can be walked to from.
/// Not tuning: a number that names it (D-390).
pub const FAR: u32 = u32::MAX;

/// The index of `(x, y, z)` among `levels` of `width` by `height` tiles.
pub fn index_of(width: i32, height: i32, levels: &[i32], (x, y, z): Spot) -> Option<usize> {
    if !((0..width).contains(&x) && (0..height).contains(&y)) {
        return None;
    }
    let level = levels.binary_search(&z).ok()?;
    let tiles = usize::try_from(width.saturating_mul(height)).ok()?;
    let within = usize::try_from(y.saturating_mul(width).saturating_add(x)).ok()?;
    Some(level.saturating_mul(tiles).saturating_add(within))
}

impl Ways {
    /// The `levels` of `width` by `height` tiles, every tile shut.
    pub fn new(width: i32, height: i32, levels: &BTreeSet<i32>) -> Self {
        let tiles = usize::try_from(width.max(0).saturating_mul(height.max(0))).unwrap_or(0);
        let all = tiles.saturating_mul(levels.len());
        Self {
            width,
            height,
            levels: levels.iter().copied().collect(),
            open: vec![false; all],
            down: vec![false; all],
        }
    }

    fn index(&self, at: Spot) -> Option<usize> {
        index_of(self.width, self.height, &self.levels, at)
    }

    /// The tile of `index`.
    fn spot(&self, index: usize) -> Spot {
        let tiles = usize::try_from(self.width.saturating_mul(self.height))
            .unwrap_or(1)
            .max(1);
        let width = usize::try_from(self.width).unwrap_or(1).max(1);
        let within = index.checked_rem(tiles).unwrap_or(0);
        let z = self
            .levels
            .get(index.checked_div(tiles).unwrap_or(0))
            .copied()
            .unwrap_or(0);
        let coordinate = |value: usize| i32::try_from(value).unwrap_or(0);
        (
            coordinate(within.checked_rem(width).unwrap_or(0)),
            coordinate(within.checked_div(width).unwrap_or(0)),
            z,
        )
    }

    /// Opens or shuts the tile `at`, on a level there is.
    pub fn set(&mut self, at: Spot, open: bool) {
        if let Some(tile) = self.index(at).and_then(|index| self.open.get_mut(index)) {
            *tile = open;
        }
    }

    /// A stair down from `at` to the tile below it.
    pub fn stair(&mut self, at: Spot) {
        if let Some(tile) = self.index(at).and_then(|index| self.down.get_mut(index)) {
            *tile = true;
        }
    }

    /// Whether a dwarf may stand on `at`.
    pub fn is_open(&self, at: Spot) -> bool {
        self.index(at)
            .and_then(|index| self.open.get(index))
            .copied()
            .unwrap_or(false)
    }

    /// Where a step from the tile of `index` goes, and its walk: the open
    /// tiles beside it, and down or up a stair, a climb.
    fn steps(&self, index: usize, climb: u32) -> impl Iterator<Item = (usize, u32)> + '_ {
        let (x, y, z) = self.spot(index);
        let above = (x, y, z.saturating_sub(1));
        let stair_down = self.down.get(index).copied().unwrap_or(false);
        let stair_up = self
            .index(above)
            .and_then(|up| self.down.get(up))
            .copied()
            .unwrap_or(false);
        let down = stair_down.then_some(((x, y, z.saturating_add(1)), climb));
        let up = stair_up.then_some((above, climb));
        [
            (x, y.saturating_sub(1), z),
            (x.saturating_sub(1), y, z),
            (x.saturating_add(1), y, z),
            (x, y.saturating_add(1), z),
        ]
        .into_iter()
        .map(|side| (side, 1))
        .chain(down)
        .chain(up)
        .filter_map(|(to, walk)| {
            let to = self.index(to)?;
            self.open
                .get(to)
                .copied()
                .unwrap_or(false)
                .then_some((to, walk))
        })
    }

    /// The tiles a dwarf stands on to be at `place`: the place itself, or,
    /// solid, a pool or a workshop, the open tiles beside it.
    fn at_place(&self, place: Spot) -> Vec<usize> {
        let (x, y, z) = place;
        let tiles = if self.is_open(place) {
            vec![place]
        } else {
            vec![
                (x, y.saturating_sub(1), z),
                (x.saturating_sub(1), y, z),
                (x.saturating_add(1), y, z),
                (x, y.saturating_add(1), z),
            ]
        };
        tiles
            .into_iter()
            .filter(|&tile| self.is_open(tile))
            .filter_map(|tile| self.index(tile))
            .collect()
    }

    /// The walk from every tile to the nearest of `places`, a level's
    /// climb `climb` tiles: a search from all of them at once.
    pub fn field(&self, places: &[Spot], climb: u32) -> Field {
        self.field_within(places, climb, FAR)
    }

    /// [`Ways::field`], searched no further than a walk of `within`: the
    /// tiles past it have none.
    pub fn field_within(&self, places: &[Spot], climb: u32, within: u32) -> Field {
        let mut walk = vec![FAR; self.open.len()];
        let mut queue: BinaryHeap<Reverse<(u32, usize)>> = BinaryHeap::new();
        for start in places.iter().flat_map(|&place| self.at_place(place)) {
            walk.get_mut(start).into_iter().for_each(|tile| *tile = 0);
            queue.push(Reverse((0, start)));
        }
        while let Some(Reverse((here, at))) = queue.pop() {
            if walk.get(at).is_none_or(|&had| had != here) {
                continue;
            }
            for (next, step) in self.steps(at, climb) {
                let total = here.saturating_add(step);
                match walk.get_mut(next) {
                    Some(had) if total < *had && total <= within => {
                        *had = total;
                        queue.push(Reverse((total, next)));
                    }
                    _ => {}
                }
            }
        }
        Field {
            width: self.width,
            height: self.height,
            levels: self.levels.clone(),
            walk,
        }
    }
}

impl Field {
    /// The walk from `at` to the nearest place, if any can be walked to.
    pub fn at(&self, at: Spot) -> Option<u32> {
        index_of(self.width, self.height, &self.levels, at)
            .and_then(|index| self.walk.get(index))
            .copied()
            .filter(|&walk| walk != FAR)
    }

    /// The step from `at` toward the nearest place, down the field: the
    /// first of the ways from it that is nearer; none at a place or where
    /// none can be walked to. For a mind to walk by later (D-245).
    pub fn toward(&self, ways: &Ways, at: Spot, climb: u32) -> Option<Spot> {
        let here = self.at(at).filter(|&here| here > 0)?;
        let index = ways.index(at)?;
        ways.steps(index, climb)
            .find(|&(next, step)| {
                self.walk
                    .get(next)
                    .is_some_and(|&walk| walk != FAR && walk.saturating_add(step) == here)
            })
            .map(|(next, _)| ways.spot(next))
    }
}

/// The distance fields the colony plans with (D-245), each to the
/// nearest of its places.
pub struct Fields {
    pub water: Field,
    pub food: Field,
    pub bed: Field,
    pub workshop: Field,
    pub pile: Field,
    pub stair: Field,
    /// To the mason's bench, where blocks are fetched from (D-456).
    pub mason: Field,
}

/// What each kind of place the fields are worked out to is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Places {
    pub water: Vec<Spot>,
    pub food: Vec<Spot>,
    pub bed: Vec<Spot>,
    pub workshop: Vec<Spot>,
    pub pile: Vec<Spot>,
    pub stair: Vec<Spot>,
    pub mason: Vec<Spot>,
}

/// The fields last worked out, with the ground and places they were
/// worked out from.
#[derive(Default)]
pub struct KeptFields {
    pub made_of: Option<(Ways, Places, u32)>,
    pub fields: Option<std::sync::Arc<Fields>>,
}

/// The fields each world keeps between ticks.
pub static FIELDS: antwika_abi::kernel::Memo<KeptFields> = antwika_abi::kernel::Memo::new();

impl Places {
    /// The fields to these places over `ways`, a level's climb weighing
    /// `climb` tiles, worked out anew only when the ground, the places or
    /// the climb differ from those the world `lineage`'s were last worked
    /// out from (lineage 0 keeps nothing).
    pub fn fields(&self, ways: &Ways, climb: u32, lineage: u64) -> std::sync::Arc<Fields> {
        let work = || {
            std::sync::Arc::new(Fields {
                water: ways.field(&self.water, climb),
                food: ways.field(&self.food, climb),
                bed: ways.field(&self.bed, climb),
                workshop: ways.field(&self.workshop, climb),
                pile: ways.field(&self.pile, climb),
                stair: ways.field(&self.stair, climb),
                mason: ways.field(&self.mason, climb),
            })
        };
        if lineage == 0 {
            return work();
        }
        let kept = FIELDS.with(lineage, |kept| {
            kept.made_of
                .as_ref()
                .filter(|(was, places, then)| was == ways && places == self && *then == climb)
                .and(kept.fields.clone())
        });
        kept.unwrap_or_else(|| {
            let fields = work();
            FIELDS.with(lineage, |kept| {
                kept.made_of = Some((ways.clone(), self.clone(), climb));
                kept.fields = Some(std::sync::Arc::clone(&fields));
            });
            fields
        })
    }
}

/// The walk from `a` to `b` as a dwarf reckons it: the tiles between
/// them, the more of across and down, and each level `climb` tiles.
pub fn reckoned(a: Spot, b: Spot, climb: u32) -> u32 {
    let tiles = a.0.abs_diff(b.0).max(a.1.abs_diff(b.1));
    tiles.saturating_add(a.2.abs_diff(b.2).saturating_mul(climb))
}

/// A need as the need map counts it, a thousand: the thousandths left
/// after some halvings still say how many are remembered.
/// Not tuning: a unit numbers are counted in (D-390).
pub const NEED: u32 = 1000;

/// What a dwarf turning to `task` adds where it stands, with a walk of
/// `walk` to the relief it chose (D-245): a thirst drinking, a hunger
/// eating, a tiredness going to bed; none for another task, nor for a
/// need met at hand.
#[must_use]
pub fn need(task: u32, walk: u32) -> Footfall {
    let mut tread = Footfall::default();
    if walk == 0 {
        return tread;
    }
    match task {
        DRINK => (tread.thirst, tread.thirst_walk) = (NEED, walk),
        EAT => (tread.hunger, tread.hunger_walk) = (NEED, walk),
        SLEEP => (tread.tired, tread.tired_walk) = (NEED, walk),
        _ => {}
    }
    tread
}

/// A footfall's counts, in its schema's order.
pub fn counts(tile: &mut Footfall) -> [&mut u32; 9] {
    [
        &mut tile.steps,
        &mut tile.thirst,
        &mut tile.thirst_walk,
        &mut tile.hunger,
        &mut tile.hunger_walk,
        &mut tile.tired,
        &mut tile.tired_walk,
        &mut tile.worked,
        &mut tile.dark,
    ]
}

/// `tread`'s counts added to `tile`'s.
pub fn add(tile: &mut Footfall, mut tread: Footfall) {
    for (count, more) in counts(tile).into_iter().zip(counts(&mut tread)) {
        *count = count.saturating_add(*more);
    }
}

/// `tile` faded: each of its counts halved. Whether anything is left.
pub fn fade(tile: &mut Footfall) -> bool {
    counts(tile).into_iter().fold(false, |left, count| {
        *count = count.checked_div(2).unwrap_or(0);
        left || *count > 0
    })
}

antwika_abi::reads! {
    /// The components `maps` reads.
    pub struct MapsReads {
        dwarf: crate::Mind,
        species: crate::Species,
        walker: crate::Walker,
        destination: crate::Destination,
        attached: crate::Attached,
        health: crate::Health,
        vital: crate::Vital,
        torch: crate::Torch,
        light: crate::Light,
        tile: crate::Tile,
    }
}

antwika_abi::writes! {
    /// The components `maps` writes, and spawns with.
    pub struct MapsWrites {
        footfall: crate::Footfall,
        doing: crate::Doing,
    }
}

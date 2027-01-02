//! The architect's bigger picture (D-501): what each part of a level is
//! laid out for, before anything is placed there. A level's squares of the
//! frame (D-460) are parted among the areas `data/content/areas.ron` names,
//! each a blotch grown outward from a first square: from where most of its
//! things are already, or else by the stairs or far from them, as the area
//! would lie, homes as far from loud work as may be. The architect weighs
//! each place by it, and so does a dwarf with an idea of its own (D-504).

use super::*;
use crate::appeal::cell;
use crate::content::areas;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub use crate::content::areas::{CRAFTS, FOOD, LIVING, STORES, WORKS};

/// A square of the frame, by how many across and down from the map's
/// middle.
pub type Square = (i32, i32);

/// The squares of a map, `side` tiles a side with their lines, laid from
/// its middle, `heart`.
#[derive(Clone, Copy, Debug)]
pub struct Paper {
    pub width: i32,
    pub height: i32,
    pub side: i32,
}

impl Paper {
    fn heart(&self) -> (i32, i32) {
        let half = |all: i32| all.checked_div(2).unwrap_or(0);
        (half(self.width), half(self.height))
    }

    /// The square `(x, y)` is in.
    pub fn square(&self, (x, y): (i32, i32)) -> Square {
        let (hx, hy) = self.heart();
        let side = self.side.max(1);
        (
            x.saturating_sub(hx).div_euclid(side),
            y.saturating_sub(hy).div_euclid(side),
        )
    }

    /// The tile in the middle of `square`.
    pub fn middle(&self, (sx, sy): Square) -> (i32, i32) {
        let (hx, hy) = self.heart();
        let side = self.side.max(1);
        let half = side.checked_div(2).unwrap_or(0);
        let at = |heart: i32, squares: i32| {
            heart
                .saturating_add(squares.saturating_mul(side))
                .saturating_add(half)
        };
        (at(hx, sx), at(hy, sy))
    }

    /// Every square whose middle is well inside the map.
    fn squares(&self) -> Vec<Square> {
        let (from, to) = (
            self.square((0, 0)),
            self.square((self.width.saturating_sub(1), self.height.saturating_sub(1))),
        );
        let inside = |square: &Square| {
            let (x, y) = self.middle(*square);
            x > 1 && y > 1 && x < self.width.saturating_sub(2) && y < self.height.saturating_sub(2)
        };
        (from.1..=to.1)
            .flat_map(|sy| (from.0..=to.0).map(move |sx| (sx, sy)))
            .filter(inside)
            .collect()
    }
}

/// Which of an area's shares a level goes by, by its place in `shares`.
/// Not tuning: numbers that name them (D-390).
pub const SURFACE: usize = 0;
/// Not tuning: a number that names it (D-390).
pub const HOME: usize = 1;
/// Not tuning: a number that names it (D-390).
pub const NEXT: usize = 2;
/// Not tuning: a number that names it (D-390).
pub const DEEP: usize = 3;

/// What a level is laid out by.
#[derive(Clone, Debug, Default)]
pub struct Ground {
    /// Where one comes onto it: the ends of its stairs.
    pub stairs: Vec<(i32, i32)>,
    /// What is on it already, each its area, where, and how much it counts.
    pub there: Vec<(u32, (i32, i32), u32)>,
    /// What it was laid out as before, a little to go by.
    pub before: BTreeMap<Square, u32>,
    /// Which of an area's shares it goes by.
    pub kind: usize,
    /// How far from the stairs it is laid out, in tiles.
    pub reach: u32,
    /// What the edges of the blotches are drawn by.
    pub seed: u64,
}

/// The tiles between two squares' middles, the more of across and down.
fn apart(a: (i32, i32), b: (i32, i32)) -> u32 {
    a.0.abs_diff(b.0).max(a.1.abs_diff(b.1))
}

/// The area of each square of a level laid out as `ground` says (D-501).
/// The squares its stairs come up in are none's: halls.
pub fn draw(paper: &Paper, ground: &Ground) -> BTreeMap<Square, u32> {
    let halls: BTreeSet<Square> = ground.stairs.iter().map(|&at| paper.square(at)).collect();
    let from_stairs = |square: Square| {
        let middle = paper.middle(square);
        let ends = ground.stairs.iter().map(|&at| apart(at, middle));
        ends.min().unwrap_or_else(|| apart(paper.heart(), middle))
    };
    let squares: Vec<Square> = paper
        .squares()
        .into_iter()
        .filter(|square| !halls.contains(square) && from_stairs(*square) <= ground.reach)
        .collect();
    let mut counts: BTreeMap<(u32, Square), u32> = BTreeMap::new();
    let had = ground
        .before
        .iter()
        .map(|(&square, &area)| (area, square, 1));
    let there = ground
        .there
        .iter()
        .map(|&(area, at, weight)| (area, paper.square(at), weight));
    for (area, square, weight) in there.chain(had) {
        let count = counts.entry((area, square)).or_default();
        *count = count.saturating_add(weight);
    }
    let count = |area: u32, square: Square| counts.get(&(area, square)).copied().unwrap_or(0);
    let all = u32::try_from(squares.len()).unwrap_or(u32::MAX);
    let numbered = || (0_u32..).zip(areas::NAMES);
    let mut left: Vec<u32> = areas::SHARES
        .iter()
        .map(|shares| {
            let share = shares.get(ground.kind).copied().unwrap_or(0);
            all.saturating_mul(share).div_ceil(100)
        })
        .collect();
    // The first square of each: the loud one's, then the homes', then the
    // rest, those with something there already by what is.
    let mut order: Vec<u32> = numbered().map(|(area, _)| area).collect();
    let flag = |flags: &[bool], area: u32| {
        usize::try_from(area)
            .ok()
            .and_then(|at| flags.get(at).copied())
            .unwrap_or(false)
    };
    order.sort_by_key(|&area| (!flag(&areas::LOUD, area), !flag(&areas::FAR, area), area));
    let mut seeds: Vec<(u32, Square)> = Vec::new();
    for area in order {
        let taken = |square: &Square| seeds.iter().any(|(_, seed)| seed == square);
        let from_loud = |square: Square| {
            let loud = seeds.iter().filter(|&&(of, _)| flag(&areas::LOUD, of));
            loud.map(|&(_, seed)| apart(paper.middle(seed), paper.middle(square)))
                .min()
                .unwrap_or(0)
        };
        let first = squares
            .iter()
            .copied()
            .filter(|square| !taken(square))
            .max_by_key(|&square| {
                let away = i64::from(from_stairs(square));
                let lies = if flag(&areas::FAR, area) {
                    away.saturating_add(i64::from(from_loud(square)).saturating_mul(2))
                } else {
                    away.saturating_neg()
                };
                (count(area, square), lies, Reverse(square))
            });
        seeds.extend(first.map(|square| (area, square)));
    }
    // Grown outward, the cheapest square next: a step each, the shorter the
    // more squares it is to have; what of its own lies there drawing it on
    // and what of others' keeping it out; and a chance of a little more or
    // less, so that no edge is ruled. One hemmed in with squares to come
    // goes on from the free one nearest its first.
    let pace: Vec<i64> = left
        .iter()
        .map(|&squares| i64::from(squares.max(1)))
        .collect();
    let whole: i64 = pace.iter().sum();
    let mut drawn: BTreeMap<Square, u32> = BTreeMap::new();
    let mut edge: BinaryHeap<Reverse<(i64, u32, Square)>> = seeds
        .iter()
        .map(|&(area, square)| Reverse((0, area, square)))
        .collect();
    let laid: BTreeSet<Square> = squares.into_iter().collect();
    loop {
        let Some(Reverse((cost, area, square))) = edge.pop() else {
            let short = (0_u32..).zip(&left).filter(|&(_, &left)| left > 0);
            let Some((area, _)) = short.max_by_key(|&(area, &left)| (left, Reverse(area))) else {
                break;
            };
            let first = seeds.iter().find(|&&(of, _)| of == area);
            let first = first.map_or((0, 0), |&(_, seed)| seed);
            let free = laid.iter().filter(|square| !drawn.contains_key(square));
            let Some(&next) = free.min_by_key(|&&square| (apart(square, first), square)) else {
                break;
            };
            edge.push(Reverse((0, area, next)));
            continue;
        };
        let quota = usize::try_from(area).ok().and_then(|at| left.get_mut(at));
        let Some(quota) = quota.filter(|left| **left > 0 && !drawn.contains_key(&square)) else {
            continue;
        };
        *quota = quota.saturating_sub(1);
        drawn.insert(square, area);
        let (sx, sy) = square;
        for (dx, dy) in [(0, -1), (-1, 0), (1, 0), (0, 1)] {
            let next = (sx.saturating_add(dx), sy.saturating_add(dy));
            if !laid.contains(&next) || drawn.contains_key(&next) {
                continue;
            }
            let own = i64::from(count(area, next));
            let others: i64 = numbered()
                .filter(|&(other, _)| other != area)
                .map(|(other, _)| i64::from(count(other, next)))
                .sum();
            let stream = next.0.cast_unsigned() ^ next.1.cast_unsigned().rotate_left(16);
            let chance = i64::from(random_u32(ground.seed, 0, stream, area) % 7);
            let step = others
                .saturating_sub(own)
                .saturating_mul(4)
                .saturating_add(10)
                .saturating_add(chance);
            let slow = usize::try_from(area).ok().and_then(|at| pace.get(at));
            let step = step
                .max(1)
                .saturating_mul(whole)
                .checked_div(slow.copied().unwrap_or(1))
                .unwrap_or(1);
            edge.push(Reverse((cost.saturating_add(step), area, next)));
        }
    }
    drawn
}

/// The districts as the colony has them, by chunk: what each tile is laid
/// out for.
#[derive(Clone, Debug, Default)]
pub struct Districts(pub BTreeMap<Spot, Vec<u32>>);

impl Districts {
    /// Those of the column of `District`s.
    pub fn of(column: ColumnRef<'_>) -> Self {
        let chunks = tasks::entries(column).map(|(_, words)| {
            let chunk = District::read(words);
            ((chunk.cx, chunk.cy, chunk.z), words.to_vec())
        });
        Self(chunks.collect())
    }

    /// The area `at` is laid out for, if for any.
    pub fn at(&self, at: Spot) -> Option<u32> {
        let (word, up) = cell(at);
        let words = self.0.get(&chunk_of(at))?;
        (words.get(word)?.checked_shr(up)? & 0xff).checked_sub(1)
    }

    /// Whether level `z` is laid out at all.
    pub fn has(&self, z: i32) -> bool {
        self.0.keys().any(|chunk| chunk.2 == z)
    }
}

/// The ground about the hospital beds `beds`, `reach` tiles each way, which is
/// for the hurt (D-653).
pub fn round_beds(beds: &[Spot], reach: u32) -> BTreeSet<Spot> {
    let far = i32::try_from(reach).unwrap_or(0);
    beds.iter()
        .flat_map(|&bed| crate::plan::square(bed, far))
        .collect()
}

/// The area the workshop numbered `number` goes in, by its zone.
pub fn of_workshop(number: u32) -> Option<u32> {
    let zone = content::zones::ZONE.get(usize::try_from(number).ok()?)?;
    areas::OF_ZONE.get(usize::try_from(*zone).ok()?).copied()
}

antwika_abi::reads! {
    /// The components `districts` reads.
    pub struct DistrictReads {
        plan: crate::Plan,
        known: crate::Known,
        stair: crate::Stair,
        tile: crate::Tile,
        workshop: crate::Workshop,
        room: crate::Room,
        mark: crate::Mark,
        fitted: crate::Fitted,
    }
}

antwika_abi::writes! {
    /// The components `districts` writes, and spawns.
    pub struct DistrictWrites {
        district: crate::District,
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects)]
mod tests {
    use super::*;

    const PAPER: Paper = Paper {
        width: 60,
        height: 45,
        side: 4,
    };

    fn ground() -> Ground {
        Ground {
            stairs: vec![(30, 22)],
            kind: HOME,
            reach: 20,
            seed: 7,
            ..Ground::default()
        }
    }

    /// Whether half the squares of `area` are one blotch.
    fn whole(drawn: &BTreeMap<Square, u32>, area: u32) -> bool {
        let its: BTreeSet<Square> = drawn
            .iter()
            .filter(|&(_, &of)| of == area)
            .map(|(&square, _)| square)
            .collect();
        let blotch = |from: Square| {
            let mut seen = BTreeSet::from([from]);
            let mut look = vec![from];
            while let Some((x, y)) = look.pop() {
                for next in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                    if its.contains(&next) && seen.insert(next) {
                        look.push(next);
                    }
                }
            }
            seen.len()
        };
        let largest = its.iter().map(|&square| blotch(square)).max();
        largest.is_some_and(|largest| largest * 2 >= its.len())
    }

    #[test]
    fn a_square_is_found_by_any_of_its_tiles_and_has_its_middle_in_it() {
        assert_eq!(PAPER.square((30, 22)), (0, 0));
        assert_eq!(PAPER.square((29, 26)), (-1, 1));
        assert_eq!(PAPER.middle((-1, 1)), (28, 28));
        assert_eq!(PAPER.square(PAPER.middle((-1, 1))), (-1, 1));
    }

    #[test]
    fn a_level_is_parted_in_blotches_each_of_its_share_homes_far_from_loud_work() {
        let drawn = draw(&PAPER, &ground());
        for area in 0..5 {
            assert!(whole(&drawn, area), "{area}: {drawn:?}");
        }
        assert!(!drawn.contains_key(&(0, 0)), "the stair's square is a hall");
        let count = |area| drawn.values().filter(|&&of| of == area).count();
        assert!(count(LIVING) > count(WORKS) && count(WORKS) >= count(FOOD));
        let mean = |area: u32| {
            let far: Vec<u32> = drawn
                .iter()
                .filter(|&(_, &of)| of == area)
                .map(|(&square, _)| apart(PAPER.middle(square), (30, 22)))
                .collect();
            far.iter().sum::<u32>() / u32::try_from(far.len()).unwrap()
        };
        assert!(mean(LIVING) > mean(STORES), "out of the way");
        assert_eq!(draw(&PAPER, &ground()), drawn, "the same each time");
    }

    #[test]
    fn an_area_grows_from_what_is_there_already_and_keeps_to_where_it_was() {
        // A mason's bench far to the west: the works are about it.
        let mut with = ground();
        with.there = vec![(WORKS, (14, 22), 4)];
        let drawn = draw(&PAPER, &with);
        assert_eq!(drawn[&PAPER.square((14, 22))], WORKS);
        // Drawn again with nothing there but what was before, most stays.
        let mut again = ground();
        again.before = drawn.clone();
        let later = draw(&PAPER, &again);
        let same = drawn.iter().filter(|&(at, of)| later.get(at) == Some(of));
        assert!(same.count() * 3 > drawn.len() * 2);
    }

    #[test]
    fn each_workshop_has_an_area_by_its_zone() {
        let area = |number| of_workshop(number).unwrap();
        assert_eq!(area(content::workshops::HEARTH), FOOD);
        assert_eq!(area(content::workshops::FORGE), WORKS);
        assert_eq!(area(content::workshops::LOOM), CRAFTS);
        assert_eq!(of_workshop(u32::MAX), None);
    }
}

//! How places smell (D-512): what each thing, workshop, stain and body
//! smells of, and how far the air carries it.

use super::*;
use crate::content::smells;
use std::collections::VecDeque;

antwika_abi::reads! {
    /// The components `smell` reads.
    pub struct SmellReads {
        known: crate::Known,
        chunk: crate::Chunk,
        solid: crate::Solid,
        size: crate::Size,
        tile: crate::Tile,
        door: crate::Door,
        attached: crate::Attached,
        stack: crate::Stack,
        workshop: crate::Workshop,
        dwarf: crate::Mind,
        walker: crate::Walker,
        health: crate::Health,
        vital: crate::Vital,
        blood: crate::Blood,
        buried: crate::Buried,
        soil: crate::Soil,
    }
}

antwika_abi::writes! {
    /// The components `smell` writes, and spawns.
    pub struct SmellWrites {
        smell: crate::Smell,
    }
}

/// How the things of `number` smell, of the list `of`; nothing unless it
/// says.
pub fn of(of: &[(u32, i32)], number: u32) -> i32 {
    of.iter()
        .find(|&&(it, _)| it == number)
        .map_or(0, |&(_, smells)| smells)
}

/// The air round what smells: each of `sources`, where it is and how it
/// smells, carried from tile to tile where it is `open`, less by its share
/// for each step, till nothing is left `REACH` tiles off. All that comes to
/// a tile, together.
pub fn carried(sources: &[(Spot, i32)], open: impl Fn(Spot) -> bool) -> BTreeMap<Spot, i32> {
    let mut air: BTreeMap<Spot, i32> = BTreeMap::new();
    let reach = i32::try_from(smells::REACH).unwrap_or(i32::MAX);
    for &(from, smells) in sources {
        let mut seen = BTreeSet::from([from]);
        let mut look = VecDeque::from([(from, 0_i32)]);
        while let Some((at, steps)) = look.pop_front() {
            let left = reach.saturating_sub(steps);
            let here = smells.saturating_mul(left).checked_div(reach).unwrap_or(0);
            let all = air.entry(at).or_insert(0);
            *all = all.saturating_add(here);
            if left <= 1 {
                continue;
            }
            let (x, y, z) = at;
            for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
                let next = (x.saturating_add(dx), y.saturating_add(dy), z);
                if open(next) && seen.insert(next) {
                    look.push_back((next, steps.saturating_add(1)));
                }
            }
        }
    }
    air
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_smell_thins_as_it_spreads_and_stops_at_a_wall() {
        // A passage from (0, 0) to (9, 0), and a wall at (3, 0).
        let passage = |wall: Option<i32>| {
            move |(x, y, _): Spot| y == 0 && (0..=9).contains(&x) && Some(x) != wall
        };
        let air = carried(&[((0, 0, 1), -60)], passage(None));
        let at = |air: &BTreeMap<Spot, i32>, x| air.get(&(x, 0, 1)).copied();
        assert_eq!(
            (at(&air, 0), at(&air, 3), at(&air, 6)),
            (Some(-60), Some(-30), None)
        );
        let shut = carried(&[((0, 0, 1), -60)], passage(Some(3)));
        assert_eq!((at(&shut, 2), at(&shut, 4)), (Some(-40), None));
        // Good and bad together.
        let both = carried(&[((0, 0, 1), -60), ((0, 0, 1), 60)], passage(None));
        assert_eq!(at(&both, 1), Some(0));
        assert_eq!(of(&[(4, -3)], 4) + of(&[(4, -3)], 5), -3);
    }
}

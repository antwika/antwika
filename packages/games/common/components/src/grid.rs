//! A grid of tiles, some blocked, and the shortest way across it; and
//! the tiles solid things cover.

use crate::{Size, Tile};
use antwika_domain::storage::ColumnRef;
use std::collections::VecDeque;

/// Every tile the entities of `slots` cover: from their Tile, across
/// and down their Size, or the one tile without.
#[must_use]
pub fn covered(slots: &[u32], tiles: ColumnRef<'_>, sizes: ColumnRef<'_>) -> Vec<(i32, i32)> {
    slots
        .iter()
        .filter_map(|&slot| {
            let tile = Tile::read(tiles.get(slot)?);
            let size = sizes.get(slot).map_or(Size { w: 1, h: 1 }, Size::read);
            let (w, h) = (
                i32::try_from(size.w).unwrap_or(1),
                i32::try_from(size.h).unwrap_or(1),
            );
            Some((0..h).flat_map(move |dy| {
                (0..w).map(move |dx| (tile.x.saturating_add(dx), tile.y.saturating_add(dy)))
            }))
        })
        .flatten()
        .collect()
}

/// The four tiles beside a tile: up, right, down, left.
const STEPS: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// A `width` by `height` grid of tiles from (0, 0); tiles outside it are
/// blocked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid {
    width: i32,
    height: i32,
    blocked: Vec<bool>,
}

impl Grid {
    /// An open grid.
    #[must_use]
    pub fn new(width: i32, height: i32) -> Self {
        let tiles = usize::try_from(width.max(0).saturating_mul(height.max(0))).unwrap_or(0);
        Self {
            width,
            height,
            blocked: vec![false; tiles],
        }
    }

    fn index(&self, (x, y): (i32, i32)) -> Option<usize> {
        let inside = (0..self.width).contains(&x) && (0..self.height).contains(&y);
        inside
            .then(|| usize::try_from(y.saturating_mul(self.width).saturating_add(x)).ok())
            .flatten()
    }

    /// Blocks a tile, or opens it again; tiles outside the grid stay
    /// blocked.
    pub fn set_blocked(&mut self, tile: (i32, i32), blocked: bool) {
        if let Some(at) = self.index(tile) {
            self.blocked[at] = blocked;
        }
    }

    /// Whether a tile can be walked on.
    #[must_use]
    pub fn open(&self, tile: (i32, i32)) -> bool {
        self.index(tile).is_some_and(|at| !self.blocked[at])
    }

    /// The first step from `from` toward the nearest open tile `goal`
    /// accepts, and that tile; `None` when none can be reached. From a
    /// goal, the step is to stay.
    #[must_use]
    pub fn route(
        &self,
        from: (i32, i32),
        goal: impl Fn((i32, i32)) -> bool,
    ) -> Option<((i32, i32), (i32, i32))> {
        let start = self.index(from)?;
        let mut came: Vec<Option<(i32, i32)>> = vec![None; self.blocked.len()];
        came[start] = Some(from);
        let mut queue = VecDeque::from([from]);
        while let Some(at) = queue.pop_front() {
            if goal(at) {
                // Back to the tile after the start.
                let mut first = at;
                while let Some(previous) = self
                    .index(first)
                    .and_then(|index| came[index])
                    .filter(|&previous| previous != from)
                {
                    first = previous;
                }
                return Some((first, at));
            }
            for (dx, dy) in STEPS {
                let next = (at.0.saturating_add(dx), at.1.saturating_add(dy));
                if let Some(index) = self
                    .index(next)
                    .filter(|&index| !self.blocked[index] && came[index].is_none())
                {
                    came[index] = Some(at);
                    queue.push_back(next);
                }
            }
        }
        None
    }
}

/// Whether a body at `from` sees `to`: no farther than `range` tiles,
/// corners too, and nothing blocked between them, not counting either.
#[must_use]
pub fn in_sight(grid: &Grid, from: (i32, i32), to: (i32, i32), range: u32) -> bool {
    let (dx, dy) = (
        i64::from(to.0).saturating_sub(i64::from(from.0)),
        i64::from(to.1).saturating_sub(i64::from(from.1)),
    );
    let steps = dx.abs().max(dy.abs());
    let along = |start: i32, delta: i64, i: i64| {
        let twice = delta
            .saturating_mul(i)
            .saturating_mul(2)
            .saturating_add(steps);
        let offset = twice.div_euclid(steps.saturating_mul(2).max(1));
        i32::try_from(i64::from(start).saturating_add(offset)).unwrap_or(start)
    };
    steps <= i64::from(range)
        && (1..steps).all(|i| grid.open((along(from.0, dx, i), along(from.1, dy, i))))
}

/// Whether two tiles are side by side.
#[must_use]
pub fn beside(a: (i32, i32), b: (i32, i32)) -> bool {
    a.0.abs_diff(b.0).saturating_add(a.1.abs_diff(b.1)) == 1
}

/// Whether a walker at `at` has reached `target`: on it, or beside it
/// when it cannot be walked on.
#[must_use]
pub fn reached(grid: &Grid, at: (i32, i32), target: (i32, i32)) -> bool {
    at == target || (!grid.open(target) && beside(at, target))
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects)]
mod tests {
    use super::*;

    #[test]
    fn sees_within_range_past_nothing_blocked() {
        let mut grid = Grid::new(5, 5);
        grid.set_blocked((2, 2), true);
        assert!(in_sight(&grid, (0, 0), (3, 1), 3));
        assert!(!in_sight(&grid, (0, 0), (4, 4), 9), "blocked at (2, 2)");
        assert!(!in_sight(&grid, (0, 0), (4, 0), 3), "too far");
    }

    #[test]
    fn routes_round_blocked_tiles_to_the_nearest_goal() {
        // A wall down column 1, open at the bottom.
        let mut grid = Grid::new(3, 3);
        grid.set_blocked((1, 0), true);
        grid.set_blocked((1, 1), true);
        grid.set_blocked((9, 9), true);
        assert!(!grid.open((1, 0)) && grid.open((0, 0)) && !grid.open((-1, 0)));
        assert_eq!(
            grid.route((0, 0), |tile| tile == (2, 0)),
            Some(((0, 1), (2, 0)))
        );
        assert_eq!(
            grid.route((2, 0), |tile| tile == (2, 0)),
            Some(((2, 0), (2, 0)))
        );
        assert_eq!(grid.route((0, 0), |tile| tile == (1, 0)), None, "blocked");
        assert_eq!(grid.route((5, 5), |_| true), None, "outside");
        grid.set_blocked((1, 1), false);
        assert_eq!(
            grid.route((0, 1), |tile| tile == (2, 1)),
            Some(((1, 1), (2, 1)))
        );
        assert!(beside((0, 0), (0, 1)) && !beside((0, 0), (1, 1)));
        assert!(reached(&grid, (0, 0), (1, 0)), "beside a blocked target");
        assert!(
            !reached(&grid, (0, 2), (1, 2)),
            "an open one must be walked onto"
        );
        assert!(reached(&grid, (1, 2), (1, 2)));
    }

    #[test]
    fn solid_things_cover_their_size() {
        use antwika_domain::storage::SparseSet;
        let tiles = SparseSet::from_parts(2, vec![1, 2, 3], vec![5, 6, 0, 0, 9, 9]).unwrap();
        let sizes = SparseSet::from_parts(2, vec![2], vec![2, 1]).unwrap();
        // Slot 1 one tile, slot 2 two across, slot 4 no tile at all.
        assert_eq!(
            covered(&[1, 2, 4], tiles.view(), sizes.view()),
            vec![(5, 6), (0, 0), (1, 0)]
        );
    }
}

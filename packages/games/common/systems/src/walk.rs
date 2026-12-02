//! Walkers stepping toward their destinations.

use antwika_abi::kernel::{CpuKernel, Kernel};
use common_components::grid::{Grid, covered, reached};
use common_components::{Destination, Walker};

/// The walk kernel. Settings: the grid's `width` and `height`.
pub struct Walk;

impl CpuKernel for Walk {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let setting = |key, default| i32::try_from(kernel.setting(key, default)).unwrap_or(0);
        let mut grid = Grid::new(setting("width", 64), setting("height", 64));
        let (destinations, solids, tiles) = (kernel.read(0), kernel.read(1), kernel.read(2));
        for tile in covered(solids.slots, tiles, kernel.read(3)) {
            grid.set_blocked(tile, true);
        }
        let [walkers] = kernel.writes() else {
            return Err(1);
        };
        for (slot, value) in walkers.entries() {
            let mut walker = Walker::read(value);
            walker.wait = walker.wait.saturating_sub(1);
            let at = (walker.x, walker.y);
            let target = destinations
                .get(slot)
                .map(Destination::read)
                .filter(|destination| destination.set)
                .map(|destination| (destination.x, destination.y))
                .filter(|&target| walker.wait == 0 && !reached(&grid, at, target));
            let step = target
                .and_then(|target| grid.route(at, |tile| reached(&grid, tile, target)))
                .map(|(step, _)| step);
            step.into_iter().for_each(|(x, y)| {
                (walker.step_x, walker.step_y) =
                    (x.saturating_sub(walker.x), y.saturating_sub(walker.y));
                (walker.x, walker.y, walker.wait) = (x, y, walker.period);
            });
            walker.write(value);
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use crate::testing::system;
    use antwika_test_kit::{column, run_system};
    use common_components::{Solid, Tile};
    use std::collections::BTreeMap;

    #[test]
    fn steps_round_solid_tiles_every_period_and_stops_beside_a_solid_target() {
        let system = system("walk");
        assert!(run_system(system.as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        let walker = |x, y, wait| {
            Walker {
                x,
                y,
                period: 3,
                wait,
                ..Walker::default()
            }
            .to_words()
        };
        let to = |x, y, set| Destination { x, y, set }.to_words();
        // A rock at (1, 0); walker 0 heads for it, 1 for (2, 0) past it,
        // 2 waits, 3 has nowhere to go, 4 is where it wants to be.
        let reads = [
            column(
                Destination::WORDS as u32,
                &[
                    (0, &to(1, 0, true)),
                    (1, &to(2, 0, true)),
                    (2, &to(2, 0, true)),
                    (3, &to(2, 0, false)),
                    (4, &to(0, 2, true)),
                ],
            ),
            column(Solid::WORDS as u32, &[(9, &[])]),
            column(Tile::WORDS as u32, &[(9, &Tile { x: 1, y: 0 }.to_words())]),
            column(2, &[]),
        ];
        let mut writes = [column(
            Walker::WORDS as u32,
            &[
                (0, &walker(0, 1, 0)),
                (1, &walker(0, 0, 1)),
                (2, &walker(0, 0, 2)),
                (3, &walker(0, 0, 0)),
                (4, &walker(0, 2, 0)),
            ],
        )];
        let config = BTreeMap::from([("width".to_string(), 3), ("height".to_string(), 3)]);
        run_system(system.as_ref(), &reads, &mut writes, 10, &config).unwrap();
        let at = |slot| {
            let walker = Walker::read(writes[0].get(slot).unwrap());
            ((walker.x, walker.y), walker.wait)
        };
        assert_eq!(at(0), ((0, 0), 3), "beside the rock");
        assert_eq!(at(1), ((0, 1), 3), "round the rock");
        let stepped = Walker::read(writes[0].get(1).unwrap());
        assert_eq!((stepped.step_x, stepped.step_y), (0, 1), "down");
        assert_eq!(at(2), ((0, 0), 1), "still waiting");
        assert_eq!(at(3), ((0, 0), 0));
        assert_eq!(at(4), ((0, 2), 0));
        // Already beside the rock, walker 0 stays.
        run_system(system.as_ref(), &reads, &mut writes, 10, &config).unwrap();
        assert_eq!(Walker::read(writes[0].get(0).unwrap()).x, 0);
    }
}

//! Walkers stepping toward their destinations. A walker with Energy
//! walks at half pace when it has less than a quarter of what it can
//! hold, not at all with none, and each step it takes is Exertion
//! (D-79). A sleeping walker does not walk (D-80).

use antwika_abi::kernel::{CpuKernel, Kernel};
use common_components::grid::{Grid, covered, reached};
use common_components::rules::value_mut;
use common_components::{Destination, Energy, Exertion, Rest, Walker};

/// The walk kernel. Settings: the grid's `width` and `height`, and
/// `step`, the exertion of a step.
pub struct Walk;

impl CpuKernel for Walk {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let setting = |key, default| i32::try_from(kernel.setting(key, default)).unwrap_or(0);
        let mut grid = Grid::new(setting("width", 64), setting("height", 64));
        let (destinations, solids, tiles) = (kernel.read(0), kernel.read(1), kernel.read(2));
        for tile in covered(solids.slots, tiles, kernel.read(3)) {
            grid.set_blocked(tile, true);
        }
        let (energies, rests, step_work) = (
            kernel.read(4),
            kernel.read(5),
            u32::try_from(kernel.setting("step", 0)).unwrap_or(0),
        );
        let [walkers, exertions] = kernel.writes() else {
            return Err(1);
        };
        for (slot, value) in walkers.entries() {
            let mut walker = Walker::read(value);
            let energy = energies.get(slot).map(Energy::read);
            let asleep = rests
                .get(slot)
                .is_some_and(|words| Rest::read(words).asleep);
            let spent = asleep || energy.is_some_and(|energy| energy.amount == 0);
            let weak = energy.is_some_and(|energy| energy.amount.saturating_mul(4) < energy.most);
            walker.wait = walker.wait.saturating_sub(1);
            let at = (walker.x, walker.y);
            let target = destinations
                .get(slot)
                .map(Destination::read)
                .filter(|destination| destination.set)
                .map(|destination| (destination.x, destination.y))
                .filter(|&target| walker.wait == 0 && !spent && !reached(&grid, at, target));
            let step = target
                .and_then(|target| grid.route(at, |tile| reached(&grid, tile, target)))
                .map(|(step, _)| step);
            step.into_iter().for_each(|(x, y)| {
                (walker.step_x, walker.step_y) =
                    (x.saturating_sub(walker.x), y.saturating_sub(walker.y));
                let pace = walker.period.saturating_mul(if weak { 2 } else { 1 });
                (walker.x, walker.y, walker.wait) = (x, y, pace);
                value_mut(exertions, slot)
                    .into_iter()
                    .for_each(|words| Exertion { amount: step_work }.write(words));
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
        let to = |x, y, set| Destination { x, y, set, z: 0 }.to_words();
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
            column(Tile::WORDS as u32, &[(9, &Tile::at(1, 0).to_words())]),
            column(2, &[]),
        ];
        let mut writes = [
            column(
                Walker::WORDS as u32,
                &[
                    (0, &walker(0, 1, 0)),
                    (1, &walker(0, 0, 1)),
                    (2, &walker(0, 0, 2)),
                    (3, &walker(0, 0, 0)),
                    (4, &walker(0, 2, 0)),
                ],
            ),
            column(1, &[]),
        ];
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

    #[test]
    fn a_weak_walker_walks_at_half_pace_and_a_spent_one_not_at_all() {
        let system = system("walk");
        let walker = Walker {
            x: 0,
            y: 0,
            period: 3,
            wait: 0,
            ..Walker::default()
        }
        .to_words();
        let to = Destination {
            x: 2,
            y: 0,
            set: true,
            z: 0,
        }
        .to_words();
        let energy = |amount| Energy { amount, most: 100 }.to_words();
        // Walker 0 is strong, 1 weak, 2 spent.
        let reads = [
            column(Destination::WORDS as u32, &[(0, &to), (1, &to), (2, &to)]),
            column(0, &[]),
            column(2, &[]),
            column(2, &[]),
            column(
                Energy::WORDS as u32,
                &[(0, &energy(100)), (1, &energy(10)), (2, &energy(0))],
            ),
        ];
        let mut writes = [
            column(
                Walker::WORDS as u32,
                &[(0, &walker), (1, &walker), (2, &walker)],
            ),
            column(1, &[(0, &[0]), (1, &[0]), (2, &[0])]),
        ];
        let config = BTreeMap::from([
            ("width".to_string(), 3),
            ("height".to_string(), 1),
            ("step".to_string(), 2),
        ]);
        run_system(system.as_ref(), &reads, &mut writes, 3, &config).unwrap();
        let at = |slot| {
            let walker = Walker::read(writes[0].get(slot).unwrap());
            (walker.x, walker.wait)
        };
        assert_eq!([0, 1, 2].map(at), [(1, 3), (1, 6), (0, 0)]);
        let worked = |slot| writes[1].get(slot).unwrap()[0];
        assert_eq!([0, 1, 2].map(worked), [2, 2, 0]);
    }
}

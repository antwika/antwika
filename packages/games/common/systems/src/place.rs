//! Position from where things are.

use antwika_abi::kernel::{CpuKernel, Kernel};
use antwika_domain::fixed_point::Fx;
use common_components::{Body, Hide, Position, Tile, View, Walker};

/// Where hidden things are drawn: far above anything in view.
const HIDDEN: i32 = -1000;

/// The place kernel.
pub struct Place;

/// The tile a body is drawn on: the one under its middle.
fn middle(body: &Body) -> (i32, i32) {
    let half = |size: Fx| size.saturating_div(Fx::from_int(2));
    (
        body.x.saturating_add(half(body.w)).floor(),
        body.y.saturating_add(half(body.h)).floor(),
    )
}

impl CpuKernel for Place {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let (tiles, walkers, bodies) = (kernel.read(0), kernel.read(1), kernel.read(2));
        let (scrolls, views, hides) = (kernel.read(3), kernel.read(4), kernel.read(5));
        let view = views.value_at(0).map_or(View { x: 0, y: 0 }, View::read);
        let [positions] = kernel.writes() else {
            return Err(1);
        };
        for (slot, value) in positions.entries() {
            let at = bodies
                .get(slot)
                .map(|words| middle(&Body::read(words)))
                .or_else(|| {
                    walkers.get(slot).map(|words| {
                        let walker = Walker::read(words);
                        (walker.x, walker.y)
                    })
                })
                .or_else(|| {
                    tiles.get(slot).map(|words| {
                        let tile = Tile::read(words);
                        (tile.x, tile.y)
                    })
                });
            let scroll = scrolls.get(slot).is_some();
            let hidden = hides
                .get(slot)
                .is_some_and(|words| Hide::read(words).hidden);
            at.into_iter().for_each(|(x, y)| {
                let (dx, dy) = if scroll { (view.x, view.y) } else { (0, 0) };
                Position {
                    x: x.saturating_sub(dx),
                    y: if hidden { HIDDEN } else { y.saturating_sub(dy) },
                }
                .write(value);
            });
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use crate::testing::system;
    use antwika_test_kit::{column, empty, run_system};
    use common_components::Scrolls;
    use std::collections::BTreeMap;

    #[test]
    fn draws_bodies_walkers_and_tiles_where_the_view_shows_them() {
        let system = system("place");
        assert!(run_system(system.as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        let half = Fx::from_bits(1 << 15);
        let body = Body {
            x: Fx::from_int(3),
            y: Fx::from_int(4),
            w: half,
            h: Fx::ONE,
        }
        .to_words();
        let walker = Walker {
            x: 5,
            y: 6,
            period: 1,
            wait: 0,
        }
        .to_words();
        let tile = Tile { x: 7, y: 8 }.to_words();
        let hidden = Hide { hidden: true }.to_words();
        // Slot 0 a body, 1 a walker that scrolls, 2 a tile, 3 a hidden
        // tile, 4 nothing to place.
        let reads = [
            column(Tile::WORDS as u32, &[(2, &tile), (3, &tile)]),
            column(Walker::WORDS as u32, &[(1, &walker)]),
            column(Body::WORDS as u32, &[(0, &body)]),
            column(Scrolls::WORDS as u32, &[(1, &[])]),
            column(View::WORDS as u32, &[(9, &View { x: 2, y: 1 }.to_words())]),
            column(Hide::WORDS as u32, &[(3, &hidden)]),
        ];
        let mut writes = [column(
            Position::WORDS as u32,
            &[
                (0, &[0, 0]),
                (1, &[0, 0]),
                (2, &[0, 0]),
                (3, &[0, 0]),
                (4, &[9, 9]),
            ],
        )];
        run_system(system.as_ref(), &reads, &mut writes, 10, &BTreeMap::new()).unwrap();
        let at = |slot| writes[0].get(slot).unwrap().to_vec();
        assert_eq!(at(0), vec![3, 4]);
        assert_eq!(at(1), vec![3, 5]);
        assert_eq!(at(2), vec![7, 8]);
        assert_eq!(at(3), vec![7, HIDDEN.cast_unsigned()]);
        assert_eq!(at(4), vec![9, 9]);
        // Without a view, nothing is shifted.
        let mut writes = empty(&[Position::WORDS]);
        let mut reads = reads;
        reads[4] = column(View::WORDS as u32, &[]);
        run_system(system.as_ref(), &reads, &mut writes, 0, &BTreeMap::new()).unwrap();
    }
}

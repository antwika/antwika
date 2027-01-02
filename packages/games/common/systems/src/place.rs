//! Position from where things are: the tile, and how far from it a thing
//! between tiles is drawn (D-74). A thing held, or a part of a body, is
//! where what it hangs from is; one inside a container is out of sight
//! (D-76).

use antwika_abi::kernel::{CpuKernel, Kernel};
use antwika_domain::fixed_point::Fx;
use common_components::hold::Links;
use common_components::{Body, Hide, Position, Tile, View, Walker};

/// Where hidden things are drawn.
const HIDDEN: i32 = Position::HIDDEN;

/// The place kernel.
pub struct Place;

/// Half of a size.
fn half(size: Fx) -> Fx {
    size.saturating_div(Fx::from_int(2))
}

/// The tile under a body's middle, and how far from that tile a tile
/// centered on the middle lies: the body's place, to draw.
fn middle(body: &Body) -> ((i32, i32), (Fx, Fx)) {
    let along = |from: Fx, size: Fx| {
        let middle = from.saturating_add(half(size));
        let tile = middle.floor();
        let left = middle.saturating_sub(half(Fx::ONE));
        (tile, left.saturating_sub(Fx::from_int(tile)))
    };
    let ((x, dx), (y, dy)) = (along(body.x, body.w), along(body.y, body.h));
    ((x, y), (dx, dy))
}

/// A walker's tile, and how far back toward the tile it left it is
/// drawn: all the way when it has just stepped, none when its wait is
/// over, by how long that step takes. By the walker's period, one going
/// diagonally, limping or tired, whose steps take longer, stood still at
/// first and then slid a whole tile (D-598).
fn walking(walker: &Walker) -> ((i32, i32), (Fx, Fx)) {
    let left = Fx::from_int(i32::try_from(walker.wait.min(walker.pace)).unwrap_or(0))
        .checked_div(Fx::from_int(i32::try_from(walker.pace).unwrap_or(0)))
        .unwrap_or(Fx::ZERO);
    let back = |step: i32| {
        left.saturating_mul(Fx::from_int(step.clamp(-1, 1)))
            .saturating_neg()
    };
    (
        (walker.x, walker.y),
        (back(walker.step_x), back(walker.step_y)),
    )
}

antwika_abi::reads! {
    /// The components `place` reads.
    pub struct PlaceReads {
        tile: crate::Tile,
        walker: crate::Walker,
        body: crate::Body,
        scrolls: crate::Scrolls,
        view: crate::View,
        hide: crate::Hide,
        attached: crate::Attached,
    }
}

antwika_abi::writes! {
    /// The components `place` writes.
    pub struct PlaceWrites {
        position: crate::Position,
    }
}

impl CpuKernel for Place {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = PlaceReads::of(kernel);
        let (tiles, walkers, bodies) = (reading.tile, reading.walker, reading.body);
        let (scrolls, views, hides) = (reading.scrolls, reading.view, reading.hide);
        let view = views.value_at(0).map_or(View { x: 0, y: 0 }, View::read);
        let attached = reading.attached;
        let links = Links::shared(kernel.frame(), attached, kernel.generations());
        let Some(PlaceWrites {
            position: positions,
            ..
        }) = PlaceWrites::of(kernel)
        else {
            return Err(1);
        };
        for (slot, value) in positions.entries() {
            // What it hangs from, if anything, and whether that shuts it
            // away.
            let (root, shut) = links.root(slot);
            let at = bodies
                .get(root)
                .map(|words| middle(&Body::read(words)))
                .or_else(|| walkers.get(root).map(|words| walking(&Walker::read(words))))
                .or_else(|| {
                    tiles.get(root).map(|words| {
                        let tile = Tile::read(words);
                        ((tile.x, tile.y), (Fx::ZERO, Fx::ZERO))
                    })
                });
            // Its level: its walker's or its tile's (D-84).
            let level = walkers
                .get(root)
                .map(|words| Walker::read(words).z)
                .or_else(|| tiles.get(root).map(|words| Tile::read(words).z))
                .unwrap_or(0);
            let scroll = scrolls.get(slot).is_some();
            let hidden = shut
                || hides
                    .get(slot)
                    .is_some_and(|words| Hide::read(words).hidden);
            at.into_iter().for_each(|((x, y), (dx, dy))| {
                let (left, up) = if scroll { (view.x, view.y) } else { (0, 0) };
                Position {
                    x: x.saturating_sub(left),
                    y: if hidden { HIDDEN } else { y.saturating_sub(up) },
                    dx,
                    dy: if hidden { Fx::ZERO } else { dy },
                    z: level,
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
        // A quarter of its step back toward the tile it left, up and to
        // the left.
        let walker = Walker {
            x: 5,
            y: 6,
            period: 3,
            pace: 4,
            wait: 1,
            step_x: 1,
            step_y: 1,
            z: 0,
            moved: false,
            fallen: 0,
        }
        .to_words();
        let tile = Tile::at(7, 8).to_words();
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
                (0, &[0; 5]),
                (1, &[0; 5]),
                (2, &[0; 5]),
                (3, &[0; 5]),
                (4, &[9; 5]),
            ],
        )];
        run_system(system.as_ref(), &reads, &mut writes, 10, &BTreeMap::new()).unwrap();
        let at = |slot| Position::read(writes[0].get(slot).unwrap());
        let quarter = Fx::from_bits(1 << 14);
        let place = |x, y, dx, dy| Position { x, y, dx, dy, z: 0 };
        // The body's middle is at (3.25, 4.5): a tile centered there
        // starts a quarter left of tile 3.
        assert_eq!(at(0), place(3, 4, quarter.saturating_neg(), Fx::ZERO));
        assert_eq!(
            at(1),
            place(3, 5, quarter.saturating_neg(), quarter.saturating_neg())
        );
        assert_eq!(at(2), place(7, 8, Fx::ZERO, Fx::ZERO));
        assert_eq!(at(3), place(7, HIDDEN, Fx::ZERO, Fx::ZERO));
        assert_eq!(at(4), Position::read(&[9; 5]));
        // A walker that does not step is drawn on its tile.
        assert_eq!(walking(&Walker::default()).1, (Fx::ZERO, Fx::ZERO));
        // Without a view, nothing is shifted.
        let mut writes = empty(&[Position::WORDS]);
        let mut reads = reads;
        reads[4] = column(View::WORDS as u32, &[]);
        run_system(system.as_ref(), &reads, &mut writes, 0, &BTreeMap::new()).unwrap();
    }

    /// However long it takes, diagonal, limping or stiff (D-598).
    #[test]
    fn draws_each_tick_of_a_step_as_far_as_any_other() {
        for pace in [4, 5, 8, 11] {
            let back = |wait| {
                let walker = Walker {
                    period: 4,
                    pace,
                    wait,
                    step_x: 1,
                    step_y: 1,
                    ..Walker::default()
                };
                let (_, (dx, dy)) = walking(&walker);
                assert_eq!(dx, dy);
                dx.to_bits()
            };
            assert_eq!((back(pace), back(0)), (-(1 << 16), 0));
            let even = (1 << 16) / i32::try_from(pace).unwrap();
            for wait in 0..pace {
                assert!((back(wait) - back(wait + 1) - even).abs() <= 1);
            }
        }
    }

    #[test]
    fn draws_held_things_with_their_holder_and_hides_what_is_put_away() {
        use antwika_domain::entity::Entity;
        use common_components::Attached;
        use common_components::hold::{HELD, INSIDE, PART};
        let system = system("place");
        let link = |to, how| {
            Attached {
                to: Entity::new(to, 0),
                how,
            }
            .to_words()
        };
        // Walker 0 on (2, 3) has hand 1, which holds purse 2, with coin
        // 3 inside.
        let walker = Walker {
            x: 2,
            y: 3,
            ..Walker::default()
        }
        .to_words();
        let mut reads: Vec<_> = (0..7).map(|_| column(0, &[])).collect();
        reads[1] = column(Walker::WORDS as u32, &[(0, &walker)]);
        reads[6] = column(
            Attached::WORDS as u32,
            &[
                (1, &link(0, PART)),
                (2, &link(1, HELD)),
                (3, &link(2, INSIDE)),
            ],
        );
        let mut writes = [column(
            Position::WORDS as u32,
            &[(2, &[0; 5]), (3, &[0; 5])],
        )];
        run_system(system.as_ref(), &reads, &mut writes, 4, &BTreeMap::new()).unwrap();
        let at = |slot| Position::read(writes[0].get(slot).unwrap());
        assert_eq!(at(2), Position::at(2, 3));
        assert_eq!(at(3), Position::at(2, HIDDEN));
    }
}

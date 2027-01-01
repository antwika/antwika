//! A tile's room, by rays.

use crate::space::{Space, Spot};

/// How many rays a probe casts, and how far, in tiles.
pub const RAYS: usize = 32;
pub const RANGE: f32 = 24.0;
/// A ray's step, in tiles.
const STEP: f32 = 0.25;

/// What the rays from a tile found.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Probe {
    /// How far the walls are, on average, in tiles.
    pub free: f32,
    /// The share of it that is open: the rays that met nothing, or all
    /// of it under the sky.
    pub open: f32,
    /// How far the wall is east, south, west and north; [`RANGE`] where
    /// there is none.
    pub axes: [f32; 4],
}

/// Casts the rays from the middle of `at`, on its level. Doors are let
/// through: a room's sound is the room's, the door open or shut.
#[must_use]
pub fn probe(space: &Space, at: Spot) -> Probe {
    let mut lengths = [0.0f32; RAYS];
    for (ray, length) in lengths.iter_mut().enumerate() {
        let angle = ray as f32 / RAYS as f32 * std::f32::consts::TAU;
        let (dx, dy) = (angle.cos(), angle.sin());
        let mut far = STEP;
        *length = loop {
            let tile = (
                (at.0 as f32 + 0.5 + dx * far).floor() as i32,
                (at.1 as f32 + 0.5 + dy * far).floor() as i32,
                at.2,
            );
            if far >= RANGE {
                break RANGE;
            }
            if space.wall(tile) {
                break far;
            }
            far += STEP;
        };
    }
    let escaped = lengths.iter().filter(|&&length| length >= RANGE).count();
    let quarter = RAYS / 4;
    Probe {
        free: lengths.iter().sum::<f32>() / RAYS as f32,
        open: if space.sky(at) {
            1.0
        } else {
            escaped as f32 / RAYS as f32
        },
        axes: [
            lengths[0],
            lengths[quarter],
            lengths[quarter * 2],
            lengths[quarter * 3],
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_corridor_a_room_and_a_cavern_differ() {
        let mut space = Space::rock((0, 0, 0), (95, 95, 1));
        // A corridor along x, a room of seven, a cavern of forty.
        space.dig((2, 2, 1), (30, 2, 1));
        space.dig((2, 10, 1), (8, 16, 1));
        space.dig((40, 40, 1), (80, 80, 1));
        let corridor = probe(&space, (16, 2, 1));
        let room = probe(&space, (5, 13, 1));
        let cavern = probe(&space, (60, 60, 1));
        assert!(corridor.free < room.free && room.free < cavern.free);
        // The corridor's walls are close north and south, far east and west.
        assert!(corridor.axes[1] < 1.0 && corridor.axes[3] < 1.0);
        assert!(corridor.axes[0] > 10.0 && corridor.axes[2] > 10.0);
        assert!((room.axes[0] - 3.5).abs() <= 0.25, "{room:?}");
        assert_eq!(room.open, 0.0);
        assert!(cavern.free > 15.0);
    }

    #[test]
    fn under_the_sky_all_is_open() {
        let mut space = Space::rock((0, 0, 0), (31, 31, 1));
        space.dig((2, 2, 0), (8, 8, 0));
        assert_eq!(probe(&space, (5, 5, 0)).open, 1.0);
    }
}

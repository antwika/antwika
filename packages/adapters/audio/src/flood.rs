//! How sound comes to the listener: a flood from where it listens.

use crate::space::{Space, Spot};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

/// A step across or down, and one corner to corner.
const STRAIGHT: u32 = 10;
const DIAGONAL: u32 = 14;
/// How many steps out the flood still remembers which way it left.
const TURN: u8 = 4;

/// How sound spreads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spread {
    /// How far sound carries, in tiles.
    pub reach: u32,
    /// What a tile of rock costs, in tenths of a tile of air.
    pub wall: u32,
    /// What a door costs.
    pub door: u32,
    /// The most tiles of rock sound goes through.
    pub thick: u8,
}

impl Default for Spread {
    fn default() -> Self {
        Self {
            reach: 40,
            wall: 50,
            door: 15,
            thick: 2,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Node {
    cost: u32,
    thick: u8,
    doors: u8,
    depth: u8,
    via: Spot,
}

/// How a sound made on a tile reaches the listener.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heard {
    /// How far it came, in tiles, rock and doors counted as they cost.
    pub far: f32,
    /// How far it is straight through everything.
    pub straight: f32,
    /// The tiles of rock, or floors, it came through.
    pub thick: u8,
    /// The doors it came through.
    pub doors: u8,
    /// The way it comes from, as the listener hears it: across, down and
    /// levels, towards the tile it comes round.
    pub from: (f32, f32, f32),
}

/// The flood: every tile in reach, and how sound from it comes.
#[derive(Clone, Debug)]
pub struct Flood {
    origin: Spot,
    nodes: HashMap<Spot, Node>,
}

impl Flood {
    /// Floods `space` from `origin`.
    #[must_use]
    pub fn from(space: &Space, origin: Spot, spread: Spread) -> Self {
        let most = spread.reach.saturating_mul(STRAIGHT);
        let mut nodes: HashMap<Spot, Node> = HashMap::new();
        let mut heap = BinaryHeap::new();
        let first = Node {
            cost: 0,
            thick: 0,
            doors: 0,
            depth: 0,
            via: origin,
        };
        nodes.insert(origin, first);
        heap.push(Reverse((0u32, origin)));
        while let Some(Reverse((cost, at))) = heap.pop() {
            let Some(&node) = nodes.get(&at).filter(|node| node.cost == cost) else {
                continue;
            };
            let (x, y, z) = at;
            let mut step = |to: Spot, base: u32, floor: bool| {
                let wall = space.wall(to);
                // A floor between two open tiles is as a tile of rock.
                let dense = wall || floor;
                let thick = node.thick.saturating_add(u8::from(dense));
                if thick > spread.thick {
                    return;
                }
                let door = !wall && space.door(to);
                let cost = cost
                    + base
                    + if dense { spread.wall } else { 0 }
                    + if door { spread.door } else { 0 };
                if cost > most || nodes.get(&to).is_some_and(|old| old.cost <= cost) {
                    return;
                }
                let depth = node.depth.saturating_add(1);
                let next = Node {
                    cost,
                    thick,
                    doors: node.doors.saturating_add(u8::from(door)),
                    depth,
                    via: if depth <= TURN { to } else { node.via },
                };
                nodes.insert(to, next);
                heap.push(Reverse((cost, to)));
            };
            for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
                step((x + dx, y + dy, z), STRAIGHT, false);
            }
            for (dx, dy) in [(1, -1), (1, 1), (-1, 1), (-1, -1)] {
                // Round a corner, not through where two walls meet.
                if !(space.wall((x + dx, y, z)) && space.wall((x, y + dy, z))) {
                    step((x + dx, y + dy, z), DIAGONAL, false);
                }
            }
            step((x, y, z + 1), STRAIGHT, !space.down(at));
            step((x, y, z - 1), STRAIGHT, !space.down((x, y, z - 1)));
        }
        Self { origin, nodes }
    }

    /// Where the flood began.
    #[must_use]
    pub fn origin(&self) -> Spot {
        self.origin
    }

    /// How many tiles it reached.
    #[must_use]
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether it reached none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// How a sound made on `at` comes to the listener, if it does.
    #[must_use]
    pub fn heard(&self, at: Spot) -> Option<Heard> {
        let node = self.nodes.get(&at)?;
        let apart = |a: Spot, b: Spot| ((a.0 - b.0) as f32, (a.1 - b.1) as f32, (a.2 - b.2) as f32);
        let (dx, dy, dz) = apart(at, self.origin);
        Some(Heard {
            far: node.cost as f32 / STRAIGHT as f32,
            straight: (dx * dx + dy * dy + dz * dz).sqrt(),
            thick: node.thick,
            doors: node.doors,
            from: apart(node.via, self.origin),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two rooms side by side, a wall of two tiles between them, a door
    /// in a passage through it at the top:
    ///
    /// ```text
    ///  aaaaa D bbbbb     y = 2
    ///  aaaaa##bbbbb      y = 3..=8
    /// ```
    fn rooms() -> Space {
        let mut space = Space::rock((0, 0, 0), (47, 31, 1));
        space.dig((2, 2, 0), (8, 8, 0));
        space.dig((11, 2, 0), (17, 8, 0));
        space.dig((9, 2, 0), (10, 2, 0));
        space.hang((9, 2, 0));
        space
    }

    #[test]
    fn sound_comes_round_through_the_door_and_from_its_side() {
        let space = rooms();
        let spread = Spread {
            thick: 0,
            ..Spread::default()
        };
        // The listener low in the left room, the sound low in the right.
        let flood = Flood::from(&space, (4, 8, 0), spread);
        let heard = flood.heard((15, 8, 0)).expect("it carries");
        assert_eq!((heard.thick, heard.doors), (0, 1));
        assert!(heard.far > heard.straight * 1.4, "{heard:?}");
        // It comes from up and to the right, where the door is, not from
        // straight to the right.
        assert!(heard.from.1 < 0.0 && heard.from.0 > 0.0, "{heard:?}");
        // In the room itself, straight.
        let near = flood.heard((7, 8, 0)).expect("it carries");
        assert_eq!((near.thick, near.doors), (0, 0));
        assert!((near.far - near.straight).abs() < 0.01);
        assert_eq!(near.from, (3.0, 0.0, 0.0));
    }

    #[test]
    fn a_thin_wall_lets_sound_through_dulled() {
        let mut space = Space::rock((0, 0, 0), (47, 31, 0));
        space.dig((2, 2, 0), (8, 8, 0));
        space.dig((10, 2, 0), (16, 8, 0));
        let flood = Flood::from(&space, (8, 5, 0), Spread::default());
        let heard = flood.heard((10, 5, 0)).expect("through a tile of rock");
        assert_eq!(heard.thick, 1);
        assert!(heard.far > 6.0);
        // And not at all where none is let through.
        let none = Spread {
            thick: 0,
            ..Spread::default()
        };
        assert!(
            Flood::from(&space, (8, 5, 0), none)
                .heard((10, 5, 0))
                .is_none()
        );
    }

    #[test]
    fn stairs_carry_sound_down_and_a_floor_dulls_it() {
        let mut space = Space::rock((0, 0, 0), (31, 31, 1));
        space.dig((2, 2, 0), (8, 8, 1));
        let flood = Flood::from(&space, (4, 4, 0), Spread::default());
        assert_eq!(flood.heard((4, 4, 1)).map(|heard| heard.thick), Some(1));
        space.step((5, 4, 0));
        let flood = Flood::from(&space, (4, 4, 0), Spread::default());
        let heard = flood.heard((4, 4, 1)).expect("down the stair");
        assert_eq!(heard.thick, 0);
        assert!(heard.far < 4.0);
    }

    #[test]
    fn nothing_is_heard_past_its_reach() {
        let mut space = Space::rock((0, 0, 0), (95, 15, 0));
        space.dig((1, 5, 0), (90, 5, 0));
        let flood = Flood::from(&space, (1, 5, 0), Spread::default());
        assert!(!flood.is_empty() && flood.len() > 40);
        assert!(flood.heard((41, 5, 0)).is_some());
        assert!(flood.heard((42, 5, 0)).is_none());
    }
}

//! Trees on the surface (D-153): each grows from a sapling to a young
//! tree to a grown one, a stage every so long; now and then a grown one
//! sows a sapling a few tiles off, on open ground with no tree beside it
//! and away from where the colony lives, so that trees never wall a way
//! in, the more trees the fewer places left; and if none is left at all,
//! the wind brings a plain one. A tree is of the kind of the tree that
//! sowed it (D-158), and if its kind bears fruit, grown, now and then it
//! drops one beside it, unless as many lie about it already as crowd one
//! out, which ripens with energy and water drawn from the earth. A grown
//! tree is felled for what its kind gives (see `craft`). A seed a dwarf
//! sowed, once it has given its energy and water back to the earth,
//! takes root, a sapling of the tree its kind plants (D-454).

use super::*;

/// A grown tree's stage.
/// Not tuning: a number that names it (D-390).
pub const GROWN: u32 = 2;

/// A fruit a tree bears: its kind, what it is as food, and the water
/// it holds full (D-158).
pub type Fruit = (u32, Edible, u32);

antwika_abi::reads! {
    /// The components `grove` reads.
    pub struct GroveReads {
        solid: crate::Solid,
        tile: crate::Tile,
        chunk: crate::Chunk,
        size: crate::Size,
        stair: crate::Stair,
        pool: crate::Pool,
        basin: crate::Basin,
        pump: crate::Pump,
        pipe: crate::Pipe,
        valve: crate::Valve,
        soil: crate::Soil,
        torch: crate::Torch,
        fitted: crate::Fitted,
        bed: crate::Bed,
        workshop: crate::Workshop,
        mark: crate::Mark,
        wall: crate::Wall,
        door: crate::Door,
        coffer: crate::Coffer,
        walker: crate::Walker,
        kind: crate::Kind,
        stack: crate::Stack,
        edible: crate::Edible,
        digs: crate::Digs,
        draught: crate::Draught,
        bears: crate::Bears,
        sown: crate::Sown,
        energy: crate::Energy,
        water: crate::Water,
        plants: crate::Plants,
        attached: crate::Attached,
    }
}

antwika_abi::writes! {
    /// The components `grove` writes, and those it spawns with.
    pub struct GroveWrites {
        tree: crate::Tree,
        offer: crate::Offer,
    }
    spawns {
        tile: crate::Tile,
        position: crate::Position,
        solid: crate::Solid,
        stack: crate::Stack,
        attached: crate::Attached,
        energy: crate::Energy,
        grow: crate::Grow,
        water: crate::Water,
        fill: crate::Fill,
    }
}

/// A tree a turn of `every` ticks older, a stage on once it is old
/// enough, `grow` ticks a stage, up to grown.
pub fn older(tree: Tree, every: u32, grow: u32) -> Tree {
    let age = tree.age.saturating_add(every);
    if tree.stage < GROWN && age >= grow {
        Tree {
            stage: tree.stage.saturating_add(1),
            age: 0,
            ..tree
        }
    } else {
        Tree { age, ..tree }
    }
}

/// Whether a sapling may take root at `at`: open ground, with no tree
/// nor anything solid beside it, and no place the colony keeps within
/// `clearing`.
pub fn fit(
    at: (i32, i32),
    open: &dyn Fn((i32, i32)) -> bool,
    trees: &[(i32, i32)],
    (kept, clearing): (&[(i32, i32)], i32),
) -> bool {
    let within = |(x, y): (i32, i32), reach: i32| {
        x.abs_diff(at.0) <= reach.unsigned_abs() && y.abs_diff(at.1) <= reach.unsigned_abs()
    };
    open(at)
        && !trees.iter().any(|&tree| within(tree, 1))
        && !kept.iter().any(|&place| within(place, clearing))
}

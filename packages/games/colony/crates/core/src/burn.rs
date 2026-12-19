//! Burning (D-428): each light lit burns a tick of its fuel, a torch's and
//! a dwarf's lamp alike, and is dark once it has none. A torch burnt down
//! by a load's worth feeds on a log or a lump of charcoal carried into it,
//! `fuel_given` more. No dwarf refills its lamp at a torch (D-457), and
//! a dwarf's lamp burns only while it lights the dark for it: awake,
//! below the surface, out of every torch's light.
//!
//! Lamp oil (D-454): a jar of oil carried into a barrel is poured into
//! it, and gone once empty, the water of its lampnuts spilt by the
//! barrel; a can carried into a barrel is filled from
//! it, and carried into a torch poured into the torch's fuel; a dwarf
//! refilling its lamp at a barrel takes from the barrel's oil what its
//! lamp lacks.

use super::*;

antwika_abi::reads! {
    /// The components `burn` reads.
    pub struct BurnReads {
        torch: crate::Torch,
        attached: crate::Attached,
        stack: crate::Stack,
        dwarf: crate::Mind,
        kind: crate::Kind,
        edible: crate::Edible,
        digs: crate::Digs,
        oils: crate::Oils,
        water: crate::Water,
        tile: crate::Tile,
        walker: crate::Walker,
        rest: crate::Rest,
    }
}

antwika_abi::writes! {
    /// The components `burn` writes.
    pub struct BurnWrites {
        light: crate::Light,
        oil: crate::Oil,
    }
    spawns {
        puddle: crate::Puddle,
        water: crate::Water,
        tile: crate::Tile,
        position: crate::Position,
    }
}

/// `light` a tick on: a tick of its fuel burnt, if it has any.
pub fn burnt(light: Light) -> Light {
    Light {
        fuel: light.fuel.saturating_sub(1),
        ..light
    }
}

/// `light` fed `given` more fuel, up to its most.
pub fn fed(light: Light, given: u32) -> Light {
    Light {
        fuel: light.fuel.saturating_add(given).min(light.most),
        ..light
    }
}

/// Oil moved from what holds `from` into what holds `into`, as much as
/// `into` has room for (D-454): both after.
pub fn poured(from: Oil, into: Oil) -> (Oil, Oil) {
    let moved = into.most.saturating_sub(into.amount).min(from.amount);
    (
        Oil {
            amount: from.amount.saturating_sub(moved),
            ..from
        },
        Oil {
            amount: into.amount.saturating_add(moved),
            ..into
        },
    )
}

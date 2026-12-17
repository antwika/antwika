//! Burning (D-428): each light lit burns a tick of its fuel, a torch's and
//! a dwarf's lamp alike, and is dark once it has none. A torch burnt down
//! by a load's worth feeds on a log or a lump of charcoal carried into it,
//! `fuel_given` more; and a dwarf refilling its lamp at a torch takes from
//! the torch's fuel what its lamp lacks.

use super::*;

antwika_abi::reads! {
    /// The components `burn` reads.
    pub struct BurnReads {
        torch: crate::Torch,
        attached: crate::Attached,
        stack: crate::Stack,
        dwarf: crate::Mind,
    }
}

antwika_abi::writes! {
    /// The components `burn` writes.
    pub struct BurnWrites {
        light: crate::Light,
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

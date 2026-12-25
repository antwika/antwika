//! Wounds (D-427): harm done to a part leaves a wound of a kind by how
//! much, a bruise, a cut, a deep cut or a broken bone, each healing over
//! its own time. A bruise and a cut heal of themselves; a deep cut and a
//! broken bone only once a healer has tended them, and the faster with
//! the body asleep in a bed. A deep cut not tended, and a cut till it
//! clots, bleeds on the floor the body walks over, now and then: a drop,
//! soon dry, where no blood lies, and where it does, a pool that grows and lasts, as it does
//! under a body that stays there bleeding (D-433). Blood a dwarf scrubs up
//! is gone. Healed, the wound is gone.
//!
//! Settings: `cut_at`, `deep_at` and `broken_at`, the harm a tick that
//! makes each kind, a bruise below; `bruise_heal`, `cut_heal`,
//! `deep_heal` and `broken_heal`, the ticks each takes to heal;
//! `clots`, how long a cut bleeds; `bleed_every`, how often a bleeding
//! wound leaves blood; `drop_lasts`, how long a drop lies; `blood_lasts`, how much longer blood shed again
//! on it lies, and `pool_lasts`, the longest a pool lies.

use super::*;

/// The kinds of wound, as the Wound schema numbers them. Not tuning:
/// numbers that name them (D-390).
pub const BRUISE: u32 = 1;
/// Not tuning: a number that names it (D-390).
pub const CUT: u32 = 2;
/// Not tuning: a number that names it (D-390).
pub const DEEP_CUT: u32 = 3;
/// Not tuning: a number that names it (D-390).
pub const BROKEN: u32 = 4;

/// How a wound comes of harm and heals, as the settings say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Healing {
    pub cut_at: u32,
    pub deep_at: u32,
    pub broken_at: u32,
    pub heal: [u32; 4],
}

impl Healing {
    /// The kind of wound `harm` in a tick leaves: none for none.
    pub fn kind(&self, harm: u32) -> u32 {
        match harm {
            0 => 0,
            _ if harm >= self.broken_at => BROKEN,
            _ if harm >= self.deep_at => DEEP_CUT,
            _ if harm >= self.cut_at => CUT,
            _ => BRUISE,
        }
    }

    /// The ticks a wound of `kind` takes to heal.
    pub fn time(&self, kind: u32) -> u32 {
        kind.checked_sub(1)
            .and_then(|at| self.heal.get(usize::try_from(at).ok()?).copied())
            .unwrap_or(0)
    }
}

/// The role that treats a wound of `kind` (D-428): a broken bone the bone
/// setter's, a cut the suturer's.
pub fn treated_by(kind: u32) -> u32 {
    if kind == BROKEN {
        roles::BONESETTER
    } else {
        roles::SUTURER
    }
}

/// What dresses a wound of `kind` (D-428): a broken bone a splint, a cut
/// a bandage.
pub fn supply_for(kind: u32) -> u32 {
    if kind == BROKEN {
        crate::content::kinds::SPLINT
    } else {
        crate::content::kinds::BANDAGE
    }
}

/// Whether a wound of `kind` heals only once tended.
pub fn needs_tending(kind: u32) -> bool {
    kind >= DEEP_CUT
}

/// Whether a wound of `kind`, `tended` or not, bleeds, had for `age`
/// ticks: a deep cut till it is tended, a cut till it clots, in `clots`
/// (D-484).
pub fn bleeds(kind: u32, tended: bool, (age, clots): (u32, u32)) -> bool {
    !tended && (kind == DEEP_CUT || (kind == CUT && age < clots))
}

antwika_abi::reads! {
    /// The components `injury` reads.
    pub struct InjuryReads {
        harm: crate::Harm,
        attached: crate::Attached,
        walker: crate::Walker,
        rest: crate::Rest,
        dwarf: crate::Mind,
        bed: crate::Bed,
        tile: crate::Tile,
        foot: crate::Foot,
        hospital: crate::Hospital,
        stack: crate::Stack,
    }
}

antwika_abi::writes! {
    /// The components `injury` writes, and those it spawns with.
    pub struct InjuryWrites {
        wound: crate::Wound,
        blood: crate::Blood,
        lame: crate::Lame,
    }
    spawns {
        tile: crate::Tile,
        position: crate::Position,
    }
}

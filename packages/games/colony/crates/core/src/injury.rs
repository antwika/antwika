//! Wounds (D-427): harm done to a part leaves a wound of a kind by how
//! much, a bruise, a cut, a deep cut or a broken bone, each healing over
//! its own time. A bruise and a cut heal of themselves; a deep cut and a
//! broken bone only once a healer has tended them, and the faster with
//! the body asleep in a bed; and so any cut of the heart or the head, which kills
//! in a while unless anyone at all sees to it (D-645). A deep cut not tended, and a cut till it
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
/// A joint or a limb worn with age (D-536): it aches till a healer eases it,
/// and then again. Not tuning: a number that names it.
pub const ACHE: u32 = 5;
/// An organ failing with age (D-536): it wastes away till a healer eases it,
/// and then again. Not tuning: a number that names it.
pub const FAILING: u32 = 6;

/// How a wound comes of harm and heals, as the settings say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Healing {
    /// Below this, a part loses health and no wound shows (D-571).
    pub bruise_at: u32,
    pub cut_at: u32,
    pub deep_at: u32,
    pub broken_at: u32,
    pub heal: [u32; 6],
}

impl Healing {
    /// The kind of wound `harm` in a tick leaves: none for none.
    pub fn kind(&self, harm: u32) -> u32 {
        match harm {
            _ if harm < self.bruise_at.max(1) => 0,
            _ if harm >= self.broken_at => BROKEN,
            _ if harm >= self.deep_at => DEEP_CUT,
            _ if harm >= self.cut_at => CUT,
            _ => BRUISE,
        }
    }

    /// The kind of wound `harm` leaves on a part, `vital` or not (D-645): what is no
    /// bone does not break, it is cut deep, or the worst of blows would kill the
    /// slower.
    pub fn kind_of(&self, harm: u32, vital: bool) -> u32 {
        match self.kind(harm) {
            BROKEN if vital => DEEP_CUT,
            kind => kind,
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
/// An ailment of age is the herbalist's (D-536).
pub fn treated_by(kind: u32) -> u32 {
    match kind {
        ACHE | FAILING => roles::HERBALIST,
        BROKEN => roles::BONESETTER,
        _ => roles::SUTURER,
    }
}

/// What dresses a wound of `kind` (D-428): a broken bone a splint, a cut
/// a bandage.
/// An ailment of age a remedy (D-536).
pub fn supply_for(kind: u32) -> u32 {
    match kind {
        ACHE | FAILING => crate::content::kinds::REMEDY,
        BROKEN => crate::content::kinds::SPLINT,
        _ => crate::content::kinds::BANDAGE,
    }
}

/// Whether a thing of `kind` dresses a wound or eases an ailment: a hospital
/// bed's stock.
pub fn is_dressing(kind: u32) -> bool {
    [BRUISE, BROKEN, ACHE]
        .into_iter()
        .any(|wound| supply_for(wound) == kind)
}

/// Whether a wound is an ailment of age, which is eased and comes back, and
/// never heals (D-536).
pub fn chronic(kind: u32) -> bool {
    kind >= ACHE
}

/// Whether one with this wound wants a hospital bed till it is better: a deep
/// cut or a broken bone till it heals, an organ failing till it is eased; not
/// for an aching joint.
pub fn wants_bed(wound: &Wound) -> bool {
    match wound.kind {
        ACHE => false,
        FAILING => !wound.tended,
        kind => needs_tending(kind),
    }
}

/// Whether a wound of `kind` heals only once tended.
pub fn needs_tending(kind: u32) -> bool {
    kind >= DEEP_CUT
}

/// Whether a wound of `kind` kills unless somebody sees to it (D-645): a cut, deep
/// or not, of a part the body cannot live without, which is `vital`.
#[must_use]
pub fn grave(kind: u32, vital: bool) -> bool {
    vital && matches!(kind, CUT | DEEP_CUT)
}

/// Whether a wound of `kind`, `tended` or not, bleeds, had for `age`
/// ticks: a deep cut till it is tended, a cut till it clots, in `clots`
/// (D-484); of a `vital` part either till it is tended (D-645).
pub fn bleeds(kind: u32, vital: bool, tended: bool, (age, clots): (u32, u32)) -> bool {
    !tended && (kind == DEEP_CUT || grave(kind, vital) || (kind == CUT && age < clots))
}

/// How much a wound of `kind` that bleeds drips at once, in drops, and how much it
/// makes of one place at the most (D-602): a deep cut a pool, a lesser spots.
#[must_use]
pub fn drips(kind: u32) -> (u32, u32) {
    if kind == DEEP_CUT { (3, 60) } else { (1, 7) }
}

/// Of what size so `much` blood is: a drop, spots, a splash or a pool.
#[must_use]
pub fn size(much: u32) -> u32 {
    match much {
        0..=2 => 0,
        3..=7 => 1,
        8..=19 => 2,
        _ => 3,
    }
}

/// Where blood lies of the column `bloods` that anybody minds, more than a few drops
/// (D-602).
pub fn messes(bloods: antwika_abi::kernel::ColumnRef<'_>) -> impl Iterator<Item = u32> + '_ {
    let all = bloods.slots.iter().copied();
    let all = all.zip(bloods.values.chunks(Blood::WORDS).map(Blood::read));
    all.filter(|(_, it)| it.size > 1).map(|(slot, _)| slot)
}

/// The blood that lies where `had` did once `drips` more have fallen there, of `most`
/// at the most: a drop `drop_lasts`, each more `each` longer, up to `pool_lasts`;
/// it looks as it did, or, larger, as `roll` draws it if it stood still; on its `way`,
/// as what is flung that way does (D-613): along a row, a column, or either diagonal.
#[must_use]
pub fn shed(
    had: Option<Blood>,
    (drips, most): (u32, u32),
    (drop_lasts, each, pool_lasts): (u32, u32, u32),
    (roll, way): (u32, (i32, i32)),
) -> Blood {
    let old = had.unwrap_or_default();
    let much = old.much.max(old.much.saturating_add(drips).min(most));
    let lasts = drop_lasts.saturating_add(much.saturating_sub(1).saturating_mul(each));
    let size = size(much);
    let grew = had.is_none() || size != old.size;
    let look = match (way.0.signum(), way.1.signum()) {
        (0, 0) => roll % 4,
        (_, 0) => 4,
        (0, _) => 5,
        (x, y) if x == y => 6,
        _ => 7,
    };
    let look = size.saturating_mul(8).saturating_add(look);
    Blood {
        left: lasts.min(pool_lasts).max(old.left),
        much,
        size,
        look: if grew { look } else { old.look },
    }
}

/// How many ticks a wound that is `bleeding` takes to drain a point of what its
/// body cannot live without (D-571), each wound of its own: a deep cut to
/// `vital`, itself such a part, or a lesser one to it (D-645); a deep cut to
/// another, a hand or a foot; and a lesser cut, till it clots. None, for any that
/// does not bleed.
pub fn drains(
    wound: &Wound,
    vital: bool,
    bleeding: bool,
    (heart, nick, limb, cut): (u64, u64, u64, u64),
) -> Option<u64> {
    let every = match (wound.kind, vital) {
        (DEEP_CUT, true) => heart,
        (_, true) => nick,
        (DEEP_CUT, false) => limb,
        _ => cut,
    };
    bleeding.then_some(every.max(1))
}

/// In hundredths, what one with a hand lost does of what it could (D-620).
pub const ONE_HANDED: u32 = 75;

/// What one can do with the hands it has, of `plain`.
#[must_use]
pub fn handed(maimed: Option<Maimed>, plain: u32) -> u32 {
    match maimed {
        Some(lost) if lost.hand => plain.saturating_mul(ONE_HANDED) / 100,
        _ => plain,
    }
}

/// What a wound of `kind` may take for good of one of so many `odds`, in hundredths,
/// if `roll` has it (D-620).
#[must_use]
pub fn maims(kind: u32, (deep, broken): (u32, u32), roll: u32) -> bool {
    let odds = match kind {
        DEEP_CUT => deep,
        BROKEN => broken,
        _ => 0,
    };
    roll % 100 < odds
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
        age: crate::Age,
        health: crate::Health,
        energy: crate::Energy,
        vital: crate::Vital,
        hand: crate::Hand,
        limb: crate::Limb,
        eye: crate::Eye,
        heart: crate::Heart,
        stomach: crate::Stomach,
    }
}

antwika_abi::writes! {
    /// The components `injury` writes, and those it spawns with.
    pub struct InjuryWrites {
        wound: crate::Wound,
        blood: crate::Blood,
        lame: crate::Lame,
        harm: crate::Harm,
        maimed: crate::Maimed,
    }
    spawns {
        tile: crate::Tile,
        position: crate::Position,
        note: crate::Note,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_worse_a_wound_the_sooner_it_is_for_good() {
        // D-620.
        let of = |kind: u32| (0..100).filter(|&roll| maims(kind, (30, 70), roll)).count();
        assert_eq!([CUT, DEEP_CUT, BROKEN].map(of), [0, 30, 70]);
        let lost = |hand: bool| {
            let maimed = Maimed {
                hand,
                ..Maimed::default()
            };
            handed(Some(maimed), 100)
        };
        assert_eq!((lost(true), lost(false), handed(None, 100)), (75, 100, 100));
    }

    #[test]
    fn blood_is_a_drop_then_spots_and_of_a_deep_cut_a_splash_then_a_pool() {
        let lasts = (900, 500, 27000);
        let drop = shed(None, drips(CUT), lasts, (6, (0, 0)));
        assert_eq!((drop.left, drop.much, drop.size, drop.look), (900, 1, 0, 2));
        let sizes = |kind: u32| -> Vec<u32> {
            let mut blood = None;
            let grown = (0..30).map(|roll| {
                let more = shed(blood, drips(kind), lasts, (roll, (0, 0)));
                blood = Some(more);
                more.size
            });
            let mut all: Vec<u32> = grown.collect();
            all.dedup();
            all
        };
        assert_eq!(sizes(CUT), [0, 1]);
        assert_eq!(sizes(DEEP_CUT), [1, 2, 3]);
        // No larger, it looks as it did; and a cut dries up no pool.
        let pool = Blood {
            left: 20000,
            much: 40,
            size: 3,
            look: 13,
        };
        for (way, look) in [((1, 0), 4), ((0, -1), 5), ((-1, -1), 6), ((1, -1), 7)] {
            assert_eq!(shed(None, drips(CUT), lasts, (1, way)).look, look);
        }
        let more = shed(Some(pool), drips(CUT), lasts, (2, (0, 0)));
        assert_eq!((more.look, more.much), (13, 40));
    }
}

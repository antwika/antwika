//! Death among the living (D-532): who knows of one dead and where it lies,
//! by finding it or by being told; who misses one that never came back; how
//! much each grieves, and how it wears off.

use super::*;

antwika_abi::reads! {
    /// The components `mourn` reads.
    pub struct MournReads {
        dwarf: crate::Mind,
        species: crate::Species,
        walker: crate::Walker,
        rest: crate::Rest,
        attached: crate::Attached,
        health: crate::Health,
        vital: crate::Vital,
        heard: crate::Heard,
        regard: crate::Regard,
        kin: crate::Kin,
        buried: crate::Buried,
        mark: crate::Mark,
        chunk: crate::Chunk,
        solid: crate::Solid,
        tile: crate::Tile,
        size: crate::Size,
        air: crate::Air,
    }
}

antwika_abi::writes! {
    /// The components `mourn` writes, and spawns.
    pub struct MournWrites {
        dead: crate::Dead,
        loss: crate::Loss,
    }
    spawns {
        note: crate::Note,
    }
}

/// How a loss weighs, as the settings say: `stranger`, on one that felt
/// nothing for the dead; `kin`, how much more on its parent, its child or
/// whoever it had a child with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Weighing {
    pub stranger: u32,
    pub kin: u32,
}

/// The most a loss weighs. Not tuning: as warm as a regard gets (D-82).
pub const HEAVIEST: u32 = 1000;

impl Weighing {
    /// How much the death of one it felt `warmth` for weighs on a dwarf, its
    /// kin or not. Nothing, on one that could not stand it.
    pub fn weight(&self, warmth: i32, kin: bool) -> u32 {
        let of_kin = if kin { self.kin } else { 0 };
        if warmth < 0 && !kin {
            return 0;
        }
        u32::try_from(warmth)
            .unwrap_or(0)
            .max(self.stranger)
            .saturating_add(of_kin)
            .min(HEAVIEST)
    }
}

/// Whether `a` and `b` are near kin, by `kin`, each a parent and a child:
/// one the other's parent, or a child had together.
pub fn family(kin: &[(u32, u32)], a: u32, b: u32) -> bool {
    let of = |parent: u32| -> BTreeSet<u32> {
        let its = kin.iter().filter(|&&(one, _)| one == parent);
        its.map(|&(_, child)| child).collect()
    };
    let (of_a, of_b) = (of(a), of(b));
    of_a.contains(&b) || of_b.contains(&a) || !of_a.is_disjoint(&of_b)
}

/// How many ticks a point of grief takes to wear off (D-532): never, before
/// the dead is `buried` and the mourner knows of it; `eased` for one who said
/// farewell, else `lingers`.
pub fn wears(loss: &Loss, buried: bool, (eased, lingers): (u32, u32)) -> Option<u32> {
    (buried && !loss.missing).then_some(if loss.farewell { eased } else { lingers })
}

/// Whether the funeral of one `dead` goes on at `now` (D-533): from the tick
/// it was laid in its grave, for `lasts` ticks.
pub fn funeral(dead: &Dead, now: u32, lasts: u32) -> bool {
    dead.wake > 0 && now.wrapping_sub(dead.wake) < lasts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loss_weighs_by_kin_and_fondness_and_on_an_enemy_not_at_all() {
        let weighing = Weighing {
            stranger: 40,
            kin: 600,
        };
        assert_eq!(weighing.weight(0, false), 40);
        assert_eq!(weighing.weight(500, false), 500);
        assert_eq!(weighing.weight(500, true), 1000);
        assert_eq!(weighing.weight(-300, false), 0);
        assert_eq!(weighing.weight(-300, true), 640, "kin all the same");
        // 1 and 2 are the parents of 3.
        let kin = [(1, 3), (2, 3)];
        assert!(family(&kin, 1, 3) && family(&kin, 3, 2) && family(&kin, 1, 2));
        assert!(!family(&kin, 1, 4));
    }

    #[test]
    fn grief_wears_off_only_once_the_dead_is_buried_and_the_sooner_for_a_farewell() {
        let loss = Loss::default();
        let said = Loss {
            farewell: true,
            ..loss
        };
        let missing = Loss {
            missing: true,
            ..loss
        };
        assert_eq!(wears(&loss, false, (9, 30)), None);
        assert_eq!(wears(&loss, true, (9, 30)), Some(30));
        assert_eq!(wears(&said, true, (9, 30)), Some(9));
        assert_eq!(wears(&missing, true, (9, 30)), None);
        let dead = |wake| Dead { since: 1, wake };
        assert!(!funeral(&dead(0), 50, 100));
        assert!(funeral(&dead(10), 109, 100) && !funeral(&dead(10), 110, 100));
    }
}

//! Brawls (D-562): a quarrel or a shove between two dwarves who cannot stand
//! each other comes to blows. They roll about, neither goes on with anything,
//! and it is over in some seconds, sooner if either is badly hurt.

use super::*;
use common_components::chronicle;

antwika_abi::reads! {
    /// The components `brawl` reads.
    pub struct BrawlReads {
        note: crate::Note,
        walker: crate::Walker,
        rest: crate::Rest,
        attached: crate::Attached,
        health: crate::Health,
        vital: crate::Vital,
        regard: crate::Regard,
        name: crate::Name,
        youth: crate::Youth,
    }
}

antwika_abi::writes! {
    /// The components `brawl` writes, and spawns.
    pub struct BrawlWrites {
        brawl: crate::Brawl,
        harm: crate::Harm,
    }
    spawns {
        note: crate::Note,
    }
}

/// Who comes to blows with whom over `note`, the one who begins it first.
pub fn begins(note: &Note) -> Option<(Entity, Entity)> {
    let pair = match note.what {
        chronicle::ARGUED => (note.who, note.other),
        // The one shoved, and the one stolen from, are at the other.
        chronicle::SHOVED => (note.who, note.other),
        chronicle::STOLE => (note.other, note.who),
        _ => return None,
    };
    let two = pair.0 != Entity::NONE && pair.1 != Entity::NONE && pair.0 != pair.1;
    two.then_some(pair)
}

/// Those in a brawl that is not over, of `brawls`.
pub fn fighting(brawls: antwika_abi::kernel::ColumnRef<'_>) -> BTreeSet<u32> {
    let all = brawls.values.chunks(Brawl::WORDS).map(Brawl::read);
    let on = all.filter(|brawl| brawl.ended == 0);
    on.flat_map(|brawl| [brawl.one.slot, brawl.other.slot])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quarrel_a_shove_and_a_theft_come_to_blows_and_nothing_else() {
        let dwarf = |slot| Entity::new(slot, 0);
        let of = |what, other| begins(&chronicle::note(dwarf(1), what, other, 5, 0));
        assert_eq!(of(chronicle::ARGUED, dwarf(2)), Some((dwarf(1), dwarf(2))));
        assert_eq!(of(chronicle::SHOVED, dwarf(2)), Some((dwarf(1), dwarf(2))));
        assert_eq!(of(chronicle::STOLE, dwarf(2)), Some((dwarf(2), dwarf(1))));
        assert_eq!(of(chronicle::BORN, dwarf(2)), None);
        assert_eq!(of(chronicle::ARGUED, Entity::NONE), None);
    }
}

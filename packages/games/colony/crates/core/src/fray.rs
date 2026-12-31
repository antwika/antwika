//! Those killed in fights with the wild (D-539), and what is left of a creature;
//! and where a blow lands. The fights themselves are `melee`'s.

antwika_abi::reads! {
    /// The components `fray` reads.
    pub struct FrayReads {
        dwarf: crate::Mind,
        walker: crate::Walker,
        attached: crate::Attached,
        health: crate::Health,
        vital: crate::Vital,
        note: crate::Note,
        fighter: crate::Fighter,
        energy: crate::Energy,
        water: crate::Water,
    }
}

antwika_abi::writes! {
    /// The components `fray` writes, and spawns.
    pub struct FrayWrites {
        beast: crate::Beast,
    }
    spawns {
        note: crate::Note,
        stack: crate::Stack,
        attached: crate::Attached,
        tile: crate::Tile,
        position: crate::Position,
    }
}

/// Which of a body's `parts` a blow lands on, by the draw `roll`: one in
/// `aim` a part it cannot live without, of `vital`, else any.
pub fn lands(parts: &[u32], vital: &[u32], roll: u32, aim: u32) -> Option<u32> {
    let telling = roll.checked_rem(aim.max(1)) == Some(0) && !vital.is_empty();
    let of = if telling { vital } else { parts };
    let which = usize::try_from(roll >> 8).ok()?.checked_rem(of.len())?;
    of.get(which).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_blow_in_so_many_lands_where_it_tells() {
        let (parts, vital) = ([1, 2, 3, 4], [9]);
        assert_eq!(lands(&parts, &vital, 0, 5), Some(9));
        assert_eq!(lands(&parts, &vital, 1 + (2 << 8), 5), Some(3));
        assert_eq!(lands(&parts, &[], 0, 5), Some(1), "none to tell");
        assert_eq!(lands(&[], &[], 1, 5), None);
    }
}
